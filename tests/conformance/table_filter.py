"""Compare cold and repeated filter queries on synthetic Book session copies."""
import argparse
from contextlib import closing, contextmanager
import csv
import json
import os
from pathlib import Path
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from table_paging import Table, cpu, describe, digest, header, rule, timeout


def cases(db):
    # Independent oracle for the fixture. Its only Book 0 matches are titles.
    steps = [
        ("search", ["tab", "edit commit Book 0"], 0, False, False),
        ("first-number", rule(730, ">=10"), 10, False, False),
        ("narrow", rule(730, ">=95"), 95, False, False),
        ("wide", rule(730, ">=10"), 10, False, False),
        ("sorted", header(200, "-shift"), 10, True, False),
        ("mixed", rule(560, "aDa"), 10, True, True),
        ("mixed-narrow", rule(730, ">=95"), 95, True, True),
        ("mixed-wide", rule(730, ">=10"), 10, True, True),
        ("empty", rule(730, ">5000"), 5001, True, True),
    ]
    for name, events, minimum, ordered, author in steps:
        where = "FROM records WHERE f2_title LIKE 'Book 0%' AND f1_pages>=?"
        if author:
            where += " AND f0_author='Ada'"
        order = "f1_pages DESC,f2_title,position" if ordered else "position"
        count, = db.execute("SELECT count(*) " + where, (minimum,)).fetchone()
        rows = db.execute("SELECT id,f2_title,f0_author,f1_pages " + where +
                          " ORDER BY " + order + " LIMIT 8", (minimum,)).fetchall()
        yield name, events, count, [tuple(map(str, r)) for r in rows]


def first_pages(db, short_cache=False, short_scan=False):
    # Compare the fixture's searchable fields independently of FTS5.
    rows = db.execute("SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position").fetchall()
    terms = [("dense", "Book 0"), ("one", "Book 100000"), ("late", "Book 099"),
             ("unicode", 'ÉTÉ 地圖 "or" 100%_'), ("short", "ÉT"), ("missing", "no such title")]
    if short_cache or short_scan:
        terms = [("cold", "ÉT"), ("han", "地"), ("pair", "地圖"), ("dense", "a"), ("empty", "書架")]
        if short_cache:
            terms.extend([("fts", "Book 00001"), ("repeat", "ét")])
    for name, term in terms:
        needle = term.lower()
        matches = [row for row in rows if needle in (row[2] + " " + row[1]).lower()]
        count = len(matches)
        actions = ["tab", "edit select", "edit commit " + term, "edit submit"]
        yield name, actions, count, [tuple(map(str, r)) for r in matches[:8]]


def settle(view, reader):
    assert "query-pending" in view.frame
    while "query-pending" in view.frame:
        assert reader.recv(1) == b"+"
        view.send("poll")


def process_kib(pid):
    lines = Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()
    private = sum(int(s.split()[1]) for s in lines if s.startswith(("Private_Clean:", "Private_Dirty:")))
    huge = next((int(s.split()[1]) for s in lines if s.startswith("AnonHugePages:")), None)
    return private, huge


def private_kib(pid):
    return process_kib(pid)[0]


@contextmanager
def producer(run, source, exe, log, policy=None, profile=False):
    bundle = (run / "book-grid.rshb").read_bytes()
    reader, writer = socket.socketpair()
    with reader, writer, tempfile.TemporaryDirectory(dir=log.parent) as work, log.open("wb") as trace:
        cmd = [exe, source, (run / "index-format.txt").read_text().strip(),
               Path(work) / "edit", "--async-queries", "--live", str(len(bundle))]
        env = dict(os.environ, RTN_QUERY_FD=str(writer.fileno()))
        env.pop("RTN_TABLE_TEXT_CACHE", None)
        if policy:
            env["RTN_TABLE_TEXT_CACHE"] = policy
        if profile:
            env["PAGED_TRACE_QUERY"] = "1"
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=trace,
                                env=env, pass_fds=(writer.fileno(),))
        try:
            signal.alarm(90)
            writer.close()
            proc.stdin.write(bundle)
            proc.stdin.flush()
            view = Table(proc, log)
            assert reader.recv(1) == b"!"
            yield view, reader
            proc.stdin.close()
            assert proc.wait(timeout=5) == 0 and "query joined" in log.read_text()
        finally:
            signal.alarm(0)
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)


def measure(view, reader, name, events, count, expected, indexed, single=True):
    offset = view.log.stat().st_size
    start = time.perf_counter_ns()
    view.send(*events)
    settle(view, reader)
    elapsed = time.perf_counter_ns() - start
    assert view.rows() == expected, (name, view.rows(), expected)
    with view.log.open("rb") as trace:
        trace.seek(offset)
        lines = trace.read().decode().splitlines()
    page = [s for s in lines if s.startswith("page ")][-1]
    assert page == f"page 0 {count} {min(count, 24)} {int(indexed)}", lines
    applied, = [s.split()[2] for s in lines if s.startswith("query applied ")]
    ns, = [int(s.split()[3]) for s in lines if s.startswith(f"worker ns {applied} ")]
    if single:
        assert [s for s in lines if s.startswith("query start ")] == ["query start " + applied]
    return dict(case=name, matches=count, frame_ms=elapsed/1e6, cpu_ms=ns/1e6), lines


def exercise(run, exe, log, steps, profile=False, cache=None):
    samples = []
    with producer(run, run / "viewer/table/books.sqlite3", exe, log, "1" if cache else None, profile) as (view, reader):
        if cache is not None:
            initial = private_kib(view.proc.pid)
            reserved = 0
        for name, events, count, expected in steps:
            if name == "sorted":
                for _ in range(2):
                    view.send(*header(730))
                    settle(view, reader)
            # Start both search timings at the final text edit, including
            # the extra Enter command only for explicit confirmation.
            split = -2 if profile or cache is not None or name == "submit" else -1
            view.send(*events[:split])
            indexed = name == "fts" if cache is not None else name != "short"
            single = profile or cache is not None or name in ("search", "submit")
            sample, lines = measure(view, reader, name, events[split:], count, expected, indexed, single)
            samples.append(sample)
            if profile:
                statements = [s.split() for s in lines if s.startswith("statement ")]
                assert statements, "Rebuild the observer with statement tracing"
                samples[-1].update(statements=len(statements), fts_statements=sum(int(s[2]) for s in statements),
                                   vm_steps=sum(int(s[4]) for s in statements))
            if cache is not None:
                tags = [s.split() for s in lines if s.startswith("text cache ")]
                if cache and not indexed:
                    tag, = tags
                    assert tag[3] == "100000" and tag[2] == ("built" if name == "cold" else "hit")
                    if name == "cold":
                        reserved = int(tag[4])
                        assert 0 < reserved <= 8 * 1024 * 1024
                else:
                    assert not tags
                private = private_kib(view.proc.pid)
                samples[-1].update(private_kib=private, growth_kib=private - initial, reserved=reserved)
            if name == "search":
                view.send("edit submit")
    return samples


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("--baseline", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--short-scan", action="store_true",
                      help="measure uncached short searches with a fresh reader per term")
    mode.add_argument("--short-cache", action="store_true",
                      help="compare cold and warm short searches with caching off and on")
    mode.add_argument("--first-page", action="store_true",
                      help="trace dense, sparse, Unicode, short and empty searches")
    mode.add_argument("--search-only", action="store_true",
                      help="compare waiting and pressing Enter in separate fresh sessions")
    parser.add_argument("--rounds", type=int, default=6)
    args = parser.parse_args()
    if args.short_cache and args.baseline:
        parser.error("--short-cache compares both modes of the same observer")
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    signal.signal(signal.SIGALRM, timeout)
    short = args.short_cache or args.short_scan
    run = args.fixtures.resolve()
    books = run / "viewer/table/books.sqlite3"
    original = digest(books)
    out = Path(tempfile.mkdtemp(prefix="filters.", dir=run))
    print("Filter evidence:", out, flush=True)
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        steps = list(first_pages(db, args.short_cache, args.short_scan) if args.first_page or short else cases(db))
    sessions = [("filters", steps)]
    if args.search_only:
        _, actions, count, expected = steps[0]
        steps = [steps[0], ("submit", [*actions, "edit submit"], count, expected)]
    if args.search_only or args.first_page or args.short_scan:
        sessions = [(step[0], [step]) for step in steps]
    builds = {"current": args.observer.resolve()}
    if args.short_cache:
        builds = {"off": args.observer.resolve(), "on": args.observer.resolve()}
    if args.baseline:
        builds["baseline"] = args.baseline.resolve()
    summary = dict(books=original, rounds=args.rounds, sqlite=sqlite3.sqlite_version,
                   observers={k: digest(v) for k, v in builds.items()}, cases={})
    rows = []
    with (out / "events.csv").open("w") as stream:
        fields = "trial build busy_pct case matches frame_ms cpu_ms".split()
        if args.first_page:
            fields.extend(["statements", "fts_statements", "vm_steps"])
        if short:
            fields.extend(["private_kib", "growth_kib", "reserved"])
        writer = csv.DictWriter(stream, fieldnames=fields)
        writer.writeheader()
        for trial in range(args.rounds):
            for name in (reversed(builds) if trial % 2 else builds):
                tick, idle = cpu()
                results = []
                for label, batch in (reversed(sessions) if trial % 2 else sessions):
                    prefix = f"{label}-" if len(sessions) > 1 else ""
                    cache = (name == "on") if short else None
                    results.extend(exercise(run, builds[name], out / f"{prefix}{name}-{trial}.log",
                                            batch, args.first_page, cache))
                end, rest = cpu()
                busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                for sample in results:
                    rows.append(dict(trial=trial, build=name, busy_pct=busy, **sample))
                    writer.writerow(rows[-1])
                stream.flush()
    assert digest(books) == original
    if args.first_page:
        # Check work on the new reader only. The baseline can legitimately
        # repeat MATCH or restart a literal scan. Never gate on elapsed time.
        for row in rows:
            if row["build"] != "current":
                continue
            if row["case"] in ("dense", "one", "missing"):
                assert row["fts_statements"] == 1, row
            elif row["case"] == "short":
                assert row["fts_statements"] == 0 and row["statements"] == 1, row
        print("PASS first-page search counts, visible rows and bounded SQL work")
    metrics = ["frame_ms", "cpu_ms"]
    if short:
        metrics.extend(["private_kib", "growth_kib", "reserved"])
    for case, _, _, _ in steps:
        for name in builds:
            group = [r for r in rows if r["build"] == name and r["case"] == case]
            summary["cases"][f"{case}/{name}"] = {
                k: describe([r[k] for r in group]) for k in metrics}
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
