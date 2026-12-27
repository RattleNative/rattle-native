"""Exercise the 64-bit adaptive cache budget with multilingual synthetic books."""
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_stress import build_fixture, LIMIT
from cache_window import Session
from cache_windows import benchmark


ROWS = 16384
LARGE_ROWS = 18432
LARGE_BYTES = 9131457
SHAPES = ("exact", "over", "flat", "budget")
# Each full block holds 256 rows. The final 1 KiB allocation begins at
# row 254. Its preceding 254 bodies occupy exactly 125,928 bytes.
BLOCK = (490,) * 64 + (497,) * 52 + (498,) * 138 + (496,) * 2
TEXT = "文庫 한국어 日本語 Español Français 中文 " * 8


def hidden(shape, pos, rows=ROWS):
    width = BLOCK[pos % 256] if shape in ("exact", "over") else (492 if shape == "flat" else 493)
    # U+0130 and xx both take two bytes. Lowercasing U+0130 adds one byte
    # immediately before the last block's final capacity increase.
    extra = "İ" if shape == "over" and pos == rows - 3 else "xx"
    marker = "星河" if pos % 128 == 0 else "海洋"
    tail = "地圖" if pos >= rows - 100 else "山林"
    # Ada, Book NNNNNN and the two separators occupy 16 bytes.
    padding = width - 16 - len(TEXT.encode()) - 2 - 12
    assert padding >= 0
    return TEXT + "x" * padding + extra + marker + tail


def fixture(source, work, shape):
    if shape not in SHAPES or struct.calcsize("P") != 8:
        raise ValueError("expected a 64-bit host and one of " + ", ".join(SHAPES))
    expected = {"exact": 8122880, "over": 8122881, "flat": 8060928, "budget": 8077312}
    return stage_books(source, work, lambda pos: hidden(shape, pos), expected[shape])


def stage_books(source, work, field, expected, rows=ROWS):
    work.mkdir()

    def extend(pos, author, title):
        return "Ada", f"Book {pos + 1:06}", [field(pos)]

    path, _, total = build_fixture(source, work, rows, 1, extend)
    assert total == expected, total
    table = work / "viewer/table"
    table.mkdir(parents=True)
    path.rename(table / "books.sqlite3")
    for name in ("book-software", "book-demo", "rattle-frame"):
        (work / name).symlink_to(source / name)
    return total


def action(shape, mode, case, lines):
    tags = [s for s in lines if s.startswith("text ")]
    if mode == "default":
        assert not tags, tags
        return "scan"
    if case == "cold":
        if shape == "regular":
            assert tags == [f"text auto budget {LARGE_ROWS} {LARGE_BYTES}"], tags
            return "budget"
        if shape == "budget":
            assert tags == ["text auto budget 16384 8077312"], tags
            return "budget"
        if shape in ("over", "short"):
            assert tags == [f"text cache limit {LIMIT}"], tags
            return "limit"
        layout, reserved = ("chunked", LIMIT) if shape == "exact" else ("flat", 8376308)
        assert tags == [f"text adaptive {layout}", f"text cache built {ROWS} {reserved}"], tags
        return layout
    if shape in ("exact", "flat"):
        assert tags == [f"text cache hit {ROWS}"], tags
        return "hit"
    assert not tags, tags
    return "scan"


class LimitSession(Session):
    def cache_action(self, mode, case, lines):
        return action(self.fixtures.name, mode, case, lines)


if __name__ == "__main__":
    source, run = map(Path, sys.argv[1:3])
    rounds, shape = int(sys.argv[3]), sys.argv[4]
    work = run / shape
    total = fixture(source, work, shape)
    benchmark(work, run, rounds, LimitSession, dict(shape=shape, normalized_bytes=total, limit=LIMIT))
