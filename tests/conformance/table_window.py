"""Compare the mapped table windows on a private output with offscreen replay."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time

fixtures, run = map(Path, sys.argv[1:3])
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run == Path(os.environ["SWAYSOCK"]).parent
assert os.environ["WAYLAND_DISPLAY"] == "wayland-1" and "WAYLAND_SOCKET" not in os.environ
assert (run / "wayland-1").is_socket()
name = sys.argv[3]
source = {"book": "viewer/table/books.sqlite3", "session": "study/table/sessions.sqlite3",
          "portfolio": "portfolio/table/projects.sqlite3"}[name]
bundle = (fixtures / f"{name}-grid.rshb").read_bytes()
log = run / f"{name}.log"
events = []
copies = 0


def send(*args):
    subprocess.run(args, check=True, timeout=5)


def key(symbol, ctrl=False):
    args = ["-k", symbol]
    if ctrl:
        args = ["-M", "ctrl", *args, "-m", "ctrl"]
    send("wtype", "-s", "70", *args, "-s", "60")


def copy(expected):
    global copies
    key("c", True)
    for _ in range(50):
        value = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
        if value.returncode == 0 and value.stdout == expected.encode():
            copies += 1
            return
        time.sleep(.03)
    raise AssertionError(("private clipboard mismatch", value.stdout))


def paste(label, text):
    # Both the clipboard owner and SDL run on the private compositor.
    owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", text])
    try:
        for _ in range(50):
            value = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
            if value.returncode == 0 and value.stdout == text.encode():
                break
            time.sleep(.03)
        else:
            raise AssertionError("private clipboard mismatch")
        key("v", True)
        compare(label, f"paste {len(text.encode())}\n{text}")
    finally:
        owner.terminate()
        owner.wait(timeout=5)


def compare(label, *requests):
    events.extend(requests)
    # Generate the reference from a separate copy of the same fixture.
    with tempfile.TemporaryDirectory(dir=run) as temp:
        commands = subprocess.check_output(
            [fixtures / "book-software", fixtures / source,
             (fixtures / "index-format.txt").read_text().strip(), Path(temp) / "edit", "--live", str(len(bundle))],
            input=bundle + "".join(e + "\n" for e in events).encode(), stderr=subprocess.PIPE, timeout=15)
    expected = subprocess.check_output([fixtures / "rattle-frame", "--check"], input=commands,
                                       stderr=subprocess.PIPE, timeout=15).split(b"\n", 3)[3]
    path = run / f"{name}-{label}.png"
    for _ in range(25):
        time.sleep(.06)
        send("grim", path)
        if subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"], timeout=5) == expected:
            return
    raise AssertionError((label, log.read_text()))


def exercise(proc):
    compare("initial")
    child, = Path(f"/proc/{proc.pid}/task/{proc.pid}/children").read_text().split()
    exe = Path(f"/proc/{child}/exe")
    assert exe.samefile(fixtures / "book-software")
    if name == "book":
        books()
    elif name == "session":
        sessions()
    else:
        portfolio()
    send("swaymsg", "-q", f"[pid={proc.pid}] kill")
    assert proc.wait(timeout=5) == 0 and not exe.exists(), log.read_text()
    trace = log.read_text()
    assert "query applied " in trace and "query state " in trace and "query joined" in trace, trace
    assert "query failed " not in trace, trace
    assert "query notifications enabled" in trace and "via notify" in trace, trace
    print(f"PASS {name} table, {len(events) + copies} events, matching pixels and clean child exit")


def books():
    # The virtual pointer uses a 600 x 420 coordinate space.
    send(run / "click", "140", "126", "10")
    compare("wheel", "wheel 196,180 48")
    wheel, = (line for line in log.read_text().splitlines() if line.startswith("wheel state"))
    assert 0 < int(wheel.split()[-1]) < 840 * (600 - 156)
    for _ in range(3):
        key("Page_Down")
    compare("prefetched", "pagedown", "pagedown", "pagedown")
    assert "prefetch used " in log.read_text()
    key("End")
    compare("last", "end")
    key("Home")
    compare("home", "home")
    assert "paging applied " in log.read_text()
    send(run / "click", "510", "126")
    key("4")
    key("2")
    compare("draft", "home", "press 714,180", "release 714,180", "edit commit 4", "edit commit 2")
    send("swaymsg", "-q", "workspace 2")
    for _ in range(80):
        if "blur state" in log.read_text():
            break
        time.sleep(.04)
    else:
        raise AssertionError(log.read_text())
    send("swaymsg", "-q", "workspace 1")
    compare("restored", "blur")
    key("Return")
    compare("saved", "edit submit")
    key("z", True)
    compare("undo", "history undo")
    send(run / "click", "546", "56")
    compare("redo", "press 764,80", "release 764,80")
    send(run / "click", "60", "56")
    for letter in "ada":
        key(letter)
    compare("filtered", "place 84,80 0 0", "edit commit a", "edit commit d", "edit commit a")

    # Let both short searches settle and compare with synchronous replay.
    key("a", True)
    send("wtype", "-s", "70", "地", "-s", "60")
    compare("short", "edit select", "edit commit 地")
    offset = log.stat().st_size
    send("wtype", "-s", "70", "圖", "-s", "60")
    compare("pair", "edit commit 圖")
    policy = os.environ.get("RTN_TABLE_TEXT_CACHE")
    if policy == "second":
        # Earlier typing may have been canceled before the first scan finished.
        offset = log.stat().st_size
        key("BackSpace")
        compare("short-again", "edit erase 3")
    if policy in ("1", "auto", "second", "incremental", "chunked", "adaptive"):
        assert "text cache hit 100000" in log.read_bytes()[offset:].decode()
    else:
        assert "text cache " not in log.read_text()


def sessions():
    key("Down")
    compare("focus", "nav down")
    for _ in range(6):
        key("Down")
    key("Right")
    compare("next", *(["nav down"] * 6), "nav right")
    key("Return")
    key("4")
    key("2")
    key("Left")
    compare("caret", "activate", "edit commit 4", "edit commit 2", "edit move 1")
    key("Return")
    compare("saved", "edit submit")
    key("Right")
    key("Return")
    compare("readonly", "nav right", "activate")
    key("End")
    compare("last", "end")
    key("Home")
    key("Left")
    key("Up")
    compare("first", "home", "nav left", "nav up")
    key("Tab")
    key("Tab")
    compare("return", "tab", "tab")
    send("wtype", "-M", "Shift", "-k", "Page_Down", "-k", "Right", "-m", "Shift")
    compare("across", "extend pagedown", "extend right")
    copy("Systems 01\t25\nTypography 02\t26\nAstronomy 03\t27\nDesign 04\t28\n"
         "Biology 05\t29\nLiterature 06\t30\nSystems 07\t42\n")
    key("h", True)
    compare("hidden", "hide-column")
    copy("859\n")
    send("wtype", "-M", "ctrl", "-M", "Shift", "-k", "h", "-m", "Shift", "-m", "ctrl")
    compare("shown", "show-columns")
    send(run / "click", "421", "95")
    compare("hide-click", "press 589,135", "release 589,135")
    send(run / "click", "400", "21")
    compare("restore-click", "press 560,30", "release 560,30")
    key("Escape")
    send(run / "click", "500", "95")
    compare("sort", "clear", "press 700,135", "release 700,135")
    send(run / "click", "295", "95", "325", "95")
    compare("width", "press 413,135", "move 455,135", "release 455,135")
    send(run / "click", "100", "126", "380", "172")
    compare("range", "press 140,180", "move 532,245", "release 532,245")
    send("wtype", "-s", "70", "-M", "Shift", "-k", "Up", "-m", "Shift", "-s", "60")
    compare("shrink", "extend up")
    send("wtype", "-s", "70", "-M", "Shift", "-k", "Down", "-m", "Shift", "-s", "60")
    compare("extend", "extend down")
    paste("rejected", "Map reading\t52\nCircuit lab\t0")
    paste("pasted", "Map reading\t52\nCircuit lab\t47")
    key("z", True)
    compare("undone", "history undo")
    key("y", True)
    compare("redone", "history redo")
    key("Down")
    key("Right")
    key("p", True)
    compare("pinned", "nav down", "nav right", "pin-column")
    copy("47\n")
    send(run / "click", "250", "95", "510", "95")
    compare("moved", "press 350,135", "move 714,135", "release 714,135")
    send(run / "click", "392", "21")
    compare("unpinned", "press 548,30", "release 548,30")
    key("Right", True)
    compare("reordered", "column-right")
    copy("47\n")


def portfolio():
    key("Down")
    key("p", True)
    compare("pinned", "nav down", "pin-column")
    send(run / "click", "143", "389", "570", "389")
    compare("scrolled", "press 200,555", "move 798,555", "release 798,555")
    copy("Atlas\n")
    send(run / "click", "430", "126")
    compare("edit", "press 602,180", "release 602,180")
    key("7")
    key("2")
    key("Return")
    compare("saved", "edit commit 7", "edit commit 2", "edit submit")
    copy("72\n")
    key("z", True)
    compare("undo", "history undo")
    # Shift+wheel scrolls the columns independently of the row viewport.
    modifier = subprocess.Popen(["wtype", "-M", "Shift", "-s", "1200", "-m", "Shift"])
    try:
        time.sleep(.2)
        send(run / "click", "140", "126", "-10")
    finally:
        assert modifier.wait(timeout=4) == 0
    compare("shift-wheel", "horizontal 196,180 -48")
    key("Down")
    key("Right")
    compare("reveal", "nav down", "nav right")
    key("Escape")
    send(run / "click", "315", "95")
    modifier = subprocess.Popen(["wtype", "-M", "Shift", "-s", "1200", "-m", "Shift"])
    try:
        time.sleep(.2)
        send(run / "click", "425", "95")
    finally:
        assert modifier.wait(timeout=4) == 0
    compare("multi-sort", "clear", "press 441,135", "release 441,135", "press 595,135", "release-shift 595,135")


    key("Down")
    key("Right")
    key("f", True)
    for letter in "mina":
        key(letter)
    compare("filter-draft", "nav down", "nav right", "filter-column", *["edit commit " + c for c in "mina"])
    key("Return")
    compare("filtered", "edit submit")
    send(run / "click", "392", "56")
    compare("clear-filters", "press 548,80", "release 548,80")


def reopen():
    # The reference starts fresh and reconstructs only the saved appearance.
    # The real window must load it without any injected layout gestures.
    events.clear()
    with (fixtures / "portfolio-grid.rshb").open("rb") as src, log.open("ab") as output:
        proc = subprocess.Popen([run / "rattle-window", fixtures / "portfolio-demo"], stdin=src, stderr=output)
        try:
            compare("reopened", "nav down", "pin-column", "clear")
            send("wtype", "-M", "ctrl", "-M", "Shift", "-k", "r", "-m", "Shift", "-m", "ctrl")
            compare("reset", "reset-layout")
            send("swaymsg", "-q", f"[pid={proc.pid}] kill")
            assert proc.wait(timeout=5) == 0
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)
    print("PASS reopened column layout and Ctrl+Shift+R reset")


def fallback():
    # An old producer ignores the socket. A broken one negotiates support
    # but never delivers a completion. Both must eventually display the page.
    for negotiate in (False, True):
        wrapper = run / "no-wake"
        wrapper.write_text("#!/usr/bin/env bash\nset -eu\n" +
                           ('printf "!" >&"$RTN_QUERY_FD"\n' if negotiate else "") +
                           'unset RTN_QUERY_FD\nexec "$BOOK_DEMO" "$@"\n')
        wrapper.chmod(0o700)
        path = run / ("watchdog.log" if negotiate else "legacy.log")
        with (fixtures / "book-grid.rshb").open("rb") as src, path.open("wb") as output:
            proc = subprocess.Popen([run / "rattle-window", wrapper], stdin=src, stderr=output,
                                    env=dict(os.environ, BOOK_DEMO=str(fixtures / "book-demo")))
            try:
                for _ in range(100):
                    if "ready state" in path.read_text():
                        break
                    time.sleep(.05)
                key("End")
                for _ in range(100):
                    if "via poll" in path.read_text():
                        break
                    time.sleep(.05)
                trace = path.read_text()
                assert ("query notifications enabled" in trace) == negotiate, trace
                assert "page 99992 100000 " in trace and "via poll" in trace, trace
                send("swaymsg", "-q", f"[pid={proc.pid}] kill")
                assert proc.wait(timeout=5) == 0 and "query joined" in path.read_text()
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(timeout=5)
    print("PASS legacy polling and lost notification recovery")


# Keep input devices connected across individual key and pointer injections.
keyboard = subprocess.Popen(["wtype", "-s", "120000"])
pointer = subprocess.Popen([run / "click", "12", "12", "park"], stdin=subprocess.PIPE)
try:
    with (fixtures / f"{name}-grid.rshb").open("rb") as src, log.open("wb") as output:
        proc = subprocess.Popen([run / "rattle-window", fixtures / f"{name}-demo"], stdin=src, stderr=output)
        try:
            exercise(proc)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)
    if name == "book":
        fallback()
    if name == "portfolio":
        reopen()
finally:
    pointer.stdin.close()
    keyboard.terminate()
    keyboard.wait(timeout=5)
    pointer.wait(timeout=5)
