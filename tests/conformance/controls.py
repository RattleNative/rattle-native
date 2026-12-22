"""Exercise the native SDL text path with a private Wayland input method."""
import os
import subprocess
import time


def exercise(fixtures, run, name, full, wait_for, capture):
    dest = run / name / ("full" if full else "partial")
    dest.mkdir(parents=True)
    log = dest / "events.log"
    shots = []
    path = fixtures / ("mirror.rshb" if name == "editing" else f"{name}.rshb")
    bundle = path.read_bytes()
    actions = []

    def step(cmd, message, action=None):
        count = log.read_text().splitlines().count(message)
        if isinstance(cmd, str):
            ime.stdin.write(cmd + "\n")
            ime.stdin.flush()
        else:
            subprocess.run(cmd, check=True, timeout=5)
        wait_for(app, log, message, count + 1)
        shots.append(capture(dest / f"{len(shots)}.png"))
        if action is not None:
            actions.append(str(action))
        # Preedit, cancellation and cursor moves must never leak into bindings.
        expected = subprocess.check_output([fixtures / "reference", *actions], input=bundle)
        actual = b"\n".join(line for line in log.read_bytes().split(b"\n")
                            if line.startswith((b"S\t", b"F\t", b"N\t", b"K\t", b"D\t", b"W\t"))) + b"\n"
        assert actual.rsplit(b"S\t", 1)[1] == expected.rsplit(b"S\t", 1)[1], (name, cmd, actions)

    def key(symbol, message, action=None):
        step(["wtype", "-s", "80", "-k", symbol, "-s", "70"], message, action)

    ime = subprocess.Popen([run / "ime", run], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        assert ime.stdout.readline() == "ready\n"
        with path.open("rb") as source, log.open("wb") as output:
            app = subprocess.Popen([run / "desktop", "--trace-fields"] + (["--full"] if full else []),
                                   stdin=source, stdout=output, stderr=subprocess.STDOUT)
            try:
                wait_for(app, log, "ready")
                time.sleep(.25)
                if name in ("tasks", "queue"):
                    key("Tab", "focus 2")
                    lists(run, step, key, name, shots, log, full, app, wait_for)
                else:
                    key("Tab", "focus 1")
                if name == "editing":
                    editing(run, step, key, shots)
                elif name == "mirror":
                    step("pni", "preedit 2")
                    assert shots[0] != shots[1]
                    step("p", "preedit 0")
                    assert shots[0] == shots[2]
                    step("pni", "preedit 2")
                    step("c你", "edited 0 3", "word=你")
                    step("ce\u0301", "edited 0 6", "word=你e\u0301")
                    key("BackSpace", "edited 0 3", "word=你")
                    key("Home", "focus 1")
                    step("c好", "edited 0 6", "word=好你")
                    key("Left", "focus 1")
                    key("Delete", "edited 0 3", "word=你")
                    key("Tab", "focus 2")
                    step("c" + "a" * 509, "edited 1 512", "word=你" + "a" * 509)
                    step("c字", "rejected text")
                    assert shots[-1] == shots[-2]
                    step([run / "click", "300", "246"], "click 3", 3)
                elif name == "form":
                    step("c本棚", "edited 0 6", "book=本棚")
                    key("Tab", "focus 2")
                    key("space", "click 1", 1)
                    key("Tab", "focus 11")
                    assert "scroll 142" in log.read_text().splitlines()
                    step("c字", "edited 10 9", "book=本棚字")
                    key("Page_Up", "scroll 0")
                    step([run / "click", "300", "210", "120"], "scroll 206")
                    step([run / "click", "300", "375"], "click 11", 11)
                    key("Page_Up", "scroll 0")
                    step([run / "click", "300", "156"], "click 1", 1)
                subprocess.run(["swaymsg", "-q", f"[pid={app.pid}] kill"], check=True)
                assert app.wait(timeout=5) == 0
            finally:
                if app.poll() is None:
                    app.terminate()
                    app.wait(timeout=5)
    finally:
        ime.stdin.close()
        ime.wait(timeout=5)
    return shots


def editing(run, step, key, shots):
    # The clipboard clients must never inherit a desktop socket.
    if (os.environ.get("XDG_RUNTIME_DIR") != str(run)
            or os.environ.get("WAYLAND_DISPLAY") != "wayland-1"
            or "WAYLAND_SOCKET" in os.environ or not (run / "wayland-1").is_socket()):
        raise RuntimeError("Editing tests require the private Wayland seat")

    def chord(modifier, symbol, selection, value=None):
        step(["wtype", "-s", "80", "-M", modifier, "-k", symbol, "-m", modifier, "-s", "70"],
             "selection " + selection, None if value is None else "word=" + value)

    def read_clipboard():
        result = subprocess.run(["wl-paste", "--no-newline"], capture_output=True, timeout=3)
        return result.stdout.decode() if result.returncode == 0 else None

    def paste(text, message, value=None):
        # Keep the owner alive until SDL has requested and received the payload.
        owner = subprocess.Popen(["wl-copy", "--foreground", "--type", "text/plain;charset=utf-8", text])
        try:
            for _ in range(50):
                time.sleep(.02)
                if owner.poll() is not None:
                    raise RuntimeError("Clipboard owner exited early")
                if read_clipboard() == text:
                    break
            else:
                raise AssertionError("Timed out waiting for clipboard")
            step(["wtype", "-s", "80", "-M", "ctrl", "-k", "v", "-m", "ctrl", "-s", "70"],
                 message, None if value is None else "word=" + value)
        finally:
            owner.terminate()
            owner.wait(timeout=3)

    word = "你e\u0301好"
    step("c" + word, "selection 9 9", "word=" + word)
    chord("Shift", "Left", "9 6")
    chord("Shift", "Left", "9 3")
    assert bytes.fromhex("c8d7ff") in shots[-1]
    chord("ctrl", "c", "9 3")
    assert read_clipboard() == word[1:]
    key("Left", "selection 3 3")
    chord("Shift", "End", "3 9")
    chord("ctrl", "x", "3 3", "你")
    assert read_clipboard() == word[1:]
    chord("ctrl", "v", "9 9", word)
    assert shots[-1] == shots[1]
    step([run / "click", "75", "104"], "selection 3 3")
    chord("Shift", "Right", "3 6")
    step("pni", "preedit 2")
    chord("ctrl", "x", "3 6")
    assert read_clipboard() == word[1:]
    step("p", "preedit 0")
    assert shots[-1] == shots[-4]
    step("c愛", "selection 6 6", "word=你愛好")
    step([run / "click", "92", "104", "58", "104"], "selection 6 0")
    chord("ctrl", "c", "6 0")
    assert read_clipboard() == "你愛"
    key("Delete", "selection 0 0", "word=好")
    chord("ctrl", "a", "0 3")
    subprocess.run(["wl-copy", "--clear"], check=True, timeout=3)
    step(["wtype", "-s", "80", "-M", "ctrl", "-k", "v", "-m", "ctrl", "-s", "70"], "rejected paste")
    paste("a\nb", "rejected text")
    paste("X" * 513, "rejected paste")
    assert shots[-4] == shots[-3] == shots[-2] == shots[-1]
    paste("本棚", "selection 6 6", "本棚")
    chord("Shift", "Home", "6 0")
    key("BackSpace", "selection 0 0", "word=")
    assert shots[-1] == shots[0]

    # At the rightmost scroll position the caret is at x=538. Clicking one
    # full-width glyph to its left must hit the visible text, not the prefix.
    long_word = "a" * 509 + "字"
    paste(long_word, "selection 512 512", long_word)
    step([run / "click", "521", "104"], "selection 509 509")
    chord("Shift", "End", "509 512")
    paste("abcd", "rejected text")
    assert shots[-1] == shots[-2]
    paste("文", "selection 512 512", long_word[:-1] + "文")
    key("Home", "selection 0 0")
    chord("Shift", "End", "0 512")
    key("Right", "selection 512 512")
    assert shots[-1] == shots[-4]
    step([run / "click", "55", "156"], "selection 0 0")
    chord("ctrl", "x", "0 0")
    assert shots[-1] == shots[-2]


def lists(run, step, key, name, shots, log, full, app, wait_for):
    def click(x, y, message, action=None):
        step([run / "click", str(x), str(y)], message, action)

    def add(value, first=False):
        if not first:
            click(65, 104, "focus 2")
        signal = "draft" if name == "tasks" else "title"
        step("c" + value, f"edited 1 {len(value.encode())}", f"{signal}={value}")
        click(400, 104, "click 2", 2)

    click(400, 104, "rejected invalid: empty task")
    assert shots[0] == shots[1]
    if name == "queue":
        add("朝", True)
        add("Night")
        click(330, 224, "row 3 2 2", "3:2:up")
        click(510, 160, "row 3 2 4", "3:2:remove")
        assert shots[3] == shots[-1]
        return

    add("Map", True)
    add("日記")
    add("MAP notes")
    click(80, 156, "focus 5")
    step("pma", "preedit 2")
    step("cma", "edited 4 2", "query=ma")
    key("Tab", "focus 6")
    key("Tab", "cell 1 0")
    key("Tab", "cell 1 1")
    key("Tab", "cell 1 2")
    key("Return", "row 7 1 2", "7:1:down")
    # A second activation targets the same ID at its new filtered boundary.
    key("Return", "row 7 1 2", "7:1:down")
    assert shots[-1] == shots[-2]
    click(120, 248, "row 7 3 0", "7:3:toggle")
    before = len(log.read_text())
    click(120, 248, "row 7 3 0", "7:3:toggle")
    updates = [line for line in log.read_text()[before:].splitlines() if line.startswith("present ")]
    assert updates == (["present 0 0 600 420"] if full else
                       ["present 44 186 512 32", "present 44 226 233 44"]), updates
    click(510, 300, "row 7 1 3", "7:1:remove")
    click(400, 156, "click 5", 5)
    add("Map")
    click(115, 352, "row 7 4 0", "7:4:toggle")
    click(80, 156, "focus 5")
    # Delete is pressed on ID 3. A commit moves ID 2 into that rectangle.
    pointer = subprocess.Popen([run / "click", "510", "248", "hold"], stdin=subprocess.PIPE)
    try:
        wait_for(app, log, "pressed 3 3")
        step("c記", "edited 4 3", "query=記")
    finally:
        pointer.stdin.close()
        pointer.wait(timeout=5)
    wait_for(app, log, "ignored")
    step("cx", "edited 4 4", "query=記x")
    click(400, 156, "click 5", 5)
    assert shots[-1] == shots[-5]
    # Force a scrollbar. Reverse tab from the first control reveals the last
    # row and rechecks its ID after scrolling and removing it.
    add("Fourth")
    click(65, 104, "focus 2")
    step(["wtype", "-s", "80", "-M", "Shift", "-k", "Tab", "-m", "Shift", "-s", "70"], "cell 5 3")
    assert "scroll 18" in log.read_text().splitlines()
    key("Return", "row 7 5 3", "7:5:remove")
    assert shots[-1] == shots[-7]
