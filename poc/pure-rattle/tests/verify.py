"""Check compositor screenshots, the app's presentation log and linkage evidence."""
from pathlib import Path
import subprocess
import sys

run = Path(sys.argv[1])
log = (run / "app.log").read_text().splitlines()
first_click = log.index("ignored")
assert first_click > 0
assert set(log[:first_click]) == {"present 0 0 600 420 count=0"}
assert log[first_click:] == [
    "ignored",
    "present 74 168 452 114 count=1",
    "present 74 168 452 114 count=2",
    "exit 0",
], log


def pixels(name):
    path = run / f"{name}.png"
    assert subprocess.check_output(["magick", "identify", "-format", "%wx%h", path]) == b"600x420"
    return subprocess.check_output(["magick", path, "-depth", "8", "RGB:-"])


zero, outside, one, two = map(pixels, ("zero", "outside", "one", "two"))
assert zero == outside, "Outside click changed pixels"
print("Outside click changed 0 pixels")
for step, before, after in [(1, zero, one), (2, one, two)]:
    changed = 0
    for index in range(0, len(before), 3):
        if before[index:index + 3] != after[index:index + 3]:
            y, x = divmod(index // 3, 600)
            assert 74 <= x < 526 and 168 <= y < 282, (step, x, y)
            changed += 1
    assert changed > 0, f"Click {step} did not change pixels"
    print(f"Click {step} changed {changed} pixels, all within the counter")

imports = (run / "imports.txt").read_text().split()
for name in ("SDL_UpdateWindowSurfaceRects", "pango_cairo_show_layout", "cairo_clip", "desktop_wait"):
    assert name in imports, name
symbols = (run / "symbols.txt").read_text()
assert "desktop::draw" in symbols
for marker in ("__rust_", " _RIN", "antt_", "rattle_native::", "rsh::"):
    assert marker not in symbols, marker
for file in ("dynamic.txt", "loaded.txt", "image.map"):
    text = (run / file).read_text()
    for marker in ("librust", "libstd-", "libantt", "librattle_native", "librsh", ".rlib"):
        assert marker not in text, (marker, file)
print("Found Rattle and C ABI calls. No known Rust runtime or AnTT markers found.")
