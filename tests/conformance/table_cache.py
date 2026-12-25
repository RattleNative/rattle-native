"""Compare short-search policies on isolated copies of the synthetic Book fixture."""
import argparse
from contextlib import closing
import csv
import json
from pathlib import Path
import signal
import sqlite3
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from table_filter import measure, private_kib, producer
from table_paging import cpu, describe, digest, timeout


POLICIES = {"off": None, "first": "1", "second": "second", "auto": "auto"}
SIZES = (1000, 10000, 16383, 16384, 50000, 100000)


def fixture(source, path, size):
    # Keep FTS5 consistent with the smaller private copy. SQLite lower()
    # alone cannot normalize the accented characters in the fixture.
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(path)) as db:
        src.backup(db)
        version, = db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone()
        db.execute("DELETE FROM records WHERE position>=?", (size,))
        rows = db.execute("SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position").fetchall()
        assert len(rows) == size and rows[0][1:3] == ("Book 000001", "Ada")
        if size < 100000:
            db.execute("INSERT INTO rsh_fts_records(rsh_fts_records) VALUES('delete-all')")
            db.executemany("INSERT INTO rsh_fts_records(rowid,body) VALUES(?,?)",
                           ((key, (author + " " + title).lower()) for key, title, author, _ in rows))
            db.execute("INSERT INTO rsh_fts_ready(source,format) VALUES('records',?)", (version,))
        db.commit()
    return rows


def queries(rows):
    # Independent oracle for both snapshots. The third search puts the
    # first book on screen so a real table edit can invalidate the reader.
    for name, term in [("first", "地"), ("second", "地圖"), ("third", "a"),
                       ("edited", "新"), ("again", "新書"), ("repeat", "書"), ("fts", "Ada 新書")]:
        if name == "edited":
            key, _, author, pages = rows[0]
            rows[0] = (key, "新書", author, pages)
        needle = term.lower()
        hits = [r for r in rows if needle in (r[2] + " " + r[1]).lower()]
        yield name, term, len(hits), [tuple(map(str, row)) for row in hits[:8]]


def exercise(run, source, exe, log, policy, size, steps):
    build = {"off": None, "first": 1, "second": 2, "auto": 1 if size >= 16384 else None}[policy]
    with producer(run, source, exe, log, POLICIES[policy]) as (view, reader):
        initial = private_kib(view.proc.pid)
        for i, (name, term, count, expected) in enumerate(steps):
            if name == "edited":
                view.send("press 200,180", "release 200,180", "edit commit 新書", "edit submit")
                assert "Saved" in view.frame and view.rows()[0][1] == "新書", view.frame
            if name in ("first", "edited"):
                reserved = 0
            view.send("tab", "edit select")
            indexed = name == "fts"
            sample, lines = measure(view, reader, name, ["edit commit " + term, "edit submit"],
                                    count, expected, indexed)
            tags = [s.split() for s in lines if s.startswith("text cache ")]
            ordinal = i % 3 + 1
            action = "fts" if indexed else "scan"
            if not indexed and build and ordinal >= build:
                action = "built" if ordinal == build else "hit"
                tag, = tags
                assert tag[2:4] == [action, str(size)], lines
                if action == "built":
                    reserved = int(tag[4])
                    assert 0 < reserved <= 8 * 1024 * 1024
            else:
                assert not tags, lines
            yield dict(**sample, action=action, reserved=reserved,
                       growth_kib=private_kib(view.proc.pid) - initial)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    parser.add_argument("--rounds", type=int, default=8)
    args = parser.parse_args()
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    signal.signal(signal.SIGALRM, timeout)
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="policies.", dir=run))
    print("Policy evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(exe), rounds=args.rounds,
                   sqlite=sqlite3.sqlite_version, cases={})
    with (out / "events.csv").open("w") as stream, tempfile.TemporaryDirectory(dir=out) as work:
        fields = "trial rows policy busy_pct case matches action frame_ms cpu_ms reserved growth_kib".split()
        writer = csv.DictWriter(stream, fieldnames=fields)
        writer.writeheader()
        for size in SIZES:
            source = Path(work) / f"books-{size}.sqlite3"
            steps = list(queries(fixture(books, source, size)))
            original = digest(source)
            groups = {}
            for trial in range(args.rounds):
                # Each policy occupies every position once per four rounds.
                order = list(POLICIES)
                shift = trial % len(order)
                for policy in order[shift:] + order[:shift]:
                    log = out / f"{size}-{policy}-{trial}.log"
                    tick, idle = cpu()
                    samples = list(exercise(run, source, exe, log, policy, size, steps))
                    end, rest = cpu()
                    busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
                    for sample in samples:
                        writer.writerow(dict(trial=trial, rows=size, policy=policy, busy_pct=busy, **sample))
                        groups.setdefault(f"{size}/{policy}/{sample['case']}", []).append(sample)
                    stream.flush()
            assert digest(source) == original
            for key, group in groups.items():
                summary["cases"][key] = {metric: describe([r[metric] for r in group])
                                         for metric in ("frame_ms", "cpu_ms", "reserved", "growth_kib")}
            print(f"PASS {size} rows, four policies, edit and FTS5", flush=True)
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
