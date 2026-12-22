"""Exercise cell input and save through the private SDL window and compare with Rust."""
from contextlib import closing
from hashlib import sha256
import sqlite3
import subprocess
import time


def exercise(fixtures, run, command, wait_for, capture, full):
    dest = run / ("cells-full" if full else "cells-partial")
    dest.mkdir()
    bundle = fixtures / "editable.rshb"
    store = fixtures / "viewer"
    source = store / "table/books.sqlite3"
    original = sha256(source.read_bytes()).digest()
    version = (fixtures / "index-format.txt").read_text().strip()
    target = dest / "copy"
    database = target / "table/books.sqlite3"
    log = dest / "events.log"
    argv = [run / "desktop", bundle, source, version, "--edit-copy", target] + (["--full"] if full else [])
    actions, frames, shots = [], [], []

    def snapshot(name, action=None):
        path = dest / f"{len(shots):02}-{name}.png"
        shots.append(sha256(capture(path)).hexdigest())
        lines = log.read_text().splitlines()
        first = max(i for i, line in enumerate(lines) if line.startswith("P\t"))
        frame = "".join(line + "\n" for line in lines[first:] if line.startswith(("P\t", "R\t", "S\t")))
        if action is not None:
            actions.append(action)
            frames.append(frame)
        elif not frames:
            frames.append(frame)
        else:
            assert frames[-1] == frame, (name, frame)

    def step(name, cmd, marker, action=None):
        offset = len(log.read_text().splitlines())
        if isinstance(cmd, str):
            ime.stdin.write(cmd + "\n")
            ime.stdin.flush()
        else:
            command(*cmd)
        wait_for(app, log, marker, offset)
        snapshot(name, action)
        dirty = [line for line in log.read_text().splitlines()[offset:] if line.startswith("present ")]
        if full:
            assert all(line == "present 0 0 840 600" for line in dirty)
        elif name in ("rectangle", "undo", "redo", "redo-y", "restore"):
            assert set(dirty) == {"present 0 176 840 46", "present 0 222 840 46", "present 0 544 840 56"}, dirty
        elif name in ("busy-undo", "invalid-batch"):
            assert dirty == ["present 0 544 840 56"], dirty
        elif name in ("blank", "invalid-title", "title", "locked", "save", "invalid-pages", "pages"):
            assert dirty and set(dirty) <= {"present 0 176 840 46", "present 0 544 840 56"}, (name, dirty)

    def ctrl(key, shift=False):
        mods = ["-M", "shift"] if shift else []
        release = ["-m", "shift"] if shift else []
        return ["wtype", "-s", "60", "-M", "ctrl", *mods, "-k", key, *release, "-m", "ctrl", "-s", "50"]

    # paged_window.py checks the private Wayland socket before running this.
    def paste(name, text, marker):
        owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", text])
        try:
            for _ in range(50):
                time.sleep(.02)
                assert owner.poll() is None
                result = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
                if result.returncode == 0 and result.stdout.decode() == text:
                    break
            else:
                raise AssertionError("Clipboard not ready")
            step(name, ctrl("v"), marker, "paste=23760:" + text)
        finally:
            owner.terminate()
            owner.wait(timeout=3)

    enter = ["wtype", "-s", "60", "-k", "Return", "-s", "50"]
    escape = ["wtype", "-s", "60", "-k", "Escape", "-s", "50"]
    replace = ["wtype", "-s", "60", "-M", "ctrl", "-k", "a", "-m", "ctrl", "-s", "50"]
    title = [run / "click", "200", "140"]
    search = [run / "click", "150", "70"]
    ime = subprocess.Popen([run / "ime", run], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    assert ime.stdout.readline() == "ready\n"
    with log.open("wb") as output:
        app = subprocess.Popen(argv, stdout=output, stderr=subprocess.STDOUT)
    try:
        wait_for(app, log, "ready")
        time.sleep(.15)
        snapshot("initial")
        step("select", title, "frame 0 23760", "select=0")
        step("empty-undo", ctrl("z"), "batch Nothing to undo", "undo")
        paste("rectangle", "城市地圖一\t421\n城市地圖二\t5000\n", "batch Pasted")
        assert "R\t47517\t城市地圖二\tAda\t5000" in frames[-1]
        with closing(sqlite3.connect(database)) as reader:
            reader.execute("BEGIN")
            reader.execute("SELECT id FROM records LIMIT 1").fetchone()
            step("busy-undo", ctrl("z"), "batch rejected SQLite busy")
            reader.rollback()
        step("undo", ctrl("z"), "batch Undone", "undo")
        paste("invalid-batch", "First\t2\nSecond\t5001", "batch invalid 47517 pages")
        assert frames[-1] == frames[-2]
        step("redo", ctrl("z", True), "batch Redone", "redo")
        step("undo-again", ctrl("z"), "batch Undone", "undo")
        step("redo-y", ctrl("y"), "batch Redone", "redo")
        step("restore", ctrl("z"), "batch Undone", "undo")
        step("open", enter, "cell open 23760 title")
        step("blank", "c   ", "cell draft 3 0")
        step("invalid-title", enter, "cell rejected this field requires nonblank text")
        step("replace", replace, "cell draft 3 0")
        step("preedit", "p臺北", "cell draft 3 6")
        step("title", "c臺北圖書館 2026", "cell draft 20 0")
        with closing(sqlite3.connect(database)) as reader:
            reader.execute("BEGIN")
            reader.execute("SELECT id FROM records LIMIT 1").fetchone()
            step("locked", enter, "cell rejected SQLite busy")
            assert reader.execute("SELECT f2_title FROM records WHERE id=23760").fetchone() == ("Book 000001",)
            reader.rollback()
        step("save", enter, "cell saved 23760 title 1", "edit=23760:title:臺北圖書館 2026")
        step("search", search, "search focus")
        step("found", "c臺北圖", "filter applied", "query=臺北圖")
        step("number", [run / "click", "530", "140"], "frame 0 23760", "select=0")
        step("open-number", enter, "cell open 23760 pages")
        step("overflow", "c5001", "cell draft 4 0")
        step("invalid-pages", enter, "cell rejected value exceeds the column maximum")
        step("replace", replace, "cell draft 4 0")
        step("pages", "c421", "cell draft 3 0")
        step("save-pages", enter, "cell saved 23760 pages 1", "edit=23760:pages:421")
        step("title-select", title, "frame 0 23760", "select=0")
        step("open-title", enter, "cell open 23760 title")
        step("rename", "c其他藏書", "cell draft 12 0")
        step("hidden", enter, "cell saved 23760 title 1", "edit=23760:title:其他藏書")
        assert frames[-1] == "P\t0\t0\t1\nS\t23760\t臺北圖\n"
        step("undo-filtered", ctrl("z"), "batch Undone", "undo")
        assert "R\t23760\t臺北圖書館 2026\tAda\t421" in frames[-1]
        step("redo-filtered", ctrl("y"), "batch Redone", "redo")
        assert frames[-1] == frames[-3]
        step("search", search, "search focus")
        step("clear", escape, "filter applied", "query=")
        step("reveal", "c其他藏", "filter applied", "query=其他藏")
        step("select-again", title, "frame 0 23760", "select=0")
        step("start-cancel", enter, "cell open 23760 title")
        step("unsaved", "cCancelled", "cell draft 9 0")
        step("cancel", escape, "cell cancelled")
        assert shots[-1] == shots[-4]
        step("start-close", enter, "cell open 23760 title")
        step("unsaved-close", "cDiscard", "cell draft 7 0")
        command("swaymsg", "-q", f"[pid={app.pid}] kill")
        assert app.wait(timeout=5) == 0
    finally:
        if app.poll() is None:
            app.terminate()
            app.wait(timeout=5)
        ime.stdin.close()
        ime.wait(timeout=5)

    rust = subprocess.check_output([fixtures / "reference", store, "--edit-copy", dest / "rust",
                                    "--selection", *actions], text=True, input=bundle.read_text(), timeout=30)
    expected = "".join(line for line in rust.splitlines(keepends=True) if not line.startswith("E\t"))
    (dest / "expected.txt").write_text(expected)
    (dest / "actual.txt").write_text("".join(frames))
    (dest / "pixels.txt").write_text("\n".join(shots))
    assert "".join(frames) == expected, dest
    assert sha256(source.read_bytes()).digest() == original
    with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as reader:
        assert reader.execute("SELECT f2_title,f1_pages FROM records WHERE id=23760").fetchone() == ("其他藏書", 421)
        assert reader.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH '其他藏'").fetchall() == [(23760,)]
        assert not reader.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH '臺北圖'").fetchall()
    print(f"PASS {dest.name}  {len(frames)} Rust/Rattle frames  paste, undo, redo, failed commit, retry, filter, cancel and close")
    return shots
