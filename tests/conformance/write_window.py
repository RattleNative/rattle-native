"""Run queued writes on the private Wayland display and synthetic Book copies."""
from contextlib import closing
from hashlib import sha256
import os
import sqlite3
import subprocess
import time


def exercise(fixtures, run, command, wait_for, capture):
    source = fixtures / "viewer/table/books.sqlite3"
    version = (fixtures / "index-format.txt").read_text().strip()
    bundle = fixtures / "editable.rshb"
    original = sha256(source.read_bytes()).digest()
    payload = "城市地圖一\t421\n城市地圖二\t5000"
    first = "paste=23760:" + payload

    # Queueing is restricted to a fresh copy with an editable bundle.
    for spec in (fixtures / "paged.rshb", bundle):
        for option in ("--async-writes", "--poll-writes"):
            rejected = subprocess.run([run / "desktop", spec, source, version, option],
                                      capture_output=True, timeout=5)
            assert rejected.returncode == 2 and not rejected.stdout

    def inspect(path, changed):
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
            assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
            expected = [("城市地圖一", 421), ("城市地圖二", 5000)] if changed else [
                ("Book 000001", 1), ("Book 000002", 2)]
            assert db.execute("SELECT f2_title,f1_pages FROM records ORDER BY position LIMIT 2").fetchall() == expected
            for query, ids in [("城市地圖", [23760, 47517] if changed else []),
                               ("book 000001", [] if changed else [23760])]:
                result = db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ? ORDER BY rowid",
                                    ['"' + query + '"'])
                assert [row[0] for row in result] == ids

    def scenario(name, journal=None):
        label = name if journal in (None, "delete") else f"{name}-{journal}"
        dest = run / ("write-" + label)
        dest.mkdir()
        log = dest / "events.log"
        db = dest / "copy/table/books.sqlite3"
        gated = name != "cell"
        image = run / ("probe/desktop" if gated else "desktop")
        env = dict(os.environ, PAGED_PROBE="commit", PAGED_RELEASE_ON_INPUT="1")
        env.pop("PAGED_TEST_JOURNAL", None)
        if journal:
            env["PAGED_TEST_JOURNAL"] = journal
        env["PAGED_WAKE_FAULT"] = name if name in ("lost", "duplicate") else ""
        option = "--poll-writes" if name == "poll" else "--async-writes"
        ime = subprocess.Popen([run / "ime", run], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        assert ime.stdout.readline() == "ready\n"
        with log.open("wb") as output:
            app = subprocess.Popen([image, bundle, source, version, "--edit-copy", dest / "copy", option],
                                   stdout=output, stderr=subprocess.STDOUT, stdin=subprocess.PIPE, env=env)

        def wait(marker, offset=0):
            return wait_for(app, log, marker, offset)

        def key(symbol, ctrl=False):
            if ctrl:
                command("wtype", "-s", "40", "-M", "ctrl", "-k", symbol, "-m", "ctrl", "-s", "40")
            else:
                command("wtype", "-s", "40", "-k", symbol, "-s", "40")

        def paste(text):
            owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", text])
            try:
                for _ in range(80):
                    time.sleep(.02)
                    assert owner.poll() is None
                    clip = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
                    if clip.returncode == 0 and clip.stdout.decode() == text:
                        break
                else:
                    raise AssertionError("Clipboard not ready")
                key("v", True)
            finally:
                owner.terminate()
                owner.wait(timeout=3)

        def close():
            command("swaymsg", "-q", f"[pid={app.pid}] kill")

        def release():
            app.stdin.write(b"r")
            app.stdin.flush()
            wait("released commit")

        def commit(text):
            ime.stdin.write("c" + text + "\n")
            ime.stdin.flush()

        def oracle(actions):
            trace = log.read_text().splitlines()
            actual = []
            for i, line in enumerate(trace):
                if line.startswith("write done "):
                    end = next(j for j in range(i + 1, len(trace)) if trace[j].startswith("frame "))
                    actual.extend(trace[i + 1:end])
            expected = subprocess.check_output([fixtures / "reference", fixtures / "viewer", "--edit-copy",
                                                dest / "rust", "--selection", *actions],
                                               text=True, input=bundle.read_text(), timeout=30)
            frames = expected.split("P\t")[2:]
            assert len(frames) == len(actions)
            wanted = []
            for action, frame in zip(actions, frames):
                if action.startswith(("query=", "select=")):
                    continue
                wanted.extend(("P\t" + frame.split("E\t")[0]).splitlines())
            (dest / "actual.txt").write_text("\n".join(actual))
            (dest / "expected.txt").write_text("\n".join(wanted))
            assert actual == wanted, dest

        try:
            wait("ready")
            time.sleep(.18)
            if name in ("cell", "filtered"):
                command(run / "click", "150", "70")
                wait("search focus")
                commit("Book 00000")
                wait("filter applied")
            command(run / "click", "200", "140")
            wait("frame 0 23760")
            if name == "cell":
                # No interposition in this image. A rejected cell stays editable
                # after acknowledgement. The worker must reopen its search reader.
                key("Return")
                wait("cell open")
                commit("  ")
                wait("cell draft 2 0")
                key("Return")
                wait("write failed cell this field requires nonblank text")
                capture(dest / "validation.png")
                key("Escape")
                wait("write acknowledged")
                key("a", True)
                commit("城市地圖一")
                wait("cell draft 15 0")
                key("Return")
                wait("write done cell 1")
                wait("P\t8\t0\t1")
                key("z", True)
                wait("write done undo 1")
                key("y", True)
                wait("write done redo 1")
                command(run / "click", "150", "70")
                offset = len(log.read_text().splitlines())
                key("Escape")
                wait("filter applied", offset)
                offset = len(log.read_text().splitlines())
                commit("城市地圖")
                wait("filter applied", offset)
                wait("R\t23760\t城市地圖一\tAda\t1", offset)
                capture(dest / "found.png")
                close()
                assert app.wait(timeout=10) == 0
                oracle(["query=Book 00000", "edit=23760:title:城市地圖一", "undo", "redo"])
                assert "paused commit" not in log.read_text()
                print("PASS asynchronous cell correction, hidden-row replay and fresh search", flush=True)
                return
            before = capture(dest / "before.png")
            paste("Book 000001\t88\nHidden\t99" if name == "filtered" else payload)
            wait("paused commit")
            pending = capture(dest / "saving.png")
            assert pending != before and pending[:544 * 840 * 3] == before[:544 * 840 * 3]
            inspect(db, False)
            if name == "filtered":
                # The second visible row will change identity before this paste
                # runs. Its saved ID must fail instead of editing the next row.
                paste("Draft A\t33\nDraft B\t34")
                wait("write queued paste 2")
                key("z", True)
                wait("write queued undo 3")
                release()
                wait("write failed paste table row outside the loaded page canceled 1")
                capture(dest / "stale.png")
                with closing(sqlite3.connect(db)) as reader:
                    assert reader.execute("SELECT f2_title,f1_pages FROM records ORDER BY position LIMIT 3").fetchall() == [
                        ("Book 000001", 88), ("Hidden", 99), ("Book 000003", 3)]
                key("Escape")
                wait("write acknowledged")
                key("z", True)
                wait("write done undo 1")
                close()
                assert app.wait(timeout=10) == 0
                inspect(db, False)
                oracle(["query=Book 00000", "paste=23760:Book 000001\t88\nHidden\t99", "undo"])
                print("PASS queued paste rejected a displaced row and canceled its tail", flush=True)
                return
            if name == "fifo":
                # Both clipboard owners exit before SQLite can save either paste.
                second = "New Books A\t61\nNew Books B\t62"
                paste(second)
                wait("write queued paste 2")
                key("z", True)
                wait("write queued undo 3")
                # Navigation must use the newly committed rows.
                key("Down")
                release()
                wait("write drained")
                wait("frame 0 47517")
                capture(dest / "navigated.png")
                close()
                assert app.wait(timeout=10) == 0
                inspect(db, True)
                oracle([first, "paste=23760:" + second, "undo"])
                print("PASS queued clipboard snapshot, undo and deferred navigation", flush=True)
                return
            count = {"full": 7, "lost": 0}.get(name, 2)
            for i in range(count):
                key("z" if i % 2 == 0 else "y", True)
                wait(f"write queued {'undo' if i % 2 == 0 else 'redo'} {i + 2}")
            if name == "full":
                key("y", True)
                wait("write full")
                capture(dest / "full.png")
            close()
            wait(f"write closing {count + 1}")
            capture(dest / "closing.png")
            assert app.poll() is None and "write done" not in log.read_text()
            if name == "retry":
                with closing(sqlite3.connect(db)) as reader:
                    reader.execute("BEGIN")
                    reader.execute("SELECT id FROM records LIMIT 1").fetchone()
                    release()
                    wait("write failed paste SQLite busy canceled 2")
                    assert app.poll() is None
                    reader.rollback()
                inspect(db, False)
                capture(dest / "failed.png")
                key("s", True)
                wait("write drained")
                close()
                actions = [first]
            else:
                release()
                actions = [first] + ["undo" if i % 2 == 0 else "redo" for i in range(count)]
            assert app.wait(timeout=10) == 0
            lines = log.read_text().splitlines()
            assert lines.index("write drained") < lines.index("writer joined") < lines.index("filter joined") < lines.index("exit 0")
            inspect(db, name != "full")
            if name == "lost":
                assert "writer wakeups 0 missed 1" in lines
                assert "writer safety timeout" in lines[lines.index("released commit"):]
            else:
                notifications = 0 if name == "poll" else len(actions) + int(name == "retry")
                assert f"writer wakeups {notifications} missed 0" in lines
            oracle(actions)
            print(f"PASS asynchronous writes {label}  {len(actions)} Rust/Rattle commits", flush=True)
            if journal:
                settings = [line.split() for line in lines if line.startswith("journal ")]
                assert len(settings) == 1 and settings[0][:3] == ["journal", journal, "synchronous"]
                return int(settings[0][3])
        finally:
            if app.poll() is None:
                app.kill()
                app.wait(timeout=5)
            app.stdin.close()
            ime.stdin.close()
            ime.wait(timeout=5)

    for name in ("cell", "filtered", "fifo", "close", "retry", "full", "lost", "duplicate", "poll"):
        if name == "retry":
            settings = [scenario(name, mode) for mode in ("delete", "truncate", "persist")]
            assert len(set(settings)) == 1 and settings[0] >= 2
        else:
            scenario(name)
    assert sha256(source.read_bytes()).digest() == original
