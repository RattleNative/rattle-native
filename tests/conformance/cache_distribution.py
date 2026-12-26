"""Compare flat and block sessions before choosing a policy from normalized row lengths."""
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
import cache_batch
import cache_compare
from cache_stress import build_fixture
from table_paging import cpu, digest, timeout


ROWS = 16384
# Trial cutoff only. At 32 bytes per row, 256 uniform rows occupy 8 KiB.
SHORT = 32
LAYOUTS = ("uniform", "interleaved", "clustered", "rare-wide", "late-wide", "lowercase")
BOOK = ("single", "dense", "scattered")


def profile(lengths):
    # Nearest-rank p95. Use the integer total for the decision before rounding.
    n = len(lengths)
    p95 = sorted(lengths)[n - 1 - n // 20]
    total = sum(lengths)
    short = total <= n * SHORT
    return dict(mean=round(total / n, 3), p95=p95,
                mean_only="auto" if short else "adaptive",
                mean_and_p95="auto" if short and p95 <= SHORT else "adaptive")


def profiles(lengths):
    # Eight consecutive rows from the center of each eighth. A single
    # regular stride could repeatedly sample the same slot of a periodic run.
    starts = [(2 * i + 1) * len(lengths) // 16 - 4 for i in range(8)]
    spread = [v for start in starts for v in lengths[start:start + 8]]
    return dict(prefix=profile(lengths[:64]), spread=profile(spread), full=profile(lengths))


def hidden(shape, pos):
    marker = "星河" if pos % 128 == 0 else "海洋"
    # The visible text, two separators and the marker take 22 bytes.
    if shape == "lowercase":
        return "İ" * 4 + marker  # 30 bytes before lowercasing, 34 after
    if shape == "uniform":
        width = 32
    elif shape == "interleaved":
        width = 88 if pos % 8 == 7 else 24
    elif shape == "clustered":
        width = 88 if pos >= 7 * ROWS // 8 else 24
    elif shape == "rare-wide":
        width = 280 if pos % 32 == 31 else 24
    else:
        assert shape == "late-wide"
        width = 24 if pos < 64 else 400
    return "x" * (width - 22) + marker


def fixture(run, work, shape):
    lengths = []

    def extend(pos, author, title):
        author, title = "Ada", f"Book {pos + 1:06}"
        extra = hidden(shape, pos)
        lengths.append(len(f"{author} {title} {extra}".lower().encode()))
        return author, title, [extra]

    db, hits, total = build_fixture(run, work, ROWS, 1, extend)
    assert len(lengths) == ROWS and sum(lengths) == total
    return db, hits, lengths


def compare(work, source, shape, records, lengths, args, out, writer):
    original = digest(source)
    profiles_by_sample = profiles(lengths)
    summary = dict(rows=len(lengths), samples=profiles_by_sample)
    observations = {"auto": [], "adaptive": []}
    reference = None
    book = shape in BOOK
    for trial in range(args.rounds):
        order = ("auto", "adaptive") if trial % 2 == 0 else ("adaptive", "auto")
        for slot, policy in enumerate(order):
            log = out / f"{shape}-{trial}-{policy}.log"
            start, idle = cpu()
            if book:
                samples = list(cache_batch.exercise(work, source, args.observer, log, policy,
                                                    shape, records, warm=True))
            else:
                samples = list(cache_compare.exercise(work, source, args.observer, log, shape,
                                                      policy, records, sum(lengths), size=len(lengths)))
            end, rest = cpu()
            busy = round(100 * (1 - (rest - idle) / max(1, end - start)), 2)
            if args.check:
                cache_batch.check_readers(log, opens=5 if book else 7)
            # Both representations must actually fit and answer the same queries.
            signature = [(row["case"], row["matches"]) for row in samples]
            if reference is None:
                reference = signature
            assert signature == reference, (shape, policy, signature, reference)
            cold, warm = samples[:2]
            edits = [row for row in samples if row["case"] in ("save", "paste", "undo", "redo", "replace")]
            assert cold["action"] == "built" and warm["action"] == "hit"
            assert len(edits) == (3 if book else 4)
            assert all(row["action"] == ("built" if policy == "auto" else "patch") for row in edits)
            for row in samples:
                writer.writerow(dict(shape=shape, trial=trial, slot=slot, policy=policy, busy_pct=busy, **row))
            observations[policy].append(dict(
                cold_kib=cold["growth_kib"], cold_bytes=cold["reserved"],
                cold_ms=cold["frame_ms"], warm_ms=warm["frame_ms"],
                edit_search_ms=sum(row["frame_ms"] for row in edits),
                final_kib=samples[-1]["growth_kib"], busy_pct=busy))
            assert digest(source) == original
    for policy, runs in observations.items():
        summary[policy] = {key: round(median(r[key] for r in runs), 3) for key in runs[0]}
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=6, help="even number of timing pairs")
    mode.add_argument("--check", action="store_true", help="one pair with the SQLite reader probe")
    args = parser.parse_args()
    if args.check:
        args.rounds = 1
    elif args.rounds < 2 or args.rounds > 50 or args.rounds % 2:
        parser.error("expected an even number of rounds from 2 to 50")
    signal.signal(signal.SIGALRM, timeout)
    run = args.fixtures.resolve()
    args.observer = args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="distribution.", dir=run))
    print("Distribution evidence:", out, flush=True)
    summary = dict(books=digest(books), observer=digest(args.observer), sqlite=sqlite3.sqlite_version,
                   rounds=args.rounds, reader_check=args.check, cutoff=SHORT, workloads={})
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        records = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position")]
    assert len(records) == 100000
    lengths = [len((author + " " + title).lower().encode()) for _, title, author, _ in records]
    with (out / "events.csv").open("w", newline="") as stream:
        fields = "shape trial slot policy busy_pct case matches action frame_ms cpu_ms write_ms reserved growth_kib huge_delta_kib"
        writer = csv.DictWriter(stream, fieldnames=fields.split())
        writer.writeheader()
        for shape in BOOK + LAYOUTS:
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                work = Path(tmp)
                base, source, hits, widths = run, books, records, lengths
                if shape not in BOOK:
                    base = work
                    source, hits, widths = fixture(run, work, shape)
                summary["workloads"][shape] = compare(base, source, shape, hits, widths, args, out, writer)
                stream.flush()
                print(f"PASS {shape} flat and block searches, edits, undo, redo and FTS5", flush=True)
    assert digest(books) == summary["books"] and digest(args.observer) == summary["observer"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
