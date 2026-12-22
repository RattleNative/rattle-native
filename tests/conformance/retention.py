"""Receipt pruning on isolated copies. All timestamps are synthetic seconds."""
from contextlib import closing
from select import select
import sqlite3
import statistics
import time


def request(h, base, action):
    # Bind each ID to the sequence it was issued against. Once an ID has
    # been removed it is impossible to compare the original request bytes.
    return f"{base}-{h.op(base, action)}"


def database(root):
    return root / "table/books.sqlite3"


def fresh(h, name):
    root = h.fresh(name)
    with closing(sqlite3.connect(database(root))) as db:
        db.executescript("""
            ALTER TABLE retry_receipts ADD COLUMN recorded INTEGER NOT NULL DEFAULT 0;
            CREATE TABLE retry_state(
                singleton INTEGER PRIMARY KEY CHECK(singleton=1),
                head INTEGER NOT NULL CHECK(typeof(head)='integer' AND head>=0),
                retired INTEGER NOT NULL CHECK(retired BETWEEN 0 AND head),
                tick INTEGER NOT NULL CHECK(tick>=0)
            );
            INSERT INTO retry_state VALUES(1,0,0,0);
        """)
    return root


def inspect(h, root, requests, retired, tick, *, changed=False, unchanged=(), full=False):
    h.check(root, requests[retired:], changed, unchanged=unchanged, retired=retired, full=full)
    path = database(root)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT head,retired,tick FROM retry_state").fetchall() == [(len(requests), retired, tick)]
        times = [s for s, in db.execute("SELECT recorded FROM retry_receipts ORDER BY seq")]
        assert times == sorted(times) and all(0 <= s <= tick for s in times)
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        allocated, payload = db.execute(
            "SELECT sum(pgsize),sum(payload) FROM dbstat WHERE name IN "
            "('retry_state','retry_receipts','sqlite_autoindex_retry_receipts_1')").fetchone()
        size = db.execute("PRAGMA page_size").fetchone()[0]
        free = db.execute("PRAGMA freelist_count").fetchone()[0]
        return dict(head=len(requests), retired=retired, retained=len(times), tick=tick,
                    allocated_bytes=allocated, payload_bytes=payload, free_bytes=free * size,
                    database_bytes=path.stat().st_size)


def boundaries(h):
    root = fresh(h, "boundaries")
    a, noop, undo, redo = [request(h, i, op) for i, op in enumerate((h.paste, h.paste, "undo", "redo"))]
    rows, _ = h.execute(root, [a, noop, undo, "sweep=count:2", a, noop, undo, redo], tick=10)
    h.expect(rows, ["applied", "unchanged", "applied", "swept", "expired request",
                    "duplicate unchanged", "duplicate", "applied"],
             [(i, 1) for i in (1, 1, 0, 0, 0, 0, 0, 1)])
    requests = [a, noop, undo, redo]
    inspect(h, root, requests, 1, 10, changed=True, unchanged=[noop])
    # No resurrection with a larger count. An age of exactly 60 expires.
    rows, _ = h.execute(root, ["sweep=count:20", "sweep=age:60", a, noop, redo, request(h, 1, h.paste)],
                        tick=69)
    h.expect(rows, ["swept", "swept", "expired request", "duplicate unchanged", "duplicate", "stale request"])
    rows, _ = h.execute(root, ["sweep=age:60", redo, noop, a, a.replace("|0|", "|4|")], tick=70)
    h.expect(rows, ["swept", "expired request", "expired request", "expired request", "operation conflict"])
    inspect(h, root, requests, 4, 70, changed=True)
    current = request(h, 4, h.paste)
    rows, _ = h.execute(root, ["sweep=age:60", current, "sweep=count:0", "sweep=age:-1"], tick=69)
    h.expect(rows, ["clock regression", "clock regression", "invalid sweep", "invalid sweep"])
    rows, _ = h.execute(root, [a, undo, request(h, 4, "undo"), current, current], tick=71)
    h.expect(rows, ["expired request", "expired request", "empty history", "unchanged", "duplicate unchanged"])
    inspect(h, root, requests + [current], 4, 71, changed=True, unchanged=[current], full=True)
    print("PASS exact age, count boundary, no-op, clock regression, empty ledger and cursor", flush=True)


def interruption(h, rule, fault):
    root = fresh(h, f"{rule}-{fault}")
    requests = [request(h, i, op) for i, op in enumerate((h.paste, "undo", "redo", "undo"))]
    rows, _ = h.execute(root, requests, tick=0)
    h.expect(rows, ["applied"] * 4)
    sweep = "sweep=count:2" if rule == "count" else "sweep=age:60"
    retired = 2 if rule == "count" else 4
    if fault == "hold":
        with h.launch(root, [sweep], "hold", tick=60) as writer:
            try:
                assert select([writer.stderr], [], [], 10)[0] and writer.stderr.readline() == "fault hold 1\n"
                inspect(h, root, requests, 0, 0)
                rows, _ = h.execute(root, [requests[0]], tick=60)
                h.expect(rows, ["SQLite busy"])
                stdout, _ = writer.communicate("+", timeout=10)
                assert writer.returncode == 0 and stdout.startswith("swept\t")
            finally:
                if writer.poll() is None:
                    writer.kill()
    else:
        rows, _ = h.execute(root, [sweep], fault, tick=60)
        if fault == "veto":
            h.expect(rows, ["invalid: SQLite store"])
    committed = fault in ("after", "hold")
    inspect(h, root, requests, retired if committed else 0, 60 if committed else 0)
    rows, _ = h.execute(root, [requests[0], sweep, sweep, *requests], tick=60)
    h.expect(rows, ["expired request" if committed else "duplicate", "swept", "swept"]
             + ["expired request"] * retired + ["duplicate"] * (4 - retired))
    # A lost acknowledgement on the next write must not reuse sequence 1.
    fresh_op = request(h, 4, h.paste)
    h.execute(root, [fresh_op], "before", tick=61)
    inspect(h, root, requests, retired, 60)
    h.execute(root, [fresh_op], "after", tick=61)
    rows, _ = h.execute(root, [fresh_op, requests[0]], tick=62)
    h.expect(rows, ["duplicate", "expired request"], [(0, 0), (0, 0)])
    final = inspect(h, root, requests + [fresh_op], retired, 61, changed=True, full=fault == "after")
    print(f"PASS {rule} {fault}, atomic cleanup, reopen and interrupted retry", flush=True)
    return dict(rule=rule, fault=fault, committed=committed, **final)


rules = {"all": None, "count": "sweep=count:128", "age": "sweep=age:60"}
ticks = [*range(0, 141, 20), *range(145, 181, 5)]


def trial(h, name, rule, requests):
    root = fresh(h, name)
    sweep = [rules[rule]] if rules[rule] else []
    samples, sizes, waits, times = [], [], [], []
    retired = 0
    before = h.host()
    for index, tick in enumerate(ticks + [240]):
        lo = index * 32
        batch = requests[lo:lo + 32]
        times.extend([tick] * len(batch))
        if batch or sweep:
            rows, wait = h.execute(root, batch + sweep, tick=tick)
            waits.append(wait)
            h.expect(rows, ["applied"] * len(batch) + ["swept"] * len(sweep))
            for i, row in enumerate(rows):
                kind = "write" if i < len(batch) else "sweep"
                samples.append(dict(trial=name, rule=rule, tick=tick, kind=kind, ns=int(row[5])))
        if rule == "count":
            retired = max(0, len(times) - 128)
        elif rule == "age":
            retired = sum(t <= tick - 60 for t in times)
        size = inspect(h, root, requests[:len(times)], retired, tick if batch or sweep else ticks[-1])
        sizes.append(dict(trial=name, rule=rule, time_s=tick, **size))
    idle, pressure = h.load(before, h.host())
    # Replay all original requests after the final idle sweep. Reject every
    # expired ID even if it would presently change the first eight books.
    rows, _ = h.execute(root, requests, tick=240)
    h.expect(rows, ["expired request"] * retired + ["duplicate"] * (len(requests) - retired),
             [(0, 0)] * len(requests))
    inspect(h, root, requests, retired, 240 if sweep else ticks[-1])
    return (dict(trial=name, rule=rule, idle_pct=idle, pressure_pct=pressure, max_wait_pct=max(waits)),
            sizes, samples)


def measure(h):
    trials, sizes, events = [], [], []
    variants = list(rules)
    deadline = time.monotonic() + 300
    accepted = attempt = 0
    while accepted < 3:
        if time.monotonic() > deadline:
            raise RuntimeError("Host stayed busy, raw trials retained")
        start = h.host()
        time.sleep(1)
        idle, pressure = h.load(start, h.host())
        if idle < 60 or pressure > 10:
            print(f"Waiting for host idle={idle:.1f}% pressure={pressure:.1f}%", flush=True)
            time.sleep(2)
            continue
        attempt += 1
        actions = (h.paste, "undo", "redo", "undo") * 128
        commands = [request(h, i, action) for i, action in enumerate(actions)]
        order = variants[accepted:] + variants[:accepted]
        group = [trial(h, f"{attempt}-{rule}", rule, commands) for rule in order]
        ok = all(t["idle_pct"] >= 50 and t["pressure_pct"] <= 10 and t["max_wait_pct"] <= 5
                 for t, _, _ in group)
        for info, checkpoints, samples in group:
            for row in [info, *checkpoints, *samples]:
                row["accepted"] = ok
            trials.append(info)
            sizes.extend(checkpoints)
            events.extend(samples)
        h.save("trials.csv", trials)
        h.save("sizes.csv", sizes)
        h.save("events.csv", events)
        print(f"Group {attempt}, accepted={ok}", flush=True)
        accepted += int(ok)
    summary = []
    for rule, command in rules.items():
        for kind in (("write", "sweep") if command else ("write",)):
            values = sorted(e["ns"] / 1000 for e in events
                            if e["accepted"] and e["rule"] == rule and e["kind"] == kind)
            assert len(values) == (1536 if kind == "write" else 51)
            summary.append(dict(rule=rule, kind=kind, n=len(values), median_us=statistics.median(values),
                                p95_us=values[(len(values) * 95 + 99) // 100 - 1], max_us=values[-1]))
            print("PASS", summary[-1], flush=True)
    h.save("summary.csv", summary)


def exercise(h):
    boundaries(h)
    h.save("recovery.csv", [interruption(h, rule, fault) for rule in ("count", "age")
                            for fault in ("veto", "before", "after", "hold")])
    measure(h)
