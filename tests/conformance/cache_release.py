"""Time one release at adaptive cache overflow using private Book fixtures."""
from contextlib import closing
import csv
from itertools import permutations
import json
import os
from pathlib import Path
import signal
import sqlite3
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_limit import ROWS, SHAPES, action, fixture, stage_books
from table_filter import measure, private_kib, producer
from table_paging import cpu, describe, digest, timeout


ARMS = ("control", "keep", "release")
ORDERS = tuple(permutations(ARMS))
PAIRS = (("release", "keep"), ("release", "control"))
TERMS = ("地", "圖", "地圖") * 3 + ("地",)
PHASES = {"first": (1,), "next": (2,), "later": range(3, len(TERMS) + 1)}
METRICS = ("frame_ms", "cpu_ms", "growth_kib")


# The 1,001-byte pair leaves 23 bytes. The next pair fills a fresh KiB,
# leaving the final 22-byte body to request one more KiB in every block.
RETRY_BLOCK = (341, 341, 342) * 9 + (512, 512) * 112 + (500, 501, 512, 512, 22)


def retry_field(pos):
    tail = "地圖" if pos >= ROWS - 100 else "山林"
    prefix = "星河" if pos % 128 == 0 else ""
    padding = RETRY_BLOCK[pos % 256] - 16 - len((prefix + tail).encode())
    assert padding >= 0
    return prefix + "x" * padding + tail


def retry_action(step, lines):
    tags = [line for line in lines if line.startswith("text ")]
    if step == 1:
        assert tags == ["text cache limit 8388608", "text auto defer 16384 8060864"], tags
        return "defer"
    if step == 2:
        assert tags == ["text adaptive flat", "text cache built 16384 8387498"], tags
        return "flat"
    assert tags == ["text cache hit 16384"], tags
    return "hit"


def trim_ns(lines, arm, label):
    events = [line for line in lines if line.startswith("trim ")]
    if arm not in ("keep", "release") or label not in ("limit", "defer"):
        assert not events, events
        return None
    assert len(events) == 1, events
    event, = events
    _, flag, ns = event.split()
    assert flag == ("1" if arm == "release" else "0") and int(ns) >= 0, event
    limit, = [i for i, line in enumerate(lines) if line.startswith("text cache limit ")]
    end, = [i for i, line in enumerate(lines) if line.startswith("worker ns ")]
    if label == "defer":
        deferred, = [i for i, line in enumerate(lines) if line.startswith("text auto defer ")]
        assert deferred < end, lines
        end = deferred
    assert limit < lines.index(event) < end, lines
    return int(ns)


def expected_rows(db):
    with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True)) as conn:
        expected = {}
        for term in dict.fromkeys(TERMS):
            matches = conn.execute("SELECT id,f2_title,f0_author,f1_pages FROM records "
                                   "WHERE instr(f3_z00,?) ORDER BY position", (term,)).fetchall()
            assert len(matches) == 100
            expected[term] = [tuple(map(str, row)) for row in matches[:8]]
        return expected


def session(run, shape, db, trial, arm, expected):
    log = run / f"{shape}-{trial}-{arm}.log"
    timed = arm in ("keep", "release")
    exe = run / ("probe" if timed else arm) / "desktop"
    os.environ["RTN_TEST_TRIM"] = "1" if arm == "release" else "0"
    rows = []
    tick, idle = cpu()
    with producer(run / shape, db, exe, log, "adaptive") as (view, reader):
        initial = private_kib(view.proc.pid)
        for step, term in enumerate(TERMS, 1):
            view.send("tab", "edit select")
            stats, lines = measure(view, reader, term, ["edit commit " + term, "edit submit"],
                                   100, expected[term], False)
            growth = private_kib(view.proc.pid) - initial
            label = (retry_action(step, lines) if shape == "retry" else
                     action(shape, "adaptive", "cold" if step == 1 else "warm", lines))
            rows.append(dict(shape=shape, trial=trial, arm=arm, step=step, action=label,
                             trim_ns=trim_ns(lines, arm, label), growth_kib=growth, **stats))
    end, rest = cpu()
    busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 2)
    return [dict(row, busy_pct=busy) for row in rows]


def summary(rows, rounds, arms=ARMS, pairs=PAIRS):
    samples = {(r["trial"], r["arm"], r["step"]): r for r in rows}
    assert len(samples) == len(rows) == rounds * len(arms) * len(TERMS)
    result = {"busy_pct": describe([r["busy_pct"] for r in rows if r["step"] == 1]),
              "trim_ns": {arm: describe([r["trim_ns"] for r in rows
                                         if r["arm"] == arm and r["trim_ns"] is not None])
                          for arm in arms}}
    for phase, steps in PHASES.items():
        result[phase] = {}
        for metric in METRICS:
            # Each process has equal weight. Pair within rounds before aggregating.
            values = {arm: [median(samples[i, arm, step][metric] for step in steps)
                            for i in range(rounds)] for arm in arms}
            for treatment, baseline in pairs:
                values[treatment + "_minus_" + baseline] = [
                    a - b for a, b in zip(values[treatment], values[baseline], strict=True)]
            result[phase][metric] = {key: describe(series) for key, series in values.items()}
    return result


def experiment(source, run, rounds, counts, orders, pairs):
    arms = orders[0]
    signal.signal(signal.SIGALRM, timeout)
    books = source / "viewer/table/books.sqlite3"
    original = digest(books)
    report = dict(books=original, rounds=rounds, shapes={})
    with (run / "events.csv").open("w", newline="") as stream:
        fields = "shape trial arm step case matches action trim_ns frame_ms cpu_ms growth_kib busy_pct"
        writer = csv.DictWriter(stream, fieldnames=fields.split())
        writer.writeheader()
        for shape, count in counts.items():
            work = run / shape
            if shape == "retry":
                stage_books(source, work, retry_field, 8060864)
            else:
                fixture(source, work, shape)
            db = work / "viewer/table/books.sqlite3"
            before = digest(db)
            expected = expected_rows(db)
            rows = []
            for trial in range(count):
                for arm in orders[trial % len(orders)]:
                    batch = session(run, shape, db, trial, arm, expected)
                    writer.writerows(batch)
                    rows.extend(batch)
                stream.flush()
                if (trial + 1) % len(orders) == 0:
                    print(f"PASS {shape} {trial + 1}/{count}", flush=True)
            assert digest(db) == before
            report["shapes"][shape] = dict(db=before, **summary(rows, count, arms, pairs))
    assert digest(books) == original
    (run / "summary.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    source, run = map(Path, sys.argv[1:3])
    rounds = int(sys.argv[3])
    if rounds not in range(6, 49, 6):
        raise ValueError("expected a multiple of six rounds from 6 to 48")
    counts = dict.fromkeys(("retry", *SHAPES), len(ORDERS))
    counts["over"] = rounds
    experiment(source, run, rounds, counts, ORDERS, PAIRS)


if __name__ == "__main__":
    main()
