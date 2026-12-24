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


def replay(name, events, bundle=spec, source=database):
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
        assert "Study log" in frame and f"Sessions · {total}\n" in frame
        assert resident == min(18, total) and 0 <= offset <= max(total - 6, 0)
    print(f"PASS Session {name}  {len(frames)} frames match full draws")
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
