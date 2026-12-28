"""Compare the dense first search against the index and hit-vector readers."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_match import HOOK, benchmark
from cache_worker import replace_once


def bitmap(text):
    marker = "        let mut pending = Some(Storage::new(layout));"
    return replace_once(text, marker, HOOK + marker) + Path(__file__).with_suffix(".rt").read_text()


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]), bitmap=bitmap)
