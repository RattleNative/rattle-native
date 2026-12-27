"""Compare reader counts and data sizes at a fixed per-window allowance."""
from contextlib import closing
from itertools import product
import json
from pathlib import Path
import sqlite3
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_limit import LARGE_BYTES, LARGE_ROWS, ROWS, TEXT, hidden, stage_books
from cache_pressure import SCALE, TERMS, WINDOWS
from cache_sweep import inputs, run_pairs, schedule, summarize
from latency_driver import verify_output
from table_paging import digest


CASES = tuple(product(WINDOWS, SCALE))
DATABASE = "viewer/table/books.sqlite3"


def large_field(shape, pos):
    # Positions 0..63 and 256..319 have identical hidden text. Swap the
    # shorter segment between them to change only the 64-row prediction.
    start = {"short": 0, "regular": 256}[shape]
    text = hidden("over", pos, LARGE_ROWS)
    if start <= pos < start + 64:
        return text[len(TEXT) // 4:]
    return text


def verify_database(path, rows):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA quick_check").fetchall() == [("ok",)]
        assert db.execute("SELECT count(*) FROM records").fetchone() == (rows,)
        for term in TERMS:
            matches = db.execute("SELECT position FROM records WHERE instr(f3_z00, ?) ORDER BY position",
                                 (term,)).fetchall()
            assert matches == [(i,) for i in range(rows - 100, rows)]
        hits = db.execute("SELECT count(*) FROM rsh_fts_records WHERE body MATCH 'book'").fetchone()
        assert hits == (rows,)


def stage(source, run):
    expected = inputs(source)
    books = json.loads((source / "summary.json").read_text())["books"]
    # The original --pressure launcher links back to the synthetic source.
    original = (source / "over/book-demo").resolve(strict=True).parent
    if digest(original / DATABASE) != books:
        raise ValueError("expected the original paged software fixture")
    for name in ("over", "rattle-window"):
        (run / name).symlink_to(source / name)
    for shape in ("short", "regular"):
        stage_books(original, run / shape, lambda pos: large_field(shape, pos), LARGE_BYTES, LARGE_ROWS)
    databases = {}
    for shape in SCALE:
        path = run / shape / DATABASE
        rows = ROWS if shape == "over" else LARGE_ROWS
        verify_database(path, rows)
        databases[shape] = dict(rows=rows, sha256=digest(path), size=path.stat().st_size)
        for arm in ("on", "off"):
            folder = run / arm / shape
            folder.mkdir(parents=True)
            for name in ("book-demo", "book-grid.rshb", "index-format.txt", "viewer", "rattle-frame"):
                (folder / name).symlink_to(run / shape / name)
            (folder / "book-software").symlink_to(source / arm / "desktop")
    assert databases["short"]["sha256"] != databases["regular"]["sha256"]
    assert digest(original / DATABASE) == books
    return dict(inputs=expected, books=books, databases=databases)


def benchmark(source, run, rounds):
    verify_output(run)
    plan = list(schedule(rounds, CASES))
    report = stage(source, run)
    groups = run_pairs(run, plan, attempts=300)
    assert inputs(source) == report["inputs"]
    for shape, record in report["databases"].items():
        assert digest(run / shape / DATABASE) == record["sha256"]
    report.update(rounds=rounds, profiles=summarize(groups, rounds, CASES))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
