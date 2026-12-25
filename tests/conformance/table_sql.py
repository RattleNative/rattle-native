"""Profile the synthetic Book query with a test-only SQLite observer."""
import argparse
from contextlib import closing
import csv
import json
from pathlib import Path
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from table_paging import Table, check, cpu, describe, digest, header, rule, timeout


def controls(db, folder, rounds):
    # Standalone alternatives, not additive phases. Keep the FTS expression
    # bound and consume the same ordered prefix in each sort experiment.
    match = "FROM rsh_fts_records WHERE rsh_fts_records MATCH ?1"
    terms = ('"book 0"',)
    by_id = f"FROM records WHERE id IN (SELECT rowid {match})"
    joined = ("FROM records JOIN rsh_fts_records ON records.id=rsh_fts_records.rowid "
              "WHERE rsh_fts_records MATCH ?1")
    queries = {"fts": "SELECT count(*) " + match}
    for name, source in [("in", by_id), ("join", joined)]:
        queries[name] = "SELECT count(*) " + source
        query = "SELECT id,f0_author,f1_pages,f2_title " + source + " ORDER BY f1_pages DESC,f2_title,position"
        queries[name + "_sort"] = query
        queries[name + "_top"] = query + " LIMIT 24"
    plans = {name: [row[3] for row in db.execute("EXPLAIN QUERY PLAN " + sql, terms)]
             for name, sql in queries.items()}
    (folder / "plans.json").write_text(json.dumps(plans, indent=2) + "\n")
    times = {name: [] for name in queries}
    cpu_times = {name: [] for name in queries}
    for trial in range(rounds + 1):
        results = {}
        for name in (reversed(queries) if trial % 2 else queries):
            cpu_start = time.thread_time_ns()
            start = time.perf_counter_ns()
            with closing(db.execute(queries[name], terms)) as cursor:
                results[name] = cursor.fetchmany(24)
            if trial:
                times[name].append((time.perf_counter_ns() - start) / 1e6)
                cpu_times[name].append((time.thread_time_ns() - cpu_start) / 1e6)
        assert results["fts"] == results["in"] == results["join"] == [(99999,)]
        assert results["in_sort"] == results["join_sort"] == results["in_top"] == results["join_top"]
    return {k: dict(wall=describe(v), cpu=describe(cpu_times[k])) for k, v in times.items()}


def session(run, folder, exe, records, rounds):
    folder.mkdir()
    log = folder / "worker.log"
    bundle = (run / "book-grid.rshb").read_bytes()
    with tempfile.TemporaryDirectory(dir=folder) as work, log.open("wb") as trace:
        cmd = [exe, run / "viewer/table/books.sqlite3", (run / "index-format.txt").read_text().strip(),
               Path(work) / "edit", "--async-queries", "--live", str(len(bundle))]
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=trace)
        try:
            signal.alarm(120)
            proc.stdin.write(bundle)
            proc.stdin.flush()
            view = Table(proc, log)
            view.send("tab", "edit commit Book 0", "edit submit", *header(730), *header(730),
                      *header(200, "-shift"), *rule(730, ">=10"), *rule(560, "Ada"))
            view.settle()
            check(view, records, 0)
            last = len(records) - 8
            for _ in range(rounds + 1):
                for command, target in [("end", last), ("wheel 196,180 -4096", last - 86),
                                        ("home", 0), ("wheel 196,180 4096", 86)]:
                    view.send(command)
                    view.settle()
                    check(view, records, target)
            proc.stdin.close()
            assert proc.wait(timeout=5) == 0
        finally:
            signal.alarm(0)
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)

    # Ignore cancelled reads, speculative work and the warm-up sequence.
    samples = {}
    applied = []
    for line in log.read_text().splitlines():
        if line.startswith("sql "):
            _, generation, rows, first, rest, cpu_first, cpu_rest, sorts, steps, limited = line.split()
            samples[generation] = dict(rows=int(rows), first_ms=int(first)/1e6, rest_ms=int(rest)/1e6,
                                       first_cpu_ms=int(cpu_first)/1e6, rest_cpu_ms=int(cpu_rest)/1e6,
                                       sorts=int(sorts), vm_steps=int(steps), limited=int(limited))
        elif line.startswith("paging applied "):
            _, _, generation, target = line.split()
            applied.append(dict(target=int(target), **samples[generation]))
    assert [row["target"] for row in applied] == [last, last - 86, 0, 86] * (rounds + 1)
    assert all(r["rows"] >= 24 and r["vm_steps"] > 0 for r in applied)
    return applied[4:]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--rounds", type=int, default=6)
    args = parser.parse_args()
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    signal.signal(signal.SIGALRM, timeout)
    run = args.fixtures.resolve()
    source = run / "viewer/table/books.sqlite3"
    original = digest(source)
    out = Path(tempfile.mkdtemp(prefix="sql.", dir=run))
    print("SQL evidence:", out, flush=True)
    tick, idle = cpu()
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as db:
        records = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records WHERE f2_title LIKE 'Book 0%' "
            "AND f1_pages>=10 AND f0_author='Ada' ORDER BY f1_pages DESC,f2_title,position")]
        assert len(records) == 90000
        summary = dict(books=original, sqlite=sqlite3.sqlite_version, controls_ms=controls(db, out, args.rounds))
    builds = {"current": args.observer.resolve()}
    if args.baseline:
        builds["baseline"] = args.baseline.resolve()
    # Balance execution order across two independent sessions per build.
    with (out / "events.csv").open("w") as stream:
        writer = None
        for name in builds:
            summary[name] = dict(observer=digest(builds[name]))
        for batch in range(2):
            for name in (reversed(builds) if batch else builds):
                for sample in session(run, out / f"{name}-{batch}", builds[name], records, args.rounds):
                    row = dict(build=name, batch=batch, **sample)
                    if writer is None:
                        writer = csv.DictWriter(stream, fieldnames=list(row))
                        writer.writeheader()
                    writer.writerow(row)
    end, rest = cpu()
    summary["busy_pct"] = round(100 * (1 - (rest - idle) / (end - tick)), 2)
    with (out / "events.csv").open() as stream:
        data = list(csv.DictReader(stream))
    for name in builds:
        for key in ("first_ms", "rest_ms", "first_cpu_ms", "rest_cpu_ms", "rows", "vm_steps", "sorts", "limited"):
            summary[name][key] = describe([float(r[key]) for r in data if r["build"] == name])
    assert digest(source) == original
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
