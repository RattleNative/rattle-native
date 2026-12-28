"""Compare simultaneous searches in isolated groups of visible SDL windows."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).parent))
from cache_limit import LARGE_ROWS, action, fixture
from cache_window import Session, reference
from cache_windows import focus, snapshot
from cache_worker import build
from latency_driver import devices, send, verify_output, wait_for_page
from table_paging import cpu, digest


PROFILES = {"four": ("over",) * 4, "eight": ("over",) * 8, "mixed": ("over", "budget") * 4}
TERMS = ("地", "圖", "地圖")
SWEEP = {"12m": 12, "13m": 13, "14m": 14, "uncapped": None}
SCALE = ("over", "short", "regular")
COLD = ("sameon", "sameoff", "timed", "open")
WINDOWS = {"two": 2, "four": 4, "eight": 8}
MIB = 1024 * 1024
DENSE_VARIANTS = ("index", "match", "bitmap")
DENSE_ARMS = tuple("dense-" + v for v in DENSE_VARIANTS)
SCAN_ARMS = DENSE_ARMS + ("raw-index", "raw-sort", "raw-match", "trace-index", "trace-sort")
SCAN_LIMIT_NS = 5_000_000_000


def shapes_for(profile, level):
    if level in COLD:
        return ("short",) * WINDOWS[profile]
    if level in SCALE:
        return (level,) * WINDOWS[profile]
    return PROFILES[profile]


def allowance_mib(level):
    if level == "open":
        return None
    if level in SCALE or level in COLD:
        return 12.5
    return {"normal": None, "high": 12, **SWEEP}[level]


def schedule(rounds):
    if rounds not in (2, 4, 6, 8):
        raise ValueError("expected 2, 4, 6 or 8 rounds")
    cases = [(profile, level) for profile in PROFILES for level in ("normal", "high")]
    for trial in range(rounds):
        for profile, level in (cases if trial % 2 == 0 else reversed(cases)):
            for arm in (("off", "on") if trial % 2 == 0 else ("on", "off")):
                yield trial, profile, level, arm


def counters(group):
    def fields(name):
        return {k: int(v) for k, v in (s.split() for s in (group / name).read_text().splitlines())}
    stats = fields("memory.stat")
    some, full = (group / "memory.pressure").read_text().splitlines()
    return dict(current=int((group / "memory.current").read_text()),
                peak=int((group / "memory.peak").read_text()),
                refault_file=stats.get("workingset_refault_file"),
                events=fields("memory.events"), some_us=int(some.split("total=")[1]),
                full_us=int(full.split("total=")[1]),
                **{k: stats[k] for k in ("anon", "kernel", "shmem", "file", "pgscan", "pgsteal")})


def private_scope(unit):
    path, = Path("/proc/self/cgroup").read_text().splitlines()
    group = Path("/sys/fs/cgroup") / path.removeprefix("0::/")
    if not (unit.startswith("rtn-pressure-") and unit.endswith(".scope") and group.name == unit
            and (group / "cgroup.procs").read_text().split() == [str(os.getpid())]
            and int((group / "memory.max").read_text()) == 1024 * MIB
            and int((group / "memory.swap.max").read_text()) == 0
            and (group / "memory.high").read_text().strip() == "max"):
        raise RuntimeError("expected an empty, bounded user scope dedicated to this group")
    return group


def result(lines, step, gate, stamp, presented, shape, count=100):
    barrier, = [s.split() for s in lines if s.startswith("barrier ")]
    span, = [s.split() for s in lines if s.startswith("span ")]
    _, index, generation, start, end, cpu_ns = span
    assert int(index) == step and barrier == ["barrier", index, generation]
    for stage in ("queued", "expedited", "start", "applied"):
        prefix = f"query {stage} "
        values = [s for s in lines if s.startswith(prefix)]
        if stage == "queued":
            values = values[-1:]
        assert values == [prefix + generation], lines
    after = lines[lines.index("query applied " + generation):]
    assert f"page 0 {count} 24 0" in after
    via, = [s.split()[-1] for s in after if s.startswith("query state ")]
    label = action(shape, "adaptive", "cold" if step == 1 else "warm", lines)
    start, end = int(start), int(end)
    assert gate <= start < end <= min(stamp, presented) and int(cpu_ns) > 0
    return dict(shape=shape, action=label, via=via, start=start, end=end,
                cpu_ms=int(cpu_ns)/1e6, worker_ms=(end-start)/1e6,
                submit_ms=(stamp-gate)/1e6, present_ms=(presented-gate)/1e6)


def overlap(samples):
    shared = min(s["end"] for s in samples) - max(s["start"] for s in samples)
    assert shared > 0, "workers did not overlap"
    return shared / 1e6


def queue(window, step, term):
    focus(window)
    window.offset = window.log.stat().st_size
    keys = ["-M", "ctrl", "-k", "a", "-m", "ctrl"] if step > 1 else []
    send("wtype", "-s", "30", "-k", "Tab", "-s", "15", *keys, term, "-s", "15", "-k", "Return", "-s", "30")
    window.events.extend(["tab"] + (["edit select"] if keys else []) + ["edit commit " + term, "edit submit"])
    for _ in range(300):
        if f"barrier {step} " in window.log.read_text():
            return
        assert window.proc.poll() is None
        time.sleep(.01)
    raise TimeoutError(window.log)


def point(slot):
    return 840 * (slot % 4), 600 * (slot // 4)


def exercise(run, unit, trial, profile, level, arm):
    verify_output(run)
    allowance = allowance_mib(level)
    terms = TERMS * 3 if level in SWEEP or level in SCALE else TERMS
    if level in COLD:
        terms = ("a",) if arm in DENSE_ARMS else TERMS[:1]
    group = private_scope(unit)
    folder = run / f"{trial}-{profile}-{level}-{arm}"
    folder.mkdir()
    os.environ["RTN_TEST_GATES"] = str(folder)
    shapes = shapes_for(profile, level)
    windows, waves = [], []
    with ExitStack() as stack:
        for i, shape in enumerate(shapes):
            # Only the mixed profile pins its estimate-only peers to off.
            fixtures = run / ("off" if shape == "budget" else arm) / shape
            if level in ("sameon", "sameoff"):
                fixtures = run / level / arm / shape
            window = Session(fixtures, run, "adaptive", trial, None, f"{profile}-{level}-{arm}-{i}")
            windows.append(stack.enter_context(window.opened()))
            x, y = point(i)
            send("swaymsg", "-q", f"[pid={window.proc.pid}] move position {x} {y}")
        assert len({w.edit.stat().st_ino for w in windows}) == len(windows)
        initial = snapshot(windows, len(windows))
        ceiling = None
        try:
            for step, term in enumerate(terms, 1):
                for window in windows:
                    queue(window, step, term)
                if step == 1 and allowance is not None:
                    # Leave a fixed file-cache and allocation allowance per window.
                    usage = counters(group)
                    ceiling = sum(usage[k] for k in ("anon", "kernel", "shmem")) + int(len(windows) * allowance * MIB)
                    assert 0 < ceiling < 1024 * MIB
                    if level == "high":
                        assert ceiling < usage["current"] < 1024 * MIB
                    (group / "memory.high").write_text(str(ceiling))
                    assert int((group / "memory.high").read_text()) == ceiling
                before = counters(group)
                ticks, idle = cpu()
                gate = time.monotonic_ns()
                (folder / f"go-{step}").touch()
                samples = []
                deadline = gate + SCAN_LIMIT_NS if level == "timed" and arm in SCAN_ARMS else None
                recovery = None
                for window, shape in zip(windows, shapes, strict=True):
                    args = window.log, window.proc, window.offset, "query applied "
                    try:
                        page = wait_for_page(*args, attempts=3000, deadline=deadline)
                    except TimeoutError:
                        if deadline is None:
                            raise
                        # A throttled sorter can stall the whole group. Lift only
                        # this test's soft limit and still verify images and joins.
                        recovery = dict(at=time.monotonic_ns(), counters=counters(group))
                        (group / "memory.high").write_text("max")
                        deadline = None
                        page = wait_for_page(*args, attempts=3000)
                    count = LARGE_ROWS if arm in DENSE_ARMS else 100
                    samples.append(result(page[0], step, gate, *page[1:], shape, count))
                stop, rest = cpu()
                after = counters(group)
                busy = 100 * (1 - (rest-idle)/max(1, stop-ticks))
                waves.append(dict(step=step, gate=gate, before=before, after=after, busy_pct=busy,
                                  overlap_ms=overlap(samples), samples=samples,
                                  memory=snapshot(windows, len(windows))))
                if recovery is not None:
                    waves[-1]["recovery"] = recovery
        finally:
            if ceiling is not None:
                (group / "memory.high").write_text("max")
        for i, window in enumerate(windows):
            x, y = point(i)
            image = folder / f"{i}.png"
            send("grim", "-g", f"{x},{y} 840x600", image)
            pixels = subprocess.check_output(["magick", image, "-depth", "8", "RGB:-"], timeout=10)
            assert pixels == reference(window.fixtures, run, tuple(window.events)), image
    assert snapshot(windows, 0) == []
    final = counters(group)
    assert not any(final["events"][key] for key in ("max", "oom", "oom_kill"))
    high = sum(w["after"]["events"]["high"] - w["before"]["events"]["high"] for w in waves)
    reclaimed = sum(w["after"]["pgsteal"] - w["before"]["pgsteal"] for w in waves)
    # A looser sweep limit may never bind. Record that outcome.
    if allowance is None:
        assert high == 0, high
    elif allowance == 12:
        assert high > 0 and reclaimed > 0, (high, reclaimed)
    report = dict(trial=trial, profile=profile, level=level, arm=arm, ceiling=ceiling,
                  initial=initial, waves=waves, final=final)
    if level in SWEEP or level in SCALE or level in COLD:
        report.update(terms=terms, allowance_mib=allowance,
                      at_limit=usage if allowance is not None else None)
    (folder / "group.json").write_text(json.dumps(report, indent=2) + "\n")


def metrics(group, phases=("first", "second", "last")):
    shapes = shapes_for(group["profile"], group["level"])
    initial = group["initial"]
    waves = group["waves"]
    assert [wave["step"] for wave in waves] == list(range(1, len(phases) + 1))
    assert len(initial) == len(shapes)
    pids = [(s["host"]["pid"], s["producer"]["pid"]) for s in initial]
    assert len({p for pair in pids for p in pair}) == 2 * len(shapes)
    out = {}
    for wave, phase in zip(waves, phases, strict=True):
        samples = wave["samples"]
        assert tuple(s["shape"] for s in samples) == shapes
        assert [(s["host"]["pid"], s["producer"]["pid"]) for s in wave["memory"]] == pids
        assert overlap(samples) == wave["overlap_ms"]
        out[phase + "_all_ms"] = max(s["present_ms"] for s in samples)
        for kind in set(shapes):
            subset = [s for s in samples if s["shape"] == kind]
            for key in ("worker_ms", "cpu_ms", "present_ms"):
                out[f"{phase}_{kind}_{key}"] = median(s[key] for s in subset)
        for role in ("host", "producer"):
            out[f"{phase}_{role}_kib"] = sum(
                now[role]["private_kib"] - start[role]["private_kib"]
                for now, start in zip(wave["memory"], initial, strict=True))
    for key in ("pgsteal", "some_us", "full_us"):
        out[key] = sum(w["after"][key] - w["before"][key] for w in waves)
    out["high"] = sum(w["after"]["events"]["high"] - w["before"]["events"]["high"] for w in waves)
    out["busy_pct"] = median(w["busy_pct"] for w in waves)
    out["polls"] = sum(s["via"] == "poll" for wave in waves for s in wave["samples"])
    return out


def paired(rows):
    values = {arm: [row[arm] for row in rows] for arm in ("off", "on")}
    values["on_minus_off"] = [{key: row["on"][key] - row["off"][key] for key in row["on"]}
                              for row in rows]
    return {arm: {k: round(median(row[k] for row in samples), 3) for k in samples[0]}
            for arm, samples in values.items()}


def summarize(groups, rounds):
    keys = [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups]
    assert keys == list(schedule(rounds))
    data = dict(zip(keys, map(metrics, groups), strict=True))
    result = {}
    for profile in PROFILES:
        for level in ("normal", "high"):
            result[f"{profile}_{level}"] = paired([
                {arm: data[t, profile, level, arm] for arm in ("off", "on")} for t in range(rounds)])
    return result


def launch(run, index, case):
    unit = f"rtn-pressure-{run.name}-{index}.scope"
    env = dict(os.environ, XDG_RUNTIME_DIR=os.environ["RTN_TEST_RUNTIME_DIR"],
               DBUS_SESSION_BUS_ADDRESS=os.environ["RTN_TEST_BUS"])
    subprocess.run(["systemd-run", "--user", "--scope", "--quiet", "--unit=" + unit,
                    "-p", "MemoryMax=1G", "-p", "MemorySwapMax=0", "env", f"XDG_RUNTIME_DIR={run}",
                    "DBUS_SESSION_BUS_ADDRESS=" + os.environ["DBUS_SESSION_BUS_ADDRESS"],
                    sys.executable, "-BI", __file__, "--group", run, unit, *map(str, case)],
                   check=True, env=env)
    return json.loads((run / "-".join(map(str, case)) / "group.json").read_text())


def benchmark(source, run, rounds):
    verify_output(run)
    plan = list(schedule(rounds))
    original = digest(source / "viewer/table/books.sqlite3")
    build(run, Path(__file__).with_suffix(".c"))
    with (run / "versions.txt").open("a") as hashes:
        print(f"{digest(Path(__file__))}  {__file__}", file=hashes)
    inputs = {}
    for shape in ("over", "budget"):
        fixture(source, run / shape, shape)
        inputs[shape] = digest(run / shape / "viewer/table/books.sqlite3")
        for arm in ("on", "off"):
            folder = run / arm / shape
            folder.mkdir()
            for name in ("book-demo", "book-grid.rshb", "index-format.txt", "viewer", "rattle-frame"):
                (folder / name).symlink_to(run / shape / name)
            (folder / "book-software").symlink_to(run / arm / "desktop")
    groups = []
    with devices(run):
        for index, case in enumerate(plan):
            groups.append(launch(run, index, case))
            print("PASS", *case, flush=True)
    assert digest(source / "viewer/table/books.sqlite3") == original
    for shape, value in inputs.items():
        assert digest(run / shape / "viewer/table/books.sqlite3") == value
    report = dict(rounds=rounds, books=original, inputs=inputs, host=digest(run / "rattle-window"),
                  profiles=summarize(groups, rounds))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    if sys.argv[1] == "--group":
        exercise(Path(sys.argv[2]), sys.argv[3], int(sys.argv[4]), *sys.argv[5:])
    else:
        benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
