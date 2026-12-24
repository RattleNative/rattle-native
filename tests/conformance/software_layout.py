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

# Distinguish zero and width bases. Respect floors, caps and locked items
# when redistributing either surplus or a deficit.
assert boxes("gap=0", "width=128 grow=1", "width=80 flex=1") == [
    (44, 82, 320, 32), (364, 82, 192, 32)]
assert boxes("gap=0", "width=160 grow=1", "flex=1 padding=16") == [
    (44, 82, 320, 32), (380, 82, 160, 56)]
assert boxes("gap=8", "width=128 max-w=180 grow=1", "flex=1", "width=80 shrink=0") == [
    (44, 82, 180, 32), (232, 82, 236, 32), (476, 82, 80, 32)]
assert boxes("gap=0", "width=320 grow=1", "width=160", "width=128 shrink=0") == [
    (44, 82, 256, 32), (300, 82, 128, 32), (428, 82, 128, 32)]
assert boxes("gap=0", "width=320 min-w=300 grow=1", "width=160", "width=128 shrink=0") == [
    (44, 82, 300, 32), (344, 82, 84, 32), (428, 82, 128, 32)]
assert boxes("flex-wrap=wrap", "width=320 grow=1", "width=240 grow=1") == [
    (44, 82, 512, 32), (44, 122, 512, 32)]
assert boxes("gap=7", "flex=1", "flex=1") == [(44, 82, 253, 32), (304, 82, 252, 32)]
print("PASS flex bases, proportional shrink, locked widths and per-line redistribution")

# Place whole spans in source order. Do not backfill holes or stretch a
# partially occupied final line. A fixed-width item still owns its track.
assert boxes("grid-cols=3 gap=8", "", "col-span=2", "col-span=full") == [
    (44, 82, 165, 32), (217, 82, 339, 32), (44, 122, 512, 32)]
assert boxes("grid-cols=3 gap=8", "col-span=2", "col-span=2", "col-span=4", "") == [
    (44, 82, 338, 32), (44, 122, 338, 32), (44, 162, 512, 32), (44, 202, 165, 32)]
assert boxes("grid-cols=2 gap=8", "width=80", "") == [
    (44, 82, 80, 32), (304, 82, 252, 32)]
assert boxes("display=grid", "", "") == [(44, 82, 512, 32), (44, 122, 512, 32)]
print("PASS grid rounding, full spans, sparse rows, track ownership and default column")

# Hidden entries are absent before allocation, including at either end.
assert boxes("grid-cols=2", "display=none col-span=2", "", "display=none", "", "display=none") == [
    (44, 82, 252, 32), (304, 82, 252, 32)]
assert boxes("justify=between", "width=80", "display=none width=900", "width=100") == [
    (44, 82, 80, 32), (456, 82, 100, 32)]
assert boxes("display=none", "", "") == []
assert boxes("display=flex grid-cols=1", "", "") == boxes("", "", "")
print("PASS hidden siblings consume no track, gap, flex basis or alignment offset")

# The last pixel fits. One more forces the second child to the next line.
assert boxes("flex-wrap=wrap", "width=252", "width=252") == [
    (44, 82, 252, 32), (304, 82, 252, 32)]
assert boxes("flex-wrap=wrap justify=end", "width=252", "width=253") == [
    (304, 82, 252, 32), (303, 122, 253, 32)]
assert boxes("flex-wrap=wrap gap=0", "min-w=180", "min-w=180", "min-w=180") == [
    (44, 82, 256, 32), (300, 82, 256, 32), (44, 114, 512, 32)]
assert boxes("flex-wrap=wrap gap=6 padding=8 justify=between",
             "width=200", "width=80", "width=250", "width=100", "width=300") == [
    (52, 90, 200, 32), (468, 90, 80, 32), (52, 128, 250, 32),
    (448, 128, 100, 32), (52, 166, 300, 32)]
assert boxes("flex-wrap=nowrap", "", "") == boxes("", "", "")
print("PASS exact wrapping threshold, per-line shares, gap, padding and distribution")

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
for invalid in [row("display=inline", ""), row("", "sm:display=grid"), row("", "md:display=flex"),
                row("grid-cols=0", ""), row("md:grid-cols=13", ""), row("lg:gap=4", ""),
                row("grid-cols=12 gap=50", ""), row("", "sm:grid-cols=2"), row("", "col-span=0"),
                row("", "sm:min-w=120 md:max-w=100"), row("", "md:padding=4"),
                row("", "grow=1 flex=1"), row("", "shrink=1"), row("", "flex=2"),
                row("", "width=300 shrink=0", "width=300 shrink=0"),
                row("flex-wrap=wrap", "width=513"), row("flex-wrap=reverse", ""),
                row("", "line-clamp=0"), row("", "line-clamp=7"), row("line-clamp=1", ""),
                row("", "flex-wrap=wrap"), row("", "width=380", "min-w=180"), row("", "min-w=90 max-w=80"),
                row("", "width=80 min-w=90"), row("gap=256", "", "", ""),
                row("", "width=1 border=#112233"), row("", "max-w=2 border=#112233")]:
    rejected = subprocess.run([producer], input=invalid, capture_output=True, timeout=5)
    assert rejected.returncode and not rejected.stdout and rejected.stderr
print("PASS nested cross-axis alignment, text origins, narrow fallback and impossible bounds")

# A field disappearing during composition loses its preedit and focus.
# It keeps the committed draft and history, including when every row hides.
collapsible = b"""RSH6 1 Inspector
Q draft ""
Y column md:display=flex display=none
N C
N I draft
N B Clear
S 1:0:0 2:1:1 3:1:2
A 0 2 clear draft
"""
frames, _ = draw(collapsible, "resize 768 420", "tab", "edit commit note", "edit preedit 2 ni",
                 "resize 767 420", "edit commit lost", "backtab", "activate", "resize 768 420",
                 "activate", "tab", "edit undo", "edit redo")
assert "editing 2 4 4 2 2 ninote" in frames[4]
assert all("field " not in f and "editing " not in f and " Clear" not in f for f in frames[5:9])
assert "value note" in frames[10] and "editing " not in frames[10]
assert "editing 2 4 4 0 0 note" in frames[11]
assert "value note" not in frames[12] and "value note" in frames[13]
print("PASS hidden editor releases composition and focus while preserving undo and redo")

# Count painted lines independently from the command height and ensure
# hidden suffixes cannot change the pixels of an ellipsized label.
label = row("", "width=120 line-clamp=2 text-align=start").replace(
    b"Label2", b"Long text " * 12 + b"End")
frames, clipped = draw(label)
assert "text-start:2 44 82 120 49 " in frames[0]
assert draw(label.replace(b"End", b"Other"))[1] == clipped
assert draw(label.replace(b"Long", b"Wide"))[1] != clipped
for y in (82, 107):
    assert any(clipped[(r * 600 + x) * 3] < 160 for r in range(y, y + 24) for x in range(44, 164))
for invalid in ("text-start:7", "text-start:0", "text-start:-1", "text-start:2:3"):
    stream = (frames[0].replace("text-start:2", invalid) + "\nend\n").encode()
    result = subprocess.run([painter, "--check"], input=stream, capture_output=True, timeout=10)
    assert result.returncode and not result.stdout
print("PASS clamped label pixels, hidden suffixes and invalid drawing commands")

# Compare host-shaped text to the actual portable widths, without assuming
# that the fonts on CI match a developer's workstation.
batch = "12 bold Draft\n14 bold Preview note\n14 bold Edit\n14 normal iii\n14 normal WWW\n"
badge, preview, edit, thin, wide = map(int, subprocess.check_output(
    [painter, "--measure"], input=batch.encode(), timeout=10).splitlines())
assert thin < wide
for bad in (b"14 normal Good\n0 normal Bad\n", b"16 medium Bad\n", b"12 bold Hello\tworld\n",
            b"14 normal Test\n" * 257):
    result = subprocess.run([painter, "--measure"], input=bad, capture_output=True, timeout=10)
    assert result.returncode and not result.stdout
data = (run / "layout.pair").read_bytes()
pair = ("--theme-pair",)
for key, w in [("status", badge + 16), ("preview", preview + 20), ("edit", max(64, edit + 20))]:
    rules = [line.split() for line in data.decode().splitlines() if line.startswith(f"Y @{key} ")]
    assert len(rules) == 2 and all(f"width={w}" in rule for rule in rules)
assert b"fit-content" not in data
print("PASS native font measurements, padding, minimums and identical theme geometry")

steps = ["resize 320 420", "tab", "edit commit 你好"]
small, _ = draw(data, *steps, options=pair)
assert "field 64 214 384 40 " in small[0] and "fill 456 217 80 34 " in small[0]
assert "field 43 214 146 40 " in small[1] and "fill 197 217 80 34 " in small[1]
assert f"fill {257 - preview} 278 {preview + 20} 40 " in small[1]
assert "dirty 43 214 146 40" in small[-1] and small[-1].count("dirty ") == 1
for x, y in [(196, 217), (197, 216), (197, 251), (277, 250)]:
    assert "value 你好" in draw(data, *steps, f"{x},{y} {x},{y}", options=pair)[0][-1]
assert "hint Note title" in draw(data, *steps, "276,250 276,250", options=pair)[0][-1]
preview_click = f"{257 - preview},278"
frames, image = draw(data, *steps, f"{preview_click} {preview_click}", "theme toggle", "276,317 276,317",
                     "resize 600 420", options=pair)
assert "Title • 你好" in frames[4] and "value 你好" in frames[-1]
assert draw(data, "tab", "edit commit 你好", "clear", "theme dark", options=pair)[1] == image
print("PASS responsive field, exact click edges, navigation and dark resize round trip")

# A multiline label above a wrapped form must not change hit or tab order
# when the draft is edited. The second line has an eight-pixel gap.
wrap = (run / "wrap.pair").read_bytes()
note = "山の旅 • A long afternoon in the mountains with wildflowers all along the trail to the river."
typing = ["tab", f"edit commit {note}"]
narrow = [*typing, "resize 320 420"]
frames, _ = draw(wrap, *typing, "backtab", "resize 320 420", "backtab", "tab", "activate",
                 "tab", "activate", options=pair)
assert "field 64 196 264 40 " in frames[0] and "fill 424 196 112 40 " in frames[0]
assert frames[2].count("dirty ") == 2 and "dirty 64 102 472 32" in frames[2]
assert "field 43 196 234 40 " in frames[4] and "fill 167 246 108 36 " in frames[4]
assert "dirty 77 244 80 40" in frames[5] and "dirty 165 244 112 40" in frames[5]
assert "frame 1 " in frames[7] and "text-start:3 43 146 234 57 " in frames[7]
assert f"Note • {note}" in frames[7] and f"value {note}" in frames[-1]
for x, y in [(157, 244), (164, 283), (165, 243), (277, 244), (165, 284)]:
    result = draw(wrap, *narrow, f"{x},{y} {x},{y}", options=pair)[0][-1]
    assert f"value {note}" in result
assert "hint Add a note" in draw(wrap, *narrow, "156,283 156,283", options=pair)[0][-1]
assert "frame 1 " in draw(wrap, *narrow, "165,244 165,244", options=pair)[0][-1]
cancelled = draw(wrap, *typing, "press 430,200", "resize 320 420", "release 170,250",
                 "resize 600 420", options=pair)
assert cancelled[1] == draw(wrap, *typing, options=pair)[1]
print("PASS wrapped keyboard navigation, resize cancellation, gap edges and full draft retention")

# The last control moves below the fold in a narrow viewport. Preserve
# logical focus and scroll it into view, then recover the wide frame.
many = row("flex-wrap=wrap gap=8", *(["width=148"] * 8)).replace(b"N T Label", b"N B Label")
many = many.replace(b"RSH6 1 Row\n", b'RSH6 1 Row\nQ draft "Saved"\n')
many += "".join(f"A 0 {slot} clear draft\n" for slot in range(1, 9)).encode()
frames, restored = draw(many, "backtab", "resize 320 420", "tab", "backtab", "resize 600 420")
assert "fill 25 366 144 40 " in frames[2] and "fill 25 84 144 40 " in frames[3]
assert restored == draw(many, "backtab")[1]
print("PASS offscreen wrapped focus reveal and wide frame restoration")

# The viewport drives both the outer grid and the Row inside each card.
# Keep a focused action across both thresholds and compare a round trip.
grid = (run / "grid.pair").read_bytes()
typed = ["tab", "edit commit 你好"]
widths = [320, 639, 640, 767, 768, 900, 768, 767, 640, 639, 320, 600]
frames, restored = draw(grid, *typed, "tab", *(f"resize {w} 420" for w in widths), options=pair)
# Input origin and width, followed by the focused button's origin and width.
positions = {
    320: (35, 286, 250, 35, 334, 250),
    639: (56, 286, 527, 56, 334, 527),
    640: (60, 234, 254, 326, 234, 254),
    767: (60, 234, 317, 389, 234, 318),
    768: (64, 210, 421, 501, 210, 203),
    900: (90, 210, 474, 580, 210, 230),
    600: (56, 286, 488, 56, 334, 488),
}
for width, frame in zip(widths, frames[4:], strict=True):
    x, y, w, bx, by, bw = positions[width]
    assert f"field {x} {y} {w} 40 " in frame and "value 你好" in frame, width
    assert f"fill {bx} {by} {bw} 40 #101C33 " in frame, width
assert "fill 60 166 520 56 " in frames[6]  # Full-width Completed at sm.
assert restored == draw(grid, *typed, "tab", options=pair)[1]
for point in ("500,220", "501,209", "704,220", "501,250", "330,240", "300,350", "501,210", "703,249"):
    result = draw(grid, *typed, "resize 768 420", f"{point} {point}", options=pair)[0][-1]
    cleared = point in ("501,210", "703,249")
    assert ("hint Add a sprint note" in result) == cleared, point
    assert ("value 你好" in result) != cleared, point
cancelled, _ = draw(grid, *typed, "press 300,350", "resize 768 420", "release 550,230",
                    "theme toggle", "backtab", "activate", options=pair)
assert "value 你好" in cancelled[-3] and "hint Add a sprint note" in cancelled[-1]
print("PASS nested grid breakpoints, span changes, focus, theme, click edges and resize cancellation")

# Two navigation surfaces share the same screens. Only one is reachable
# at a time, and neither may steal focus from the persistent draft field.
shell = (run / "shell.pair").read_bytes()
typed = ["tab", "tab", "tab", "edit commit 你好"]
sizes = [320, 639, 640, 767, 768, 767, 600]
frames, restored = draw(shell, *typed, *(f"resize {w} 420" for w in sizes), options=pair)
for width, frame in zip(sizes, frames[5:], strict=True):
    assert (" WORKSPACE\n" in frame) == (width >= 768)
    assert (" Internal\n" in frame) == (width >= 640)
    assert frame.count(" Preview\n") == frame.count(" Draft\n") == 1
    assert "value 你好" in frame and "editing 14 6 6 0 0 你好" in frame
assert "field 39 238 242 40 " in frames[5] and "field 64 242 639 40 " in frames[8]
assert "field 296 190 408 40 " in frames[9]
assert restored == draw(shell, *typed, options=pair)[1]
wide = [*typed, "resize 768 420"]
frames, _ = draw(shell, *wide, "theme toggle", "192,214 192,214", "resize 600 420",
                 "150,100 150,100", "backtab", "activate", options=pair)
assert "Update • 你好" in frames[7] and "Update • 你好" in frames[8]
assert "value 你好" in frames[9] and "hint What changed" in frames[-1]
# Old toolbar coordinates, the gap, and a press spanning a resize are inert.
frames, _ = draw(shell, *typed, "press 360,100", "resize 768 420", "release 192,214",
                 "360,100 360,100", "244,214 244,214", "tab", "tab", "resize 767 420",
                 "activate", "tab", "tab", "activate", options=pair)
assert all("frame 0 " in f and "value 你好" in f for f in frames[4:-1])
assert "Update • 你好" in frames[-1]
print("PASS shell switches navigation, releases hidden focus, preserves drafts and cancels stale clicks")
