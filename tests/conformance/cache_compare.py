"""Compare flat and chunked short-search caches through committed Book batches."""
import argparse
from contextlib import closing
import csv
import json
from pathlib import Path
import signal
import sqlite3
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from cache_batch import LIMIT, cache_trace, paste_command
from cache_stress import build_fixture, fixture, SHAPES
from table_filter import measure, process_kib, producer
from table_paging import cpu, describe, digest, timeout


# Cross one extra row with one extra normalized byte. Fixed-width edits
# keep both the first 64 rows' estimate and the full-scan total unchanged.
EDGES = {f"{rows}x{width}": (rows, 1, width - 16)
         for rows in (16384, 16385) for width in (491, 492)}
LAYOUTS = {**{name: SHAPES[name] for name in ("long", "split", "expanded")},
           "mixed": (16384, 6, None), "wide-blocks": (16385, 3, None), **EDGES}
# Independent expectations for the current 64-bit allocation rules.
ADMITTED = {"16384x492": {"auto"}, "16385x491": {"chunked"}, "16385x492": set(), "expanded": set()}


def make_layout(run, work, shape):
    if shape in SHAPES:
        return fixture(run, work, shape)
    size, fields, width = LAYOUTS[shape]

    def extend(pos, author, title):
        marker = "星河" if pos % 128 == 0 else "海洋"
        if shape == "mixed":
            return author, title, ["İ", "日本語", "한글", "Été", "x" * (1 + pos % 480), marker]
        if shape == "wide-blocks":
            # Keep the sampled prefix small. Block two fills exactly 128 KiB
            # (512 bytes per row). Block three spills before its second hit.
            if 256 <= pos < 512:
                return "Ada", f"Book {pos + 1:06}", ["x" * 164, "y" * 164, "z" * 160 + marker]
            length = 350 if 512 <= pos < 768 else 43
            suffix = "界" if pos == 640 else "尾" if pos == size - 1 else ""
            return author, title, ["x" * length, "y" * length, "z" * length + marker + suffix]
        # Author, title and two separators occupy 16 bytes.
        return "Ada", f"Book {pos + 1:06}", ["x" * (width - 6) + marker]

    return build_fixture(run, work, size, fields, extend)


def changes(hits, batch, fixed):
    for i, (key, _, author, _) in enumerate(hits[:32]):
        title = f"青禾{batch}{i:04}"
        if not fixed:
            title += "İ字" * ((i + batch) % 4)
        yield key, title, author, str(4000 + batch * 100 + i)


def check_store(path, expected, batch):
    # Check all 32 rows independently of the eight visible results.
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        actual = db.execute("SELECT id,f2_title,f0_author,f1_pages FROM records "
                            "WHERE position % 128=0 ORDER BY position").fetchall()
        assert [tuple(map(str, row)) for row in actual] == expected
        for i in (0, 1):
            keys = db.execute("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?",
                              (f"青禾{i}",)).fetchall()
            assert {str(key) for key, in keys} == ({r[0] for r in expected[:32]} if batch == i else set())


def exercise(work, db, exe, log, shape, policy, hits, total, *, size=None):
    if size is None:
        size = LAYOUTS[shape][0]
    allowed = ADMITTED.get(shape, {"auto", "chunked"})
    if policy == "adaptive":
        admitted = bool(allowed)
        chunked = "chunked" in allowed
    else:
        admitted = policy in allowed
        chunked = policy == "chunked"
    fresh = "built" if admitted else "budget"
    warm = "hit" if admitted else "scan"
    updated = "patch" if admitted and chunked else fresh
    with producer(work, db, exe, log, policy) as (view, reader):
        initial, huge = process_kib(view.proc.pid)
        edit = Path(view.proc.args[3]) / "table/books.sqlite3"
        reserved = 0

        def query(case, term, expected, action, write_ms=0):
            nonlocal reserved
            view.send("tab", "edit select")
            sample, lines = measure(view, reader, case, ["edit commit " + term, "edit submit"],
                                    len(expected), expected[:8], action == "fts")
            tags = [line for line in lines if line.startswith("text ")]
            if action in ("built", "patch"):
                if action == "built" and policy == "adaptive":
                    assert tags and tags.pop(0) == ("text adaptive chunked" if chunked else "text adaptive flat"), lines
                if action == "patch":
                    assert tags.pop(0) == "text blocks patched 32 16", lines
                    assert tags.pop() == f"text cache hit {size}", lines
                tag, = tags
                prefix = "text patch applied" if action == "patch" else "text cache built"
                assert tag.startswith(f"{prefix} {size} "), lines
                reserved = int(tag.split()[-1])
                assert 0 < reserved <= LIMIT
            elif action == "hit":
                assert tags == [f"text cache hit {size}"] and reserved, lines
            elif action == "budget":
                assert tags == [f"text auto budget {size} {total}"], lines
                reserved = 0
            else:
                assert not tags, lines
            private, h = process_kib(view.proc.pid)
            return dict(**sample, action=action, write_ms=write_ms, reserved=reserved,
                        growth_kib=private - initial,
                        huge_delta_kib=h - huge if huge is not None and h is not None else None)

        def submit(command, notice):
            start = time.perf_counter_ns()
            frame = view.send(command)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            assert notice in frame, frame
            return elapsed

        yield query("cold", "星", hits, fresh)
        yield query("warm", "河", hits, warm)
        if shape == "wide-blocks":
            yield query("spill", "界", [hits[5]], warm)
            yield query("restore", "星河", hits, warm)
        fixed = shape in EDGES or shape == "expanded"
        first, second = [list(changes(hits, i, fixed)) for i in (0, 1)]
        paste = paste_command(view, reader, first)
        for case, command, notice, rows in [
                ("paste", paste, "Pasted", first), ("undo", "history undo", "Undone", []),
                ("redo", "history redo", "Redone", first)]:
            elapsed = submit(command, notice)
            yield query(case, "青", rows, updated, elapsed)
            yield query(case + "-fts", "青禾0", rows, "fts")
            check_store(edit, rows + hits[32:] if rows else hits, 0 if rows else None)

        # Only adaptive can transfer blocks across both commits.
        elapsed = submit("history undo", "Undone") + submit("history redo", "Redone")
        yield query("paired", "星", first + hits[32:], updated if policy == "adaptive" else fresh, elapsed)
        elapsed = submit(paste_command(view, reader, second), "Pasted")
        yield query("replace", "青", second, updated, elapsed)
        yield query("old-fts", "青禾0", [], "fts")
        yield query("new-fts", "青禾1", second, "fts")
        yield query("hidden", "星河", second + hits[32:], warm)
        if shape == "wide-blocks":
            yield query("updated-spill", "界", [second[5]], warm)
            yield query("tail", "尾", hits[-1:], warm)
        check_store(edit, second + hits[32:], 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("observer", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--rounds", type=int, default=4)
    mode.add_argument("--check", action="store_true", help="check each layout once without timing thresholds")
    parser.add_argument("--adaptive", action="store_true", help="include adaptive in the timing rotation")
    args = parser.parse_args()
    if not 1 <= args.rounds <= 50:
        parser.error("expected 1–50 rounds")
    signal.signal(signal.SIGALRM, timeout)
    rounds = 1 if args.check else args.rounds
    run, exe = args.fixtures.resolve(), args.observer.resolve()
    books = run / "viewer/table/books.sqlite3"
    out = Path(tempfile.mkdtemp(prefix="compare.", dir=run))
    print("Comparison evidence:", out, flush=True)
    policies = ["auto", "chunked"]
    if args.adaptive or args.check:
        policies.append("adaptive")
    summary = dict(books=digest(books), observer=digest(exe), rounds=rounds, policies=policies,
                   sqlite=sqlite3.sqlite_version, shapes={}, workloads={})
    with (out / "events.csv").open("w") as stream:
        columns = "trial shape policy busy_pct case matches action frame_ms cpu_ms write_ms reserved growth_kib huge_delta_kib"
        writer = csv.DictWriter(stream, fieldnames=columns.split())
        writer.writeheader()
        for shape, layout in LAYOUTS.items():
            with tempfile.TemporaryDirectory(dir=out) as tmp:
                work = Path(tmp)
                source, hits, total = make_layout(run, work, shape)
                original = digest(source)
                size, fields, width = layout
                if shape in EDGES:
                    assert total == size * (width + 16)
                summary["shapes"][shape] = dict(rows=size, hidden_fields=fields, normalized_bytes=total)
                groups = {policy: [] for policy in policies}
                for trial in range(rounds):
                    shift = trial % len(policies)
                    block_traces = {}
                    for policy in policies[shift:] + policies[:shift]:
                        log = out / f"{shape}-{policy}-{trial}.log"
                        start, idle = cpu()
                        samples = list(exercise(work, source, exe, log, shape, policy, hits, total))
                        end, rest = cpu()
                        if policy in ("chunked", "adaptive"):
                            block_traces[policy] = cache_trace(samples)
                        busy = round(100 * (1 - (rest - idle) / max(1, end - start)), 2)
                        for sample in samples:
                            writer.writerow(dict(trial=trial, shape=shape, policy=policy, busy_pct=busy, **sample))
                        stream.flush()
                        edits = [x for x in samples if x["case"] in ("paste", "undo", "redo", "replace")]
                        writes = sum(x["write_ms"] for x in edits)
                        searches = sum(x["frame_ms"] for x in edits)
                        groups[policy].append(dict(
                            cold_ms=samples[0]["frame_ms"], warm_ms=samples[1]["frame_ms"],
                            writes_ms=writes, searches_ms=searches, combined_ms=writes + searches,
                            cold_kib=samples[0]["growth_kib"], final_kib=samples[-1]["growth_kib"],
                            reserved=max(x["reserved"] for x in samples)))
                    if "adaptive" in block_traces and block_traces["chunked"][0][1] == "built":
                        # Require equal capacities up to the first diverging
                        # operation. Rebuilding can change the spare capacity.
                        diverged = False
                        for chunk, merged in zip(block_traces["chunked"], block_traces["adaptive"], strict=True):
                            if chunk[0] == "paired":
                                assert chunk[1] == "built" and merged[:2] == ("paired", "patch")
                                diverged = True
                            elif not diverged:
                                assert chunk == merged, (shape, chunk, merged)
                            else:
                                assert chunk[:2] == merged[:2], (shape, chunk, merged)
                        assert diverged
                assert digest(source) == original
                for policy, group in groups.items():
                    summary["workloads"][f"{shape}/{policy}"] = {
                        k: describe([x[k] for x in group]) for k in group[0]}
                print(f"PASS {shape} 32-row pastes, undo/redo, paired commits, SQLite and FTS5", flush=True)
    assert digest(books) == summary["books"]
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


if __name__ == "__main__":
    main()
