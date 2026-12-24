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

# Exercise the actual @rattlenative/ui recipes, including the outermost
# pixels of each target. The RGB samples avoid font-dependent glyphs.
controls = (run / "controls.pair").read_bytes()
frames, image, commands = replay(controls, [], pair)
assert "field 64 190 472 40 6 metrics 14 10 8 colors" in frames[0]
assert "text 308 102 224 26 #115E59 12 bold Draft" in frames[0]
assert "fill 64 242 232 34 #CBD5E1 8" in frames[0]
assert "fill 64 288 472 46 #0F766E 8" in frames[0]
assert pixel(image, 44, 128) == "dbe3ed" and pixel(image, 45, 128) == "ffffff"
assert pixel(image, 64, 210) == "cbd5e1" and pixel(image, 65, 258) == "ffffff"
assert pixel(image, 320, 256) == "be123c" and pixel(image, 80, 305) == "0f766e"
for x, y in [(64, 276), (296, 250), (64, 287), (64, 334)]:
    assert replay(controls, [f"{x},{y} {x},{y}"], pair)[1] == image
tips, _, _ = replay(controls, ["295,275 295,275"], pair)
assert "Writing tip" in tips[-1] and "fill 64 184 472 40 #0F766E 8" in tips[-1]
first = ["tab", "edit commit 你好", "535,333 535,333", "theme dark"]
review, _, _ = replay(controls, first, pair)
assert "text 64 140 472 32 #F0F3FF 18 normal Title • 你好" in review[-1]
assert "fill 64 184 472 40 #134E4A 8" in review[-1]
back = first + ["64,223 64,223", "resize 320 420"]
narrow, image, _ = replay(controls, back, pair)
assert "field 43 190 234 40" in narrow[-1] and "value 你好" in narrow[-1]
assert pixel(image, 43, 258) == "687590" and pixel(image, 176, 258) == "ff8ba2"
assert "hint Note title" in replay(controls, back + ["164,242 164,242"], pair)[0][-1]
print("PASS UI card, badges, three button sizes, inherited text, variants and resized hit edges")

focus, image, _ = replay(controls, ["tab"], pair)
assert "dirty 64 190 472 40" in focus[-1] and pixel(image, 64, 210) == "5440de"
error, image, _ = replay(controls, ["tab", "edit reject", "theme dark"], pair)
assert "invalid-field " in error[-1] and pixel(image, 64, 210) == "ff8ba2"
fixed, image, _ = replay(controls, ["tab", "edit reject", "edit commit Ada"], pair)
assert "invalid-field " not in fixed[-1] and pixel(image, 64, 210) == "5440de"
for metrics in (b"18 10 8", b"14 10 -1", b"14 300 8", b"14 10 257"):
    rejected([painter], commands.replace(b"metrics 14 10 8", b"metrics " + metrics), b"invalid field metrics")
rejected([producer, pair], controls.replace(b"padding=10", b"padding=200"), b"oversized control")
print("PASS styled input focus, validation, correction and invalid geometry rejection")

# The preview flag targets one stable, initially mounted RSH6 button.
blocked = "--disabled=clear"
typed = ["tab", "edit commit Ada"]
gesture = ["move 360,256", "press 360,256", "release 360,256"]
disabled, image, _ = replay(controls, typed + gesture, blocked, pair)
assert all("dirty " not in frame for frame in disabled[-3:])
assert "value Ada" in disabled[-1] and pixel(image, 320, 256) == "e6e9f2"
assert "hint Note title" in replay(controls, typed + gesture, pair)[0][-1]
focus = typed + ["tab", "tab", "activate", "theme dark"]
disabled, image, _ = replay(controls, focus, pair, blocked)
assert "dirty " not in disabled[-2] and "value Ada" in disabled[-1]
assert pixel(image, 304, 256) == "e0dbff" and pixel(image, 320, 256) == "282e40"
cycle = focus + ["tab", "activate", "tab", "activate"] + gesture
disabled, _, _ = replay(controls, cycle, pair, blocked)
assert "Title • Ada" in disabled[-6] and "value Ada" in disabled[-1]
assert "dirty " not in disabled[-1] and "12 bold Clear" in disabled[-1]
for key in ("title", "edit", "unknown", ""):
    rejected([producer, pair, "--disabled=" + key], controls, b"expected initial button key")
rejected([producer, pair, blocked, blocked], controls, b"duplicate disabled key")
rejected([producer, blocked], (run / "tasks.rshb").read_bytes(), b"requires RSH6")
print("PASS disabled button ignores clicks and keys, keeps focus and survives remounting")

# Styled lists use the same J/U/W records the compiler emits for RSH5.
# The Enter target must be unambiguous in the current layout.
inbox = b"""RSH6 1 Inbox
Q draft ""
J tasks
Y @extra display=none sm:display=block
Y button bg=#AE1234 padding=8
K 2 add
K 3 extra
N I draft Title
N B Add
N B Also add
N U tasks -
W R
W X {item.text}
W B remove Remove
W E
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 push tasks draft
A 0 2 push tasks draft
"""
submit = ["tab", "edit commit first", "edit submit"]
frames, _, _ = replay(inbox, ["resize 640 420", *submit, "resize 639 420", "edit submit"])
assert "value first" in frames[4] and "dirty " not in frames[4]
assert "hint Title" in frames[6] and "☐  first" in frames[6]
assert frames[6].count(" #AE1234 ") == 1  # Row controls never inherit standalone button rules.
frames, _, _ = replay(inbox, submit, "--disabled=add")
assert "value first" in frames[3] and "dirty " not in frames[3]
hidden = inbox.replace(b"Y button ", b"Y @add display=none\nY button ")
frames, _, _ = replay(hidden, submit)
assert "value first" in frames[3] and "dirty " not in frames[3]
for bad, message in [(inbox.replace(b"J tasks", b"J tasks\nP tasks stored"), b"record"),
                     (inbox.replace(b"U tasks -", b"U tasks missing"), b"list source or filter"),
                     (inbox.replace(b"W B remove", b"W B bogus"), b"row action"),
                     (inbox.replace(b"RSH6", b"RSH4"), b"list version")]:
    rejected([producer], bad, message)
rejected([run / "replay"], inbox, b"list version")
print("PASS styled list submit ignores hidden, disabled and ambiguous actions, rejects unsupported records")
