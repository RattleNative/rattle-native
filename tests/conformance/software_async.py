"""Exercise the software table protocol with deterministic SQLite checkpoints."""
from contextlib import closing, contextmanager
from hashlib import sha256
import os
from pathlib import Path
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from software_driver import Table, header, rule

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


@contextmanager
def table(label, probe=None, session=False, sorted_minutes=False, wake=None, source=None, cache=None):
    bundle = (run / ("session-grid.rshb" if session else "book-grid.rshb")).read_bytes()
    if sorted_minutes:
        bundle = bundle.replace(b"sessions search|", b"sessions search - minutes asc|")
    exe = run / ("query-probe/desktop" if probe else "book-software")
    log = out / (label + ".log")
    args = [exe, source or (study if session else books), version, out / label, "--layout-dir", out / label,
            "--async-queries", "--live", str(len(bundle))]
    env = dict(os.environ, PAGED_PROBE=probe or "")
    env.pop("RTN_QUERY_FD", None)
    env.pop("RTN_TABLE_TEXT_CACHE", None)
    if cache:
        env["RTN_TABLE_TEXT_CACHE"] = cache
    if wake:
        env["RTN_QUERY_FD"] = str(wake.fileno())
    with log.open("wb") as trace:
        proc = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=trace,
                                env=env, pass_fds=(wake.fileno(),) if wake else ())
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
    if not cache:
        assert not any(s.startswith("text cache ") for s in lines)
    assert all(int(line.split()[3]) <= (18 if session else 24) for line in lines if line.startswith("page "))
    (out / (label + ".frames")).write_bytes(view.frames)
    draw = subprocess.run([run / "rattle-frame", "--check"], input=view.frames, capture_output=True, timeout=45)
    assert draw.returncode == 0, draw.stderr[-500:]
    print(f"PASS async {label}  {draw.stderr.count(b'frame ')} incremental frames match full draws", flush=True)


# Only published replies signal the host. A stale hint cannot install an
# older generation and a closed socket must not terminate the worker.
receiver, sender = socket.socketpair()
with receiver, sender, table("completion", "reply", wake=sender) as v:
    receiver.settimeout(5)
    assert receiver.recv(1) == b"!"
    v.send("end")
    v.wait("paused reply")
    v.send("wheel 196,180 -4096")
    v.wait("query discarded 1")
    v.wait("query ready 2")
    assert receiver.recv(8) == b"+"
    v.send("end")
    assert "99993–100000" in v.settle()
    receiver.close()
    v.send("home")
    assert "1–8 of 100000" in v.settle()


# Hold the first scan across the second request. Enter must release only
# the latest draft's timer even if the worker cannot take it yet.
with table("submit-queued", "queued") as v:
    before = v.rows()
    v.send("tab", "edit commit B")
    v.wait("paused scan")
    v.send("edit commit ook", "edit preedit 3 地圖", "edit submit")
    assert "editing " in v.frame and "地圖" in v.frame and "query expedited" not in v.log.read_text()
    v.send("edit cancel", "edit submit", "edit submit")
    assert "editing " not in v.frame and "query-pending" in v.frame
    assert v.log.read_text().splitlines().count("query expedited 2") == 1
    assert "query-pending" not in v.send("clear") and v.rows() == before
    v.wait("query discarded 1")
    assert "query start 2" not in v.log.read_text()
    v.send("tab", "edit commit Book 000012", "edit submit")
    v.settle()
    assert len(v.rows()) == 1 and v.rows()[0][1] == "Book 000012"
    assert [s for s in v.log.read_text().splitlines() if s.startswith("query applied")] == ["query applied 4"]

with table("submit-active", "scan") as v:
    v.send("tab", "edit commit B")
    v.wait("paused scan")
    v.send("edit submit", "poll")
    assert "query-pending" in v.frame and "editing " not in v.frame
    v.send("clear")
    v.wait("query discarded 1")
    assert "query queued 2" not in v.log.read_text() and "query expedited" not in v.log.read_text()


with table("submit-ready") as v:
    v.send("tab", "edit commit Book 000012")
    v.wait("query ready 1")
    v.send("edit submit")
    v.settle()
    assert len(v.rows()) == 1 and v.rows()[0][1] == "Book 000012"
    v.send("tab", "edit submit")
    assert "query-pending" not in v.frame and "query expedited" not in v.log.read_text()
    assert [s for s in v.log.read_text().splitlines() if s.startswith("query queued")] == ["query queued 1"]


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
    v.send("end", "pageup", "wheel 196,180 -48")
    v.settle()
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        expected = db.execute("SELECT id,f2_title,f0_author,f1_pages " + sql +
                              " ORDER BY f1_pages DESC,f2_title,position LIMIT 8 OFFSET ?", (count - 17,)).fetchall()
    assert v.rows() == [tuple(map(str, row)) for row in expected]
    assert f"page {count - 17} {count} 24 1" in v.log.read_text()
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

with table("forward-reverse") as v:
    # Prefetch must leave a hot viewport interactive. No poll is necessary.
    assert "query-pending" not in v.send("pagedown")
    v.wait("query ready 1")
    assert "query-pending" not in v.send("pagedown", "pagedown")
    assert v.rows()[0][1] == "Book 000025" and "prefetch used 1 24" in v.log.read_text()
    v.send("pageup")
    v.wait("query ready 3")
    assert "query-pending" not in v.send("pageup")
    assert v.rows()[0][1] == "Book 000009" and "prefetch used 3 8" in v.log.read_text()

with table("retarget", "reply") as v:
    before = v.rows()
    v.send("end")
    v.wait("paused reply")
    v.send("pageup", "wheel 196,180 -48", "poll")
    assert "Loading…" in v.frame and v.rows() == before
    assert "paging retargeted 1 99983" in v.log.read_text()
    assert "query-pending" not in v.send("home") and v.rows() == before
    v.wait("query discarded 1")
    v.send("end", "pageup", "pageup", "pageup", "wheel 196,180 96")
    v.settle()
    assert v.rows()[0][1] == "Book 099971" and "paging applied 1 " not in v.log.read_text()

with table("replace-page", "reply") as v:
    v.send("end")
    v.wait("paused reply")
    v.send("tab", "edit commit Book 000012")
    v.settle()
    assert len(v.rows()) == 1 and v.rows()[0][1] == "Book 000012"
    assert "paging applied 1 " not in v.log.read_text()

with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as db:
    records = db.execute("SELECT f2_subject,f1_minutes,id FROM records ORDER BY position").fetchall()

def moved(view, command, expected, first):
    if "query-pending" in view.send(command):
        view.settle()
    width = len(expected[0])
    visible = 8 if width == 4 else 6
    assert view.rows(width) == [tuple(map(str, row)) for row in expected[first:first + visible]]
    assert f"{first + 1}–{first + visible} of {len(expected)}" in view.frame


# Six visible rows, 18 resident rows, 36 source positions in the prefix.
# IDs decrease with position. A late hit therefore precedes the prefix in
# the FTS cursor. Exercise both sides of each boundary with a hidden field.
prefix_db = out / "prefix.sqlite3"
positions = {
    "exact": list(range(len(records) - 18, len(records))),
    "enough": list(range(1, 36, 2)) + [len(records) - 1],
    "partial": list(range(1, 34, 2)) + [36, len(records) - 1],
}
with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(prefix_db)) as db:
    src.backup(db)
    for i in range(len(records)):
        day = " ".join(k for k, indices in positions.items() if i in indices) or "other"
        db.execute("UPDATE records SET f0_day=? WHERE position=?", (day, i))
    db.execute("INSERT INTO rsh_fts_records(rsh_fts_records) VALUES('delete-all')")
    db.execute("INSERT INTO rsh_fts_records(rowid,body) SELECT id,lower(f0_day || ' ' || f2_subject) FROM records")
    db.execute("INSERT INTO rsh_fts_ready(source,format) VALUES('records',?)", (version,))
    db.commit()

with table("first-block", session=True, source=prefix_db) as v:
    for term, indices in positions.items():
        expected = [records[i] for i in indices]
        v.send("tab", "edit select", "edit commit " + term, "edit submit")
        assert " · FTS5" in v.settle()
        assert f"page 0 {len(expected)} 18 1" in v.log.read_text()
        for action, first in [("home", 0), ("pagedown", 6), ("pagedown", 12), ("end", len(indices) - 6)]:
            moved(v, action, expected, first)
    v.send("tab", "edit select", "edit commit absent", "edit submit")
    v.settle()
    assert not v.rows(3) and "page 0 0 0 1" in v.log.read_text()


with table("replace-count", "scan") as v:
    before = v.rows()
    v.send("tab", "edit commit Book 0")
    v.wait("paused scan")
    v.send("edit select", "edit commit Book 100000", "edit submit")
    assert v.rows() == before
    v.settle()
    assert len(v.rows()) == 1 and v.rows()[0][1] == "Book 100000"
    assert "query discarded 1 SQLite interrupted" in v.log.read_text()
    assert "query applied 1" not in v.log.read_text()


# Two Unicode characters always use literal search. Without a ready index,
# the longer term must take that same path. A hit beyond the retained rows
# contributes to the count and is still reachable in either direction.
literal_db = out / "literal.sqlite3"
with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(literal_db)) as db:
    src.backup(db)
    db.execute("UPDATE records SET f0_day='Été 地圖' WHERE position % 3 = 0")
    assert not db.execute("SELECT 1 FROM rsh_fts_ready WHERE source='records'").fetchone()
    db.commit()
with table("first-literal", session=True, source=literal_db) as v:
    for term in ["ÉT", "ÉTÉ 地圖"]:
        v.send("tab", "edit select", "edit commit " + term, "edit submit")
        assert " · FTS5" not in v.settle()
        expected = records[::3]
        assert f"page 0 {len(expected)} 18 0" in v.log.read_text()
        for action, first in [("home", 0), ("pagedown", 6), ("pagedown", 12),
                              ("end", len(expected) - 6), ("home", 0)]:
            moved(v, action, expected, first)


def search(view, term):
    view.send("tab", "edit select", "edit commit " + term, "edit submit")
    return view.settle()


# Normalized strings include hidden fields. A warm count must carry the
# same end boundary as the streaming reader for reverse navigation.
with table("text-hidden", session=True, source=literal_db, cache="1") as v:
    for term in ["ÉT", "地", "地圖"]:
        assert " · FTS5" not in search(v, term)
        moved(v, "home", records[::3], 0)
        moved(v, "end", records[::3], len(records[::3]) - 6)
    search(v, "1D")  # Adjacent bodies must not match across a row boundary.
    assert not v.rows(3)
    assert v.log.read_text().count("text cache built 73 ") == 1
    assert v.log.read_text().count("text cache hit 73") == 3


with table("text-history", session=True, cache="1") as v:
    search(v, "Sy")
    v.send("nav down", "activate", "edit commit 地圖", "edit submit")
    assert "Saved" in v.frame
    for action, term, present in [(None, "地", True), ("undo", "地圖", False), ("redo", "圖", True)]:
        if action:
            v.send("history " + action)
        search(v, term)
        assert v.rows(3) == ([("地圖", "25", "901")] if present else [])
        assert " · FTS5" in search(v, "Day 01 地圖")
        assert bool(v.rows(3)) == present
    assert v.log.read_text().count("text cache built 73 ") == 4


# Indexed requests do not prime the deferred policy. Each committed
# change starts a new reader, including both directions of history.
with table("second-history", session=True, cache="second") as v:
    assert " · FTS5" in search(v, "Day 01")
    search(v, "Sy")
    assert "text cache " not in v.log.read_text()
    v.send("nav down", "activate", "edit commit 地圖", "edit submit")
    assert "Saved" in v.frame
    for action, present in [(None, True), ("undo", False), ("redo", True)]:
        if action:
            v.send("history " + action)
        offset = v.log.stat().st_size
        search(v, "地")
        assert bool(v.rows(3)) == present
        assert "text cache " not in v.log.read_bytes()[offset:].decode()
        search(v, "地圖")
        assert bool(v.rows(3)) == present
        assert "text cache built 73 " in v.log.read_bytes()[offset:].decode()
    search(v, "圖")
    assert v.rows(3) == [("地圖", "25", "901")]
    assert "text cache hit 73" in v.log.read_text()


# The auto decision uses the source size, not the number of matches.
boundary = out / "threshold.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(boundary)) as db:
    src.backup(db)
    for size in [16384, 16383]:
        db.execute("DELETE FROM records WHERE position>=?", (size,))
        db.commit()
        with table(f"auto-{size}", source=boundary, cache="auto") as v:
            for term in ["地", "地圖", "ÉT"]:
                assert "1–8 of 16" in search(v, term)
                assert v.rows()[0][1] == "Book 001000"
            trace = v.log.read_text()
            if size == 16384:
                assert trace.count("text cache built 16384 ") == 1
                assert trace.count("text cache hit 16384") == 2
            else:
                assert "text cache " not in trace

# Each title and its separator take 12 bytes. A 116-byte author
# puts the table exactly at 1 MiB. A wide prefix delays admission until
# the first scan confirms that the full table fits.
with closing(sqlite3.connect(boundary)) as db:
    db.execute("UPDATE records SET f0_author=printf('%0512d',id) WHERE position<64")
    db.execute("UPDATE records SET f0_author=printf('%0116d',id) WHERE position>=64")
    db.commit()
    for policy in ["auto", "chunked", "adaptive"]:
        with table(f"{policy}-overestimate", source=boundary, cache=policy) as v:
            for term in ["B", "Bo", "o"]:
                assert "1–8 of 16383" in search(v, term)
            trace = v.log.read_text()
            assert trace.count("text auto defer 16383 ") == 1
            assert trace.count("text cache built 16383 ") == trace.count("text cache hit 16383") == 1
    db.execute("DELETE FROM records WHERE position>=8192")
    for width in [115, 116]:
        db.execute("UPDATE records SET f0_author=printf('%0*d',?,id)", (width,))
        db.commit()
        with table(f"auto-bytes-{width}", source=boundary, cache="auto") as v:
            for term in ["B", "Bo", "o"]:
                assert "1–8 of 8192" in search(v, term)
            trace = v.log.read_text()
            assert trace.count("text cache built 8192 ") == int(width == 116)
            assert trace.count("text cache hit 8192") == (2 if width == 116 else 0)


# One lookup before an edit must not delay the next build. A second
# query reuses the new snapshot, while undo and redo invalidate it.
with table("auto-history", cache="auto") as v:
    search(v, "a")
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    for action, term, title, tag in [
        (None, "青0", "青0", "built"),
        (None, "青", "青0", "hit"),
        ("undo", "a", "Book 000001", "built"),
        ("redo", "青", "青0", "built"),
    ]:
        if action:
            v.send("history " + action)
        offset = v.log.stat().st_size
        search(v, term)
        assert v.rows()[0][1] == title
        lines = v.log.read_bytes()[offset:].decode().splitlines()
        assert [s.split()[:4] for s in lines if s.startswith("text ")] == [["text", "cache", tag, "100000"]]
        assert " · FTS5" in search(v, "Ada 青0")
        assert bool(v.rows()) == (title == "青0")


# A narrow prefix underestimates the full cost. Later snapshots must
# measure during the scan instead of repeating the failed allocation.
skew = out / "skew.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(skew)) as db:
    src.backup(db)
    db.execute("UPDATE records SET f0_author=printf('%0500d',id) WHERE position BETWEEN 64 AND 20063")
    db.commit()
with table("auto-skew", source=skew, cache="auto") as v:
    search(v, "a")
    assert "text cache limit 8388608" in v.log.read_text()
    for title in ["青0", "青1"]:
        v.send("press 200,180", "release 200,180", "edit commit " + title, "edit submit")
        assert "Saved" in v.frame
        search(v, title)
        assert v.rows()[0][1] == title
    trace = v.log.read_text()
    assert trace.count("text cache ") == 1 and trace.count("text auto budget 100000 ") == 2


# On the 64-bit target this is one byte over the conservative threshold
# including 16-byte entries and 65535 bytes of possible spare capacity.
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(boundary)) as db:
    src.backup(db)
    db.execute("DELETE FROM records WHERE position>=16384")
    db.execute("UPDATE records SET f0_author=printf('%0*d',480 + 2*(position=0),id)")
    db.commit()
with table("auto-recover", source=boundary, cache="auto") as v:
    search(v, "Bo")
    assert "text auto budget 16384 8060930" in v.log.read_text()
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    for term in ["青0", "青", "青0"]:
        assert "1–1 of 1" in search(v, term)
    trace = v.log.read_text()
    assert "text auto defer 16384 8060923" in trace
    assert trace.count("text cache built 16384 ") == trace.count("text cache hit 16384") == 1


# A successful measurement alone clears the budget miss for the next
# snapshot, even if an edit arrives before the deferred build.
with table("auto-recover-edit", source=boundary, cache="auto") as v:
    search(v, "Bo")
    assert "text auto budget 16384 " in v.log.read_text()
    for title, tag in [("青0", "auto defer"), ("青1", "cache built")]:
        v.send("press 200,180", "release 200,180", "edit commit " + title, "edit submit")
        assert "Saved" in v.frame
        offset = v.log.stat().st_size
        assert "1–1 of 1" in search(v, title)
        assert f"text {tag} 16384 " in v.log.read_bytes()[offset:].decode()
    search(v, "青0")
    assert not v.rows() and "text cache hit 16384" in v.log.read_text()


# Single-row reuse is opt-in. Compare the visible page, SQLite and FTS5
# independently, including a lowercase expansion and a non-leading row.
def stored_title(label, key, title, present):
    path = out / label / "table/books.sqlite3"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT f2_title FROM records WHERE id=?", (key,)).fetchone() == (title,)
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        for term, expected in [("青i\u0307", present), ("book 000002", not present)]:
            found = db.execute("SELECT rowid FROM rsh_fts_records WHERE rowid=? AND body MATCH ?", (key, term)).fetchall()
            assert found == ([(int(key),)] if expected else [])


with table("incremental-history", cache="incremental") as v:
    search(v, "Bo")
    original_rows = v.rows()
    key = original_rows[1][0]
    assert original_rows[1][1] == "Book 000002"
    v.send("press 200,220", "release 200,220", "edit commit 青İ", "edit submit")
    assert "Saved" in v.frame
    for action, present in [(None, True), ("undo", False), ("redo", True)]:
        if action:
            v.send("history " + action)
        stored_title("incremental-history", key, "青İ" if present else "Book 000002", present)
        assert " · FTS5" in search(v, "青i\u0307")
        assert bool(v.rows()) == present
        search(v, "İ")
        assert [r[:2] for r in v.rows()] == ([(key, "青İ")] if present else [])
    search(v, "Bo")
    assert v.rows()[:7] == original_rows[:1] + original_rows[2:]
    trace = v.log.read_text()
    assert trace.count("text cache built ") == 1 and trace.count("text patch applied 100000 ") == 3


# A canceled request may retire its reply, but not the committed edit.
with table("incremental-cancel", "text", cache="incremental") as v:
    search(v, "Bo")
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    v.send("tab", "edit select", "edit commit 青", "edit submit")
    v.wait("paused text")
    v.send("clear")
    v.wait("query discarded 2")
    search(v, "青0")
    assert [r[1] for r in v.rows()] == ["青0"]
    trace = v.log.read_text()
    assert trace.count("text patch applied ") == 1 and trace.count("text cache built ") == 1


# Even a completed patch cannot bypass the UI connection's version check.
with table("incremental-stale", cache="incremental") as v:
    search(v, "Bo")
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    before = v.rows()
    v.send("tab", "edit select", "edit commit 青", "edit submit")
    v.wait("query ready 2")
    with closing(sqlite3.connect(out / "incremental-stale/table/books.sqlite3")) as other:
        other.execute("UPDATE records SET f2_title='青1' WHERE position=1")
        other.commit()
    assert "SQLite snapshot changed" in v.settle() and v.rows() == before
    assert "text patch applied " in v.log.read_text()


# No-op saves leave the reader intact. Numeric changes update visible
# values without introducing digits into the searchable text.
with table("incremental-number", cache="incremental") as v:
    search(v, "Bo")
    v.send("press 730,180", "release 730,180", "edit commit 1", "edit submit")
    search(v, "B")
    assert "text patch " not in v.log.read_text()
    v.send("press 730,180", "release 730,180", "edit commit 4999", "edit submit")
    assert "Saved" in v.frame
    search(v, "Bo")
    assert v.rows()[0][-1] == "4999"
    search(v, "49")
    assert all("49" in title for _, title, _, _ in v.rows())
    trace = v.log.read_text()
    assert trace.count("text patch applied ") == 1 and trace.count("text cache built ") == 1


# Two commits without an intervening request must not patch only the last ID.
with table("incremental-multiple", cache="incremental") as v:
    search(v, "Bo")
    for title in ["青0", "青1"]:
        v.send("press 200,180", "release 200,180", "edit commit " + title, "edit submit")
        assert "Saved" in v.frame
    search(v, "青")
    assert [r[1] for r in v.rows()] == ["青0", "青1"]
    trace = v.log.read_text()
    assert trace.count("text cache built ") == 2 and "text patch " not in trace


# Pasting, undoing and redoing a multi-row batch use fresh snapshots.
with table("incremental-paste", cache="incremental") as v:
    search(v, "Bo")
    values = "青0\n青1"
    v.send("press 200,180", "release 200,220", f"paste {len(values.encode())}\n{values}")
    assert "Pasted" in v.frame
    for action, present in [(None, True), ("undo", False), ("redo", True)]:
        if action:
            v.send("history " + action)
        search(v, "青" if present else "青0")
        assert [r[1] for r in v.rows()] == (["青0", "青1"] if present else [])
    trace = v.log.read_text()
    assert trace.count("text cache built ") == 4 and "text patch " not in trace


# The paste anchor is unchanged. Only the second row belongs to the
# replayed transaction, so undo and redo must patch that row's ID.
with table("incremental-anchor", cache="incremental") as v:
    search(v, "Bo")
    values = "Book 000001\n青1"
    v.send("press 200,180", "release 200,220", f"paste {len(values.encode())}\n{values}")
    assert "Pasted" in v.frame
    for action, present in [(None, True), ("undo", False), ("redo", True)]:
        if action:
            v.send("history " + action)
        search(v, "青" if present else "青1")
        assert [r[1] for r in v.rows()] == (["青1"] if present else [])
    trace = v.log.read_text()
    assert trace.count("text cache built ") == 2 and trace.count("text patch applied ") == 2


# Abort after the text and its postings changed, before readiness is restored.
rollback = out / "incremental-fault.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(rollback)) as db:
    src.backup(db)
    db.execute("""CREATE TRIGGER fail_ready BEFORE INSERT ON rsh_fts_ready
                  BEGIN SELECT RAISE(ABORT, 'fault'); END""")
with table("incremental-rollback", source=rollback, cache="incremental") as v:
    search(v, "Bo")
    key = v.rows()[1][0]
    v.send("press 200,220", "release 200,220", "edit commit 青İ", "edit submit")
    assert "invalid: SQLite store" in v.frame
    v.send("clear")
    assert "Nothing to undo" in v.send("history undo")
    stored_title("incremental-rollback", key, "Book 000002", False)
    search(v, "青")
    assert not v.rows()
    trace = v.log.read_text()
    assert "text cache hit 100000" in trace and "text patch " not in trace


# An extra trigger can change another row. Use a non-indexed fixture to
# observe that side effect independently of the editor's own FTS updates.
with closing(sqlite3.connect(rollback)) as db:
    db.execute("DROP TRIGGER fail_ready")
    db.execute("DELETE FROM rsh_fts_ready")
    db.execute("""CREATE TRIGGER side_effect AFTER UPDATE ON records WHEN NEW.position=0
                  BEGIN UPDATE records SET f2_title='青1' WHERE position=1; END""")
    db.commit()
with table("incremental-trigger", source=rollback, cache="incremental") as v:
    search(v, "Bo")
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    search(v, "青")
    assert [r[1] for r in v.rows()] == ["青0", "青1"]
    trace = v.log.read_text()
    assert "text patch discarded" in trace and trace.count("text cache built ") == 2


# Grow past the conservative budget. The committed result must survive
# the discarded cache, and the next search must stream the same data.
with closing(sqlite3.connect(boundary)) as db:
    db.execute("UPDATE records SET f0_author=printf('%0480d',id) WHERE position=0")
    db.commit()
with table("incremental-budget", source=boundary, cache="incremental") as v:
    search(v, "Bo")
    v.send("press 200,180", "release 200,180", "edit commit 青青abcdefgh", "edit submit")
    assert "Saved" in v.frame
    for term in ["青", "青青"]:
        assert "1–1 of 1" in search(v, term)
    trace = v.log.read_text()
    assert "text patch discarded" in trace and "text auto budget 16384 " in trace
    assert "text cache hit" not in trace and "text cache limit" not in trace


# Thirty-two rows and two cells per row. Verify every committed row
# and posting, including rows outside the viewport, after each replay.
def first_batch(view):
    search(view, "Bo")
    view.send("nav down", "nav right", "extend right", "extend right")
    for step in ["extend pagedown"] * 4 + ["extend up"]:
        if "query-pending" in view.send(step):
            view.settle()
    assert "32 × 3 selected" in view.frame
    text = "\n".join(f"青河0{i:02}İ\t{4000 + i}" for i in range(32))
    view.send(f"paste {len(text.encode())}\n{text}")


def check_batch(label, changed):
    path = out / label / "table/books.sqlite3"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        rows = db.execute("SELECT id,f2_title,f1_pages FROM records ORDER BY position LIMIT 33").fetchall()
        for i, (key, title, pages) in enumerate(rows):
            new = changed and i < 32
            original = f"Book {i + 1:06}"
            assert (title, pages) == ((f"青河0{i:02}İ", 4000 + i) if new else (original, i + 1))
            for term, present in [(original.lower(), not new), (f"青河0{i:02}i\u0307", new)]:
                hits = db.execute("SELECT rowid FROM rsh_fts_records WHERE rowid=? AND body MATCH ?",
                                  (key, term)).fetchall()
                assert hits == ([(key,)] if present else [])


with table("chunked-history", cache="chunked") as v:
    first_batch(v)
    assert "Pasted" in v.frame
    for action, changed in [(None, True), ("undo", False), ("redo", True)]:
        if action:
            v.send("history " + action)
        check_batch("chunked-history", changed)
        search(v, "青" if changed else "青河")
        assert [r[1] for r in v.rows()] == ([f"青河0{i:02}İ" for i in range(8)] if changed else [])
    trace = v.log.read_text()
    assert trace.count("text blocks patched 32 1") == 3 and trace.count("text cache built ") == 1


# One ID/offset pair per row and one String per block, even when the
# last block has just one row. The normalized bodies are exactly 16 bytes.
edges = out / "chunked-edges.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(edges)) as db:
    src.backup(db)
    db.execute("DELETE FROM records WHERE position>=16385")
    db.execute("UPDATE records SET f0_author='abcd',f2_title=printf('Book %06d',position+1)")
    db.execute("UPDATE records SET f0_author='邊x',id=id+4294967296 WHERE position IN (255,256,16384)")
    db.execute("UPDATE metadata SET last_id=(SELECT max(id) FROM records)")
    db.commit()
with table("chunked-edges", source=edges, cache="chunked") as v:
    original_titles = ["Book 000256", "Book 000257", "Book 016385"]
    search(v, "邊")
    assert [r[1] for r in v.rows()] == original_titles
    expected = 16385 * 16 + 65 * 24 + 64 * 4096 + 1024
    assert f"text cache built 16385 {expected}" in v.log.read_text().splitlines()
    titles = ["青", "青河河河河İ", "青3"]
    values = "\n".join(titles)
    v.send("press 200,180", "release 200,260", f"paste {len(values.encode())}\n{values}")
    assert "Pasted" in v.frame
    for action, names in [(None, titles), ("undo", original_titles), ("redo", titles)]:
        if action:
            v.send("history " + action)
        search(v, "邊x")
        assert [r[1] for r in v.rows()] == names
        assert "1–8 of 16382" in search(v, "ab")
    trace = v.log.read_text()
    assert trace.count("text blocks patched 3 3") == 3 and trace.count("text cache built ") == 1


# One no-op and two edits in a paste should patch only two rows.
# A second commit before the next request forces a fresh reader instead.
with table("chunked-noop", cache="chunked") as v:
    search(v, "Bo")
    values = "Book 000001\n青0\n青1"
    v.send("press 200,180", "release 200,260", f"paste {len(values.encode())}\n{values}")
    assert "Pasted" in v.frame
    search(v, "青")
    assert [r[1] for r in v.rows()] == ["青0", "青1"]
    v.send("history undo", "history redo")
    search(v, "青1")
    assert [r[1] for r in v.rows()] == ["青1"]
    trace = v.log.read_text()
    assert trace.count("text blocks patched 2 1") == trace.count("text patch applied ") == 1
    assert trace.count("text cache built ") == 2


# Abort on the last numeric change, after all 32 text updates and postings.
failed_batch = out / "failed-batch.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(failed_batch)) as db:
    src.backup(db)
    db.execute("""CREATE TRIGGER fail_last BEFORE UPDATE OF f1_pages ON records WHEN OLD.position=31
                  BEGIN SELECT RAISE(ABORT, 'fault'); END""")
for policy in ["chunked", "adaptive"]:
    with table(f"{policy}-rollback", source=failed_batch, cache=policy) as v:
        first_batch(v)
        assert "invalid: SQLite store" in v.frame
        assert "Nothing to undo" in v.send("history undo")
        check_batch(f"{policy}-rollback", False)
        search(v, "青")
        assert not v.rows()
        trace = v.log.read_text()
        assert "text cache hit 100000" in trace and "text patch " not in trace


# A narrow first block admits a near-limit cache. The first replacement
# fits but the whole paste cannot. A partial patch must never be published.
near_limit = out / "chunked-full.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(near_limit)) as db:
    src.backup(db)
    db.execute("DELETE FROM records WHERE position>=16384")
    db.execute("UPDATE records SET f0_author=printf('%0*d',CASE WHEN position<256 THEN 464 ELSE 484 END,id)")
    db.commit()
for policy in ["chunked", "adaptive"]:
    with table(f"{policy}-full", source=near_limit, cache=policy) as v:
        search(v, "Bo")
        reserved, = [int(s.split()[4]) for s in v.log.read_text().splitlines() if s.startswith("text cache built ")]
        assert 350 < 8388608 - reserved < 2600
        values = "\n".join(["青" * 120] * 8)
        v.send("nav down", "nav right", *(["extend down"] * 7))
        assert "8 × 1 selected" in v.frame
        v.send(f"paste {len(values.encode())}\n{values}")
        assert "Pasted" in v.frame
        assert "1–8 of 8" in search(v, "青")
        assert "1–8 of 8" in search(v, "青青")
        trace = v.log.read_text()
        assert "text patch discarded" in trace and "text auto budget 16384 " in trace
        assert "text cache hit" not in trace and "text blocks patched" not in trace


# Each paste removes its four titles from the Bo result. The combined
# update runs out of space and must scan all eight rows from SQLite.
with table("adaptive-merged-full", source=near_limit, cache="adaptive") as v:
    search(v, "Bo")
    titles = ["青" * 119 + str(i) for i in range(8)]
    for i in (0, 4):
        values = "\n".join(titles[i:i + 4])
        v.send("press 200,180", "release 200,327", f"paste {len(values.encode())}\n{values}")
        assert "Pasted" in v.frame
    for term in ("青", "青青"):
        assert "1–8 of 8" in search(v, term)
        assert [r[1] for r in v.rows()] == titles
    trace = v.log.read_text()
    assert trace.count("text patch discarded") == 1 and "text auto budget 16384 " in trace
    assert "text cache hit" not in trace and "text patch applied" not in trace


# A 24-byte prefix sample hides 493-byte rows. The single extra row
# requires another 4,096 flat entries, while blocks still fit.
adaptive = out / "adaptive.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(adaptive)) as db:
    src.backup(db)
    db.execute("DELETE FROM records WHERE position>=16385")
    db.execute("UPDATE records SET f2_title=printf('Book %06d',position+1), "
               "f0_author=printf('%0*d',CASE WHEN position<64 THEN 12 ELSE 481 END,id)")
    db.commit()
for policy in ("auto", "adaptive"):
    with table(f"{policy}-short-prefix", source=adaptive, cache=policy) as v:
        for term in ["Bo", "B", "o"]:
            assert "1–8 of 16385" in search(v, term)
            assert [r[1] for r in v.rows()] == [f"Book {i:06}" for i in range(1, 9)]
        trace = v.log.read_text()
        if policy == "adaptive":
            assert trace.count("text adaptive chunked") == trace.count("text cache built 16385 ") == 1
            assert trace.count("text cache hit 16385") == 2 and "text cache limit" not in trace
        else:
            assert trace.count("text cache limit 8388608") == 1
            assert "text cache hit" not in trace and "text cache built" not in trace


# Both snapshots contain 16,384 normalized bodies averaging 492 bytes.
# Only flat fits the conservative estimates on a full scan. The first
# prefix overestimates the total. The second underestimates it and leaves
# 1,008 unused bytes in each block, exhausting the actual chunked budget.
with closing(sqlite3.connect(adaptive)) as db:
    db.execute("DELETE FROM records WHERE position>=16384")
    db.execute("UPDATE records SET f0_author=printf('%0*d',480+(position<64)-(position>=16320),id)")
    db.commit()
with table("adaptive-measure", source=adaptive, cache="adaptive") as v:
    for term in ["Bo", "B", "o"]:
        assert "1–8 of 16384" in search(v, term)
    trace = v.log.read_text()
    assert trace.count("text auto defer 16384 8060928") == trace.count("text adaptive flat") == 1
    assert trace.count("text cache hit 16384") == 1 and "text cache limit" not in trace

with closing(sqlite3.connect(adaptive)) as db:
    # 10*92 + 104 fills the first 1 KiB. Two 504-byte bodies leave 16
    # bytes before 242 half-KiB bodies and a final 16-byte row.
    db.execute("""UPDATE records SET f0_author=printf('%0*d',CASE
                  WHEN position%256<10 THEN 80 WHEN position%256=10 THEN 92
                  WHEN position%256<13 THEN 492 WHEN position%256=255 THEN 4
                  ELSE 500 END,0)""")
    db.commit()
with table("adaptive-overflow", source=adaptive, cache="adaptive") as v:
    for term in ["Bo", "B", "o"]:
        assert "1–8 of 16384" in search(v, term)
    trace = v.log.read_text()
    assert trace.count("text cache limit 8388608") == trace.count("text auto defer 16384 8060928") == 1
    assert trace.count("text adaptive flat") == trace.count("text cache hit 16384") == 1
    assert "text adaptive chunked" not in trace


# An edit invalidates the adaptive flat cache. Cross the flat limit by
# growing a title, undo, then shorten the sampled prefix to admit blocks.
with closing(sqlite3.connect(adaptive)) as db:
    db.execute("UPDATE records SET f0_author=printf('%0480d',id)")
    db.commit()
with table("adaptive-switch", source=adaptive, cache="adaptive") as v:
    search(v, "Bo")
    assert "text adaptive flat" in v.log.read_text()
    v.send("press 200,180", "release 200,180", "edit commit 青青abcdefgh", "edit submit")
    assert "Saved" in v.frame
    assert "1–1 of 1" in search(v, "青")
    assert "text auto budget 16384 8060931" in v.log.read_text()
    v.send("history undo")
    assert "Undone" in v.frame
    for term in ["B", "Bo"]:
        assert "1–8 of 16384" in search(v, term)
    trace = v.log.read_text()
    assert trace.count("text adaptive flat") == 2 and "text auto defer 16384 8060928" in trace
    v.send("press 200,180", "release 200,180", "edit commit 青0", "edit submit")
    assert "Saved" in v.frame
    assert "1–1 of 1" in search(v, "青")
    trace = v.log.read_text()
    assert trace.count("text adaptive chunked") == 1 and "text patch " not in trace


with table("unknown-cache", cache="other") as v:
    for term in ["地", "地圖", "ÉT"]:
        assert "1–8 of 100" in search(v, term)
    assert "text cache " not in v.log.read_text()


# Fail the fourth update after both text edits. A rollback leaves the
# original reader intact and must never expose the tentative postings.
fault = out / "cache-fault.sqlite3"
with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(fault)) as db:
    src.backup(db)
    db.execute("""CREATE TRIGGER inject BEFORE UPDATE OF f1_minutes ON records
                  WHEN NEW.id=894 BEGIN SELECT RAISE(ABORT,'stop'); END""")
with table("text-rollback", session=True, source=fault, cache="1") as v:
    search(v, "Da")
    before = v.rows(3)
    values = "星圖\t12\nOcean\t11"
    v.send("press 500,260", "release 150,180", f"paste {len(values.encode())}\n{values}")
    assert "invalid: SQLite store" in v.frame and v.rows(3) == before
    assert "Nothing to undo" in v.send("history undo")
    search(v, "星圖")
    assert not v.rows(3) and "text cache hit 73" in v.log.read_text()
    assert " · FTS5" in search(v, "Ocean") and not v.rows(3)


for label, cache in [("short-cancel", None), ("text-cancel-build", "1"), ("second-cancel", "second"),
                     ("auto-cancel", "auto")]:
    with table(label, "scan", cache=cache) as v:
        before = v.rows()
        v.send("tab", "edit commit a")
        v.wait("paused scan")
        v.send("edit select", "edit commit 地圖", "edit submit")
        assert v.rows() == before and "1–8 of 100" in v.settle()
        trace = v.log.read_text()
        assert "query discarded 1 SQLite interrupted" in trace and "query applied 1" not in trace
        if cache in ("1", "auto"):
            assert "text cache built 100000 " in trace and "text cache hit" not in trace
        if cache == "second":
            assert "text cache " not in trace
            search(v, "ÉT")
            assert "text cache built 100000 " in v.log.read_text()


# The text probe pauses generation two. Start with FTS5 so the second
# request reaches the cancellation check after building, before publication.
with table("adaptive-cancel-build", "text", cache="adaptive") as v:
    assert " · FTS5" in search(v, "Book 000001")
    before = v.rows()
    v.send("tab", "edit select", "edit commit a", "edit submit")
    v.wait("paused text")
    v.send("clear")
    v.wait("query discarded 2 SQLite interrupted")
    assert v.rows() == before and "text cache " not in v.log.read_text()
    assert "1–8 of 100" in search(v, "地圖")
    assert "1–8 of 100" in search(v, "ÉT")
    trace = v.log.read_text()
    assert trace.count("text adaptive chunked") == trace.count("text cache built 100000 ") == 1
    assert trace.count("text cache hit 100000") == 1


# Two committed titles leave the Bo result. Pause the first scan of the
# patched snapshot, cancel it, and write again before the next search.
with table("adaptive-cancel-merged", "text", cache="adaptive") as v:
    search(v, "Bo")
    for title in ["青竹0", "青竹1"]:
        v.send("press 200,180", "release 200,180", "edit commit " + title, "edit submit")
        assert "Saved" in v.frame
    before = v.rows()
    v.send("tab", "edit select", "edit commit 青", "edit submit")
    v.wait("paused text")
    assert "text blocks patched 2 1" in v.log.read_text()
    v.send("clear")
    v.wait("query discarded 2")
    assert v.rows() == before and "query-pending" not in v.frame
    assert "Undone" in v.send("history undo")
    assert "1–1 of 1" in search(v, "青")
    assert [r[1] for r in v.rows()] == ["青竹0"]
    assert " · FTS5" in search(v, "青竹0")
    assert "Redone" in v.send("history redo")
    assert "1–2 of 2" in search(v, "青竹")
    assert [r[1] for r in v.rows()] == ["青竹0", "青竹1"]
    trace = v.log.read_text()
    assert "query applied 2" not in trace
    assert trace.count("text cache built ") == trace.count("text blocks patched 2 1") == 1
    assert trace.count("text blocks patched 1 1") == 2 and trace.count("text patch applied ") == 3


# An external commit after a successful transfer invalidates even a
# completed reply. The UI must retain the previously displayed page.
with table("adaptive-stale-merged", cache="adaptive") as v:
    search(v, "Bo")
    v.send("press 200,180", "release 200,180", "edit commit 青竹0", "edit submit")
    assert "Saved" in v.frame
    assert "Undone" in v.send("history undo")
    before = v.rows()
    v.send("tab", "edit select", "edit commit 地", "edit submit")
    v.wait("query ready 2")
    with closing(sqlite3.connect(out / "adaptive-stale-merged/table/books.sqlite3")) as writer:
        writer.execute("UPDATE records SET f1_pages=999 WHERE position=0")
        writer.commit()
    assert "SQLite snapshot changed" in v.settle() and v.rows() == before
    trace = v.log.read_text()
    assert "text blocks patched 1 1" in trace and "query applied 2" not in trace


with table("text-cancel-hit", "text", cache="1") as v:
    search(v, "地圖")
    before = v.rows()
    v.send("tab", "edit select", "edit commit a", "edit submit")
    v.wait("paused text")
    v.send("clear")
    v.wait("query discarded 2")
    assert v.rows() == before and "query-pending" not in v.frame
    search(v, "ÉT")
    assert v.rows() == before and "text cache hit 100000" in v.log.read_text()


with table("text-stale", session=True, cache="1") as v:
    search(v, "Sy")
    before = v.rows(3)
    v.send("tab", "edit select", "edit commit Da", "edit submit")
    v.wait("query ready 2")
    with closing(sqlite3.connect(out / "text-stale/table/sessions.sqlite3")) as writer:
        writer.execute("UPDATE records SET f2_subject='External' WHERE position=0")
        writer.commit()
    assert "SQLite snapshot changed" in v.settle() and v.rows(3) == before
    assert "text cache hit 73" in v.log.read_text()


wide = out / "wide-text.sqlite3"
with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(wide)) as db:
    src.backup(db)
    db.execute("UPDATE records SET f0_author=printf('%0500d',id) WHERE position<20000")
    db.commit()
with table("text-limit", source=wide, cache="1") as v:
    for term in ["地", "地圖"]:
        assert "1–8 of 80" in search(v, term)
        assert v.rows()[0][1] == "Book 021000"
    trace = v.log.read_text()
    assert trace.count("text cache limit 8388608") == 1
    assert "text cache built" not in trace and "text cache hit" not in trace


# Exercise the query worker with signed values outside the editor's range.
# Direct writes invalidate index readiness even for numeric-only changes.
signed = out / "signed.sqlite3"
values = [-(2**63), -1, 0, 1, 2**63 - 1]
with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(signed)) as db:
    src.backup(db)
    db.executemany("UPDATE records SET f1_minutes=? WHERE position=?",
                   [(value, i) for i, value in enumerate(values)])
    db.commit()
    signed_rows = db.execute("SELECT f2_subject,f1_minutes,id FROM records ORDER BY position").fetchall()

# Short searches must decode signed values for display without treating
# numeric fields as part of the searchable text.
with table("short-signed", session=True, source=signed) as v:
    search(v, "Da")
    assert v.rows(3) == [tuple(map(str, r)) for r in signed_rows[:6]]
    assert "page 0 73 18 0" in v.log.read_text()
    search(v, "-1")
    assert not v.rows(3) and "page 0 0 0 0" in v.log.read_text()

with table("signed", session=True, source=signed) as v:
    for literal, indices in [("=-9223372036854775808", [0]), ("< 0", [0, 1]), ("<=-1", [0, 1]),
                             ("0", [2]), (">=9223372036854775807", [4]), ("> 97", [4]),
                             ("!= -1", [0, 2, 3, 4, 5, 6])]:
        v.send(*rule(500, literal))
        v.settle()
        assert v.rows(3) == [tuple(map(str, signed_rows[i])) for i in indices], literal
    before = v.rows(3)
    for bad in ["9223372036854775808", "<-9223372036854775809", "0 OR 1=1"]:
        assert "Use an integer" in v.send(*rule(500, bad))
        assert "query-pending" not in v.frame and v.rows(3) == before
        v.send("clear")
    v.send(*rule(700, ">=880"), *rule(500, "<0"))
    v.settle()
    assert v.rows(3) == [tuple(map(str, r)) for r in signed_rows[:2]]


# A malformed offscreen text value used to fail the streaming count, even
# when the numeric rule excluded that row. It must still veto publication.
broken = out / "bad-field.sqlite3"
with closing(sqlite3.connect(study.as_uri() + "?mode=ro", uri=True)) as src, closing(sqlite3.connect(broken)) as db:
    src.backup(db)
    db.execute("UPDATE records SET f2_subject=char(10) WHERE position=72")
    assert not db.execute("SELECT 1 FROM rsh_fts_ready WHERE source='records'").fetchone()
    db.commit()
for label, cache in [("short-malformed", None), ("text-malformed", "1"), ("second-malformed", "second")]:
    with table(label, session=True, source=broken, cache=cache) as v:
        before = v.rows(3)
        # Fail even after filling a block or when no row would match.
        for term in ["Da", "書架"]:
            assert "invalid: SQLite store" in search(v, term) and v.rows(3) == before
        assert "text cache built" not in v.log.read_text()

with table("malformed", session=True, source=broken) as v:
    before = v.rows(3)
    v.send(*rule(500, "<30"))
    assert "invalid: SQLite store" in v.settle() and v.rows(3) == before
    assert "Clear (" not in v.frame
    # A full first block cannot hide a later decoding error.
    v.send("tab", "edit commit Day", "edit submit")
    assert "invalid: SQLite store" in v.settle() and v.rows(3) == before
    # Direct updates clear FTS readiness. A literal scan must still
    # encounter the bad row. A clean, unfiltered first page can recover.
    v.send("tab", "edit commit Systems 01", "edit submit", *rule(500, "<30"))
    assert "invalid: SQLite store" in v.settle() and v.rows(3) == before
    v.send(*header(500))
    assert "▲" in v.settle() and v.rows(3) == before


with table("cancel-validation", "scan") as v:
    v.send(*rule(730, ">=10"))
    v.wait("paused scan")
    v.send(*rule(730, ">=95"))
    v.settle()
    assert "query discarded 1 SQLite interrupted" in v.log.read_text()
    assert "1–8 of 5000" in v.frame and v.rows()[0][1] == "Book 000095"


with table("unicode-numbers") as v:
    v.send("tab", "edit commit Book 0", "edit submit", *header(730), *header(200, "-shift"),
           *rule(730, "=0"), *rule(560, 'ÉTÉ 地圖 "or" 100%_'))
    v.settle()
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        matches = db.execute("""SELECT id,f2_title,f0_author,f1_pages FROM records
            WHERE f2_title LIKE 'Book 0%' AND f1_pages=0 AND f0_author=?
            ORDER BY f1_pages,f2_title,position""", ('Été 地圖 "OR" 100%_',)).fetchall()
    assert len(matches) == 99 and " · FTS5" in v.frame
    moved(v, "end", matches, 91)
    moved(v, "pageup", matches, 83)
    moved(v, "home", matches, 0)


with table("keyset-ties") as v:
    # Repeated pages and author names leave thousands of equal keys.
    # The physical order, ID order and source position are all different.
    v.send(*header(730), *header(730), *header(560, "-shift"), *rule(730, ">=95"), *rule(560, "Ada"))
    v.settle()
    with closing(sqlite3.connect(books.as_uri() + "?mode=ro", uri=True)) as db:
        tied = db.execute("""SELECT id,f2_title,f0_author,f1_pages FROM records
            WHERE f1_pages>=95 AND f0_author='Ada' ORDER BY f1_pages DESC,f0_author,position""").fetchall()
    assert len(tied) == 5000
    for first in [8, 16, 24]:
        moved(v, "pagedown", tied, first)
    moved(v, "end", tied, 4992)
    for first in [4984, 4976, 4968]:
        moved(v, "pageup", tied, first)
    # Jump outside either block, with no cached boundary. Skip matches
    # from the known last ID before reversing back into display order.
    moved(v, "wheel 196,180 -3840", tied, 4888)
    assert v.log.read_text().count("prefetch used ") >= 2

for term in ["Da", "Day"]:
    with table("keyset-" + term, session=True) as v:
        # Both queries match a hidden field. Only the longer one uses FTS5.
        v.send("tab", "edit commit " + term, "edit submit", *header(700))
        v.settle()
        ordered = sorted(records, key=lambda row: row[2])
        moved(v, "end", ordered, 67)
        assert (" · FTS5" in v.frame) == (term == "Day")
        for first in [61, 55, 49]:
            moved(v, "pageup", ordered, first)
        moved(v, "home", ordered, 0)
        moved(v, "wheel 196,180 1968", ordered, 41)

# The first few candidates fail the numeric rule. Later matches have
# uneven gaps. Use the same rows with and without trigram lookup and a
# longer rejected prefix that exceeds the bounded sort budget.
for term, minimum in [("Day", 27), ("Da", 27), ("Day", 40)]:
    with table(f"gaps-{term}-{minimum}", session=True) as v:
        v.send("tab", "edit commit " + term, "edit submit", *header(500),
               *rule(500, f">={minimum}"), *rule(200, "Y"))
        v.settle()
        expected = [row for row in records if row[1] >= minimum and "y" in row[0].lower()]
        assert len(expected) > 36 and (" · FTS5" in v.frame) == (term == "Day")
        last = len(expected) - 6
        moved(v, "end", expected, last)
        moved(v, "wheel 196,180 -912", expected, last - 19)
        moved(v, "home", expected, 0)
        moved(v, "wheel 196,180 912", expected, 19)
        moved(v, "end", expected, last)
        moved(v, "home", expected, 0)


for label, order in [("keyset-edits", []), ("sorted-edits", header(500))]:
    with table(label, session=True) as v:
        v.send(*order, *rule(500, "<=90"))
        v.settle()
        v.send("nav down")
        moved(v, "end", records[:66], 60)
        v.send("nav right", "activate", "edit commit 123", "edit submit")
        for action, total in [(None, 65), ("history undo", 66), ("history redo", 65)]:
            if action:
                v.send(action)
            moved(v, "home", records[:total], 0)
            moved(v, "end", records[:total], total - 6)


with table("page-selection", session=True) as v:
    v.send("nav down", "end", "extend pageup", "extend pageup", "extend left", "extend right")
    v.settle()
    assert v.copy() == "".join(f"{s}\t{m}\n" for s, m, _ in records[-13:])
    v.send("extend home", "extend down", "clear")
    assert "query-pending" not in v.frame and "13 × 2 selected" in v.frame
    v.send("select-all")
    if "query-pending" in v.frame:
        v.settle()
    assert v.copy() == "".join(f"{s}\t{m}\t{i}\n" for s, m, i in records)

with table("mixed-navigation", session=True) as v:
    v.send("nav down", "end", "nav up", "wheel 196,180 -48")
    v.settle()
    assert v.copy() == records[-2][0] + "\n"
    v.send("home", "nav down", "extend right", "wheel 196,180 48")
    v.settle()
    assert v.copy() == f"{records[1][0]}\t{records[1][1]}\n"

with table("prefetch-write", "reply", True) as v:
    v.send("pagedown")
    v.wait("paused reply")
    v.send("nav down", "nav right", "paste 3\n999")
    assert v.rows(3)[0][1] == "999" and "query-pending" not in v.frame
    v.wait("query discarded 1")
    v.send("history undo")
    assert v.rows(3)[0][1] == "31"
    v.send("history redo")
    assert v.rows(3)[0][1] == "999"
    v.send("end")
    v.settle()
    v.send("home")
    v.settle()
    v.send("pagedown")
    assert v.rows(3)[0][1] == "999"

with table("write-during-read", "scan", session=True, sorted_minutes=True) as v:
    v.send("pagedown")
    v.wait("paused scan")
    v.send("nav down", "activate", "edit commit Changed", "edit submit")
    assert "Saved" in v.frame and v.rows(3)[0][0] == "Changed"
    v.wait("query discarded 1 SQLite interrupted")
    v.send("history undo")
    assert v.rows(3)[0][0] == "Systems 07"

with table("promote-active", "reply") as v:
    v.send("pagedown")
    v.wait("paused reply")
    v.send("pagedown", "pagedown", "poll")
    assert "Loading…" in v.frame and v.rows()[0][1] == "Book 000017"
    assert "prefetch used 1 24" in v.log.read_text()
    assert "query-pending" not in v.send("pageup")
    v.wait("query discarded 1")
    assert v.rows()[0][1] == "Book 000017"

with table("page-locked", session=True) as v:
    before = v.rows(3)
    with closing(sqlite3.connect(out / "page-locked/table/sessions.sqlite3")) as writer:
        writer.execute("BEGIN EXCLUSIVE")
        v.send("end")
        assert "SQLite busy" in v.settle() and v.rows(3) == before
        writer.rollback()
    v.send("end")
    assert "68–73 of 73" in v.settle() and v.rows(3) != before

with table("page-stale", session=True) as v:
    before = v.rows(3)
    v.send("end")
    v.wait("query ready 1")
    with closing(sqlite3.connect(out / "page-stale/table/sessions.sqlite3")) as writer:
        writer.execute("CREATE TABLE other_commit (id INTEGER)")
        writer.commit()
    assert "SQLite snapshot changed" in v.settle() and v.rows(3) == before
    assert "SQLite snapshot changed" in v.send("pagedown") and v.rows(3) == before

with table("close-prefetch", "reply") as v:
    assert "query-pending" not in v.send("pagedown")
    v.wait("paused reply")
assert "query discarded 1 completed" in v.log.read_text()

with table("close-active", "scan") as v:
    v.send(*header(730))
    v.wait("paused scan")
assert "query discarded 1 SQLite interrupted" in v.log.read_text()
assert [sha256(p.read_bytes()).digest() for p in (books, study)] == original
