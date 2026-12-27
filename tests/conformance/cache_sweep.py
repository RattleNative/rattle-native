"""Repeat eight simultaneous overflow searches across file-cache allowances."""
import json
from pathlib import Path
from statistics import median
import sys
import time

sys.path.insert(0, str(Path(__file__).parent))
from cache_pressure import MIB, SCALE, SWEEP, TERMS, WINDOWS, allowance_mib, launch, metrics, paired
from latency_driver import devices, verify_output
from table_paging import cpu, digest


def schedule(rounds, cases=None):
    if rounds not in (2, 4, 6, 8):
        raise ValueError("expected 2, 4, 6 or 8 rounds")
    if cases is None:
        cases = [("eight", level) for level in SWEEP]
    for trial in range(rounds):
        for profile, level in (cases if trial % 2 == 0 else reversed(cases)):
            for arm in (("off", "on") if trial % 2 == 0 else ("on", "off")):
                yield trial, profile, level, arm


def measure(group):
    level = group["level"]
    profile = group["profile"]
    assert tuple(group["terms"]) == TERMS * 3
    assert (level in SCALE and profile in WINDOWS) or (level in SWEEP and profile == "eight")
    allowance = allowance_mib(level)
    assert group["allowance_mib"] == allowance
    usage = group["at_limit"]
    if allowance is None:
        assert usage is None and group["ceiling"] is None
    else:
        assert group["ceiling"] == sum(usage[k] for k in ("anon", "kernel", "shmem")) + WINDOWS[profile] * allowance * MIB
    phases = [f"wave{i}" for i in range(1, 10)]
    row = metrics(group, phases)
    for wave, phase in zip(group["waves"], phases, strict=True):
        before, after = wave["before"], wave["after"]
        row[phase + "_high"] = after["events"]["high"] - before["events"]["high"]
        row[phase + "_pgsteal"] = after["pgsteal"] - before["pgsteal"]
        row[phase + "_full_us"] = after["full_us"] - before["full_us"]
    shape = level if level in SCALE else "over"
    for key in ("all_ms", shape + "_cpu_ms", "producer_kib", "high", "pgsteal", "full_us"):
        row["later_" + key] = median(row[p + "_" + key] for p in phases[3:])
    row["later_active"] = sum(row[p + "_high"] > 0 for p in phases[3:])
    return row


def summarize(groups, rounds, cases=None):
    keys = [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups]
    assert keys == list(schedule(rounds, cases))
    data = dict(zip(keys, map(measure, groups), strict=True))

    def compare(profile, level):
        return paired([{arm: data[t, profile, level, arm] for arm in ("off", "on")}
                       for t in range(rounds)])

    if cases is None:
        return {level: compare("eight", level) for level in SWEEP}
    return {f"{profile}_{level}": compare(profile, level) for profile, level in cases}


def inputs(source):
    # Reuse only a trusted, completed local --pressure run. Its manifest
    # may still contain absolute paths from before the directory was copied.
    report = json.loads((source / "summary.json").read_text())
    assert "eight_high" in report["profiles"]
    expected = {"rattle-window": report["host"], "over/viewer/table/books.sqlite3": report["inputs"]["over"]}
    lines = (source / "versions.txt").read_text().splitlines()
    for arm in ("on", "off"):
        name = arm + "/desktop"
        expected[name], = [line.split("  ", 1)[0] for line in lines if line.endswith("/" + name)]
        bundle = source / arm / "over"
        assert (bundle / "book-software").samefile(source / name)
        for item in ("viewer/table/books.sqlite3", "book-demo", "book-grid.rshb", "index-format.txt", "rattle-frame"):
            assert (bundle / item).samefile(source / "over" / item)
    for item in ("book-demo", "book-grid.rshb", "index-format.txt", "rattle-frame"):
        expected["over/" + item] = digest(source / "over" / item)
    assert expected["on/desktop"] != expected["off/desktop"]
    for name, value in expected.items():
        if digest(source / name) != value:
            raise ValueError(f"changed pressure input {name}")
    return expected


def quiet(attempts=60):
    samples = []
    for _ in range(attempts):
        total, idle = cpu()
        time.sleep(2)
        end, rest = cpu()
        samples.append(100 * (1 - (rest - idle) / max(1, end - total)))
        if len(samples) >= 2 and max(samples[-2:]) <= 12:
            return samples
    raise TimeoutError(f"host stayed busy for {2 * attempts} seconds")


def benchmark(source, run, rounds):
    verify_output(run)
    plan = list(schedule(rounds))
    expected = inputs(source)
    for name in ("rattle-window", "on", "off", "over"):
        (run / name).symlink_to(source / name)
    groups = run_pairs(run, plan)
    assert inputs(source) == expected
    report = dict(rounds=rounds, inputs=expected, profiles=summarize(groups, rounds))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


def run_pairs(run, plan, attempts=60):
    groups = []
    for index in range(0, len(plan), 2):
        samples = quiet(attempts)
        (run / f"load-{index // 2}.json").write_text(json.dumps(samples) + "\n")
        with devices(run):
            for i in (index, index + 1):
                groups.append(launch(run, i, plan[i]))
                print("PASS", *plan[i], flush=True)
    return groups


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
