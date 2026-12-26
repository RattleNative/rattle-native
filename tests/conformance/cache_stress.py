"""Stress opt-in short-search policies on synthetic Book snapshots only."""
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
from table_cache import POLICIES
from table_filter import measure, private_kib, producer
from table_paging import cpu, describe, digest, timeout


# Rows, hidden columns, total hidden UTF-8 bytes including separators.
SHAPES = {
    "compact": (16384, 1, 6),
    "small": (8192, 1, 383),
    "long": (16384, 1, 383),
    "split": (16384, 12, 383),
    "overflow": (16384, 1, 512),
    "expanded": (16384, 1, 383),
}
LIMIT = 8 * 1024 * 1024


def hidden(position, shape):
    width = SHAPES[shape][2]
    suffix = "星河" if position % 128 == 0 else "海洋"
    if shape == "expanded":
        # Lowercase U+0130 adds one UTF-8 byte per occurrence.
        return "İ" * 150 + "y" * 77 + suffix
    # Exactly the same searchable bytes in the long and split layouts.
    prefix = ("x" * 31 + " ") * 11 if width == 383 else ""
    return prefix + "y" * (width - len(prefix) - 6) + suffix


def fixture(run, work, shape):
    size, fields, width = SHAPES[shape]

    def extend(pos, author, title):
        text = hidden(pos, shape)
        assert len(text.encode()) == width
        return author, title, text.split(" ") if fields > 1 else [text]

    path, hits, total = build_fixture(run, work, size, fields, extend)
    assert (total > LIMIT) == (shape in ("overflow", "expanded"))
    return path, hits, total


def build_fixture(run, work, size, fields, extend):
    """Extend the synthetic copy and rebuild its postings from the final field values."""
    source = run / "viewer/table/books.sqlite3"
    path = work / "books.sqlite3"
    names = [f"z{i:02}" for i in range(fields)]
    bundle = (run / "book-grid.rshb").read_text()
    line, = [s for s in bundle.splitlines() if s.startswith("V books Book ")]
    (work / "book-grid.rshb").write_text(bundle.replace(line, line + "".join(f",{k}:string" for k in names)))
    version = (run / "index-format.txt").read_text()
    (work / "index-format.txt").write_text(version)
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(path)) as db:
        src.backup(db)
        rows = db.execute("SELECT id,position,done,f0_author,f1_pages,f2_title FROM records "
                          "ORDER BY position LIMIT ?", (size,)).fetchall()
        assert len(rows) == size and rows[0][3] == "Ada"
        # Extend only the private copy, preserving the visible columns and order.
        db.execute("DELETE FROM records")
        for i, key in enumerate(names, 3):
            column = f"f{i}_{key} TEXT NOT NULL"
            db.execute("ALTER TABLE records ADD COLUMN " + column)
            db.execute("UPDATE metadata SET schema_key=schema_key||?", (", " + column,))
        slots = ",".join(["?"] * (6 + fields))
        db.execute("INSERT INTO rsh_fts_records(rsh_fts_records) VALUES('delete-all')")
        hits, postings = [], []
        for row in rows:
            key, pos, done, author, pages, title = row
            author, title, parts = extend(pos, author, title)
            assert len(parts) == fields
            db.execute(f"INSERT INTO records VALUES({slots})", (key, pos, done, author, pages, title, *parts))
            body = " ".join([author, title, *parts]).lower()
            postings.append((key, body))
            if "星河" in body:
                hits.append(tuple(map(str, (key, title, author, pages))))
        db.executemany("INSERT INTO rsh_fts_records(rowid,body) VALUES(?,?)", postings)
        db.execute("INSERT INTO rsh_fts_ready(source,format) VALUES('records',?)", (version.strip(),))
        db.commit()
        db.execute("VACUUM")
    assert len(hits) == (size + 127) // 128
    total = sum(len(body.encode()) for _, body in postings)
    return path, hits, total


def actions(shape, policy):
    # The two over-budget cases cannot fit even the normalized text alone.
    size, _, _ = SHAPES[shape]
    if policy in ("auto", "deferred", "incremental", "chunked") and shape in ("overflow", "expanded"):
        return ["budget", "scan", "scan"] + ["budget"] * 4 + ["scan", "scan"]
    if policy in ("incremental", "chunked"):
        return ["built", "hit", "hit"] + ["patch"] * 4 + ["hit", "hit"]
    if policy == "deferred":
        return ["built", "hit", "hit", "built", "defer", "defer", "defer", "built", "hit"]
    if policy == "off" or (policy == "previous" and size < 16384):
        plan = ["scan"] * 3
    elif shape in ("overflow", "expanded"):
        plan = ["scan", "limit", "scan"] if policy == "second" else ["limit", "scan", "scan"]
    else:
        plan = ["scan", "built", "hit"] if policy == "second" else ["built", "hit", "hit"]
    return plan + [plan[0]] * 4 + plan[1:]


def exercise(work, source, exe, log, shape, policy, hits, total):
    plan = iter(actions(shape, policy))
    size = SHAPES[shape][0]
    setting = {"previous": "auto", "deferred": "auto", "incremental": "incremental", "chunked": "chunked", **POLICIES}[policy]
    with producer(work, source, exe, log, setting) as (view, reader):
        initial = private_kib(view.proc.pid)
        reserved = 0

        def query(name, term, expected, action, edit_ms=0):
            nonlocal reserved
            view.send("tab", "edit select")
            sample, lines = measure(view, reader, name, ["edit commit " + term, "edit submit"],
                                    len(expected), expected[:8], action == "fts")
            tags = [s for s in lines if s.startswith(("text cache ", "text auto "))]
            patches = [s for s in lines if s.startswith("text patch ")]
            if action == "patch":
                if policy == "chunked":
                    assert "text blocks patched 1 1" in lines, lines
                patch, = patches
                assert patch.startswith(f"text patch applied {size} "), lines
                reserved = int(patch.split()[4])
                assert 0 < reserved <= LIMIT
            else:
                assert not patches, lines
            if action == "built":
                tag, = tags
                assert tag.startswith(f"text cache built {size} "), lines
                reserved = int(tag.split()[4])
                assert 0 < reserved <= LIMIT
            elif action in ("hit", "patch"):
                assert tags == [f"text cache hit {size}"] and reserved, lines
            elif action in ("budget", "defer"):
                # Only the first title changes, from Book 000001 to 青0 through 青3.
                actual = total + len(expected[0][1].encode()) - len(hits[0][1].encode())
                assert tags == [f"text auto {action} {size} {actual}"] and not reserved, lines
            elif action == "limit":
                assert tags == [f"text cache limit {LIMIT}"] and not reserved, lines
            else:
                assert not tags, lines
            return dict(**sample, action=action, edit_ms=edit_ms, reserved=reserved,
                        growth_kib=private_kib(view.proc.pid) - initial)

        for i, term in enumerate(["星", "星河", "河"]):
            yield query(f"read{i}", term, hits, next(plan))
        # One short lookup per committed edit, then reuse the last snapshot.
        for i in range(4):
            title = f"青{i}"
            view.send("press 200,180", "release 200,180", "edit commit " + title)
            start = time.perf_counter_ns()
            frame = view.send("edit submit")
            elapsed = (time.perf_counter_ns() - start) / 1e6
            assert "Saved" in frame, frame
            reserved = 0
            expected = [(hits[0][0], title, *hits[0][2:])]
            yield query(f"edit{i}", title, expected, next(plan), elapsed)
        yield query("reuse", "青", expected, next(plan))
        yield query("again", "青3", expected, next(plan))
        yield query("old", "Ada 青2", [], "fts")
        yield query("new", "Ada 青3", expected, "fts")
        yield query("boundary", "青3 " + hidden(0, shape)[:2], expected, "fts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=4)
    mode.add_argument("--check", action="store_true", help="verify auto, incremental and chunked once per layout")
    compare = parser.add_mutually_exclusive_group()
    compare.add_argument("--baseline", type=Path, help="compare the previous row-only auto observer with off and auto")
    compare.add_argument("--deferred-baseline", type=Path, help="compare auto that deferred after a single lookup")
    compare.add_argument("--incremental", action="store_true", help="compare off, auto and incremental")
    args = parser.parse_args()
    baseline = args.baseline or args.deferred_baseline
    if (baseline or args.incremental) and args.check:
        parser.error("policy comparisons require a timing run")
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    rounds = 1 if args.check else args.rounds
    policies = list(POLICIES)
    if args.check:
        policies = ["auto", "incremental", "chunked"]
    elif args.incremental:
        policies = ["off", "auto", "incremental"]
    if baseline:
        baseline = baseline.resolve()
        policies = ["off", "previous" if args.baseline else "deferred", "auto"]
    signal.signal(signal.SIGALRM, timeout)
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="stress.", dir=run))
    print("Stress evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(exe), rounds=rounds, policies=policies,
                   sqlite=sqlite3.sqlite_version, shapes={}, cases={}, workloads={})
    if baseline:
        summary["baseline"] = digest(baseline)
    with (out / "events.csv").open("w") as stream:
        columns = "trial shape policy busy_pct case matches action frame_ms cpu_ms edit_ms reserved growth_kib"
        writer = csv.DictWriter(stream, fieldnames=columns.split())
        writer.writeheader()
        for shape, (size, fields, width) in SHAPES.items():
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                work = Path(tmp)
                source, hits, total = fixture(run, work, shape)
                original = digest(source)
                summary["shapes"][shape] = dict(rows=size, hidden_fields=fields, hidden_bytes=width,
                                                 normalized_bytes=total)
                groups = {}
                workloads = {policy: [] for policy in policies}
                for trial in range(rounds):
                    shift = trial % len(policies)
                    for policy in policies[shift:] + policies[:shift]:
                        log = out / f"{shape}-{policy}-{trial}.log"
                        observer = baseline if policy in ("previous", "deferred") else exe
                        tick, idle = cpu()
                        samples = list(exercise(work, source, observer, log, shape, policy, hits, total))
                        end, rest = cpu()
                        busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                        reads = [s for s in samples if s["case"].startswith("read")]
                        edits = [s for s in samples if s["case"].startswith("edit")]
                        workloads[policy].append(dict(
                            reads_ms=sum(s["frame_ms"] for s in reads),
                            edits_ms=sum(s["edit_ms"] for s in edits),
                            rechecks_ms=sum(s["frame_ms"] for s in edits),
                            resume_ms=sum(s["frame_ms"] for s in samples if s["case"] in ("reuse", "again")),
                            short_ms=sum(s["frame_ms"] for s in samples if s["action"] != "fts"),
                            skips=sum(s["action"] == "budget" for s in samples),
                            deferred=sum(s["action"] == "defer" for s in samples),
                            patches=sum(s["action"] == "patch" for s in samples),
                            builds=sum(s["action"] == "built" for s in samples),
                            limits=sum(s["action"] == "limit" for s in samples)))
                        for sample in samples:
                            writer.writerow(dict(trial=trial, shape=shape, policy=policy, busy_pct=busy, **sample))
                            groups.setdefault(f"{shape}/{policy}/{sample['case']}", []).append(sample)
                        stream.flush()
                assert digest(source) == original
                for policy, trials in workloads.items():
                    summary["workloads"][f"{shape}/{policy}"] = {
                        name: describe([trial[name] for trial in trials]) for name in trials[0]}
                for key, group in groups.items():
                    summary["cases"][key] = {metric: describe([r[metric] for r in group])
                                             for metric in ("frame_ms", "cpu_ms", "edit_ms", "reserved", "growth_kib")}
                print(f"PASS {shape} hidden fields, four edits, cache decisions and FTS5", flush=True)
    assert summary["shapes"]["long"]["normalized_bytes"] == summary["shapes"]["split"]["normalized_bytes"]
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
