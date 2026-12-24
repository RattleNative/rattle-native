"""Check real SDL mouse and keyboard input, surface updates and close on a private Sway output."""
import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).parent))
from software_metrics import replay

fixtures, run = map(Path, sys.argv[1:])
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run
assert Path(os.environ["SWAYSOCK"]).parent == run
assert (run / os.environ["WAYLAND_DISPLAY"]).is_socket()
host = run / "rattle-window"
producer = fixtures / "software"


def inputs(name, history, compare, resize):
    assert os.environ["WAYLAND_DISPLAY"] == "wayland-1" and "WAYLAND_SOCKET" not in os.environ
    ime = subprocess.Popen([run / "ime", run], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def check(label, *requests):
        history.extend(requests)
        compare(label)

    def compose(cmd, request, label):
        ime.stdin.write(cmd + "\n")
        ime.stdin.flush()
        check(label, request)

    def key(symbol, modifier=None):
        args = ["-k", symbol]
        if modifier:
            args = ["-M", modifier, *args, "-m", modifier]
        subprocess.run(["wtype", "-s", "70", *args, "-s", "60"], check=True, timeout=5)

    def clipboard(expected):
        for _ in range(50):
            result = subprocess.run(["wl-paste", "--no-newline"], timeout=3, capture_output=True)
            if result.returncode == 0 and result.stdout == expected.encode():
                return
            time.sleep(.02)
        raise AssertionError("Private clipboard mismatch")

    def paste(value, label, *requests):
        owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", value])
        try:
            clipboard(value)
            key("v", "ctrl")
            check(label, *requests)
        finally:
            owner.terminate()
            owner.wait(timeout=3)

    try:
        assert ime.stdout.readline() == "ready\n"
        if name == "streams":
            subprocess.run([run / "click", "100", "200"], check=True, timeout=5)
            check("shared", "press 100,200", "release 100,200")
            subprocess.run([run / "click", "100", "220", "10"], check=True, timeout=5)
            check("left", "wheel 100,220 48")
            subprocess.run([run / "click", "400", "220", "10"], check=True, timeout=5)
            check("right", "wheel 400,220 48")
            # Clear the clicked task focus so End follows the last wheel.
            key("Escape")
            check("clear", "clear")
            key("End")
            check("last", "end")
            subprocess.run([run / "click", "100", "100"], check=True, timeout=5)
            check("summary", "press 100,100", "release 100,100")
            resize(900, 600)
            subprocess.run([run / "click", "200", "217"], check=True, timeout=5)
            check("restored", "press 300,310", "release 300,310")
            key("F6")
            check("dark", "theme toggle")
            resize(320, 420)
            resize(600, 420)
            subprocess.run([run / "click", "360", "150"], check=True, timeout=5)
            check("search", "place 360,150 0 0")
            compose("p10000", "edit preedit 5 10000", "pending")
            compose("c10000", "edit commit 10000", "filtered")
        elif name in ("inbox", "scroll-area"):
            if name == "scroll-area":
                # A wheel over the pinned counts must not move the list.
                subprocess.run([run / "click", "100", "250", "10"], check=True, timeout=5)
                check("outside", "wheel 100,250 48")
                subprocess.run([run / "click", "100", "300", "10"], check=True, timeout=5)
                check("wheel", "wheel 100,300 48")
                key("End")
                check("last", "end")
            resize(900, 600)
            key("F6")
            check("dark", "theme toggle")
            resize(320, 420)
            resize(600, 420)
            if name == "inbox":
                subprocess.run([run / "click", "100", "300"], check=True, timeout=5)
                check("done", "press 100,300", "release 100,300")
                key("End")
                check("last", "end")
                key("Home")
                check("top", "home")
            # With a scroll area we can search directly at the bottom.
            subprocess.run([run / "click", "80", "150"], check=True, timeout=5)
            check("search", "place 80,150 0 0")
            compose("p10000", "edit preedit 5 10000", "pending")
            compose("c10000", "edit commit 10000", "filtered")
            subprocess.run([run / "click", "500", "300"], check=True, timeout=5)
            check("removed", "press 500,300", "release 500,300")
            subprocess.run([run / "click", "80", "210"], check=True, timeout=5)
            check("draft", "place 80,210 0 0")
            compose("c站會 10000", "edit commit 站會 10000", "typed")
            key("Return")
            check("added", "edit submit")
            subprocess.run([run / "click", "400", "100"], check=True, timeout=5)
            check("summary", "press 400,100", "release 400,100")
        elif name == "shell":
            for label in ("draft", "preview", "field"):
                key("Tab")
                check(label, "tab")
            compose("c你好", "edit commit 你好", "typed")
            for width in (320, 639, 640, 767, 768):
                resize(width, 420)
            key("F6")
            check("dark", "theme toggle")
            # Open the preview with the sidebar, then return via the toolbar.
            subprocess.run([run / "click", "150", "214"], check=True, timeout=5)
            check("review", "press 192,214", "release 192,214")
            resize(600, 420)
            subprocess.run([run / "click", "150", "100"], check=True, timeout=5)
            check("back", "press 150,100", "release 150,100")
        elif name == "grid":
            key("Tab")
            check("focus", "tab")
            compose("c你好", "edit commit 你好", "typed")
            key("Tab")
            check("active", "tab")
            for width in (639, 640, 767, 768):
                resize(width, 420)
            key("F6")
            check("dark", "theme toggle")
            # The virtual mouse uses a 600 x 420 coordinate space.
            subprocess.run([run / "click", "450", "230"], check=True, timeout=5)
            check("clear", "press 576,230", "release 576,230")
            resize(600, 420)
        elif name == "flex":
            key("Tab")
            check("focus", "tab")
            note = ("東京 • A long day on the mountain trail. The rain stopped just before sunset. "
                    "We followed the river and crossed the old bridge on our way back to the station.")
            paste(note, "wide", f"edit commit {note}")
            resize(320, 420)
            key("z", "ctrl")
            check("short", "edit undo")
            key("y", "ctrl")
            check("restored", "edit redo")
            key("F6")
            check("dark", "theme toggle")
            key("Tab")
            check("preview-focus", "tab")
            key("Return")
            check("full", "activate")
            key("Tab")
            check("edit", "tab")
            key("Return")
            check("back", "activate")
            # The four-line excerpt puts Clear on the second vertical band.
            subprocess.run([run / "click", "420", "304"], check=True, timeout=5)
            check("clear", "press 224,304", "release 224,304")
            resize(600, 420)
        elif name == "wrap":
            key("Tab")
            check("focus", "tab")
            note = "山の旅 • A long afternoon in the mountains with wildflowers all along the trail to the river."
            paste(note, "wide", f"edit commit {note}")
            key("Tab", "Shift")
            check("preview-focus", "backtab")
            resize(320, 420)
            key("Return")
            check("review", "activate")
            key("F6")
            check("review-dark", "theme toggle")
            for label, x, y in [("back", 420, 230), ("click", 420, 260), ("edit", 420, 230),
                                ("clear", 210, 260)]:
                subprocess.run([run / "click", str(x), str(y)], check=True, timeout=5)
                point = f"{x * 320 // 600},{y}"
                check(label, f"press {point}", f"release {point}")
            resize(600, 420)
        elif name == "layout":
            key("Tab")
            check("focus", "tab")
            compose("c你好", "edit commit 你好", "wide")
            resize(320, 420)
            key("F6")
            check("narrow-dark", "theme toggle")
            # The virtual mouse maps 600 x 420 onto the private output.
            # Preview and Edit have different measured widths but share a right edge.
            for label in ("review", "back"):
                subprocess.run([run / "click", "480", "300"], check=True, timeout=5)
                check(label, "press 256,300", "release 256,300")
            subprocess.run([run / "click", "420", "230"], check=True, timeout=5)
            check("clear", "press 224,230", "release 224,230")
            resize(900, 630)
            resize(600, 420)
        elif name == "controls":
            key("Tab")
            check("focus", "tab")
            paste("bad\ntext", "invalid", "edit reject")
            key("F6")
            check("invalid-dark", "theme toggle")
            compose("pni", "edit preedit 2 ni", "preedit")
            compose("c你好", "edit commit 你好", "dark")
            key("F6")
            check("light", "theme toggle")
            subprocess.run([run / "click", "380", "256"], check=True, timeout=5)
            check("blocked", "press 380,256", "release 380,256")
            key("Tab")
            check("tips", "tab")
            key("Tab")
            check("disabled", "tab")
            key("Return")
            check("unchanged", "activate")
            key("Tab")
            check("preview", "tab")
            key("Return")
            check("review", "activate")
            key("Tab")
            check("edit", "tab")
            key("Return")
            check("back", "activate")
        elif name == "semantic":
            key("Tab")
            check("focus", "tab")
            compose("pni", "edit preedit 2 ni", "preedit")
            key("F6")
            check("preedit-dark", "theme toggle")
            compose("c你好", "edit commit 你好", "dark")
            key("F6")
            check("light", "theme toggle")
            key("z", "ctrl")
            check("undo", "edit undo")
            key("F6")
            check("empty-dark", "theme toggle")
            key("y", "ctrl")
            check("redo", "edit redo")
            assert (run / "semantic-dark.png").read_bytes() == (run / "semantic-redo.png").read_bytes()
        elif name == "theme":
            key("Tab")
            check("dark", "tab")
            compose("pni", "edit preedit 2 ni", "preedit")
            key("F6")
            check("light", "theme toggle")
            compose("c你好", "edit commit 你好", "commit")
            key("a", "ctrl")
            check("selected", "edit select")
            key("F6")
            check("selection-dark", "theme toggle")
            key("Return")
            check("error-dark", "edit submit")
            key("F6")
            check("error-light", "theme toggle")
            key("z", "ctrl")
            check("undo-light", "edit undo")
            key("F6")
            check("restored", "theme toggle")
            assert (run / "theme-dark.png").read_bytes() == (run / "theme-restored.png").read_bytes()
        elif name == "draft":
            key("Tab")
            key("Return")
            check("empty", "tab", "edit submit")
            compose("pni", "edit preedit 2 ni", "preedit")
            key("Return")
            check("composing")
            compose("c你好", "edit commit 你好", "corrected")
            key("Return")
            check("submitted", "edit submit")
            key("z", "ctrl")
            check("after-undo", "edit undo")
            paste("  Next  ", "second", "edit commit   Next  ")
            key("KP_Enter")
            check("two", "edit submit")
        elif name == "tasks":
            subprocess.run([run / "click", "80", "150"], check=True, timeout=3)
            check("search", "place 80,150 0 0")
            compose("p10000", "edit preedit 5 10000", "pending")
            compose("c10000", "edit commit 10000", "filtered")
            key("a", "ctrl")
            key("BackSpace")
            check("restored", "edit select", "edit erase 4")
            key("z", "ctrl")
            check("undo-filter", "edit undo")
            key("y", "ctrl")
            check("redo-filter", "edit redo")
            subprocess.run([run / "click", "80", "100"], check=True, timeout=3)
            check("draft", "place 80,100 0 0")
            paste("Keep this draft", "retained", "edit commit Keep this draft")
            key("Return")
            check("full", "edit submit")
        else:
            key("Tab")
            check("focus", "tab")
            compose("pni", "edit preedit 2 ni", "preedit")
            compose("c你", "edit commit 你", "commit")
            compose("phao", "edit preedit 3 hao", "pending")
            compose("p", "edit preedit 0 ", "cancel")
            key("Tab")
            check("second", "tab")
            paste("好é", "paste", "edit commit 好é")
            key("Left", "Shift")
            check("selection", "edit extend 6")
            key("c", "ctrl")
            clipboard("é")
            key("Left")
            key("Home", "Shift")
            key("x", "ctrl")
            clipboard("你好")
            check("cut", "edit move 6", "edit extend 0", "edit cut")
            key("z", "ctrl")
            check("undo-cut", "edit undo")
            subprocess.run(["wtype", "-s", "70", "-M", "ctrl", "-M", "Shift", "-k", "z",
                            "-m", "Shift", "-m", "ctrl", "-s", "60"], check=True, timeout=5)
            check("redo-cut", "edit redo")
            key("v", "ctrl")
            check("restored", "edit commit 你好")
            subprocess.run([run / "click", "46", "150", "180", "150"], check=True, timeout=3)
            check("drag", "place 46,150 0 9")
            paste("a\nclear", "multiline", "edit reject")
            paste("x" * 513, "oversized", "edit reject")
            key("BackSpace")
            check("empty", "edit erase 6")
            key("a")
            key("space")
            check("typed", "edit commit a", "edit commit  ")
            compose("pni", "edit preedit 2 ni", "unfinished")
            key("Tab", "Shift")
            check("handoff", "backtab")
            compose("pni", "edit preedit 2 ni", "before-escape")
            key("Escape")
            check("escaped", "edit cancel")
            key("a", "ctrl")
            word = "a" * 509 + "字"
            paste(word, "long", "edit select", "edit commit " + word)
            # The right edge holds the caret at x=542. A click there must land
            # at the end of the scrolled text, not near the 50th character.
            subprocess.run([run / "click", "545", "100"], check=True, timeout=3)
            key("BackSpace")
            check("pan", "place 545,100 512 512", "edit erase 509")
            key("Home")
            key("Delete")
            check("delete", "edit move 0", "edit erase 1")
            key("Escape")
            check("blur", "clear")
    finally:
        ime.stdin.close()
        assert ime.wait(timeout=5) == 0


def exercise(name, steps):
    subprocess.run([run / "click", "12", "12", "move"], check=True, timeout=5)
    history = []
    demo = ["--demo-rows=10000"] if name in ("virtual-list", "tasks") else []
    if name == "theme":
        demo = ["--theme=dark", "--demo-rows=10000"]
    path = fixtures / ("tasks.rshb" if name in ("draft", "theme") else f"{name}.rshb")
    if name == "scroll-area":
        demo = ["--theme-pair", "--demo-rows=10000", "--scroll-area=queue"]
        path = fixtures / "inbox.pair"
    elif name in ("semantic", "controls", "layout", "wrap", "flex", "grid", "shell", "inbox", "streams"):
        demo = ["--theme-pair"]
        if name in ("inbox", "streams"):
            demo.append("--demo-rows=10000")
        if name == "controls":
            demo.append("--disabled=clear")
        path = fixtures / f"{name}.pair"
    bundle = path.read_bytes()
    log = run / f"{name}.log"
    with path.open("rb") as source, log.open("wb") as output:
        proc = subprocess.Popen([host, producer, *demo], stdin=source, stderr=output)
        try:
            def wait(index, expected):
                for _ in range(150):
                    lines = [line for line in log.read_text().splitlines()
                             if not line.startswith(("motion ", "pointer ", "press "))]
                    if len(lines) > index:
                        assert lines[index] == expected, lines
                        return
                    if proc.poll() is not None:
                        break
                    time.sleep(.04)
                raise AssertionError((expected, log.read_text()))

            def compare(index):
                # Require the mapped surface before sending the next gesture.
                path = run / f"{name}-{index}.png"
                events = "".join(command + "\n" for command in history).encode()
                if name == "flex":
                    commands = b"".join(replay(fixtures, bundle, history, *demo)[0])
                else:
                    commands = subprocess.check_output([producer, "--live", str(len(bundle)), *demo],
                                                       input=bundle + events, timeout=5)
                expected = subprocess.check_output([fixtures / "rattle-frame", "--check"],
                                                   input=commands, stderr=subprocess.PIPE, timeout=10)
                expected = expected.split(b"\n", 3)[3]
                for _ in range(20):
                    time.sleep(.06)
                    subprocess.run(["grim", path], check=True, timeout=5)
                    rgb = subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"], timeout=5)
                    if rgb == expected:
                        return
                raise AssertionError((path, history, sum(a != b for a, b in zip(expected, rgb))))

            wait(0, "ready state 0 pixels 252000")
            children = Path(f"/proc/{proc.pid}/task/{proc.pid}/children")
            child, = children.read_text().split()
            exe = Path(f"/proc/{child}/exe")
            assert exe.samefile(producer)
            compare(0)

            def received():
                return 1 + sum(not e.startswith(("resize ", "move ", "press ")) for e in history)

            def action(command, request, label, state, pixels):
                subprocess.run(command, check=True, timeout=5)
                wait(received(),
                     f"{label} state {state} pixels {pixels}")
                assert children.read_text().split() == [child]
                if label == "gesture":
                    down, up = request.split()
                    history.extend([f"press {down}", f"release {up}"])
                else:
                    history.append(request)
                compare(len(history))

            def key(symbol, request, state, pixels, shift=False):
                args = ["-M", "Shift", "-k", symbol, "-m", "Shift"] if shift else ["-k", symbol]
                action(["wtype", "-s", "70", *args, "-s", "50"], request, "key", state, pixels)

            def resize(w, h):
                # Keep the pointer off controls during compositor remapping.
                subprocess.run([run / "click", "12", "12", "move"], check=True, timeout=5)
                subprocess.run(["swaymsg", "-q", f"output HEADLESS-1 mode {w}x{h}"], check=True, timeout=5)
                history.append(f"resize {w} {h}")
                compare(len(history))

            if name in ("scroll-area", "draft", "mirror", "tasks", "theme", "semantic", "controls", "layout", "wrap", "flex", "grid", "shell", "inbox", "streams"):
                inputs(name, history, compare, resize)
                assert children.read_text().split() == [child]

            if name == "counter":
                subprocess.run([run / "click", "300", "220", "move"], check=True, timeout=5)
                history.append("move 300,220")
                compare("hover")
                hold = subprocess.Popen([run / "click", "300", "220", "hold"], stdin=subprocess.PIPE)
                try:
                    history.append("press 300,220")
                    compare("pressed")
                    key("Escape", "clear", 0, 22528)
                finally:
                    hold.stdin.close()
                    assert hold.wait(timeout=5) == 0
                compare("cancelled")

            for coords, state, pixels in steps:
                points = coords.split()
                down, up = ",".join(points[:2]), ",".join(points[-2:])
                action([run / "click", *points], f"{down} {up}", "gesture", state, pixels)
            if name == "virtual-list":
                body = 600 * (420 - 72)
                key("Home", "home", 0, 0)
                action([run / "click", "100", "144"], "100,144 100,144", "gesture", 0,
                       512 * 32 + 233 * 44)
                key("Tab", "tab", 0, (233 + 85) * 44)
                key("Tab", "tab", 0, 2 * 85 * 44)
                key("Return", "activate", 0, 2 * (233 + 3 * 85) * 44)
                action([run / "click", "300", "210", "10"], "scroll 48", "wheel", 0, body)
                key("Page_Down", "pagedown", 0, body)
                key("Page_Up", "pageup", 0, body)
                key("End", "end", 0, body)
                key("End", "end", 0, 0)
                key("Escape", "clear", 0, 0)
                key("Tab", "backtab", 0, 85 * 44, shift=True)
                key("Page_Up", "pageup", 0, body)
                key("Return", "activate", 0, body)
                key("Home", "home", 0, body)
                resize(320, 420)
                action([run / "click", "480", "196"], "256,196 256,196", "gesture", 0, 320 * 348)
                resize(900, 630)
                resize(600, 420)
            if name == "counter":
                key("Escape", "clear", 0, 22528)
                key("Tab", "tab", 0, 22528)
                key("Tab", "backtab", 0, 45056, shift=True)
                key("Tab", "tab", 0, 45056)
                key("Return", "activate", 1, 36864)
                key("Tab", "tab", 1, 45056)
                key("space", "activate", 0, 36864)
                key("Escape", "clear", 0, 22528)
                key("Return", "activate", 0, 0)
                resize(900, 630)
                # The test pointer uses 600x420 units even on a larger output.
                action([run / "click", "200", "146"], "300,219 300,219", "gesture", 0, 0)
                action([run / "click", "540", "214"], "810,321 810,321", "gesture", 1, 54720 + 760 * 44)
                resize(400, 420)
                key("Tab", "tab", 1, 15048)
                resize(600, 420)
                key("Return", "activate", 0, 36864)
                key("Escape", "clear", 0, 22528)
            if name == "board":
                key("Tab", "tab", 0, 8624)
                key("Return", "activate", 1, 107104)
                resize(900, 630)
                key("space", "activate", 0, 2 * 376 * 180 + 760 * 32)
                resize(600, 420)
                # Leave and restore this private workspace. Focus must clear
                # before a new Enter can activate the old toggle.
                subprocess.run(["swaymsg", "-q", "workspace 2"], check=True, timeout=5)
                wait(received(), "blur state 0 pixels 8624")
                history.append("clear")
                subprocess.run(["swaymsg", "-q", "workspace 1"], check=True, timeout=5)
                compare(len(history))
                key("Return", "activate", 0, 0)
            subprocess.run(["swaymsg", "-q", f"[pid={proc.pid}] kill"], check=True, timeout=5)
            assert proc.wait(timeout=5) == 0 and not exe.exists(), log.read_text()
            print(f"PASS {name}: {len(history)} events, matching pixels and clean child exit")
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)


dynamic = subprocess.check_output(["readelf", "-d", host])
assert b"libSDL3" in dynamic and all(s not in dynamic for s in (b"libcairo", b"libpango", b"libsqlite"))
assert b"rattle_native::Runtime" not in subprocess.check_output(["nm", "-C", host])
bad = subprocess.run([host, producer], input=(fixtures / "form.rshb").read_bytes(),
                     capture_output=True, timeout=5)
assert bad.returncode and b"unsupported: software bundle" in bad.stderr and b"ready" not in bad.stderr

for flags in (["--theme-pair", "--theme-pair"], ["--theme=auto"], ["--theme=light", "--theme=dark"],
              ["--scroll-area=queue", "--scroll-area=queue"]):
    bad = subprocess.run([host, producer, *flags], input=(fixtures / "counter.rshb").read_bytes(),
                         capture_output=True, timeout=5)
    assert bad.returncode and b"usage:" in bad.stderr and b"ready" not in bad.stderr

# Keep one virtual keyboard connected between wtype calls. Disconnecting
# the last keyboard would send a focus-loss event between every key.
keyboard = subprocess.Popen(["wtype", "-s", "480000"])
pointer = subprocess.Popen([run / "click", "12", "12", "park"], stdin=subprocess.PIPE)
try:
    exercise("streams", [])
    exercise("scroll-area", [])
    exercise("inbox", [])
    exercise("shell", [])
    exercise("grid", [])
    exercise("flex", [])
    exercise("wrap", [])
    exercise("layout", [])
    exercise("controls", [])
    exercise("semantic", [])
    exercise("theme", [])
    exercise("virtual-list", [])
    exercise("counter", [
        ("12 12", 0, 0),
        ("300 220 300 275", 0, 22528),
        ("300 220", 1, 36864 + 22528),
        ("300 275", 0, 36864 + 22528),
    ])
    exercise("board", [
        ("90 210", 1, 107104),
        ("90 210", 1, 0),
        ("350 210", 0, 107104),
    ])
    exercise("styled", [("300 220", 1, 36864 + 22528), ("300 220", 2, 53248 + 22528)])
    exercise("alternate", [("60 180", 1, 36864 + 22528), ("60 180", 2, 53248 + 22528)])
    exercise("draft", [])
    exercise("mirror", [])
    exercise("tasks", [])
finally:
    pointer.stdin.close()
    pointer.wait(timeout=5)
    keyboard.terminate()
    keyboard.wait(timeout=5)
