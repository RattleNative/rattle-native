"""Check the same styled task bundle through layout, events and incremental painting."""
from pathlib import Path
import re
import subprocess
import sys

run = Path(sys.argv[1])
data = (run / "inbox.pair").read_bytes()
assert data.count(b"RSH6 2 Project inbox\n") == 2
assert data.count(b"Y @queue gap=12\n") == data.count(b"Y item padding=4 radius=14\n") == 2


def replay(*events, bundle=data, count=10000, local=False):
    commands = "".join(e + "\n" for e in events).encode()
    options = [f"--demo-rows={count}"] if count else []
    if local:
        options.append("--scroll-area=queue")
    result = subprocess.check_output([run / "software", "--live", str(len(bundle)), "--theme-pair", *options],
                                     input=bundle + commands, timeout=25)
    frames = result.decode().split("\nend\n")[:-1]
    assert len(frames) == len(events) + 1
    checked = subprocess.run([run / "rattle-frame", "--check"], input=result, capture_output=True,
                             timeout=60, check=True)
    assert len(checked.stderr.splitlines()) == len(frames)
    return frames


def tasks(frame):
    return [(int(task), int(y)) for y, task in re.findall(
        r"^text \d+ (-?\d+) .* Task (\d+)$", frame, re.M)]


# A 44 px control has 4 px padding on each side and a 12 px row gap.
# Scan all task positions independently, including clipped rows at both edges.
steps = [206, 1, 43, 1, 19, 4096, 3881, 1953]
frames = replay(*(f"scroll {step}" for step in steps), "end", "resize 768 420", "resize 600 420")
offset = 0
for step, frame in zip([0, *steps], frames[:len(steps) + 1], strict=True):
    offset += step
    expected = [(i + 1, y) for i in range(10000) if (y := 282 + i * 64 - offset) < 420 and y + 44 > 72]
    assert tasks(frame) == expected, (offset, tasks(frame), expected)
    assert frame.count(" Remove") == len(expected)
assert tasks(frames[-3]) == tasks(frames[-2]) == tasks(frames[-1])
assert tasks(frames[-1])[-1] == (10000, 340)
frames = replay("scroll 3406", "resize 320 420", "resize 768 420", "resize 600 420")
assert all(tasks(frame)[0] == (51, 76) for frame in frames[1:])
assert tasks(frames[2])[1] == (52, 192)
print("PASS 10,000 styled rows, independent clipping scan, stacked actions and sidebar resize anchors")

frames = replay("55,300 55,300", "56,326 56,326", "100,336 100,336", "100,300 100,300",
                "410,360 410,360", "theme toggle", "backtab", "activate")
assert all("dirty " not in frame for frame in frames[1:4])
assert re.findall(r"^dirty .*$", frames[4], re.M) == ["dirty 52 238 496 32", "dirty 56 282 310 44"]
assert "9999 open   •   1 completed" in frames[4] and "☑  Task 1" in frames[4]
assert tasks(frames[5])[:2] == [(2, 282), (1, 346)]
assert "dark\n" in frames[6] and tasks(frames[5]) == tasks(frames[6])
assert "☑  Task 2" in frames[8] and "2 completed" in frames[8]
print("PASS item padding and gaps miss, toggle damages only count and cell, focus follows a reordered ID")

frames = replay("place 80,150 0 0", "edit preedit 5 10000", "edit commit 10000",
                "place 80,210 0 0", "edit commit 站會 10000", "edit submit",
                "500,300 500,300", "place 80,210 12 12", "edit submit",
                "400,100 400,100", "resize 768 420", "121,160 121,160", "theme toggle")
assert tasks(frames[2]) == tasks(frames[0]) and tasks(frames[3]) == [(10000, 282)]
assert "List full." in frames[6] and "value 站會 10000" in frames[6]
assert "9999 open" in frames[7] and not tasks(frames[7])
assert "☐  站會 10000" in frames[9] and "hint New task" in frames[9]
assert "10000 open" in frames[10] and " All tasks" in frames[11]
assert " WORKSPACE" in frames[12] and "value 10000" in frames[12]
assert "☐  站會 10000" in frames[-1] and "dark\n" in frames[-1]
print("PASS IME filtering, full draft retention, filtered delete and retry, navigation and live palette")

# Styling the row background must not change the buttons. Check a very
# tall containing card, including the lower rounded edge at end of scroll.
custom = data.replace(b"Y item padding=4", b"Y item bg=#FEDCBA padding=4").replace(
    b"Y @queue gap=12", b"Y @queue gap=96")
frames = replay("resize 320 420", "end", "theme toggle", bundle=custom)
assert "fill 52 278 496 52 #FEDCBA 14" in frames[0]
assert tasks(frames[-1])[-1] == (10000, 288) and "#FEDCBA 14" in frames[-1]
assert "☐  First" in replay("place 80,210 0 0", "edit commit First", "edit submit", count=0)[-1]
print("PASS custom row fill, large scroll extent and ordinary empty-list startup")

# The shell stays put. Only the list, including its thumb, needs repainting.
clip = "52 278 496 110"
events = ["wheel 80,150 48", "wheel 51,300 48", "wheel 548,300 48", "wheel 80,388 48",
          "wheel 52,278 48", "wheel 547,387 -48", "pagedown", "pageup", "end", "end", "home"]
frames = replay(*events, local=True)
for frame, offset in zip(frames, [0, 0, 0, 0, 0, 48, 0, 86, 0, 639878, 639878, 0], strict=True):
    before, rows = frame.split(f"clip {clip}\n")
    assert "field 52 142 408 40" in before and "field 52 190 408 40" in before
    assert "10000 open" in before and "Task " not in before
    assert tasks(rows) == [(i + 1, y) for i in range(10000)
                           if (y := 282 + i * 64 - offset) < 388 and y + 44 > 278]
for i, frame in enumerate(frames[1:], 1):
    assert re.findall(r"^dirty (.*)$", frame, re.M) == ([] if i in (1, 2, 3, 4, 10) else [clip])
print("PASS isolated wheel bounds, paging, stable shell, independent scan and list-only damage")

frames = replay("scroll 24", "100,277 100,277", "100,278 100,278",
                "100,388 100,388", "100,387 100,387", "press 100,300", "scroll 48", "release 100,300",
                local=True)
assert "dirty " not in frames[2] and "dirty " not in frames[4]
assert "dirty 56 278 304 24" in frames[3] and "☑  Task 1" in frames[3]
assert "dirty 56 386 304 2" in frames[5] and "☑  Task 3" in frames[5]
assert "2 completed" in frames[-1] and "☐  Task 2" in frames[-1]
print("PASS clipped first and last hit pixels, clipped damage and cancelled press during scroll")

frames = replay("scroll 3200", "resize 320 420", "resize 900 600", "theme toggle",
                "end", "resize 900 420", "resize 600 420", "place 80,150 0 0",
                "edit preedit 5 10000", "edit commit 10000", "500,300 500,300",
                "place 80,210 0 0", "edit commit 站會 10000", "edit submit",
                "400,100 400,100", "150,100 150,100", local=True)
assert [tasks(f)[0] for f in frames[1:5]] == [(51, 282), (51, 282), (51, 230), (51, 230)]
assert " WORKSPACE" in frames[5] and "clip 271 226 551 342" in frames[5]
assert [tasks(f)[-1] for f in frames[5:10]] == [(10000, 520)] + [(10000, 340)] * 4
assert tasks(frames[10]) == [(10000, 282)] and not tasks(frames[11])
assert "☐  站會 10000" in frames[14] and " All tasks" in frames[15] and "clip " not in frames[15]
assert "☐  站會 10000" in frames[16]
frames = replay("backtab", "home", "backtab", "backtab", "activate", "tab", "tab", "tab", local=True)
assert tasks(frames[1])[-1][0] == 10000 and tasks(frames[2])[0][0] == 1
assert "☑  Task 10000" in frames[5] and tasks(frames[-1])[-1][0] == 10000
assert "☐  First" in replay("place 80,210 0 0", "edit commit First", "edit submit", local=True, count=0)[-1]
print("PASS scroll area resize anchors, pinned IME and draft, navigation and keyboard reveal")

for options, bundle, message in [
    (["--scroll-area=missing"], data, b"expected initial list key"),
    (["--scroll-area=add"], data, b"expected initial list key"),
    (["--scroll-area=queue"] * 2, data, b"duplicate scroll area"),
    (["--scroll-area=queue"], data.replace(b"Y item padding=4", b"Y item padding=48"), b"does not fit"),
]:
    bad = subprocess.run([run / "software", "--live", str(len(bundle)), "--theme-pair", *options],
                         input=bundle, capture_output=True, timeout=5)
    assert bad.returncode and not bad.stdout and message in bad.stderr, bad.stderr
print("PASS invalid scroll keys, repeated options and insufficient viewport fail before drawing")
