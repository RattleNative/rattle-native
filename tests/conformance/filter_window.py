"""Drive overlap deterministically on the same private Wayland seat as the pixel tests."""
from hashlib import sha256
import os
import sqlite3
import subprocess
import time


def exercise(fixtures, run, command, wait_for, capture):
    source = fixtures / "viewer/table/books.sqlite3"
    bundle = fixtures / "paged.rshb"
    version = (fixtures / "index-format.txt").read_text().strip()
    original = sha256(source.read_bytes()).digest()

    # The Rust loader validates the store in a transaction. Collect the
    # oracle before pausing SQLite with an active cursor on the same file.
    oracle = {}
    for actions in [(), ("query=Book",), ("query=Book 000001",), ("select=7", "query=Book 0000"),
                    ("query=Book", "select=7"), ("query=Book", "select=7", "query=Book 000001")]:
        expected = subprocess.check_output([fixtures / "reference", fixtures / "viewer",
                                            "--selection", *actions], input=bundle.read_text(),
                                           text=True, timeout=15)
        oracle[actions] = "P\t" + expected.rsplit("P\t", 1)[1]

    def scenario(name, gate):
        dest = run / name
        dest.mkdir()
        log = dest / "events.log"
        db = source
        if name in ("failure", "version"):
            db = dest / "copy.sqlite3"
            with sqlite3.connect(source) as src, sqlite3.connect(db) as copy:
                src.backup(copy)
            src.close()
            copy.close()
        image = run / "probe/desktop" if gate else run / "desktop"
        ime = subprocess.Popen([run / "ime", run], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        assert ime.stdout.readline() == "ready\n"
        env = dict(os.environ, PAGED_PROBE="queued" if name == "submit" else gate)
        if name == "version":
            env["PAGED_RELEASE_ON_INPUT"] = "1"
        with log.open("wb") as output:
            app = subprocess.Popen([image, bundle, db, version], stdout=output, stderr=subprocess.STDOUT,
                                   stdin=subprocess.PIPE, env=env)

        def wait(marker, offset=0):
            return wait_for(app, log, marker, offset)

        def edit(*texts):
            ime.stdin.write("".join(f"c{text}\n" for text in texts))
            ime.stdin.flush()

        def picture(label):
            return capture(dest / f"{label}.png")

        def check(*actions):
            trace = log.read_text().splitlines()
            start = max(i for i, line in enumerate(trace) if line.startswith("P\t"))
            actual = "".join(line + "\n" for line in trace[start:] if line.startswith(("P\t", "R\t", "S\t")))
            assert actual == oracle[actions], (name, actual)

        try:
            wait("ready")
            time.sleep(.15)
            command(run / "click", "150", "70")
            wait("search focus")
            baseline = picture("before")
            if gate:
                edit("Book 0000" if gate == "reply" else "B")
                wait("paused " + gate)
                pending = picture("pending")
                # Only the 72-pixel search band is allowed to change.
                assert pending != baseline
                assert pending[:64 * 840 * 3] == baseline[:64 * 840 * 3]
                assert pending[136 * 840 * 3:] == baseline[136 * 840 * 3:]
                check()
            offset = len(log.read_text().splitlines())
            if name == "supersede":
                edit("o", "o", "k")
                wait("filter applied 4")
                wait("frame ", offset)
                check("query=Book")
                assert "filter start 2" not in log.read_text() and "filter start 3" not in log.read_text()
            elif name == "late":
                edit("01")
                wait("filter applied 2")
                wait("frame ", offset)
                check("query=Book 000001")
            elif name == "selection":
                command(run / "click", "180", "364")
                wait("filter applied 2")
                wait("frame ", offset)
                check("select=7", "query=Book 0000")
            elif name == "submit":
                # The first scan stays paused until Escape. Exercise real
                # Enter on its queued replacement, including IME preedit.
                edit("ook")
                wait("draft 2 4 0")
                draft = picture("draft")
                offset = len(log.read_text().splitlines())
                ime.stdin.write("pni\n")
                ime.stdin.flush()
                wait("present 0 64 840 72", offset)
                composing = picture("composing")
                assert composing != draft
                command("wtype", "-s", "50", "-k", "Return", "-s", "50")
                assert "filter expedited" not in log.read_text()
                assert composing == picture("still-composing")
                offset = len(log.read_text().splitlines())
                ime.stdin.write("p\n")
                ime.stdin.flush()
                wait("present 0 64 840 72", offset)
                assert draft == picture("confirmed-draft")
                command("wtype", "-s", "50", "-k", "Return", "-k", "Return", "-s", "50")
                wait("filter expedited 2")
                command("wtype", "-s", "50", "-k", "Escape", "-s", "50")
                wait("filter cancelled 3")
                assert log.read_text().splitlines().count("filter expedited 2") == 1
                assert baseline == picture("cancelled")
            elif name == "cancel":
                command("wtype", "-s", "50", "-k", "Escape", "-s", "50")
                wait("filter cancelled 2")
                wait("frame ", offset)
                check()
                assert baseline == picture("cancelled")
            elif name == "version":
                # A complete, current-generation result must still be rejected
                # if the database changes between worker read and UI install.
                with sqlite3.connect(db) as writer:
                    writer.execute("UPDATE records SET f2_title='External' WHERE position=0")
                writer.close()
                app.stdin.write(b"r")
                app.stdin.flush()
                wait("filter failed 1 invalid: SQLite snapshot changed")
                wait("frame ", offset)
                check()
                assert baseline[136 * 840 * 3:] == picture("unchanged")[136 * 840 * 3:]
            elif name == "failure":
                # A real SQLite read error, with the same connection retried
                # after releasing a lock on an isolated copy of the fixture.
                edit("Book")
                wait("filter applied 1")
                wait("frame ", offset)
                command(run / "click", "180", "364")
                wait("frame 0 190059 ")
                command(run / "click", "150", "70")
                wait("search focus", offset)
                committed = picture("committed")
                writer = sqlite3.connect(db)
                try:
                    writer.execute("BEGIN EXCLUSIVE")
                    offset = len(log.read_text().splitlines())
                    edit("X")
                    wait("filter failed 2")
                    wait("frame ", offset)
                    failed = picture("failed")
                    assert failed[136 * 840 * 3:] == committed[136 * 840 * 3:]
                    check("query=Book", "select=7")
                finally:
                    writer.rollback()
                    writer.close()
                offset = len(log.read_text().splitlines())
                edit(" 000001")
                wait("filter applied 3")
                wait("frame ", offset)
                check("query=Book", "select=7", "query=Book 000001")
            if name != "close":
                picture("after")
            command("swaymsg", "-q", f"[pid={app.pid}] kill")
            assert app.wait(timeout=5) == 0
            lines = log.read_text().splitlines()
            assert lines.index("filter joined") < lines.index("exit 0")
            if gate and name != "version":
                reason = "SQLite interrupted" if gate == "scan" else "completed"
                discarded = lines.index("filter discarded 1 " + reason)
                assert lines.index("released " + gate) < discarded < lines.index("filter joined")
                assert "filter applied 1" not in lines
                assert not any(line.startswith("filter failed") for line in lines)
            if name == "close":
                assert not any(line.startswith("filter applied") for line in lines)
            print(f"PASS asynchronous filter {name}")
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=5)
            app.stdin.close()
            ime.stdin.close()
            ime.wait(timeout=5)

    for name, gate in [("supersede", "scan"), ("late", "reply"), ("selection", "reply"),
                       ("cancel", "scan"), ("submit", "scan"), ("failure", ""), ("version", "reply"), ("close", "scan")]:
        scenario(name, gate)
    assert sha256(source.read_bytes()).digest() == original
