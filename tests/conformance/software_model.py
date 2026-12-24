"""The same Rattle executable must handle a second Rust-created SQLite schema."""
from contextlib import closing
from hashlib import sha256
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

run = Path(sys.argv[1]).resolve()
spec = (run / "session-grid.rshb").read_bytes()
version = (run / "index-format.txt").read_text().strip()
store = run / "study"
database = store / "table/sessions.sqlite3"
out = Path(tempfile.mkdtemp(prefix="model.", dir=run))
print(f"Model evidence: {out}", flush=True)


def rust(root, *args, bundle=spec):
    return subprocess.check_output([run / "reference", root, *args], input=bundle, timeout=15).decode().splitlines()


def command(dest, bundle=spec, source=database):
    return [run / "book-software", source, version, dest, "--live", str(len(bundle)), "--metrics"]


def replay(name, events, bundle=spec, source=database, *, title="Study log", summary="Sessions · ", size=6):
    data = bundle + "".join(e + "\n" for e in events).encode()
    result = subprocess.run(command(out / name, bundle, source), input=data,
                            capture_output=True, timeout=20, check=True)
    (out / f"{name}.frames").write_bytes(result.stdout)
    draw = subprocess.run([run / "rattle-frame", "--check"], input=result.stdout,
                          capture_output=True, check=True, timeout=25)
    (out / f"{name}.ppm").write_bytes(draw.stdout)
    frames = result.stdout.decode().split("\nend\n")
    assert frames.pop() == "" and len(frames) == len(events) + 1 == draw.stderr.count(b"frame ")
    pages = [tuple(map(int, line.split()[1:])) for line in result.stderr.decode().splitlines()]
    assert len(pages) == len(frames)
    for frame, (offset, total, resident, _) in zip(frames, pages):
        assert title in frame and f"{summary}{total}\n" in frame
        assert resident == min(3 * size, total) and 0 <= offset <= max(total - size, 0)
    print(f"PASS {title} {name}  {len(frames)} frames match full draws")
    return frames, pages


def edit(x, text):
    return [f"press {x},185", f"release {x},185", f"edit commit {text}", "edit submit"]


# Rust creates metadata, constraints, index and readiness marker. Display order
# differs from both the declaration and the sorted physical column order.
if not store.exists():
    assert rust(store, "--init") == [version]
    subjects = ["Systems", "Typography", "Astronomy", "Design", "Biology", "Literature"]
    with closing(sqlite3.connect(database)) as db, db:
        db.executemany("INSERT INTO records(id,position,done,f0_day,f1_minutes,f2_subject) VALUES(?,?,0,?,?,?)",
                       [(901 - 7 * i, i, f"Day {i + 1:02}", 25 + i, f"{subjects[i % 6]} {i + 1:02}")
                        for i in range(73)])
        db.execute("UPDATE metadata SET last_id=901")
    assert rust(store, "--index") == ["73"]
original = sha256(database.read_bytes()).digest()

frames, pages = replay("fields", [
    *edit(500, "1441"), "edit select", "edit commit 45", "edit submit",
    *edit(140, "測試筆記"), "history undo", "history redo", "tab", "edit commit Day 01",
])
assert "normal Systems 01" in frames[0] and "normal 901" in frames[0] and "Day 01" not in frames[0]
assert "invalid-field" in frames[4] and "maximum" in frames[4]
assert "normal 45\n" in frames[7] and "normal 測試筆記" in frames[11]
assert "normal Systems 01" in frames[12] and "normal 測試筆記" in frames[13]
assert pages[-1] == (0, 1, 1, 1)
assert rust(out / "fields", "--inspect", "search", "測試筆記") == ["1\t1", "測試筆記\t45\t901"]
assert rust(out / "fields", "--inspect", "search", "Systems 01") == ["0\t1"]
assert rust(out / "fields", "--inspect", "search", "Day 01 測試") == ["1\t1", "測試筆記\t45\t901"]

variant = spec.split(b"|subject!")[0] + b"|day!required 2 Day|subject! 4 Topic\nN L" + spec.split(b"\nN L")[1]
frames, _ = replay("reordered", [*edit(120, "Monday"), *edit(500, "Robotics"), "history undo",
                                 "history undo", "history redo", "history redo"], variant)
assert "normal Day 01" in frames[10] and "normal Systems 01" in frames[10]
assert rust(out / "reordered", "--inspect", "search", "Monday Robotics", bundle=variant) == [
    "1\t1", "Monday\tRobotics"]
assert rust(out / "reordered", "--inspect", "search", "Day 01", bundle=variant) == ["0\t1"]

for i, (a, b) in enumerate([
    (b"Session id", b"Other id"), (b"day:string", b"day:number"),
    (b"day:string", b"day.name:string"), (b"day:string", b"subject:string"),
    (b"id:number", b"id:string"), (b"minutes!min", b"subject!min"),
    (b"subject!required", b"day2!required"), (b"minutes!min=1,max=1440", b"minutes!required"),
    (b"|id 3", b"|id! 3"), (b"P sessions table", b"P sessions ../bad"),
    (b"|current 6", b"|unknown 6"), (b"K 1 search", b"K 1 schedule"),
    (b"count sessions", b"count other"), (b"{total}", b"{missing}"),
]):
    bad = spec.replace(a, b)
    dest = out / f"bad-{i}"
    result = subprocess.run(command(dest, bad), input=bad, capture_output=True, timeout=5)
    assert bad != spec and result.returncode == 2 and not result.stdout and not dest.exists(), (a, result)
bad = subprocess.run(command(out / "wrong", source=run / "viewer/table/books.sqlite3"),
                     input=spec, capture_output=True, timeout=5)
assert bad.returncode == 2 and not bad.stdout and not (out / "wrong").exists()
assert sha256(database.read_bytes()).digest() == original
print("PASS Session Rust reopen, hidden search field, FTS5 history, schema and binding rejections")


def focused(frame):
    return [line.split(" normal ", 1)[1] for line in frame.splitlines()
            if line.startswith("text-start ") and "#FFFFFF 14 normal " in line]


frames, pages = replay("navigation", [
    "nav down", "nav up", "nav left", "nav right", "nav right", "nav right", "activate",
    "nav left", *["nav down"] * 6, "activate", "edit commit 82", "nav up", "pagedown", "edit submit",
    "pagedown", "pageup", "end", "nav down", "home", "activate", "edit commit 13", "clear",
    "wheel 300,200 480", "activate",
])
assert focused(frames[1]) == ["Systems 01"]
assert focused(frames[4]) == ["25"] and focused(frames[5]) == ["901"]
assert all("dirty " not in frames[i] for i in (2, 3, 6, 7, 17, 18, 23, 29))
assert "Read-only column" in frames[7] and "editing " not in frames[7]
assert pages[13][0] == 0 and pages[14][0] == 1 and focused(frames[14]) == ["31"]
assert [focused(f) for f in frames[19:25]] == [["82"], ["37"], ["82"], ["97"], ["97"], ["25"]]
assert [p[0] for p in pages[19:25]] == [1, 7, 6, 67, 67, 0]
assert "value 13" in frames[26] and focused(frames[27]) == ["25"]
assert "editing " not in frames[29] and not focused(frames[29])
assert rust(out / "navigation", "--inspect", "search", "Day 07") == ["1\t1", "Systems 07\t82\t859"]

frames, pages = replay("filtered", [
    "tab", "edit commit Systems 01", "tab", "activate", "edit commit Art", "edit submit",
    "nav down", "activate", "history undo", "nav down", "history redo", "activate",
    "backtab", "edit select", "edit cut", "backtab", "nav right", "resize 1000 640",
])
assert focused(frames[3]) == ["Systems 01"] and "editing 2 " in frames[4]
assert [p[1] for p in pages[6:13]] == [0, 0, 0, 1, 1, 0, 0]
assert not any("editing " in frames[i] or focused(frames[i]) for i in (6, 7, 8, 11, 12))
assert focused(frames[16]) == ["Art"] and focused(frames[-1]) == ["25"]
assert sha256(database.read_bytes()).digest() == original
print("PASS keyboard boundaries, page reveal, stable edits, focus eviction and empty filters")

# A third schema, unknown to the generated bindings. Use a different store,
# no named keys, an out-of-order ID and more stored fields than visible cells.
custom = subprocess.check_output([run / "rtnc"], input=b"""title Locations
signal places = collection Location offset:number,id:number,display:string,zone:string,phone:string
signal active = 0
signal term = ""
aggregate found = count places term - - all
persist places lab
input term Find a location
pagedTable places term|active 3|display!required 5 City|offset!min=-720,max=840 3 UTC offset
bind Locations {found}
""", timeout=10)
root = out / "custom-source"
assert rust(root, "--init", bundle=custom) == [version]
places = root / "lab/places.sqlite3"
with closing(sqlite3.connect(places)) as db, db:
    db.execute("INSERT INTO records VALUES(87,0,0,'Maple',60,'Code 101','Coastal')")
    db.execute("UPDATE metadata SET last_id=87")
assert rust(root, "--index", bundle=custom) == ["1"]
frames, _ = replay("custom", ["nav down", "nav right", "activate", "edit commit -240", "edit submit",
                              "nav left", "activate", "edit commit Birch", "edit submit",
                              "history undo", "history redo"], custom, places,
                   title="Locations", summary="Locations ", size=3)
assert "normal Maple" in frames[10] and "normal Birch" in frames[11]
assert rust(out / "custom", "--inspect", "term", "Birch Code 101 Coastal", bundle=custom) == [
    "1\t1", "Birch\t-240"]
print("PASS custom model, signed integer, alternate storage path and hidden fields")
