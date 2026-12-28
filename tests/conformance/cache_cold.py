"""Separate identical-binary repeats from instrumented first searches."""
from concurrent.futures import ThreadPoolExecutor
from itertools import product
from pathlib import Path
from statistics import median
import time
import json
import shutil
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_layout import check_code
from cache_limit import LARGE_ROWS
from cache_pressure import COLD, DENSE_ARMS, MIB, WINDOWS, launch, metrics, paired
from cache_sweep import quiet, schedule
from cache_worker import replace_once
from latency_driver import devices, verify_output
from table_paging import digest


PHASES = ("setup", "allocate", "step", "decode", "retain", "discard", "match", "finish", "release")


def instrument(src):
    # The two staged sources already contain the same release switch. The
    # markers bracketing it are present even when the switch is disabled.
    worker = src / "filter.rt"
    text = replace_once(worker.read_text(), 'unsafe extern "C" {', '''unsafe extern "C" {
    fn cold_register();
    fn cold_phase(next: u64);
    fn cold_report();''')
    text = replace_once(text, '    unsafe { paged_watch(page.source().handle(), generation); }',
                        '''    unsafe { cold_register(); paged_watch(page.source().handle(), generation); cold_phase(0); }''')
    text = replace_once(text, '        if enabled { std::alloc::release_kept(); }',
                        '''        unsafe { cold_phase(8); }
        if enabled { std::alloc::release_kept(); }''')
    text = replace_once(text, '    unsafe { paged_unwatch(page.source().handle(), generation); }',
                        '''    unsafe { cold_phase(9); paged_unwatch(page.source().handle(), generation); cold_report(); }''')
    worker.write_text(text)

    source = src / "sqlite/short.rt"
    text = 'unsafe extern "C" { fn cold_phase(next: u64); }\n' + source.read_text()
    text = replace_once(text, '        let mut pending = Some(Storage::new(layout));',
                        '''        unsafe { cold_phase(1); }
        let mut pending = Some(Storage::new(layout));
        unsafe { cold_phase(0); }''')
    text = replace_once(text, '                if !ok { pending = None; }',
                        '                if !ok { unsafe { cold_phase(5); } pending = None; }')
    text = replace_once(text, '''        while stmt.next()? {
            let id = stmt.integer(0)?;
            let body = self.short_body(&stmt, &mut text)?;
            retain(id, &body);''', '''        loop {
            unsafe { cold_phase(2); }
            if !stmt.next()? { break; }
            unsafe { cold_phase(3); }
            let id = stmt.integer(0)?;
            let body = self.short_body(&stmt, &mut text)?;
            unsafe { cold_phase(4); }
            retain(id, &body);
            unsafe { cold_phase(6); }''')
    text = replace_once(text, '        drop(builder);', '        unsafe { cold_phase(7); }\n        drop(builder);')
    source.write_text(text)


def build(source, run):
    timer = Path(__file__).with_suffix(".c").resolve()
    code, symbols = {}, {}
    for arm in ("on", "off"):
        binary = (source / arm / "short/book-software").resolve(strict=True)
        out = run / arm
        shutil.copytree(binary.parent / "src", out / "src")
        instrument(out / "src")
        subprocess.run(["runtime/rattle/platform/linux/link.sh", out, "src/main.rt", "paging",
                        timer, "--queries"], check=True)
        symbols[arm] = subprocess.check_output(["nm", "-n", out / "desktop"])
        subprocess.run(["objcopy", "-O", "binary", "--only-section=.rattle.text",
                        out / "desktop", out / "code.bin"], check=True)
        code[arm] = (out / "code.bin").read_bytes()
    assert symbols["on"] == symbols["off"]
    return check_code(code["on"], code["off"])


def inputs(source):
    report = json.loads((source / "summary.json").read_text())
    expected = report["inputs"]
    short = report["databases"]["short"]
    assert short["rows"] == LARGE_ROWS
    paths = {"rattle-window": expected["rattle-window"], "short/viewer/table/books.sqlite3": short["sha256"]}
    for arm in ("on", "off"):
        paths[arm + "/short/book-software"] = expected[arm + "/desktop"]
        for name in ("viewer/table/books.sqlite3", "book-demo", "book-grid.rshb", "index-format.txt", "rattle-frame"):
            assert (source / arm / "short" / name).samefile(source / "short" / name)
    for name, value in paths.items():
        if digest(source / name) != value:
            raise ValueError(f"changed scale input {name}")
    return paths


def stage(source, run):
    hashes = inputs(source)
    offset = build(source, run)
    (run / "rattle-window").symlink_to(source / "rattle-window")
    for arm in ("on", "off"):
        # Both slots of each A/A pair use the exact same uninstrumented reader.
        for slot in ("off", "on"):
            (run / ("same" + arm) / slot).mkdir(parents=True)
            (run / ("same" + arm) / slot / "short").symlink_to(source / arm / "short")
        folder = run / arm / "short"
        folder.mkdir()
        for name in ("book-demo", "book-grid.rshb", "index-format.txt", "viewer", "rattle-frame"):
            (folder / name).symlink_to(source / "short" / name)
        (folder / "book-software").symlink_to(run / arm / "desktop")
    return dict(inputs=hashes, switch_offset=offset,
                timed={a: digest(run / a / "desktop") for a in ("on", "off")})


def phases(lines, sample):
    records = [s.split() for s in lines if s.startswith("cold phase ")]
    out = {}
    calls = (2, 1, LARGE_ROWS + 1, LARGE_ROWS, LARGE_ROWS, 1, LARGE_ROWS, 1, 1)
    for i, (name, fields) in enumerate(zip(PHASES, records, strict=True)):
        index, count, wall, cpu, start, longest = map(int, fields[2:])
        assert index == i and count == calls[i]
        assert 0 < longest <= wall and cpu >= 0
        assert sample["start"] <= start < start + longest <= sample["end"]
        out[name] = dict(calls=count, wall_ns=wall, cpu_ns=cpu, max_ns=longest, max_start=start)
    assert sum(r["wall_ns"] for r in out.values()) <= sample["end"] - sample["start"]
    assert sum(r["cpu_ns"] for r in out.values()) <= round(sample["cpu_ms"] * 1e6)
    return out


def observe(run, index, case):
    # The sampler stays outside the measured cgroup. Keep only worker
    # samples inside the recorded span, never barrier or shutdown waits.
    name = "-".join(map(str, case))
    logs = [run / f"adaptive-{name}-{i}.log" for i in range(WINDOWS[case[1]])]
    with ThreadPoolExecutor(max_workers=1) as pool:
        future = pool.submit(launch, run, index, case)
        while not (run / name / "go-1").exists():
            if future.done():
                future.result()
                raise RuntimeError("missing first gate")
            time.sleep(.005)
        paths = []
        for log in logs:
            record, = [s for s in log.read_text().splitlines() if s.startswith("cold tid ")]
            pid, tid = map(int, record.split()[2:])
            paths.append(Path(f"/proc/{pid}/task/{tid}"))
        readings = [[] for _ in paths]
        while not future.done():
            for path, samples in zip(paths, readings, strict=True):
                try:
                    channel = (path / "wchan").read_text().strip()
                    stamp = time.monotonic_ns()
                    _, wait, _ = map(int, (path / "schedstat").read_text().split())
                    samples.append((stamp, channel, wait))
                except (FileNotFoundError, ProcessLookupError):
                    pass  # The process can exit between the two reads.
            time.sleep(.005)
        group = future.result()
    wave, = group["waves"]
    for i, sample in enumerate(wave["samples"]):
        assert int(paths[i].parts[2]) == group["initial"][i]["producer"]["pid"]
        sample["phases"] = phases(logs[i].read_text().splitlines(), sample)
        sample["waits"] = [v for v in readings[i] if sample["start"] <= v[0] <= sample["end"]]
    (run / name / "timing.json").write_text(json.dumps(wave["samples"]) + "\n")
    return group


CASES = tuple(product(("two", "four"), COLD))


def measure(group, *, traced=True):
    wave, = group["waves"]
    level = group["level"]
    assert level in COLD
    assert group["terms"] == (["a"] if group["arm"] in DENSE_ARMS else ["地"])
    if level == "open":
        assert group["ceiling"] is None and group["allowance_mib"] is None
    else:
        base = sum(group["at_limit"][k] for k in ("anon", "kernel", "shmem"))
        assert group["allowance_mib"] == 12.5
        assert group["ceiling"] == base + WINDOWS[group["profile"]] * 25 * MIB // 2
    row = metrics(group, ("first",))
    last = max(wave["samples"], key=lambda s: s["present_ms"])
    row["last_worker_ms"] = last["worker_ms"]
    row["last_after_worker_ms"] = last["present_ms"] - (last["end"] - wave["gate"]) / 1e6
    if traced and level in ("timed", "open"):
        for name in PHASES:
            for clock in ("wall", "cpu"):
                row[f"last_{name}_{clock}_ms"] = last["phases"][name][clock + "_ns"] / 1e6
    return row


def summarize(groups, rounds):
    plan = list(schedule(rounds, CASES))
    assert [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups] == plan
    data = dict(zip(plan, map(measure, groups), strict=True))
    result = {}
    for profile, level in CASES:
        rows = [{arm: data[t, profile, level, arm] for arm in ("off", "on")} for t in range(rounds)]
        if level.startswith("same"):
            # The off/on slot labels have no treatment meaning in A/A.
            deltas = [(r["on"]["first_all_ms"] - r["off"]["first_all_ms"]) * (-1 if t % 2 else 1)
                      for t, r in enumerate(rows)]
            values = dict(second_minus_first_ms=deltas, median_abs_ms=median(map(abs, deltas)))
        else:
            values = paired(rows)
        result[f"{profile}_{level}"] = values
    return result


def benchmark(source, run, rounds):
    verify_output(run)
    plan = list(schedule(rounds, CASES))
    report = stage(source, run)
    groups = []
    for index in range(0, len(plan), 2):
        samples = quiet(300)
        (run / f"load-{index // 2}.json").write_text(json.dumps(samples) + "\n")
        with devices(run):
            for i in (index, index + 1):
                case = plan[i]
                execute = launch if case[2].startswith("same") else observe
                groups.append(execute(run, i, case))
                print("PASS", *case, flush=True)
    assert inputs(source) == report["inputs"]
    report.update(rounds=rounds, profiles=summarize(groups, rounds))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
