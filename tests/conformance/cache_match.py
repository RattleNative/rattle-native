"""Compare indexed, full-sort and bounded match-only first searches."""
from contextlib import closing
from itertools import permutations, product
import json
from pathlib import Path
import sqlite3
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_cold import inputs
from cache_pressure import SCAN_LIMIT_NS, launch, paired
from cache_scan import SELECT, measurement, stage
from cache_sweep import quiet
from cache_worker import replace_once
from latency_driver import devices, verify_output


VARIANTS = ("index", "sort", "match")
ORDERS = tuple(permutations(VARIANTS))
CASES = tuple(product(("two", "four"), ("timed", "open")))
UNORDERED = SELECT.replace(" FROM records", ",position FROM records NOT INDEXED")
HOOK = """        if adaptive {
            if let Some(result) = self.scan_hits(query, capacity, layout, || cancelled())? {
                eprintln!("text cache limit {}", LIMIT);
                self.next_cache = CacheHint::Rejected;
                self.text_cache = TextCache::Off;
                return Ok(result);
            }
        }
"""


def match_only(text):
    marker = "        let mut pending = Some(Storage::new(layout));"
    return replace_once(text, marker, HOOK + marker) + Path(__file__).with_suffix(".rt").read_text()


def cases(rounds):
    if rounds != len(ORDERS):
        raise ValueError("expected six rounds, one per reader order")
    for trial, order in enumerate(ORDERS):
        for profile, level in (CASES if trial % 2 == 0 else reversed(CASES)):
            for variant in order:
                yield trial, profile, level, "raw-" + variant


def summarize(groups, rounds):
    plan = list(cases(rounds))
    assert [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups] == plan
    data = dict(zip(plan, map(measurement, groups), strict=True))
    result = {}
    for profile, level in CASES:
        rows = [{v: data[t, profile, level, "raw-" + v] for v in VARIANTS} for t in range(rounds)]
        missed = {v: [t for t, row in enumerate(rows) if row[v] is None] for v in VARIANTS}
        summary = dict(missed_rounds=missed)
        if not any(missed.values()):
            for baseline in ("index", "sort"):
                values = paired([dict(off=r[baseline], on=r["match"]) for r in rows])
                summary[baseline] = values["off"]
                summary["match"] = values["on"]
                summary["match_minus_" + baseline] = values["on_minus_off"]
        result[profile + ("_limited" if level == "timed" else "_open")] = summary
    return result


def benchmark(source, run, rounds):
    verify_output(run)
    plan = list(cases(rounds))
    if "workingset_refault_file " not in Path("/sys/fs/cgroup/memory.stat").read_text():
        raise RuntimeError("expected cgroup v2 file refault counters")
    report = stage(source, run, match_only=match_only)
    db = source / "short/viewer/table/books.sqlite3"
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        scan = [r[3] for r in conn.execute("EXPLAIN QUERY PLAN " + UNORDERED)]
        assert scan == ["SCAN records"], scan
        report["plans"]["match"] = scan
    groups = []
    for start in range(0, len(plan), len(VARIANTS)):
        samples = quiet(300)
        (run / f"load-{start // len(VARIANTS)}.json").write_text(json.dumps(samples) + "\n")
        with devices(run):
            for i in range(start, start + len(VARIANTS)):
                groups.append(launch(run, i, plan[i]))
                print("PASS", *plan[i], flush=True)
    assert inputs(source) == report["inputs"]
    report.update(rounds=rounds, limited_deadline_ms=SCAN_LIMIT_NS // 1000000, profiles=summarize(groups, rounds))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
