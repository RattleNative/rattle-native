"""Build a headless Rust oracle using the artifacts reported by Cargo."""
import json
from pathlib import Path
import subprocess
import sys


def build(run, source, flags):
    result = subprocess.run([
        "cargo", "build", "--quiet", "--locked", "--offline", "-j", "1", "--lib",
        "--no-default-features", "--target-dir", run / "target",
        "--message-format=json-render-diagnostics", *flags,
    ], check=True, stdout=subprocess.PIPE)
    # Cargo 1.100 can put each dependency in its own directory. Only search
    # directories containing libraries from this build, including cache hits.
    libraries = [Path(name) for msg in map(json.loads, result.stdout.splitlines())
                 if msg["reason"] == "compiler-artifact"
                 for name in msg["filenames"] if name.endswith(".rlib")]
    runtime, = [path for path in libraries if path.name == "librattle_native.rlib"]
    search = sorted({path.parent for path in libraries if path != runtime})
    subprocess.run([
        "rustc", "--edition", "2024", source, "--extern", f"rattle_native={runtime}",
        *(f"-Ldependency={path}" for path in search), "-o", run / "reference",
    ], check=True)


if __name__ == "__main__":
    build(Path(sys.argv[1]), sys.argv[2], sys.argv[3:])
