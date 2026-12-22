"""Exercise a private Sway display with the read-only Book viewer."""
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import sys
import time

fixtures, run = map(Path, sys.argv[1:])
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run
assert Path(os.environ["SWAYSOCK"]).parent == run
assert (run / os.environ["WAYLAND_DISPLAY"]).is_socket()
bundle = fixtures / "paged.rshb"
store = fixtures / "viewer"
db = store / "table/books.sqlite3"
version = (fixtures / "index-format.txt").read_text().strip()
before = sha256(db.read_bytes()).digest()
symbols = (run / "symbols.txt").read_text()
assert "desktop_wait_ui" in symbols
assert not any(marker in symbols for marker in ("__rust_", " _RIN", "antt_", "rattle_native::", "rsh::"))
for bad in fixtures.glob("bad-*.rshb"):
    rejected = subprocess.run([run / "desktop", bad, db, version], capture_output=True, timeout=5)
    assert rejected.returncode == 2 and not rejected.stdout



def command(*args):
    subprocess.run(args, timeout=5, check=True)


def wait_for(app, log, marker, offset=0):
    for _ in range(200):
        lines = log.read_text().splitlines()[offset:]
        if any(line.startswith(marker) for line in lines):
            return lines
        if app.poll() is not None:
            break
        time.sleep(.04)
    raise AssertionError((marker, log.read_text()[-800:]))


def capture(path, size=(840, 600)):
    time.sleep(.12)
    command("grim", path)
    rgb = subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"])
    assert len(rgb) == size[0] * size[1] * 3 and any(rgb)
    return rgb


def exercise(full):
    dest = run / ("full" if full else "partial")
    dest.mkdir()
    log = dest / "events.log"
    argv = [run / "desktop", bundle, db, version] + (["--full"] if full else [])
    shots, actions, frames = [], [], []
    size = (840, 600)

    def snapshot(name, action=None):
        if action is not None:
            actions.append(action)
        path = dest / f"{len(shots):02}-{name}.png"
        shots.append(sha256(capture(path, size)).hexdigest())
        # SDL can issue an empty preedit adjacent to a commit. Compare the
        # last completed frame for each user action, including unchanged ones.
        trace = log.read_text().splitlines()
        start = max(i for i, line in enumerate(trace) if line.startswith("P\t"))
        frame = "".join(line + "\n" for line in trace[start:] if line.startswith(("P\t", "R\t", "S\t")))
        if action is None and frames:
            assert frames[-1] == frame, (name, frame)
        else:
            frames.append(frame)

    def step(name, cmd, action=None, marker="frame ", changed=True):
        offset = len(log.read_text().splitlines())
        if isinstance(cmd, str):
            ime.stdin.write(cmd + "\n")
            ime.stdin.flush()
        else:
            command(*cmd)
        if action and action.startswith("query="):
            wait_for(app, log, "filter applied ", offset)
        wait_for(app, log, marker, offset)
        snapshot(name, action)
        assert (shots[-1] != shots[-2]) == changed, (name, "unexpected visual change")
        updates = [line for line in log.read_text().splitlines()[offset:] if line.startswith("present ")]
        if full:
            assert updates and all(line == "present 0 0 840 600" for line in updates), (name, updates)
        else:
            assert all(line != "present 0 0 840 600" for line in updates), (name, updates)
            if name == "select":
                assert updates == ["present 0 498 840 46", "present 0 544 840 56"], updates
            if not changed:
                assert not updates, (name, updates)

    def key(symbol, action, changed=True):
        step(symbol, ["wtype", "-s", "60", "-k", symbol, "-s", "50"], action, changed=changed)

    ime = subprocess.Popen([run / "ime", run], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    assert ime.stdout.readline() == "ready\n"
    with log.open("wb") as output:
        app = subprocess.Popen(argv, stdout=output, stderr=subprocess.STDOUT)
    try:
        wait_for(app, log, "ready")
        time.sleep(.23)
        snapshot("initial")
        maps = Path(f"/proc/{app.pid}/maps").read_text()
        (dest / "loaded.txt").write_text(maps)
        assert not any(lib in maps for lib in ("librattle_native", "librsh", "libstd-", "libantt"))
        # click.c uses a normalized 600 by 420 coordinate space.
        step("select", [run / "click", "180", "364"], "select=7")
        key("Down", "select=8")
        key("Up", "select=7")
        key("Page_Down", "scroll=8")
        key("Page_Up", "scroll=-8")
        key("Home", "scroll=-100000")
        step("wheel", [run / "click", "300", "210", "10"], "scroll=3")
        offset = len(log.read_text().splitlines())
        pointer = subprocess.Popen([run / "click", "180", "170", "hold"], stdin=subprocess.PIPE)
        try:
            wait_for(app, log, "pressed ", offset)
            key("End", "scroll=100000")
        finally:
            pointer.stdin.close()
            pointer.wait(timeout=5)
        wait_for(app, log, "ignored", offset)
        snapshot("cancel")
        assert shots[-1] == shots[-2]
        step("last", [run / "click", "180", "364"], "select=99999")
        key("Down", "select=99999", False)
        step("focus", [run / "click", "130", "70"], marker="search focus")
        step("literal", "c地圖", "query=地圖")
        step("empty", "cx", "query=地圖x")
        key("BackSpace", "query=地圖")
        key("Escape", "query=")
        step("preedit", "pÉTÉ")
        step("cancel-preedit", "p")
        assert shots[-1] == shots[-3]
        step("fts", "cÉTÉ", "query=ÉTÉ")
        key("Home", "scroll=-100000")
        step("first-match", [run / "click", "180", "140"], "select=0")
        key("Escape", "query=")
        key("Up", "select=998")
        key("Tab", None)
        step("single", "cBook 000001", "query=Book 000001")
        key("Escape", "query=")
        step("combined", "ce\u0301", "query=e\u0301")
        key("BackSpace", "query=")
        assert shots[-1] == shots[-3]
        step("long-query", "c" + "a" * 512, "query=" + "a" * 512)
        step("reject-overflow", "c字", marker="rejected text", changed=False)
        key("Escape", "query=")
        assert shots[-1] == shots[-4]
        for size in [(720, 520), (840, 600)]:
            mode = f"{size[0]}x{size[1]}"
            offset = len(log.read_text().splitlines())
            command("swaymsg", "-q", f"output HEADLESS-1 mode {mode}")
            wait_for(app, log, f"size {size[0]} {size[1]}", offset)
            snapshot(mode)
        assert shots[-1] == shots[-3]
        command("swaymsg", "-q", f"[pid={app.pid}] kill")
        assert app.wait(timeout=5) == 0
    finally:
        if app.poll() is None:
            app.terminate()
            app.wait(timeout=5)
        ime.stdin.close()
        ime.wait(timeout=5)
    lines = log.read_text().splitlines()
    assert lines.index("filter joined") < lines.index("exit 0")
    assert sha256(db.read_bytes()).digest() == before
    actual = "".join(frames)
    reference = subprocess.check_output([fixtures / "reference", store, "--selection", *actions],
                                        text=True, input=bundle.read_text(), timeout=30)
    (dest / "actions.txt").write_text("\n".join(actions))
    (dest / "expected.txt").write_text(reference)
    (dest / "actual.txt").write_text(actual)
    (dest / "pixels.txt").write_text("\n".join(shots))
    assert actual == reference, f"compare {dest}/actual.txt and expected.txt"
    print(f"PASS {dest.name}  {len(frames)} Rust/Rattle frames  stale release ignored  clean close")
    return shots


# Keep a keyboard on the private seat while the input method is active.
keyboard = subprocess.Popen(["wtype", "-s", "120000"])
try:
    sys.path.insert(0, str(Path(__file__).parent))
    if (fixtures / "editable.rshb").exists():
        import write_window
        write_window.exercise(fixtures, run, command, wait_for, capture)
        import cell_window
        a = cell_window.exercise(fixtures, run, command, wait_for, capture, False)
        b = cell_window.exercise(fixtures, run, command, wait_for, capture, True)
        assert a == b, [i for i, pair in enumerate(zip(a, b)) if pair[0] != pair[1]]
        print(f"PASS {len(a)} matching editable screenshot pairs")
    import filter_window
    filter_window.exercise(fixtures, run, command, wait_for, capture)
    partial = exercise(False)
    full = exercise(True)
finally:
    keyboard.terminate()
    keyboard.wait(timeout=5)
assert partial == full, [i for i, (a, b) in enumerate(zip(partial, full)) if a != b]
print(f"PASS {len(full)} matching screenshot pairs  unchanged SQLite fixture")
