"""Protocol checks and synthetic input for the staged position bitmap."""
from contextlib import closing
import json
import sqlite3

from cache_bitmap import bitmap
from cache_match import UNORDERED
from cache_stress import build_fixture
from cache_worker import replace_once
from table_paging import check, digest


def instrument_bitmap(text):
    text = 'unsafe extern "C" { fn match_checkpoint(); }\n' + bitmap(text)
    marker = "            if i % 32 == 0 && cancelled()"
    text = replace_once(text, marker, "            if i == 32 { unsafe { match_checkpoint(); } }\n" + marker)
    marker = "        Ok(Some(result))\n    }\n}"
    return replace_once(text, marker, '''        eprintln!("bitmap {} {} {} {} {} {} {}", bits.len(), bits.capacity(),
                  result.total, result.last_id.unwrap_or(0), result.max_stride, first.len(), first.capacity());
''' + marker)


def check_bitmap(lines, records, stride, rows):
    line, = [s for s in lines if s.startswith("bitmap ")]
    size, reserved, total, last, gap, count, capacity = map(int, line.split()[1:])
    assert size == reserved == (rows + 7) // 8
    assert total == len(records) and gap == stride
    assert last == (int(records[-1][0]) if records else 0)
    assert count == min(total, 24) and capacity == 24
    assert [s for s in lines if s.startswith("full scan ")] == ["full scan " + UNORDERED]
    assert f"page 0 {total} {count} 0" in lines
    cost, = [s for s in lines if s.startswith("sqlite misses ")]
    assert int(cost.split()[-1]) in (-1, 0)


def large_fixture(source, folder):
    original = (source / "over/book-demo").resolve(strict=True).parent
    books = original / "viewer/table/books.sqlite3"
    baseline = json.loads((source / "summary.json").read_text())["books"]
    assert digest(books) == baseline
    folder.mkdir()

    def extend(pos, author, title):
        # The short prefix predicts a fit, but the full text exceeds 8 MiB.
        marker = "星河" if pos % 128 == 0 else "海洋"
        return "Ada", f"Book {pos + 1:06}", [marker + "x" * (8 if pos < 64 else 80)]

    path, _, size = build_fixture(original, folder, 100000, 1, extend)
    assert size > 8 * 1024 * 1024 and digest(books) == baseline
    for name in ("book-grid.rshb", "index-format.txt"):
        assert digest(folder / name) == digest(source / "short" / name)
    return path


def extra_cases(source, folder, session, expected, search):
    large = large_fixture(source, folder / "large")
    # A partial final byte and a deliberately uneven gap across byte boundaries.
    odd = folder / "odd.sqlite3"
    books = source / "short/viewer/table/books.sqlite3"
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(odd)) as db:
        src.backup(db)
        db.execute("DELETE FROM records WHERE position>=18429")
        db.execute("UPDATE records SET f3_z00='風'||substr(f3_z00,4) WHERE position IN (0,7,8,15,16,255,256,18428)")
        db.commit()
    for label, path, term, rows, count in (("odd", odd, "風", 18429, 8),
                                          ("large-sparse", large, "星河", 100000, 782),
                                          ("large-dense", large, "a", 100000, 100000)):
        before = digest(path)
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            records, gap = expected(db, term)
        assert len(records) == count
        with session(label, path) as (v, _):
            search(v, term)
            check_bitmap(v.log.read_text().splitlines(), records, gap, rows)
            check(v, records, 0)
            if count > 24:
                for event, start in (("pagedown", 8), ("pagedown", 16), ("pagedown", 24),
                                     ("end", count - 8), ("pageup", count - 16), ("home", 0)):
                    if "query-pending" in v.send(event):
                        v.settle()
                    check(v, records, start)
        assert digest(path) == before
        print("PASS bitmap", label, count)
