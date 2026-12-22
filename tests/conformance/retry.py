"""Idempotent writes on isolated synthetic Book copies only."""
from contextlib import closing
import csv
import hashlib
import math
import os
from pathlib import Path
from select import select
import sqlite3
import statistics
import subprocess
import sys
import time
import uuid
from functools import partial

sys.path.insert(0, str(Path(__file__).parent))
import adaptive_retention
import retention
import schedule
import segments
from limit_recovery import expected_state, fingerprint

if not __debug__:
    raise SystemExit("Run without -O to enable assertions")

fixtures, run = map(Path, sys.argv[1:3])
source = fixtures / "viewer/table/books.sqlite3"
version = (fixtures / "index-format.txt").read_text().strip()
original = hashlib.sha256(source.read_bytes()).digest()
ids = [3 * (1 + i * 7919 % 100000) for i in range(1, 9)]
old = [(row, f"Book {i:06}", i) for i, row in enumerate(ids, 1)]
new = [(row, f"Atlas 城市地圖 {i}", 400 + i) for i, row in enumerate(ids, 1)]
paste = f"paste={ids[0]}:" + "\n".join(f"{title}\t{pages}" for _, title, pages in new)
results = []


def save(name, rows):
    with (output / name).open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def fresh(name, receipts=True):
    root = output / name
    root.mkdir()
    (root / "table").mkdir()
    with closing(sqlite3.connect(source.as_uri() + "?mode=ro", uri=True)) as src, \
            closing(sqlite3.connect(root / "table/books.sqlite3")) as db:
        src.backup(db)
        assert db.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
        db.executescript("CREATE TABLE retry_fixture(synthetic INTEGER); INSERT INTO retry_fixture VALUES(1);")
        if receipts:
            db.execute("CREATE TABLE retry_receipts(seq INTEGER PRIMARY KEY, op TEXT NOT NULL UNIQUE,"
                       "request TEXT NOT NULL, changed INTEGER NOT NULL CHECK(changed IN (0,1)))")
    return root


def op(base, text):
    return f"{uuid.uuid4()}|{base}|{text}"


def launch(root, commands, fault=None, at=1, receipts=True, tick=None):
    env = {k: v for k, v in os.environ.items() if k not in ("RETRY_AT", "RETRY_FAULT")}
    if fault:
        env.update(RETRY_AT=str(at), RETRY_FAULT=fault)
    mode = ["retention", str(tick)] if tick is not None else ["receipts" if receipts else "control"]
    args = [run / "desktop", fixtures / "editable.rshb", version, *mode, *commands]
    return subprocess.Popen(args, cwd=root, env=env, text=True, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def execute(root, commands, fault=None, at=1, receipts=True, tick=None):
    with launch(root, commands, fault, at, receipts, tick) as proc:
        try:
            stdout, stderr = proc.communicate(timeout=45)
        finally:
            if proc.poll() is None:
                proc.kill()
    assert proc.returncode == {"before": 91, "after": 92}.get(fault, 0), (root, stdout[-500:], stderr)
    with (root / "trace.log").open("a") as log:
        log.write(stdout + stderr)
    if fault:
        assert f"fault {fault} {at}\n" in stderr
    if proc.returncode:
        return [], 0
    rows = [line.split("\t") for line in stdout.splitlines()]
    assert len(rows) == len(commands) and all(len(row) == 6 for row in rows), (root, stdout)
    tag, wait, elapsed = stderr.splitlines()[-1].split()
    assert tag == "scheduler"
    return rows, 100 * int(wait) / int(elapsed)


def check(root, requests, changed, *, unchanged=(), full=False, retired=0):
    path = root / "table/books.sqlite3"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        actual = db.execute("SELECT seq,op,request,changed FROM retry_receipts ORDER BY seq").fetchall()
        wanted = [(i, *req.split("|", 1), int(req not in unchanged)) for i, req in enumerate(requests, retired + 1)]
        assert actual == wanted, (root, actual[:5], wanted[:5])
        assert db.execute("SELECT id,f2_title,f1_pages FROM records ORDER BY position LIMIT 8").fetchall() == (
            new if changed else old)
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        sql = "SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ? ORDER BY rowid"
        assert [v[0] for v in db.execute(sql, ("atlas",))] == (ids if changed else [])
        for row, title, _ in old:
            assert db.execute(sql, (f'"{title.lower()}"',)).fetchall() == ([] if changed else [(row,)])
        if full:
            with closing(sqlite3.connect(":memory:")) as memory:
                db.backup(memory)
                assert fingerprint(memory) == states[changed], root


def expect(rows, statuses, cursors=None):
    assert [r[0] for r in rows] == statuses, rows
    if cursors is not None:
        assert [(int(r[1]), int(r[2])) for r in rows] == cursors, rows


def history():
    root = fresh("history")
    a, b, c = op(0, paste), op(1, "undo"), op(2, "redo")
    noop, undo = op(3, paste), op(4, "undo")
    # A retry after a later Undo must not restore the paste or clear Redo.
    rows, _ = execute(root, [a, a, b, b, a, c, c, b, noop, undo, noop, c])
    expect(rows, ["applied", "duplicate", "applied", "duplicate", "duplicate", "applied",
                  "duplicate", "duplicate", "unchanged", "applied", "duplicate unchanged", "duplicate"],
           [(i, 1) for i in (1, 1, 0, 0, 0, 1, 1, 1, 1, 0, 0, 0)])
    assert [r[3] for r in rows] == [new[0][1] if int(r[1]) else old[0][1] for r in rows]
    check(root, [a, b, c, noop, undo], False, unchanged=[noop])
    # Change only the last cell to catch prefix-only comparisons.
    wrong = a[:-1] + "9"
    bad = op(5, paste + "\nextra")
    d = op(5, paste)
    rows, _ = execute(root, [wrong, a.replace("|0|", "|5|"), op(0, paste), bad,
                             op(5, "undo"), "|5|undo", d, a, undo])
    expect(rows, ["operation conflict", "operation conflict", "stale request", "paste exceeds the loaded page",
                  "empty history", "invalid operation", "applied", "duplicate", "duplicate"],
           [(0, 0)] * 6 + [(1, 1)] * 3)
    check(root, [a, b, c, noop, undo, d], True, unchanged=[noop], full=True)
    print("PASS exact payload, delayed retries, no-op, validation, stale base and history cursor", flush=True)


def race():
    root = fresh("contention")
    request = op(0, paste)
    with launch(root, [request], "hold") as writer:
        try:
            assert select([writer.stderr], [], [], 10)[0] and writer.stderr.readline() == "fault hold 1\n"
            check(root, [], False)
            rows, _ = execute(root, [request])
            expect(rows, ["SQLite busy"], [(0, 0)])
            out, _ = writer.communicate("+", timeout=10)
            assert writer.returncode == 0 and out.startswith("applied\t1\t1\t")
        finally:
            if writer.poll() is None:
                writer.kill()
    rows, _ = execute(root, [request])
    expect(rows, ["duplicate"], [(0, 0)])
    check(root, [request], True)
    print("PASS two processes, no uncommitted visibility, busy then duplicate", flush=True)


def interrupt(count, fault):
    requests = [op(0, paste), op(1, "undo"), op(2, "redo")][:count]
    label = ("paste", "undo", "redo")[count - 1]
    root = fresh(f"{label}-{fault}")
    if fault == "veto":
        rows, _ = execute(root, requests + [requests[-1], requests[-1]], fault, count)
        expect(rows, ["applied"] * (count - 1) + ["invalid: SQLite store", "applied", "duplicate"])
        assert int(rows[count - 1][1]) == (count - 1) % 2
        assert rows[count][1:5] == rows[count + 1][1:5] and int(rows[count][1]) == count % 2
        committed, outcome = count, "applied"
    else:
        execute(root, requests, fault, count)
        committed = count if fault == "after" else count - 1
        check(root, requests[:committed], bool(committed % 2), full=True)
        rows, _ = execute(root, [requests[-1], requests[-1]])
        if fault == "after":
            outcome = "duplicate"
            expect(rows, [outcome] * 2, [(0, 0)] * 2)
        elif count == 1:
            outcome = "applied"
            expect(rows, [outcome, "duplicate"], [(1, 1)] * 2)
            committed = 1
        else:
            outcome = "empty history"
            expect(rows, [outcome] * 2, [(0, 0)] * 2)
    check(root, requests[:committed], bool(committed % 2))
    results.append(dict(action=label, fault=fault, retry=outcome, final_receipts=committed,
                        final_state="pasted" if committed % 2 else "original"))
    save("recovery.csv", results)
    print("PASS", label, fault, outcome, flush=True)


def host():
    ticks = list(map(int, Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
    pressure = Path("/proc/pressure/cpu").read_text().splitlines()[0]
    return time.monotonic_ns(), sum(ticks), ticks[3], int(pressure.split("total=")[1])


def load(a, b):
    return (100 * (b[2] - a[2]) / max(1, b[1] - a[1]),
            100000 * (b[3] - a[3]) / max(1, b[0] - a[0]))


def trial(name, requests, enabled):
    root = fresh(name, enabled)
    before = host()
    rows, wait = execute(root, requests, receipts=enabled)
    idle, pressure = load(before, host())
    expect(rows, ["applied"] * len(requests))
    assert all(row[3] == (new if i % 2 == 0 else old)[0][1] for i, row in enumerate(rows))
    samples = [("receipts" if enabled else "control", int(row[5])) for row in rows[16:]]
    if enabled:
        check(root, requests, False)
        # Replay every key after reopening. The first paste must still be
        # recognized even after its in-memory history has long been lost.
        retries, _ = execute(root, requests)
        expect(retries, ["duplicate"] * len(requests), [(0, 0)] * len(requests))
        assert all(row[3] == old[0][1] for row in retries)
        check(root, requests, False)
        samples.extend(("duplicate", int(row[5])) for row in retries[16:])
    path = root / "table/books.sqlite3"
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        pages = db.execute("PRAGMA page_count").fetchone()[0]
        size = db.execute("PRAGMA page_size").fetchone()[0]
        allocated = db.execute("SELECT coalesce(sum(pgsize),0) FROM dbstat WHERE name IN "
                               "('retry_receipts','sqlite_autoindex_retry_receipts_1')").fetchone()[0]
        assert (allocated > 0) == enabled
    return dict(trial=name, receipts=enabled, idle_pct=idle, pressure_pct=pressure, wait_pct=wait,
                database_bytes=pages * size, receipt_bytes=allocated), samples


def measure():
    trials, events = [], []
    deadline = time.monotonic() + 300
    accepted = 0
    attempt = 0
    while accepted < 4:
        if time.monotonic() >= deadline:
            raise RuntimeError("Busy host, raw pairs retained")
        before = host()
        time.sleep(1)
        idle, pressure = load(before, host())
        if idle < 60 or pressure > 10:
            print(f"Waiting for host idle={idle:.1f}% pressure={pressure:.1f}%", flush=True)
            time.sleep(2)
            continue
        attempt += 1
        requests = [op(i, action) for i, action in enumerate((paste, "undo", "redo", "undo") * 104)]
        order = (False, True) if accepted % 2 == 0 else (True, False)
        pair = [trial(f"{attempt}-{'receipts' if enabled else 'control'}", requests, enabled) for enabled in order]
        ok = all(t["idle_pct"] >= 50 and t["pressure_pct"] <= 10 and t["wait_pct"] <= 5 for t, _ in pair)
        for info, samples in pair:
            info["accepted"] = ok
            trials.append(info)
            events.extend(dict(trial=info["trial"], mode=mode, ns=ns, accepted=ok) for mode, ns in samples)
        save("trials.csv", trials)
        save("events.csv", events)
        print(f"Pair {attempt}, accepted={ok}", flush=True)
        accepted += int(ok)
    summary = []
    for mode in ("control", "receipts", "duplicate"):
        times = sorted(e["ns"] / 1000 for e in events if e["mode"] == mode and e["accepted"])
        assert len(times) == 1600
        summary.append(dict(mode=mode, n=len(times), median_us=statistics.median(times),
                            p95_us=times[math.ceil(.95 * len(times)) - 1],
                            p99_us=times[math.ceil(.99 * len(times)) - 1], max_us=times[-1]))
        print("PASS", summary[-1], flush=True)
    save("summary.csv", summary)


def check_cases():
    history()
    race()
    for n in (1, 2, 3):
        for fault in ("veto", "before", "after"):
            interrupt(n, fault)


# One worker binary and one independent pair of FTS5 reference states per
# invocation. Keep case names and recovery.csv private to each suite.
h = sys.modules[__name__]
suites = {
    "retry": (check_cases, measure),
    "retention": (partial(retention.check_cases, h), partial(retention.measure, h)),
    "schedule": (partial(schedule.check_cases, h), partial(schedule.measure, h)),
    "segment": (partial(segments.check_cases, h), partial(segments.benchmark, h)),
    "adaptive-retention": (partial(adaptive_retention.check_cases, h), partial(adaptive_retention.benchmark, h)),
}
options = {f"--{name}-check": name for name in suites}
mode = sys.argv[3] if len(sys.argv) > 3 else "--retry-check"
if len(sys.argv) > 4 or mode not in (*options, "--regression-check"):
    raise SystemExit("Unknown receipt check")

try:
    states = {changed: expected_state(h, changed) for changed in (False, True)}
    if mode == "--regression-check":
        import regression

        for name, (check_suite, _) in suites.items():
            output = run / name
            output.mkdir()
            print(f"Checking {name}", flush=True)
            check_suite()
            print(f"PASS suite {name}", flush=True)
        output = run / "controls"
        output.mkdir()
        regression.controls(h)
    else:
        output = run
        check_suite, benchmark = suites[options[mode]]
        check_suite()
        benchmark()
finally:
    assert hashlib.sha256(source.read_bytes()).digest() == original

if mode == "--regression-check":
    regression.report(run)
