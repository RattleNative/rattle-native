"""Measure cumulative search latency in independent, read-only window sessions."""
from itertools import permutations
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_window import Session, benchmark


MODES = ("default", "second", "adaptive")
ORDERS = tuple(permutations(MODES))
SHORT = (("cold", "地"), ("warm", "圖"), ("third", "地圖"))
WORKLOADS = {
    "one": SHORT[:1],
    "two": SHORT[:2],
    "three": SHORT,
    "indexed": (("fts1", "book 0010"), ("fts2", "book 0020"), ("fts3", "book 0030")),
}


def schedule(rounds):
    if not 6 <= rounds <= 48 or rounds % len(ORDERS):
        raise ValueError("expected a multiple of six rounds from 6 to 48")
    names = tuple(WORKLOADS)
    for trial in range(rounds):
        # Rotate the workloads. Each workload sees all six launch orders.
        offset = trial % len(names)
        for name in names[offset:] + names[:offset]:
            for mode in ORDERS[(trial + names.index(name)) % len(ORDERS)]:
                yield trial, mode, name


class FrequencySession(Session):
    def searches(self):
        for case, term in WORKLOADS[self.workload]:
            self.search(case, term, count=100)


def summarize(rows, rounds):
    expected = [(trial, mode, name, case) for trial, mode, name in schedule(rounds)
                for case, _ in WORKLOADS[name]]
    assert [(int(r["trial"]), r["mode"], r["workload"], r["case"]) for r in rows] == expected
    result = {}
    for name, steps in WORKLOADS.items():
        details = {}
        totals = {}
        for mode in MODES:
            group = [r for r in rows if r["workload"] == name and r["mode"] == mode]
            n = len(steps)
            # Sum each window first. The medians of individual steps are not additive.
            totals[mode] = [sum(float(r["present_ms"]) for r in group[i:i+n])
                            for i in range(0, len(group), n)]
            final = group[n-1::n]
            metrics = ("producer_kib", "growth_kib", "host_kib")
            details[mode] = dict(
                total_ms=round(median(totals[mode]), 3),
                step_ms={case: round(median(float(r["present_ms"]) for r in group[i::n]), 3)
                         for i, (case, _) in enumerate(steps)},
                final={col: median(float(r[col]) for r in final) for col in metrics})
        for mode in MODES[1:]:
            delta = [a - b for a, b in zip(totals[mode], totals["default"], strict=True)]
            details[mode].update(paired_delta_ms=round(median(delta), 3),
                                 faster_than_default=sum(v < 0 for v in delta))
        result[name] = details
    return result


if __name__ == "__main__":
    fixtures, run = map(Path, sys.argv[1:3])
    rounds = int(sys.argv[3])
    benchmark(fixtures, run, rounds, list(schedule(rounds)), FrequencySession, summarize, workloads=True)
