"""Verify three-range selection, including both mistakes, on synthetic Book copies."""
from contextlib import closing
import json
import os
from pathlib import Path
import signal
import sqlite3
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent))
from cache_bitmap import bitmap
from cache_bitmap_check import large_fixture
from cache_cold import inputs
from cache_match import UNORDERED
from cache_match_check import expected, search
from cache_scan import SELECT, ORDER, build
from cache_select import instrument_select
from table_filter import producer
from table_paging import check, digest, timeout


READERS = {"index": None, "bitmap": bitmap, "select": instrument_select}
ORDERED = SELECT + ORDER
SAMPLE = 64
# First full scans for the bitmap control and selector, then the exact
# policy outcome required for all three readers. The index always scans once.
ROUTES = {
    "fits": ([UNORDERED, ORDERED], [ORDERED], "built"),
    "overflow": ([UNORDERED], [UNORDERED], "limit"),
    "regular": ([ORDERED], [UNORDERED], "budget"),
    "under": ([UNORDERED], [ORDERED], "limit"),
    "over": ([UNORDERED, ORDERED], [UNORDERED, ORDERED], "built"),
    "deferred": ([ORDERED], [ORDERED], "defer"),
    "over-deferred": ([ORDERED], [UNORDERED, ORDERED], "defer"),
    "small": ([ORDERED], [ORDERED], "off"),
    "large": ([UNORDERED], [UNORDERED], "limit"),
}


def ranges(rows):
    if rows < 3 * SAMPLE:
        return ()
    return 0, (rows - SAMPLE) // 2, rows - SAMPLE


def samples(db):
    rows, = db.execute("SELECT count(*) FROM records").fetchone()
    values, size = [], 0
    for start in ranges(rows):
        batch = db.execute("SELECT f0_author,f2_title,f3_z00 FROM records WHERE position BETWEEN ? AND ?",
                           (start, start + SAMPLE - 1)).fetchall()
        assert len(batch) == SAMPLE
        size += sum(len(" ".join(row).lower().encode()) for row in batch)
        values.append(f"sample {start} {size}")
    if values:
        values.append(f"estimate {rows} {size * rows // (3 * SAMPLE)}")
    return values


def fixtures(source, out):
    report = json.loads((source / "summary.json").read_text())
    short = source / "short/viewer/table/books.sqlite3"
    regular = source / "regular/viewer/table/books.sqlite3"
    assert digest(regular) == report["databases"]["regular"]["sha256"]
    paths = dict(overflow=short, regular=regular, large=large_fixture(source, out / "large"))
    for name in ("fits", "under", "over", "deferred", "over-deferred", "small", "bad-sample", "bad-late"):
        path = paths[name] = out / (name + ".sqlite3")
        src = regular if name.endswith("deferred") else short
        with closing(sqlite3.connect(src.as_uri() + "?mode=ro", uri=True)) as original, closing(sqlite3.connect(path)) as db:
            original.backup(db)
            rows, = db.execute("SELECT count(*) FROM records").fetchone()
            starts = ranges(rows)
            if name == "small":
                db.execute("DELETE FROM records WHERE position>=?", (3 * SAMPLE - 1,))
            elif name.startswith("bad-"):
                pos = starts[1] if name == "bad-sample" else starts[1] - 1
                db.execute("UPDATE records SET f3_z00=CAST(x'80' AS TEXT) WHERE position=?", (pos,))
            else:
                # Shorten just the samples, everything except the samples,
                # or everything except the prefix. Keep the searchable suffix.
                within = "(" + " OR ".join("position BETWEEN ? AND ?" for _ in starts) + ")"
                bounds = [x for start in starts for x in (start, start + SAMPLE - 1)]
                clause, args = {"under": (within, bounds), "over": ("NOT " + within, bounds),
                                "over-deferred": ("NOT " + within, bounds),
                                "fits": ("1", []), "deferred": ("position>=?", [SAMPLE])}[name]
                db.execute("UPDATE records SET f3_z00=substr(f3_z00,-20) WHERE " + clause, args)
            db.commit()
    return paths


def scan_lines(lines):
    return [s.removeprefix("full scan ") for s in lines if s.startswith("full scan ")]


def evidence(lines, name, arm, oracle):
    bitmap_scans, selected_scans, outcome = ROUTES[name]
    expected_scans = {"index": [ORDERED], "bitmap": bitmap_scans, "select": selected_scans}
    observed = [s for s in lines if s.startswith(("sample ", "estimate "))]
    assert observed == (oracle if arm == "select" else []), (name, arm, observed)
    assert scan_lines(lines) == expected_scans[arm], (name, arm, scan_lines(lines))
    tags = [s for s in lines if s.startswith("text ")]
    if outcome == "off":
        assert not tags
    else:
        prefix = "text cache " if outcome in ("limit", "built") else "text auto "
        assert any(s.startswith(prefix + outcome + " ") for s in tags), tags
    counters, = [s.split() for s in lines if s.startswith("sqlite misses ")]
    assert int(counters[2]) >= 0 and counters[3] == "spill" and int(counters[4]) in (-1, 0)
    return dict(scans=len(scan_lines(lines)), misses=int(counters[2]), spill=int(counters[4]), cache=tags)


def verify_case(fixture, path, name, readers, out):
    outcome = ROUTES[name][-1]
    term = "a" if name in ("small", "large", "regular", "overflow") else "地"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        records, _ = expected(db, term)
        oracle = samples(db)
        sql = SELECT + f" WHERE position>=?1 ORDER BY position LIMIT {SAMPLE}"
        plan = [r[3] for r in db.execute("EXPLAIN QUERY PLAN " + sql, (0,))]
        assert len(plan) == 1 and plan[0].startswith("SEARCH records USING INDEX records_position "), plan
    costs = {}
    for arm, exe in readers.items():
        log = out / arm / (name + ".log")
        with producer(fixture, path, exe, log, "adaptive") as (v, _):
            search(v, term)
            check(v, records, 0)
            lines = log.read_text().splitlines()
            assert f"page 0 {len(records)} {min(24, len(records))} 0" in lines
            costs[arm] = evidence(lines, name, arm, oracle)
            assert costs[arm]["cache"] == costs["index"]["cache"], (name, costs)
            if outcome in ("built", "defer"):
                if outcome == "defer":
                    search(v, "圖")
                    assert "text cache built" in log.read_text()
                built = log.read_text().splitlines()
                search(v, "地圖")
                check(v, records, 0)
                hit = log.read_text().splitlines()[len(built):]
                assert any(s.startswith("text cache hit ") for s in hit)
                assert not scan_lines(hit) and not any(s.startswith("sample ") for s in hit)
            if "query-pending" in v.send("end"):
                v.settle()
            check(v, records, len(records) - 8)
    print("PASS", name, outcome, "scans", *(c["scans"] for c in costs.values()), flush=True)
    return dict(term=term, matches=len(records), samples=oracle, plan=plan, readers=costs)


def invalid_and_cancel(fixture, paths, exe, out):
    for name in ("bad-sample", "bad-late"):
        log = out / (name + ".log")
        with producer(fixture, paths[name], exe, log, "adaptive") as (v, _):
            before = v.rows()
            assert "invalid: SQLite store" in search(v, "地") and v.rows() == before
            lines = log.read_text().splitlines()
            assert scan_lines(lines) == ([] if name == "bad-sample" else [UNORDERED])
            assert not any(s.startswith(("text cache built", "query applied ")) for s in lines)
    for name, gate in (("overflow", "sample"), ("overflow", "short"), ("fits", "short")):
        for action in ("close", "replace"):
            log = out / f"{name}-{gate}-{action}.log"
            with patch.dict(os.environ, PAGED_PROBE=gate), producer(fixture, paths[name], exe, log, "adaptive") as (v, _):
                before = v.rows()
                v.send("tab", "edit commit 地")
                v.wait("paused " + gate)
                assert v.rows() == before
                if action == "replace":
                    v.send("edit select", "edit commit 乾", "edit submit")
                    v.settle()
                    assert not v.rows()
            lines = log.read_text().splitlines()
            assert "released " + gate in lines and "query discarded 1 SQLite interrupted" in lines
            stale = lines[:lines.index("query discarded 1 SQLite interrupted")]
            assert "query ready 1" not in stale and not any(s.startswith("text cache built") for s in stale)
            assert scan_lines(stale) == ([] if gate == "sample" else ROUTES[name][1])
            assert [s for s in lines if s.startswith("query applied ")] == (["query applied 2"] if action == "replace" else [])
    print("PASS validation, replacement and close")


def verify(source, out):
    hashes = inputs(source)
    out.mkdir()
    paths = fixtures(source, out)
    before = {k: digest(v) for k, v in paths.items()}
    src = (source / "on/short/book-software").resolve(strict=True).parent / "src"
    readers = {name: build(src, out / name, transform, "cache_select_probe.c")
               for name, transform in READERS.items()}
    fixture = source / "short"
    with patch.dict(os.environ, PAGED_PROBE=""):
        results = {name: verify_case(fixture, paths[name], name, readers, out) for name in ROUTES}
        for a, b in (("fits", "under"), ("overflow", "over"), ("regular", "over-deferred")):
            assert results[a]["samples"] == results[b]["samples"]
        invalid_and_cancel(fixture, paths, readers["select"], out / "select")
    assert inputs(source) == hashes and {k: digest(v) for k, v in paths.items()} == before
    (out / "selection.json").write_text(json.dumps(dict(inputs=hashes, databases=before, results=results), indent=2) + "\n")


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, timeout)
    os.environ.pop("PAGED_RELEASE_ON_INPUT", None)
    verify(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
