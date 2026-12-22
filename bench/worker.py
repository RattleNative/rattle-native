"""Time a dev request including IPC and rtnc, excluding polling and rendering."""
import os
from pathlib import Path
from statistics import median
from subprocess import PIPE, Popen
from tempfile import TemporaryDirectory
from time import perf_counter

source = Path("examples/tailwind.tsx").read_text()
variants = [source, source.replace("bg-violet-100", "bg-amber-100")]


def measure(engine, path):
    times = []
    outputs = {}
    command = ["node", "tsx/cli.mjs", path, "bazel-bin/compiler/rtnc", "--worker"]
    start = perf_counter()
    with Popen(command, stdin=PIPE, stdout=PIPE, env=dict(os.environ, RTN_TS_ENGINE=engine)) as worker:
        for i in range(22):
            choice = i % 2
            path.write_text(variants[choice])
            if i:
                start = perf_counter()
            worker.stdin.write(b"build\n")
            worker.stdin.flush()
            status, length = worker.stdout.readline().split()
            data = worker.stdout.read(int(length))
            times.append((perf_counter() - start) * 1000)
            if status != b"ok" or not data.startswith(b"RSH6 "):
                raise RuntimeError(data.decode())
            if outputs.setdefault(choice, data) != data:
                raise RuntimeError("inconsistent output")
    if outputs[0] == outputs[1]:
        raise RuntimeError("style edit did not affect the bundle")
    print(f"{engine} cold {times[0]:.1f} ms, 21 edits median {median(times[1:]):.1f} ms, "
          f"range {min(times[1:]):.1f}–{max(times[1:]):.1f} ms")
    return outputs


with TemporaryDirectory(dir="out") as temp:
    file = Path(temp, "live.tsx")
    if measure("tsgo", file) != measure("tsrs", file):
        raise RuntimeError("type checkers produced different bundles")
