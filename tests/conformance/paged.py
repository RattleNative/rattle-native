"""Differential replay of a synthetic Book store. Only the driver writes fixture rows."""
from hashlib import sha256
from pathlib import Path
from select import select
import sqlite3
import subprocess
import sys

run = Path(sys.argv[1]).resolve()
bundle = run / "paged.rshb"
root = run / "store"
database = root / "table/books.sqlite3"
special = 'Été 地圖 "OR" 100%_'
count = 100_000


def rust(actions, source=bundle):
    return subprocess.run([run / "reference", root, *actions], input=source.read_text(),
                          text=True, capture_output=True, check=True, timeout=60).stdout


def command(source=bundle, db=database):
    return [run / "desktop", source, db, index_format]


def expected(actions, visible, indexed, edited=False, size=count):
    # Independent order and search oracle, with no SQLite reads or FTS syntax.
    def row(x):
        title = "Updated entry" if edited and x == 1 else f"Book {x:06}"
        author = special if x % 1000 == 0 else "Ada"
        return 3 * (1 + (x * 7919) % count), title, author

    first, raw = 0, ""
    rows = range(1, size + 1)
    lines = []
    for action in ["scroll=0", *actions]:
        name, value = action.split("=", 1)
        if name == "query" and raw != value:
            first, raw = 0, value
            term = raw.strip().lower()
            rows = range(1, size + 1)
            if term:
                def matches(x):
                    _, title, author = row(x)
                    return term in f"{author} {title}".lower()
                rows = [x for x in rows if matches(x)]
        if name == "scroll":
            first = max(0, min(first + int(value), len(rows) - visible))
        fts = int(indexed and len(raw.strip().lower()) >= 3)
        lines.append(f"P\t{len(rows)}\t{first}\t{fts}\n")
        for x in rows[first:first + visible]:
            key, title, author = row(x)
            lines.append(f"R\t{key}\t{title}\t{author}\n")
    return "".join(lines)


def compare(name, actions, indexed=False, visible=8, source=bundle, edited=False, size=count):
    oracle = expected(actions, visible, indexed, edited, size)
    reference = rust(actions, source)
    before = sha256(database.read_bytes()).digest()
    result = subprocess.run([*command(source), *actions], text=True, capture_output=True, timeout=60)
    assert result.returncode == 0, result.stderr
    assert sha256(database.read_bytes()).digest() == before
    for suffix, data in (("expected", oracle), ("rust", reference), ("rattle", result.stdout),
                         ("cache", result.stderr)):
        (run / f"{name}.{suffix}").write_text(data)
    assert reference == oracle, f"compare {name}.rust and {name}.expected"
    assert result.stdout == oracle, f"compare {name}.rattle and {name}.expected"
    cache = [line.split() for line in result.stderr.splitlines()]
    assert len(cache) == len(actions) + 1
    totals = [int(line.split()[1]) for line in oracle.splitlines() if line.startswith("P\t")]
    assert all(tag == "cache" and int(n) == min(total, 3 * visible)
               for (tag, n, _), total in zip(cache, totals))
    hits = [int(hit) for _, _, hit in cache]
    if name == "literal":
        assert hits[:7] == [0, 1, 1, 0, 1, 0, 0], hits
    print(f"PASS {name}  frames={len(cache)}  hits={sum(hits)}  "
          f"max resident={max(int(n) for _, n, _ in cache)}")


def rejects(args, reason):
    result = subprocess.run(args, text=True, capture_output=True, timeout=10)
    assert result.returncode == 2 and not result.stdout and reason in result.stderr, result


# The writer uses create_dir, rejecting any preexisting store.
index_format = rust(["--init"]).strip()
compare("empty", ["scroll=10", "query=none"], size=0)
with sqlite3.connect(database) as db:
    db.execute("""
        WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<100000)
        INSERT INTO records(id, position, done, f0_author, f1_pages, f2_title)
        SELECT 3*((x*7919)%100000+1), x-1, x%2,
               CASE WHEN x%1000=0 THEN ? ELSE 'Ada' END, x%100, printf('Book %06d', x)
        FROM n""", [special])
    db.execute("UPDATE metadata SET last_id=300000")
actions = ["scroll=1", "scroll=15", "scroll=1", "scroll=-1", "scroll=50000",
           "scroll=999999", "scroll=1", "query= ÉTÉ ", "scroll=25", "query= ÉTÉ ",
           "query=été", "scroll=1000", "query=地圖", 'query="OR"', "query=100%_",
           "query=OR", "query= NOT *", "query=ada book 000", "scroll=100",
           "query=Book 100000", "query=  ", "scroll=-999999", "query="]
compare("literal", actions)
assert int(rust(["--index"])) == count
compare("indexed", actions, indexed=True)
if sys.argv[2:] == ["--window"]:
    viewer = run / "viewer" / "table"
    viewer.mkdir(parents=True)
    with sqlite3.connect(viewer / "books.sqlite3") as snapshot:
        db.backup(snapshot)
    snapshot.close()
    (run / "index-format.txt").write_text(index_format + "\n")
for visible in (1, 3, 32):
    variant = run / f"rows-{visible}.rshb"
    variant.write_text(bundle.read_text().replace("selected 8|", f"selected {visible}|"))
    compare(variant.stem, ["scroll=7", "scroll=999999", "query=book 00001", "scroll=6"],
            indexed=True, visible=visible, source=variant)

# A format from a different writer must not enable this trigram index.
wrong_format = command()
wrong_format[-1] = "other-version"
fallback = subprocess.run([*wrong_format, "query=Été"], text=True, capture_output=True,
                          timeout=30, check=True)
assert fallback.stdout == expected(["query=Été"], 8, False)
print("PASS incompatible index format uses literal search")

for i, change in enumerate([("selected 8|", "selected 0|"), ("selected 8|", "selected 33|"),
                            ("title 6", "title! 6"), ("RSH24", "RSH5"), ("P books", "P other")]):
    bad = run / f"bad-{i}.rshb"
    bad.write_text(bundle.read_text().replace(*change))
    rejects(command(bad), "visible rows" if i < 2 else "unsupported")
missing = run / "absent.sqlite3"
rejects(command(db=missing), "cannot open")
assert not missing.exists()
print("PASS rejected invalid sizes, editing, wrong version/store and missing database")

# Force a commit after a page is resident. Even an otherwise valid cache hit
# must fail before publishing another frame. The ordinary trigger clears FTS readiness.
with subprocess.Popen([*command(), "--wait"], text=True, stdin=subprocess.PIPE,
                      stdout=subprocess.PIPE, stderr=subprocess.PIPE) as reader:
    try:
        assert select([reader.stderr], [], [], 10)[0], "no initial page"
        assert reader.stderr.readline() == "cache 24 0\n"
        with db:
            db.execute("UPDATE records SET f2_title='Updated entry' WHERE position=0")
            assert db.execute("SELECT count(*) FROM rsh_fts_ready").fetchone() == (0,)
        frames, error = reader.communicate("\n", timeout=10)
        assert reader.returncode == 2 and "snapshot changed" in error, error
        assert frames == expected([], 8, True)
        (run / "external.txt").write_text(frames + error)
    finally:
        if reader.poll() is None:
            reader.kill()
print("PASS rejected stale cache hit after external commit")
compare("invalidated", ["query=Updated entry", "query=Book 000001"], edited=True)
# Inject malformed pages in a separate copy, preserving the replay fixture.
broken = run / "broken.sqlite3"
with sqlite3.connect(broken) as copy:
    db.backup(copy)
    copy.execute("UPDATE records SET f2_title=? WHERE position=5010", ["x" * 513])
result = subprocess.run([*command(db=broken), "scroll=5000"], text=True,
                        capture_output=True, timeout=10)
assert result.returncode == 2 and "invalid: SQLite store" in result.stderr
assert result.stdout == expected([], 8, False, edited=True)
(run / "broken.txt").write_text(result.stdout + result.stderr)
with copy:
    copy.execute("UPDATE records SET position=2 WHERE position=1")
rejects(command(db=broken), "invalid: SQLite store")
print("PASS malformed refill published no partial frame and duplicate positions failed on open")
copy.close()
db.close()
