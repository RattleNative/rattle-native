"""Replay search and write histories against two controls and a staged worker."""
import argparse
import csv
from itertools import permutations
import json
from pathlib import Path
import signal
import sqlite3
from statistics import median
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from cache_batch import LIMIT, check_readers, paste_command
from cache_compare import changes, check_store, make_layout
from cache_stress import build_fixture, hidden
from table_filter import measure, process_kib, producer
from table_paging import cpu, digest, timeout


# Each slot has one short search. Paired commits have no intervening search.
SESSIONS = {
    "read-only": {},
    "occasional": {3: "save", 8: "undo", 13: "redo"},
    "dense": {2: "paste", 3: "undo-batch", 4: "redo-batch", 6: "replace", 7: "undo-batch", 8: "redo-batch",
              9: "undo-batch", 10: "redo-batch", 11: "undo-batch", 12: "redo-batch"},
    "transition": {1: "save", 2: "undo", 4: "paste", 13: "paired", 14: "undo-batch", 15: "redo-batch"},
}
POLICIES = ("incremental", "adaptive", "sticky")
ORDERS = list(permutations(POLICIES))


def trace(policy, session):
    """Expected physical layout and cache events on inputs that fit both layouts."""
    layout = "blocks" if policy == "adaptive" else "flat"
    for slot in range(16):
        event = SESSIONS[session].get(slot, "read")
        batch = event in ("paste", "replace", "undo-batch", "redo-batch")
        if slot == 0 or event == "paired" or (batch and layout == "flat"):
            action = "built"
            if batch and policy == "sticky":
                layout = "blocks"
        elif event == "read":
            action = "hit"
        else:
            action = "patch"
        yield event, layout, action, 32 if batch else 1


def capacity(lines, size, layout, action, count, reserved):
    tags = [line for line in lines if line.startswith("text ")]
    hit = f"text cache hit {size}"
    if action == "hit":
        assert tags == [hit] and reserved, lines
        return reserved
    if action == "built":
        if layout == "blocks":
            assert tags and tags.pop(0) == "text adaptive chunked", lines
        prefix = f"text cache built {size} "
    else:
        assert action == "patch" and reserved
        if layout == "blocks":
            assert tags and tags.pop(0) == f"text blocks patched {count} {1 if count == 1 else 16}", lines
        assert tags and tags.pop() == hit, lines
        prefix = f"text patch applied {size} "
    assert len(tags) == 1 and tags[0].startswith(prefix), lines
    value = int(tags[0][len(prefix):])
    assert 0 < value <= LIMIT
    return value


def exercise(work, db, exe, log, size, hits, session, policy):
    key, _, author, pages = hits[0]
    single = [(key, "青竹0", author, pages)]
    batches = [list(changes(hits, i, False)) for i in (0, 1)]
    # The staged binary alone interprets adaptive as the sticky prototype.
    setting = "adaptive" if policy == "sticky" else policy
    with producer(work, db, exe, log, setting) as (view, reader):
        initial, huge = process_kib(view.proc.pid)
        edit = Path(view.proc.args[3]) / "table/books.sqlite3"
        reserved = 0
        current, previous = [], []
        token = "青竹0"

        def query(name, term, expected, indexed=False):
            view.send("tab", "edit select")
            return measure(view, reader, name, ["edit commit " + term, "edit submit"],
                           len(expected), expected[:8], indexed)

        def write(command, notice):
            frame = view.send(command)
            assert notice in frame, frame

        for slot, (event, layout, action, count) in enumerate(trace(policy, session)):
            if event == "save":
                view.send("press 200,180", "release 200,180", "edit commit " + single[0][1])
                write("edit submit", "Saved")
                previous, current = current, single
            elif event in ("paste", "replace"):
                batch = int(event == "replace")
                token = f"青禾{batch}"
                previous, current = current, batches[batch]
                write(paste_command(view, reader, current), "Pasted")
            elif event == "paired":
                write("history undo", "Undone")
                write("history redo", "Redone")
            elif event != "read":
                op = event.removesuffix("-batch")
                assert op in ("undo", "redo")
                write("history " + op, "Undone" if op == "undo" else "Redone")
                current, previous = previous, current

            marked = current + hits[len(current):]
            if event == "read":
                sample, lines = query(event, "星" if slot % 2 == 0 else "河", marked)
            else:
                sample, lines = query(event, "青", current)
            reserved = capacity(lines, size, layout, action, count, reserved)
            if event != "read":
                matches = [row for row in current if row[1].startswith(token)]
                _, fts = query("fts", token, matches, True)
                assert not any(line.startswith("text ") for line in fts), fts
                check_store(edit, marked, batches.index(current) if current in batches else None)
            private, h = process_kib(view.proc.pid)
            yield dict(**sample, slot=slot, layout=layout, action=action, reserved=reserved,
                       growth_kib=private - initial,
                       huge_delta_kib=h - huge if h is not None and huge is not None else None)

    # Selection can fetch more pages outside the measured searches. It must
    # never introduce an unaccounted build or patch.
    events = log.read_text().splitlines()
    expected = [action for _, _, action, _ in trace(policy, session) if action != "hit"]
    actual = ["built" if line.startswith("text cache built ") else "patch" for line in events
              if line.startswith(("text cache built ", "text patch "))]
    assert actual == expected, (log, actual, expected)


def summarize(rows):
    layouts = [r["layout"] for r in rows]
    stats = dict(
        switches=sum(a != b for a, b in zip(layouts, layouts[1:])),
        rebuilds=sum(r["action"] == "built" for r in rows[1:]),
        patches=sum(r["action"] == "patch" for r in rows),
        cold_ms=rows[0]["frame_ms"], cold_kib=rows[0]["growth_kib"],
        searches_ms=sum(r["frame_ms"] for r in rows),
        post_write_ms=sum(r["frame_ms"] for r in rows if r["case"] != "read"),
        final_kib=rows[-1]["growth_kib"])
    for row in rows:
        if row["case"] == "paste":
            stats["first_paste_search_ms"] = row["frame_ms"]
    return stats


def compare(args, work, source, shape, size, hits, session, out, writer):
    groups = {policy: [] for policy in POLICIES}
    for trial in range(args.rounds):
        policies = ORDERS[trial % len(ORDERS)]
        for order, policy in enumerate(policies):
            exe = args.candidate if policy == "sticky" else args.observer
            log = out / f"{shape}-{session}-{trial}-{policy}.log"
            start, idle = cpu()
            rows = list(exercise(work, source, exe.resolve(), log, size, hits, session, policy))
            end, rest = cpu()
            busy = round(100 * (1 - (rest - idle) / max(1, end - start)), 2)
            if args.check:
                check_readers(log, opens=2 + len(SESSIONS[session]))
            for row in rows:
                writer.writerow(dict(shape=shape, session=session, trial=trial, order=order,
                                     policy=policy, busy_pct=busy, **row))
            groups[policy].append(dict(**summarize(rows), busy_pct=busy))
    return {policy: {key: round(median(r[key] for r in group), 3) for key in group[0]}
            for policy, group in groups.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("candidate", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=6)
    mode.add_argument("--check", action="store_true", help="one pass with the reader probes")
    args = parser.parse_args()
    if args.check:
        args.rounds = 1
    elif not 6 <= args.rounds <= 48 or args.rounds % len(ORDERS):
        parser.error("expected a multiple of six rounds from 6 to 48")
    signal.signal(signal.SIGALRM, timeout)
    run = args.fixtures.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="activity.", dir=run))
    print("Activity evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(args.observer), candidate=digest(args.candidate),
                   sqlite=sqlite3.sqlite_version, rounds=args.rounds, reader_check=args.check, workloads={})
    with (out / "events.csv").open("w", newline="") as stream:
        fields = ("shape session trial order policy busy_pct slot case layout action matches "
                  "frame_ms cpu_ms reserved growth_kib huge_delta_kib")
        writer = csv.DictWriter(stream, fieldnames=fields.split())
        writer.writeheader()
        for shape, size in [("compact", 100000), ("mixed", 16384)]:
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                work = Path(tmp)
                if shape == "compact":
                    def compact(pos, author, title):
                        return author, title, [hidden(pos, "compact")]

                    source, hits, _ = build_fixture(run, work, size, 1, compact)
                else:
                    source, hits, _ = make_layout(run, work, shape)
                original = digest(source)
                for session in SESSIONS:
                    results = compare(args, work, source, shape, size, hits, session, out, writer)
                    assert digest(source) == original
                    for policy, medians in results.items():
                        summary["workloads"][f"{shape}/{session}/{policy}"] = medians
                    stream.flush()
                    print(f"PASS {shape} {session} cache transitions, SQLite and FTS5", flush=True)
    assert digest(books) == summary["books"]
    assert digest(args.observer) == summary["observer"] and digest(args.candidate) == summary["candidate"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
