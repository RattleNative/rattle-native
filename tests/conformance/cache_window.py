"""Compare search cache policies on private Wayland table windows."""
from contextlib import closing, contextmanager
import csv
from functools import lru_cache
import json
import math
import os
from pathlib import Path
import shutil
import sqlite3
from statistics import median
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).parent))
from cache_batch import LIMIT
from cache_compare import changes
from latency_driver import devices, send, type_keys, verify_output, wait_for_page
from table_filter import process_kib
from table_paging import cpu, digest


MODES = ("default", "adaptive")
EVENT_FIELDS = "mode trial case matches action via submit_ms present_ms producer_kib growth_kib host_kib huge_kib busy_pct"
CASES = {"cold": 100, "warm": 100, "burst": 100000, "edited": 32, "fts": 32}


def cache_action(mode, case, lines):
    tags = [s for s in lines if s.startswith("text ")]
    if case.startswith("fts"):
        assert not tags, tags
        return "fts"
    if mode == "default" or (mode == "second" and case == "cold"):
        assert not tags, tags
        return "scan"
    if case == "cold" or (mode == "second" and case == "warm"):
        prefix = ["text adaptive chunked"] if mode == "adaptive" else []
        assert tags and tags[:-1] == prefix, tags
        assert tags[-1].startswith("text cache built 100000 "), tags
        assert 0 < int(tags[-1].split()[-1]) <= LIMIT
        return "build"
    if case == "edited":
        assert len(tags) == 3 and tags[0] == "text blocks patched 32 1", tags
        assert tags[1].startswith("text patch applied 100000 "), tags
        assert 0 < int(tags[1].split()[-1]) <= LIMIT
        tags = tags[2:]
    assert tags == ["text cache hit 100000"], tags
    return "patch" if case == "edited" else "hit"


def sample(mode, case, lines, stamp, end, count=None, *, action=cache_action):
    # Only the final draft may settle. Time the result frame, excluding any
    # earlier loading or focus change frames submitted by the same key.
    keys = [int(s.split()[2]) for s in lines if s.startswith("input key ")]
    queued = [s.split()[2] for s in lines if s.startswith("query queued ")]
    assert keys and queued, lines
    generation = queued[-1]
    expedited = [s for s in lines if s.startswith("query expedited ")]
    if case == "burst":
        assert len(queued) == 4 and len(keys) == 4 and not expedited, lines
    else:
        assert expedited == ["query expedited " + generation], lines
    assert [s for s in lines if s.startswith("query applied ")] == ["query applied " + generation], lines
    assert [s for s in lines if s.startswith("query start ")] == ["query start " + generation], lines
    applied = lines.index("query applied " + generation)
    if count is None:
        count = CASES[case]
    assert f"page 0 {count} 24 {int(case.startswith('fts'))}" in lines[applied:], lines
    via, = [s.split()[-1] for s in lines[applied:] if s.startswith("query state ")]
    start = keys[-1]
    assert start <= min(stamp, end), lines
    return dict(case=case, matches=count, action=action(mode, case, lines), via=via,
                submit_ms=round((stamp - start) / 1e6, 3), present_ms=round((end - start) / 1e6, 3))


def chord(mod, key):
    type_keys("-M", mod, "-k", key, "-m", mod)


def records(db):
    return [tuple(map(str, row)) for row in db.execute(
        "SELECT id,f2_title,f0_author,f1_pages FROM records ORDER BY position LIMIT 33")]


def check_edit(path, expected, edited, log, proc, offset):
    # A concurrent reader can block COMMIT in rollback journal mode. The
    # synchronous write has returned when the host presents this key's frame.
    lines, _, _ = wait_for_page(log, proc, offset, "input key ", state="key state ")
    count = 99968 if edited else 100000
    assert any(s.startswith("page ") and s.endswith(f" {count} 24 0") for s in lines), lines
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("BEGIN")
        assert records(db) == expected, path
        ids = db.execute("SELECT rowid FROM rsh_fts_records WHERE body MATCH '青禾0'").fetchall()
        assert {str(i) for i, in ids} == ({r[0] for r in expected[:32]} if edited else set())


@lru_cache(maxsize=6)  # Three short-search prefixes and three indexed ones.
def reference(fixtures, run, events):
    # Replay the settled commands synchronously with caching disabled.
    bundle = (fixtures / "book-grid.rshb").read_bytes()
    env = os.environ.copy()
    env.pop("RTN_TABLE_TEXT_CACHE", None)
    with tempfile.TemporaryDirectory(dir=run) as tmp:
        commands = subprocess.check_output(
            [fixtures / "book-software", fixtures / "viewer/table/books.sqlite3",
             (fixtures / "index-format.txt").read_text().strip(), Path(tmp) / "edit", "--live", str(len(bundle))],
            input=bundle + "".join(e + "\n" for e in events).encode(), env=env, stderr=subprocess.PIPE, timeout=20)
    return subprocess.check_output([fixtures / "rattle-frame", "--check"], input=commands,
                                   stderr=subprocess.PIPE, timeout=30).split(b"\n", 3)[3]


class Session:
    cache_action = staticmethod(cache_action)

    def __init__(self, fixtures, run, mode, trial, output, workload=None):
        self.fixtures, self.run, self.mode, self.trial, self.output = fixtures, run, mode, trial, output
        self.workload = workload
        self.name = f"{mode}-{trial}" + (f"-{workload}" if workload else "")
        self.log = run / f"{self.name}.log"
        self.events = []

    def search(self, case, term, count=None):
        type_keys("-k", "Tab")
        first = not self.events
        self.events.append("tab")
        if not first:
            chord("ctrl", "a")
            self.events.append("edit select")
        offset = self.log.stat().st_size
        tick, idle = cpu()
        if case == "burst":
            type_keys("b", "-s", "35", "o", "-s", "35", "o", "-s", "35", "-k", "BackSpace")
        else:
            type_keys(term, "-s", "20", "-k", "Return")
        lines, stamp, end = wait_for_page(self.log, self.proc, offset, "query applied ")
        ticks, rest = cpu()
        result = sample(self.mode, case, lines, stamp, end, count, action=self.cache_action)
        private, huge = process_kib(self.child)
        host, _ = process_kib(self.proc.pid)
        busy = round(100 * (1 - (rest - idle) / max(1, ticks - tick)), 2)
        self.events.append("edit commit " + term)
        if case != "burst":
            self.events.append("edit submit")
        image = self.run / f"{self.name}-{case}.png"
        send("grim", image)
        pixels = subprocess.check_output(["magick", image, "-depth", "8", "RGB:-"], timeout=5)
        assert pixels == reference(self.fixtures, self.run, tuple(self.events)), image
        if case == "burst":
            type_keys("-k", "Return")
            self.events.append("edit submit")
        if self.workload:
            result["workload"] = self.workload
        self.output.writerow(dict(mode=self.mode, trial=self.trial, busy_pct=busy, **result,
                                  producer_kib=private, growth_kib=private - self.initial,
                                  host_kib=host, huge_kib=huge))

    def batch(self):
        original = self.original
        changed = list(changes(original, 0, False))
        text = "\n".join(f"{title}\t{pages}" for _, title, _, pages in changed)
        type_keys("-k", "Down", "-k", "Right")
        self.events.extend(["nav down", "nav right"])
        for key, command in [("Right", "right")] * 2 + [("Page_Down", "pagedown")] * 4 + [("Up", "up")]:
            chord("Shift", key)
            self.events.append("extend " + command)
        owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", text])
        try:
            for _ in range(50):
                value = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
                if value.returncode == 0 and value.stdout == text.encode():
                    break
                time.sleep(.03)
            else:
                raise AssertionError("private clipboard mismatch")
            for key, command in [("v", f"paste {len(text.encode())}\n{text}"),
                                 ("z", "history undo"), ("y", "history redo")]:
                offset = self.log.stat().st_size
                chord("ctrl", key)
                self.events.append(command)
                edited = key != "z"
                check_edit(self.edit, changed + original[32:] if edited else original, edited,
                           self.log, self.proc, offset)
        finally:
            owner.terminate()
            owner.wait(timeout=5)

    def searches(self):
        self.search("cold", "地")
        self.search("warm", "圖")
        self.search("burst", "bo")
        self.batch()
        self.search("edited", "青")
        self.search("fts", "青禾0")

    def ready(self, work):
        for _ in range(500):
            if "presented " in self.log.read_text():
                break
            assert self.proc.poll() is None, self.log.read_text()
            time.sleep(.01)
        else:
            raise TimeoutError(self.log)
        child, = Path(f"/proc/{self.proc.pid}/task/{self.proc.pid}/children").read_text().split()
        assert Path(f"/proc/{child}/exe").samefile(self.fixtures / "book-software")
        self.child = int(child)
        self.edit, = work.glob("session.*/edit/table/books.sqlite3")
        with closing(sqlite3.connect(self.edit.as_uri() + "?mode=ro", uri=True)) as db:
            self.original = records(db)
        self.initial, _ = process_kib(self.child)

    def close(self):
        send("swaymsg", "-q", f"[pid={self.proc.pid}] kill")
        assert self.proc.wait(timeout=5) == 0 and not Path(f"/proc/{self.child}/exe").exists()
        trace = self.log.read_text()
        assert "query notifications enabled" in trace and "query joined" in trace
        assert "query failed" not in trace and "text patch discarded" not in trace

    def launch(self):
        with self.opened():
            self.searches()

    @contextmanager
    def opened(self):
        env = os.environ.copy()
        env.pop("RTN_TABLE_POLL", None)
        env.pop("RTN_TABLE_TEXT_CACHE", None)
        if self.mode != "default":
            env["RTN_TABLE_TEXT_CACHE"] = self.mode
        with tempfile.TemporaryDirectory(dir=self.run) as tmp, self.log.open("wb") as trace:
            work = Path(tmp)
            env["RTN_TABLE_LAYOUT_DIR"] = tmp
            shutil.copy(self.fixtures / "book-demo", work)
            for name in ("book-software", "viewer", "index-format.txt"):
                (work / name).symlink_to(self.fixtures / name)
            with (self.fixtures / "book-grid.rshb").open("rb") as bundle:
                self.proc = subprocess.Popen([self.run / "rattle-window", work / "book-demo"],
                                             stdin=bundle, stderr=trace, env=env)
                try:
                    self.ready(work)
                    yield self
                    self.close()
                finally:
                    if self.proc.poll() is None:
                        self.proc.kill()
                        self.proc.wait(timeout=5)


def summarize(rows, rounds):
    expected = [(i, mode, case) for i in range(rounds)
                for mode in (MODES if i % 2 == 0 else reversed(MODES)) for case in CASES]
    assert [(int(r["trial"]), r["mode"], r["case"]) for r in rows] == expected
    result = {}
    for case in CASES:
        paired = {}
        details = {}
        for mode in MODES:
            group = [r for r in rows if r["case"] == case and r["mode"] == mode]
            paired[mode] = [float(r["present_ms"]) for r in group]
            metrics = ("submit_ms", "present_ms", "growth_kib", "producer_kib", "host_kib", "busy_pct")
            details[mode] = {col: round(median(float(r[col]) for r in group), 3) for col in metrics}
            details[mode]["present_p95_ms"] = sorted(paired[mode])[math.ceil(.95 * rounds) - 1]
        delta = [a - b for a, b in zip(paired["adaptive"], paired["default"], strict=True)]
        result[case] = dict(**details, paired_delta_ms=round(median(delta), 3),
                            adaptive_faster=sum(v < 0 for v in delta))
    return result


def benchmark(fixtures, run, rounds, plan, session, report, *, workloads=False):
    verify_output(run)
    books = fixtures / "viewer/table/books.sqlite3"
    original = digest(books)
    with devices(run), (run / "events.csv").open("w", newline="") as f:
        fields = EVENT_FIELDS
        if workloads:
            fields += " workload"
        output = csv.DictWriter(f, fieldnames=fields.split())
        output.writeheader()
        for trial, mode, workload in plan:
            session(fixtures, run, mode, trial, output, workload).launch()
            f.flush()
            print(f"PASS window {trial} {mode}" + (f" {workload}" if workload else ""), flush=True)
    assert digest(books) == original
    with (run / "events.csv").open(newline="") as stream:
        rows = list(csv.DictReader(stream))
    busy = [float(r["busy_pct"]) for r in rows]
    summary = dict(rounds=rounds, books=original, bundle=digest(fixtures / "book-grid.rshb"),
                   host=digest(run / "rattle-window"), producer=digest(fixtures / "book-software"),
                   busy_pct=dict(median=median(busy), maximum=max(busy)),
                   watchdog=sum(r["via"] == "poll" for r in rows), cases=report(rows, rounds))
    (run / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


def main():
    fixtures, run = map(Path, sys.argv[1:3])
    rounds = int(sys.argv[3])
    if not 2 <= rounds <= 50 or rounds % 2:
        raise ValueError("expected an even number of rounds from 2 to 50")
    plan = ((i, mode, None) for i in range(rounds)
            for mode in (MODES if i % 2 == 0 else reversed(MODES)))
    benchmark(fixtures, run, rounds, plan, Session, summarize)


if __name__ == "__main__":
    main()
