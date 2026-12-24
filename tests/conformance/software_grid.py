"""Exercise table gestures on private Book and Session snapshots."""
from contextlib import closing
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sqlite3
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


def replay(label, events, bundle=study, db=sessions, visible=6, copies=(), layout=None):
    payload = bundle + "".join(event + "\n" for event in events).encode()
    prefs = [] if layout is None else ["--layout-dir", layout]
    result = subprocess.run([run / "book-software", db, version, out / label, *prefs, "--live", str(len(bundle))],
                            input=payload, capture_output=True, check=True, timeout=60)
    # A clipboard payload may itself contain a line named "end".
    wire = BytesIO(result.stdout)
    commands = bytearray()
    replies = []
    for event in ["initial", *events]:
        if event == "copy":
            tag, size = wire.readline().split()
            assert tag == b"clipboard" and 0 <= int(size) <= 1_048_576
            replies.append(wire.read(int(size)).decode())
            assert wire.read(1) == b"\n"
        for line in wire:
            commands.extend(line)
            if line == b"end\n":
                break
    assert not wire.read() and replies == list(copies), (label, replies)
    (out / f"{label}.frames").write_bytes(commands)
    draw = subprocess.run([run / "rattle-frame", "--check"], input=commands,
                          capture_output=True, check=True, timeout=60)
    (out / f"{label}.ppm").write_bytes(draw.stdout)
    frames = commands.decode().split("\nend\n")
    assert frames.pop() == "" and len(frames) == len(events) + 1 == draw.stderr.count(b"frame ")
    pages = [tuple(map(int, line.split()[1:])) for line in result.stderr.decode().splitlines()]
    assert len(pages) == len(frames)
    assert all(resident <= 3 * (8 if db == books else visible) for _, _, resident, _ in pages)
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
assert headers(frames[0]) == [(34, 346), (424, 151), (619, 151)]
assert headers(frames[2]) == headers(frames[3]) == [(34, 406), (484, 91), (619, 151)]
assert "dirty " not in frames[3] and "value Systems 01" in frames[5]
assert headers(frames[9])[1][1] == 40 and headers(frames[11])[0][1] == 40
for index, width in [(12, 1000), (13, 640), (15, 840)]:
    cells = headers(frames[index])
    assert len(cells) == 3 and all(w >= 40 for _, w in cells)
    assert sum(w + 20 for _, w in cells) + frames[index].count("bold −") * 24 == width - 60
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


def paste(text):
    return f"paste {len(text.encode())}\n{text}"


block = ["press 500,260", "release 150,180"]
values = paste("星圖\t12\r\nOcean\t11\r\n")
frames, pages = replay("sorted-paste", [
    *click(500), *click(500), *block, "blur", paste("one\t2"), paste("A\t2\nB\t0"), values,
    "history undo", "history redo", "history undo", *block, paste("A\t2\nB"), "history redo",
])
assert all("Paste must match" in frames[i] for i in [8, 16])
assert "minimum" in frames[9] and "#B62736 5" in frames[9]
assert rows(frames[9]) == rows(frames[4]) and pages[9][0] == 0
assert pages[10][0] == 66 and rows(frames[10])[-1] == ["星圖", "12", "397"]
assert rows(frames[11]) == rows(frames[4]) == rows(frames[13])
assert rows(frames[12]) == rows(frames[10]) == rows(frames[17])
assert rust(out / "sorted-paste", ["search", "Day 73 星圖"]) == [["星圖", "12", "397"]]
assert rust(out / "sorted-paste", ["search", "Day 72 Ocean"]) == [["Ocean", "11", "404"]]

frames, pages = replay("filtered-paste", [
    "tab", "edit commit Systems", "tab", "extend right", "extend down", values,
    "history undo", "history redo", "history undo", "nav down", paste("New\t42"), "history redo",
])
assert [p[1] for p in pages[5:10]] == [13, 11, 13, 11, 13]
assert rows(frames[7]) == rows(frames[5]) and "Nothing to redo" in frames[-1]
assert rust(out / "filtered-paste", ["search", "Day 07 New"]) == [["New", "42", "859"]]

frames, _ = replay("book-paste", [
    "press 170,180", "release 730,230", values, "history undo", "history redo",
], book, books)
assert [r[1:] for r in rows(frames[3], 4)[:2]] == [["星圖", "Ada", "12"], ["Ocean", "Ada", "11"]]
assert rows(frames[4], 4) == rows(frames[0], 4) and rows(frames[5], 4) == rows(frames[3], 4)

# Fail the fourth write, after both text postings have changed.
fault = out / "fault.sqlite3"
with closing(sqlite3.connect(sessions.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fault)) as db:
    src.backup(db)
    db.execute("""CREATE TRIGGER inject BEFORE UPDATE OF f1_minutes ON records
                  WHEN NEW.id=894 BEGIN SELECT RAISE(ABORT,'stop'); END""")
frames, _ = replay("rollback", [*block, values, "history undo"], db=fault)
assert "invalid: SQLite store" in frames[3] and rows(frames[3]) == rows(frames[0])
assert "Nothing to undo" in frames[4] and rust(out / "rollback") == rows(frames[0])
assert not rust(out / "rollback", ["search", "Ocean"])
assert rust(out / "rollback", ["search", "Day 01 Systems"]) == [["Systems 01", "25", "901"]]
with closing(sqlite3.connect(out / "rollback/table/sessions.sqlite3")) as db:
    assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)

frames, _ = replay("limits", [
    "nav down", "nav right", "nav right", paste("0"), "nav left", paste("1\t2"),
    "end", paste("99\n98"), "paste-limit", "nav left", paste("Title\nhistory undo"),
    "home", "activate", paste("a\t52"), "clear", "clear", paste("Orphan"),
])
for i, text in [(4, "No editable"), (6, "exceeds editable"), (8, "exceeds the loaded"),
                (9, "exceeds table limit"), (11, "exceeds the loaded")]:
    assert text in frames[i], (i, text)
assert "paste-target" not in frames[14] and "paste-target" not in frames[-1]
assert rust(out / "limits") == rows(frames[0])
assert [sha256(path.read_bytes()).digest() for path in (books, sessions)] == original
print("PASS atomic TSV, validation, failed fourth write, redo preservation, FTS5 and unchanged sources")

# Selection coordinates follow the filtered order, including reverse extension.
systems = [f"Systems {i + 1:02}\t{i + 25}\n" for i in range(0, 73, 6)]
frames, pages = replay("across", [
    *click(500), *click(500), "tab", "edit commit Systems", "tab", "extend right",
    "extend pagedown", "copy", "extend down", "extend pagedown", "extend up", "extend home",
    "end", "nav left", "extend pageup", "extend right", "copy", "extend home", "copy",
    "select-all", "copy", "clear", "copy",
], copies=["".join(systems[::-1][:7]), "".join(systems[6::-1]), "".join(systems[::-1]),
           "".join(f"{line[:-1]}\t{901 - i * 42}\n" for i, line in reversed(list(enumerate(systems)))), ""])
assert pages[9][:2] == (1, 13) and pages[12][:2] == (7, 13)
assert frames[9].count("#AFE3DC") == 6 and "7 × 2 selected" in frames[9]
assert "13 × 2 selected" in frames[12] and "13 × 3 selected" in frames[22]
assert "dirty " not in frames[10] and "paste-target" not in frames[-1]

values7 = "".join(f"{name}\t{i + 11}\n" for i, name in enumerate(["星圖", "end", "三", "四", "五", "六", "七"]))
across = ["nav down", "extend right", "extend pagedown"]
frames, pages = replay("range-write", [
    *across, paste(values7.replace("11", "0")), paste(values7), "history undo",
    "history redo", "clear", "home", "nav down", "extend pagedown", "copy", "extend right", "copy",
], copies=["星圖\nend\n三\n四\n五\n六\n七\n", values7])
assert "ID 901 · Minutes" in frames[4] and "minimum" in frames[4] and pages[4][0] == 1
assert rows(frames[5]) == rows(frames[7]) and rows(frames[6]) == rows(frames[0])
assert rust(out / "range-write", ["search", "Day 07 七"]) == [["七", "17", "859"]]

# Fail on the last offscreen row. All earlier writes and postings must roll back.
with closing(sqlite3.connect(fault)) as db:
    db.execute("DROP TRIGGER inject")
    db.execute("""CREATE TRIGGER inject BEFORE UPDATE OF f1_minutes ON records
                  WHEN NEW.id=859 BEGIN SELECT RAISE(ABORT,'stop'); END""")
frames, _ = replay("range-rollback", [
    "nav down", "pagedown", "extend right", "extend pageup", paste(values7), "history undo",
], db=fault)
assert "invalid: SQLite store" in frames[5] and "Nothing to undo" in frames[6]
assert rust(out / "range-rollback") == rows(frames[0])
assert not rust(out / "range-rollback", ["search", "星圖"])
assert rust(out / "range-rollback", ["search", "Day 07 Systems"]) == [["Systems 07", "31", "859"]]

frames, pages = replay("range-limit", [
    "nav down", "select-all", "copy", paste("x"), "home", "copy", "extend end", "copy",
], book, books, copies=["", "1\n", ""])
assert "100000 × 4 selected" in frames[2] and pages[2][0] == 99992
assert "Copy limit" in frames[3] and "Paste limit" in frames[4]
assert "Copy limit" in frames[-1]

# The error message must fit even if the header alone uses the label limit.
long_header = study.replace(b"3 Minutes|", b"3 " + b"x" * 2048 + b"|")
frames, _ = replay("long-header", [*across, paste(values7.replace("11", "0"))], long_header)
assert "ID 901 · Column 2" in frames[-1] and "minimum" in frames[-1]

# A wheel event at the edge cannot evict the anchor of an existing selection.
frames, _ = replay("edge", ["nav down", "extend end", "wheel 140,180 48", "extend up"])
assert "73 × 1 selected" in frames[3] and "72 × 1 selected" in frames[4]

# Hide Minutes while ID is focused. Focus follows the same key as the
# columns shift. A paste into a selection skips the read-only ID.
frames, _ = replay("columns", [
    "nav down", "nav right", "nav right", "extend down", *click(590), "copy",
    "nav left", "extend right", "extend up", "copy", paste("Alpha\nBeta"), *click(560, 30),
    "copy", "history undo", "history redo", "nav right", "hide-column", "hide-column",
    "hide-column", "show-columns", "copy",
], copies=["894\n", "Systems 01\t901\nTypography 02\t894\n", "Alpha\n", "Alpha\n"])
assert "selected" not in frames[6] and "Show all (1)" in frames[6]
assert rows(frames[12], 2)[0] == ["Alpha", "901"]
assert rows(frames[14])[:2] == [["Alpha", "25", "901"], ["Beta", "26", "894"]]
assert rows(frames[16]) == rows(frames[0]) and rows(frames[17]) == rows(frames[14])
assert "Keep at least one" in frames[21] and len(headers(frames[21])) == 1
assert headers(frames[22]) == headers(frames[0])
assert rust(out / "columns", ["search", "Day 02 Beta"]) == [["Beta", "26", "894"]]

frames, pages = replay("sorted-columns", [
    *click(700), "nav down", "nav right", "nav right", "hide-column", "copy",
    "activate", "hide-column", "show-columns", *click(560, 30), "clear", "show-columns", "copy",
    "tab", "edit commit Systems", "tab", "hide-column", "extend pagedown", "copy",
], copies=["97\n", "97\n", "25\n31\n37\n43\n49\n55\n61\n"])
assert "▲" in frames[5] and "▲" not in frames[6] and pages[6][0] == 67
assert all("value 97" in frame and len(headers(frame)) == 2 for frame in frames[8:13])
assert "7 × 1 selected" in frames[-1] and pages[-1][1] == 13

# Header drags reorder fields, while a click still sorts by the field key.
# The same minutes cell remains focused after two independent moves.
frames, pages = replay("move", [
    "nav down", "nav right", "extend down", "press 500,135", "move 130,135",
    "release 130,135", "copy", "nav up", "extend right", "copy", paste("63\tAtlas"),
    "history undo", "history redo", *click(120), "press 120,135", "release 700,135",
    *click(700), "nav right", "nav right", "column-left", "copy",
], copies=["26\n", "25\tSystems 01\n", "63\n"])
assert "#89E8DB" in frames[5] and "▲" not in frames[6] and "selected" not in frames[6]
assert rows(frames[6])[0] == ["25", "Systems 01", "901"]
assert rows(frames[11])[0] == ["63", "Atlas", "901"] and rows(frames[12]) == rows(frames[6])
assert rows(frames[13]) == rows(frames[11]) and "▲" in frames[15] and "▲" in frames[17]
assert "▼" in frames[19] and pages[17] == pages[15]
assert rust(out / "move", ["search", "Day 01 Atlas"]) == [["Atlas", "63", "901"]]

frames, _ = replay("pin", [
    "nav down", "nav right", "pin-column", "copy", "column-right",
    "press 120,135", "move 450,135", "release 450,135", "nav right", "pin-column",
    "column-left", "copy", "hide-column", "show-columns", "copy", *click(550, 30),
    "press 120,135", "move 450,135", "move 120,135", "release 120,135",
    "press 120,135", "move 450,135", "blur", "release 450,135",
    "activate", "pin-column", "column-right", "press 120,135", "release 450,135", "clear",
], copies=["25\n", "Systems 01\n", "25\n"])
assert rows(frames[3])[0] == ["25", "Systems 01", "901"] and "bold Unpin" in frames[3]
assert rows(frames[8]) == rows(frames[3]) and "dirty " not in frames[5]
assert rows(frames[11]) == rows(frames[0]) and rows(frames[14]) == rows(frames[3])
assert "bold Pin" in frames[17] and all("▲" not in frame for frame in frames)
assert all("value 25" in frame for frame in frames[26:31]) and rows(frames[-1]) == rows(frames[17])

# Whole-column scrolling must use one logical order for the header, rows,
# clipboard and editor, even when the anchor is outside the horizontal view.
portfolio = (run / "portfolio-grid.rshb").read_bytes()
projects = run / "portfolio/table/projects.sqlite3"
digest = sha256(projects.read_bytes()).digest()
right = "horizontal 120,200 4096"
left = "horizontal 120,135 -4096"
first = ["Atlas", "Mina", "Design", "High", "S14", "Taipei", "Platform", "10", "201"]
frames, pages = replay("pan", [
    "nav down", "pin-column", right, "copy", right, "horizontal 120,80 -48", left,
    "press 200,555", "move 800,555", "release 800,555", "press 190,555", "release 190,555",
    "nav right", right, "resize 1500 640", left, "resize 640 520", right,
], portfolio, projects, copies=["Atlas\n"])
assert all(p[:2] == (0, 12) for p in pages)
assert "table scroll" in frames[0] and "table fit" in frames[15]
assert all(rows(frames[i], 5)[0] == first[:5] for i in [0, 2, 7, 12])
assert all(rows(frames[i], 5)[0] == first[:1] + first[5:] for i in [3, 6, 9, 10, 14])
assert all(headers(frames[i])[0] == headers(frames[2])[0] for i in range(3, 15))
assert all("dirty " not in frames[i] for i in [4, 5, 6, 8, 10, 12, 16])
assert "paste-target" not in frames[14] and rows(frames[15], 9)[0] == first
assert rows(frames[18], 4)[0] == first[:1] + first[6:]

frames, _ = replay("across-columns", [
    "nav down", "pin-column", *(["extend right"] * 8), "copy",
    paste("Beta\tSky\t0"), paste("New atlas\tSky\t61"), "history undo", "history redo",
    right, *click(600, 180), "edit commit 72", left, "resize 640 520", "edit submit", "copy",
    "column-right", "copy", "hide-column", "show-columns", "nav right", "copy",
], portfolio, projects, copies=["\t".join(first) + "\n", "72\n", "72\n", "72\n"])
assert "1 × 9 selected" in frames[10] and "ID 201 · Days" in frames[12]
assert rows(frames[13], 5)[0] == ["New atlas", "Taipei", "Platform", "61", "201"]
assert rows(frames[14], 5)[0] == first[:1] + first[5:] and rows(frames[15], 5) == rows(frames[13], 5)
assert "value 61" in frames[18] and all("value 72" in frames[i] for i in [19, 20, 21])
assert rows(frames[24], 4)[0] == ["New atlas", "Platform", "201", "72"]
assert rust(out / "across-columns", ["search", "New atlas"], portfolio)[0] == ["New atlas", "Sky", *first[2:7], "72", "201"]

frames, _ = replay("pin-limit", [
    "nav down", "pin-column", "nav right", "pin-column", "nav right", "pin-column",
    "nav right", "pin-column", "resize 640 520", right, "press 100,136", "release 540,136",
    *click(540), *click(540), "horizontal 120,200 -48", "pin-column",
], portfolio, projects)
assert "Up to three" in frames[8] and rows(frames[10], 4)[0] == first[:3] + ["201"]
assert rows(frames[12], 4) == rows(frames[10], 4) and "▲" not in frames[12]
assert "▼" in frames[16] and rows(frames[16], 4)[-1][-1] == "201"
assert sha256(projects.read_bytes()).digest() == digest

# View tests use independent expected rows from the original source.
def shift_click(x):
    return [f"press {x},135", f"release-shift {x},135"]


with closing(sqlite3.connect(projects.as_uri() + "?mode=ro", uri=True)) as db:
    records = db.execute("SELECT f7_title,f1_lead,f2_phase,f3_priority,f5_sprint FROM records ORDER BY position").fetchall()


def expected(order, start=0):
    result = list(records)
    for j, desc in reversed(order):
        result.sort(key=lambda row: row[j], reverse=desc)
    return [list(r) for r in result[start:start + 6]]


frames, _ = replay("multi-sort", [
    *click(420), *shift_click(580), *shift_click(580), "end", *shift_click(260),
    *shift_click(580), *click(420), *click(420), *click(420),
    "nav down", "nav right", "add-sort", "nav right", "add-sort", "hide-column",
], portfolio, projects)
for i, keys in [(2, [(2, False)]), (4, [(2, False), (3, False)]),
                (6, [(2, False), (3, True)]), (9, [(2, False), (3, True), (1, False)]),
                (11, [(2, False), (1, False)]), (13, [(2, False)]), (15, [(2, True)]), (17, [])]:
    assert rows(frames[i], 5) == expected(keys), i
assert rows(frames[7], 5) == expected([(2, False), (3, True)], 6)
assert "▲1" in frames[9] and "▼2" in frames[9] and "▲3" in frames[9]
assert "▲2" in frames[22] and "▲2" not in frames[23] and "▲" in frames[23]
assert [r[0] for r in rows(frames[23], 5)] == [r[0] for r in expected([(1, False)], 1)]

def filter_on(x, value):
    return [f"press {x},135", f"release-filter {x},135", "edit commit " + value, "edit submit"]


frames, pages = replay("column-query", [
    *click(420), *shift_click(580), *filter_on(260, "miNA"), *filter_on(420, "e"),
    "tab", "edit commit Atlas", "edit submit", "clear-filters", "tab", "edit select",
    "edit cut", "edit submit", *filter_on(260, "no matches"), *click(550, 80),
], portfolio, projects)
assert {r[0] for r in rows(frames[8], 5)} == {"Atlas", "Ember", "Indigo"}
assert "Clear (2)" in frames[12] and frames[12].count("#F9C46B") == 2
assert [r[0] for r in rows(frames[12], 5)] == ["Atlas", "Ember"]
assert [p[1] for p in pages[15:17]] == [1, 1] and "Clear (" not in frames[16]
assert pages[24][1] == 0 and rows(frames[-1], 5) == expected([(2, False), (3, False)])

frames, pages = replay("numeric-filter", [
    "nav down", "nav right", "filter-column", "edit commit >=95", "edit submit",
    "nav down", "nav right", "filter-column", "edit commit >oops", "edit submit", "clear",
    "activate", "edit commit 9", "edit submit", "history undo", "history redo",
    "clear-filters", *filter_on(700, "<=404"), *filter_on(500, "!=96"),
    *filter_on(500, ">96"), *filter_on(500, "=97"), *filter_on(500, "<0"),
    *filter_on(500, "97"), "nav down", "nav right", "hide-column",
])
assert [p[1] for p in pages[5:6] + pages[10:11] + pages[14:18]] == [3, 3, 2, 3, 2, 73]
assert "Use an integer" in frames[10] and "value >oops" in frames[10]
assert rows(frames[14])[0][-1] == "404" and rows(frames[15]) == rows(frames[5])
assert [pages[i][1] for i in (21, 25, 29, 33, 37, 41)] == [2, 1, 1, 1, 0, 1]
assert "Clear (1)" in frames[-1] and pages[-1][1] == 2

frames, pages = replay("indexed-filters", [
    "tab", "edit commit Systems", "edit submit", *filter_on(500, ">=49"),
    *click(500), "nav down", "extend pagedown", "copy", "home", "activate",
    "edit commit 東京", "edit submit", "history undo", "history redo", "clear-filters",
    "tab", "edit select", "edit commit Day 25", "edit submit", *filter_on(120, "東京"),
    *filter_on(120, "%_"), *filter_on(120, " "), "tab", "edit select", "edit commit Sy", "edit submit",
    *filter_on(500, ">=91"),
], copies=["".join(f"Systems {i:02}\n" for i in range(25, 62, 6))])
assert [pages[i][1] for i in (3, 7, 16, 17, 18, 19, 27, 31, 35, 43)] == [13, 9, 8, 9, 8, 12, 1, 0, 1, 2]
assert all(pages[i][3] == 1 for i in (7, 16, 17, 27, 31)) and pages[43][3] == 0
assert rows(frames[27]) == [["東京", "49", "733"]]
assert [sha256(path.read_bytes()).digest() for path in (books, sessions)] == original

# Layout persistence is opt-in for the producer. Each run still owns a
# separate SQLite backup. Only completed layout gestures write preferences.
prefs = out / "preferences"
prefs.mkdir()
saved = prefs / "projects.rtn-layout"
frames, _ = replay("layout-save", [
    "nav down", "nav right", "pin-column", "nav right", "hide-column",
    "press 180,132", "move 230,132", "release 230,132",
    *click(410), *filter_on(120, "Mina"), "tab", "edit commit Indigo", "edit submit",
], portfolio, projects, layout=prefs)
defaults = headers(frames[0])
dragged = headers(frames[8])
original_layout = saved.read_bytes()
assert b"Mina" not in original_layout and b"Indigo" not in original_layout
frames, pages = replay("layout-load", [
    "nav down", "copy", "resize 640 520", "resize 840 600", "press 230,136", "move 280,136",
], portfolio, projects, layout=prefs, copies=["Mina\n"])
assert "Show all (1)" in frames[0] and "bold Unpin" in frames[1]
assert headers(frames[0]) == headers(frames[4]) == dragged and headers(frames[-1]) != dragged
assert rows(frames[0], 5)[0] == ["Mina", "Design", "High", "S14", "Taipei"]
assert pages[0][1] == 12 and "▲" not in frames[0] and "Clear (" not in frames[0]
assert saved.read_bytes() == original_layout

# Isolate collections, including an initially sorted field hidden on reopen.
frames, _ = replay("layout-hide-sort", ["nav down", "nav right", "hide-column"], declared, layout=prefs)
frames, _ = replay("layout-reopen-sort", [], declared, layout=prefs)
assert not "▼" in frames[0] and rows(frames[0], 2)[0] == ["Systems 01", "901"]
assert saved.read_bytes() == original_layout
lines = original_layout.splitlines()
for i, (index, bad) in enumerate([(0, b"RTN2 projects"), (1, b"unknown"), (2, b"team team"),
                                  (3, b"4"), (4, b"0 1 2 3 4 780"), (4, b"0 18446744073709551615"),
                                  (4, b"x" * 4097), (4, b"\xff")]):
    corrupt = lines.copy()
    corrupt[index] = bad
    raw = b"\n".join(corrupt) + b"\n"
    saved.write_bytes(raw)
    frames, _ = replay(f"layout-invalid-{i}", ["nav down", "pin-column"], portfolio, projects, layout=prefs)
    assert "Layout ignored" in frames[0] and headers(frames[0]) == defaults and saved.read_bytes() == raw
frames, _ = replay("layout-reset", ["reset-layout"], portfolio, projects, layout=prefs)
assert "Column layout reset" in frames[1]
frames, _ = replay("layout-default", [], portfolio, projects, layout=prefs)
assert "Layout ignored" not in frames[0] and headers(frames[0]) == defaults
frames, _ = replay("layout-failure", ["nav down", "pin-column", "activate", "edit commit Cedar", "edit submit"],
                   portfolio, projects, layout=out / "missing")
assert "Could not save" in frames[2] and rows(frames[5], 5)[0][0] == "Cedar"
assert not (out / "layout-failure/layout.tmp").exists() and sha256(projects.read_bytes()).digest() == digest

# Incremental SDL size notifications must not round away the chosen ratios.
frames, _ = replay("resize-roundtrip", ["press 414,136", "release 474,136",
                                        *[f"resize {w} 600" for w in (841, 842, 843, 844, 840)]])
assert headers(frames[2]) == headers(frames[-1])

# Exercise the largest viewport with every editable field at its byte limit.
fields = [f"col{i:02}" for i in range(15)]
wide = subprocess.check_output([run / "rtnc"], input=f"""title Wide table
signal entries = collection Wide id:number,{','.join(k + ':string' for k in fields)}
signal active = 0
signal search = ""
aggregate hits = count entries search - - all
persist entries table
input search Search
pagedTable entries search|active 32|{'|'.join(k + '! 1 ' + k for k in fields)}|id 1 ID
bind Rows {{hits}}
""".encode(), timeout=10)
root = out / "wide-source"
subprocess.check_output([run / "reference", root, "--init"], input=wide, timeout=10)
source = root / "table/entries.sqlite3"
with closing(sqlite3.connect(source)) as db, db:
    db.executemany("INSERT INTO records VALUES(" + ",".join(["?"] * 18) + ")",
                   [(i + 1, i, 0, *(["x"] * 15)) for i in range(32)])
    db.execute("UPDATE metadata SET last_id=32")
value = "界" * 170 + "ab"
matrix = ("\t".join([value] * 15) + "\r\n") * 32
frames, _ = replay("wide", ["resize 2300 1424", "press 40,170", "release 2240,1350", paste(matrix), "history undo", "history redo"],
                   wide, source, visible=32)
assert "32 × 16 selected" in frames[3]
assert [f.count(value) for f in frames[4:]] == [480, 0, 480]
assert rows(frames[1], 16) == rows(frames[5], 16)

# The byte budget applies even below the row cap. Keep the visible ends
# small so this exercises the clipboard budget independently of drawing.
with closing(sqlite3.connect(source)) as db, db:
    db.executemany("INSERT INTO records VALUES(" + ",".join(["?"] * 18) + ")",
                   [(i + 1, i, 0, *([value if i < 172 else "x"] * 15)) for i in range(32, 204)])
    db.execute("UPDATE metadata SET last_id=204")
frames, _ = replay("copy-bytes", ["nav down", "select-all", "copy"], wide, source, visible=32, copies=[""])
assert "Copy limit is 1 MiB" in frames[-1]
assert [sha256(path.read_bytes()).digest() for path in (books, sessions)] == original
