"""Untimed checks and opt-in producer timings on the staged synthetic Book fixture."""
import argparse
from contextlib import closing
import csv
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import platform
import signal
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from software_driver import Table, header, rule


def timeout(*_):
    raise TimeoutError("table producer did not respond")


def cpu():
    # Guest time is already included in user and nice.
    ticks = list(map(int, Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
    return sum(ticks), ticks[3] + ticks[4]


def ms(start):
    return round((time.perf_counter_ns() - start) / 1e6, 4)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def check(view, records, first):
    assert view.rows() == records[first:first + 8], (first, view.rows())
    assert f"{first + 1}–{first + 8} of {len(records)}" in view.frame


def move(view, trace, command, records, first):
    # Normal demo protocol, including the host's approximately 16 ms poll.
    start = time.perf_counter_ns()
    pending = "query-pending" in view.send(command)
    response = ms(start)
    polls = 0
    while "query-pending" in view.frame:
        time.sleep(.016)
        view.send("poll")
        polls += 1
    settled = ms(start)
    lines = trace.read()
    assert "failed " not in lines
    if "prefetch used " in lines:
        path = "in-flight" if pending else "ready"
    elif "paging requested " in lines:
        path = "demand"
    else:
        path = "resident"
    check(view, records, first)
    return dict(command=command, first=first, path=path, response_ms=response,
                settled_ms=settled, polls=polls)


def cancel(view, trace, records):
    # The worker is already warm. Wait for its start, then give it 2 ms.
    # Record the observation delay separately from the first restored frame.
    assert "query-pending" in view.send("end")
    lines = trace.read()
    generation, = [s.split()[2] for s in lines.splitlines() if s.startswith("paging requested ")]
    while f"query start {generation}\n" not in lines:
        time.sleep(.0002)
        lines += trace.read()
    time.sleep(.002)
    start = time.perf_counter_ns()
    assert "query-pending" not in view.send("clear")
    response = ms(start)
    while True:
        lines += trace.read()
        if f"query discarded {generation} " in lines:
            outcome = "interrupted" if f"query discarded {generation} SQLite interrupted" in lines else "discarded"
            break
        if f"query ready {generation}\n" in lines:
            outcome = "already ready"
            break
        time.sleep(.0002)
    elapsed = ms(start)
    check(view, records, 0)
    return dict(command="cancel", first=0, path=outcome, response_ms=response,
                settled_ms=None, polls=0, observed_ms=elapsed if outcome != "already ready" else None)


def exercise(args, run, source, exe, out, name, setup, clause, trial):
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as db:
        query = "SELECT id,f2_title,f0_author,f1_pages FROM records " + clause
        records = [tuple(map(str, row)) for row in db.execute(query)]
    assert len(records) > 200
    bundle = (run / "book-grid.rshb").read_bytes()
    log = out / "events.log"
    version = (run / "index-format.txt").read_text().strip()
    samples = []
    with tempfile.TemporaryDirectory(dir=out) as work, log.open("wb") as writer, log.open() as trace:
        cmd = [exe, source, version, Path(work) / "edit", "--async-queries", "--live", str(len(bundle))]
        child = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=writer)
        try:
            signal.alarm(90)
            child.stdin.write(bundle)
            child.stdin.flush()
            view = Table(child, log)
            if setup:
                view.send(*setup)
                view.settle()
            check(view, records, 0)
            trace.read()
            last = len(records) - 8
            move(view, trace, "end", records, last)
            move(view, trace, "home", records, 0)
            signal.alarm(120)
            tick, idle = cpu()
            load = os.getloadavg()[0]
            actions = [("end", last)] + [("pageup", last - i * 8) for i in range(1, 13)] + [("home", 0)]
            batch = []
            for command, first in actions:
                time.sleep(args.gap_ms / 1000)
                batch.append(move(view, trace, command, records, first))
            batch.append(cancel(view, trace, records))
            end_tick, end_idle = cpu()
            busy = round(100 * (1 - (end_idle - idle) / max(1, end_tick - tick)), 2)
            for row in batch:
                samples.append(dict(case=name, trial=trial, load1=load, busy_pct=busy, **row))
            child.stdin.close()
            assert child.wait(timeout=10) == 0
        finally:
            signal.alarm(0)
            if child.poll() is None:
                child.kill()
                child.wait(timeout=5)
    assert log.read_text().endswith("query joined\n")
    return samples


def describe(values):
    if not values:
        return None
    return dict(n=len(values), median=round(statistics.median(values), 3),
                p95=sorted(values)[math.ceil(len(values) * .95) - 1])


def summarize(rows):
    pages = [r for r in rows if r["command"] == "pageup"]
    misses = [r for r in pages if r["path"] != "resident"]
    cancelled = [r for r in rows if r["command"] == "cancel"]
    paths = {key: sum(r["path"] == key for r in pages) for key in ("resident", "ready", "in-flight", "demand")}
    return dict(paths=paths, ready_per_refill=paths["ready"] / len(misses) if misses else None,
                end_ms=describe([r["settled_ms"] for r in rows if r["command"] == "end"]),
                scroll_response_ms=describe([r["response_ms"] for r in pages]),
                scroll_ms=describe([r["settled_ms"] for r in pages]),
                refill_ms=describe([r["settled_ms"] for r in misses]),
                cancel_ms=describe([r["response_ms"] for r in cancelled]),
                interrupted_ms=describe([r["observed_ms"] for r in cancelled if r["path"] == "interrupted"]),
                busy_pct=describe([r["busy_pct"] for r in cancelled]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("--producer", type=Path)
    parser.add_argument("--baseline", type=Path, help="alternate with a compatible earlier producer")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--gap-ms", type=int, default=33)
    args = parser.parse_args()
    if not (1 <= args.rounds <= 100 and 0 <= args.gap_ms <= 1000):
        parser.error("expected 1–100 rounds and a gap of 0–1000 ms")
    signal.signal(signal.SIGALRM, timeout)
    run = args.fixtures.resolve()
    source = run / "viewer/table/books.sqlite3"
    exe = (args.producer or run / "book-software").resolve()
    original = digest(source)
    builds = {"current": exe}
    if args.baseline:
        builds["baseline"] = args.baseline.resolve()
    out = Path(tempfile.mkdtemp(prefix="depth.", dir=run))
    print(f"Paging evidence: {out}", flush=True)
    summary = dict(rounds=args.rounds, gap_ms=args.gap_ms, poll_ms=16, cpus=os.cpu_count(),
                   platform=platform.platform(), sqlite=sqlite3.sqlite_version,
                   producers={key: digest(path) for key, path in builds.items()},
                   books=original, bundle=digest(run / "book-grid.rshb"), cases={})
    order = "ORDER BY f1_pages DESC,f2_title,position"
    sort = [*header(730), *header(730), *header(200, "-shift")]
    cases = [("position", [], "ORDER BY position"), ("sorted", sort, order)]
    for label, limit in [("combined", 10), ("narrow", 95)]:
        setup = ["tab", "edit commit Book 0", "edit submit", *sort, *rule(730, f">={limit}"), *rule(560, "Ada")]
        clause = f"WHERE f2_title LIKE 'Book 0%' AND f1_pages>={limit} AND f0_author='Ada' " + order
        cases.append((label, setup, clause))
    with (out / "events.csv").open("w") as output:
        csv_out = csv.DictWriter(output, fieldnames="build case trial load1 busy_pct command first path response_ms settled_ms polls observed_ms".split())
        csv_out.writeheader()
        grouped = {key: {case: [] for case, _, _ in cases} for key in builds}
        for trial in range(1, args.rounds + 1):
            for name, setup, clause in cases:
                for key in (list(builds) if trial % 2 else list(reversed(builds))):
                    folder = out / f"{trial}-{name}-{key}"
                    folder.mkdir()
                    rows = exercise(args, run, source, builds[key], folder, name, setup, clause, trial)
                    csv_out.writerows(dict(build=key, **row) for row in rows)
                    output.flush()
                    grouped[key][name].extend(rows)
                    print(trial, name, key, "CPU busy", rows[0]["busy_pct"], flush=True)
        for key, data in grouped.items():
            summary["cases"][key] = {case: summarize(rows) for case, rows in data.items()}
    assert digest(source) == original
    print(json.dumps(summary["cases"], indent=2))
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
