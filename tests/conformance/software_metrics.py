"""Exercise the same bounded measurement exchange as the live SDL host."""
from pathlib import Path
import re
import select
import subprocess
import sys


def replay(run, bundle, events, *options):
    frames, batches = [], []
    producer = [run / "software", "--live", str(len(bundle)), "--metrics", *options]
    with subprocess.Popen(producer, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as proc:
        def read():
            if not select.select([proc.stdout], [], [], 10)[0]:
                raise TimeoutError("producer stalled during measurement")
            line = proc.stdout.readline()
            assert line.endswith(b"\n"), line
            return line

        try:
            for request in [bundle, *(f"{event}\n".encode() for event in events)]:
                proc.stdin.write(request)
                line = read()
                batch = b""
                if line.startswith(b"measure "):
                    count = int(line.split()[1])
                    assert 1 <= count <= 64
                    batch = line + b"".join(read() for _ in range(count))
                    heights = subprocess.check_output([run / "rattle-frame", "--heights"],
                                                      input=batch, timeout=10)
                    proc.stdin.write(heights)
                    line = read()
                batches.append(batch)
                frame = bytearray()
                while line != b"end\n":
                    assert not line.startswith(b"measure ")
                    frame.extend(line)
                    line = read()
                frames.append(bytes(frame) + line)
            proc.stdin.close()
            assert proc.wait(timeout=5) == 0
        finally:
            if proc.poll() is None:
                proc.kill()
    return frames, batches


def check(run):
    host = run / "rattle-frame"
    data = (run / "flex.pair").read_bytes()

    def verify(bundle, events, *flags):
        frames, requests = replay(run, bundle, events, *flags)
        subprocess.run([host, "--check"], input=b"".join(frames), stdout=subprocess.DEVNULL,
                       stderr=subprocess.PIPE, timeout=15, check=True)
        return [frame.decode() for frame in frames], requests

    # Widths are fixed by the layout. The text engine determines the line
    # count. A focus, pointer or theme change must not trigger new queries.
    note = "東京 • " + "A long day on the mountain trail. " * 6
    events = ["tab", f"edit commit {note}", "resize 320 420", "theme toggle", "move 12,12",
              "edit undo", "edit redo", "tab", "activate", "tab", "activate"]
    frames, batches = verify(data, events, "--theme-pair")
    assert batches[0] == "measure 1\n472 4 14 normal Entry • \n".encode()
    assert [i for i, batch in enumerate(batches) if batch] == [0, 2, 3, 6, 7, 9, 11]
    assert batches[3].startswith(b"measure 1\n234 4 14 normal ")
    assert batches[9].startswith(b"measure 1\n234 wrap 14 normal ")
    assert "text-start:4 64 200 472 19 " in frames[0]
    assert "fill 64 231 254 40 " in frames[0] and "fill 326 231 210 40 " in frames[0]
    assert "text-start:4 43 200 234 76 " in frames[3]
    assert "fill 43 288 135 40 " in frames[3] and "fill 186 288 91 40 " in frames[3]
    assert "fill 197 102 80 34 " in frames[3]
    assert "fill 43 231 135 40 " in frames[6] and "fill 43 288 135 40 " in frames[7]
    assert "frame 1 " in frames[9] and f"Entry • {note}" in frames[9]
    full = int(re.search(r"text-start:wrap 43 146 234 (\d+) ", frames[9])[1])
    assert full > 76 and f"value {note}" in frames[11]
    print("PASS measured height on edit, resize, undo, redo and navigation with cached focus and theme")

    # Verify old and new hit locations against an independent four-line height.
    for point, state in [("50,240", 0), ("43,288", 1), ("178,288", 0), ("177,327", 1)]:
        result, _ = verify(data, [*events[:3], f"{point} {point}"], "--theme-pair")
        assert f"frame {state} " in result[-1]
    print("PASS reflowed controls reject stale positions and honor half-open bounds")

    # The same two labels switch tracks as the grid changes. A new row
    # starts below the taller measured label, including the vertical gap.
    grid = b"""RSH6 1 Grid
Y row md:grid-cols=3 grid-cols=1 sm:grid-cols=2 gap=10
Y text height=auto size=14
Y @long md:col-span=2
K 2 long
N R
N T A long line of text that wraps when the width of the first track is too narrow.
N T Short
N T Next
S 1:0:0 2:1:1 3:1:2 4:1:3
"""
    frames, requests = verify(grid, ["resize 640 420", "resize 768 420", "resize 600 420"])
    for frame, batch, widths in zip(frames, requests, [(512, 512, 512), (271, 271, 271),
                                                      (450, 220, 220), (512, 512, 512)], strict=True):
        assert batch.startswith(b"measure 3\n")
        assert tuple(int(line.split()[0]) for line in batch.splitlines()[1:]) == widths
        if widths[0] != 512:
            height = int(re.search(r"text:wrap 44 82 \d+ (\d+) ", frame)[1])
            assert f"text:wrap 44 {92 + height} {widths[2]} " in frame
    print("PASS grid remeasurement at both breakpoints and row height after spanning")

    # An unavailable width in a hidden subtree cannot trigger a measurement.
    sidebar = b"""RSH6 1 Reveal
Y row display=none md:display=flex
Y text height=auto size=14
N R
N T Details
S 1:0:0 2:1:1
"""
    frames, requests = verify(sidebar, ["resize 768 420", "resize 767 420", "resize 768 420"])
    assert requests == [b"", b"measure 1\n680 wrap 14 normal Details\n"] * 2
    assert ["Details" in frame for frame in frames] == [False, True, False, True]
    print("PASS hidden subtree skips live text measurement and remeasures on reveal")

    batch = b"""RSH6 1 Auto
Y text height=auto padding=6 size=14
Y @short line-clamp=3 weight=bold
K 1 short
N T Brief
N T A  label
S 1:0:0 2:0:1
"""
    frames, requests = verify(batch, ["resize 320 420"])
    assert requests[0] == b"measure 2\n500 3 14 bold Brief\n500 wrap 14 normal A  label\n"
    assert "text:3 50 82 500 31 " in frames[0] and "text:wrap 50 121 500 31 " in frames[0]
    assert "text:3 29 82 262 31 " in frames[1]
    for bad in [b"", b"heights 10\n", b"heights 25 0\n", b"heights 25 500001\n",
                b"heights 25 25 25\n", b"heights 25 -1\n", b"heights 20 20", b"tab\n"]:
        result = subprocess.run([run / "software", "--live", str(len(batch)), "--metrics"],
                                input=batch + bad, capture_output=True, timeout=5)
        assert result.returncode and result.stdout == requests[0] and b"height reply" in result.stderr
    result = subprocess.run([run / "software"], input=batch, capture_output=True, timeout=5)
    assert result.returncode and not result.stdout and b"requires live metrics" in result.stderr
    for bad in [b"measure 0\n", b"measure 65\n", requests[0] + b"extra\n", requests[0][:-2],
                requests[0].replace(b"500", b"0"), requests[0].replace(b"wrap", b"7")]:
        result = subprocess.run([host, "--heights"], input=bad, capture_output=True, timeout=5)
        assert result.returncode and not result.stdout
    print("PASS batched label metrics, padding, whitespace and rejection of incomplete measurements")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
