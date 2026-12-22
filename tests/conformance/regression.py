"""Untimed control cases and a coverage check for the receipt suites."""
import csv
from itertools import product
import json

from retention import fresh, inspect
from schedule import writer
from segments import sequence


def controls(h):
    # These three policies otherwise run only in the timed comparisons.
    root = h.fresh("no-receipts")
    actions = [h.op(i, a) for i, a in enumerate((h.paste, "undo", "redo", "undo"))]
    rows, _ = h.execute(root, actions, receipts=False)
    h.expect(rows, ["applied"] * 4, [(1, 1), (0, 1)] * 2)
    h.check(root, [], False)
    print("PASS writes without receipt tracking", flush=True)

    commands = sequence(h, 192)
    steps = [f"{0 if i < 128 else 60}:{cmd}" for i, cmd in enumerate(commands)]
    for mode in ("inline", "whole192"):
        root = fresh(h, mode)
        with writer(h, root, steps, mode) as client:
            # Queue every credit at once so a descheduled driver cannot
            # accidentally create an idle window between two commands.
            client.proc.stdin.write(b"+" * len(steps))
            for head in range(1, 193):
                if mode == "inline" and head % 32 == 0:
                    client.sweep(client.read())
                assert client.read()[:-1] == ["ack", "applied", str(head % 2), "1"]
            client.close()
            expected = [("limit", 192, 128)] if mode == "whole192" else [
                ("inline", i, 0 if i <= 128 else 128) for i in range(32, 193, 32)]
            assert [(s["reason"], s["head"], s["retired"]) for s in client.sweeps] == expected
        inspect(h, root, commands, 128, 60)
        rows, _ = h.execute(root, commands, tick=60)
        h.expect(rows, ["expired request"] * 128 + ["duplicate"] * 64, [(0, 0)] * 192)
        inspect(h, root, commands, 128, 60)
        print(f"PASS {mode} cleanup order, reopen and replay", flush=True)


def coverage(run):
    faults = ("veto", "before", "after")
    expected = {
        "retry": (("action", "fault"), product(("paste", "undo", "redo"), faults)),
        "retention": (("rule", "fault"), product(("count", "age"), (*faults, "hold"))),
        "schedule": (("fault",), product(("none", *faults))),
        "segment": (("size", "fault"), product(("32", "64"), faults)),
        "adaptive-retention": (("fault",), product(faults)),
    }
    files = {run / name / "recovery.csv" for name in expected}
    assert set(run.rglob("*.csv")) == files, "missing recovery report or unexpected benchmark output"
    counts = {}
    for name, (fields, cases) in expected.items():
        with (run / name / "recovery.csv").open(newline="") as f:
            actual = [tuple(row[field] for field in fields) for row in csv.DictReader(f)]
        assert sorted(actual) == sorted(cases), (name, actual)
        counts[name] = len(actual)
    return counts


def report(run):
    counts = coverage(run)
    with (run / "regression.json").open("x") as f:
        json.dump({"recovery_cases": counts, "controls": ["no-receipts", "inline", "whole192"]}, f, indent=2)
        f.write("\n")
    print(f"PASS {sum(counts.values())} recovery cases and three untimed controls", flush=True)
