"""Check real SDL mouse input, surface updates and close on a private Sway output."""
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
    bundle = (fixtures / f"{name}.rshb").read_bytes()
    log = run / f"{name}.log"
    with (fixtures / f"{name}.rshb").open("rb") as source, log.open("wb") as output:
        proc = subprocess.Popen([host, producer], stdin=source, stderr=output)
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
                commands = subprocess.check_output([producer, *history], input=bundle, timeout=5)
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
            for i, (coords, state, pixels) in enumerate(steps, 1):
                subprocess.run([run / "click", *coords.split()], check=True, timeout=5)
                wait(i, f"gesture state {state} pixels {pixels}")
                assert children.read_text().split() == [child]
                # A drag between buttons should match a miss in batch mode.
                history.append(coords.replace(" ", ",") if len(coords.split()) == 2 else "0,0")
                compare(i)
            if name == "counter":
                subprocess.run(["swaymsg", "-q", "output HEADLESS-1 mode 900x630"], check=True, timeout=5)
                for _ in range(30):
                    time.sleep(.06)
                    path = run / "scaled.png"
                    subprocess.run(["grim", path], check=True, timeout=5)
                    rgb = subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"], timeout=5)
                    pixel = (330 * 900 + 115) * 3
                    if len(rgb) == 900 * 630 * 3 and rgb[pixel:pixel+3].hex() == "5440de":
                        break
                else:
                    raise AssertionError("scaled button missing")
                # The virtual pointer normalizes its input to the output size.
                subprocess.run([run / "click", "300", "220"], check=True, timeout=5)
                wait(len(steps) + 1, "gesture state 1 pixels 567000")
                subprocess.run(["swaymsg", "-q", "output HEADLESS-1 mode 600x420"], check=True, timeout=5)
                history.append("300,220")
                compare("restored")
            subprocess.run(["swaymsg", "-q", f"[pid={proc.pid}] kill"], check=True, timeout=5)
            assert proc.wait(timeout=5) == 0 and not exe.exists(), log.read_text()
            print(f"PASS {name}: {len(history)} gestures, matching pixels and clean child exit")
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
