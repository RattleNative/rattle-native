"""Send the same synthetic bundles through Rattle layout and software painting."""
from pathlib import Path
import select
import subprocess
import sys

run = Path(sys.argv[1]).resolve()
producer, painter = run / "software", run / "rattle-frame"
header = b"P6\n600 420\n255\n"


def invoke(command, data, error=None):
    result = subprocess.run(command, input=data, capture_output=True, timeout=45)
    if error:
        assert result.returncode != 0 and not result.stdout and error in result.stderr, (
            command, result.returncode, result.stderr)
    else:
        assert result.returncode == 0, (command, result.stderr)
    return result


def bundle(name):
    return (run / f"{name}.rshb").read_bytes()


def render(name, clicks, states, capture):
    stream = invoke([producer, *clicks], bundle(name)).stdout
    frames = stream.decode().splitlines()
    assert frames[0] == "viewport 600 420"
    assert [int(line.split()[1]) for line in frames if line.startswith("frame ")] == states
    checked = invoke([painter, "--check"], stream)
    receipts = checked.stderr.decode().splitlines()
    assert len(receipts) == len(states)
    for i, (receipt, state) in enumerate(zip(receipts, states)):
        assert receipt.startswith(f"frame {i} state {state} damage "), receipt
    image = checked.stdout
    assert image.startswith(header) and len(image) == len(header) + 600 * 420 * 3
    # Also exercise the ordinary path, which never forces extra full redraws.
    assert invoke([painter], stream).stdout == image
    (run / f"{capture}.ppm").write_bytes(image)
    (run / f"{capture}.draw").write_bytes(stream)
    return stream, image[len(header):]


def pixel(image, x, y):
    offset = 3 * (y * 600 + x)
    return image[offset:offset + 3].hex()


# Traverse all three buttons from all nine states in one bounded session.
add, undo, reset = "44,202", "555,297", "300,330"
clicks = [add] * 9 + [undo] * 9
for n in range(9):
    clicks.extend([add] * n + [reset])
clicks.append("556,202")  # right edge is exclusive
states, edges = [0], set()
for click in clicks:
    n = states[-1]
    if click in (add, undo, reset):
        edges.add((n, click))
    states.append({add: min(n + 1, 8), undo: max(n - 1, 0), reset: 0}.get(click, n))
assert len(edges) == 27 and len(states) == 65
stream, zero = render("counter", clicks, states, "tally")
parts = stream.decode().split("end\n")[:-1]
for i, (part, state) in enumerate(zip(parts, states)):
    assert f"text 44 122 512 72 #1C1F3B 56 bold {state}\n" in part
    assert ("Daily goal reached!" in part) == (state == 8)
    if i:
        dirty = [line for line in part.splitlines() if line.startswith("dirty ")]
        expected = [] if states[i - 1] == state else ["dirty 44 122 512 72"]
        if (state == 8) != (states[i - 1] == 8):
            expected.append("dirty 44 358 512 32")
        assert dirty == expected, (i, dirty)
one_stream, one = render("counter", [add], [0, 1], "one")
assert one != zero
assert one[:122 * 1800] == zero[:122 * 1800] and one[194 * 1800:] == zero[194 * 1800:]
print("PASS software tally: 9 states, 27 edges, 65 frames and exact damage")

tea, _ = render("alternate", ["60,180"] * 2, [0, 1, 2], "tea")
assert "茶杯  served" in tea.decode() and "休息一下！" in tea.decode()
bound = invoke([producer], b"RSH6 1 Label\nG n 1\nN L Books {n}\nS 1:0:0\n")
assert b"normal Books 1\n" in bound.stdout
styled, notes = render("styled", [add, add], [0, 1, 2], "notes")
assert b"Session complete" in styled
assert [pixel(notes, x, y) for x, y in [(0, 0), (300, 62), (80, 225), (80, 275), (80, 325)]] == [
    "edf5f0", "00675c", "00675c", "d2e7df", "ffffff"]
left, right = "90,210", "350,210"
_, start = render("board", [], [0], "working")
moved, done = render("board", [left, left], [0, 1, 1], "done")
assert b"text 332 190 196 44 #FFFFFF 17 bold Reopen" in moved
assert pixel(start, 90, 211) == pixel(done, 350, 211) == "5440de"
assert pixel(start, 350, 211) == pixel(done, 90, 211) == "f0f3fa"
_, restored = render("board", [left, right], [0, 1, 0], "restored")
assert restored == start
print("PASS multilingual labels, named styles, TSX reparenting, stale hit and reverse replay")

bad = bundle("counter").replace(b"E 0 2 1 . P2:0:2", b"E 0 2 1 . P2:0:1")
invoke([producer], bad, b"patch disagrees")
invoke([producer], bundle("form"), b"unsupported: software bundle")
tall = b"RSH2 1 Tall\nN T Row\nS " + b" ".join(f"{n}:0:0".encode() for n in range(1, 12)) + b"\n"
assert b"clip 0 72 600 348" in invoke([producer], tall).stdout
assert b"field 44 134 " in invoke([producer], bundle("tasks")).stdout
invoke([producer, add, "600,1"], bundle("counter"), b"outside viewport")
invoke([producer, *([add] * 65)], bundle("counter"), b"too many clicks")
invoke([producer], bundle("styled").replace(b"weight=bold", b"weight=medium"), b"font weight")
invoke([producer], bundle("counter").replace(b"Studio tally", b"Studio\ttally"), b"software label")
invoke([painter], one_stream[:-4], b"incomplete frame")
invoke([painter], one_stream.replace(b"#5440DE", b"#xyzxyz"), b"invalid color")
invoke([painter], one_stream.replace(b"dirty 0 0 600 420", b"dirty 1 0 4294967295 420"), b"outside viewport")
invoke([painter, "--check"], one_stream.replace(b"dirty 44 122 512 72\n", b""), b"incomplete damage")
print("PASS rejected bad patch, unsupported features, invalid clicks, malformed stream and missing damage")

# Keep one mounted tree across gestures, with a byte-counted bundle followed
# by down/up pairs. Only batch mode has a 64-click limit.
counter = bundle("counter")
live = [producer, "--live", str(len(counter))]
# The real presenter waits for each frame before writing the next gesture.
# Sending all requests and EOF at once would hide a buffering deadlock.
with subprocess.Popen(live, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as session:
    try:
        first = invoke([producer], counter).stdout
        for request, expected in [(counter, first), (b"44,202 44,202\n", one_stream[len(first):])]:
            assert session.stdin.write(request) == len(request)
            actual = bytearray()
            while len(actual) < len(expected):
                assert select.select([session.stdout], [], [], 5)[0], "frame blocked before EOF"
                chunk = session.stdout.read(len(expected) - len(actual))
                assert chunk, "early exit"
                actual.extend(chunk)
            assert actual == expected
        session.stdin.close()
        assert session.wait(timeout=5) == 0
    finally:
        if session.poll() is None:
            session.kill()
gestures = b"44,202 555,297\n43,202 44,202\n44,202 555,245\n"
actual = invoke(live, counter + gestures).stdout
assert actual == invoke([producer, "0,0", "0,0", add], counter).stdout
assert invoke(live, counter + b"44,202 44,202\n" * 70).stdout.count(b"end\n") == 71
board = bundle("board")
assert invoke([producer, "--live", str(len(board))],
              board + b"90,210 90,210\n90,210 90,210\n350,210 350,210\n").stdout == (
                  invoke([producer, left, left, right], board).stdout)
invoke(live, counter[:-1], b"truncated bundle")
invoke([producer, "--live", "4194305"], b"", b"live arguments")
for bad in (b"44,202 44,202", b"x" * 40 + b"\n", b"44,202 600,0\n"):
    result = subprocess.run(live, input=counter + bad, capture_output=True, timeout=5)
    assert result.returncode != 0 and result.stdout == invoke([producer], counter).stdout
print("PASS live Rattle gestures, drag cancellation, persistent state and bounded input")


def events(data, commands, states):
    requests = "".join(command + "\n" for command in commands).encode()
    stream = invoke([producer, "--live", str(len(data))], data + requests).stdout
    frames = stream.decode().split("\nend\n")[:-1]
    assert len(frames) == len(states) == len(commands) + 1
    for frame, state in zip(frames, states):
        assert f"frame {state} " in frame
    checked = invoke([painter, "--check"], stream)
    assert len(checked.stderr.splitlines()) == len(states)
    assert invoke([painter], stream).stdout == checked.stdout
    return frames, checked.stdout


# Tab wraps both ways. Clearing focus prevents a later activation.
keys, resting = events(counter, ["activate", "tab", "backtab", "tab", "activate",
                                "tab", "activate", "clear", "activate"],
                       [0, 0, 0, 0, 0, 1, 1, 0, 0, 0])
assert resting == header + zero
for frame, y in zip(keys, [None, None, 202, 306, 202, 202, 254, 254, None, None]):
    rings = [line for line in frame.splitlines() if "#101C33" in line]
    assert rings == ([] if y is None else [f"fill 44 {y} 512 44 #101C33 12"])
assert "dirty 44 202 512 44\ndirty 44 306 512 44" in keys[3]
assert "dirty " not in keys[-1]
pointer, _ = events(counter, ["tab", "300,220 300,220", "tab", "12,12 12,12", "activate"],
                    [0, 0, 1, 1, 1, 1])
assert "#101C33" not in pointer[2] and "fill 44 254 512 44 #101C33" in pointer[3]
assert "#101C33" not in pointer[-1]
# The toggle keeps the same key when it changes columns and label.
card, restored = events(board, ["tab", "activate", "resize 900 630", "activate",
                                "resize 600 420", "clear"], [0, 0, 1, 1, 0, 0, 0])
assert "fill 332 190 196 44 #101C33" in card[2]
assert "fill 482 295 320 44 #101C33" in card[3] and "Reopen" in card[3]
assert "fill 98 295 320 44 #101C33" in card[4] and "Finish" in card[4]
assert restored == header + start
print("PASS keyboard focus, wraparound, pointer handoff and activation after reparenting")

# These points are inside the new button but outside the old one, and vice versa.
sized, pixels = events(counter, ["resize 900 630", "300,220 300,220", "810,320 810,320",
                                 "resize 400 420", "resize 400 420", "resize 600 420"],
                        [0, 0, 0, 1, 1, 1, 1])
assert "dirty 0 0 900 630" in sized[1] and "fill 70 307 760 44 " in sized[1]
assert "dirty " not in sized[2] and "dirty 70 227 760 72" in sized[3]
assert "fill 29 202 342 44 " in sized[4] and "dirty " not in sized[5]
assert pixels == header + one
small, _ = events(counter, ["resize 1 1"], [0, 0])
assert small[1].startswith("viewport 320 420\n")
for request in (b"resize 0 420\n", b"resize 400 -1\n", b"resize 400\n", b"tab extra\n"):
    result = subprocess.run(live, input=counter + request, capture_output=True, timeout=5)
    assert result.returncode != 0 and result.stdout == first
invoke([painter], first + b"viewport 4097 420\n", b"oversized viewport")
invoke([painter], first + b"viewport 900 630\n", b"missing resize frame")
invoke([painter], first + b"viewport 900 630\n" + one_stream[len(first):], b"initial full damage")
print("PASS responsive geometry, resized hit testing, full damage and viewport bounds")

# The same press can leave its control and come back. A release after
# focus loss or a geometry change must never activate the replacement.
feedback = ["move 100,220", "move 101,221", "press 101,221", "move 100,280",
            "move 100,220", "release 100,220", "leave", "press 100,220",
            "leave", "release 100,220", "press 100,220", "resize 400 420",
            "release 100,220", "resize 600 420", "press 100,220", "clear",
            "release 100,220", "press 100,220", "release 100,280", "leave"]
controls, pixels = events(counter, feedback, [0] * 6 + [1] * 15)
assert "fill 44 202 512 44 #4938C3" in controls[1]
assert "fill 44 202 512 44 #3F30A8" in controls[3]
assert "fill 44 202 512 44 #5440DE" in controls[4]
assert "fill 44 202 512 44 #3F30A8" in controls[5]
assert "fill 44 254 512 44 #4938C3" in controls[19]
for i in (1, 3, 4, 5, 7, 8, 9, 11, 15, 16, 18):
    assert [l for l in controls[i].splitlines() if l.startswith("dirty ")] == ["dirty 44 202 512 44"]
assert all("dirty " not in controls[i] for i in (2, 10, 13, 17))
assert pixels == header + one
print("PASS hover, press, drag, release, capture cancellation and exact control damage")

# Pending text, cursor and selection belong only to the focused mount.
mirror = bundle("mirror")
commands = ["tab", "edit preedit 2 ni", "edit commit 你", "edit commit 好é",
            "edit extend 3", "edit preedit 3 字音", "edit cancel", "edit cut",
            "edit preedit 1 x", "tab", "edit commit  好 ", "edit select", "edit commit 字",
            "edit move 0", "edit erase 3", "clear", "edit commit ignored"]
fields, _ = events(mirror, commands, [0] * (len(commands) + 1))
assert "editing 1 0 0 2 2 ni\n" in fields[2] and "Result • ni" not in fields[2]
assert [l for l in fields[2].splitlines() if l.startswith("dirty ")] == ["dirty 44 82 512 44"]
assert fields[3].count(" value 你\n") == 2 and "Result • 你\n" in fields[3]
assert "editing 1 9 3 3 6 字音你好é\n" in fields[6] and "Result • 你好é\n" in fields[6]
assert fields[5] == fields[7] and "Result • 你\n" in fields[8]
assert "editing 2 3 3 0 0 你\n" in fields[10] and "editing 2 8 8 0 0 你 好 \n" in fields[11]
assert "Result • 字\n" in fields[13] and "editing 2 0 0 0 0 \n" in fields[15]
assert "editing " not in fields[16] and "ignored" not in fields[17]
long_word = "a" * 509 + "字"
edge, _ = events(mirror, ["tab", "edit commit " + long_word, "edit commit x",
                          "resize 320 420", "edit move 0", "edit extend 512", "edit cut"], [0] * 8)
assert "editing 1 512 512 0 0 " + long_word in edge[2] and edge[3].count(long_word) == 4
assert "editing 1 0 0 0 0 \n" in edge[7]
session = [producer, "--live", str(len(mirror))]
prefix = mirror + "tab\nedit commit 字\n".encode()
good = invoke(session, prefix).stdout
for bad in ["edit move 1", "edit extend 4", "edit preedit 2 字", "place 50,100 1 3",
            "place 50,230 0 0", "edit unknown"]:
    result = subprocess.run(session, input=prefix + (bad + "\n").encode(), capture_output=True, timeout=5)
    assert result.returncode == 2 and b"invalid:" in result.stderr and result.stdout == good, bad
for invalid, error in [(b"editing 1 0 1 0 0 ", b"invalid editor offsets"),
                       (b"editing 1 0 0 0 1 ", b"invalid composition"),
                       (b"editing 1 0 0 0 0 x", b"field value mismatch")]:
    invoke([painter], good.replace(b"editing 1 3 3 0 0 ", invalid), error)
print("PASS shared fields, preedit isolation, selection, 512-byte limit and invalid UTF-8 offsets")

# A committed replacement is one reversible edit, even when it replaces a
# backwards selection. The shared signal has one timeline across focus changes.
commands = ["tab", "edit commit 你好", "edit extend 0", "edit preedit 2 ni",
            "edit undo", "edit commit 你", "tab", "edit undo", "edit redo",
            "edit undo", "edit preedit 1 x", "edit cancel", "edit redo", "edit undo",
            "edit commit 新", "edit redo", "50,240 50,240", "tab", "edit undo"]
history, _ = events(mirror, commands, [0] * (len(commands) + 1))
assert "editing 1 6 0 2 2 ni你好\n" in history[5] and "dirty " not in history[5]
assert "editing 2 6 0 0 0 你好\n" in history[8]
for i in (9, 13):
    assert "editing 2 3 3 0 0 你\n" in history[i]
assert "Result • 新\n" in history[16] and "dirty " not in history[16]
assert "editing 1 0 0 0 0 \n" in history[-1] and "dirty " not in history[-1]
# Run beyond the offscreen checker's 65-frame limit in the live producer.
bounded = invoke(session, mirror + b"tab\n" + b"edit commit a\n" * 101
                 + b"edit undo\n" * 101 + b"edit redo\n" * 101).stdout.split(b"\nend\n")[:-1]
assert len(bounded) == 305 and b"editing 1 1 1 0 0 a\n" in bounded[203]
assert b"dirty " not in bounded[203] and b"dirty " not in bounded[-1]
assert b"editing 1 101 101 0 0 " + b"a" * 101 + b"\n" in bounded[-1]
print("PASS 100-step text history, mirrored selection, IME isolation, branching and explicit clear")

tasks = bundle("tasks")
add_task = "310,100 310,100"
# Enter only targets a unique push action on the current screen. A failed
# submit preserves the selection, history, counts and the next task ID.
empty = "Enter a task before adding it."
limit = "Use one line of up to 512 UTF-8 bytes."
full = "List full. Remove a task and try again."
commands = ["tab", "edit commit    ", "edit select", "edit submit", "resize 320 420",
            "resize 600 420", "edit commit 中文", "edit undo", "edit redo",
            "edit preedit 2 ni", "edit submit", "edit cancel", "edit submit", "edit undo",
            "edit commit  more ", "edit submit", "tab", "tab", "edit commit 中文",
            "edit submit", "edit undo"]
forms, _ = events(tasks, commands, [0] * (len(commands) + 1))
assert "invalid-field 44 82 252 44 2 value" in forms[4] and "invalid-field" not in forms[7]
assert "dirty 44 82 252 44" in forms[4]
assert empty in forms[4] and "editing 2 0 3 0 0    \n" in forms[4]
assert "dirty 0 0 600 72" in forms[4] and empty in forms[5] and empty in forms[6]
assert empty not in forms[7] and "dirty 0 0 600 72" in forms[7]
assert "editing 2 0 3 0 0    \n" in forms[8] and "2 value 中文\n" in forms[9]
assert "editing 2 6 6 2 2 ni中文" in forms[11] and "dirty " not in forms[11]
assert "editing 2 0 0 0 0 \n" in forms[13] and "#1  中文\n" in forms[13]
assert "dirty " not in forms[14] and "2 hint New task" in forms[14]
assert "#2  more\n" in forms[16] and "2 open" in forms[16]
assert "editing 5 6 6 0 0 中文" in forms[20] and "dirty " not in forms[20]
assert "#2  more" not in forms[20] and "#2  more" in forms[21]
ambiguous = tasks.replace(b"A 0 5 clear query", b"A 0 5 push tasks draft")
multi, _ = events(ambiguous, ["tab", "edit commit first", "edit submit", add_task], [0] * 5)
assert "0 open" in multi[3] and "dirty " not in multi[3] and "#1  first" in multi[4]
rejected, _ = events(mirror, ["tab", "edit commit A", "edit commit B", "edit undo",
                              "edit reject", "edit commit " + long_word, "edit redo"], [0] * 8)
assert all(limit in frame and "editing 1 1 1 0 0 A\n" in frame for frame in rejected[5:7])
assert limit not in rejected[7] and "Result • AB\n" in rejected[7]
print("PASS unique Enter submission, IME guard, correction, retry, selection and preserved redo")

created, _ = events(tasks, [add_task, "edit commit 中文", add_task], [0] * 4)
assert empty in created[1] and "0 open" in created[1] and "editing 2 " in created[1]
assert "1 open" in created[3] and "#1  中文" in created[3] and "2 hint New task" in created[3]
search = ["place 80,150 0 0", "edit preedit 5 10000", "edit commit 10000", "310,152 310,152",
          "place 80,100 0 0", "edit commit Full", add_task, "edit undo", "edit redo", "edit submit"]
stream = invoke([producer, "--live", str(len(tasks)), "--demo-rows=10000"],
                tasks + "".join(cmd + "\n" for cmd in search).encode()).stdout
results = stream.decode().split("\nend\n")[:-1]
assert [r.count("  Task ") for r in results] == [4, 4, 4, 1, 4, 4, 4, 4, 4, 4, 4]
assert "editing 5 0 0 5 5 10000" in results[2] and "#10000  Task 10000" in results[3]
# A single filtered match cannot move either way, despite 9,999 hidden rows.
assert results[3].count("#E6E9F2") == 2 and results[4].count("#E6E9F2") == 1
assert full in results[7] and full not in results[8] and "2 hint New task" in results[8]
assert full in results[-1] and "2 value Full" in results[-1] and "10000 open" in results[-1]
invoke([painter, "--check"], stream)
print("PASS empty/full draft handling and live filtering of 10,000 rows only on commit")


for binary in (producer, painter):
    dynamic = subprocess.check_output(["readelf", "-d", binary])
    assert all(lib not in dynamic for lib in (b"libSDL", b"libcairo", b"libpango", b"libsqlite"))
symbols = subprocess.check_output(["nm", "-C", painter])
assert b"rattle_native::desktop::drawing::software::Renderer" in symbols
assert b"rattle_native::Runtime" not in symbols
print("PASS Rattle producer and drawing-only host dependency checks")
