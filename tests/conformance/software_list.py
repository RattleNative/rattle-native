"""Check Rattle's realized cells against an independent scan and full pixel replay."""
from pathlib import Path
import re
import subprocess
import sys

run = Path(sys.argv[1])
bundle = (run / "virtual-list.rshb").read_bytes()
producer = [run / "software", "--live", str(len(bundle))]
painter = [run / "rattle-frame", "--check"]


def replay(name, commands, count=10000):
    requests = "".join(event + "\n" for event in commands).encode()
    stream = subprocess.check_output([*producer, f"--demo-rows={count}"], input=bundle + requests,
                                     timeout=30)
    frames = stream.decode().split("\nend\n")[:-1]
    assert len(frames) == len(commands) + 1
    result = subprocess.run(painter, input=stream, capture_output=True, timeout=60, check=True)
    assert len(result.stderr.splitlines()) == len(frames)
    (run / f"{name}.draw").write_bytes(stream)
    (run / f"{name}.ppm").write_bytes(result.stdout)
    return frames, result.stdout


def rows(frame):
    return [(int(task), int(y)) for y, task in
            re.findall(r"^text \d+ (-?\d+) .* Task (\d+)$", frame, re.MULTILINE)]


def scan(frame, scroll, height=420, count=10000):
    # One summary (32 px) and an 8 px gap put the first row at y=122.
    expected = []
    for task in range(1, count + 1):
        y = 122 + (task - 1) * 52 - scroll
        if y < height and y + 44 > 72:
            expected.append((task, y))
    assert rows(frame) == expected, (scroll, rows(frame), expected)
    assert frame.count(" Remove\n") + frame.endswith(" Remove") == len(expected)


body = "dirty 0 72 600 348"
limit = 122 + 10000 * 52 - 8 + 24 - 420
frames, _ = replay("middle", ["scroll 4060"] * 64)
for i, frame in enumerate(frames):
    scan(frame, i * 4060)
    if i:
        assert body in frame and frame.count("dirty ") == 1
assert 5000 in dict(rows(frames[-1]))
print("PASS 10,000 rows: 65 virtual frames match independent visibility scans and full repaints")

events = ["home", "scroll 72", "scroll 1", "scroll 21", "pagedown", "pageup",
          "end", "end", "scroll -1", "resize 900 630", "home", "resize 600 420"]
frames, restored = replay("edges", events)
for frame, offset in zip(frames, [0, 0, 72, 73, 94, 418, 94, limit, limit, limit-1], strict=False):
    scan(frame, offset)
scan(frames[10], limit - 210, 630)
scan(frames[11], 0, 630)
scan(frames[12], 0)
assert "dirty " not in frames[1] and "dirty " not in frames[8]
assert "fill 588 388 5 24 #A9B2C7" in frames[7]
_, first = replay("top", [])
assert first == restored
partial, _ = replay("clipped", ["scroll 72", "100,71 100,71", "100,72 100,72", "100,95 100,95"])
assert "dirty " not in partial[2] and "dirty " not in partial[4]
assert "dirty 44 72 233 22" in partial[3] and "☑  Task 1\n" in partial[3]
print("PASS clipped row hit, gap, pinned header, page bounds, scroll thumb and resize round trip")

keys, _ = replay("focus-list", ["tab", "activate", "tab", "tab", "activate", "end",
                                "activate", "clear", "backtab", "pageup", "backtab", "tab",
                                "activate", "activate", "home"])
assert "9999 open   •   1 completed" in keys[2]
assert "dirty 44 82 512 32\ndirty 44 122 233 44" in keys[2]
assert "fill 378 174 85 44 #101C33" in keys[5] and rows(keys[5])[:2] == [(2, 122), (1, 174)]
assert "☑  Task 1\n" not in keys[6] and "fill 378 82 85 44 #101C33" in keys[7]
assert rows(keys[7])[:2] == [(3, 30), (1, 82)]  # two pixels of the previous row
assert "fill 471 364 85 44 #101C33" in keys[9] and "#101C33" not in keys[10]
assert "fill 378 364 85 44 #101C33" in keys[11]
assert rows(keys[13])[-1][0] == 9999 and "#101C33" not in keys[13]
assert "dirty " not in keys[14] and "9998 open   •   1 completed" in keys[15]
empty, _ = replay("empty", ["backtab", "activate", "end"], 1)
assert not rows(empty[-1]) and "0 open" in empty[-1] and "dirty " not in empty[-1]

for count in (0, 10001):
    bad = subprocess.run([*producer, f"--demo-rows={count}"], input=bundle, capture_output=True, timeout=5)
    assert bad.returncode and not bad.stdout
for delta in ("4097", "-4097", "bad"):
    bad = subprocess.run(producer, input=bundle + f"scroll {delta}\n".encode(), capture_output=True, timeout=5)
    assert bad.returncode and bad.stdout.count(b"end\n") == 1
print("PASS row identity, offscreen activation, reorder, deletion, empty list and invalid requests")

# The clip and damage are independent. The presenter must reject malformed
# geometry and --check must catch missed scroll damage even with a valid clip.
stream = (run / "clipped.draw").read_bytes()
clip = b"clip 0 72 600 348\n"
for original, replacement, error in [
    (clip, b"clip 0 72 600 349\n", b"outside viewport"),
    (clip, clip + clip, b"invalid drawing command"),
    (b"fill 44 122 233 44", b"fill 44 2147483647 233 44", b"invalid content rectangle"),
    (b"fill 44 122 233 44", b"fill 44 20 233 44", b"outside content clip"),
    (body.encode() + b"\n", b"", b"incomplete damage"),
]:
    bad = subprocess.run(painter, input=stream.replace(original, replacement, 1),
                         capture_output=True, timeout=10)
    assert bad.returncode and not bad.stdout and error in bad.stderr, bad.stderr
print("PASS invalid clips, overflow and missing scroll damage rejected")
