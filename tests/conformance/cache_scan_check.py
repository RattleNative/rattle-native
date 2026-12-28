"""Exercise all staged scan variants through the software table protocol."""
import argparse
from contextlib import closing
import os
from pathlib import Path
import signal
import sqlite3
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent))
from cache_scan import LARGE_ROWS, ORDER, SCAN, SELECT, alternate, build, inputs
from cache_bitmap_check import extra_cases, instrument_bitmap
from cache_match_check import UNORDERED, exercise, expected, instrument_match, search
from table_filter import producer
from table_paging import check, timeout


def verify(source, out, *, bitmap=False):
    hashes = inputs(source)
    out.mkdir()
    fixture = source / "short"
    books = fixture / "viewer/table/books.sqlite3"
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        records = [tuple(map(str, row)) for row in db.execute(
            "SELECT id,f2_title,f0_author,f1_pages FROM records WHERE instr(f3_z00, '地') ORDER BY position")]
        assert len(records) == 100 and [r[1] for r in records] == [
            f"Book {i:06}" for i in range(LARGE_ROWS - 99, LARGE_ROWS + 1)]
        assert records != sorted(records, key=lambda r: int(r[0]))
        damaged = {}
        for kind, assignment in (("hidden", "f3_z00=CAST(x'80' AS TEXT)"), ("visible", "f0_author=char(10)")):
            damaged[kind] = out / (kind + ".sqlite3")
            with closing(sqlite3.connect(damaged[kind])) as copy:
                db.backup(copy)
                # Beyond both the prediction and first block, outside the 100 matches.
                assert copy.execute(f"UPDATE records SET {assignment} WHERE position=18000").rowcount == 1
                copy.commit()

    src = (source / "on/short/book-software").resolve(strict=True).parent / "src"
    variants = (("index", SELECT + ORDER, None), ("sort", SELECT + SCAN, alternate),
                ("match", UNORDERED, instrument_match))
    if bitmap:
        variants += (("bitmap", UNORDERED, instrument_bitmap),)
    for variant, sql, transform in variants:
        folder = out / variant
        exe = build(src, folder, transform, "cache_scan_probe.c")

        def session(name, path=books):
            return producer(fixture, path, exe, folder / (name + ".log"), "adaptive")

        with patch.dict(os.environ, PAGED_PROBE=""):
            with session("order") as (view, _):
                view.send("tab", "edit commit 地", "edit submit")
                view.settle()
                check(view, records, 0)
                lines = view.log.read_text().splitlines()
                assert [s for s in lines if s.startswith("full scan ")] == ["full scan " + sql]
                costs, = [s for s in lines if s.startswith("sqlite misses ")]
                spill = int(costs.split()[-1])
                # A full sort may stay in memory on some SQLite builds.
                if spill != -1 and variant != "sort":
                    assert spill == 0
                print(variant, costs)
                for first in range(8, 100, 8):
                    if "query-pending" in view.send("pagedown"):
                        view.settle()
                    check(view, records, min(first, 92))
            if variant in ("match", "bitmap"):
                exercise(session, books, folder, bitmap=variant == "bitmap")
            if variant == "bitmap":
                extra_cases(source, folder, session, expected, search)
            for kind, path in damaged.items():
                with session(kind, path) as (view, _):
                    before = view.rows()
                    view.send("tab", "edit commit 地", "edit submit")
                    assert "invalid: SQLite store" in view.settle() and view.rows() == before
                    assert "full scan " + sql in view.log.read_text().splitlines()
                    lines = view.log.read_text().splitlines()
                    assert "query failed 1 invalid: SQLite store" in lines
                    assert not any(s.startswith(("text cache built", "query applied ")) for s in lines)

        with patch.dict(os.environ, PAGED_PROBE="short"):
            for name in ("replace", "close"):
                with session(name) as (view, _):
                    before = view.rows()
                    view.send("tab", "edit commit 地")
                    view.wait("paused short")
                    assert view.rows() == before
                    if name == "replace":
                        view.send("edit select", "edit commit 乾", "edit submit")
                        view.settle()
                        assert not view.rows()
                lines = view.log.read_text().splitlines()
                assert "full scan " + sql in lines
                assert "released short" in lines and "query discarded 1 SQLite interrupted" in lines
                applied = [s for s in lines if s.startswith("query applied ")]
                assert applied == (["query applied 2"] if name == "replace" else []), applied
        print("PASS", variant, "100 ordered rows, hidden and visible validation, replace and close")
    assert inputs(source) == hashes


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, timeout)
    os.environ.pop("PAGED_RELEASE_ON_INPUT", None)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--bitmap", action="store_true")
    args = parser.parse_args()
    verify(args.source.resolve(), args.out.resolve(), bitmap=args.bitmap)
