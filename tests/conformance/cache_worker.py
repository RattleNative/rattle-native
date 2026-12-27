"""Stage a worker-only release for failed builds with no deferred retry."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from cache_layout import check_code
from cache_release import TERMS, expected_rows, experiment, session
from table_filter import measure, producer
from table_paging import digest


ARMS = ("control", "direct", "on", "off")
ORDERS = tuple(tuple(ARMS[(start + i) % 4] for i in (0, 1, 3, 2)) for start in range(4))
PAIRS = (("on", "off"), ("on", "control"), ("off", "control"),
         ("direct", "control"), ("on", "direct"))

# Reuse the hint slot until prepare returns. Restore Measure even on failure
# so that a later request or replacement reader cannot inherit the event.
TAKE = """
impl Store {
    pub(crate) fn take_rejected_build(&mut self) -> bool {
        if !matches!(self.next_cache, CacheHint::Rejected) { return false; }
        self.next_cache = CacheHint::Measure;
        matches!(self.cache_policy, CachePolicy::Adaptive)
    }
}
"""
HOOK = """    if page.source_mut().take_rejected_build() && result.is_ok() && unsafe { paged_cancelled(generation) == 0 } {
        let enabled = true;
        if enabled { std::alloc::release_kept(); }
    }
"""


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected one occurrence of {old!r}")
    return text.replace(old, new)


def stage(src, arm):
    short = src / "sqlite/short.rt"
    text = short.read_text()
    if arm == "direct":
        marker = '                eprintln!("text cache limit {}", LIMIT);'
        short.write_text(replace_once(text, marker, marker + """
                if adaptive { std::alloc::release_kept(); }"""))
        return
    text = replace_once(text, "enum CacheHint { Sample, Measure }",
                        "enum CacheHint { Sample, Measure, Rejected }")
    terminal = "self.next_cache = CacheHint::Measure;\n                        TextCache::Off"
    short.write_text(replace_once(text, terminal, terminal.replace("Measure", "Rejected")) + TAKE)
    worker = src / "filter.rt"
    hook = HOOK
    if arm == "off":
        hook = replace_once(hook, "let enabled = true;", "let enabled = false;")
    elif arm == "trace":
        call = "std::alloc::release_kept();"
        hook = replace_once(hook, call, call + ' eprintln!("worker release {}", generation);')
    marker = "    unsafe { paged_unwatch(page.source().handle(), generation); }"
    worker.write_text(replace_once(worker.read_text(), marker, hook + marker))


def build(run, timer=Path("tests/conformance/table_filter.c")):
    timer = timer.resolve()
    subprocess.run(["runtime/rattle/paging/build.sh", run / "control", "--software", timer], check=True)
    for arm in (*ARMS[1:], "trace"):
        out = run / arm
        shutil.copytree(run / "control/src", out / "src")
        stage(out / "src", arm)
        subprocess.run(["runtime/rattle/platform/linux/link.sh", out, "src/main.rt", "paging",
                        timer, "--queries"], check=True)
    for arm in ARMS:
        out = run / arm
        (out / "symbols.txt").write_bytes(subprocess.check_output(["nm", "-n", out / "desktop"]))
        if arm in ("on", "off"):
            subprocess.run(["objcopy", "-O", "binary", "--only-section=.rattle.text",
                            out / "desktop", out / "code.bin"], check=True)
    assert (run / "on/symbols.txt").read_bytes() == (run / "off/symbols.txt").read_bytes()
    offset = check_code((run / "on/code.bin").read_bytes(), (run / "off/code.bin").read_bytes())
    print(f"PASS .rattle.text differs at byte offset {offset}", flush=True)
    paths = sorted(run.glob("*/desktop")) + [timer, Path(__file__)]
    paths.extend(timer.with_name(f"cache_{name}.py") for name in ("layout", "limit", "release"))
    (run / "versions.txt").write_text("".join(f"{digest(p)}  {p}\n" for p in paths))


def check_trace(lines, release):
    calls = [line for line in lines if line.startswith("worker release ")]
    if not release:
        assert not calls, calls
        return
    assert calls == ["worker release 1"], calls
    limit, = [i for i, line in enumerate(lines) if line == "text cache limit 8388608"]
    done, = [i for i, line in enumerate(lines) if line.startswith("worker ns 1 ")]
    assert limit < lines.index(calls[0]) < done < lines.index("query applied 1"), lines


def trace(run, shapes):
    for shape in shapes:
        db = run / shape / "viewer/table/books.sqlite3"
        before = digest(db)
        expected = expected_rows(db)
        session(run, shape, db, 0, "trace", expected)
        log = run / f"{shape}-0-trace.log"
        check_trace(log.read_text().splitlines(), shape == "over")
        if shape == "over":
            # The same failed allocation under a non-adaptive policy must not trim.
            for policy in ("chunked", None):
                log = run / f"policy-{policy or 'default'}.log"
                with producer(run / shape, db, run / "trace/desktop", log, policy) as (view, reader):
                    for term in TERMS[:2]:
                        view.send("tab", "edit select")
                        measure(view, reader, term, ["edit commit " + term, "edit submit"],
                                100, expected[term], False)
                lines = log.read_text().splitlines()
                assert [s for s in lines if s.startswith("text ")] == (
                    ["text cache limit 8388608"] if policy else [])
                check_trace(lines, False)
        assert digest(db) == before
    print("PASS release only on the first terminal adaptive overflow", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("rounds", nargs="?", type=int, default=24, choices=range(4, 41, 4))
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    source = args.source.resolve()
    os.chdir(root)
    os.environ.pop("PAGED_TRACE_QUERY", None)
    (root / "out").mkdir(exist_ok=True)
    run = Path(tempfile.mkdtemp(prefix="table-worker-builds.", dir=root / "out"))
    print(f"Worker evidence: {run}", flush=True)
    build(run)
    counts = dict.fromkeys(("over", "retry", "budget"), args.rounds)
    counts.update(exact=4, flat=4)
    experiment(source, run, args.rounds, counts, ORDERS, PAIRS)
    trace(run, counts)


if __name__ == "__main__":
    main()
