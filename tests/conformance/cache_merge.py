"""Check bounded coalescing of committed row IDs across reader snapshots."""
import argparse
from contextlib import closing
import csv
import json
from pathlib import Path
import signal
import sqlite3
from statistics import median
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from cache_batch import LIMIT, check_readers, paste_command
from cache_compare import changes
from table_filter import measure, process_kib, producer
from table_paging import cpu, digest, timeout


def check_store(path, original, expected, version):
    # Include rows outside the viewport, superseded postings and the title
    # written before the second UPDATE fails in the rollback test.
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchall() == [(version,)]
        for (key, old, _, _), row in zip(original, expected, strict=True):
            actual = db.execute("SELECT id,f2_title,f0_author,f1_pages FROM records WHERE id=?", (key,)).fetchone()
            assert tuple(map(str, actual)) == row, (actual, row)
            ids = db.execute("SELECT rowid FROM rsh_fts_records WHERE rowid=? AND body MATCH ?",
                             (key, old.lower())).fetchall()
            assert bool(ids) == (old == row[1]), (key, old, row)
        for term in ("青禾0", "青竹1", "青錯0"):
            ids = db.execute("SELECT rowid FROM rsh_fts_records WHERE body MATCH ?", (term,)).fetchall()
            assert {str(i) for i, in ids} == {r[0] for r in expected if term in r[1]}, term


def cache_event(lines, patch, reserved, policy="adaptive"):
    tags = [line for line in lines if line.startswith("text ")]
    if patch is None:
        if policy == "adaptive":
            assert tags and tags.pop(0) == "text adaptive chunked", lines
        assert len(tags) == 1, lines
        detail = tags[0]
        prefix = "text cache built 100000 "
        action = "build"
    else:
        rows, blocks = patch
        assert reserved and len(tags) == 3 and tags[0] == f"text blocks patched {rows} {blocks}", lines
        assert tags[2] == "text cache hit 100000", lines
        detail = tags[1]
        prefix = "text patch applied 100000 "
        action = "patch"
    assert detail.startswith(prefix), lines
    value = int(detail[len(prefix):])
    assert 0 < value <= LIMIT
    return action, value


def titled(row, title):
    return row[0], title, row[2], row[3]


def exercise(run, source, exe, log, case, original, total, merged, policy, check):
    with producer(run, source, exe, log, policy) as (view, reader):
        initial, huge = process_kib(view.proc.pid)
        edit = Path(view.proc.args[3]) / "table/books.sqlite3"
        version = (run / "index-format.txt").read_text().strip()
        reserved = 0

        def query(name, term, rows, indexed=False, count=None):
            view.send("tab", "edit select")
            return measure(view, reader, name, ["edit commit " + term, "edit submit"],
                           len(rows) if count is None else count, rows[:8], indexed)

        def write(command, notice):
            frame = view.send(command)
            assert notice in frame, frame

        def paste(start, values, notice="Pasted"):
            text = "\n".join(values)
            y = 180 + start * 40
            view.send(f"press 200,{y}", f"release 200,{y + (len(values) - 1) * 40}")
            write(f"paste {len(text.encode())}\n{text}", notice)

        def history(*ops):
            for op in ops:
                write("history " + op, "Undone" if op == "undo" else "Redone")

        def checkpoint(name, expected, commits, patch):
            nonlocal reserved
            if commits == 0:
                sample, lines = query(name, "Bo" if case == "dense" else "地", original, count=total)
            else:
                selected = [r for r in expected if "青" in r[1]]
                sample, lines = query(name, "青", selected)
            if check:
                events = [line.split()[1] for line in lines if line.startswith("reader ")]
                assert events == (["closing", "closed", "open"] if commits else ["open"]), lines
            expected_patch = patch if merged or commits == 1 else None
            action, reserved = cache_event(lines, expected_patch, reserved, policy)
            private, h = process_kib(view.proc.pid)
            if commits:
                check_store(edit, original, expected, version)
                _, hit = query(name + "-latest", "青竹", [r for r in expected if "青竹" in r[1]])
                assert [line for line in hit if line.startswith("text ")] == ["text cache hit 100000"], hit
                for term in ("青禾0", "青竹1"):
                    _, trace = query(name + "-fts", term, [r for r in expected if term in r[1]], True)
                    assert not any(line.startswith("text ") for line in trace), trace
            return dict(**sample, commits=commits, action=action, reserved=reserved,
                        growth_kib=private - initial,
                        huge_delta_kib=h - huge if h is not None and huge is not None else None)

        yield checkpoint("cold", original, 0, None)
        if case == "overlap":
            # The searchable author keeps every edited row in view. A partial
            # unique index fails the second UPDATE after the first FTS change.
            first = [titled(original[i], f"青禾0{i}") for i in range(2)] + original[2:]
            final = [first[0], titled(first[1], "青竹11"), titled(first[2], "青竹12")] + first[3:]
            paste(0, ["青禾00", "青禾01"])
            paste(3, ["青錯0", "青錯0"], "invalid: SQLite store")
            check_store(edit, original, first, version)
            paste(1, ["青竹11", "青竹12"])
            yield checkpoint("overlap", final, 2, (3, 3))
            history("undo", "undo")
            write("history undo", "Nothing to undo")
            yield checkpoint("undo-both", original, 2, (3, 3))
            history("redo", "redo")
            write("history redo", "Nothing to redo")
            yield checkpoint("redo-both", final, 2, (3, 3))
            return

        changed = list(changes(original, 0, False)) + original[32:]
        blocks = 1 if case == "dense" else 32
        write(paste_command(view, reader, changed[:32]), "Pasted")
        history("undo", "redo")
        yield checkpoint("paste-replay", changed, 3, (32, blocks))
        history("undo", "redo")
        yield checkpoint("paired", changed, 2, (32, blocks))
        history("undo")
        yield checkpoint("restore", original, 1, (32, blocks))
        _, hit = query("reset", "Bo" if case == "dense" else "地", original, count=total)
        assert "text cache hit 100000" in hit
        history("redo")
        # The first 32 titles no longer match Bo, but their authors still
        # match 地. The next edit therefore adds either ID 33 or a duplicate.
        index = 32 if case == "dense" else 0
        assert view.rows()[0] == changed[index], view.rows()
        view.send("press 200,180", "release 200,180", "edit commit 青竹10")
        write("edit submit", "Saved")
        history("undo")
        # Even undoing the 33rd edit must not re-enable an incomplete patch.
        yield checkpoint("boundary", changed, 3, None if index == 32 else (32, blocks))
        history("redo")
        latest = changed.copy()
        latest[index] = titled(changed[index], "青竹10")
        yield checkpoint("resume", latest, 1, (1, 1))


def history_limit(run, books, candidate, log):
    # Keep the oldest ID pending even after its undo entry has been evicted.
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        original = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position LIMIT 8")]
    with producer(run, books, candidate, log, "adaptive") as (view, reader):
        edit = Path(view.proc.args[3]) / "table/books.sqlite3"
        version = (run / "index-format.txt").read_text().strip()

        def query(term, expected, count):
            view.send("tab", "edit select")
            _, lines = measure(view, reader, term, ["edit commit " + term, "edit submit"],
                               count, expected, len(term) >= 3)
            return lines

        def save(y, title):
            frame = view.send(f"press 200,{y}", f"release 200,{y}", "edit commit " + title, "edit submit")
            assert "Saved" in frame, frame

        _, reserved = cache_event(query("Bo", original, 100000), None, 0)
        # Keep synchronous page refreshes indexed during the write bursts.
        query("Book 00000", original, 9)
        save(180, "Book 00000青禾00")
        for i in range(32):
            save(220, f"Book 00000青竹1{i:02}")
        save(220, "Book 00000青竹132終")
        first = titled(original[0], "Book 00000青禾00")
        last = titled(original[1], "Book 00000青竹132終")
        check_store(edit, original[:2], [first, last], version)
        # An indexed query can consume the pending IDs before the next short
        # search. The latter must reuse the complete patched snapshot.
        indexed = query("青禾0", [first], 1)
        assert "text cache hit 100000" not in indexed
        short = query("青", [first, last], 2)
        assert [s for s in short if s.startswith("text ")] == ["text cache hit 100000"]
        _, reserved = cache_event(indexed + short, (2, 1), reserved)
        query("終", [last], 1)
        for op, notice, title in [("undo", "Undone", "Book 00000青竹100"),
                                  ("redo", "Redone", "Book 00000青竹132終")]:
            query("青竹1", [last], 1)
            for _ in range(32):
                assert notice in view.send("history " + op)
            assert "Nothing to " + op in view.send("history " + op)
            last = titled(original[1], title)
            expected = [first, last]
            check_store(edit, original[:2], expected, version)
            # Looking for the last version alone detects stale cached text
            # even when fetching visible rows from SQLite shows fresh titles.
            found = [] if op == "undo" else [last]
            _, reserved = cache_event(query("終", found, len(found)), (1, 1), reserved)
            query("132終", found, len(found))
    check_readers(log, opens=5)


def compare(run, source, case, args, out, writer):
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as db:
        where = "WHERE f2_title LIKE 'Bo%'" if case == "dense" else "WHERE instr(f0_author,'地')>0"
        total, = db.execute("SELECT count(*) FROM records " + where).fetchone()
        original = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records " + where + " ORDER BY position LIMIT 33")]
    assert len(original) == 33 and total == (100000 if case == "dense" else 100)
    original_digest = digest(source)
    groups = {"control": [], "merged": []}
    for trial in range(args.rounds):
        for name in (list(groups) if trial % 2 == 0 else list(reversed(groups))):
            log = out / f"{case}-{trial}-{name}.log"
            merged = name == "merged"
            exe = args.candidate if merged else args.observer
            policy = "adaptive" if merged else args.control
            start, idle = cpu()
            samples = list(exercise(run, source, exe, log, case, original, total, merged, policy, args.check))
            end, rest = cpu()
            busy = round(100 * (1 - (rest - idle) / max(1, end - start)), 2)
            if args.check:
                check_readers(log, opens=1 + len(samples))
            for sample in samples:
                writer.writerow(dict(shape=case, trial=trial, worker=name, busy_pct=busy, **sample))
            builds = sum(r["action"] == "build" for r in samples)
            patches = len(samples) - builds
            trace = log.read_text()
            assert trace.count("text cache built ") == builds and trace.count("text patch applied ") == patches
            assert "text patch discarded" not in trace
            groups[name].append(dict(rebuilds=builds - 1, patches=patches,
                                     searches_ms=sum(r["frame_ms"] for r in samples if r["commits"] > 1),
                                     final_kib=samples[-1]["growth_kib"], busy_pct=busy))
    assert digest(source) == original_digest
    return {name: {k: round(median(r[k] for r in runs), 3) for k in runs[0]} for name, runs in groups.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("candidate", type=Path, nargs="?",
                        help="compare this adaptive build with a pre-merge adaptive observer")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=6)
    mode.add_argument("--check", action="store_true", help="one pair using the SQLite reader probes")
    args = parser.parse_args()
    if args.check:
        args.rounds = 1
    elif not 2 <= args.rounds <= 50 or args.rounds % 2:
        parser.error("expected an even number of rounds from 2 to 50")
    signal.signal(signal.SIGALRM, timeout)
    run = args.fixtures.resolve()
    # One executable compares policies on the same block-capable fixture.
    # Keep the two-executable comparison for historical measurements.
    args.control = "adaptive" if args.candidate else "chunked"
    args.observer = args.observer.resolve()
    args.candidate = args.candidate.resolve() if args.candidate else args.observer
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="merge.", dir=run))
    print("Merge evidence:", out, flush=True)
    summary = dict(books=digest(books), control=args.control, observer=digest(args.observer), candidate=digest(args.candidate),
                   sqlite=sqlite3.sqlite_version, rounds=args.rounds, reader_check=args.check, workloads={})
    with (out / "events.csv").open("w", newline="") as stream, tempfile.TemporaryDirectory(dir=out) as tmp:
        fault = Path(tmp) / "fault.sqlite3"
        with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fault)) as db:
            src.backup(db)
            db.execute("CREATE UNIQUE INDEX fail_second ON records(f2_title) WHERE f2_title='青錯0'")
        fields = "shape trial worker busy_pct case commits action matches frame_ms cpu_ms reserved growth_kib huge_delta_kib"
        writer = csv.DictWriter(stream, fieldnames=fields.split())
        writer.writeheader()
        for case in ("overlap", "dense", "scattered"):
            source = fault if case == "overlap" else books
            summary["workloads"][case] = compare(run, source, case, args, out, writer)
            stream.flush()
            print(f"PASS {case} committed IDs, cache events, history, SQLite and FTS5", flush=True)
    if args.check:
        history_limit(run, books, args.candidate, out / "history-limit.log")
        print("PASS pending IDs across history eviction, indexed lookup and 32 undo/redo pairs")
    assert digest(books) == summary["books"]
    assert digest(args.observer) == summary["observer"] and digest(args.candidate) == summary["candidate"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
