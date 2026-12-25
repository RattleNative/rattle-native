"""Drive a single software table producer over its frame protocol."""
import time


class Table:
    def __init__(self, proc, log):
        self.proc, self.log = proc, log
        self.frames = bytearray()
        self.read()

    def read(self):
        data = bytearray()
        for line in self.proc.stdout:
            if line == b"waiting\n" and not data:
                return False
            data.extend(line)
            if line == b"end\n":
                self.frames.extend(data)
                self.frame = data.decode()
                return True
        raise AssertionError(self.log.read_text())

    def send(self, *events):
        for event in events:
            self.proc.stdin.write((event + "\n").encode())
            self.proc.stdin.flush()
            if not self.read():
                assert event == "poll"
        return self.frame

    def copy(self):
        assert "paste-target" in self.frame
        self.proc.stdin.write(b"copy\n")
        self.proc.stdin.flush()
        tag, size = self.proc.stdout.readline().split()
        assert tag == b"clipboard"
        result = self.proc.stdout.read(int(size)).decode()
        assert self.proc.stdout.read(1) == b"\n" and self.read()
        return result

    def settle(self):
        assert "query-pending" in self.frame and "paste-target" not in self.frame
        while "query-pending" in self.send("poll"):
            time.sleep(.01)
        assert "Loading…" not in self.frame
        return self.frame

    def wait(self, marker):
        while marker not in self.log.read_text():
            assert self.proc.poll() is None, self.log.read_text()
            time.sleep(.01)

    def rows(self, width=4):
        body = self.frame.split("\nclip ")[1]
        values = [line.split(" normal ", 1)[1] for line in body.splitlines() if line.startswith("text-start ")]
        assert len(values) % width == 0
        return [tuple(values[i:i + width]) for i in range(0, len(values), width)]


def header(x, mode=""):
    return [f"press {x},135", f"release{mode} {x},135"]


def rule(x, value):
    return [*header(x, "-filter"), "edit commit " + value, "edit submit"]
