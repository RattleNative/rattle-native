"""Time SDL input through the final Wayland presentation on a private output."""
import csv
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time
import tempfile

sys.path.insert(0, str(Path(__file__).parent))
from table_paging import cpu, digest
from software_driver import header as sort_header, rule

fixtures, run = map(Path, sys.argv[1:3])
rounds = int(sys.argv[3])
control = sys.argv[4] if len(sys.argv) > 4 else "poll"
assert control in ("poll", "baseline")
modes = (control, "notify")
assert 1 <= rounds <= 50
assert Path(os.environ["XDG_RUNTIME_DIR"]) == run == Path(os.environ["SWAYSOCK"]).parent
assert os.environ["WAYLAND_DISPLAY"] == "wayland-1" and "WAYLAND_SOCKET" not in os.environ
assert (run / "wayland-1").is_socket()
bundle = fixtures / "book-grid.rshb"
books = fixtures / "viewer/table/books.sqlite3"
original = digest(books)


def send(*args):
    subprocess.run(args, check=True, timeout=5)


def type_keys(*args):
    send("wtype", "-s", "60", *args, "-s", "60")


def header(x, modifier=None):
    if modifier:
        hold = subprocess.Popen(["wtype", "-M", modifier, "-s", "650", "-m", modifier])
        time.sleep(.15)
    try:
        send(run / "click", str(x), "95")
    finally:
        if modifier:
            assert hold.wait(timeout=3) == 0


def combined(log, proc, mode, trial, output):
    type_keys("-k", "Tab")
    offset = log.stat().st_size
    tick, idle = cpu()
    # Keep the last edit and Enter in one burst, inside the quiet period.
    # Measure from SDL's last key-down through the applied page, excluding
    # the intermediate frame that only closes the editor.
    type_keys("Book 0", "-s", "20", "-k", "Return")
    lines, stamp, end = wait_for_page(log, proc, offset, "query applied ")
    ticks, rest = cpu()
    busy = round(100 * (1 - (rest - idle) / max(1, ticks - tick)), 1)
    start = [int(s.split()[2]) for s in lines if s.startswith("input key ")][-1]
    generation = [s.split()[2] for s in lines if s.startswith("query queued ")][-1]
    applied, = [i for i, s in enumerate(lines) if s.startswith("query applied ")]
    assert lines[applied] == f"query applied {generation}" and "page 0 99999 24 1" in lines[applied:]
    assert start <= end and start <= stamp, lines
    via, = [s.split()[-1] for s in lines[applied:] if s.startswith("query state ")]
    output.writerow([mode, trial, "search", "Return", via, round((stamp - start) / 1e6, 3),
                     round((end - start) / 1e6, 3), busy, os.getloadavg()[0]])
    header(521)
    header(521)
    header(143, "Shift")
    for x, term in [(521, ">=10"), (400, "Ada")]:
        header(x, "ctrl")
        type_keys(term)
        offset = log.stat().st_size
        type_keys("-k", "Return")
        # A slow count can outlive the next input. Wait for the filter's
        # own committed page before opening another draft or measuring.
        wait_for_page(log, proc, offset, "query applied ")


def check_pixels(case, folder):
    # Use a fresh synchronous producer and a full replay to validate both
    # the filters/sort keys and the final wheel destination outside timing.
    events = []
    if case == "combined":
        events = ["tab", "edit commit Book 0", "edit submit", *sort_header(730),
                  *sort_header(730), *sort_header(200, "-shift"), *rule(730, ">=10"), *rule(560, "Ada")]
    events += ["end", "wheel 196,180 -4096", "home", "wheel 196,180 4096"]
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        commands = subprocess.check_output(
            [fixtures / "book-software", books, (fixtures / "index-format.txt").read_text().strip(),
             Path(temp) / "edit", "--live", str(bundle.stat().st_size)],
            input=bundle.read_bytes() + "".join(e + "\n" for e in events).encode(),
            stderr=subprocess.PIPE, timeout=15)
    expected = subprocess.check_output([fixtures / "rattle-frame", "--check"], input=commands,
                                       stderr=subprocess.PIPE, timeout=15).split(b"\n", 3)[3]
    image = folder / f"{case}.png"
    send("grim", image)
    assert subprocess.check_output(["magick", image, "-depth", "8", "RGB:-"], timeout=5) == expected, image


def wait_for_page(log, proc, offset, marker):
    # Ignore feedback for any loading frame. Match the submitted frame
    # after the requested page was installed, even if feedback runs inline.
    for _ in range(500):
        with log.open("rb") as trace:
            trace.seek(offset)
            lines = trace.read().rpartition(b"\n")[0].decode().splitlines()
        matches = [i for i, line in enumerate(lines) if line.startswith(marker)]
        if matches and any(line.startswith("query state ") for line in lines[matches[-1]:]):
            applied = matches[-1]
            submission, = [line for line in lines[applied:] if line.startswith("submitted ")]
            _, frame, stamp = submission.split()
            feedback = [s for s in lines if s.startswith(f"presented {frame} ")]
            if feedback:
                return lines, int(stamp), int(feedback[0].split()[2])
        assert proc.poll() is None, log.read_text()
        time.sleep(.01)
    raise AssertionError(lines)


def measure(log, proc, command, expected, count):
    offset = log.stat().st_size
    if command in ("End", "Home"):
        type_keys("-k", command)
        kind = "key"
    else:
        send(run / "click", "140", "126", command)
        kind = "wheel"
    lines, stamp, end = wait_for_page(log, proc, offset, "paging applied ")
    start, = [int(s.split()[2]) for s in lines if s.startswith(f"input {kind} ")]
    assert any(s.startswith(f"page {expected} {count} ") for s in lines), lines
    assert any(s.startswith("paging applied ") and s.endswith(f" {expected}") for s in lines), lines
    via, = [s.split()[-1] for s in lines if s.startswith("query state ")]
    assert start <= end and start <= stamp, lines
    return via, round((stamp - start) / 1e6, 3), round((end - start) / 1e6, 3)


def session(mode, trial, output):
    log = run / f"{mode}-{trial}.log"
    env = os.environ.copy()
    env.pop("RTN_TABLE_POLL", None)
    if mode == "poll":
        env["RTN_TABLE_POLL"] = "1"
    env["RTN_TABLE_LAYOUT_DIR"] = str(run / f"{mode}-{trial}")
    Path(env["RTN_TABLE_LAYOUT_DIR"]).mkdir()
    with bundle.open("rb") as src, log.open("wb") as trace:
        launcher = run if mode == "baseline" else fixtures
        proc = subprocess.Popen([run / "rattle-window", launcher / "book-demo"], env=env,
                                stdin=src, stderr=trace)
        try:
            for _ in range(500):
                if "presented " in log.read_text():
                    break
                assert proc.poll() is None, log.read_text()
                time.sleep(.01)
            else:
                raise TimeoutError(log)
            for case, count in [("position", 100000), ("combined", 90000)]:
                if case == "combined":
                    combined(log, proc, mode, trial, output)
                assert ("query notifications enabled" in log.read_text()) == (mode != "poll")
                for repeat in range(3):
                    tick, idle = cpu()
                    batch = []
                    for cmd, target in [("End", count - 8), ("-1200", count - 94),
                                        ("Home", 0), ("1200", 86)]:
                        via, submit, present = measure(log, proc, cmd, target, count)
                        batch.append([mode, trial, case, cmd, via, submit, present])
                    if repeat:
                        end, rest = cpu()
                        busy = round(100 * (1 - (rest - idle) / max(1, end - tick)), 1)
                        for row in batch:
                            output.writerow([*row, busy, os.getloadavg()[0]])
                check_pixels(case, Path(env["RTN_TABLE_LAYOUT_DIR"]))
            send("swaymsg", "-q", f"[pid={proc.pid}] kill")
            assert proc.wait(timeout=5) == 0 and "query joined" in log.read_text()
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait(timeout=5)


keyboard = subprocess.Popen(["wtype", "-s", "1200000"])
pointer = subprocess.Popen([run / "click", "12", "12", "park"], stdin=subprocess.PIPE)
try:
    with (run / "events.csv").open("w") as f:
        output = csv.writer(f)
        output.writerow("mode trial case command via submit_ms present_ms busy_pct load1".split())
        for trial in range(rounds):
            for mode in (modes if trial % 2 == 0 else reversed(modes)):
                session(mode, trial, output)
                f.flush()
finally:
    pointer.stdin.close()
    keyboard.terminate()
    keyboard.wait(timeout=5)
    pointer.wait(timeout=5)
assert digest(books) == original

with (run / "events.csv").open() as f:
    rows = list(csv.DictReader(f))
summary = dict(rounds=rounds, cpus=os.cpu_count(), books=original, bundle=digest(bundle),
               host=digest(run / "rattle-window"), producer=digest(fixtures / "book-software"),
               busy_pct=[min(float(r["busy_pct"]) for r in rows), max(float(r["busy_pct"]) for r in rows)],
               watchdog=sum(r["mode"] != "poll" and r["via"] == "poll" for r in rows), cases={})
if control == "baseline":
    summary["baseline"] = digest(run / "book-software")
for case in ("position", "combined", "search"):
    devices = [("key", ("Return",))] if case == "search" else [
        ("key", ("Home", "End")), ("wheel", ("-1200", "1200"))]
    for device, commands in devices:
        for mode in modes:
            samples = sorted(float(r["present_ms"]) for r in rows
                             if r["case"] == case and r["command"] in commands and r["mode"] == mode)
            assert len(samples) == rounds * (1 if case == "search" else 4)
            summary["cases"][f"{case}/{device}/{mode}"] = dict(
                n=len(samples), median_ms=round(statistics.median(samples), 3),
                p95_ms=samples[math.ceil(len(samples) * .95) - 1])
(run / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
for name, case in summary["cases"].items():
    print(name, case)
