"""Exercise real Rattle writes with WAL on isolated synthetic Book copies."""
from contextlib import closing
import csv
from hashlib import sha256
import os
from pathlib import Path
from select import select
import sqlite3
import subprocess
import sys

fixtures, run = map(Path, sys.argv[1:])
source = fixtures / "viewer/table/books.sqlite3"
bundle = fixtures / "editable.rshb"
version = (fixtures / "index-format.txt").read_text().strip()
original = sha256(source.read_bytes()).digest()
paste = "paste=23760:城市地圖一\t421\n城市地圖二\t5000"
before = [(23760, "Book 000001", 1), (47517, "Book 000002", 2)]
after = [(23760, "城市地圖一", 421), (47517, "城市地圖二", 5000)]


def command(name, *actions):
    return [run / "desktop", bundle, source, version, "--edit-copy", run / name, *actions]


def environment(fault=None, pin=False):
    env = dict(os.environ, PAGED_TEST_JOURNAL="wal1000")
    env.pop("PAGED_WAL_FAULT", None)
    env.pop("PAGED_WAL_PIN", None)
    if pin:
        env["PAGED_WAL_PIN"] = "1"
    if fault:
        env["PAGED_WAL_FAULT"] = fault
    return env


def database(name):
    return run / name / "table/books.sqlite3"


def inspect(db, expected):
    assert db.execute("PRAGMA journal_mode").fetchone() == ("wal",)
    assert db.execute("SELECT id,f2_title,f1_pages FROM records ORDER BY position LIMIT 2").fetchall() == expected
    assert db.execute("SELECT format FROM rsh_fts_ready WHERE source='records'").fetchone() == (version,)
    for row, title, _ in before + after:
        hits = db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?",
                          ['"' + title.lower() + '"']).fetchall()
        assert hits == ([(row,)] if (row, title) in [r[:2] for r in expected] else []), (title, hits)


def reopen(name, expected):
    path = database(name)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert db.execute("SELECT count(*) FROM records").fetchone() == (100000,)
        inspect(db, expected)
    # Read in place. Copying only the main database would lose uncheckpointed frames.
    rust = subprocess.check_output([fixtures / "reference", run / name, "--selection", "query=城市地圖"],
                                   input=bundle.read_text(), text=True, timeout=20)
    matches = 0 if expected == before else 2
    assert f"P\t{matches}\t0\t1" in rust
    for row, title, pages in expected:
        assert f"R\t{row}\t{title}\tAda\t{pages}\n" in rust
    (run / (name + ".rust")).write_text(rust)
    # The normal Rattle viewer independently reopens the same store.
    view = subprocess.check_output([fixtures / "desktop", fixtures / "paged.rshb", path,
                                    version, "query=城市地圖"], text=True, timeout=20, stderr=subprocess.PIPE)
    assert f"P\t{matches}\t0\t1" in view
    for row, title, _ in expected:
        assert f"R\t{row}\t{title}\tAda\n" in view
    (run / (name + ".rattle")).write_text(view)


def pause(proc, log):
    for _ in range(24):
        assert select([proc.stderr], [], [], 10)[0], "missing pause"
        line = proc.stderr.readline()
        assert line, proc.poll()
        log.extend(line)
        if line == b"paused\n":
            return
    raise AssertionError("missing pause")


def snapshot(mode):
    name = "snapshot-" + mode
    log = bytearray()
    path = database(name)
    args = command(name, "--pause", paste, "--pause", "undo", "redo")
    with subprocess.Popen(args, env=environment(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as proc:
        try:
            pause(proc, log)
            with closing(sqlite3.connect(path, timeout=0)) as reader, closing(sqlite3.connect(path, timeout=0)) as peer:
                reader.execute("BEGIN")
                inspect(reader, before)
                proc.stdin.write(b"resume\n")
                pause(proc, log)
                inspect(reader, before)
                inspect(peer, after)
                if mode == "BLOCKED":
                    busy, frames, copied = peer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()
                    assert busy == 1 and frames > copied >= 0, (busy, frames, copied)
                    print(f"PASS held reader blocked TRUNCATE ({copied}/{frames} frames)")
                reader.rollback()
                if mode not in ("NONE", "BLOCKED"):
                    busy, frames, copied = peer.execute(f"PRAGMA wal_checkpoint({mode})").fetchone()
                    assert busy == 0 and frames == copied
                    if mode == "TRUNCATE":
                        assert Path(str(path) + "-wal").stat().st_size == 0
                inspect(reader, after)
            stdout, stderr = proc.communicate(b"resume\n", timeout=15)
            assert proc.returncode == 0, stderr
            log.extend(stderr)
            (run / (name + ".log")).write_bytes(log)
            (run / (name + ".trace")).write_bytes(stdout)
            versions = [line.split()[1] for line in log.decode().splitlines() if line.startswith("data_version ")]
            errors = [line[2:] for line in stdout.decode().splitlines() if line.startswith("E\t")]
            assert len(versions) >= 2 and b"journal wal synchronous 2" in log
            frames = [block.split(b"E\t")[0] for block in stdout.split(b"P\t")[1:]]
            assert len(frames) == 4 and frames[1] == frames[3]
            if mode == "TRUNCATE" and versions[-1] != versions[0]:
                # A changed data_version must fail closed, even after a checkpoint.
                assert errors == ["ok", "invalid: SQLite snapshot changed", "empty"]
                assert frames[1] == frames[2]
                print(f"LIMIT TRUNCATE changed data_version {versions[0]} -> {versions[-1]}, undo rejected")
            else:
                assert len(set(versions)) == 1 and errors == ["ok"] * 3, (mode, versions, errors)
                assert frames[2] != frames[1] and b"Book 000001" in frames[2]
                print(f"PASS {mode} undo and redo")
        finally:
            if proc.poll() is None:
                proc.kill()
    reopen(name, after)
    print(f"PASS {mode} snapshot, data and reopen")


def veto(pin=False):
    name = "veto-pin" if pin else "veto"
    args = command(name, paste, "undo", "--pause", "undo", "redo")
    with subprocess.Popen(args, env=environment("veto", pin), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as proc:
        try:
            log = bytearray()
            pause(proc, log)
            assert b"commit veto rolled back" in log
            with closing(sqlite3.connect(database(name).as_uri() + "?mode=ro", uri=True)) as reader:
                inspect(reader, after)
            if pin:
                with closing(sqlite3.connect(database(name), timeout=0)) as peer:
                    assert peer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0] == 1
            stdout, stderr = proc.communicate(b"resume\n", timeout=15)
            assert proc.returncode == 0, stderr
        finally:
            if proc.poll() is None:
                proc.kill()
    trace = stdout.decode()
    assert [line for line in trace.splitlines() if line.startswith("E\t")] == [
        "E\tok", "E\tinvalid: SQLite store", "E\tok", "E\tok"]
    frames = [block.split("E\t")[0] for block in trace.split("P\t")[1:]]
    assert len(frames) == 5 and frames[1] == frames[2] == frames[4] and frames[3] != frames[2]
    (run / (name + ".trace")).write_text(trace)
    reopen(name, after)
    print(f"PASS {name} on undo, unchanged view, retry, redo and reopen")


def external(db, case, pin, path):
    # The pages column is not indexed. Restore the readiness marker atomically
    # so an invalidated index cannot give the foreign commit away.
    if case in ("same-row", "off-page", "restore", "rollback"):
        position = 99999 if case == "off-page" else 0
        for delta in ([1, -1] if case == "restore" else [1]):
            db.execute("BEGIN IMMEDIATE")
            assert db.execute("UPDATE records SET f1_pages=f1_pages+? WHERE position=?",
                              (delta, position)).rowcount == 1
            db.execute("INSERT INTO rsh_fts_ready VALUES('records',?)", (version,))
            if case == "rollback":
                db.rollback()
            else:
                db.commit()
    elif case == "metadata":
        assert db.execute("UPDATE metadata SET last_id=last_id+1").rowcount == 1
    elif case == "idle":
        # The editor is idle while a second writer commits 64 transactions.
        # Sample before TRUNCATE so the control's WAL reuse remains visible.
        samples = []
        for i in range(1, 65):
            assert db.execute("UPDATE metadata SET last_id=last_id+1").rowcount == 1
            if i % 16 == 0:
                busy, frames, copied = db.execute("PRAGMA wal_checkpoint(PASSIVE)").fetchone()
                assert busy == 0 and (frames > copied) == pin
                samples.append((i, frames, copied, Path(str(path) + "-wal").stat().st_size))
        with (run / f"idle-{'pin' if pin else 'control'}.csv").open("w", newline="") as output:
            writer = csv.writer(output)
            writer.writerow(["commits", "frames", "copied", "wal_bytes"])
            writer.writerows(samples)
        assert (samples[-1][-1] > samples[0][-1]) == pin
    elif case == "fts":
        db.execute("INSERT INTO rsh_fts_records(rsh_fts_records,rank) VALUES('automerge',2)")
    else:
        assert case == "checkpoint"
    assert not db.in_transaction
    expected = [(23760, "城市地圖一", 422), after[1]] if case == "same-row" else after
    inspect(db, expected)
    last_id = 300000 + {"metadata": 1, "idle": 64}.get(case, 0)
    assert db.execute("SELECT last_id FROM metadata").fetchone() == (last_id,)
    assert db.execute("SELECT f1_pages FROM records WHERE position=99999").fetchone() == (int(case == "off-page"),)
    if case == "fts":
        assert db.execute("SELECT v FROM rsh_fts_records_config WHERE k='automerge'").fetchone() == (2,)
    return expected


managed_modes = ("PASSIVE", "RESTART")


def guard(case, strategy):
    name = f"guard-{case}-{strategy}"
    pin = strategy == "pin"
    env = environment(pin=pin)
    if strategy == "late":
        env["PAGED_WAL_PIN"] = "late"
    path = database(name)
    log = bytearray()
    args = command(name, paste, "--pause", "undo", "--pause", "redo")
    with subprocess.Popen(args, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as proc:
        try:
            pause(proc, log)
            with closing(sqlite3.connect(path, isolation_level=None, timeout=0)) as peer:
                inspect(peer, after)
                # Compare the whole committed SQLite image, including WAL pages.
                # This is an independent test observation, never an acceptance rule.
                baseline = peer.serialize()
                expected = external(peer, case, pin, path)
                image = peer.serialize()
                identical = baseline == image
                if case != "restore":
                    assert identical == (case in ("checkpoint", "rollback")), case
                mode = strategy if strategy in managed_modes else "TRUNCATE"
                busy, frames, copied = peer.execute(f"PRAGMA wal_checkpoint({mode})").fetchone()
                assert busy == int(pin) and peer.serialize() == image, (case, busy, frames, copied)
                wal_bytes = Path(str(path) + "-wal").stat().st_size
                if mode in managed_modes:
                    assert frames == copied > 0 and wal_bytes > 0
                else:
                    assert (wal_bytes > 0) == pin
                if strategy == "late":
                    assert b"before pin\n" in log and b"snapshot pinned" not in log
                    proc.stdin.write(b"+")
                    pause(proc, log)
                    assert b"snapshot pinned" in log
                proc.stdin.write(b"resume\n")
                pause(proc, log)
                versions = [int(line.split()[1]) for line in log.splitlines() if line.startswith(b"data_version ")]
                assert len(versions) >= 2 and b"journal wal synchronous 2" in log
                changed = versions[-1] != versions[0]
                foreign = case not in ("checkpoint", "rollback")
                if foreign or pin or mode in managed_modes:
                    assert changed == foreign, (name, versions)
                if changed:
                    assert peer.serialize() == image
                else:
                    inspect(peer, before)
                    if pin:
                        assert peer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0] == 1
                stdout, stderr = proc.communicate(b"resume\n", timeout=15)
                log.extend(stderr)
                assert proc.returncode == 0, log
                assert log.count(b"snapshot closed") == int(strategy in ("late", "pin"))
                assert peer.execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone() == (0, 0, 0)
                assert Path(str(path) + "-wal").stat().st_size == 0
                if changed:
                    assert peer.serialize() == image
                inspect(peer, expected)
        finally:
            if proc.poll() is None:
                proc.kill()
    (run / (name + ".log")).write_bytes(log)
    (run / (name + ".trace")).write_bytes(stdout)
    errors = [line[2:] for line in stdout.decode().splitlines() if line.startswith("E\t")]
    views = [part.split(b"E\t")[0] for part in stdout.split(b"P\t")[1:]]
    assert len(views) == 4 and views[1] == views[3]
    if changed:
        assert errors == ["ok", "invalid: SQLite snapshot changed", "empty"] and views[2] == views[1]
    else:
        assert errors == ["ok"] * 3 and b"Book 000001" in views[2]
    reopen(name, expected)
    outcome = "LIMIT" if changed and not foreign else "PASS"
    print(f"{outcome} {name} identical={identical} busy={busy} version={versions[0]}->{versions[-1]} undo={errors[1]}")
    return [case, strategy, identical, busy, frames, copied, wal_bytes, versions[0], versions[-1], *errors[1:]]


def checkpoint_cycle(mode, held, writer):
    """Run a real editor and checkpoint its copy from a zero-timeout peer."""
    name = f"cycle-{mode}-{'reader' if held else 'free'}"
    path = database(name)
    wal = Path(str(path) + "-wal")
    log = bytearray()
    actions = [paste] + ["undo", "redo"] * 81
    args = command(name, *(arg for action in actions for arg in ("--pause", action)))
    trace = run / (name + ".trace")

    def checkpoint(phase, step):
        operation = "TRUNCATE" if phase in ("closed", "retry") else mode
        if operation == "TRUNCATE":
            assert proc.returncode == 0
        busy, frames, copied = peer.execute(f"PRAGMA wal_checkpoint({operation})").fetchone()
        size = wal.stat().st_size
        writer.writerow([name, step, phase, operation, busy, frames, copied, size])
        assert 0 <= copied <= frames
        if phase in ("stale-reader", "closed") and held:
            assert busy == int(operation != "PASSIVE") and copied < frames and size > 0
        elif phase == "writer-lock":
            assert busy == int(operation == "RESTART") and frames == copied > 0
        elif operation == "TRUNCATE":
            assert (busy, frames, copied, size) == (0, 0, 0, 0)
        else:
            assert busy == 0 and frames == copied > 0
        return frames

    # Keep stdout off the pipe so a long replay cannot stall waiting for a reader.
    with trace.open("wb") as output, subprocess.Popen(
        args, env=environment(), stdin=subprocess.PIPE, stdout=output, stderr=subprocess.PIPE, bufsize=0
    ) as proc:
        try:
            pause(proc, log)
            with closing(sqlite3.connect(path, timeout=0)) as other, closing(sqlite3.connect(path, timeout=0)) as peer:
                if held:
                    other.execute("BEGIN")
                    inspect(other, before)
                for step in range(1, len(actions)):
                    proc.stdin.write(b"resume\n")
                    pause(proc, log)
                    inspect(peer, after if step % 2 else before)
                    if step <= 129 and step % 16 == 1:
                        if held:
                            inspect(other, before)
                        frames = checkpoint("stale-reader" if held else "periodic", step)
                        if step == 129 and held:
                            # A reader can keep the WAL above the autocheckpoint threshold.
                            assert frames >= 1000
                            other.rollback()
                            assert checkpoint("released", step) == frames
                    elif step == 145:
                        other.execute("BEGIN IMMEDIATE")
                        checkpoint("writer-lock", step)
                        other.rollback()
                        reused = checkpoint("unlocked", step)
                        if held:
                            assert reused < frames
                    elif step == 161:
                        checkpoint("periodic", step)
                    elif step == 162 and held:
                        other.execute("BEGIN")
                        inspect(other, before)
                _, stderr = proc.communicate(b"resume\n", timeout=15)
                log.extend(stderr)
                assert proc.returncode == 0, log
                inspect(peer, after)
                checkpoint("closed", len(actions))
                if held:
                    inspect(other, before)
                    other.rollback()
                    checkpoint("retry", len(actions))
                inspect(peer, after)
        finally:
            if proc.poll() is None:
                proc.kill()
    (run / (name + ".log")).write_bytes(log)
    versions = [int(line.split()[1]) for line in log.splitlines() if line.startswith(b"data_version ")]
    assert len(versions) >= len(actions) and len(set(versions)) == 1
    assert b"wal_autocheckpoint 1000" in log and b"snapshot pinned" not in log
    data = trace.read_bytes()
    assert [line for line in data.splitlines() if line.startswith(b"E\t")] == [b"E\tok"] * len(actions)
    views = [part.split(b"E\t")[0] for part in data.split(b"P\t")[1:]]
    assert len(views) == len(actions) + 1 and views[1] != views[2]
    assert all(view == views[1 if i % 2 else 2] for i, view in enumerate(views[1:], 1))
    reopen(name, after)
    print(f"PASS {name} {len(actions)} commits, stable version, undo/redo, FTS5, close and reopen")


try:
    for mode in ("NONE", "BLOCKED", "PASSIVE", "FULL", "RESTART", "TRUNCATE"):
        snapshot(mode)
    veto()
    veto(pin=True)
    for fault, status, expected in [("before", 71, after), ("after", 72, before)]:
        result = subprocess.run(command(fault, paste, "undo"), env=environment(fault), capture_output=True, timeout=20)
        assert result.returncode == status and b"journal wal synchronous 2" in result.stderr, result.stderr
        wal_bytes = Path(str(database(fault)) + "-wal").stat().st_size
        assert wal_bytes > 32
        reopen(fault, expected)
        print(f"PASS process exit {fault} undo COMMIT, {wal_bytes} WAL bytes, rows and FTS5 recovered")
    header = ["case", "strategy", "identical_image", "busy", "frames", "copied", "wal_bytes",
              "initial_version", "undo_version", "undo", "redo"]
    cases = ("checkpoint", "rollback", "same-row", "off-page", "metadata", "fts", "restore")
    with (run / "guard.csv").open("w", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(header)
        for case in (*cases, "idle"):
            for strategy in ("control", "pin"):
                writer.writerow(guard(case, strategy))
        for case in ("checkpoint", "same-row"):
            writer.writerow(guard(case, "late"))
    with (run / "managed.csv").open("w", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(header)
        for mode in managed_modes:
            for case in cases:
                writer.writerow(guard(case, mode))
    with (run / "cycles.csv").open("w", newline="") as output:
        writer = csv.writer(output)
        writer.writerow(["trial", "commit", "phase", "operation", "busy", "frames", "copied", "wal_bytes"])
        for mode in managed_modes:
            for held in (False, True):
                checkpoint_cycle(mode, held, writer)
finally:
    assert sha256(source.read_bytes()).digest() == original
