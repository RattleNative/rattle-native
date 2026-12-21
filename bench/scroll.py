"""Load real, isolated Todo snapshots through the desktop runtime."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def snapshot(root, count):
    directory = root / "todo"
    directory.mkdir()
    with (directory / "tasks.rshdata").open("w", encoding="utf-8") as stream:
        print("RSH-LIST-1", count, count, file=stream)
        for i in range(1, count + 1):
            print(f"{i}\t{int(i % 4 == 0)}\tReview item {i:05}", file=stream)


if __name__ == "__main__":
    bundle, selection = sys.argv[1:]
    if selection == "demo":
        with tempfile.TemporaryDirectory(prefix="rsh-scroll-") as root:
            snapshot(Path(root), 10_000)
            print("Rattle Native demo: temporary list, edits are discarded on exit", flush=True)
            sys.exit(subprocess.call(
                ["target/release/rattle-native", "run", bundle, "--data-dir", root],
                env={**os.environ, "RSH_LIST_LIMIT": "10000"},
            ))
    modes = ["cairo"] if selection == "cairo" else ["cairo", "uncached", "vello"]
    for count in (1_000, 10_000):
        with tempfile.TemporaryDirectory(prefix="rsh-scroll-") as root:
            snapshot(Path(root), count)
            for mode in modes:
                subprocess.run(
                    ["target/release/rattle-native", "bench-scroll", bundle, "--data-dir", root, mode],
                    env={**os.environ, "RSH_LIST_LIMIT": str(count)},
                    check=True,
                )
