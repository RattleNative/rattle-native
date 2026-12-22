"""Equal-capacity cleanup controls on synthetic Book copies only."""
from itertools import permutations
from select import select

from retention import fresh, inspect, request
from schedule import measure, writer
from segments import sequence


def transition(h, fault):
    # The first 160 receipts expire together. At capacity the adaptive
    # writer retires 64, leaving another 96 eligible for an idle/close pass.
    root = fresh(h, f"adaptive-{fault}")
    commands = sequence(h, 192)
    rows, _ = h.execute(root, commands[:128], tick=0)
    h.expect(rows, ["applied"] * 128)
    steps = [f"{0 if i < 160 else 60}:{commands[i]}" for i in range(128, 192)]
    priority = fault == "hold"
    if priority:
        edits = [request(h, 192 + i, op) for i, op in enumerate((h.paste, "undo", "redo"))]
        steps.extend("60:" + s for s in edits)
    with writer(h, root, steps, "adaptive192", fault, at=65 if priority else 66) as client:
        proc = client.proc
        proc.stdin.write(b"+" * 64)
        for head in range(129, 193):
            assert client.read()[:-1] == ["ack", "applied", str(head % 2), "1"]
        if priority:
            assert select([proc.stderr], [], [], 10)[0] and proc.stderr.readline() == b"fault hold 65\n"
            inspect(h, root, commands, 0, 60)
            rows, _ = h.execute(root, [commands[0]], tick=60)
            h.expect(rows, ["SQLite busy"])
            proc.stdin.write(b"++++")
        client.sweep(client.read())
        first = client.sweeps[0]
        assert (first["reason"], first["head"], first["retired"]) == ("limit", 192, 64)
        if priority:
            for cursor in ("1", "0", "1"):
                assert client.read()[:-1] == ["ack", "applied", cursor, "1"]
            client.sweep(client.read())
            second = client.sweeps[1]
            assert (second["reason"], second["head"], second["retired"]) == ("idle", 195, 160)
            client.close()
            assert len(client.sweeps) == 2
            inspect(h, root, commands + edits, 160, 60, changed=True, full=True)
            print("PASS adaptive cap, competing writer, foreground priority, undo/redo and idle drain", flush=True)
            return
        log = client.close({"veto": 2, "before": 91, "after": 92}[fault])
        assert f"fault {fault} 66" in log
        if fault == "veto":
            assert "invalid: SQLite store" in log
    retired = 160 if fault == "after" else 64
    inspect(h, root, commands, retired, 60)
    rows, _ = h.execute(root, commands, tick=60)
    h.expect(rows, ["expired request"] * retired + ["duplicate"] * (192 - retired), [(0, 0)] * 192)
    with writer(h, root, [], "adaptive192") as restarted:
        restarted.close()
        assert [s["retired"] for s in restarted.sweeps] == ([] if retired == 160 else [160])
    inspect(h, root, commands, 160, 60)
    new = request(h, 192, h.paste)
    rows, _ = h.execute(root, [commands[159], commands[160], new, new], tick=61)
    h.expect(rows, ["expired request", "duplicate", "applied", "duplicate"])
    inspect(h, root, commands + [new], 160, 61, changed=True)
    print("PASS adaptive", fault, "partial cleanup, reopen and next write", flush=True)
    return dict(fault=fault, retired_at_exit=retired, resumed=len(restarted.sweeps), final_head=193)


def check_cases(h):
    transition(h, "hold")
    h.save("recovery.csv", [transition(h, fault) for fault in ("veto", "before", "after")])


def benchmark(h):
    # Both profiles use identical logical time. Only client pacing changes.
    clock = (0, 5, 10, 15, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 180)
    orders = list(permutations(("whole192", "segment64", "adaptive192")))
    for profile, pauses in [("continuous", ()), ("gapped", tuple(range(32, 512, 32)))]:
        measure(h, orders, profile=profile, clock=clock, pauses=pauses, delay=.008)
