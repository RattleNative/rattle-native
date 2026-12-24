"""Independent virtual lists, keyed restoration and disjoint software clips."""
from pathlib import Path
import re
import subprocess
import sys

run = Path(sys.argv[1])
data = (run / "streams.pair").read_bytes()
assert data.count(b"overflow-y=auto") == 4
left, right = "52 178 234 210", "314 186 234 202"


def replay(*events, bundle=data, seed=True):
    args = [run / "software", "--live", str(len(bundle)), "--theme-pair"]
    if seed:
        args.append("--demo-rows=10000")
    stream = subprocess.check_output(args, input=bundle + "".join(e+"\n" for e in events).encode(), timeout=15)
    frames = stream.decode().split("\nend\n")[:-1]
    assert len(frames) == len(events) + 1
    checked = subprocess.run([run / "rattle-frame", "--check"], input=stream, capture_output=True, timeout=40)
    assert not checked.returncode and len(checked.stderr.splitlines()) == len(frames), checked.stderr
    return frames


def rows(frame):
    return [[int(i) for i in re.findall(r" Task (\d+)$", region, re.M)] for region in frame.split("\nclip ")[1:]]


def dirty(frame):
    return re.findall(r"^dirty (.*)$", frame, re.M)


frames = replay("100,200 100,200", "wheel 100,220 120", "wheel 400,220 60", "wheel 300,220 60",
                "100,100 100,100", "300,200 300,200", "resize 320 420", "resize 600 420",
                "place 360,150 0 0", "edit preedit 5 10000", "edit commit 10000", "theme toggle",
                "100,100 100,100", "300,200 300,200")
assert frames[1].count("☑  Task 1\n") == 2
assert dirty(frames[1]) == ["56 182 218 44", "318 190 218 44"]
assert [dirty(f) for f in frames[2:5]] == [[left], [right], []]
assert rows(frames[2]) == [[3, 4, 5, 6], [1, 2, 3, 4]]
assert "9999 open" in frames[5] and rows(frames[5]) == []
assert all(rows(frames[i]) == [[3, 4, 5, 6], [2, 3, 4, 5]] for i in [3, 4, 6, 7, 8, 9, 10])
assert dirty(frames[11]) == ["314 138 234 40", right]
assert all(rows(frames[i]) == [[3, 4, 5, 6], [10000]] for i in [11, 12, 14])
print("PASS two lists share updates, route wheel and IME independently, restore both keys on return")

# A wheel chooses the page target when no cell has focus. Resizing while
# away keeps the left intra-row offset and the right bottom anchor.
frames = replay("wheel 420,200 120", "end", "wheel 120,200 48", "pagedown",
                "100,100 100,100", "resize 900 600", "300,310 300,310")
assert [dirty(f) for f in frames[1:5]] == [[right], [right], [left], [left]]
assert rows(frames[4]) == [[5, 6, 7, 8], [9997, 9998, 9999, 10000]]
assert rows(frames[7]) == [list(range(5, 12)), list(range(9994, 10001))]
frames = replay("backtab", "wheel 100,200 120", "home", "activate", "pageup", "backtab")
assert rows(frames[1])[1][-1] == 10000 and rows(frames[2])[0][0] == 3
assert rows(frames[3]) == [[3, 4, 5, 6], [1, 2, 3, 4]]
assert "☑  Task 10000" in frames[4] and rows(frames[4])[0][0] == 3
assert rows(frames[6])[1][-1] == 9999
assert replay("place 280,100 0 0", "edit commit First", "edit submit", seed=False)[-1].count("☐  First") == 2
print("PASS wheel, keyboard focus, resize while away, offscreen activation and empty-list submission")

stacked = data.replace(b"Y @__tw2 gap=12", b"Y @__tw2 display=grid grid-cols=1 gap=12").replace(
    b"Y @all gap=8", b"Y @all height=80 gap=8")
frames = replay("wheel 100,220 60", "wheel 100,350 120", bundle=stacked)
assert dirty(frames[1]) == ["52 178 496 80"]
assert dirty(frames[2]) == ["52 334 496 54"]
assert rows(frames[2]) == [[2, 3], [3]]
print("PASS stacked fixed and fill-height lists have disjoint damage")

for bundle, message in [
    (data.replace(b"Y @all gap=8 overflow-y=auto", b"Y @all gap=8"), b"mixed scroll lists"),
    (data.replace(b"overflow-y=auto", b"overflow-y=always"), b"style rule"),
    (data.replace(b"Y @all gap=8", b"Y @all height=20 gap=8"), b"does not fit"),
]:
    bad = subprocess.run([run / "software", "--theme-pair"], input=bundle, capture_output=True, timeout=5)
    assert bad.returncode and not bad.stdout and message in bad.stderr, bad.stderr
overlap = (frames[0].replace("clip 52 334", "clip 52 256") + "\nend\n").encode()
bad = subprocess.run([run / "rattle-frame", "--check"], input=overlap, capture_output=True, timeout=5)
assert bad.returncode and b"overlapping" in bad.stderr, bad.stderr
print("PASS mixed modes, invalid overflow, undersized areas and overlapping clips rejected")
