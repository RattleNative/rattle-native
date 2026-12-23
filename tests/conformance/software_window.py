"""Check real SDL mouse and keyboard input, surface updates and close on a private Sway output."""
import os
from pathlib import Path
import subprocess
import sys
import time

fixtures, run = map(Path, sys.argv[1:])
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run
assert Path(os.environ["SWAYSOCK"]).parent == run
assert (run / os.environ["WAYLAND_DISPLAY"]).is_socket()
host = run / "rattle-window"
producer = fixtures / "software"


def exercise(name, steps):
    history = []
    demo = ["--demo-rows=10000"] if name == "virtual-list" else []
    bundle = (fixtures / f"{name}.rshb").read_bytes()
    log = run / f"{name}.log"
    with (fixtures / f"{name}.rshb").open("rb") as source, log.open("wb") as output:
        proc = subprocess.Popen([host, producer, *demo], stdin=source, stderr=output)
        try:
            def wait(index, expected):
                for _ in range(150):
                    lines = log.read_text().splitlines()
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

            def action(command, request, label, state, pixels):
                subprocess.run(command, check=True, timeout=5)
                wait(1 + sum(not e.startswith("resize ") for e in history),
                     f"{label} state {state} pixels {pixels}")
                assert children.read_text().split() == [child]
                history.append(request)
                compare(len(history))

            def key(symbol, request, state, pixels, shift=False):
                args = ["-M", "Shift", "-k", symbol, "-m", "Shift"] if shift else ["-k", symbol]
                action(["wtype", "-s", "70", *args, "-s", "50"], request, "key", state, pixels)

            def resize(w, h):
                subprocess.run(["swaymsg", "-q", f"output HEADLESS-1 mode {w}x{h}"], check=True, timeout=5)
                history.append(f"resize {w} {h}")
                compare(len(history))

            for coords, state, pixels in steps:
                point = coords.replace(" ", ",") if len(coords.split()) == 2 else "0,0"
                action([run / "click", *coords.split()], f"{point} {point}", "gesture", state, pixels)
            if name == "virtual-list":
                body = 600 * (420 - 72)
                key("Home", "home", 0, 0)
                action([run / "click", "100", "144"], "100,144 100,144", "gesture", 0,
                       512 * 32 + 233 * 44)
                key("Tab", "tab", 0, 85 * 44)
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
                resize(900, 630)
                resize(600, 420)
            if name == "counter":
                key("Escape", "clear", 0, 0)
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
                action([run / "click", "540", "214"], "810,321 810,321", "gesture", 1, 54720)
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
                wait(1 + sum(not e.startswith("resize ") for e in history), "blur state 0 pixels 8624")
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

# Keep one virtual keyboard connected between wtype calls. Disconnecting
# the last keyboard would send a focus-loss event between every key.
keyboard = subprocess.Popen(["wtype", "-s", "240000"])
try:
    exercise("virtual-list", [])
    exercise("counter", [
        ("12 12", 0, 0),
        ("300 220 300 275", 0, 0),
        ("300 220", 1, 36864),
        ("300 275", 0, 36864),
    ])
    exercise("board", [
        ("90 210", 1, 107104),
        ("90 210", 1, 0),
        ("350 210", 0, 107104),
    ])
    exercise("styled", [("300 220", 1, 36864), ("300 220", 2, 53248)])
    exercise("alternate", [("60 180", 1, 36864), ("60 180", 2, 53248)])
finally:
    keyboard.terminate()
    keyboard.wait(timeout=5)
