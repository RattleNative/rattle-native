"""Linux/Wayland Book write benchmark. Only run via the private test display."""
from contextlib import closing
from bisect import bisect_left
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

fixtures, run = map(Path, sys.argv[1:3])
recovery = sys.argv[3:] == ["--recover-limit"]
limits = sys.argv[3:] == ["--bench-limits"]
soak = limits or sys.argv[3:] == ["--bench-soak"]
reclaim = sys.argv[3:] == ["--bench-reclaim"]
adaptive = recovery or reclaim or soak or sys.argv[3:] == ["--bench-adaptive"]
backpressure = adaptive or sys.argv[3:] == ["--bench-backpressure"]
background_only = backpressure or sys.argv[3:] == ["--bench-async-hybrid"]
hybrid = background_only or sys.argv[3:] == ["--bench-hybrid"]
passive = hybrid or sys.argv[3:] == ["--bench-passive"]
wal = passive or sys.argv[3:] == ["--bench-wal"]
profile_io = wal or sys.argv[3:] == ["--bench-io"]
journals = profile_io or sys.argv[3:] == ["--bench-journals"]
assert journals or sys.argv[3:] in ([], ["--bench"])
modes = ("delete", "truncate", "persist") if journals else ("sync", "poll", "queued")
if wal:
    modes = ("delete", "wal1000", "walbg" if passive else "wal100")
if hybrid:
    modes = ("walbg", "walhybrid", "walasync") if background_only else ("wal1000", "walbg", "walhybrid")
budgets = {"walasync": 0, "walwait4": 4, "walwait10": 10, "waladaptive": 10}
if backpressure:
    modes = ("walasync", "walwait10", "waladaptive") if adaptive else ("walasync", "walwait4", "walwait10")
tested_mode = modes[-1]
components = ("begin_us", "prepare_us", "update_us", "fts_us", "page_us", "commit_us", "other_us")
io_times = ("db_sync_us", "journal_sync_us", "db_write_us", "journal_write_us",
            "journal_delete_us", "journal_truncate_us", "commit_other_us")
io_counts = ("db_syncs", "journal_syncs", "db_write_bytes", "journal_write_bytes",
             "journal_deletes", "journal_truncates")
io_metrics = io_times + io_counts if profile_io else ()
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run
assert Path(os.environ["SWAYSOCK"]).parent == run
assert (run / os.environ["WAYLAND_DISPLAY"]).is_socket()
source = fixtures / "viewer/table/books.sqlite3"
version = (fixtures / "index-format.txt").read_text().strip()
original = hashlib.sha256(source.read_bytes()).digest()
keys = ("paste", "undo", "redo", "undo")
ids = [3 * ((x * 7919) % 100000 + 1) for x in range(1, 9)]
old = [(row, f"Book {i:06}", i) for i, row in enumerate(ids, 1)]
new = [(row, f"Atlas 城市地圖 {i}", 400 + i) for i, row in enumerate(ids, 1)]
payload = "\n".join(f"{title}\t{pages}" for _, title, pages in new)
soak_round = (600, 100, 100, 100, 100)
held_rounds = (3, 8)
retention_limit = 32 * 1024 * 1024
policies = ("retain", "idle", "limit")
limit_policies = ("retain", "16", "32", "64")


def check_database(path, expected=old):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("SELECT count(*) FROM records").fetchone() == (100000,)
        assert db.execute("SELECT id,f2_title,f1_pages FROM records ORDER BY position LIMIT 8").fetchall() == expected
        assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
        sql = "SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?"
        for row, title, _ in old:
            assert db.execute(sql, ['"' + title.lower() + '"']).fetchall() == ([(row,)] if expected == old else [])
        assert sorted(db.execute(sql, ["atlas"])) == (sorted((row,) for row in ids) if expected == new else [])


def check_frames(path, mode, count):
    queued = mode != "sync"
    lines = path.read_text().splitlines()
    assert lines[-1] == "exit 0" and ("writer joined" in lines) == queued
    if queued:
        wakeups = 0 if mode == "poll" else count
        assert f"writer wakeups {wakeups} missed 0" in lines
    assert not any(s.startswith(("write failed", "write full", "batch rejected")) for s in lines)
    marks = [i for i, s in enumerate(lines) if s.startswith("write done " if queued else "batch ")]
    assert len(marks) == count, (len(marks), count)
    if soak or reclaim:
        # A fast writer may drain between two key dispatches in a burst.
        drained = lines.index("write drained", marks[-1] + 1)
        assert drained < lines.index("writer joined") < lines.index("filter joined") < lines.index("exit 0")
        assert sum(s.startswith("filter applied ") for s in lines) == (6 if reclaim else 20)
    for i, at in enumerate(marks):
        key = keys[i % 4]
        status = {"undo": "Undone", "redo": "Redone", "paste": "Pasted"}[key]
        assert lines[at] == (f"write done {key} 1" if queued else "batch " + status)
        frame = lines.index("P\t100000\t0\t0", at + 1)
        rows = [f"R\t{row}\t{title}\tAda\t{pages}" for row, title, pages in (old if key == "undo" else new)]
        assert lines[frame + 1:frame + 10] == rows + [f"S\t{ids[0]}\t"]

    return lines.count("writer safety timeout")

def host():
    ticks = list(map(int, Path("/proc/stat").read_text().splitlines()[0].split()[1:9]))
    pressure = Path("/proc/pressure/cpu").read_text().splitlines()[0]
    return time.monotonic_ns(), sum(ticks), ticks[3], int(pressure.split("total=")[1])


def load(a, b):
    return (100 * (b[2] - a[2]) / max(1, b[1] - a[1]),
            100000 * (b[3] - a[3]) / max(1, b[0] - a[0]))


def wait_for(app, log, marker):
    until = time.monotonic() + 40
    while marker not in log.read_bytes():
        if app.poll() is not None or time.monotonic() > until:
            raise RuntimeError((marker, log, log.read_bytes()[-400:]))
        time.sleep(.02)


def command(*args):
    subprocess.run(args, check=True, timeout=5)


def pressure_stats(lines):
    reports = [list(map(int, line.split()[1:])) for line in lines if line.startswith("pressure ")]
    assert len(reports) == 1
    requests, runs, blocked, overlap = reports[0]
    assert requests >= runs >= max(blocked, overlap) >= 0
    return dict(high_requests=requests, high_runs=runs, high_blocked=blocked, high_overlap=overlap)


def wait_samples(lines, mode):
    limit = budgets[mode]
    assert [s for s in lines if s.startswith("budget ")] == ([f"budget {limit}"] if limit else [])
    samples = {}
    for line in lines:
        if line.startswith("backpressure "):
            index, ticket, timeout, ns = map(int, line.split()[1:])
            assert limit and index > 0 and index not in samples and ticket > 0
            if mode != "waladaptive":
                assert ticket == len(samples) + 1
            assert ns >= 0 and timeout in (0, 1) and (not timeout or ns >= limit * 1_000_000)
            samples[index] = (ticket, timeout, ns)
    return samples


def verify_decisions(lines, waits, folder):
    # Reconstruct high-water crossings and reuse from the raw WAL hook counts.
    # A commit number is also the zero-based index of the following BEGIN.
    sequence = [list(map(int, s.split()[1:])) for s in lines if s.startswith("decision ")]
    trace = []
    expected = {}
    previous = last = requests = 0
    for i, (commit, frames, completed, full, high, armed) in enumerate(sequence, 1):
        assert i == commit and 0 <= completed <= requests and frames > 0
        if frames < previous:
            last = 0
        previous = frames
        assert high == int(frames >= (last + 1000 if last else 1500))
        if not high:
            assert not armed
            continue
        reason = ("first" if not last else "pending" if completed != requests else
                  "incomplete" if not full else "growth")
        assert armed == int(reason == "growth")
        last = frames
        requests += 1
        if armed and commit < len(sequence):
            expected[commit] = requests
        trace.append(dict(commit=commit, frames=frames, completed=completed, full=full,
                          reason=reason, armed=armed))
    assert requests == pressure_stats(lines)["high_requests"]
    assert {index: sample[0] for index, sample in waits.items()} == expected
    if trace:
        save(folder / "decisions.csv", trace)
    return trace


def passive_stats(lines):
    reports = [list(map(int, line.split()[1:])) for line in lines if line.startswith("passive ")]
    assert len(reports) == 1, reports
    threshold, requests, attempts, partial, busy, elapsed, truncate_rc = reports[0]
    high = pressure_stats(lines)["high_runs"] if any(s.startswith("pressure ") for s in lines) else 0
    assert requests >= attempts - high >= 0 and 0 <= partial + busy <= attempts
    assert (attempts > 0 and elapsed > 0) or (threshold == 1500 and attempts == elapsed == 0)
    return dict(threshold=threshold, requests=requests, attempts=attempts, partial=partial,
                busy=busy, elapsed_us=elapsed / 1000, truncate_rc=truncate_rc)


def hybrid_stats(lines):
    reports = [list(map(int, line.split()[1:])) for line in lines if line.startswith("hybrid ")]
    assert len(reports) == 1
    idle_ms, largest, foreground, blocked, elapsed = reports[0]
    assert idle_ms == 50 and 0 <= blocked <= foreground and (foreground > 0) == (elapsed > 0)
    return dict(idle_ms=idle_ms, max_frames=largest, writer_attempts=foreground,
                writer_blocked=blocked, writer_checkpoint_us=elapsed / 1000)


def idle_scenario(held):
    folder = run / ("stale-reader" if held else "idle")
    folder.mkdir()
    events, times = folder / "events.log", folder / "worker.log"
    path = folder / "copy/table/books.sqlite3"
    args = [run / "desktop", fixtures / "editable.rshb", source, version,
            "--edit-copy", folder / "copy", "--async-writes"]
    env = dict(os.environ, PAGED_TEST_JOURNAL=tested_mode, PAGED_IDLE_TRACE="1")
    env.pop("PAGED_PASSIVE_CASE", None)
    env.pop("PAGED_STALL_ADAPTIVE", None)
    with events.open("wb") as output, times.open("wb") as err:
        app = subprocess.Popen(args, stdout=output, stderr=err, env=env)
    records = []
    try:
        wait_for(app, events, b"ready\n")
        time.sleep(.18)
        command(run / "click", "200", "140")
        wait_for(app, events, b"frame 0 23760")
        with closing(sqlite3.connect(path, timeout=0)) as reader:
            if held:
                reader.execute("BEGIN")
                assert reader.execute("SELECT f1_pages FROM records WHERE position=0").fetchone() == (1,)
            # Wait for the actual idle worker after each real shortcut. Hold an
            # old snapshot long enough to cross the high-water threshold.
            count = 63 if held else 3
            for step in range(1, count + 1):
                blocked = held and step <= count - 2
                if held and step == count - 1:
                    assert reader.execute("SELECT f1_pages FROM records WHERE position=0").fetchone() == (1,)
                    reader.rollback()
                symbol = "v" if step == 1 else ("z" if step % 2 == 0 else "y")
                command("wtype", "-M", "ctrl", "-k", symbol, "-m", "ctrl")
                wait_for(app, times, f"idle {step} ".encode())
                line = next(s for s in times.read_text().splitlines() if s.startswith(f"idle {step} "))
                frames, copied, ns = map(int, line.split()[2:])
                assert ns >= 50_000_000 and frames > 0 and (frames > copied) == blocked
                check_database(path, new if step % 2 else old)
                records.append(dict(step=step, held=blocked, frames=frames, copied=copied,
                                    idle_us=ns / 1000, wal_bytes=Path(str(path) + "-wal").stat().st_size))
            if held:
                assert records[-3]["frames"] >= 1500 and records[-1]["frames"] < records[-2]["frames"]
        command("swaymsg", "-q", f"[pid={app.pid}] kill")
        assert app.wait(timeout=5) == 0
        lines = times.read_text().splitlines()
        stats = passive_stats(lines)
        pressure = hybrid_stats(lines)
        high = 0
        if background_only:
            pressure.update(pressure_stats(lines))
            high = pressure["high_runs"]
            assert high == pressure["high_blocked"] and bool(high) == held
            assert pressure["writer_attempts"] == pressure["writer_blocked"] == 0
            if backpressure:
                samples = wait_samples(lines, tested_mode)
                if adaptive:
                    decisions = verify_decisions(lines, samples, folder)
                    assert not samples
                    if held:
                        assert any(d["reason"] == "incomplete" for d in decisions)
                else:
                    assert len(samples) == high and all(ns == 0 for _, _, ns in samples.values())
        else:
            assert pressure["writer_attempts"] == pressure["writer_blocked"] and bool(pressure["writer_blocked"]) == held
        assert stats["attempts"] - high == stats["requests"] == count and stats["truncate_rc"] == 0
        assert stats["partial"] == (count - 2 if held else 0) + high
        assert events.read_text().splitlines().count("write drained") == count
        check_database(path, new)
        save(folder / "idle.csv", records)
        print(f"PASS {folder.name} {count} idle checkpoints {pressure}", flush=True)
    finally:
        if app.poll() is None:
            app.kill()
            app.wait(timeout=5)


def closing_scenario(case, mode=tested_mode):
    folder = run / (f"{case}-{mode}" if backpressure else case)
    folder.mkdir()
    events, times = folder / "events.log", folder / "worker.log"
    path = folder / "copy/table/books.sqlite3"
    args = [run / "desktop", fixtures / "editable.rshb", source, version,
            "--edit-copy", folder / "copy", "--async-writes"]
    env = dict(os.environ, PAGED_TEST_JOURNAL=mode, PAGED_PASSIVE_CASE=case)
    with events.open("wb") as output, times.open("wb") as err:
        app = subprocess.Popen(args, stdout=output, stderr=err, stdin=subprocess.PIPE, env=env)

    def key(symbol):
        command("wtype", "-s", "40", "-M", "ctrl", "-k", symbol, "-m", "ctrl", "-s", "40")

    def close():
        command("swaymsg", "-q", f"[pid={app.pid}] kill")

    def release(token):
        app.stdin.write(token)
        app.stdin.flush()

    try:
        wait_for(app, events, b"ready\n")
        time.sleep(.18)
        command(run / "click", "200", "140")
        wait_for(app, events, b"frame 0 23760")
        key("v")
        wait_for(app, times, b"paused commit")
        key("z")
        key("y")
        wait_for(app, events, b"write queued redo 3")
        close()
        wait_for(app, events, b"write closing 3")
        assert app.poll() is None and b"write done" not in events.read_bytes()
        check_database(path)
        with closing(sqlite3.connect(path, timeout=0)) as peer:
            if case == "reader":
                peer.execute("BEGIN")
                assert peer.execute("SELECT f1_pages FROM records WHERE position=0").fetchone() == (1,)
            release(b"c")
            if case == "veto":
                wait_for(app, events, b"write failed paste invalid: SQLite store canceled 2")
                assert app.poll() is None and b"write done" not in events.read_bytes()
                check_database(path)
                key("s")
                wait_for(app, events, b"write drained")
                close()
            wait_for(app, times, b"joining passive")
            assert b"paused passive" in times.read_bytes() and app.poll() is None
            assert b"exit 0" not in events.read_bytes()
            check_database(path, new)
            release(b"p")
            assert app.wait(timeout=10) == 0
            lines = events.read_text().splitlines()
            actions = ["paste"] if case == "veto" else ["paste", "undo", "redo"]
            assert [s for s in lines if s.startswith("write done")] == [f"write done {a} 1" for a in actions]
            assert lines.index("write drained") < lines.index("writer joined") < lines.index("filter joined") < lines.index("exit 0")
            stats = passive_stats(times.read_text().splitlines())
            assert stats["threshold"] == 1 and stats["requests"] == len(actions)
            if backpressure:
                samples = wait_samples(times.read_text().splitlines(), mode)
                if case == "veto" or mode == "waladaptive":
                    assert not samples
                else:
                    # The worker is still gated during both undo and redo.
                    # Only undo should consume the first commit's wait budget.
                    assert list(samples) == [1] and samples[1][1] == 1
                    stats["timeout_us"] = samples[1][2] / 1000
            if case == "reader":
                assert stats["partial"] > 0 and stats["truncate_rc"] == sqlite3.SQLITE_BUSY
                assert peer.execute("SELECT f1_pages FROM records WHERE position=0").fetchone() == (1,)
                peer.rollback()
                assert peer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone() == (0, 0, 0)
            else:
                assert stats["truncate_rc"] == stats["partial"] == stats["busy"] == 0
            assert peer.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        check_database(path, new)
        print(f"PASS {folder.name} queued close, worker join, rows and FTS5 {stats}", flush=True)
    finally:
        if app.poll() is None:
            app.kill()
            app.wait(timeout=5)
        app.stdin.close()


def commit_parts(record, i, commit_ns, mode):
    index, *values = record
    assert index == i and len(values) == 12 and min(values) >= 0, record
    measured, counts = values[:6], values[6:]
    assert sum(measured) <= commit_ns and measured[1] and counts[1], record
    if mode.startswith("wal"):
        assert counts[3] and not counts[4], record
    else:
        assert measured[0] and counts[0] and counts[2], record
        # PERSIST clears the journal header by writing it. No delete or truncate.
        assert counts[-2:] == [int(mode == "delete"), int(mode == "truncate")], (mode, record)
    measured.append(commit_ns - sum(measured))
    return dict(zip(io_metrics, [ns / 1000 for ns in measured] + counts, strict=True))


def close_window(app):
    # A timed Popen.wait() on this host polls with exponential backoff.
    # Observe process exit independently of how quickly swaymsg itself exits.
    fd = os.pidfd_open(app.pid)
    try:
        start = time.monotonic_ns()
        with subprocess.Popen(["swaymsg", "-q", f"[pid={app.pid}] kill"]) as request:
            try:
                ready, _, _ = select([fd], [], [], 5)
                elapsed = time.monotonic_ns() - start
                assert ready and app.wait() == 0 and request.wait(timeout=5) == 0
            finally:
                if request.poll() is None:
                    request.kill()
        return elapsed / 1000
    finally:
        os.close(fd)


def search_window(app, events, ime):
    # Look only at new frames. Each run repeats the same query.
    def wait(offset, marker):
        until = time.monotonic() + 5
        with events.open("rb") as log:
            while True:
                log.seek(offset)
                data = log.read()
                if marker in data:
                    return data
                if app.poll() is not None or time.monotonic() > until:
                    raise RuntimeError((marker, data[-500:]))
                time.sleep(.01)

    offset = events.stat().st_size
    command(run / "click", "150", "70")
    wait(offset, b"search focus\n")
    query = "Book 00000"
    ime.stdin.write(f"c{query}\n")
    ime.stdin.flush()
    for total, indexed, text in [(9, 1, query), (100000, 0, "")]:
        if not text:
            offset = events.stat().st_size
            command("wtype", "-k", "Escape")
        frame = wait(offset, f"S\t{ids[0]}\t{text}\nframe ".encode())
        assert b"filter applied " in frame
        expected = [f"P\t{total}\t0\t{indexed}"] + [
            f"R\t{row}\t{title}\tAda\t{pages}" for row, title, pages in old]
        assert ("\n".join(expected) + "\n").encode() in frame
    offset = events.stat().st_size
    command(run / "click", "200", "140")
    wait(offset, f"frame 0 {ids[0]} ".encode())


def snapshot(db):
    rows = db.execute("SELECT id,f2_title,f1_pages FROM records ORDER BY position LIMIT 8").fetchall()
    assert rows in (old, new)
    assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
    sql = "SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ? ORDER BY rowid"
    # The case-sensitive trigram index stores lowercased text.
    for term, matches in [("atlas", sorted(ids) if rows == new else []),
                          ('"book 000001"', [ids[0]] if rows == old else [])]:
        actual = [row for row, in db.execute(sql, (term,))]
        assert actual == matches, (rows, term, actual)
    return rows == new


def idle_checkpoint(app, times, wal_file, policy, span):
    # All policies use the same idle interval and private control key.
    step = span["last"]
    time.sleep(.150)
    prefix = f"reclaim {step} "
    command("wtype", "-k", "F8")
    wait_for(app, times, prefix.encode())
    line = next(s for s in times.read_text().splitlines() if s.startswith(prefix))
    before, after, rc, frames, copied, ns = map(int, line.split()[2:])
    assert before == after
    state = wal_file.stat()
    if policy == "idle":
        assert ns > 0
        if span["held"]:
            assert rc == sqlite3.SQLITE_BUSY and 0 <= copied < frames
            assert state.st_size == span["wal_bytes"]
        else:
            assert rc == sqlite3.SQLITE_OK and frames == copied == state.st_size == 0
    else:
        assert rc == -1 and ns == 0 and state.st_size == span["wal_bytes"]
    span.update(policy=policy, data_version=before, truncate_rc=rc, checkpoint_frames=frames,
                copied_frames=copied, ui_checkpoint_us=ns / 1000,
                idle_bytes=state.st_size, allocated_bytes=state.st_blocks * 512)


def soak_spans(app, events, times, database, wal_file, policy):
    uri = database.as_uri() + "?mode=ro"
    spans = []
    previous = 0
    with closing(sqlite3.connect(uri, uri=True)) as reader, closing(sqlite3.connect(uri, uri=True)) as live, \
            subprocess.Popen([run / "ime", run], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as ime:
        assert ime.stdout.readline() == "ready\n"
        schedule = [((100,) * 2, False), ((100,) * 4, True), ((100,) * 4, False)] if reclaim else [
            (soak_round, i in held_rounds) for i in range(1, 11)]
        for counts, held in schedule:
            if held:
                reader.execute("BEGIN")
                assert not snapshot(reader)
            for count in counts:
                step = previous + count
                before = host()
                command("wtype", "-k", "F9")
                prefix = f"gap {step} "
                changed = unchanged = 0
                until = time.monotonic() + 40
                while prefix.encode() not in times.read_bytes():
                    if app.poll() is not None or time.monotonic() > until:
                        raise RuntimeError((step, times.read_bytes()[-300:], events.read_bytes()[-300:]))
                    live.execute("BEGIN")
                    edited = snapshot(live)
                    live.rollback()
                    if edited:
                        changed += 1
                        if held:
                            assert reader.in_transaction and not snapshot(reader)
                    else:
                        unchanged += 1
                    time.sleep(.04)
                idle, pressure = load(before, host())
                lines = times.read_text().splitlines()
                start = max(previous, 16)
                _, _, _, t0, w0, _ = next(s.split() for s in lines if s.startswith(f"span {start} "))
                _, _, frames, t1, w1, rss = next(s.split() for s in lines if s.startswith(prefix))
                wait = 100 * (int(w1) - int(w0)) / (int(t1) - int(t0))
                memory = Path(f"/proc/{app.pid}/smaps_rollup").read_text().splitlines()
                private = sum(int(s.split()[1]) for s in memory if s.startswith(("Private_Clean:", "Private_Dirty:")))
                assert private > 0 and wait >= 0
                spans.append(dict(first=start + 1, last=step, pace="continuous" if count == 600 else "intermittent",
                                  held=held, frames=int(frames), wal_bytes=wal_file.stat().st_size,
                                  rss_kib=int(rss), private_kib=private, old_reads=unchanged, new_reads=changed,
                                  idle_pct=idle, pressure_pct=pressure, wait_pct=wait,
                                  accepted=idle >= 50 and pressure <= 10 and wait <= 5))
                if reclaim:
                    idle_checkpoint(app, times, wal_file, policy, spans[-1])
                if limits:
                    spans[-1].update(policy=policy, allocated_bytes=wal_file.stat().st_blocks * 512)
                save(times.parent / "spans.csv" if reclaim or limits else "spans.csv", spans)
                check_database(database)
                if count == 600 or (reclaim and step in (100, 500, 800)):
                    search_window(app, events, ime)
                if not reclaim and step < 10000:
                    time.sleep(.150)
                previous = step
            if held:
                assert not snapshot(reader)
                reader.rollback()
            if not reclaim:
                print(f"{times.parent.name} verified {previous} commits, WAL {frames} frames, RSS {rss} KiB", flush=True)
    assert ime.returncode == 0
    return spans


def verify_spans(info, samples, spans, trace):
    assert (len(samples), len(spans)) == ((984, 10) if reclaim else (9984, 50))
    frames = [int(s.split()[2]) for s in trace if s.startswith("decision ")]
    assert max(frames) == info["max_frames"]
    assert info["bg_partial"] and info["high_blocked"]
    cursor = 0
    for span in spans:
        assert span["frames"] == frames[span["last"] - 1]
        for commit in range(span["first"], span["last"] + 1):
            samples[cursor].update(commit=commit, frames=frames[commit - 1], held=span["held"],
                                   pace=span["pace"], accepted=span["accepted"])
            cursor += 1
    assert cursor == len(samples)
    ranges = [(200, 600)] if reclaim else [
        ((i - 1) * sum(soak_round), i * sum(soak_round)) for i in held_rounds]
    for start, end in ranges:
        pinned = frames[start:end]
        assert all(b > a for a, b in zip(pinned, pinned[1:]))
        assert min(frames[end:end + (400 if reclaim else soak_round[0])]) < pinned[-1]
        reads = [s for s in spans if start < s["last"] <= end]
        assert sum(s["new_reads"] for s in reads) and sum(s["old_reads"] for s in reads)


def distribution(values):
    values = sorted(values)
    n = len(values)
    return dict(n=n, median=statistics.median(values) if n else None,
                p95=values[math.ceil(.95 * n) - 1] if n >= 20 else None,
                p99=values[math.ceil(.99 * n) - 1] if n >= 100 else None,
                maximum=values[-1] if n else None)


def summarize_soak(info, samples, spans):
    save("events.csv", samples)
    save("trials.csv", [info])
    summary = []
    for pace, held in [(p, h) for p in ("continuous", "intermittent") for h in (False, True)]:
        data = [r for r in samples if r["accepted"] and r["pace"] == pace and r["held"] == held]
        for metric in ("transaction_us", "commit_us", "data_us", "group_us"):
            stats = distribution(r[metric] for r in data if r[metric] is not None)
            summary.append(dict(pace=pace, held=held, metric=metric, **stats))
    save("summary.csv", summary)
    print("PASS 10000 commits, two held snapshots, WAL reuse, SQLite/FTS5 and 10 filter cycles.",
          sum(s["accepted"] for s in spans), "of 50 spans accepted for latency.", flush=True)


def trial(label, mode, burst, pause_ms, *, gaps=False, stall=False, policy=None):
    queued = mode != "sync"
    folder = run / label
    folder.mkdir()
    events, times = folder / "events.log", folder / "timing.log"
    database = folder / "copy/table/books.sqlite3"
    wal_file = database.with_name(database.name + "-wal")
    args = [run / "desktop", fixtures / "editable.rshb", source, version, "--edit-copy", folder / "copy"]
    if queued:
        args.append("--poll-writes" if mode == "poll" else "--async-writes")
    env = os.environ.copy()
    env.pop("PAGED_LIMIT_MIB", None)
    if limits:
        assert policy in limit_policies
        env["PAGED_LIMIT_MIB"] = policy
    if reclaim:
        assert policy in policies
        env["PAGED_RECLAIM_POLICY"] = policy
    env.pop("RSH_BENCH_BURST", None)
    env.pop("PAGED_TEST_JOURNAL", None)
    env.pop("PAGED_PASSIVE_CASE", None)
    env.pop("PAGED_IDLE_TRACE", None)
    env.pop("PAGED_INPUT_GAPS", None)
    env.pop("PAGED_STALL_ADAPTIVE", None)
    if stall:
        env["PAGED_STALL_ADAPTIVE"] = "1"
    if gaps:
        env["PAGED_INPUT_GAPS"] = "1"
    if journals:
        env["PAGED_TEST_JOURNAL"] = mode
    if burst:
        env["RSH_BENCH_BURST"] = "1"
    with events.open("wb") as output, times.open("wb") as err:
        app = subprocess.Popen(args, stdout=output, stderr=err, env=env,
                               stdin=subprocess.PIPE if stall else None)
    try:
        wait_for(app, events, b"ready\n")
        time.sleep(.18)
        command(run / "click", "200", "140")
        wait_for(app, events, b"frame 0 23760")
        time.sleep(.1)
        before = host()
        if soak or reclaim:
            spans = soak_spans(app, events, times, database, wal_file, policy)
        else:
            command("wtype", "-k", "F9")
        if gaps and not (soak or reclaim):
            boundaries = []
            for step in range(16, 116, 16):
                prefix = f"gap {step} "
                wait_for(app, times, prefix.encode())
                line = next(line for line in times.read_text().splitlines() if line.startswith(prefix))
                time.sleep(.150)
                check_database(database)
                boundaries.append(dict(mode=mode, commits=step, frames=int(line.split()[2]),
                                       wal_bytes=wal_file.stat().st_size))
                command("wtype", "-k", "F9")
        wait_for(app, times, b"timing complete")
        if stall:
            # Keep the first eligible checkpoint paused through the entire
            # replay. All edits must finish before the worker can resume.
            assert b"paused adaptive" in times.read_bytes()
            check_database(database)
            app.stdin.write(b"a")
            app.stdin.flush()
        idle, pressure = load(before, host())
        memory = Path(f"/proc/{app.pid}/smaps_rollup").read_text()
        (folder / "smaps.txt").write_text(memory)
        private = sum(int(line.split()[1]) for line in memory.splitlines()
                      if line.startswith(("Private_Clean:", "Private_Dirty:")))
        if pause_ms:
            time.sleep(pause_ms / 1000)
        wal_bytes = wal_file.stat().st_size if wal_file.exists() else 0
        if hybrid:
            close_us = close_window(app)
        else:
            close_start = time.monotonic_ns()
            command("swaymsg", "-q", f"[pid={app.pid}] kill")
            assert app.wait(timeout=5) == 0
            close_us = (time.monotonic_ns() - close_start) / 1000
    finally:
        if app.poll() is None:
            app.kill()
            app.wait(timeout=5)
        if stall:
            app.stdin.close()
    trace = times.read_text().splitlines()
    meta = next(line for line in trace if line.startswith("sample "))
    width, warm, groups, worker, elapsed, ui_wait, writer_wait, baseline, rss, peak = map(int, meta.split()[1:])
    maintenance_wait = 0
    if passive:
        maintenance_wait = int(next(s.split()[1] for s in trace if s.startswith("maintenance_wait ")))
    assert width == (4 if burst else 1) and worker == queued
    records = [list(map(int, line.split()[1:])) for line in trace if line.startswith("key ")]
    settings = next(line.split() for line in trace if line.startswith("journal "))
    journal, synchronous = settings[1], int(settings[3])
    if wal:
        pages = int(mode[3:]) if mode in ("wal100", "wal1000") else 0
        assert journal == ("wal" if mode.startswith("wal") else "delete") and synchronous == 2
        assert bool(wal_bytes) == (journal == "wal" and policy != "idle")
        if journal == "wal":
            assert f"wal_autocheckpoint {pages}" in trace
    elif journals:
        assert journal == mode and synchronous >= 2
    breakdown = [list(map(int, line.split()[1:])) for line in trace if line.startswith("phases ")]
    assert len(breakdown) == len(records) == (warm + groups) * 4
    io_records = [list(map(int, line.split()[1:])) for line in trace if line.startswith("io ")]
    assert len(io_records) == (len(records) if profile_io else 0)
    timeouts = check_frames(events, mode, len(records))
    after_close = wal_file.stat().st_size if wal_file.exists() else 0
    check_database(database)
    samples = []
    waits = wait_samples(trace, mode) if backpressure else {}
    for i, (index, push, dequeue, begin, commit, rows, feedback, present) in enumerate(records):
        assert index == i and push <= dequeue <= begin < commit <= rows and present > 0
        if i:
            assert records[i - 1][4] <= begin and records[i - 1][5] < rows
        if i % width == 0:
            assert dequeue <= feedback <= rows
        phase, *times_ns = breakdown[i]
        assert phase == i and times_ns[6:] == [16, 16, 1, 35], breakdown[i]
        durations = times_ns[:6]
        durations.append(commit - begin - sum(durations))
        assert min(durations) >= 0 and all(durations[:6])
        io = commit_parts(io_records[i], i, durations[5], mode) if profile_io else {}
        if wal:
            # Only WAL transactions that write back main DB pages qualify.
            io["checkpoint_write"] = int(journal == "wal" and io["db_write_bytes"] > 0)
            if mode in budgets:
                assert io["db_write_bytes"] == io["db_syncs"] == 0
        if backpressure:
            ticket, timeout, wait_ns = waits.get(i, (0, 0, 0))
            assert wait_ns <= durations[0]
            io.update(ticket=ticket, timeout=timeout, backpressure_us=wait_ns / 1000)
        if i < warm * 4:
            continue
        samples.append(dict(trial=label, cycle=i // 4 - warm, action=keys[i % 4], slot=i % 4 + 1,
                            **dict(zip(components, (v / 1000 for v in durations))), **io,
                            dispatch_us=(dequeue - push) / 1000, transaction_us=(commit - begin) / 1000,
                            postcommit_us=(rows - commit) / 1000, data_us=(rows - push) / 1000,
                            surface_us=present / 1000, first_us=(feedback - push) / 1000 if feedback else None,
                            group_us=(rows - records[i + 1 - width][1]) / 1000 if (i + 1) % width == 0 else None))
    sidecar = folder / "copy/table/books.sqlite3-journal"
    info = dict(trial=label, mode=mode, journal=journal, synchronous=synchronous,
                journal_bytes=sidecar.stat().st_size if sidecar.exists() else 0, safety_timeouts=timeouts, pace="burst" if burst else "single",
                idle_pct=round(idle, 2), pressure_pct=round(pressure, 2),
                wait_pct=round(100 * (ui_wait + writer_wait + maintenance_wait) / elapsed, 2),
                warm_rss_kib=baseline, final_rss_kib=rss, peak_rss_kib=peak, private_kib=private)
    if wal:
        info.update(autocheckpoint_pages=pages, wal_bytes_open=wal_bytes,
                    wal_bytes_closed=after_close, close_us=close_us)
    if passive:
        stats = dict(threshold=0, requests=0, attempts=0, partial=0, busy=0, elapsed_us=0, truncate_rc=None)
        if mode in ("walbg", "walhybrid") or mode in budgets:
            stats = passive_stats(trace)
            assert stats["truncate_rc"] == 0
            if mode == "walbg":
                assert stats["threshold"] == 1000 and stats["requests"] < len(records) // 2
                assert not any(row["checkpoint_write"] for row in samples)
            else:
                assert stats["threshold"] == 1500 and stats["requests"] == len(records)
        if hybrid:
            info["preclose_pause_ms"] = pause_ms
            pressure = dict(idle_ms=None, max_frames=None, writer_attempts=None,
                            writer_blocked=None, writer_checkpoint_us=None)
            if background_only:
                pressure.update(high_requests=None, high_runs=None, high_blocked=None, high_overlap=None)
            if mode == "walhybrid" or mode in budgets:
                pressure.update(hybrid_stats(trace))
                if mode in budgets:
                    pressure.update(pressure_stats(trace))
                    assert pressure["high_runs"] > 0 and pressure["writer_attempts"] == 0
                    if backpressure:
                        assert all(i < len(records) for i in waits)
                        if mode == "waladaptive":
                            assert sum(s.startswith("decision ") for s in trace) == len(records)
                            decisions = verify_decisions(trace, waits, folder)
                            if stall:
                                assert len(waits) == 1 and next(iter(waits.values()))[1] == 1
                                assert any(d["reason"] == "pending" for d in decisions)
                        elif budgets[mode]:
                            assert pressure["high_requests"] - len(waits) in (0, 1)
                        info.update(budget_ms=budgets[mode], tickets=len(waits),
                                    waited=sum(ns > 0 for _, _, ns in waits.values()),
                                    timeouts=sum(t for _, t, _ in waits.values()),
                                    backpressure_us=sum(ns for _, _, ns in waits.values()) / 1000)
                else:
                    assert pressure["writer_attempts"] > 0
                assert not pause_ms or stats["attempts"] > (pressure.get("high_runs") or 0)
            info.update(pressure)
        assert after_close == 0
        info["maintenance_wait_us"] = maintenance_wait / 1000
        info.update({"bg_" + k: v for k, v in stats.items()})
    print(label, "idle", info["idle_pct"], "pressure", info["pressure_pct"],
          "run queue", info["wait_pct"], flush=True)
    if soak or reclaim:
        with closing(sqlite3.connect(database.as_uri() + "?mode=ro", uri=True)) as db:
            assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        verify_spans(info, samples, spans, trace)
        if limits:
            verify_limits(info, samples, spans, trace, policy)
            save(folder / "events.csv", samples)
            save(folder / "trials.csv", [info])
            return info, samples, spans
        if reclaim:
            assert f"retention {policy} {retention_limit if policy == 'limit' else -1}" in trace
            assert len({s["data_version"] for s in spans}) == 1
            peak_held = spans[5]["wal_bytes"]
            assert peak_held > retention_limit and wal_bytes == spans[-1]["idle_bytes"]
            if policy == "retain":
                assert wal_bytes >= peak_held
            if policy == "limit":
                assert any(s["idle_bytes"] == retention_limit for s in spans[6:])
                assert any(r["journal_truncates"] and r["commit"] > 600 for r in samples)
            info.update(policy=policy, held_bytes=peak_held, idle_allocated=spans[-1]["allocated_bytes"],
                        ui_checkpoint_us=sum(s["ui_checkpoint_us"] for s in spans))
            for row in samples:
                row["policy"] = policy
            return info, samples, spans
        summarize_soak(info, samples, spans)
    elif gaps:
        assert len(records) == 116
        save(folder / "boundaries.csv", boundaries)
    return info, samples


def drive():
    check_database(source)
    keyboard = subprocess.Popen(["wtype", "-s", "2400000" if limits or recovery else "600000"])
    owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", payload])
    try:
        for _ in range(80):
            time.sleep(.025)
            clip = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
            if clip.stdout.decode() == payload:
                break
        else:
            raise AssertionError("Private clipboard unavailable")
        if recovery:
            sys.path.insert(0, str(Path(__file__).parent))
            from limit_recovery import exercise
            exercise(sys.modules[__name__])
            return
        if reclaim or limits:
            measure_retention()
            return
        if soak:
            wait_for_idle(time.monotonic() + 420)
            trial("soak", tested_mode, True, 150, gaps=True)
            return
        if passive:
            for case in ("close", "veto", "reader"):
                for mode in (modes[1:] if backpressure else (tested_mode,)):
                    closing_scenario(case, mode)
        if hybrid:
            for held in (False, True):
                idle_scenario(held)
        if background_only:
            # Exclude these three paced controls from latency and host-load summaries.
            controls = []
            for mode in modes:
                info, _ = trial("gaps-" + mode, mode, True, 150, gaps=True)
                controls.append(info)
            save("gaps.csv", controls)
        if adaptive:
            blocked, _ = trial("stalled", tested_mode, True, 0, stall=True)
            save("stalled.csv", [blocked])
            print("PASS timeout once, remaining edits and FTS5 committed before worker release", flush=True)
        measure()
    finally:
        for child in (owner, keyboard):
            if child.poll() is None:
                child.terminate()
                child.wait(timeout=5)
        assert hashlib.sha256(source.read_bytes()).digest() == original


def save(file, rows):
    with (run / file).open("w", newline="") as output:
        writer = csv.DictWriter(output, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def summarize(trials, samples):
    summary, tail, checkpoints = [], [], []
    assert len({t["synchronous"] for t in trials}) == 1
    for pace in ("single", "burst"):
        for mode in modes:
            subset = [t for t in trials if t["accepted"] and t["mode"] == mode and t["pace"] == pace]
            chosen = {t["trial"] for t in subset}
            rows = [s for s in samples if s["trial"] in chosen]
            assert len(chosen) == 4 and len(rows) == 400
            if wal and mode.startswith("wal"):
                for write in (0, 1):
                    if (mode == "walbg" or mode in budgets) and write:
                        continue
                    values = sorted(r["transaction_us"] for r in rows if r["checkpoint_write"] == write)
                    assert values, (mode, pace, write)
                    checkpoints.append(dict(pace=pace, mode=mode, checkpoint_write=write, n=len(values),
                                            median_us=statistics.median(values), max_us=values[-1]))
            # Attribute the slowest 5% using the same events across components.
            # Summing per-component percentiles would hide correlated stalls.
            tail.extend(sorted(rows, key=lambda r: r["transaction_us"], reverse=True)[:20])
            for metric in ("dispatch_us", "first_us", "transaction_us", *components, *io_metrics, "postcommit_us", "data_us",
                           "group_us", "surface_us", "final_rss_kib", "peak_rss_kib", "private_kib"):
                data = subset if metric.endswith("kib") else rows
                values = sorted(r[metric] for r in data if r[metric] is not None)
                median = statistics.median(values)
                p95 = values[math.ceil(len(values) * .95) - 1] if len(values) >= 20 else None
                summary.append(dict(pace=pace, mode=mode, metric=metric, n=len(values), median=median,
                                    p95=p95, minimum=values[0], maximum=values[-1]))
                print(pace, mode, metric, len(values), round(median, 2), round(p95, 2) if p95 is not None else "-")
    save("summary.csv", summary)
    save("slowest.csv", tail)
    if wal:
        save("checkpoints.csv", checkpoints)
    if hybrid:
        closes = []
        for mode in modes:
            for pause_ms in (0, 150):
                subset = [t for t in trials if t["accepted"] and t["mode"] == mode
                          and t["preclose_pause_ms"] == pause_ms]
                assert len(subset) == 4 and sum(t["pace"] == "burst" for t in subset) == 2
                values = [t["close_us"] for t in subset]
                closes.append(dict(mode=mode, preclose_pause_ms=pause_ms, n=len(values),
                                   median_us=statistics.median(values), min_us=min(values), max_us=max(values)))
        save("close.csv", closes)


def wait_for_idle(deadline):
    while time.monotonic() <= deadline:
        before = host()
        time.sleep(1)
        idle, pressure = load(before, host())
        if idle >= 60 and pressure <= 10:
            return
        print(f"Waiting for host idle={idle:.1f}% pressure={pressure:.1f}%", flush=True)
        time.sleep(2)
    raise RuntimeError("Host remained busy. Raw trials retained without a combined summary.")


def verify_limits(info, samples, spans, trace, policy):
    target = -1 if policy == "retain" else int(policy) * 1024 * 1024
    assert f"retention {policy} {target}" in trace
    calls = [tuple(map(int, s.split()[1:])) for s in trace if s.startswith("truncate_to ")]
    # The VFS records successful xTruncate calls, independently of the
    # boundary samples. WAL growth can resume well before the next sample.
    assert calls == [(r["commit"], target) for r in samples if r["journal_truncates"]]
    assert bool(calls) == (target > 0)
    for row in samples:
        row.update(policy=policy, truncate_to=target if row["journal_truncates"] else None)
    info.update(policy=policy, limit_bytes=target, truncations=len(calls),
                truncate_us=sum(r["journal_truncate_us"] for r in samples),
                final_allocated=spans[-1]["allocated_bytes"])
    assert info["wal_bytes_open"] == spans[-1]["wal_bytes"]
    recoveries = []
    for cycle in held_rounds:
        end = cycle * sum(soak_round)
        pinned = next(s for s in spans if s["last"] == end)
        assert pinned["wal_bytes"] > max(target, 0)
        # A reader can start on a fully checkpointed main DB. The first
        # write may still reset an older WAL. Subsequent frames must stay
        # available until the held snapshot is released.
        first = end - sum(soak_round) + 1
        assert not any(first < commit <= end for commit, _ in calls)
        # A frame-count drop is the first observed reuse after release.
        # Compare adjacent commits even if the file grew past its pinned size.
        previous = pinned["frames"]
        for row in samples:
            if row["commit"] <= end:
                continue
            if row["frames"] < previous:
                break
            previous = row["frames"]
        else:
            raise AssertionError("No WAL reuse after release")
        assert row["commit"] <= end + soak_round[0]
        assert row["truncate_to"] == (target if target > 0 else None)
        recoveries.append(dict(policy=policy, released_at=end, held_bytes=pinned["wal_bytes"],
                               reuse_at=row["commit"], delay_commits=row["commit"] - end,
                               frames_before=previous, frames_after=row["frames"],
                               truncate_to=row["truncate_to"], truncate_us=row["journal_truncate_us"],
                               transaction_us=row["transaction_us"], data_us=row["data_us"]))
    save(run / info["trial"] / "recovery.csv", recoveries)


def measure_retention():
    # Compare the same intervals across copies, keeping busy intervals
    # for correctness and disk checks. Rotate only the short trials.
    trials, spans, events = [], [], []
    variants = limit_policies if limits else policies
    for i in range(1 if limits else len(variants)):
        group = []
        for policy in variants[i:] + variants[:i]:
            wait_for_idle(time.monotonic() + 420)
            group.append(trial(f"{i + 1}-{policy}", tested_mode, True, 150 if limits else 0,
                               gaps=True, policy=policy))
        matched, ends = [], []
        for column in zip(*(s for _, _, s in group), strict=True):
            assert len({(s["first"], s["last"], s["held"]) for s in column}) == 1
            ends.append(column[0]["last"])
            matched.append(all(span["accepted"] for span in column))
        for info, records, intervals in group:
            trials.append(info)
            for span, ok in zip(intervals, matched, strict=True):
                span.update(trial=info["trial"], matched=ok)
            for row in records:
                row["matched"] = matched[bisect_left(ends, row["commit"])]
            spans.extend(intervals)
            events.extend(records)
        save("trials.csv", trials)
        save("spans.csv", spans)
        save("events.csv", events)
    summary = []
    for policy in variants:
        data = [r for r in events if r["policy"] == policy and r["matched"]]
        for metric in ("transaction_us", "data_us", "group_us"):
            stats = distribution(r[metric] for r in data if r[metric] is not None)
            summary.append(dict(policy=policy, metric=metric, **stats))
        # Count only actual truncate calls. Thousands of zeros obscure the
        # cost of the few commits that reclaim space.
        calls = distribution(r["journal_truncate_us"] for r in data if r["journal_truncates"])
        summary.append(dict(policy=policy, metric="journal_truncate_us", **calls))
        total = sum(t["bg_requests"] for t in trials if t["policy"] == policy)
        print(f"PASS {policy} {total} commits, {len(data)} matched for latency", flush=True)
    save("summary.csv", summary)


def measure():
    # Balance comparison order within each pace. Repeat the entire trio on host contention.
    trials, samples = [], []
    deadline = time.monotonic() + 420
    a, b, c = modes
    orders = ((a, b, c), (c, b, a), (a, c, b), (b, c, a))
    for index, burst in enumerate((False, True, True, False, True, False, False, True)):
        order = orders[index // 2]
        # Each mode sees both paces twice for each exit condition.
        pause_ms = 150 if hybrid and index in (0, 2, 5, 7) else 0
        attempt = 0
        while True:
            wait_for_idle(deadline)
            attempt += 1
            trio = []
            for mode in order:
                label = f"{index + 1}-{attempt}-{'burst' if burst else 'single'}-{mode}"
                info, records = trial(label, mode, burst, pause_ms)
                trio.append(info)
                samples.extend(records)
            accepted = all(t["idle_pct"] >= 50 and t["pressure_pct"] <= 10 and t["wait_pct"] <= 5
                           for t in trio)
            for info in trio:
                info["accepted"] = accepted
            trials.extend(trio)
            save("trials.csv", trials)
            save("events.csv", samples)
            if accepted:
                break
            print("Repeating all three modes after host contention", flush=True)
    summarize(trials, samples)


drive()
