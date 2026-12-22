"""Segmented receipt cleanup under contention on synthetic copies only."""
from itertools import permutations
from select import select

from retention import fresh, inspect, request
from schedule import measure, segments, writer


def sequence(h, n):
    return [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo", "undo"] * (n // 4))]


def seed(h, name):
    root = fresh(h, name)
    commands = sequence(h, 128)
    rows, _ = h.execute(root, commands, tick=0)
    h.expect(rows, ["applied"] * len(commands))
    return root, commands


def interruption(h, size, fault):
    root, commands = seed(h, f"{size}-{fault}")
    mode = f"segment{size}"
    with writer(h, root, ["60:timer"], mode, fault, at=2) as client:
        client.proc.stdin.write(b"+")
        assert client.read()[:-1] == ["ack", "timer", "0", "0"]
        log = client.close({"veto": 2, "before": 91, "after": 92}[fault])
        assert f"fault {fault} 2" in log
        if fault == "veto":
            assert "invalid: SQLite store" in log
        assert [s["retired"] for s in client.sweeps] == [size]
    # Only the committed prefix is expired. Surviving receipts still answer
    # exact retries until their own transaction commits.
    retired = size * (2 if fault == "after" else 1)
    inspect(h, root, commands, retired, 60)
    rows, _ = h.execute(root, commands, tick=60)
    h.expect(rows, ["expired request"] * retired + ["duplicate"] * (128 - retired), [(0, 0)] * 128)
    with writer(h, root, [], mode) as restarted:
        restarted.close()
        assert [s["retired"] for s in restarted.sweeps] == list(range(retired + size, 129, size))
    inspect(h, root, commands, 128, 60)
    fresh_op = request(h, 128, h.paste)
    rows, _ = h.execute(root, [commands[-1], fresh_op, fresh_op], tick=61)
    h.expect(rows, ["expired request", "applied", "duplicate"], [(0, 0), (1, 1), (1, 1)])
    inspect(h, root, commands + [fresh_op], 128, 61, changed=True)
    print("PASS segment", size, fault, "partial commit, restart, retry and next edit", flush=True)
    return dict(size=size, fault=fault, retired_at_exit=retired, resumed=len(restarted.sweeps), final_head=129)


def priority(h, size):
    root, commands = seed(h, f"{size}-priority")
    edits = [request(h, 128 + i, a) for i, a in enumerate([h.paste, "undo", "redo"])]
    steps = ["60:timer"] + ["60:" + cmd for cmd in edits]
    with writer(h, root, steps, f"segment{size}", "hold", at=1) as client:
        proc = client.proc
        proc.stdin.write(b"+")
        assert client.read()[:-1] == ["ack", "timer", "0", "0"]
        assert select([proc.stderr], [], [], 10)[0] and proc.stderr.readline() == b"fault hold 1\n"
        inspect(h, root, commands, 0, 0)
        rows, _ = h.execute(root, [commands[0]], tick=60)
        h.expect(rows, ["SQLite busy"])
        # One pipe write releases COMMIT and guarantees three requests are
        # already queued when the worker next checks for foreground input.
        proc.stdin.write(b"++++")
        client.sweep(client.read())
        assert client.sweeps[0]["reason"] == "idle" and client.sweeps[0]["retired"] == size
        for cursor in ("1", "0", "1"):
            assert client.read()[:-1] == ["ack", "applied", cursor, "1"]
        client.close()
        assert [s["retired"] for s in client.sweeps] == list(range(size, 129, size))
    inspect(h, root, commands + edits, 128, 60, changed=True, full=True)
    print("PASS segment", size, "busy, priority between commits, live undo/redo and drain", flush=True)


def burst(h, size):
    root = fresh(h, f"{size}-burst")
    commands = sequence(h, 228)
    with writer(h, root, ["0:" + s for s in commands], f"segment{size}") as client:
        client.proc.stdin.write(b"+" * len(commands))
        for head in range(1, len(commands) + 1):
            assert client.read()[:-1] == ["ack", "applied", str(head % 2), "1"]
            if head > 128 and (head - 128) % size == 0:
                client.sweep(client.read())
                assert client.sweeps[-1]["reason"] == "limit"
                assert client.sweeps[-1]["retired"] == head - 128
        client.close()
        assert client.sweeps[-1]["retired"] == 100
    inspect(h, root, commands, 100, 0)
    print("PASS segment", size, "continuous input, bounded growth and partial tail", flush=True)


def check_cases(h):
    for size in (32, 64):
        priority(h, size)
        burst(h, size)
    h.save("recovery.csv", [interruption(h, size, f) for size in (32, 64)
                            for f in ("veto", "before", "after")])


def benchmark(h):
    measure(h, list(permutations(["deferred", *segments])))
