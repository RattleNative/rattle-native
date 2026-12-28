"""Compare indexed, full-sort and bounded match-only first searches."""
from contextlib import closing
from itertools import permutations, product
import json
from pathlib import Path
import sqlite3
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_cold import inputs
from cache_pressure import DENSE_VARIANTS, SCAN_LIMIT_NS, launch, paired
from cache_scan import SELECT, measurement, stage
from cache_sweep import quiet
from cache_worker import replace_once
from latency_driver import devices, verify_output


VARIANTS = ("index", "sort", "match")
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


def cases(rounds, *, dense=False):
    orders = tuple(permutations(DENSE_VARIANTS if dense else VARIANTS))
    if rounds != len(orders):
        raise ValueError("expected six rounds, one per reader order")
    for trial, order in enumerate(orders):
        for profile, level in (CASES if trial % 2 == 0 else reversed(CASES)):
            for variant in order:
                yield trial, profile, level, ("dense-" if dense else "raw-") + variant


def summarize(groups, rounds, *, dense=False):
    variants = DENSE_VARIANTS if dense else VARIANTS
    prefix = "dense-" if dense else "raw-"
    candidate = variants[-1]
    plan = list(cases(rounds, dense=dense))
    assert [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups] == plan
    data = dict(zip(plan, map(measurement, groups), strict=True))
    result = {}
    for profile, level in CASES:
        rows = [{v: data[t, profile, level, prefix + v] for v in variants} for t in range(rounds)]
        missed = {v: [t for t, row in enumerate(rows) if row[v] is None] for v in variants}
        summary = dict(missed_rounds=missed)
        if not any(missed.values()):
            for baseline in variants[:-1]:
                values = paired([dict(off=r[baseline], on=r[candidate]) for r in rows])
                summary[baseline] = values["off"]
                summary[candidate] = values["on"]
                summary[candidate + "_minus_" + baseline] = values["on_minus_off"]
        result[profile + ("_limited" if level == "timed" else "_open")] = summary
    return result


def benchmark(source, run, rounds, *, bitmap=None):
    verify_output(run)
    dense = bitmap is not None
    plan = list(cases(rounds, dense=dense))
    if "workingset_refault_file " not in Path("/sys/fs/cgroup/memory.stat").read_text():
        raise RuntimeError("expected cgroup v2 file refault counters")
    report = stage(source, run, match_only=match_only, bitmap=bitmap)
    db = source / "short/viewer/table/books.sqlite3"
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        scan = [r[3] for r in conn.execute("EXPLAIN QUERY PLAN " + UNORDERED)]
        assert scan == ["SCAN records"], scan
        report["plans"]["match"] = scan
        if dense:
            assert conn.execute("SELECT count(*) FROM records WHERE f0_author='Ada'").fetchone() == (report["rows"],)
            report["plans"]["bitmap"] = scan
            report["plans"]["page"] = [r[3] for r in conn.execute(
                "EXPLAIN QUERY PLAN " + SELECT + " WHERE position IN (" + ",".join("?" * 24)
                + ") ORDER BY position", tuple(range(24)))]
            assert len(report["plans"]["page"]) == 1 and "USING INDEX records_position" in report["plans"]["page"][0]
    groups = []
    for start in range(0, len(plan), len(VARIANTS)):
        samples = quiet(300)
        (run / f"load-{start // len(VARIANTS)}.json").write_text(json.dumps(samples) + "\n")
        with devices(run):
            for i in range(start, start + len(VARIANTS)):
                groups.append(launch(run, i, plan[i]))
                print("PASS", *plan[i], flush=True)
    assert inputs(source) == report["inputs"]
    report.update(rounds=rounds, limited_deadline_ms=SCAN_LIMIT_NS // 1000000, profiles=summarize(groups, rounds, dense=dense))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
