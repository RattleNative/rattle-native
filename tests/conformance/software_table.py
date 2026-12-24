"""Replay the editable Book viewport against a fresh synthetic backup per case."""
from contextlib import closing
from hashlib import sha256
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

run = Path(sys.argv[1]).resolve()
out = Path(tempfile.mkdtemp(prefix="grid.", dir=run))
print(f"Table evidence: {out}", flush=True)
source = run / "viewer/table/books.sqlite3"
original = sha256(source.read_bytes()).digest()
bundle = (run / "book-grid.rshb").read_bytes()
version = (run / "index-format.txt").read_text().strip()
title = "臺北圖書館"
first = "Book 000001"


def command(name, spec=bundle, database=source):
    return [run / "book-software", database, version, out / name, "--live", str(len(spec)), "--metrics"]


def replay(name, actions, spec=bundle, database=source, visible=8):
    events = "".join(event + "\n" for event in actions).encode()
    result = subprocess.run(command(name, spec, database), input=spec + events,
                            capture_output=True, timeout=60, check=True)
    (out / f"{name}.frames").write_bytes(result.stdout)
    (out / f"{name}.pages").write_bytes(result.stderr)
    rendered = subprocess.run([run / "rattle-frame", "--check"], input=result.stdout,
                              timeout=60, capture_output=True, check=True)
    (out / f"{name}.ppm").write_bytes(rendered.stdout)
    frames = result.stdout.decode().split("end\n")
    assert frames.pop() == ""
    pages = [tuple(map(int, line.split()[1:])) for line in result.stderr.decode().splitlines()]
    assert len(frames) == len(pages) == len(actions) + 1 == rendered.stderr.count(b"frame ")
    for frame, (offset, total, resident, indexed) in zip(frames, pages):
        assert resident == min(total, 3 * visible)
        assert 0 <= offset <= max(0, total - visible)
        assert f"Matches · {total}\n" in frame
        assert (" · FTS5\n" in frame) == bool(indexed)
        assert frame.count("\nclip ") == 1
    print(f"PASS {name}  {len(frames)} incremental frames match full draws", flush=True)
    return frames, pages


def click(x, y=180):
    return [f"press {x},{y}", f"release {x},{y}"]


def damage(frame):
    return [tuple(map(int, line.split()[1:])) for line in frame.splitlines() if line.startswith("dirty ")]


def inspect(path, expected, pages):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT f2_title, f1_pages FROM records WHERE id=23760").fetchone() == (expected, pages)
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        for term in (first, title):
            rows = db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?",
                              ['"' + term.lower() + '"']).fetchall()
            assert rows == ([(23760,)] if term == expected else [])


frames, pages = replay("scroll", [
    "wheel 100,130 48", "press 200,180", "wheel 100,156 48", "release 200,180",
    "pagedown", "pageup", "end", "wheel 200,200 48", "home",
    "resize 1000 640", "end", "resize 320 400", "home",
])
assert [p[0] for p in pages] == [0, 0, 0, 1, 1, 9, 1, 99992, 99992, 0, 0, 99992, 99992, 0]
assert not any(damage(frames[i]) for i in [1, 2, 4, 8])
for i, (frame, (offset, total, _, _)) in enumerate(zip(frames, pages)):
    assert total == 100000 and "editing " not in frame
    body = frame.split("\nclip ")[1]
    assert body.count(" Book ") == 8
    for x in range(offset + 1, offset + 9):
        assert f" Book {x:06}\n" in body and f" {3 * (1 + x * 7919 % total)}\n" in body
    if i not in (0, 10, 12):
        assert all(y >= 156 for _, y, _, _ in damage(frame))
assert "viewport 1000 640" in frames[10] and "viewport 640 512" in frames[12]

frames, pages = replay("search", [
    "place 60,80 0 0", "edit preedit 3 地圖", "edit submit", "edit commit 地圖", "end",
    "edit select", "edit commit Book 000001", "edit undo", "edit redo", "edit select",
    "edit commit no-such-book", "edit select", "edit cut",
])
assert pages[0] == pages[3] == (0, 100000, 24, 0)
assert pages[4] == pages[8] == (0, 100, 24, 0) and pages[5][0] == 92
assert pages[7] == pages[9] == (0, 1, 1, 1)
assert pages[11] == (0, 0, 0, 1) and pages[-1] == pages[0]
assert "Book 001000" in frames[4] and first in frames[7] and " Book " not in frames[11].split("clip ")[1]

frames, pages = replay("edit", [
    *click(720), "edit commit 0", "edit submit", "wheel 100,200 48", "edit select",
    "edit commit 421", "edit submit", *click(200), f"edit commit {title}", "blur",
    "edit undo", "edit redo", "edit submit", *click(665, 80), *click(770, 80),
    "history undo", "history undo", "history redo", "history redo",
    "tab", f"edit commit {title}", "edit submit", "history undo", "history redo",
])
assert "invalid-field" in frames[4] and "minimum" in frames[4] and not damage(frames[5])
assert damage(frames[7]) == [(0, 548, 840, 52), (24, 156, 780, 49)]
assert "normal 421\n" in frames[8]
assert damage(frames[11]) == [(24, 156, 780, 49)]
assert "value " + title in frames[12] and "value " + first in frames[13]
assert all(("normal " + title in frames[i]) == (i in [15, 19, 23]) for i in [15, 17, 19, 20, 23])
assert "normal 1\n" in frames[21] and "normal 421\n" in frames[22]
assert [p[1] for p in pages[-4:]] == [1, 1, 0, 1] and all(p[3] for p in pages[-4:])
inspect(out / "edit/table/books.sqlite3", title, 421)

fault = out / "fault.sqlite3"
with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fault)) as db:
    src.backup(db)
    db.execute("CREATE TRIGGER inject BEFORE INSERT ON rsh_fts_ready BEGIN SELECT RAISE(ABORT,'stop'); END")
frames, _ = replay("rollback", [*click(200), f"edit commit {title}", "edit submit", "clear",
                                "history undo", "tab", f"edit commit {title}"], database=fault)
assert "invalid-field" in frames[4] and "value " + title in frames[4]
assert first in frames[5] and "Nothing to undo" in frames[6] and "Matches · 0" in frames[-1]
inspect(out / "rollback/table/books.sqlite3", first, 1)

variant = bundle.replace(b"selected 8", b"selected 5").replace(b"6 Title", b"5 Name")
frames, pages = replay("variant", ["pagedown", "end"], variant, visible=5)
assert "bold Name\n" in frames[0] and [p[0] for p in pages] == [0, 5, 99995]
for spec in [bundle.replace(b"RSH24", b"RSH5"), (run / "paged.rshb").read_bytes(), bundle[:-2]]:
    bad = subprocess.run(command("invalid", spec), input=spec, capture_output=True, timeout=10)
    assert bad.returncode == 2 and not bad.stdout and not (out / "invalid").exists()
again = subprocess.run(command("edit"), input=bundle, capture_output=True, timeout=10)
assert again.returncode == 2 and not again.stdout and b"new edit directory" in again.stderr
assert sha256(source.read_bytes()).digest() == original
print("PASS fixed headers, bounded cache, FTS5 edits, rollback, history and source isolation")
