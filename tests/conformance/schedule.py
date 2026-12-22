"""Drive a single headless Rattle writer on a private copy, one request at a time."""
from contextlib import contextmanager
import math
import os
from select import select
import statistics
import subprocess
import time

from retention import fresh, inspect, request, ticks

gaps = (96, 256, 352, 512)
segments = {"segment32": 32, "segment64": 64}


class Client:
    def __init__(self, proc):
        self.proc = proc
        self.sweeps = []
        self.buffer = b""

    def read(self):
        while b"\n" not in self.buffer:
            assert select([self.proc.stdout], [], [], 10)[0], "worker timeout"
            chunk = os.read(self.proc.stdout.fileno(), 4096)
            assert chunk, ("worker stopped", self.proc.wait(timeout=5), self.proc.stderr.read())
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\n", 1)
        return line.decode().split()

    def sweep(self, row):
        tag, reason, tick, head, retired, elapsed = row
        assert tag == "sweep", row
        self.sweeps.append(dict(reason=reason, tick=int(tick), head=int(head),
                                retired=int(retired), ns=int(elapsed)))

    def send(self, cursor, status="applied"):
        start = time.monotonic_ns()
        self.proc.stdin.write(b"+")
        row = self.read()
        while row[0] == "sweep":
            self.sweep(row)
            row = self.read()
        elapsed = time.monotonic_ns() - start
        assert row[:-1] == ["ack", status, str(cursor), "1"], row
        return elapsed, int(row[-1])

    def close(self, code=0):
        start = time.monotonic_ns()
        self.proc.stdin.close()
        # Wait for EOF without including Popen.wait's polling backoff in timing.
        while True:
            assert select([self.proc.stdout], [], [], 10)[0], "close timeout"
            chunk = os.read(self.proc.stdout.fileno(), 4096)
            if not chunk:
                break
            self.buffer += chunk
        assert self.proc.wait(timeout=10) == code
        elapsed = time.monotonic_ns() - start
        while self.buffer:
            self.sweep(self.read())
        log = self.proc.stderr.read().decode().splitlines()
        if code:
            return log
        tag, wait, duration = log[-1].split()
        assert tag == "scheduler"
        return elapsed, 100 * int(wait) / int(duration)


@contextmanager
def writer(h, root, steps, mode="deferred", fault=None, at=1):
    args = [h.run / "desktop", h.fixtures / "editable.rshb", h.version, mode, *steps]
    env = {k: v for k, v in os.environ.items() if k not in ("RETRY_AT", "RETRY_FAULT")}
    if fault:
        env.update(RETRY_AT=str(at), RETRY_FAULT=fault)
    with subprocess.Popen(args, cwd=root, env=env, bufsize=0, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
        try:
            client = Client(proc)
            assert client.read() == ["ready"]
            yield client
        finally:
            if proc.poll() is None:
                proc.kill()


def boundary(h):
    root = fresh(h, "boundary")
    commands = [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo", h.paste])]
    sweep = "sweep=both:2:60"
    rows, _ = h.execute(root, commands[:3] + [sweep, commands[0], commands[1]], tick=0)
    h.expect(rows, ["applied"] * 3 + ["swept", "expired request", "duplicate"])
    inspect(h, root, commands[:3], 1, 0, changed=True)
    rows, _ = h.execute(root, [commands[3], sweep, "sweep=both:2:0", "sweep=both:0:60"], tick=59)
    h.expect(rows, ["unchanged", "swept", "invalid sweep", "invalid sweep"])
    inspect(h, root, commands, 2, 59, changed=True, unchanged=commands[3:])
    rows, _ = h.execute(root, [sweep, *commands], tick=60)
    h.expect(rows, ["swept"] + ["expired request"] * 3 + ["duplicate unchanged"])
    inspect(h, root, commands, 3, 60, changed=True, unchanged=commands[3:])
    print("PASS count and exact age, invalid limits and unchanged paste", flush=True)


def shutdown(h, fault):
    root = fresh(h, f"close-{fault or 'normal'}")
    commands = [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo", "undo", h.paste])]
    steps = ["0:" + s for s in commands[:4]] + ["60:" + commands[4]]
    code = {"veto": 2, "before": 91, "after": 92, None: 0}[fault]
    with writer(h, root, steps, fault=fault, at=6) as client:
        for i in range(5):
            client.send((i + 1) % 2)
        result = client.close(code)
        if fault:
            assert f"fault {fault} 6" in result
            if fault == "veto":
                assert "invalid: SQLite store" in result
        else:
            assert [s["reason"] for s in client.sweeps] == ["close"]
    committed = fault in ("after", None)
    inspect(h, root, commands, 4 if committed else 0, 60, changed=True, full=True)
    rows, _ = h.execute(root, [commands[0], "sweep=both:128:60", *commands], tick=60)
    h.expect(rows, ["expired request" if committed else "duplicate", "swept"]
             + ["expired request"] * 4 + ["duplicate"], [(0, 0)] * 7)
    inspect(h, root, commands, 4, 60, changed=True)
    print("PASS close", fault, "commit state, replay and reopen", flush=True)
    return dict(fault=fault or "none", code=code, cleanup_committed=committed, writes=5)


def contention(h):
    root = fresh(h, "contention")
    commands = [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo"])]
    steps = ["0:" + commands[0], "60:timer", "60:" + commands[1], "60:" + commands[2]]
    with writer(h, root, steps, fault="hold", at=2) as client:
        client.send(1)
        client.send(1, "timer")
        proc = client.proc
        assert select([proc.stderr], [], [], 10)[0] and proc.stderr.readline() == b"fault hold 2\n"
        inspect(h, root, commands[:1], 0, 0, changed=True)
        rows, _ = h.execute(root, [commands[0]], tick=60)
        h.expect(rows, ["SQLite busy"])
        proc.stdin.write(b"+")  # Release the held commit before issuing undo.
        client.sweep(client.read())
        assert client.sweeps[0]["reason"] == "idle"
        client.send(0)
        client.send(1)
        client.close()
    inspect(h, root, commands, 1, 60, changed=True, full=True)
    print("PASS asynchronous idle cleanup, competing writer, live undo/redo and close", flush=True)


def uninterrupted(h):
    # Preload all credits so even a descheduled client cannot create idle gaps.
    root = fresh(h, "burst")
    commands = [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo", "undo"] * 33)]
    with writer(h, root, ["0:" + s for s in commands]) as client:
        client.proc.stdin.write(b"+" * len(commands))
        for i in range(len(commands)):
            if i == 128:
                client.sweep(client.read())
                assert client.sweeps[0]["reason"] == "limit"
            assert client.read()[:-1] == ["ack", "applied", str((i + 1) % 2), "1"]
        client.close()
        assert [(s["head"], s["retired"]) for s in client.sweeps] == [(128, 0), (132, 4)]
    inspect(h, root, commands, 4, 0)
    print("PASS bounded deferral in a continuous burst and partial close drain", flush=True)


def trial(h, name, mode, commands, *, clock=ticks, pauses=gaps, delay=.025):
    root = fresh(h, name)
    times = [t for t in clock for _ in range(32)]
    steps = [f"{t}:{cmd}" for t, cmd in zip(times, commands, strict=True)] + ["240:timer"]
    events = []
    with writer(h, root, steps, mode) as client:
        before = h.host()
        for head in range(1, len(commands) + 1):
            latency, service = client.send(head % 2)
            events.append(dict(trial=name, mode=mode, head=head, ack_ns=latency, write_ns=service))
            # All modes see the same real input gaps. Never wait for a cleanup
            # response here. Any unfinished work delays the next measured ack.
            if head in pauses:
                time.sleep(delay)
        timer, _ = client.send(0, "timer")
        close, wait = client.close()
        idle, pressure = h.load(before, h.host())
    sweeps = client.sweeps
    size = segments.get(mode)
    assert sweeps[-1]["tick"] == 240 and sweeps[-1]["head"] == 512
    last = retired = peak = 0
    for s in sweeps:
        s.update(trial=name, mode=mode)
        head, tick = s["head"], s["tick"]
        peak = max(peak, head - retired)
        assert last <= head <= len(commands)
        if tick != 240:
            assert tick == times[head - 1]
        target = max(head - 128, sum(t <= tick - 60 for t in times[:head]))
        if mode in ("whole192", "adaptive192"):
            assert head - retired <= 192
            forced = s["reason"] == "limit"
            if forced:
                assert head - retired == 192
            retired = min(retired + 64, target) if forced and mode == "adaptive192" else target
        elif size:
            assert head - retired <= 128 + size
            if s["reason"] == "limit":
                assert head - retired == 128 + size
            retired = min(retired + size, target)
        else:
            assert head - last <= (32 if mode == "inline" else 128)
            assert tick == 240 or head - last >= 32
            retired = target
        assert s["retired"] == retired, s
        last = head
    if mode == "inline":
        assert len(sweeps) == 17
    assert retired == 512
    inspect(h, root, commands, retired, 240)
    rows, _ = h.execute(root, commands, tick=240)
    h.expect(rows, ["expired request"] * 512, [(0, 0)] * 512)
    inspect(h, root, commands, retired, 240)
    info = dict(trial=name, mode=mode, idle_pct=idle, pressure_pct=pressure, wait_pct=wait,
                sweeps=len(sweeps), peak_receipts=peak, timer_ns=timer, close_ns=close,
                elapsed_ns=horizon(events, timer, close))
    return info, events, sweeps


def horizon(events, timer, close):
    # Sum client-observed intervals excluding deliberate input gaps.
    return sum(e["ack_ns"] for e in events) + timer + close


def measure(h, orders=None, *, profile="", clock=ticks, pauses=gaps, delay=.025):
    prefix = profile + "-" if profile else ""
    segmented = orders is not None
    if not segmented:
        orders = [("inline", "deferred"), ("deferred", "inline")] * 2
    trials, events, sweeps = [], [], []
    deadline = time.monotonic() + 300
    accepted = attempt = 0
    while accepted < len(orders):
        if time.monotonic() > deadline:
            raise RuntimeError("Host stayed busy, raw trials retained")
        start = h.host()
        time.sleep(1)
        idle, pressure = h.load(start, h.host())
        if idle < 60 or pressure > 10:
            print(f"Waiting for host idle={idle:.1f}% pressure={pressure:.1f}%", flush=True)
            time.sleep(2)
            continue
        attempt += 1
        commands = [request(h, i, a) for i, a in enumerate([h.paste, "undo", "redo", "undo"] * 128)]
        group = [trial(h, f"{prefix}{attempt}-{mode}", mode, commands,
                       clock=clock, pauses=pauses, delay=delay) for mode in orders[accepted]]
        ok = all(t["idle_pct"] >= 50 and t["pressure_pct"] <= 10 and t["wait_pct"] <= 5
                 for t, _, _ in group)
        # Compare the same foreground positions even if a policy moves
        # the stall elsewhere. Exclude deliberate gaps from this subset.
        limits = {info["mode"]: {s["head"] + 1 for s in passes
                                 if s["reason"] == "limit" and s["head"] not in pauses}
                  for info, _, passes in group}
        for info, samples, passes in group:
            if segmented:
                for e in samples:
                    e["after_limit"] = e["head"] in limits[info["mode"]]
                    e["after_control_limit"] = e["head"] in limits[orders[0][0]]
                    e["after_any_limit"] = any(e["head"] in heads for heads in limits.values())
                    if profile:
                        e["after_pause"] = e["head"] - 1 in pauses
            for row in [info, *samples, *passes]:
                row["accepted"] = ok
            trials.append(info)
            events.extend(samples)
            sweeps.extend(passes)
        h.save(prefix + "trials.csv", trials)
        h.save(prefix + "events.csv", events)
        h.save(prefix + "sweeps.csv", sweeps)
        print(f"{prefix}Group {attempt}, accepted={ok}", flush=True)
        accepted += int(ok)
    summary = []
    for mode in orders[0]:
        valid = [e for e in events if e["accepted"] and e["mode"] == mode]
        assert len(valid) == 512 * len(orders)
        metrics = [
            ("ack", [e["ack_ns"] for e in valid]),
            ("batch_end", [e["ack_ns"] for e in valid if e["head"] % 32 == 0]),
            ("next", [e["ack_ns"] for e in valid if e["head"] > 1 and e["head"] % 32 == 1]),
            ("sweep", [s["ns"] for s in sweeps if s["accepted"] and s["mode"] == mode]),
            ("timer_and_close", [t["timer_ns"] + t["close_ns"] for t in trials
                                 if t["accepted"] and t["mode"] == mode]),
        ]
        if segmented:
            for label in ("after_limit", "after_control_limit", "after_any_limit"):
                samples = [e["ack_ns"] for e in valid if e[label]]
                if samples:
                    metrics.append((label, samples))
        if profile and pauses:
            metrics.append(("after_pause", [e["ack_ns"] for e in valid if e["after_pause"]]))
        for kind, ns in metrics:
            values = sorted(n / 1e6 for n in ns)
            n = len(values)
            summary.append(dict(mode=mode, kind=kind, n=n, median_ms=statistics.median(values),
                                p95_ms=values[math.ceil(.95 * n) - 1], p99_ms=values[math.ceil(.99 * n) - 1],
                                max_ms=values[-1]))
            print("PASS", summary[-1], flush=True)
    h.save(prefix + "summary.csv", summary)


def exercise(h):
    boundary(h)
    contention(h)
    h.save("recovery.csv", [shutdown(h, f) for f in (None, "veto", "before", "after")])
    uninterrupted(h)
    measure(h)
