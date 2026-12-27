"""Measure search cache retention across concurrently open private Wayland windows."""
from contextlib import ExitStack
import csv
import json
from pathlib import Path
from statistics import median
import sys

sys.path.insert(0, str(Path(__file__).parent))
from cache_window import EVENT_FIELDS, MODES, Session
from latency_driver import devices, send, verify_output
from table_paging import digest


SIZES = (1, 4, 8, 16)
PHASES = ("ready", "warm", "remaining", "closed")


def schedule(rounds):
    if not 2 <= rounds <= 8 or rounds % 2:
        raise ValueError("expected 2, 4, 6 or 8 rounds")
    for trial in range(rounds):
        for size in (SIZES if trial % 2 == 0 else reversed(SIZES)):
            for mode in (MODES if trial % 2 == 0 else reversed(MODES)):
                yield trial, size, mode


def memory(pid):
    lines = Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()
    values = {s.split(":")[0]: int(s.split()[1]) for s in lines
              if s.startswith(("Private_Clean:", "Private_Dirty:", "Pss:"))}
    return dict(pid=pid, private_kib=values["Private_Clean"] + values["Private_Dirty"], pss_kib=values["Pss"])


def snapshot(windows, live):
    samples = []
    for index, window in enumerate(windows):
        if index >= live:
            assert window.proc.returncode == 0
            for pid in (window.proc.pid, window.child):
                assert not Path(f"/proc/{pid}").exists(), pid
            continue
        assert window.proc.poll() is None
        samples.append(dict(host=memory(window.proc.pid), producer=memory(window.child)))
    return samples


def focus(window):
    send("swaymsg", "-q", f"[pid={window.proc.pid}] focus")


def exercise(fixtures, run, output, trial, size, mode, session_type):
    # Use separate workspaces to keep every surface the same size. Only the
    # focused window receives input, while all producers retain their state.
    keep = max(1, size // 2)
    windows = []
    with ExitStack() as survivors:
        with ExitStack() as closing:
            for slot in range(size):
                send("swaymsg", "-q", f"workspace number {slot + 1}")
                session = session_type(fixtures, run, mode, trial, output, f"{size}w-{slot}")
                stack = survivors if slot < keep else closing
                windows.append(stack.enter_context(session.opened()))
            assert len({w.edit.stat().st_ino for w in windows}) == size
            ready = snapshot(windows, size)
            for case, term in (("cold", "地"), ("warm", "圖")):
                for window in windows:
                    focus(window)
                    window.search(case, term)
            warm = snapshot(windows, size)
        remaining = snapshot(windows, keep)
        for window in windows[:keep]:
            focus(window)
            window.search("survivor", "地圖", count=100)
    closed = snapshot(windows, 0)
    return dict(trial=trial, size=size, mode=mode, ready=ready, warm=warm, remaining=remaining, closed=closed)


def totals(group):
    size = group["size"]
    keep = max(1, size // 2)
    assert [len(group[p]) for p in PHASES] == [size, size, keep, 0]
    pids = [(s["host"]["pid"], s["producer"]["pid"]) for s in group["ready"]]
    assert len({pid for pair in pids for pid in pair}) == 2 * size
    metrics = {}
    for phase in PHASES:
        samples = group[phase]
        assert [(s["host"]["pid"], s["producer"]["pid"]) for s in samples] == pids[:len(samples)]
        for role in ("host", "producer"):
            for key in ("private_kib", "pss_kib"):
                metrics[f"{phase}_{role}_{key}"] = sum(s[role][key] for s in samples)
    metrics["growth_kib"] = metrics["warm_producer_private_kib"] - metrics["ready_producer_private_kib"]
    metrics["remaining_growth_kib"] = metrics["remaining_producer_private_kib"] - sum(
        s["producer"]["private_kib"] for s in group["ready"][:keep])
    return metrics


def summarize(groups, rows, rounds):
    order = list(schedule(rounds))
    assert [(g["trial"], g["size"], g["mode"]) for g in groups] == order
    expected = [(trial, mode, f"{size}w-{slot}", case) for trial, size, mode in order
                for case in ("cold", "warm", "survivor")
                for slot in range(max(1, size // 2) if case == "survivor" else size)]
    assert [(int(r["trial"]), r["mode"], r["workload"], r["case"]) for r in rows] == expected
    result = {}
    for size in SIZES:
        details = {}
        paired = {}
        for mode in MODES:
            series = [totals(g) for g in groups if g["size"] == size and g["mode"] == mode]
            samples = [r for r in rows if r["mode"] == mode and r["workload"].startswith(f"{size}w-")]
            for stats, trial in zip(series, range(rounds), strict=True):
                for case in ("cold", "warm", "survivor"):
                    stats[f"{case}_ms"] = median(float(r["present_ms"]) for r in samples
                                                 if r["case"] == case and int(r["trial"]) == trial)
            paired[mode] = series
            details[mode] = {key: round(median(t[key] for t in series), 3) for key in series[0]}
        pairs = list(zip(paired["adaptive"], paired["default"], strict=True))
        details["paired_delta"] = {key: round(median(a[key] - b[key] for a, b in pairs), 3)
                                   for key in paired["default"][0]}
        result[size] = details
    return result


def benchmark(fixtures, run, rounds, session_type=Session, metadata=None):
    plan = list(schedule(rounds))
    verify_output(run)
    books = fixtures / "viewer/table/books.sqlite3"
    original = digest(books)
    events, snapshots = run / "events.csv", run / "memory.jsonl"
    with devices(run), events.open("w", newline="") as stream, snapshots.open("w") as log:
        output = csv.DictWriter(stream, fieldnames=EVENT_FIELDS.split() + ["workload"])
        output.writeheader()
        for trial, size, mode in plan:
            group = exercise(fixtures, run, output, trial, size, mode, session_type)
            stream.flush()
            print(json.dumps(group), file=log, flush=True)
            print(f"PASS round {trial} {mode} windows {size}", flush=True)
    assert digest(books) == original
    with events.open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    groups = [json.loads(line) for line in snapshots.read_text().splitlines()]
    busy = [float(r["busy_pct"]) for r in rows]
    summary = dict(rounds=rounds, books=original, bundle=digest(fixtures / "book-grid.rshb"),
                   host=digest(run / "rattle-window"), producer=digest(fixtures / "book-software"),
                   busy_pct=dict(median=median(busy), maximum=max(busy)),
                   watchdog=sum(r["via"] == "poll" for r in rows), cases=summarize(groups, rows, rounds))
    if metadata:
        summary["fixture"] = metadata
    (run / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3]))
