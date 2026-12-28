"""Extra software-reader assertions for the unordered adaptive cache attempt."""
from contextlib import closing
import os
import sqlite3
from unittest.mock import patch

from cache_bitmap_check import check_bitmap
from cache_match import UNORDERED, match_only
from cache_scan import ORDER, SELECT
from cache_worker import replace_once
from table_paging import check


def instrument_match(text):
    text = 'unsafe extern "C" { fn match_checkpoint(); }\n' + match_only(text)
    marker = "        hits.sort_unstable_by_key(|pair| pair.0);"
    text = replace_once(text, marker, marker + "\n        unsafe { match_checkpoint(); }")
    text = replace_once(text, "if hits.len() == MAX_HITS { return Ok(None); }",
                        'if hits.len() == MAX_HITS { eprintln!("cap {}", hits.capacity()); return Ok(None); }')
    marker = "        Ok(Some(result))\n    }\n}"
    return replace_once(text, marker, '''        eprintln!("hits {} {} {} {} {}", hits.len(), hits.capacity(),
                  result.last_id.unwrap_or(0), result.max_stride, result.rows.len());
''' + marker)


def expected(db, term):
    rows = db.execute("SELECT position,id,f2_title,f0_author,f1_pages,f3_z00 FROM records ORDER BY position")
    records, previous, stride = [], -1, 0
    for pos, key, title, author, pages, hidden in rows:
        if term.lower() in f"{author} {title} {hidden}".lower():
            records.append(tuple(map(str, (key, title, author, pages))))
            stride = max(stride, pos - previous)
            previous = pos
    return records, stride


def search(view, term):
    view.send("tab", "edit select", "edit commit " + term, "edit submit")
    return view.settle()


def exercise(session, books, folder, *, bitmap=False):
    name = "bitmap" if bitmap else "match"
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as original:
        for label, term, count in (("none", "乾", 0), ("unicode", "İ", 1), ("sparse", "星河", 144),
                                   ("boundary", "風", 16384), ("over", "風", 16385),
                                   ("dense", "a", 18432), ("fits", "地", 100)):
            path = books
            if label in ("boundary", "over", "fits"):
                path = folder / (label + ".sqlite3")
                with closing(sqlite3.connect(path)) as copy:
                    original.backup(copy)
                    if label != "fits":
                        copy.execute("UPDATE records SET f3_z00=replace(f3_z00,'山林','風雨') WHERE position<?", (count,))
                    else:
                        copy.execute("UPDATE records SET f3_z00=substr(f3_z00,-20)")
                    copy.commit()
            with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
                records, stride = expected(db, term)
            assert len(records) == count, (label, len(records))
            with session(label, path) as (v, _):
                search(v, term)
                assert v.rows() == records[:8], label
                lines = v.log.read_text().splitlines()
                scans = [s.removeprefix("full scan ") for s in lines if s.startswith("full scan ")]
                fallback = label == "fits" or (not bitmap and label in ("dense", "over"))
                assert scans == ([UNORDERED, SELECT + ORDER] if fallback else [UNORDERED]), (label, scans)
                assert f"page 0 {count} {min(count, 24)} 0" in lines, label
                if fallback:
                    assert not any(s.startswith(("hits ", "bitmap ")) for s in lines)
                    if label != "fits":
                        assert "cap 16384" in lines
                    else:
                        assert any(s.startswith("text cache built 18432 ") for s in lines)
                        search(v, "圖")
                        assert "text cache hit 18432" in v.log.read_text()
                        check(v, records, 0)
                elif bitmap:
                    check_bitmap(lines, records, stride, 18432)
                else:
                    line, = [s for s in lines if s.startswith("hits ")]
                    size, capacity, last, gap, materialized = map(int, line.split()[1:])
                    assert size == count <= capacity <= 16384
                    assert last == (int(records[-1][0]) if count else 0)
                    assert gap == stride and materialized == min(count, 24)
                if count > 8:
                    if "query-pending" in v.send("end"):
                        v.settle()
                    check(v, records, count - 8)
            print("PASS", name, label, count)

        # A nonmatching malformed field beyond the hit cap in rowid order
        # still has to fail the ordered retry, even after a page is full.
        broken = folder / "late.sqlite3"
        with closing(sqlite3.connect(broken)) as copy:
            original.backup(copy)
            row = copy.execute("SELECT max(id) FROM records WHERE position>64").fetchone()[0]
            assert copy.execute("SELECT count(*) FROM records WHERE id<?", (row,)).fetchone()[0] > 16384
            copy.execute("UPDATE records SET f3_z00=char(10) WHERE id=?", (row,))
            copy.commit()
        with session("late", broken) as (v, _):
            before = v.rows()
            assert "invalid: SQLite store" in search(v, "山") and v.rows() == before
            lines = v.log.read_text().splitlines()
            if bitmap:
                assert [s for s in lines if s.startswith("full scan ")] == ["full scan " + UNORDERED]
            else:
                assert "cap 16384" in lines and "full scan " + SELECT + ORDER in lines
            assert "query failed 1 invalid: SQLite store" in lines
            assert not any(s.startswith(("text cache built", "query applied ")) for s in lines)
        print("PASS", name, "validation after cap")

    with patch.dict(os.environ, PAGED_PROBE="matches"):
        with session("cancel-hits") as (v, _):
            v.send("tab", "edit commit 地")
            v.wait("paused matches")
            v.send("edit select", "edit commit 乾", "edit submit")
            v.settle()
            assert not v.rows()
        lines = v.log.read_text().splitlines()
        assert "released matches" in lines and "query discarded 1 SQLite interrupted" in lines
        assert [s for s in lines if s.startswith("query applied ")] == ["query applied 2"]
    print("PASS", name, "cancellation during bitmap traversal" if bitmap else "cancellation after sorting")
