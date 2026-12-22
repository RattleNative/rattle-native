"""Recheck a local --adaptive-retention-check run without timing more writes."""
from contextlib import closing
import csv
from itertools import permutations
from pathlib import Path
import sqlite3
import subprocess
import sys

modes = ("whole192", "segment64", "adaptive192")


def read(run, name):
    with (run / f"{name}.csv").open(newline="") as file:
        return [r for r in csv.DictReader(file) if r["accepted"] == "True"]


def profile(run, name):
    trials = read(run, name + "-trials")
    sweeps = read(run, name + "-sweeps")
    events = read(run, name + "-events")
    assert [r["mode"] for r in trials] == [m for order in permutations(modes) for m in order]
    assert len({r["trial"] for r in trials}) == 18
    assert [(e["trial"], int(e["head"])) for e in events] == [
        (t["trial"], i) for t in trials for i in range(1, 513)]
    assert len(sweeps) == sum(int(t["sweeps"]) for t in trials)
    pauses = set(range(32, 512, 32)) if name == "gapped" else set()
    limits = {}
    for trial in trials:
        assert float(trial["idle_pct"]) >= 50 and float(trial["pressure_pct"]) <= 10
        assert float(trial["wait_pct"]) <= 5
        key = trial["trial"]
        mode = trial["mode"]
        prefix, group, suffix = key.split("-")
        assert prefix == name and group.isdecimal() and suffix == mode
        limits[key] = set()
        passes = [s for s in sweeps if s["trial"] == key]
        assert len(passes) == int(trial["sweeps"])
        # Model a queue of timestamps, independent of SQLite's sequence arithmetic.
        timestamps = [*range(0, 20, 5), *range(80, 135, 5), 180]
        pending = []
        last = peak = 0
        for s in passes:
            head, tick = int(s["head"]), int(s["tick"])
            assert last <= head <= 512
            assert tick == timestamps[(head - 1) // 32] or (head == 512 and tick == 240)
            assert s["mode"] == mode and s["reason"] in ("limit", "idle", "close")
            pending.extend(timestamps[i // 32] for i in range(last, head))
            peak = max(peak, len(pending))
            assert len(pending) <= 192
            forced = s["reason"] == "limit"
            if forced:
                assert len(pending) == 192
                if head < 512 and head not in pauses:
                    limits[key].add(head + 1)
            bounded = mode == "segment64" or (mode == "adaptive192" and forced)
            for _ in range(64 if bounded else len(pending)):
                if not pending or (len(pending) <= 128 and pending[0] + 60 > tick):
                    break
                pending.pop(0)
            assert head - len(pending) == int(s["retired"]), (key, s)
            last = head
        assert not pending and last == 512 and peak == int(trial["peak_receipts"])
    for event in events:
        key, head = event["trial"], int(event["head"])
        prefix = key.rsplit("-", 1)[0] + "-"
        assert (event["after_pause"] == "True") == (head - 1 in pauses)
        assert (event["after_limit"] == "True") == (head in limits[key])
        assert (event["after_control_limit"] == "True") == (head in limits[prefix + "whole192"])
        assert (event["after_any_limit"] == "True") == any(head in limits[prefix + m] for m in modes)
    print("PASS", name, "six orders, capacity, retired prefixes and matched requests")
    return [run / trial["trial"] for trial in trials]


def uri(root):
    return (root / "table/books.sqlite3").as_uri() + "?mode=ro"


def compare(root, original):
    with closing(sqlite3.connect(uri(root), uri=True)) as db:
        db.execute("ATTACH DATABASE ? AS original", (original,))
        assert db.execute("PRAGMA main.integrity_check").fetchall() == [("ok",)]
        assert db.execute("SELECT head,retired,tick FROM retry_state").fetchall() == [(512, 512, 240)]
        assert not db.execute("SELECT 1 FROM retry_receipts LIMIT 1").fetchall()
        for left, right in [("main", "original"), ("original", "main")]:
            assert not db.execute(f"SELECT * FROM {left}.records EXCEPT SELECT * FROM {right}.records LIMIT 1").fetchall(), root


def search(fixtures, root, hits):
    version = (fixtures / "index-format.txt").read_text().strip()
    rattle = [fixtures / "desktop", fixtures / "paged.rshb", root / "table/books.sqlite3", version, "query=atlas"]
    rust = [fixtures / "reference", root, "--selection", "query=atlas"]
    for cmd, bundle in [(rattle, None), (rust, (fixtures / "editable.rshb").read_text())]:
        out = subprocess.check_output(cmd, input=bundle, text=True, stderr=subprocess.PIPE, timeout=30)
        pages = [line for line in out.splitlines() if line.startswith("P\t")]
        assert pages == ["P\t100000\t0\t0", f"P\t{hits}\t0\t1"], (root, pages)


def verify(run):
    fixtures = run.parent
    original = uri(fixtures / "viewer")
    with closing(sqlite3.connect(original, uri=True)) as db:
        assert db.execute("SELECT count(*) FROM records").fetchone() == (100000,)
        assert not db.execute("SELECT name FROM sqlite_schema WHERE name LIKE 'retry_%'").fetchall()
    for root in profile(run, "continuous") + profile(run, "gapped"):
        compare(root, original)
        search(fixtures, root, 0)
    for condition in ("hold", "before", "after", "veto"):
        search(fixtures, run / f"adaptive-{condition}", 8)
    print("PASS all 100000 records on 36 copies and indexed searches on 40 copies in both runtimes")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O to enable assertions")
    verify(Path(sys.argv[1]).resolve())
