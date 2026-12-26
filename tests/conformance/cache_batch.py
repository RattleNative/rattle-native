"""Check and time single edits and 32-row pastes on the synthetic Book copy."""
import argparse
from contextlib import closing
import csv
import json
from pathlib import Path
import signal
import sqlite3
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from table_filter import measure, process_kib, producer, settle
from table_paging import cpu, describe, digest, timeout


POLICIES = ["auto", "incremental", "chunked"]
LIMIT = 8 * 1024 * 1024


def paste_command(view, reader, changed):
    assert len(changed) == 32
    view.send("nav down", "nav right", "extend right", "extend right")
    for step in ["extend pagedown"] * 4 + ["extend up"]:
        if "query-pending" in view.send(step):
            settle(view, reader)
    assert "32 × 3 selected" in view.frame, view.frame
    values = "\n".join(title + "\t" + pages for _, title, _, pages in changed)
    return f"paste {len(values.encode())}\n{values}"


def exercise(run, books, exe, log, policy, shape, records, *, warm=False):
    term = "地" if shape == "scattered" else "Bo"
    count = 1 if shape == "single" else 32
    matches = [r for r in records if term.lower() in (r[2] + " " + r[1]).lower()]
    # Alternate longer and shorter normalized titles, including U+0130.
    changed = [(key, f"青河0{i:02}" + ("İ星" if i % 2 == 0 else ""), author, pages if count == 1 else str(4000 + i))
               for i, (key, _, author, pages) in enumerate(matches[:count])]
    with producer(run, books, exe, log, policy) as (view, reader):
        initial, initial_huge = process_kib(view.proc.pid)

        def query(name, text, expected, action, write_ms=0):
            view.send("tab", "edit select")
            sample, lines = measure(view, reader, name, ["edit commit " + text, "edit submit"],
                                    len(expected), expected[:8], action == "fts")
            tags = [s for s in lines if s.startswith("text ")]
            reserved = 0
            if action == "patch":
                if policy in ("chunked", "adaptive"):
                    touched = 32 if shape == "scattered" else 1
                    assert tags.pop(0) == f"text blocks patched {count} {touched}", lines
                assert tags.pop() == "text cache hit 100000", lines
                assert len(tags) == 1 and tags[0].startswith("text patch applied 100000 "), lines
            elif action == "built":
                if policy == "adaptive":
                    assert tags and tags.pop(0) == "text adaptive chunked", lines
                assert len(tags) == 1 and tags[0].startswith("text cache built 100000 "), lines
            elif action == "hit":
                assert tags == ["text cache hit 100000"], lines
            else:
                assert not tags, lines
            if action in ("built", "patch"):
                reserved = int(tags[0].split()[-1])
                assert 0 < reserved <= LIMIT
            private, huge = process_kib(view.proc.pid)
            return dict(**sample, action=action, write_ms=write_ms, reserved=reserved,
                        growth_kib=private - initial,
                        huge_delta_kib=huge - initial_huge if huge is not None and initial_huge is not None else None)

        yield query("cold", term, matches, "built")
        if warm:
            repeat = "圖" if shape == "scattered" else "B"
            expected = [r for r in records if repeat.lower() in (r[2] + " " + r[1]).lower()]
            assert expected == matches
            yield query("warm", repeat, expected, "hit")
        if count == 1:
            view.send("press 200,180", "release 200,180", "edit commit " + changed[0][1])
            command, notice = "edit submit", "Saved"
        else:
            command, notice = paste_command(view, reader, changed), "Pasted"

        patch = policy in ("chunked", "adaptive") or (policy == "incremental" and count == 1)
        for name, event, status in [("save", command, notice), ("undo", "history undo", "Undone"),
                                    ("redo", "history redo", "Redone")]:
            start = time.perf_counter_ns()
            frame = view.send(event)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            assert status in frame, frame
            expected = [] if name == "undo" else changed
            yield query(name, "青", expected, "patch" if patch else "built", elapsed)
            yield query(name + "-fts", "青河0", expected, "fts")
        # Check unchanged neighbors as well as changed titles after all three
        # updates. This scan includes the partial final block at position 99999.
        replacements = {row[0]: row for row in changed}
        expected = [replacements.get(r[0], r) for r in records if "圖" in r[2]]
        assert expected[-1] == records[-1]
        yield query("tail", "圖", expected, "hit")


def cache_trace(samples):
    return [(x["case"], x["action"], x["reserved"]) for x in samples]


def check_readers(log, opens=5):
    # The initial read-only fixture copy and each subsequent query reader
    # must close successfully before the next opens, including at shutdown.
    events = [line.split() for line in log.read_text().splitlines() if line.startswith("reader ")]
    expected = [("open", 1), ("closing", 1), ("closed", 0)] * opens
    assert [(e[1], int(e[2])) for e in events] == expected, (log, events)
    return dict(opens=len(events) // 3, cache_sample_max=max(int(e[3]) for e in events),
                sqlite_peak=max(int(e[5]) for e in events))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=6)
    mode.add_argument("--check", action="store_true", help="verify chunked storage without timing thresholds")
    mode.add_argument("--check-readers", action="store_true", help="verify connection order with the test observer")
    parser.add_argument("--baseline", type=Path, help="add an earlier chunked timing observer to the comparison")
    args = parser.parse_args()
    if args.baseline and (args.check or args.check_readers):
        parser.error("--baseline requires a timing run")
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    rounds = 1 if args.check or args.check_readers else args.rounds
    policies = POLICIES.copy()
    if args.check:
        policies = ["chunked"]
    elif args.check_readers:
        policies = ["incremental", "chunked", "adaptive"]
    elif args.baseline:
        policies.append("previous")
    signal.signal(signal.SIGALRM, timeout)
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="batch.", dir=run))
    print("Batch evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(exe), rounds=rounds, policies=policies,
                   sqlite=sqlite3.sqlite_version, workloads={})
    if args.baseline:
        baseline = args.baseline.resolve()
        summary["baseline"] = digest(baseline)
    if args.check_readers:
        summary["readers"] = {}
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        records = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position")]
    assert len(records) == 100000
    with (out / "events.csv").open("w") as stream:
        columns = "trial shape policy busy_pct case matches action frame_ms cpu_ms write_ms reserved growth_kib huge_delta_kib"
        writer = csv.DictWriter(stream, fieldnames=columns.split())
        writer.writeheader()
        for shape in ["single", "dense", "scattered"]:
            groups = {policy: [] for policy in policies}
            for trial in range(rounds):
                shift = trial % len(policies)
                block_traces = {}
                for policy in policies[shift:] + policies[:shift]:
                    log = out / f"{shape}-{policy}-{trial}.log"
                    observer, setting = (baseline, "chunked") if policy == "previous" else (exe, policy)
                    tick, idle = cpu()
                    samples = list(exercise(run, books, observer, log, setting, shape, records))
                    end, rest = cpu()
                    if args.check_readers:
                        summary["readers"][f"{shape}/{policy}"] = check_readers(log)
                        if policy in ("chunked", "adaptive"):
                            block_traces[policy] = cache_trace(samples)
                    busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                    for sample in samples:
                        writer.writerow(dict(trial=trial, shape=shape, policy=policy, busy_pct=busy, **sample))
                    stream.flush()
                    edits = [s for s in samples if s["case"] in ("save", "undo", "redo")]
                    writes = sum(s["write_ms"] for s in edits)
                    searches = sum(s["frame_ms"] for s in edits)
                    groups[policy].append(dict(cold_ms=samples[0]["frame_ms"], writes_ms=writes,
                                               searches_ms=searches, combined_ms=writes+searches,
                                               cold_growth_kib=samples[0]["growth_kib"],
                                               growth_kib=edits[-1]["growth_kib"],
                                               after_cold_kib=edits[-1]["growth_kib"] - samples[0]["growth_kib"],
                                               reserved=max(s["reserved"] for s in samples)))
                if args.check_readers:
                    assert block_traces["adaptive"] == block_traces["chunked"], (shape, block_traces)
            for policy, group in groups.items():
                summary["workloads"][f"{shape}/{policy}"] = {
                    key: describe([trial[key] for trial in group]) for key in group[0]}
            print(f"PASS {shape} 100000 rows, committed changes, undo, redo and FTS5", flush=True)
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
