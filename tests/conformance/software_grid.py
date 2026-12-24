"""Exercise table gestures on private Book and Session snapshots."""
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile

run = Path(sys.argv[1]).resolve()
out = Path(tempfile.mkdtemp(prefix="actions.", dir=run))
print(f"Grid evidence: {out}", flush=True)
books = run / "viewer/table/books.sqlite3"
sessions = run / "study/table/sessions.sqlite3"
version = (run / "index-format.txt").read_text().strip()
book = (run / "book-grid.rshb").read_bytes()
study = (run / "session-grid.rshb").read_bytes()
original = [sha256(path.read_bytes()).digest() for path in (books, sessions)]


def click(x, y=136):
    return [f"press {x},{y}", f"release {x},{y}"]


def replay(label, events, bundle=study, db=sessions):
    payload = bundle + "".join(event + "\n" for event in events).encode()
    result = subprocess.run([run / "book-software", db, version, out / label, "--live", str(len(bundle))],
                            input=payload, capture_output=True, check=True, timeout=60)
    (out / f"{label}.frames").write_bytes(result.stdout)
    draw = subprocess.run([run / "rattle-frame", "--check"], input=result.stdout,
                          capture_output=True, check=True, timeout=60)
    (out / f"{label}.ppm").write_bytes(draw.stdout)
    frames = result.stdout.decode().split("\nend\n")
    assert frames.pop() == "" and len(frames) == len(events) + 1 == draw.stderr.count(b"frame ")
    pages = [tuple(map(int, line.split()[1:])) for line in result.stderr.decode().splitlines()]
    assert len(pages) == len(frames)
    assert all(resident <= 3 * (8 if db == books else 6) for _, _, resident, _ in pages)
    print(f"PASS grid {label}  {len(frames)} incremental frames match full draws", flush=True)
    return frames, pages


def rust(root, args=(), bundle=study):
    result = subprocess.check_output([run / "reference", root, "--inspect", *args], input=bundle, timeout=30)
    return [s.split("\t") for s in result.decode().splitlines()[1:]]


def rows(frame, width=3):
    body = frame.split("\nclip ")[1]
    values = [line.split(" normal ", 1)[1] for line in body.splitlines() if line.startswith("text-start ")]
    assert len(values) % width == 0
    return [values[i:i + width] for i in range(0, len(values), width)]


frames, pages = replay("sort", [*click(730), *click(730), "end", *click(730), *click(200),
                               *click(200), "tab", "edit commit 01", "edit select", "edit commit Book 000",
                               "end", *click(730)], book, books)
for i, clicks in [(2, 1), (4, 2), (7, 3)]:
    assert rows(frames[i], 4) == rust(out / "sort", ["--sort", "pages"] * clicks, book)
assert "▲" in frames[2] and "▼" in frames[4] and "▼" not in frames[7]
assert [r[1] for r in rows(frames[4], 4)] == [f"Book {i * 100 + 99:06}" for i in range(8)]
assert pages[5][0] == 99992 and pages[7][0] == 0
assert rows(frames[11], 4) == rust(out / "sort", ["--sort", "title"] * 2, book)
for i, term in [(13, "01"), (15, "Book 000")]:
    assert rows(frames[i], 4) == rust(out / "sort", ["filter", term, "--sort", "title", "--sort", "title"], book)
assert pages[13][3] == 0 and pages[15][3] == 1 and pages[16][0] == 991
assert rows(frames[-1], 4) == rust(out / "sort", ["filter", "Book 000", "--sort", "pages"], book)

declared = study.replace(b"sessions search|", b"sessions search - minutes desc|")
frames, pages = replay("reveal", ["nav down", "nav right", "activate", "edit commit 1", "edit submit",
                                  "history undo", "history redo", *click(700), *click(700)], declared)
assert rows(frames[0]) == rust(run / "study", bundle=declared)
assert rows(frames[5])[-1] == ["Systems 73", "1", "397"] and pages[5][0] == 67
assert rows(frames[6])[0] == ["Systems 73", "97", "397"] and pages[6][0] == 0
assert rows(frames[7])[-1][-1] == "397" and pages[9][0] == 0 and pages[11][0] == 67
assert [sha256(path.read_bytes()).digest() for path in (books, sessions)] == original


def headers(frame):
    return [(int(line.split()[1]), int(line.split()[3])) for line in frame.splitlines()
            if line.startswith("text-start ") and " 118 " in line and " #FFFFFF " in line]


frames, _ = replay("widths", [
    "press 416,134", "move 476,200", "release 476,200", *click(430, 185), "clear",
    "press 474,135", "move 820,135", "release 820,135",
    "press 549,135", "release 0,135", "resize 1000 640", "resize 640 520",
    "press 460,135", "resize 840 600", "release 720,135",
])
assert headers(frames[0]) == [(34, 370), (424, 175), (619, 175)]
assert headers(frames[2]) == headers(frames[3]) == [(34, 430), (484, 115), (619, 175)]
assert "dirty " not in frames[3] and "value Systems 01" in frames[5]
assert headers(frames[9])[1][1] == 40 and headers(frames[11])[0][1] == 40
for index, width in [(12, 1000), (13, 640), (15, 840)]:
    cells = headers(frames[index])
    assert len(cells) == 3 and all(w >= 40 for _, w in cells)
    assert sum(w + 20 for _, w in cells) == width - 60
assert frames[-1].split("clip ")[1] == frames[-2].split("clip ")[1]
assert not any("▲" in f or "▼" in f for f in frames)

frames, _ = replay("range", [
    "press 500,260", "move 130,180", "release 130,180", "extend up", "extend right",
    "nav left", "extend down", "extend right", "resize 900 640", "wheel 200,200 48",
    "press 130,180", "release 500,260", "press 130,180", "wheel 200,200 48", "release 500,260",
])
assert all("2 × 2 selected" in frames[i] for i in [2, 3, 4, 8, 9, 12])
assert all("selected" not in frames[i] for i in [6, 10, 15])
assert "2 × 1 selected" in frames[5] and "2 × 1 selected" in frames[7]
assert all("editing " not in f for f in frames)
assert frames[2].count("#AFE3DC") == 2 and "dirty " not in frames[3]
