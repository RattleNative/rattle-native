"""Common controls for the private Wayland presentation benchmarks."""
from contextlib import contextmanager
import os
from pathlib import Path
import subprocess
import time


def verify_output(run):
    assert Path(os.environ["XDG_RUNTIME_DIR"]) == run == Path(os.environ["SWAYSOCK"]).parent
    assert os.environ["WAYLAND_DISPLAY"] == "wayland-1" and "WAYLAND_SOCKET" not in os.environ
    assert (run / "wayland-1").is_socket()


def send(*args):
    subprocess.run(args, check=True, timeout=5)


def type_keys(*args):
    send("wtype", "-s", "60", *args, "-s", "60")


@contextmanager
def devices(run):
    keyboard = subprocess.Popen(["wtype", "-s", "1200000"])
    pointer = subprocess.Popen([run / "click", "12", "12", "park"], stdin=subprocess.PIPE)
    try:
        yield
    finally:
        pointer.stdin.close()
        keyboard.terminate()
        keyboard.wait(timeout=5)
        pointer.wait(timeout=5)


def wait_for_page(log, proc, offset, marker, state="query state ", *, attempts=500, deadline=None):
    # Ignore feedback for any loading frame. Match the submitted frame
    # after the requested page was installed, even if feedback runs inline.
    for _ in range(attempts):
        with log.open("rb") as trace:
            trace.seek(offset)
            lines = trace.read().rpartition(b"\n")[0].decode().splitlines()
        matches = [i for i, line in enumerate(lines) if line.startswith(marker)]
        if matches and any(line.startswith(state) for line in lines[matches[-1]:]):
            applied = matches[-1]
            submission, = [line for line in lines[applied:] if line.startswith("submitted ")]
            _, frame, stamp = submission.split()
            feedback = [s for s in lines if s.startswith(f"presented {frame} ")]
            if feedback:
                return lines, int(stamp), int(feedback[0].split()[2])
        assert proc.poll() is None, log.read_text()
        if deadline is not None and time.monotonic_ns() >= deadline:
            raise TimeoutError("presentation deadline")
        time.sleep(.01)
    raise AssertionError(lines)
