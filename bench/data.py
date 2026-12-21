"""The benchmark never opens the user's data directory."""
from pathlib import Path
import subprocess
import sys
import tempfile
from scroll import snapshot

print("mode,rows,operation,p50_us,p95_us", flush=True)
for count in (1_000, 10_000):
    for mode in sys.argv[2:]:
        with tempfile.TemporaryDirectory(prefix="rsh-list-") as root:
            snapshot(Path(root), count)
            subprocess.run(["out/list-bench", sys.argv[1], root, mode], check=True)
