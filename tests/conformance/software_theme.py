"""Check software theme switches against fresh starts and independent color samples."""
from pathlib import Path
import subprocess
import sys

run = Path(sys.argv[1])
producer, painter = run / "software", run / "rattle-frame"
dark, light, demo = "--theme=dark", "--theme=light", "--demo-rows=10000"


def replay(name, actions, *options):
    bundle = name if isinstance(name, bytes) else (run / f"{name}.rshb").read_bytes()
    events = "".join(action + "\n" for action in actions).encode()
    data = subprocess.check_output([producer, "--live", str(len(bundle)), *options],
                                   input=bundle + events, timeout=20)
    frames = data.decode().split("\nend\n")[:-1]
    assert len(frames) == len(actions) + 1
    result = subprocess.run([painter, "--check"], input=data, capture_output=True, timeout=30, check=True)
    assert len(result.stderr.splitlines()) == len(frames)
    return frames, result.stdout, data


def pixel(image, x, y):
    magic, size, depth, data = image.split(b"\n", 3)
    assert magic == b"P6" and depth == b"255"
    start = (y * int(size.split()[0]) + x) * 3
    return data[start:start + 3].hex()


def rejected(cmd, data, message):
    result = subprocess.run(cmd, input=data, capture_output=True, timeout=10)
    assert result.returncode and not result.stdout and message in result.stderr, result.stderr


actions = ["tab", "activate", "tab"]
normal = replay("counter", actions)
assert normal == replay("counter", actions, light)
frames, night, stream = replay("counter", actions + ["theme dark", "theme dark"])
assert "frame 1 #10131E dark\ndirty 0 0 600 420" in frames[4]
assert "dirty " not in frames[5] and "fill 44 254 512 44 #E0DBFF" in frames[5]
assert pixel(night, 0, 0) == "10131e" and pixel(night, 80, 220) == "b8aaff"
assert night == replay("counter", actions, dark)[1]
assert normal[1] == replay("counter", actions + ["theme toggle", "theme light"])[1]
# Batch clicks and live input use the same options. Authored RSH6 styles win.
for name in ("counter", "styled"):
    expected = replay(name, ["300,220 300,220"], dark)
    batch = subprocess.check_output([producer, dark, "300,220"], input=(run / f"{name}.rshb").read_bytes())
    assert expected[2] == batch
    if name == "styled":
        assert expected[1] == replay(name, ["300,220 300,220"])[1]
        assert "fill 44 202 512 44 #00675C 10" in expected[0][-1]
states = replay("counter", ["move 80,220", "press 80,220", "theme toggle", "release 80,220"], dark)[0]
assert "#C0B4FF" in states[1] and "#C9BEFF" in states[2]
assert "frame 0 " in states[4] and "dirty " not in states[4]
print("PASS default light, dark startup, explicit style precedence, focus and capture cancellation")

edit = ["tab", "edit commit 你好", "edit extend 0"]
frames, selection, _ = replay("mirror", edit + ["theme toggle"])
assert "editing 1 6 0 0 0 你好" in frames[-1]
assert pixel(selection, 45, 102) == "b8aaff" and pixel(selection, 400, 102) == "202638"
# Sample the selection between glyphs independently of the installed fonts.
_, spaces, _ = replay("mirror", ["tab", "edit commit      ", "edit select"], dark)
assert pixel(spaces, 60, 103) == "48407c"
compose = edit + ["edit preedit 2 ni", "theme dark"]
frames, _, _ = replay("mirror", compose + ["edit commit 你", "theme light", "edit undo", "edit redo"])
assert "editing 1 6 0 2 2 ni你好" in frames[5] and "Result • 你好" in frames[5]
assert "editing 1 6 0 0 0 你好" in frames[-2] and "Result • 你\n" in frames[-1]
error, image, _ = replay("tasks", ["tab", "edit submit", "theme toggle"])
assert "Enter a task" in error[-1] and pixel(image, 45, 102) == "ff8ba2"
assert pixel(image, 110, 50) == "522539"
print("PASS themed field border, selection, composition, undo/redo and validation")

listing = ["100,144 100,144", "resize 320 420", "scroll 2600"]
views, result, _ = replay("virtual-list", listing + ["theme dark", "theme toggle"], demo)
assert result == replay("virtual-list", listing, light, demo)[1]
assert "dirty 0 0 320 420" in views[-2] and "Task 26\n" in views[-2]
assert "fill 23 122 274 44 #202638" in views[-2]
filtered, image, _ = replay("tasks", ["place 80,150 0 0", "edit commit 10000", "theme toggle"], demo)
assert "#10000  Task 10000" in filtered[-1] and filtered[-1].count("#282E40") == 2
assert pixel(image, 295, 240) == "282e40"
assert replay("tasks", ["place 80,150 0 0", "edit commit 10000"], demo, dark)[1] == image
print("PASS wrapped list position and filtered disabled controls through live switches")

data = (run / "counter.rshb").read_bytes()
rejected([producer, "--theme=auto"], data, b"invalid: theme")
rejected([producer, "--live", str(len(data)), dark, light], data, b"duplicate theme")
rejected([painter], stream.replace(b" #10131E dark", b" #10131E auto", 1), b"invalid frame theme")
rejected([painter], stream.replace(b"dark\ndirty 0 0 600 420", b"dark\ndirty 0 0 600 419", 1),
         b"theme change requires full damage")
print("PASS unknown and duplicate themes and partial theme repaint rejected")

# The same authored teal appears on both the semantic button and a literal
# swatch. Only the former should change, including its explicit hover state.
pair = "--theme-pair"
data = (run / "semantic.pair").read_bytes()
day = (run / "semantic.rshb").read_bytes()
night = data[len(day):]
assert data.startswith(day) and night.startswith(b"RSH6 ") and data.count(b"RSH6 ") == 2
for theme, single, bg, border, button, hover in (
    (light, day, "f8fafc", "cbd5e1", "0f766e", "115e59"),
    (dark, night, "10131e", "687590", "5eead4", "99f6e4"),
):
    initial = replay(data, [], theme, pair)
    assert initial == replay(single, [], theme)
    assert initial[2] == subprocess.check_output([producer, pair, theme], input=data, timeout=10)
    assert pixel(initial[1], 0, 0) == bg and pixel(initial[1], 500, 160) == bg
    assert pixel(initial[1], 60, 160) == border
    assert pixel(initial[1], 80, 250) == button and pixel(initial[1], 80, 310) == "0f766e"
    frames, image, _ = replay(data, ["move 80,250"], pair, theme)
    assert "dirty 60 230 480 44" in frames[-1] and pixel(image, 80, 250) == hover
    assert replay(data, ["theme toggle", "theme toggle"], pair, theme)[1] == initial[1]
edits = ["tab", "edit commit 你好  Ada", "edit select"]
frames, image, _ = replay(data, edits + ["theme dark", "theme dark"], pair)
assert "dirty 0 0 600 420" in frames[-2] and "dirty " not in frames[-1]
assert "colors #10131E #F0F3FF #687590 value 你好  Ada" in frames[-1]
assert image == replay(night, edits, dark)[1]
assert replay(data, edits + ["theme dark", "edit undo", "theme light", "edit redo"], pair)[1] == (
    replay(day, edits)[1])
print("PASS TSX semantic colors, fixed RGB, hover, field border and selection across live switches")

for before, after in [(b"Studio profile", b"New title"), (b"padding=16", b"padding=12"),
                      (b"Y @name ", b"Y @label "), (b"clear name", b"clear other"),
                      (b"Q name", b"Q other"), (b"border=", b"bg="), (b"radius=8", b"radius=8 size=14")]:
    assert before in night
    rejected([producer, pair], day + night.replace(before, after, 1), b"mismatched theme pair")
rejected([producer, pair], day, b"missing dark bundle")
rejected([producer, pair], data + day, b"mismatched theme pair")
rejected([producer, pair, pair], data, b"duplicate theme pair")
rejected([producer, pair], data.replace(b"#5EEAD4", b"#ZZZZZZ"), b"style rule")
rejected([painter], initial[2].replace(b"#687590", b"#12345X"), b"invalid color")
print("PASS mismatched themes, malformed field colors, missing and extra bundles rejected")
