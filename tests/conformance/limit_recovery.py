"""Abrupt exits in the private 32 MiB adaptive WAL window. No power-loss simulation."""
from contextlib import closing
from hashlib import sha256
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import time

# Exit status distinguishes an intentional interruption from any other failure.
points = {"before-commit": 81, "first-frame": 82, "before-truncate": 83,
          "after-truncate": 84, "after-commit": 85, "normal": 0}


def run_case(h, folder, action, point):
    target = 401 if action == "paste" else 402
    path = folder / "copy/table/books.sqlite3"
    wal = Path(str(path) + "-wal")
    events, log = folder / "events.log", folder / "writer.log"
    env = {k: v for k, v in os.environ.items() if not k.startswith("PAGED_") and k != "RSH_BENCH_BURST"}
    env.update(PAGED_TEST_JOURNAL="waladaptive", PAGED_LIMIT_MIB="32", PAGED_INPUT_GAPS="1",
               PAGED_RECOVERY_ACTION=action, PAGED_RECOVERY_POINT=point)
    args = [h.run / "desktop", h.fixtures / "editable.rshb", h.source, h.version,
            "--edit-copy", folder / "copy", "--async-writes"]
    with events.open("wb") as out, log.open("wb") as err:
        app = subprocess.Popen(args, env=env, stdout=out, stderr=err)

    def advance(step):
        h.command("wtype", "-k", "F9")
        h.wait_for(app, log, f"gap {step} ".encode())
        prefix = f"checkpoint {step} "
        h.wait_for(app, log, prefix.encode())
        line = next(s for s in log.read_text().splitlines() if s.startswith(prefix))
        return tuple(map(int, line.split()[2:]))

    try:
        h.wait_for(app, events, b"ready\n")
        time.sleep(.18)
        h.command(h.run / "click", "200", "140")
        h.wait_for(app, events, b"frame 0 23760")
        # Grow the WAL past the limit, then give the existing background
        # worker one more edit and a real idle interval to copy all frames.
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as reader:
            reader.execute("BEGIN")
            assert not h.snapshot(reader)
            frames, copied = advance(target - 2)
            assert frames > copied >= 0 and wal.stat().st_size > h.retention_limit
            assert not h.snapshot(reader)
            reader.rollback()
        frames, copied = advance(target - 1)
        assert frames == copied and frames > 0
        initial = wal.stat().st_size
        assert initial > h.retention_limit
        h.check_database(path, h.old if action == "paste" else h.new)
        if point == "normal":
            advance(target)
            assert wal.stat().st_size == h.retention_limit
            h.close_window(app)
        else:
            h.command("wtype", "-k", "F9")
            app.wait(timeout=10)
        trace = log.read_text().splitlines()
        assert app.returncode == points[point], (app.returncode, trace[-12:])
        assert "journal wal synchronous 2" in trace and "wal_autocheckpoint 0" in trace
        assert f"retention 32 {h.retention_limit}" in trace and f"target {action} {target}" in trace
        if point != "normal":
            assert f"interrupt {point} {target}" in trace
        reached = point not in ("before-commit", "first-frame")
        shortened = point in ("after-truncate", "after-commit", "normal")
        calls = [s for s in trace if s.startswith("truncating ")]
        assert len(calls) == int(reached)
        written = syncs = None
        if reached:
            commit, size, written, syncs = map(int, calls[0].split()[1:])
            assert commit == target and size == h.retention_limit and written > 32 and syncs > 0
        assert (f"truncated {target}" in trace) == shortened
        final = wal.stat().st_size if wal.exists() else 0
        assert final == (0 if point == "normal" else h.retention_limit if shortened else initial)
        lines = events.read_text().splitlines()
        done = [s.split()[2] for s in lines if s.startswith("write done ")]
        assert done == [h.keys[i % 4] for i in range(target if point == "normal" else target - 1)]
        assert lines.count("exit 0") == int(point == "normal")
        if point == "normal":
            h.check_frames(events, "waladaptive", target)
            assert h.passive_stats(trace)["truncate_rc"] == 0
        return dict(action=action, point=point, target=target, status=app.returncode,
                    before_bytes=initial, exit_bytes=final, ui_completed=len(done),
                    wal_written_before_truncate=written, wal_syncs_before_truncate=syncs)
    finally:
        if app.poll() is None:
            app.kill()
            app.wait(timeout=5)


def fingerprint(db):
    def digest(query):
        result = sha256()
        for row in db.execute(query):
            result.update(repr(row).encode())
        return result.hexdigest()

    assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
    db.execute("INSERT INTO rsh_fts_records(rsh_fts_records) VALUES('integrity-check')")
    db.execute("CREATE VIRTUAL TABLE vocab USING fts5vocab(rsh_fts_records,'instance')")
    return (digest("SELECT * FROM records ORDER BY id"), digest("SELECT * FROM vocab"))


def expected_state(h, changed):
    # Independently rebuild the entire trigram index from the expected rows.
    with closing(sqlite3.connect(h.source.as_uri() + "?mode=ro", uri=True)) as source, \
            closing(sqlite3.connect(":memory:")) as db:
        source.backup(db)
        if changed:
            db.executemany("UPDATE records SET f2_title=?,f1_pages=? WHERE id=?",
                           [(title, pages, row) for row, title, pages in h.new])
        db.execute("DROP TABLE rsh_fts_records")
        db.execute("CREATE VIRTUAL TABLE rsh_fts_records USING fts5(body,content='',tokenize='trigram case_sensitive 1')")
        db.executemany("INSERT INTO rsh_fts_records(rowid,body) VALUES (?,?)",
                       ((row, f"{author} {title}".lower()) for row, author, title in
                        db.execute("SELECT id,f0_author,f2_title FROM records ORDER BY id")))
        return fingerprint(db)


def reopen(h, folder, states, result):
    # No connection touches the original crash image after the process exits.
    # Each runtime gets a first open of its own DB, WAL and shared-memory files.
    for name in ("rattle", "rust"):
        store = folder / name
        shutil.copytree(folder / "copy", store)
        path = store / "table/books.sqlite3"
        if name == "rattle":
            args = [h.fixtures / "desktop", h.fixtures / "paged.rshb", path, h.version, "query=atlas"]
            bundle = None
        else:
            args = [h.fixtures / "reference", store, "--selection", "query=atlas"]
            bundle = (h.fixtures / "editable.rshb").read_text()
        proc = subprocess.run(args, input=bundle, text=True, capture_output=True, timeout=30)
        (folder / (name + ".trace")).write_text(proc.stdout)
        assert proc.returncode == 0, (name, proc.stderr)
        lines = proc.stdout.splitlines()
        pages = [s for s in lines if s.startswith("P\t")]
        assert pages[0] == "P\t100000\t0\t0" and len(pages) == 2
        changed = pages[1] == "P\t8\t0\t1"
        assert pages[1] == ("P\t8\t0\t1" if changed else "P\t0\t0\t1")
        expected = h.new if changed else h.old
        wanted = [f"R\t{row}\t{title}\tAda" + (f"\t{count}" if name == "rust" else "")
                  for row, title, count in expected]
        assert [s for s in lines if s.startswith("R\t")] == wanted * (2 if changed else 1)
        h.check_database(path, expected)
        result[name] = "new" if changed else "old"
        with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as src, \
                closing(sqlite3.connect(":memory:")) as db:
            src.backup(db)
            rows, postings = fingerprint(db)
            assert (rows, postings) == states[changed], (name, folder)
            result.update(rows_sha256=rows, postings_sha256=postings)
    assert result["rattle"] == result["rust"]
    # SQLite can write a complete commit frame before xTruncate or the
    # application sees COMMIT return. Check the recovered image explicitly.
    committed = result["point"] not in ("before-commit", "first-frame")
    changed = committed == (result["action"] == "paste")
    assert result["rust"] == ("new" if changed else "old"), result


def exercise(h):
    states = {changed: expected_state(h, changed) for changed in (False, True)}
    results = []
    for action in ("paste", "undo"):
        for point in points:
            h.wait_for_idle(time.monotonic() + 420)
            folder = h.run / f"{action}-{point}"
            folder.mkdir()
            result = run_case(h, folder, action, point)
            reopen(h, folder, states, result)
            results.append(result)
            h.save("recovery.csv", results)
            print(f"PASS {action} {point} recovered {result['rust']} rows and FTS5 with both runtimes", flush=True)
