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
from table_filter import measure, private_kib, producer, settle
from table_paging import cpu, describe, digest, timeout


POLICIES = ["auto", "incremental", "chunked"]
LIMIT = 8 * 1024 * 1024


def exercise(run, books, exe, log, policy, shape, records):
    term = "地" if shape == "scattered" else "Bo"
    count = 1 if shape == "single" else 32
    matches = [r for r in records if term.lower() in (r[2] + " " + r[1]).lower()]
    # Alternate longer and shorter normalized titles, including U+0130.
    changed = [(key, f"青河0{i:02}" + ("İ星" if i % 2 == 0 else ""), author, pages if count == 1 else str(4000 + i))
               for i, (key, _, author, pages) in enumerate(matches[:count])]
    with producer(run, books, exe, log, policy) as (view, reader):
        initial = private_kib(view.proc.pid)

        def query(name, text, expected, action, write_ms=0):
            view.send("tab", "edit select")
            sample, lines = measure(view, reader, name, ["edit commit " + text, "edit submit"],
                                    len(expected), expected[:8], action == "fts")
            tags = [s for s in lines if s.startswith("text ")]
            reserved = 0
            if action == "patch":
                if policy == "chunked":
                    touched = 32 if shape == "scattered" else 1
                    assert tags.pop(0) == f"text blocks patched {count} {touched}", lines
                assert tags.pop() == "text cache hit 100000", lines
                assert len(tags) == 1 and tags[0].startswith("text patch applied 100000 "), lines
            elif action == "built":
                assert len(tags) == 1 and tags[0].startswith("text cache built 100000 "), lines
            elif action == "hit":
                assert tags == ["text cache hit 100000"], lines
            else:
                assert not tags, lines
            if action in ("built", "patch"):
                reserved = int(tags[0].split()[-1])
                assert 0 < reserved <= LIMIT
            return dict(**sample, action=action, write_ms=write_ms, reserved=reserved,
                        growth_kib=private_kib(view.proc.pid) - initial)

        yield query("cold", term, matches, "built")
        if count == 1:
            view.send("press 200,180", "release 200,180", "edit commit " + changed[0][1])
            command, notice = "edit submit", "Saved"
        else:
            view.send("nav down", "nav right", "extend right", "extend right")
            for step in ["extend pagedown"] * 4 + ["extend up"]:
                if "query-pending" in view.send(step):
                    settle(view, reader)
            assert "32 × 3 selected" in view.frame, view.frame
            values = "\n".join(title + "\t" + pages for _, title, _, pages in changed)
            command, notice = f"paste {len(values.encode())}\n{values}", "Pasted"

        patch = policy == "chunked" or (policy == "incremental" and count == 1)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=6)
    mode.add_argument("--check", action="store_true", help="verify chunked storage without timing thresholds")
    args = parser.parse_args()
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    rounds = 1 if args.check else args.rounds
    policies = ["chunked"] if args.check else POLICIES
    signal.signal(signal.SIGALRM, timeout)
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="batch.", dir=run))
    print("Batch evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(exe), rounds=rounds, policies=policies,
                   sqlite=sqlite3.sqlite_version, workloads={})
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        records = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position")]
    assert len(records) == 100000
    with (out / "events.csv").open("w") as stream:
        columns = "trial shape policy busy_pct case matches action frame_ms cpu_ms write_ms reserved growth_kib"
        writer = csv.DictWriter(stream, fieldnames=columns.split())
        writer.writeheader()
        for shape in ["single", "dense", "scattered"]:
            groups = {policy: [] for policy in policies}
            for trial in range(rounds):
                shift = trial % len(policies)
                for policy in policies[shift:] + policies[:shift]:
                    log = out / f"{shape}-{policy}-{trial}.log"
                    tick, idle = cpu()
                    samples = list(exercise(run, books, exe, log, policy, shape, records))
                    end, rest = cpu()
                    busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                    for sample in samples:
                        writer.writerow(dict(trial=trial, shape=shape, policy=policy, busy_pct=busy, **sample))
                    stream.flush()
                    edits = [s for s in samples if s["case"] in ("save", "undo", "redo")]
                    writes = sum(s["write_ms"] for s in edits)
                    searches = sum(s["frame_ms"] for s in edits)
                    groups[policy].append(dict(cold_ms=samples[0]["frame_ms"], writes_ms=writes,
                                               searches_ms=searches, combined_ms=writes+searches,
                                               growth_kib=edits[-1]["growth_kib"],
                                               reserved=max(s["reserved"] for s in samples)))
            for policy, group in groups.items():
                summary["workloads"][f"{shape}/{policy}"] = {
                    key: describe([trial[key] for trial in group]) for key in group[0]}
            print(f"PASS {shape} 100000 rows, committed changes, undo, redo and FTS5", flush=True)
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
