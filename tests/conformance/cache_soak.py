"""Exercise cache retirement and reuse in long-lived synthetic Book sessions."""
import argparse
import csv
import json
from pathlib import Path
import signal
import sqlite3
import statistics
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from cache_batch import LIMIT, check_readers, paste_command
from cache_compare import changes, check_store, make_layout
from table_filter import measure, process_kib, producer
from table_paging import cpu, digest, timeout


def exercise(work, source, exe, log, shape, policy, hits, cycles, writer):
    adaptive = policy == "adaptive"
    mixed = shape == "mixed"
    baseline = "blocks" if mixed and adaptive else "flat"
    memory = []
    with producer(work, source, exe, log, policy) as (view, reader):
        pid = view.proc.pid
        edit = Path(view.proc.args[3]) / "table/books.sqlite3"
        reserved = 0
        commits = 0
        snapshot = None
        cycle = 0

        def write(command, notice):
            nonlocal commits
            frame = view.send(command)
            assert notice in frame, frame
            commits += 1

        def query(phase, term, expected, action):
            nonlocal reserved, snapshot
            view.send("tab", "edit select")
            _, lines = measure(view, reader, phase, ["edit commit " + term, "edit submit"],
                               len(expected), expected[:8], action in ("fts", "retired"))
            # Commits retire the old reader on the next request. There is
            # one replacement even when multiple commits preceded the query.
            events = [line.split() for line in lines if line.startswith("reader ")]
            expected_events = ["open"] if snapshot is None else []
            if snapshot is not None and commits != snapshot:
                expected_events = ["closing", "closed", "open"]
            assert [e[1] for e in events] == expected_events, (phase, lines)
            closed = next((int(e[4]) for e in events if e[1] == "closed"), None)
            snapshot = commits
            tags = [line for line in lines if line.startswith("text ")]
            if action in ("blocks", "flat", "patch"):
                if action == "patch":
                    assert tags[:1] == ["text blocks patched 32 16"], lines
                    assert tags[-1:] == ["text cache hit 16384"], lines
                    tags = tags[1:-1]
                elif adaptive:
                    layout = "chunked" if action == "blocks" else "flat"
                    assert tags[:1] == ["text adaptive " + layout], lines
                    tags = tags[1:]
                tag, = tags
                prefix = "text patch applied" if action == "patch" else "text cache built"
                assert tag.startswith(prefix + " 16384 "), lines
                reserved = int(tag.split()[-1])
                assert 0 < reserved <= LIMIT
            elif action in ("budget", "defer"):
                size = 8060931 if action == "budget" else 8060928
                assert tags == [f"text auto {action} 16384 {size}"], lines
                reserved = 0
            else:
                assert action in ("fts", "retired") and not tags, lines
                if action == "retired":
                    # Paired commits force a new reader. FTS5 does not build text storage.
                    reserved = 0
            private, huge = process_kib(pid)
            writer.writerow([shape, policy, cycle, commits, phase, action, len(expected),
                             reserved, private, huge, closed])
            if phase == "rebuild":
                memory.append(private)

        query("cold", "星", hits, baseline)
        previous = hits
        batch = None
        for cycle in range(1, cycles + 1):
            # Bound each cycle independently, including any stalled queries.
            signal.alarm(90)
            view.frames.clear()
            if mixed:
                old_batch = batch
                batch = (cycle - 1) % 2
                rows = list(changes(hits, batch, False))
                updated = "patch" if adaptive else "flat"
                write(paste_command(view, reader, rows), "Pasted")
                query("paste", "青", rows, updated)
                query("new", f"青禾{batch}", rows, "fts")
                write("history undo", "Undone")
                query("undo", "星河", previous, updated)
                query("removed", f"青禾{batch}", [], "fts")
                check_store(edit, previous, old_batch)
                write("history redo", "Redone")
                query("redo", "青", rows, updated)
                previous = rows + hits[32:]
            else:
                # The 492-byte bodies fit only flat. Adding three bytes
                # exceeds both budgets, while shortening the prefix admits blocks.
                view.send("press 200,180", "release 200,180", "edit commit 青青abcdefgh")
                write("edit submit", "Saved")
                key, _, author, pages = hits[0]
                long_row = [(key, "青青abcdefgh", author, pages)]
                query("grow", "青", long_row, "budget")
                query("new", "青青a", long_row, "fts")
                write("history undo", "Undone")
                query("measure", "星", hits, "defer")
                query("undo", "河", hits, "flat")
                view.send("press 200,180", "release 200,180", "edit commit 青0")
                write("edit submit", "Saved")
                query("shrink", "青", [(key, "青0", author, pages)], "blocks" if adaptive else "flat")
                write("history undo", "Undone")

            # No search between these commits. Even a patchable cache must
            # retire before a new reader handles the FTS5 request.
            if mixed:
                write("history undo", "Undone")
                write("history redo", "Redone")
                query("retire", f"青禾{batch}", rows, "retired")
            else:
                write("history redo", "Redone")
                write("history undo", "Undone")
                query("retire", "Book 000001", hits[:1], "retired")
            query("rebuild", "星", previous, baseline)
            check_store(edit, previous, batch)

    # Fixture copy, cold search, then four reader replacements per cycle.
    result = check_readers(log, opens=2 + 4 * cycles)
    assert commits == cycles * (5 if mixed else 6)
    window = min(16, cycles // 2)
    result.update(commits=commits, queries=1 + 7 * cycles, window=window,
                  first_kib=statistics.median(memory[:window]),
                  last_kib=statistics.median(memory[-window:]), max_kib=max(memory))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path, help="reader-test executable")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--cycles", type=int, default=128)
    mode.add_argument("--check", action="store_true", help="run two cycles per session")
    args = parser.parse_args()
    if not 2 <= args.cycles <= 1024:
        parser.error("expected 2–1024 cycles")
    signal.signal(signal.SIGALRM, timeout)
    cycles = 2 if args.check else args.cycles
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="soak.", dir=run))
    print("Soak evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(exe), sqlite=sqlite3.sqlite_version,
                   cycles=cycles, sessions={})
    with (out / "events.csv").open("w", buffering=1, newline="") as stream:
        writer = csv.writer(stream)
        columns = "shape policy cycle commits phase action matches reserved private_kib huge_kib sqlite_after_close_bytes"
        writer.writerow(columns.split())
        for shape in ["mixed", "16384x492"]:
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                work = Path(tmp)
                source, hits, _ = make_layout(run, work, shape)
                original = digest(source)
                for policy in ["auto", "adaptive"]:
                    log = out / f"{shape}-{policy}.log"
                    tick, idle = cpu()
                    result = exercise(work, source, exe, log, shape, policy, hits, cycles, writer)
                    end, rest = cpu()
                    result["busy_pct"] = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                    summary["sessions"][f"{shape}/{policy}"] = result
                    assert digest(source) == original
                    print(f"PASS {shape} {policy} {cycles} cycles, SQLite, FTS5 and reader retirement", flush=True)
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
