"""Ten thousand in-memory pushes through the same actions as the small fixtures."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def initial(name="tasks", count=10_000):
    draft = "draft" if name == "tasks" else "title"
    args = ["--list-limit=10000"]
    for i in range(1, count + 1):
        text = "Map 地圖" if i in (1, 5000, 10_000) else f"Task {i}"
        args.extend([f"--prime={draft}={text}", "--prime=2"])
    return args


def verify(run):
    data = (run / "tasks.rshb").read_bytes()
    setup = initial()
    actions = ["query= mAP ", "7:10000:up", "7:10000:toggle", "query=圖",
               "7:5000:remove", "query=missing", 5, "draft=新", 2]
    snapshots = []
    for adapter in ("reference", "replay"):
        def replay(args):
            return subprocess.run([run / adapter, *map(str, args)], input=data,
                                  capture_output=True, timeout=60)

        for invalid in [["--list-limit=0"], ["--list-limit=10001"],
                        ["--list-limit=1", "--prime=draft=x", "--prime=2", "--prime=2"],
                        [*setup, "--prime=draft=full", "--prime=2"]]:
            rejected = replay(invalid)
            assert rejected.returncode > 0 and not rejected.stdout, (adapter, rejected.stderr[:200])
        result = replay([*setup, *actions])
        assert result.returncode == 0, (adapter, result.stderr[:200])
        snapshots.append(result.stdout)
    assert snapshots[0] == snapshots[1], "10k Rust/Rattle list trace mismatch"
    frames = []
    for line in snapshots[0].decode().splitlines():
        if line.startswith("S\t"):
            frames.append([])
        elif line.startswith("D\t"):
            _, slot, key, done, text = line.split("\t")
            assert slot == "7"
            frames[-1].append((int(key), int(done), text))
    ids = list(range(1, 10_001))
    remaining = ids[:4999] + [10000] + ids[5000:-1]
    expected = [ids, [1, 5000, 10000], [1, 10000, 5000], [1, 10000, 5000],
                [1, 10000, 5000], [1, 10000], [], remaining, remaining, remaining + [10001]]
    for index, (rows, order) in enumerate(zip(frames, expected, strict=True)):
        assert [row[0] for row in rows] == order, index
        assert [key for key, done, _ in rows if done] == ([10000] if index >= 3 and order else []), index
    assert frames[-1][-1] == (10001, 0, "新")
    assert frames[-1][4999] == (10000, 1, "Map 地圖")
    (run / "virtual.json").write_text(json.dumps({
        "initial_rows": 10_000, "actions": actions, "sizes": list(map(len, frames)),
        "trace_sha256": hashlib.sha256(snapshots[0]).hexdigest(),
        "final_middle": frames[-1][4999], "final_last": frames[-1][-1],
    }, ensure_ascii=False, indent=2) + "\n")
    print("10,000 tasks: 10 Rust/Rattle frames agree, filtered IDs, capacity and non-reuse checked")


if __name__ == "__main__":
    run = Path(sys.argv[1]).resolve()
    if sys.argv[2:] == ["--demo"]:
        with (run / "tasks.rshb").open("rb") as source:
            subprocess.run([Path("out/rattle-window/desktop"), *initial()], stdin=source, check=True)
    elif len(sys.argv) == 2:
        verify(run)
    else:
        raise SystemExit("usage: virtual.py EVIDENCE [--demo]")


def window(fixtures, run, name, full, wait_for, capture):
    """Compare the realized cells with an independent scan of the entire source."""
    dest = run / ("virtual-" + name) / ("full" if full else "partial")
    dest.mkdir(parents=True)
    log = dest / "events.log"
    shots = []
    stats = []
    size = (600, 420)
    slot, top, height, parts = (7, 226, 44, 4) if name == "tasks" else (3, 134, 56, 5)
    pitch = height + 8
    order = list(range(1, 10_001))

    def sample(label, message, cmd=None, subset=None):
        ids = order if subset is None else subset
        if cmd is not None:
            times = log.read_text().splitlines().count(message)
            subprocess.run(cmd, check=True, timeout=8)
            wait_for(proc, log, message, times + 1)
        else:
            wait_for(proc, log, message)
        # SDL can announce readiness before Sway has mapped the first frame.
        for _ in range(30 if label == "top" else 1):
            rgb = capture(dest / f"{label}.png", size)
            if rgb != bytes(len(rgb)):
                break
        else:
            raise AssertionError((name, label, "blank window"))
        shots.append(rgb)
        line = [s for s in log.read_text().splitlines() if s.startswith("viewport ")][-1]
        fields = line.split()
        current, matches, scroll, limit, built = map(int, fields[1:6])
        actual = [tuple(map(int, pair.split(":"))) for pair in fields[6:]]
        expected = []
        for i, key in enumerate(ids):
            y = top + i * pitch - scroll
            if y < size[1] and y + height > 72:
                expected.append((key, y))
        maximum = max(0, top + max(0, len(ids)*pitch - 8) + 24 - size[1])
        assert (current, matches, limit) == (slot, len(ids), maximum), (label, line, maximum)
        assert 0 <= scroll <= maximum and actual == expected, (label, line, expected)
        assert built == parts * (len(ids) if full else len(expected)), (label, line)
        stats.append(dict(frame=label, size=size, scroll=scroll, total=matches,
                          cells=built, visible=actual))
        return scroll

    def key(label, symbol, message, shift=False):
        chord = ["-M", "Shift", "-k", symbol, "-m", "Shift"] if shift else ["-k", symbol]
        return sample(label, message, ["wtype", "-s", "80", *chord, "-s", "70"])

    def resize(w, h):
        nonlocal size
        size = (w, h)
        sample(f"resize-{w}", f"size {w} {h}", ["swaymsg", "-q", f"output HEADLESS-1 mode {w}x{h}"])

    def click(x, y):
        return [run / "click", str(x), str(y)]

    args = [run / "desktop", "--trace-viewport", *initial(name)]
    if full:
        args.append("--full")
    with (fixtures / f"{name}.rshb").open("rb") as source, log.open("wb") as output:
        proc = subprocess.Popen(args, stdin=source, stdout=output, stderr=subprocess.STDOUT)
        try:
            sample("top", "ready")
            key("page", "Page_Down", "scroll 324")
            if name == "tasks":
                middle = 324 + 64 * 4096
                sample("middle", f"scroll {middle}", [*click(300, 210), "wheel", "64"])
                key_id, y = stats[-1]["visible"][2]
                sample("middle-toggle", f"row 7 {key_id} 0", click(100, y + 22))
                assert shots[-1] != shots[-2]
                sample("middle-restore", f"row 7 {key_id} 0", click(100, y + 22))
                assert shots[-1] == shots[-3]
                resize(800, 520)
                resize(400, 420)
                resize(600, 420)
                key("blur", "Escape", "focus 0")
            last = key("last", "Tab", f"cell 10000 {parts-1}", True)
            maximum = top + len(order)*pitch - 8 + 24 - size[1]
            assert last == maximum - 12
            key("end", "Page_Down", f"scroll {maximum}")
            key("offscreen", "Page_Up", f"scroll {maximum - 324}")
            key("back", "Tab", f"cell 10000 {parts-2}", True)
            key("forward", "Tab", f"cell 10000 {parts-1}")
            order.pop()
            key("delete", "Return", f"row {slot} 10000 {parts-1}")
            assert stats[-1]["visible"][-1][0] == 9999
            key("home", "Tab", "focus 2")
            assert stats[-1]["scroll"] == 0
            if name == "tasks":
                sample("search", "focus 5", click(85, 156))
                sample("matches", "edited 4 3", ["wtype", "-s", "80", "map", "-s", "70"], [1, 5000])
                sample("move", "row 7 5000 1", click(330, 300), [5000, 1])
                order[0], order[4999] = order[4999], order[0]
                sample("clear", "click 5", click(400, 156))
                assert stats[-1]["visible"][0][0] == 5000
            subprocess.run(["swaymsg", "-q", f"[pid={proc.pid}] kill"], check=True, timeout=5)
            assert proc.wait(timeout=5) == 0
        finally:
            if proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=5)
    assert "Map 地圖" not in log.read_text()
    (dest / "viewport.json").write_text(json.dumps(stats, indent=2) + "\n")
    return shots


def windows(fixtures, run, wait_for, capture):
    for name in ("tasks", "queue"):
        partial = window(fixtures, run, name, False, wait_for, capture)
        eager = window(fixtures, run, name, True, wait_for, capture)
        for index, (a, b) in enumerate(zip(partial, eager, strict=True)):
            assert a == b, (name, index, "virtual and eager pixels differ")
        print(f"{name}: 10,000 rows, {len(eager)} matching virtual and eager frames")
