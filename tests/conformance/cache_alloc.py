"""Compare producer heap requests, resident private pages and SQLite usage."""
from contextlib import closing
import csv
import json
import os
from pathlib import Path
import sqlite3
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_limit import action, fixture
from table_filter import private_kib, producer, settle
from table_paging import cpu, digest


SHAPES = ("over", "budget", "exact", "flat")
RELEASE = {"none": 3, "rattle": 1, "glibc": 2}
MODES = ("default", "adaptive")
METRICS = ("live", "peak", "blocks", "freed", "sqlite", "reader", "libc_used",
           "libc_free", "libc_mapped", "private_kib")


def samples(lines, step, release):
    records = [list(map(int, line.split()[1:])) for line in lines if line.startswith("allocation ")]
    phases = [] if release == "control" else [0]
    if step == 32 and phases:
        phases.append(RELEASE[release])
    assert [r[:2] for r in records] == [[step, phase] for phase in phases], records
    return [dict(zip(METRICS, r[2:], strict=True)) for r in records]


def validate(row):
    shape, mode = row["shape"], row["mode"]
    counts = {"exact": (64, 0), "over": (63, 63)}
    expected = counts.get(shape, (0, 0)) if mode == "adaptive" else (0, 0)
    assert (row["blocks"], row["freed"]) == expected, row
    assert 0 < row["live"] <= row["peak"] and min(row["reader"], row["sqlite"]) > 0, row


def session(run, shape, trial, mode, release, expected, writer):
    work = run / shape
    exe = run / ("control" if release == "control" else "probe") / "desktop"
    log = run / f"{shape}-{trial}-{release}-{mode}.log"
    os.environ["RTN_TEST_RELEASE"] = release
    setting = None if mode == "default" else mode
    with producer(work, work / "viewer/table/books.sqlite3", exe, log, setting) as (view, reader):
        pid = view.proc.pid
        initial = private_kib(pid)
        for step in range(1, 34):
            offset = log.stat().st_size
            term = ("地", "圖", "地圖")[(step - 1) % 3]
            view.send("tab", "edit select", "edit commit " + term, "edit submit")
            settle(view, reader)
            assert view.rows() == expected, log
            growth = private_kib(pid) - initial
            lines = log.read_bytes()[offset:].decode().splitlines()
            assert "page 0 100 24 0" in lines, log
            label = action(shape, mode, "cold" if step == 1 else "warm", lines)
            records = samples(lines, step, release)
            for index, stats in enumerate(records or [{}]):
                row = dict(shape=shape, trial=trial, mode=mode, release=release, step=step,
                           phase="after" if index else "result", action=label, **stats)
                if stats:
                    validate(row)
                # At step 32 only the final snapshot corresponds to the published frame.
                if index + 1 >= len(records):
                    row["frame_growth_kib"] = growth
                writer.writerow(row)
    assert not Path(f"/proc/{pid}").exists()


def release_effect(by_key, shape, release, rounds):
    # Compute changes within one process first, then subtract the default
    # response. A libc trim can release pages in both policies equally.
    changes = {mode: [] for mode in MODES}
    for trial in range(rounds):
        for mode in MODES:
            key = (shape, release, trial, mode, 32)
            before, after = by_key[key + ("result",)], by_key[key + ("after",)]
            for col in ("live", "blocks", "freed", "sqlite", "reader"):
                assert before[col] == after[col], (key, col)
            changes[mode].append(int(before["private_kib"]) - int(after["private_kib"]))
    extra = [a - b for a, b in zip(changes["adaptive"], changes["default"], strict=True)]
    return dict(default=median(changes["default"]), adaptive=median(changes["adaptive"]),
                difference=median(extra))


def paired(rows, rounds):
    by_key = {(r["shape"], r["release"], int(r["trial"]), r["mode"], int(r["step"]), r["phase"]): r
              for r in rows}
    assert len(by_key) == len(rows) == len(SHAPES) * rounds * 2 * (33 + 34 * len(RELEASE))
    result = {}
    for shape in SHAPES:
        result[shape] = {}
        for release in ("control", *RELEASE):
            series = {}
            for step in range(1, 34):
                phases = ("result", "after") if step == 32 and release != "control" else ("result",)
                for phase in phases:
                    deltas = []
                    for trial in range(rounds):
                        default, adaptive = [by_key[shape, release, trial, mode, step, phase] for mode in MODES]
                        keys = [] if release == "control" else list(METRICS)
                        if phase == phases[-1]:
                            keys.append("frame_growth_kib")
                        delta = {key: int(adaptive[key]) - int(default[key]) for key in keys}
                        deltas.append(delta)
                    if step in (1, 2, 32, 33):
                        series[f"{step}-{phase}"] = {key: median(d[key] for d in deltas) for key in keys}
            if release != "control":
                series["reclaimed_kib"] = release_effect(by_key, shape, release, rounds)
            result[shape][release] = series
    return result


def main():
    source, run = map(Path, sys.argv[1:3])
    rounds = int(sys.argv[3])
    if not 2 <= rounds <= 8 or rounds % 2:
        raise ValueError("expected 2, 4, 6 or 8 rounds")
    books = source / "viewer/table/books.sqlite3"
    original = digest(books)
    inputs = {}
    start, idle = cpu()
    path = run / "allocations.csv"
    with path.open("w", newline="") as stream:
        fields = "shape trial mode release step phase action frame_growth_kib".split() + list(METRICS)
        writer = csv.DictWriter(stream, fieldnames=fields)
        writer.writeheader()
        for shape in SHAPES:
            work = run / shape
            fixture(source, work, shape)
            db = work / "viewer/table/books.sqlite3"
            inputs[shape] = digest(db)
            with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
                matches = conn.execute("SELECT id,f2_title,f0_author,f1_pages FROM records "
                                       "WHERE instr(f3_z00,'地圖') ORDER BY position").fetchall()
                assert len(matches) == 100
                expected = [tuple(map(str, row)) for row in matches[:8]]
            for trial in range(rounds):
                order = ("control", *RELEASE)
                for release in (order if trial % 2 == 0 else reversed(order)):
                    for mode in (MODES if trial % 2 == 0 else reversed(MODES)):
                        session(run, shape, trial, mode, release, expected, writer)
                stream.flush()
                print(f"PASS {shape} round {trial}", flush=True)
            assert inputs[shape] == digest(db)
    assert original == digest(books)
    end, rest = cpu()
    with path.open(newline="") as stream:
        results = paired(list(csv.DictReader(stream)), rounds)
    report = dict(rounds=rounds, books=original, inputs=inputs, paired_delta=results,
                  busy_pct=round(100 * (1 - (rest - idle) / max(1, end - start)), 2))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
