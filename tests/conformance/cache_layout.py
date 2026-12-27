"""Separate build-to-build shifts from the effect of releasing after overflow."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_release import experiment


ARMS = ("control", "direct", "dormant", "on", "off")
PAIRS = (("direct", "control"), ("dormant", "control"), ("direct", "dormant"),
         ("off", "control"), ("on", "off"))


def orders():
    # A Williams design for five treatments. Balance positions and the
    # immediately preceding treatment, including the reverse order.
    result = []
    for start in range(5):
        row = tuple(ARMS[(start + i) % 5] for i in (0, 1, 4, 2, 3))
        result.extend([row, row[::-1]])
    return result


def check_code(on, off):
    if not on or len(on) != len(off):
        raise ValueError("expected equal nonempty Rattle code sections")
    differences = (i for i, (a, b) in enumerate(zip(on, off, strict=True)) if a != b)
    offset = next(differences, None)
    if offset is None or (on[offset], off[offset]) != (1, 0) or next(differences, None) is not None:
        raise ValueError("expected only the true/false constant to differ in .rattle.text")
    return offset


def main():
    source, run = map(Path, sys.argv[1:3])
    rounds = int(sys.argv[3])
    if rounds not in (10, 20, 30, 40):
        raise ValueError("expected 10, 20, 30 or 40 rounds")
    offset = check_code((run / "on/code.bin").read_bytes(), (run / "off/code.bin").read_bytes())
    print(f"PASS .rattle.text differs at byte offset {offset}", flush=True)
    counts = dict.fromkeys(("retry", "over", "budget"), rounds)
    experiment(source, run, rounds, counts, orders(), PAIRS)


if __name__ == "__main__":
    main()
