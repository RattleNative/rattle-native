"""Check independent layout coordinates, painted text and real hit boundaries."""
from pathlib import Path
import re
import subprocess
import sys

run = Path(sys.argv[1])
producer, painter = run / "software", run / "rattle-frame"


def draw(data, *events, options=()):
    requests = "".join(event + "\n" for event in events).encode()
    stream = subprocess.check_output([producer, "--live", str(len(data)), *options],
                                     input=data + requests, timeout=10)
    frames = stream.decode().split("\nend\n")[:-1]
    assert len(frames) == len(events) + 1
    pixels = subprocess.run([painter, "--check"], input=stream, capture_output=True,
                            timeout=30, check=True).stdout.split(b"\n", 3)[3]
    return frames, pixels


def row(styles, *children):
    rules = [f"Y @group {styles}"] if styles else []
    rules += [f"Y @c{i} {props}" for i, props in enumerate(children, 2) if props]
    ids = range(2, len(children) + 2)
    lines = ["RSH6 1 Row", *rules, "K 1 group", *(f"K {i} c{i}" for i in ids),
             "N R", *(f"N T Label{i}" for i in ids),
             "S 1:0:0 " + " ".join(f"{i}:1:{i-1}" for i in ids)]
    return ("\n".join(lines) + "\n").encode()


def boxes(styles, *children):
    frame = draw(row(styles, *children))[0][0]
    return [tuple(map(int, match)) for match in re.findall(
        r"^text (\d+) (\d+) (\d+) (\d+) .* Label\d+$", frame, re.M)]


# The available width at 600 is 512. Keep legacy rounding for unconstrained
# rows. For constrained rows redistribute excess, including a spare pixel.
assert boxes("gap=7", "", "") == [(44, 82, 252, 32), (303, 82, 252, 32)]
assert boxes("gap=8", "width=81", "", "") == [
    (44, 82, 81, 32), (133, 82, 208, 32), (349, 82, 207, 32)]
assert boxes("gap=8", "min-w=220", "max-w=92", "") == [
    (44, 82, 220, 32), (272, 82, 92, 32), (372, 82, 184, 32)]
for mode, left, right in [("start", 44, 132), ("center", 208, 296),
                          ("end", 372, 460), ("between", 44, 460)]:
    assert boxes(f"justify={mode}", "width=80", "max-w=96") == [
        (left, 82, 80, 32), (right, 82, 96, 32)]
assert boxes("justify=between gap=5", "width=71", "width=80", "width=90") == [
    (44, 82, 71, 32), (250, 82, 80, 32), (466, 82, 90, 32)]
print("PASS fixed, minimum, maximum and shared widths, rounding and horizontal distribution")

# Align an entire nested subtree, then position its child within the column.
nested = b"""RSH6 1 Nested
Y row align=end min-h=160 padding=8
Y column width=160 align=center justify=end min-h=90 padding=12
Y text width=80 text-align=end
N R
N C
N T A
S 1:0:0 2:1:1 3:2:2
"""
frames, right = draw(nested)
assert "fill 52 144 160 90 " in frames[0]
assert "text-end 92 190 80 32 " in frames[0]
_, left = draw(nested.replace(b"text-align=end", b"text-align=start"))


def ink(image):
    return [x for x in range(92, 172) for y in range(190, 222)
            if image[(y * 600 + x) * 3] < 160]


assert max(ink(left)) < 124 and min(ink(right)) > 140
narrow = row("gap=8", "width=200", "min-w=180")
fallback, image = draw(narrow, "resize 320 420")
assert "viewport " not in fallback[-1] and "dirty " not in fallback[-1]
assert image == draw(narrow)[1]
for invalid in [row("", "width=380", "min-w=180"), row("", "min-w=90 max-w=80"),
                row("", "width=80 min-w=90"), row("gap=256", "", "", "")]:
    rejected = subprocess.run([producer], input=invalid, capture_output=True, timeout=5)
    assert rejected.returncode and not rejected.stdout and rejected.stderr
print("PASS nested cross-axis alignment, text origins, narrow fallback and impossible bounds")
