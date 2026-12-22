"""Single-cell and batch transactions on private copies of the synthetic Book store."""
from contextlib import closing
from hashlib import sha256
from pathlib import Path
from select import select
import sqlite3
import subprocess
import sys
import tempfile

run = Path(sys.argv[1]).resolve()
out = Path(tempfile.mkdtemp(prefix="edits.", dir=run))
print(f"Cell evidence: {out}", flush=True)
source = run / "viewer/table/books.sqlite3"
bundle = run / "editable.rshb"
version = (run / "index-format.txt").read_text().strip()
original = sha256(source.read_bytes()).digest()
key = 23760
old = "Book 000001"
new = '臺北圖書館 "OR" 100%_ Été'


def command(root, db=source, spec=bundle):
    return [run / "desktop", spec, db, version, "--edit-copy", root]


def execute(argv, input_text=None):
    return subprocess.run(argv, text=True, input=input_text, capture_output=True, check=True, timeout=30).stdout


def compare(name, actions, spec=bundle):
    root = out / name
    trace = execute([*command(root, spec=spec), *actions])
    rust = execute([run / "reference", run / "viewer", "--edit-copy", out / f"{name}-ref",
                    "--selection", *actions], spec.read_text())
    (out / f"{name}.rattle").write_text(trace)
    (out / f"{name}.rust").write_text(rust)
    assert trace == rust, f"compare {name}.rattle and {name}.rust"
    print(f"PASS {name}  {len(actions) + 1} Rust/Rattle frames", flush=True)
    return trace


def inspect(path, title, pages):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT f2_title, f1_pages FROM records WHERE id=?", [key]).fetchone() == (title, pages)
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        for text in (old, new):
            phrase = '"' + text.lower().replace('"', '""') + '"'
            hits = list(db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?", [phrase]))
            assert hits == ([(key,)] if title == text else []), (text, hits)


def errors(trace):
    return [line[2:] for line in trace.splitlines() if line.startswith("E\t")]


bad = ["edit=23760:id:1", "edit=23760:author:other", "edit=3:title:outside",
       "edit=213816:title:prefetched", "edit=23760:title:  ", "edit=23760:title:bad\nline",
       "edit=23760:title:" + "書" * 121, "edit=23760:title:" + "書" * 171,
       *[f"edit=23760:pages:{n}" for n in ("", "1.5", "-1", "0", "5001", "9223372036854775808")]]
trace = compare("validation", bad)
assert len(errors(trace)) == len(bad) and "ok" not in errors(trace)
assert trace.count("S\t0\t\n") == len(bad) + 1
inspect(out / "validation/table/books.sqlite3", old, 1)

edits = ["edit=23760:pages:1", "edit=23760:pages:5000", "edit=23760:title:" + "書" * 120,
         "query=書書書", f"edit=23760:title:{new}", "query=臺北圖", 'query="OR" 100%_ Été',
         "query=ÉTÉ", "query=Book 000001", "query=", "scroll=999999",
         "edit=3:pages:421", "query=Book 100000"]
trace = compare("saved", edits)
assert errors(trace) == ["ok"] * 5
assert "P\t0\t0\t1\nS\t23760\t書書書" in trace
assert "R\t3\tBook 100000\t" in trace and "\t421\nS\t3\tBook 100000" in trace
saved = out / "saved/table/books.sqlite3"
inspect(saved, new, 5000)
reopened = execute([run / "reference", out / "saved", "--selection", "query=臺北圖"], bundle.read_text())
assert f"P\t1\t0\t1\nR\t{key}\t{new}\tAda\t5000" in reopened
print("PASS Rust reopened Rattle writes, new index hits and old postings removed")

for label, spec, dest in [("missing opt-in", bundle, None),
                          ("read-only bundle", run / "paged.rshb", out / "unused"),
                          ("existing destination", bundle, out / "saved")]:
    args = [run / "desktop", spec, source, version]
    if dest:
        args.extend(["--edit-copy", dest])
    result = subprocess.run(args, capture_output=True, timeout=10)
    assert result.returncode == 2 and not result.stdout, label
inspect(saved, new, 5000)
print("PASS explicit editable bundle and unused destination required")

# Both failures occur after the row write. The malformed next frame must
# abort even after readiness has been restored within the transaction.
for name, trigger in [
    ("marker", "BEFORE INSERT ON rsh_fts_ready BEGIN SELECT RAISE(ABORT,'stop'); END"),
    ("refresh", "AFTER UPDATE OF f2_title ON records BEGIN UPDATE records SET f2_title=char(10) WHERE position=1; END"),
]:
    fixture = out / f"{name}.sqlite3"
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fixture)) as db:
        src.backup(db)
        db.execute("CREATE TRIGGER inject " + trigger)
    trace = execute([*command(out / name, fixture), f"edit={key}:title:{new}", "query=" + old])
    assert errors(trace) == ["invalid: SQLite store"], trace
    assert trace.count("S\t0\t\n") == 2
    inspect(out / name / "table/books.sqlite3", old, 1)
    print(f"PASS {name} failure rolled back row, postings, marker and view")


def pause(proc):
    # Unbuffered stderr keeps each select in sync with the child's handshake.
    for _ in range(3):
        assert select([proc.stderr], [], [], 10)[0]
        line = proc.stderr.readline()
        if line == b"paused\n":
            return
    raise AssertionError("missing edit checkpoint")


for name in ("commit", "external"):
    path = out / name / "table/books.sqlite3"
    with subprocess.Popen([*command(out / name), "--pause", f"edit={key}:title:{new}",
                           "--pause", f"edit={key}:title:{new}"],
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          bufsize=0) as proc:
        try:
            pause(proc)
            with closing(sqlite3.connect(path)) as peer:
                if name == "commit":
                    # A SHARED reader allows BEGIN IMMEDIATE and the UPDATE
                    # but prevents COMMIT from acquiring the exclusive lock.
                    assert peer.execute("PRAGMA journal_mode").fetchone() == ("delete",)
                    peer.execute("BEGIN")
                    peer.execute("SELECT id FROM records LIMIT 1").fetchone()
                else:
                    peer.execute("UPDATE records SET f2_title='External' WHERE id=?", [key])
                    peer.commit()
                proc.stdin.write(b"resume\n")
                pause(proc)
                if name == "commit":
                    peer.rollback()
                    inspect(path, old, 1)
            stdout, stderr = proc.communicate(b"resume\n", timeout=10)
            assert proc.returncode == 0, stderr
            trace = stdout.decode()
            (out / f"{name}.txt").write_text(trace)
            if name == "commit":
                assert errors(trace) == ["SQLite busy", "ok"], trace
                inspect(path, new, 1)
                print("PASS failed COMMIT rolled back, retry on same connection succeeded")
            else:
                assert errors(trace) == ["invalid: SQLite snapshot changed"] * 2
                with closing(sqlite3.connect(path)) as peer:
                    assert peer.execute("SELECT f2_title FROM records WHERE id=?", [key]).fetchone() == ("External",)
                print("PASS external write preserved and stale edit rejected")
        finally:
            if proc.poll() is None:
                proc.kill()

# Freeze the original viewport before the first edit removes both rows from it.
paste = "paste=23760:城市地圖一\t421\r\n城市地圖二\t5000\r\n"
trace = compare("rectangle", ["query=Book 00000", paste, "undo", "undo", "redo",
                               "query=城市地圖", "undo", "redo", "query=", "scroll=99999",
                               "undo", "redo", "redo"])
assert errors(trace) == ["ok", "ok", "empty", "ok", "ok", "ok", "ok", "ok", "empty"]
assert "P\t0\t0\t1\nS\t23760\t城市地圖\n" in trace
assert "P\t2\t0\t1\nR\t23760\t城市地圖一\tAda\t421\nR\t47517\t城市地圖二\tAda\t5000" in trace
assert "P\t100000\t99992" in trace and trace.split("E\tok\n")[-1].startswith("P\t100000\t0\t0\n")

invalid = ["paste=23760:", "paste=23760:good\t23\nbad\t5001", "paste=23760:a\t1\nb",
           "paste=23760:one\t3\textra", "paste=190059:one\ntwo", "paste=213816:one",
           "paste=23760:one\n　", "batch=23760:pages:1\n23760:pages:42",
           "batch=23760:pages:42\n47517:id:99", "batch=23760:title:X\n3:pages:100"]
trace = compare("branch", [paste, "undo", *invalid, "paste=23760:Book 000001\t001", "redo",
                           "undo", "batch=47517:pages:9\n23760:title:東京圖書館", "redo",
                           "edit=23760:pages:34", "undo", "undo", "undo", "redo", "redo"])
results = errors(trace)
assert all(r not in ("ok", "empty") for r in results[2:2 + len(invalid)])
assert results[2 + len(invalid):] == ["ok"] * 4 + ["empty", "ok", "ok", "ok", "empty", "ok", "ok"]
assert "R\t23760\t東京圖書館\tAda\t34\nR\t47517\tBook 000002\tAda\t9" in trace

trace = compare("bounded", [f"edit=23760:pages:{n}" for n in range(2, 36)] + ["undo"] * 33 + ["redo"] * 33)
assert errors(trace) == ["ok"] * 66 + ["empty"] + ["ok"] * 32 + ["empty"]
assert "Book 000001\tAda\t3\n" in trace.split("E\tempty\n")[1].split("E\tok\n")[0]
assert "Book 000001\tAda\t35\n" in trace.split("E\tempty\n")[-1]


def check_pair(path, changed):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        for i, (row, title, pages) in enumerate([(23760, "城市地圖一", 421), (47517, "城市地圖二", 5000)], 1):
            previous = f"Book {i:06}"
            fields = db.execute("SELECT f2_title,f1_pages FROM records WHERE id=?", [row]).fetchone()
            assert fields == ((title, pages) if changed else (previous, i)), fields
            for name in (previous, title):
                hits = db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?",
                                  ['"' + name.lower() + '"']).fetchall()
                assert hits == ([(row,)] if name == fields[0] else []), (name, hits)


check_pair(out / "rectangle/table/books.sqlite3", True)
trace = execute(command(out / "restart", out / "rectangle/table/books.sqlite3") + ["undo", "redo"])
assert errors(trace) == ["empty", "empty"]
check_pair(out / "restart/table/books.sqlite3", True)

# Abort on the fourth change, after both FTS5 postings have been replaced.
fixture = out / "fourth.sqlite3"
with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fixture)) as db:
    src.backup(db)
    db.execute("""CREATE TRIGGER reject BEFORE UPDATE OF f1_pages ON records WHEN NEW.id=47517
                  AND NEW.f1_pages=5000 BEGIN SELECT RAISE(ABORT,'last cell'); END""")
trace = execute([*command(out / "fourth", fixture), "edit=23760:pages:45", "undo", paste, "undo", "redo", "undo"])
assert errors(trace) == ["ok", "ok", "invalid: SQLite store", "empty", "ok", "ok"]
check_pair(out / "fourth/table/books.sqlite3", False)
print("PASS fourth-cell SQL failure preserved both rows, FTS5, view and redo branch")

# Pause before and after each attempted COMMIT, including retries. No failed
# operation may consume the undo or redo entry or expose uncommitted rows.
root = out / "history-lock"
path = root / "table/books.sqlite3"
args = [*command(root), paste, "--pause", "undo", "--pause", "undo", "--pause", "redo", "--pause", "redo"]
with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0) as proc:
    try:
        for changed in (True, False):
            pause(proc)
            with closing(sqlite3.connect(path)) as peer:
                peer.execute("BEGIN")
                peer.execute("SELECT id FROM records LIMIT 1").fetchone()
                proc.stdin.write(b"resume\n")
                pause(proc)
                peer.rollback()
            check_pair(path, changed)
            proc.stdin.write(b"resume\n")
        stdout, stderr = proc.communicate(timeout=10)
        assert proc.returncode == 0, stderr
        trace = stdout.decode()
        (out / "history-lock.txt").write_text(trace)
        assert errors(trace) == ["ok", "SQLite busy", "ok", "SQLite busy", "ok"]
        frames = [frame.split("E\t")[0] for frame in trace.split("P\t")[1:]]
        assert frames[1] == frames[2] == frames[5] and frames[3] == frames[4]
        check_pair(path, True)
        print("PASS locked undo and redo preserved cursor, rows, postings, selection and retry")
    finally:
        if proc.poll() is None:
            proc.kill()
# Another writer changes the second row after a successful paste. Neither
# replay attempt may overwrite its value or advance to the redo branch.
root = out / "history-external"
path = root / "table/books.sqlite3"
with subprocess.Popen([*command(root), paste, "--pause", "undo", "redo", "undo"],
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0) as proc:
    try:
        pause(proc)
        with closing(sqlite3.connect(path)) as peer:
            peer.execute("UPDATE records SET f1_pages=17 WHERE id=47517")
            peer.commit()
            stdout, stderr = proc.communicate(b"resume\n", timeout=10)
            assert proc.returncode == 0, stderr
            stale = "invalid: SQLite snapshot changed"
            assert errors(stdout.decode()) == ["ok", stale, "empty", stale]
            assert peer.execute("SELECT f2_title,f1_pages FROM records ORDER BY position LIMIT 2").fetchall() == [
                ("城市地圖一", 421), ("城市地圖二", 17)]
            print("PASS external change blocked repeated undo without consuming history")
    finally:
        if proc.poll() is None:
            proc.kill()
assert sha256(source.read_bytes()).digest() == original
