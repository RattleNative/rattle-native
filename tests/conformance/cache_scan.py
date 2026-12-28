"""Compare the first indexed short search with a table scan and position sort."""
from contextlib import closing
from itertools import product
import json
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_cold import inputs, instrument, measure, observe
from cache_limit import LARGE_ROWS
from cache_pressure import SCAN_LIMIT_NS, launch, paired
from cache_sweep import run_pairs, schedule
from cache_worker import replace_once
from latency_driver import verify_output
from table_paging import digest


CASES = tuple(product(("two", "four"), ("timed", "open"), ("raw", "trace")))
SELECT = "SELECT id,f0_author,f1_pages,f2_title,f3_z00 FROM records"
ORDER = " ORDER BY position"
SCAN = " NOT INDEXED" + ORDER


def compare(db):
    # Check the actual fixture, including hidden text and rows that do not match.
    plans = {}
    for name, suffix in (("index", ORDER), ("sort", SCAN)):
        plans[name] = [r[3] for r in db.execute("EXPLAIN QUERY PLAN " + SELECT + suffix)]
    assert plans["index"] == ["SCAN records USING INDEX records_position"], plans
    assert plans["sort"] == ["SCAN records", "USE TEMP B-TREE FOR ORDER BY"], plans
    rows = 0
    for a, b in zip(db.execute(SELECT + ORDER), db.execute(SELECT + SCAN), strict=True):
        assert a == b, rows
        rows += 1
    assert rows == LARGE_ROWS
    return dict(sqlite=sqlite3.sqlite_version, plans=plans, rows=rows)


def alternate(text):
    marker = '"{}' + ORDER + '", self.schema.select'
    return replace_once(text, marker, '"{}' + SCAN + '", self.schema.select')


def build(src, out, transform, probe):
    shutil.copytree(src, out / "src")
    if transform:
        short = out / "src/sqlite/short.rt"
        short.write_text(transform(short.read_text()))
    if probe == "cache_cold.c":
        instrument(out / "src")
    subprocess.run(["runtime/rattle/platform/linux/link.sh", out, "src/main.rt", "paging",
                    Path(__file__).with_name(probe).resolve(), "--queries"], check=True)
    return out / "desktop"


def stage(source, run, *, match_only=None, bitmap=None):
    hashes = inputs(source)
    fixture = source / "short"
    db = fixture / "viewer/table/books.sqlite3"
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        report = compare(conn)
    (run / "rattle-window").symlink_to(source / "rattle-window")
    original = (source / "on/short/book-software").resolve(strict=True)
    binaries = {}
    modes = {"raw": "cache_pressure.c"}
    variants = {"index": None, "sort": alternate}
    if bitmap:
        assert match_only
        modes = {"dense": "cache_pressure.c"}
        variants = {"index": None, "match": match_only, "bitmap": bitmap}
    elif match_only:
        variants["match"] = match_only
    else:
        modes["trace"] = "cache_cold.c"
    for mode, probe in modes.items():
        for variant, transform in variants.items():
            arm = mode + "-" + variant
            out = run / arm
            binary = build(original.parent / "src", out, transform, probe)
            binaries[arm] = digest(binary)
            folder = out / "short"
            folder.mkdir()
            for name in ("book-demo", "book-grid.rshb", "index-format.txt", "viewer", "rattle-frame"):
                (folder / name).symlink_to(fixture / name)
            (folder / "book-software").symlink_to(binary)
    assert binaries["dense-index" if bitmap else "raw-index"] == hashes["on/short/book-software"]
    assert len(set(binaries.values())) == len(modes) * len(variants)
    return dict(report, inputs=hashes, binaries=binaries)


def cases(rounds):
    for trial, profile, level, mode, slot in schedule(rounds, CASES):
        yield trial, profile, level, mode + ("-index" if slot == "off" else "-sort")


def execute(run, index, case):
    return (observe if case[3].startswith("trace-") else launch)(run, index, case)


def measurement(g):
    row = measure(g, traced=g["arm"].startswith("trace-"))
    wave, = g["waves"]
    row["refault_file"] = wave["after"]["refault_file"] - wave["before"]["refault_file"]
    row["peak_kib"] = wave["after"]["peak"] / 1024
    # Never include a recovery or a late presentation in a latency
    # median, even when polling only noticed it after it completed.
    late = g["level"] == "timed" and max(
        round(s["present_ms"] * 1e6) for s in wave["samples"]) >= SCAN_LIMIT_NS
    return None if late or "recovery" in wave else row


def summarize(groups, rounds):
    plan = list(cases(rounds))
    assert [(g["trial"], g["profile"], g["level"], g["arm"]) for g in groups] == plan
    data = {}
    for key, g in zip(plan, groups, strict=True):
        data[key] = measurement(g)
    result = {}
    for profile, level, mode in CASES:
        rows = [dict(off=data[t, profile, level, mode + "-index"],
                     on=data[t, profile, level, mode + "-sort"]) for t in range(rounds)]
        missed = {name: [t for t, row in enumerate(rows) if row[slot] is None]
                  for name, slot in (("index", "off"), ("sort", "on"))}
        limit = "open" if level == "open" else "limited"
        summary = dict(missed_rounds=missed)
        if not any(missed.values()):
            values = paired(rows)
            summary.update(index=values["off"], sort=values["on"], sort_minus_index=values["on_minus_off"])
        result[f"{profile}_{limit}_{mode}"] = summary
    return result


def benchmark(source, run, rounds):
    verify_output(run)
    if "workingset_refault_file " not in Path("/sys/fs/cgroup/memory.stat").read_text():
        raise RuntimeError("expected cgroup v2 file refault counters")
    plan = list(cases(rounds))
    report = stage(source, run)
    groups = run_pairs(run, plan, attempts=300, execute=execute)
    assert inputs(source) == report["inputs"]
    report.update(rounds=rounds, limited_deadline_ms=SCAN_LIMIT_NS // 1000000, profiles=summarize(groups, rounds))
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
