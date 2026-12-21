"""Seed a private, disposable rsh store and open the paged library."""
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path


def measure_edits(executable, bundle, root, source, indexed):
    # Each process gets an identical starting store and an independent RSS.
    for scenario in ("one", "eight", "full", "sorted", "filtered"):
        with tempfile.TemporaryDirectory(dir=root) as sample:
            target = Path(sample) / "table"
            target.mkdir()
            shutil.copyfile(source, target / source.name)
            subprocess.run([executable, bundle, sample, scenario, indexed], check=True)


def main(runtime, bundle, *steps):
    edits = steps[:1] == ("--bench-edits",)
    # The system temp directory may be a RAM disk. Exercise the workspace
    # filesystem for synchronous SQLite commits.
    with tempfile.TemporaryDirectory(prefix="rsh-library-", dir="out" if edits else None) as root:
        def run(command, *args, **kwargs):
            subprocess.run([runtime, command, bundle, "--data-dir", root, *args],
                           check=True, **kwargs)

        run("inspect", stdout=subprocess.DEVNULL)
        db = sqlite3.connect(Path(root) / "table" / "books.sqlite3")
        with db:
            db.executescript("""
                WITH RECURSIVE ids(i) AS (
                  VALUES(1) UNION ALL SELECT i + 1 FROM ids WHERE i < 100000
                )
                INSERT INTO records (id,position,done,f0_author,f1_pages,f2_title)
                SELECT i, i - 1, 0,
                  CASE i % 4 WHEN 0 THEN 'Ivy Park' WHEN 1 THEN 'Nora Lin'
                    WHEN 2 THEN 'Ari Chan' ELSE 'Evan Hill' END,
                  96 + (i * 37) % 384,
                  CASE i % 5 WHEN 0 THEN 'Desktop design' WHEN 1 THEN 'Rust in practice'
                    WHEN 2 THEN 'Native interfaces' WHEN 3 THEN 'Data systems'
                    ELSE 'Applied typography' END || printf(' · %06d', i)
                FROM ids;
                UPDATE records SET f2_title = CASE id
                  WHEN 502 THEN '圖書館裡的設計 · 000502'
                  WHEN 503 THEN '图书馆里的设计 · 000503'
                  WHEN 504 THEN '図書館のデザイン · 000504'
                  WHEN 507 THEN '도서관 디자인 · 000507'
                  WHEN 508 THEN 'Diseño de bibliotecas · 000508'
                END WHERE id IN (502,503,504,507,508);
                UPDATE metadata SET last_id=100000;
                CREATE INDEX books_pages ON records(f1_pages,position);
                CREATE INDEX books_title ON records(f2_title,position);
                CREATE INDEX books_author ON records(f0_author,position);
            """)
        db.close()
        if edits:
            source = Path(root) / "table" / "books.sqlite3"
            print("index,case,rows,operation,samples,median_ms,p95_ms,over_16_67_ms,"
                  "rss_open_kib,rss_warm_kib,rss_end_kib,rss_max_sample_kib,runqueue_pct", flush=True)
            measure_edits(steps[1], bundle, root, source, "plain")
            run("index", stdout=sys.stderr)
            measure_edits(steps[1], bundle, root, source, "fts5")
            return
        bench = steps[:1] == ("--bench",)
        if bench:
            steps = steps[1:]

        def measure():
            subprocess.run(["out/paging-bench", bundle, root], check=True)

        repair = steps == ("--repair",)
        if repair or steps[:1] == ("--fts",):
            steps = steps[1:]
            if bench:
                print("Without FTS5", flush=True)
                measure()
            file = Path(root) / "table" / "books.sqlite3"
            before = file.stat().st_size
            run("index")
            print(f"Database growth: {file.stat().st_size - before} bytes", flush=True)
            if repair:
                # Simulate an external writer without any rsh functions installed.
                db = sqlite3.connect(file)
                with db:
                    db.execute("UPDATE records SET f2_title='Repaired catalog · 000502' WHERE id=502")
                db.close()
        if bench:
            measure()
        elif steps:
            run("inspect", *steps)
        else:
            run("run")


if __name__ == "__main__":
    main(*sys.argv[1:])
