"""Exercise the software table protocol with deterministic SQLite checkpoints."""
from contextlib import closing, contextmanager
from hashlib import sha256
import os
from pathlib import Path
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time

run = Path(sys.argv[1]).resolve()
out = Path(tempfile.mkdtemp(prefix="queries.", dir=run))
print(f"Query evidence: {out}", flush=True)
version = (run / "index-format.txt").read_text().strip()
books = run / "viewer/table/books.sqlite3"
study = run / "study/table/sessions.sqlite3"
original = [sha256(p.read_bytes()).digest() for p in (books, study)]


def timeout(*_):
    raise TimeoutError("software query did not finish")


signal.signal(signal.SIGALRM, timeout)


class Table:
    def __init__(self, proc, log):
        self.proc, self.log = proc, log
        self.frames = bytearray()
        self.read()

    def read(self):
        data = bytearray()
        for line in self.proc.stdout:
            if line == b"waiting\n" and not data:
                return False
            data.extend(line)
            if line == b"end\n":
                self.frames.extend(data)
                self.frame = data.decode()
                return True
        raise AssertionError(self.log.read_text())

    def send(self, *events):
        for event in events:
            self.proc.stdin.write((event + "\n").encode())
            self.proc.stdin.flush()
            if not self.read():
                assert event == "poll"
        return self.frame

    def settle(self):
        assert "query-pending" in self.frame and "paste-target" not in self.frame
        while "query-pending" in self.send("poll"):
            time.sleep(.01)
        assert "Loading…" not in self.frame
        return self.frame

    def wait(self, marker):
        while marker not in self.log.read_text():
            assert self.proc.poll() is None, self.log.read_text()
            time.sleep(.01)

    def rows(self, width=4):
        body = self.frame.split("\nclip ")[1]
        values = [line.split(" normal ", 1)[1] for line in body.splitlines() if line.startswith("text-start ")]
        assert len(values) % width == 0
        return [tuple(values[i:i + width]) for i in range(0, len(values), width)]


@contextmanager
def table(label, probe=None, session=False):
    bundle = (run / ("session-grid.rshb" if session else "book-grid.rshb")).read_bytes()
    exe = run / ("query-probe/desktop" if probe else "book-software")
    log = out / (label + ".log")
    args = [exe, study if session else books, version, out / label, "--layout-dir", out / label,
            "--async-queries", "--live", str(len(bundle))]
    with log.open("wb") as trace:
        proc = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=trace,
                                env=dict(os.environ, PAGED_PROBE=probe or ""))
        try:
            signal.alarm(45)
            proc.stdin.write(bundle)
            proc.stdin.flush()
            view = Table(proc, log)
            yield view
            proc.stdin.close()
            assert proc.wait(timeout=5) == 0 and proc.stdout.read() == b"", log.read_text()
        finally:
            signal.alarm(0)
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)
    lines = log.read_text().splitlines()
    assert lines[-1] == "query joined", lines[-5:]
    assert all(int(line.split()[3]) <= (18 if session else 24) for line in lines if line.startswith("page "))
    (out / (label + ".frames")).write_bytes(view.frames)
    draw = subprocess.run([run / "rattle-frame", "--check"], input=view.frames, capture_output=True, timeout=45)
    assert draw.returncode == 0, draw.stderr[-500:]
    print(f"PASS async {label}  {draw.stderr.count(b'frame ')} incremental frames match full draws", flush=True)


def header(x, mode=""):
    return [f"press {x},135", f"release{mode} {x},135"]


def rule(x, value):
    return [*header(x, "-filter"), "edit commit " + value, "edit submit"]


with table("replace-scan", "scan") as v:
    before = v.rows()
    v.send("tab", "edit commit B")
    v.wait("paused scan")
    assert "Loading…" in v.send("poll") and v.rows() == before
    v.send("edit commit ook 0", "edit submit", *header(730), *header(730), *header(200, "-shift"),
           *rule(730, ">=95"), *rule(560, "Ada"))
    assert v.rows() == before and "100000" in v.frame
    frame = v.settle()
    assert "▼1" in frame and "▲2" in frame and "Clear (2)" in frame, [line for line in frame.splitlines() if "bold" in line]
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        sql = """FROM records WHERE f2_title LIKE 'Book 0%' AND f1_pages>=95 AND f0_author='Ada'"""
        expected = db.execute("SELECT id,f2_title,f0_author,f1_pages " + sql +
                              " ORDER BY f1_pages DESC,f2_title,position LIMIT 8").fetchall()
        count, = db.execute("SELECT count(*) " + sql).fetchone()
    assert v.rows() == [tuple(map(str, row)) for row in expected], v.rows()
    assert f"page 0 {count} 24 1" in v.log.read_text()
    assert "query discarded 1 SQLite interrupted" in v.log.read_text()
    v.send("clear-filters", *rule(730, ">5000"))
    assert "Clear (1)" in v.settle() and not v.rows()

with table("late-reply", "reply") as v:
    v.send(*header(730))
    v.wait("paused reply")
    v.send(*header(730))
    v.wait("query ready 2")
    v.send(*header(730))
    assert "▲" not in v.settle() and "▼" not in v.frame
    assert v.rows()[0][1] == "Book 000001"
    assert "query discarded 1 completed" in v.log.read_text()
    assert [s for s in v.log.read_text().splitlines() if s.startswith("query applied")] == ["query applied 3"]

with table("cancel-and-edit", "scan", True) as v:
    v.send("nav down", "nav right", "activate", "edit commit 999", "edit submit")
    before = v.rows(3)
    v.send("add-sort")
    v.wait("paused scan")
    v.send("paste 2\n88", "history undo", "activate", "end", "hide-column", "reset-layout")
    assert "paste-target" not in v.frame and "editing " not in v.frame and v.rows(3) == before
    assert "paste-target" in v.send("clear") and "query-pending" not in v.frame
    v.wait("query discarded 1")
    v.send("history undo", *rule(500, "=999"))
    v.settle()
    assert not v.rows(3)
    v.send("history redo", *header(500))
    v.settle()
    assert v.rows(3) == before[:1] and before[0][1] == "999"
    v.send("nav down", "nav right", "hide-column")
    assert "Minutes" in v.frame and "Minutes" not in v.settle()
    assert "Clear (" not in v.frame and "▲" not in v.frame

with table("restore-search", session=True) as v:
    v.send("tab", "edit commit Systems")
    v.settle()
    before = v.rows(3)
    v.send("edit select", "edit commit absent", "clear")
    assert "value Systems" in v.frame and "absent" not in v.frame and v.rows(3) == before
    assert "query-pending" not in v.frame

with table("locked-retry", session=True) as v:
    v.send("nav down", "nav right", "add-sort")
    before = v.settle()
    first = v.rows(3)
    assert "▲" in before
    with closing(sqlite3.connect(out / "locked-retry/table/sessions.sqlite3")) as writer:
        writer.execute("BEGIN EXCLUSIVE")
        v.send("hide-column")
        frame = v.settle()
        assert "SQLite busy" in frame and "Minutes" in frame and "▲" in frame and v.rows(3) == first
        assert not list((out / "locked-retry").glob("*.rtn-layout"))
        writer.rollback()
    v.send("hide-column")
    assert "Minutes" not in v.settle()
    assert len(list((out / "locked-retry").glob("*.rtn-layout"))) == 1

with table("stale-snapshot", session=True) as v:
    before = v.rows(3)
    v.send("tab", "edit commit Systems")
    v.wait("query ready 1")
    with closing(sqlite3.connect(out / "stale-snapshot/table/sessions.sqlite3")) as writer:
        writer.execute("CREATE TABLE external_change (id INTEGER)")
        writer.commit()
    assert "SQLite snapshot changed" in v.settle() and v.rows(3) == before
    assert "value Systems" not in v.frame

with table("close-active", "scan") as v:
    v.send(*header(730))
    v.wait("paused scan")
assert "query discarded 1 SQLite interrupted" in v.log.read_text()
assert [sha256(p.read_bytes()).digest() for p in (books, study)] == original
