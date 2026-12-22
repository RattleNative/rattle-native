"""Compare actual private Wayland frames against forced full repaints and Rust traces."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

fixtures, run = map(Path, sys.argv[1:])
assert os.environ["XDG_RUNTIME_DIR"] == str(run)
assert Path(os.environ["SWAYSOCK"]).parent == run
assert (run / os.environ["WAYLAND_DISPLAY"]).is_socket()


def wait_for(proc, log, line, count=1):
    for _ in range(150):
        if log.read_text().splitlines().count(line) >= count:
            return
        if proc.poll() is not None:
            break
        time.sleep(.04)
    raise AssertionError((line, count, log.read_text()[-600:]))


def capture(path, size=(600, 420)):
    time.sleep(.09)
    subprocess.run(["grim", path], check=True, timeout=5)
    rgb = subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"])
    assert len(rgb) == size[0] * size[1] * 3
    return rgb


def keyboard_replay(name, proc, log, dest, shots):
    size = (600, 420)

    def action(command, message):
        count = log.read_text().splitlines().count(message)
        subprocess.run(command, check=True, timeout=5)
        wait_for(proc, log, message, count + 1)
        shots.append(capture(dest / f"{len(shots)}.png", size))

    def key(symbol, focus, shift=False):
        args = ["-M", "Shift", "-k", symbol, "-m", "Shift"] if shift else ["-k", symbol]
        action(["wtype", "-s", "90", *args, "-s", "70"], f"focus {focus}")

    def resize(w, h):
        nonlocal size
        size = w, h
        action(["swaymsg", "-q", f"output HEADLESS-1 mode {w}x{h}"], f"size {w} {h}")

    if name == "styled":
        # The initial frame must paint the resolved selector colors, including overrides.
        for x, y, expected in [(10, 10, "edf5f0"), (300, 61, "00675c"),
                               (75, 224, "00675c"), (75, 276, "d2e7df"), (75, 328, "ffffff")]:
            offset = (y * 600 + x) * 3
            assert shots[0][offset:offset + 3].hex() == expected, (x, y)
        key("Tab", 3)
        assert shots[-1] != shots[0], "missing focus ring"
        key("Tab", 5, shift=True)
        assert shots[-1] != shots[1]
        key("Tab", 3)
        assert shots[-1] == shots[1]
        key("Return", 3)
        resize(800, 520)
        key("space", 3)
        key("Tab", 4)
        key("Return", 4)
        key("Tab", 3, shift=True)
        key("Escape", 0)
        key("space", 0)
        assert shots[-1] == shots[-2]
        resize(400, 420)
        action([run / "click", "300", "328"], "click 4")
    else:
        key("Tab", 6)
        key("Return", 6)
        resize(400, 420)
        key("space", 6)
        resize(800, 520)
        key("Return", 6)
        key("space", 6)
        key("Escape", 0)
    resize(600, 420)
    assert shots[-1] == shots[0], "resize round trip changed the resting frame"


def exercise(name, points, steps, full):
    bundle = (fixtures / f"{name}.rshb").read_bytes()
    slots = json.loads((fixtures / f"{name}.slots.json").read_text())[:steps]
    frames = json.loads((fixtures / f"{name}.expected.json").read_text())["frames"]
    reference = subprocess.check_output([fixtures / "reference", *map(str, slots)], input=bundle)
    dest = run / (name if points else f"{name}-keys") / ("full" if full else "partial")
    dest.mkdir(parents=True)
    log = dest / "events.log"
    shots = []
    with (fixtures / f"{name}.rshb").open("rb") as source, log.open("wb") as output:
        proc = subprocess.Popen([run / "desktop"] + (["--full"] if full else []),
                                stdin=source, stdout=output, stderr=subprocess.STDOUT)
        try:
            wait_for(proc, log, "ready")
            for _ in range(30):
                first = capture(dest / "0.png")
                if first != bytes(len(first)):
                    break
            assert first != bytes(len(first))
            shots.append(first)
            maps = Path(f"/proc/{proc.pid}/maps").read_text()
            (dest / "loaded.txt").write_text(maps)
            assert not any(s in maps for s in ("librattle_native", "librsh", "libstd-", "libantt"))
            subprocess.run([run / "click", "12", "12"], check=True, timeout=5)
            wait_for(proc, log, "ignored")
            assert first == capture(dest / "outside.png")
            if not points:
                keyboard_replay(name, proc, log, dest, shots)
            for i, slot in enumerate(slots if points else [], 1):
                x, y = points[slot]
                subprocess.run([run / "click", str(x), str(y)], check=True, timeout=5)
                wait_for(proc, log, f"click {slot}", slots[:i].count(slot))
                raw = capture(dest / f"{i}.png")
                changed = frames[i]["state"] != frames[i-1]["state"]
                assert (raw != shots[-1]) == changed, (name, i, "visible change")
                shots.append(raw)
            subprocess.run(["swaymsg", "-q", f"[pid={proc.pid}] kill"], check=True)
            assert proc.wait(timeout=5) == 0
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=5)
    lines = log.read_bytes().split(b"\n")
    actual = b"".join(line + b"\n" for line in lines if line.startswith((b"H\t", b"S\t", b"N\t", b"K\t", b"Y\t")))
    assert actual == reference, (name, "Rust trace disagrees with clicks")
    assert b"exit 0" in lines
    if not points:
        return shots
    updates = [line for line in lines[lines.index(b"ignored"):] if line.startswith(b"present ")]
    assert updates and all((r == b"present 0 0 600 420") == full for r in updates), updates
    if name == "counter" and not full:
        assert updates.count(b"present 44 122 512 72") == 10
        assert updates.count(b"present 44 358 512 32") == 2
        assert len(updates) == 12
    if name == "board" and not full:
        assert len(updates) == 3 * steps  # two columns and the footer
    return shots


symbols = (run / "symbols.txt").read_text()
assert "desktop::" in symbols and "desktop_wait" in symbols
for marker in ("__rust_", " _RIN", "antt_", "rattle_native::", "rsh::"):
    assert marker not in symbols, marker
for data in [b"RSH3 1 Test\nN T hi\nS 1:0:0\n", b"RSH2 1 Invalid\nS 1:0:7\n"]:
    rejected = subprocess.run([run / "desktop"], input=data, capture_output=True, timeout=3)
    assert rejected.returncode == 2 and not rejected.stdout

# Independent click coordinates for the fixed 600 x 420, scale-one viewport.
for name, points, steps in [
    ("styled", {2: (300, 224), 3: (300, 276), 4: (300, 328)}, 4),
    ("counter", {2: (300, 224), 3: (300, 276), 4: (300, 328)}, 12),
    ("alternate", {0: (300, 104), 2: (300, 196), 4: (300, 328)}, 7),
    ("board", {5: (170, 212), 8: (430, 212)}, 4),
]:
    partial = exercise(name, points, steps, False)
    complete = exercise(name, points, steps, True)
    for index, (a, b) in enumerate(zip(partial, complete, strict=True)):
        assert a == b, (name, index, "partial and complete differ")
    print(f"{name}: {steps + 1} matching frames, outside click unchanged, Rust trace matched, clean close")

# Keep a keyboard on the private seat between wtype processes. Removing the
# last keyboard would send SDL a focus-loss event after every key.
keyboard = subprocess.Popen(["wtype", "-s", "240000"])
try:
    for name in ("styled", "board"):
        partial = exercise(name, None, 4, False)
        complete = exercise(name, None, 4, True)
        for index, (a, b) in enumerate(zip(partial, complete, strict=True)):
            assert a == b, (name, index, "keyboard or resize differs")
        print(f"{name}: {len(partial)} matching keyboard and resize frames, Rust trace matched")
    sys.path.insert(0, str(Path(__file__).parent))
    import controls
    import virtual
    virtual.windows(fixtures, run, wait_for, capture)
    for name in ("mirror", "form", "editing", "tasks", "queue"):
        partial = controls.exercise(fixtures, run, name, False, wait_for, capture)
        full = controls.exercise(fixtures, run, name, True, wait_for, capture)
        for i, (a, b) in enumerate(zip(partial, full, strict=True)):
            assert a == b, (name, i, "form pixels differ")
        print(f"{name}: {len(full)} matching frames, field values agree with Rust")
finally:
    keyboard.terminate()
    keyboard.wait(timeout=5)
