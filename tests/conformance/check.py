"""Bundle semantic checks. Expectations come from the examples, never the emitted bundle."""
import json
import subprocess
import sys
from pathlib import Path

run = Path(sys.argv[1])


def save(name, data):
    (run / name).write_text(json.dumps(data, ensure_ascii=False, sort_keys=True, indent=2) + "\n")


def execute(runtime, bundle, args=()):
    return subprocess.run(
        [run / runtime, *map(str, args)], input=bundle, capture_output=True, timeout=10
    )


def trace(raw):
    lines = raw.decode().removesuffix("\n").split("\n")
    tag, count, title = lines[0].split("\t", 2)
    assert tag == "H"
    frames = []
    for line in lines[1:]:
        if line.startswith("S\t"):
            frames.append({"state": int(line[2:]), "nodes": [], "buttons": []})
            continue
        if line.startswith("D\t"):
            _, slot, key, done, text = line.split("\t", 4)
            frames[-1].setdefault("tasks", []).append([int(slot), int(key), int(done), text, []])
            continue
        if line.startswith("W\t"):
            frames[-1]["tasks"][-1][-1].append(line.split("\t", 3)[1:])
            continue
        if line.startswith("Y\t"):
            _, slot, prop, value = line.split("\t")
            frames[-1].setdefault("styles", {}).setdefault(slot, {})[prop] = value
            continue
        if line.startswith("F\t"):
            _, slot, key, label = line.split("\t", 3)
            frames[-1].setdefault("fields", {})[slot] = [key, label]
            continue
        if line.startswith("K\t"):
            _, key, name = line.split("\t")
            frames[-1].setdefault("names", {})[key] = name
            continue
        tag, slot, key, parent, kind, text = line.split("\t", 5)
        assert tag == "N" and kind in ("B", "T", "V", "C", "R", "I", "X", "U")
        frames[-1]["nodes"].append([int(slot), int(key), int(parent), kind, text])
        if kind == "B":
            frames[-1]["buttons"].append(int(slot))
    return {"count": int(count), "title": title, "frames": frames}


def expected_frame(name, state):
    if name == "board":
        work = [(1, 0, "R", ""), (2, 1, "C", ""), (3, 2, "T", "In progress")]
        done = [(8, 1, "C", ""), (9, 8, "T", "Completed")]
        card = [(4, 8 if state else 2, "C", ""), (5, 4, "T", "App icons"),
                (6, 4, "B", "Reopen" if state else "Finish")]
        if state:
            rows = work + [(7, 2, "T", "All clear")] + done + card + [(12, 0, "T", "All tasks complete")]
        else:
            rows = work + card + done + [(10, 8, "T", "No items"), (11, 0, "T", "1 task left")]
        return {"state": state, "buttons": [8 if state else 5],
                "names": {"1": "board", "2": "work", "4": "card", "5": "task",
                          "6": "toggle", "8": "done"},
                "nodes": [[i, *row] for i, row in enumerate(rows)]}
    if name == "styled":
        nodes = [("T", "Observations logged"), ("V", str(state)), ("B", "+  Log observation"),
                 ("B", "−  Undo"), ("B", "Reset")]
        text = {"color": "#3E6258", "size": "17"}
        button = {"color": "#13322D", "bg": "#D2E7DF", "weight": "bold", "size": "16", "radius": "10"}
        styles = {"0": text, "1": {"color": "#00675C", "size": "52", "weight": "bold"},
                  "2": dict(button, bg="#00675C", color="#FFFFFF"), "3": button,
                  "4": dict(button, bg="#FFFFFF", radius="18")}
        if state == 2:
            nodes.append(("T", "Session complete"))
            styles["5"] = text
        return {"state": state, "buttons": [2, 3, 4], "styles": styles,
                "names": {"3": "add", "4": "undo", "5": "reset"},
                "nodes": [[i, i + 1, 0, kind, text] for i, (kind, text) in enumerate(nodes)]}
    if name == "counter":
        nodes = [
            ("T", "Sketches finished"), ("V", str(state)), ("B", "+  Add sketch"),
            ("B", "−  Undo sketch"), ("B", "Reset"),
        ]
        if state == 8:
            nodes.append(("T", "Daily goal reached!"))
        buttons = [2, 3, 4]
    else:
        nodes = [
            ("B", "Back to one"), ("T", "茶杯  served"), ("B", "Pour"),
            ("V", str(state)), ("B", "Take back"),
        ]
        if state == 2:
            nodes.append(("T", "休息一下！"))
        buttons = [0, 2, 4]
    return {
        "state": state,
        "nodes": [[i, i + 1, 0, kind, text] for i, (kind, text) in enumerate(nodes)],
        "buttons": buttons,
    }


def exercise(name, title, transitions, prefix, expected_states):
    # Handwritten columns give one destination per source state for each slot.
    count = len(next(iter(transitions.values())))
    slots = list(prefix)
    states = [0]
    seen = set()

    def visit(slot):
        assert transitions[slot][states[-1]] is not None
        seen.add((states[-1], slot))
        states.append(transitions[slot][states[-1]])

    for slot in prefix:
        visit(slot)
    assert states == expected_states
    # A single continuous walk, including return paths, tests the mounted tree.
    for state in range(count):
        for slot in transitions:
            if transitions[slot][state] is None or (state, slot) in seen:
                continue
            while states[-1] != state:
                step = 2 if states[-1] < state else (4 if name == "alternate" else 3)
                slots.append(step)
                visit(step)
            slots.append(slot)
            visit(slot)
    assert len(seen) == sum(n is not None for column in transitions.values() for n in column)
    expected = {"title": title, "count": count,
                "frames": [expected_frame(name, n) for n in states]}
    save(f"{name}.slots.json", slots)
    save(f"{name}.expected.json", expected)
    bundle = (run / f"{name}.rshb").read_bytes()
    actual = {}
    for runtime in ("reference", "replay"):
        result = execute(runtime, bundle, slots)
        assert result.returncode == 0, (name, runtime, result.stderr)
        actual[runtime] = trace(result.stdout)
        save(f"{name}.{runtime}.json", actual[runtime])
    for runtime, data in actual.items():
        assert (data["title"], data["count"]) == (title, count), (name, runtime, "header")
        assert len(data["frames"]) == len(states), (name, runtime, "trace length")
    for i, wanted in enumerate(expected["frames"]):
        for runtime, data in actual.items():
            got = data["frames"][i]
            if got != wanted:
                failure = {"fixture": name, "runtime": runtime, "step": i,
                           "slots": slots[:i], "expected": wanted, "actual": got}
                save("first-mismatch.json", failure)
                raise AssertionError(failure)
    print(f"{name}: {count} states, {len(seen)} edges, {len(slots)} clicks, "
          f"{len(states)} frames agree across Rust, Rattle and expectations")


exercise("counter", "Studio tally", {
    2: [1, 2, 3, 4, 5, 6, 7, 8, 8],
    3: [0, 0, 1, 2, 3, 4, 5, 6, 7],
    4: [0] * 9,
}, [3] + [2] * 9 + [3, 4], [0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 7, 0])
exercise("alternate", "茶室 • Tea flights", {
    0: [1, 1, 1, 1], 2: [1, 2, 3, 3], 4: [0, 0, 1, 2],
}, [4, 2, 2, 2, 2, 4, 0], [0, 0, 1, 2, 3, 3, 2, 1])

exercise("styled", "Field notes", {2: [1, 2, 2], 3: [0, 0, 1], 4: [0, 0, 0]},
         [2, 2, 3, 4], [0, 1, 2, 1, 0])
exercise("board", "Design board", {5: [1, None], 8: [None, 0]}, [5, 8, 5, 8], [0, 1, 0, 1, 0])

# A key need not equal slot + 1. The pool and event order need not match the view.
sparse = (b"RSH2 2 Sparse\nN T done\nN B go\nS 90:0:1\nS 90:0:1 7:0:0\n"
          b"E 1 0 0 .\nE 0 0 1 . P7:0:0\n")
go = [0, 90, 0, "B", "go"]
start = {"state": 0, "nodes": [go], "buttons": [0]}
end = {"state": 1, "nodes": [go, [1, 7, 0, "T", "done"]], "buttons": [0]}
for runtime in ("reference", "replay"):
    result = execute(runtime, sparse, [0, 0])
    assert result.returncode == 0, result.stderr
    assert trace(result.stdout) == {"count": 2, "title": "Sparse", "frames": [start, end, start]}
print("sparse keys, reversed edge order, suffix addition and removal agree")

# Both inputs must reflect each committed value, even after clearing a shared signal.
for name, actions in [
    ("mirror", ["word=中文", "word=Été 🇹🇼", "word=" + "字" * 170 + "ab", 3]),
    ("form", ["book=本棚", 1, "book=가을", 11, 1]),
]:
    bundle = (run / f"{name}.rshb").read_bytes()
    outputs = []
    for runtime in ("reference", "replay"):
        result = execute(runtime, bundle, actions)
        assert result.returncode == 0, result.stderr
        data = trace(result.stdout)
        outputs.append(data)
        save(f"{name}.{runtime}.json", data)
    assert outputs[0] == outputs[1]
    assert len(data["frames"]) == len(actions) + 1
    text, flag = "", 0
    for frame, action in zip(data["frames"], [None, *actions]):
        if isinstance(action, str):
            text = action.split("=", 1)[1]
        elif action == 1:
            flag ^= 1
        elif action is not None:
            text = ""
        nodes = frame["nodes"]
        second = 1 if name == "mirror" else 10
        assert nodes[0][-2:] == nodes[second][-2:] == ["I", text]
        if name == "mirror":
            assert nodes[2][-1] == "Result • " + text
        else:
            assert nodes[1][-2:] == ["X", str(flag)]
            assert nodes[2][-1] == "Title • " + text
            assert nodes[3][-1] == f"Completed • {flag}"
    print(f"{name}: {len(actions)+1} frames, bindings and actions agree")

mirror = (run / "mirror.rshb").read_bytes()
for runtime in ("reference", "replay"):
    initial = execute(runtime, mirror, ["word=保留"])
    for bad in ("word=" + "字" * 171, "word=bad\nline", "unknown=oops"):
        result = execute(runtime, mirror, ["word=保留", bad])
        assert result.returncode > 0 and result.stdout == initial.stdout, (runtime, bad)

# Explicit visible IDs after each action. Moving filtered rows swaps their
# source positions, leaving hidden records in place. Equal labels do not share IDs.
tasks = (run / "tasks.rshb").read_bytes()
queue = (run / "queue.rshb").read_bytes()


def list_frames(name, bundle, steps):
    actions = [action for action, _ in steps]
    save(f"{name}.actions.json", actions)
    outputs = []
    for runtime in ("reference", "replay"):
        result = execute(runtime, bundle, actions)
        assert result.returncode == 0, (runtime, result.stderr)
        data = trace(result.stdout)
        save(f"{name}.{runtime}.json", data)
        outputs.append(data)
    assert outputs[0] == outputs[1], name
    frames = data["frames"]
    assert len(frames) == len(steps) + 1
    for frame, (_, ids) in zip(frames, [(None, []), *steps], strict=True):
        assert [row[1] for row in frame.get("tasks", [])] == ids, frame
    print(f"{name}: {len(frames)} frames, visible IDs, text, cells and actions agree")
    return frames


frames = list_frames("tasks", tasks, [
    ("draft=  Été  ", []), (2, [1]), ("draft=中文", [1]), (2, [1, 2]),
    ("draft=Été", [1, 2]), (2, [1, 2, 3]), ("query= ÉTÉ ", [1, 3]),
    ("7:1:up", [1, 3]), ("7:1:down", [3, 1]), ("7:3:toggle", [3, 1]),
    ("query=文", [2]), ("query=missing", []), (5, [3, 2, 1]),
    ("7:1:remove", [3, 2]), ("7:3:remove", [2]), ("draft={item.id}", [2]),
    (2, [2, 4]), ("7:4:up", [4, 2]),
])
assert frames[2]["nodes"][1][-1] == ""
assert frames[10]["tasks"][0][:4] == [7, 3, 1, "Été"]
assert frames[10]["tasks"][0][4][0] == ["X", "toggle", "#3  Été"]
assert frames[12]["nodes"][6][-1] == "2 open   •   1 completed"
assert frames[-1]["tasks"][0][4][0][-1] == "#4  {item.id}"
assert frames[-1]["nodes"][6][-1] == "2 open   •   0 completed"
frames = list_frames("queue", queue, [
    ("title=One", []), (2, [1]), ("title=二", [1]), (2, [1, 2]),
    ("3:2:up", [2, 1]), ("3:2:remove", [1]),
])
assert frames[5]["tasks"][0][4][:2] == [["T", "", "二"], ["T", "", "Book #2"]]
assert frames[2] == frames[6]

# Probe the actual default capacity with a nonempty draft and no matches.
capacity = ["query=absent"] + ["draft=row", 2] * 128 + ["draft=keep"]
for runtime in ("reference", "replay"):
    for bundle, prefix, rejected in [
        (tasks, ["draft=  "], 2), (tasks, capacity, 2),
        (tasks, ["draft=x", 2, "query=z"], "7:1:remove"),
        (tasks, ["draft=x", 2, "7:1:remove", "draft=x", 2], "7:1:toggle"),
        (queue, ["title=x", 2], "3:1:toggle"), (tasks, [], "1:1:up"),
    ]:
        before = execute(runtime, bundle, prefix)
        after = execute(runtime, bundle, [*prefix, rejected])
        assert before.returncode == 0 and after.returncode > 0 and after.stdout == before.stdout, (runtime, rejected)
    recovered = execute(runtime, tasks, [*capacity, 5, "7:128:remove", 2])
    assert recovered.returncode == 0
    final = trace(recovered.stdout)["frames"][-1]
    assert len(final["tasks"]) == 128 and final["tasks"][-1][:4] == [7, 129, 0, "keep"]
print("Both runtimes rejected six invalid list operations and honored the 128-row limit")

counter = (run / "counter.rshb").read_bytes()


def change(before, after):
    assert before in counter, before
    return counter.replace(before, after, 1)


last = b"E 8 4 0 . P2:0:1 . . .\n"
invalid = {
    "node index": change(b"S 1:0:0", b"S 1:0:14"),
    "integer overflow": change(b"S 1:0:0", b"S 1:0:4294967296"),
    "zero states": change(b"RSH2 9 ", b"RSH2 0 "),
    "too many states": change(b"RSH2 9 ", b"RSH2 129 "),
    "zero key": change(b"S 1:0:0", b"S 0:0:0"),
    "missing snapshot": change(b"RSH2 9 ", b"RSH2 10 "),
    "missing target": change(b"E 0 2 1", b"E 0 2 9"),
    "bad slot": change(b"E 0 2 1", b"E 0 9 1"),
    "non-button": change(b"E 0 2 1", b"E 0 1 1"),
    "mixed key types": change(b"S 1:0:0 2:0:1", b"S 2:0:0 1:0:1"),
    "duplicate key": change(b"S 1:0:0", b"S 2:0:0"),
    "wrong value": change(b"2:0:1 ", b"2:0:2 "),
    "missing edge": change(last, b""),
    "duplicate edge": counter + last,
    "bad last patch": change(last, b"E 8 4 0 . P2:0:2 . . .\n"),
    "keep beyond end": change(b"P6:0:13", b"."),
    "redundant put": change(b"E 0 2 1 .", b"E 0 2 1 P1:0:0"),
    "unknown op": change(b"P2:0:2", b"X2:0:2"),
    "patch index": change(b"P2:0:2", b"P2:0:14"),
    "oversized view": b"RSH2 1 limit\nN T t\nS " + b" ".join(
        f"{i}:0:0".encode() for i in range(1, 66)) + b"\n",
    "oversized pool": b"RSH2 1 limit\n" + b"N T t\n" * 65 + b"S 1:0:0\n",
    "oversized patch": change(last, b"E 8 4 0" + b" ." * 65 + b"\n"),
    "oversized label": change(b"Add sketch", b"x" * 513),
    "oversized title": change(b"Studio tally", b"x" * 513),
    "oversized bundle": counter + b"x" * (4 * 1024 * 1024 + 1 - len(counter)),
    "invalid UTF-8": change(b"Studio", b"\xff"),
}
board = (run / "board.rshb").read_bytes()
for label, old, new in [
    ("missing move source", b"M4:8", b"M99:8"),
    ("wrong move parent", b"M4:8", b"M4:2"),
    ("put instead of move", b"M4:8", b"P4:8:1"),
    ("redundant move", b"E 0 5 1 .", b"E 0 5 1 M1:0"),
    ("closed parent", b"10:8:7", b"10:2:7"),
    ("leaf parent", b"4:2:1", b"4:3:1"),
    ("duplicate name", b"K 4 card", b"K 4 board"),
    ("unknown named key", b"K 4 card", b"K 77 card"),
]:
    assert old in board
    invalid[label] = board.replace(old, new, 1)
styled = (run / "styled.rshb").read_bytes()
for label, old, new in [
    ("malformed color", b"#00675C", b"#00FFGG"),
    ("unbound style", b"Y @add", b"Y @missing"),
    ("duplicate selector", b"Y @reset", b"Y @add"),
    ("duplicate property", b"size=16", b"size=16 size=15"),
    ("oversized radius", b"radius=10", b"radius=257"),
    ("style after keys", b"K 4 undo", b"K 4 undo\nY row gap=6"),
]:
    assert old in styled
    invalid[label] = styled.replace(old, new, 1)
for label, old, new in [
    ("bad input binding", b"N I word", b"N I missing"),
    ("duplicate signal", b'Q word ""', b'Q word ""\nQ word ""'),
    ("unbound template", b"{word}", b"{unknown}"),
    ("unknown clear", b"clear word", b"clear missing"),
    ("wrong signal type", b'Q word ""', b"G word 1"),
    ("missing clear", b"A 0 3 clear word\n", b""),
]:
    assert old in mirror
    invalid[label] = mirror.replace(old, new, 1)
for label, old, new in [
    ("duplicate list", b"J tasks", b"J tasks\nJ tasks"),
    ("unknown list", b"U tasks", b"U missing"),
    ("invalid filter", b"U tasks query", b"U tasks tasks"),
    ("bad draft", b"push tasks draft", b"push tasks tasks"),
    ("bad list count", b"{tasks.open}", b"{tasks.unknown}"),
    ("unknown row field", b"{item.id}", b"{item.name}"),
    ("bad list action", b"W B up", b"W B rename"),
    ("unbalanced row", b"W E\n", b""),
]:
    assert old in tasks
    invalid[label] = tasks.replace(old, new, 1)
unsupported = {
    "persistent list": (tasks.replace(b"J tasks\n", b"J tasks\nP tasks demo\n"), b"record"),
    "version": (b"RSH3 1 Newer\nN T Hi\nS 1:0:0\n", b"version"),
    "unsupported style": (styled.replace(b"Y button ", b"Y button hover=#112233 "), b"style property"),
    "unsupported named style": (styled.replace(b"Y @add ", b"Y @add width=160 "), b"style property"),
    "legacy": (b"RSH1 1 Old\nN T Hi\nS 0\n", b"version"),
}
for label, bundle in invalid.items():
    for runtime in ("reference", "replay"):
        result = execute(runtime, bundle)
        assert result.returncode > 0 and not result.stdout, (label, runtime, result)
        if runtime == "replay":
            assert result.returncode == 2 and result.stderr.startswith(b"invalid:"), (label, result)
    print(f"rejected before first frame: {label}")
for label, (bundle, reason) in unsupported.items():
    assert execute("reference", bundle, ["--load-only"]).returncode == 0, label
    result = execute("replay", bundle)
    assert result.returncode == 2 and not result.stdout, label
    assert result.stderr.strip() == b"unsupported: " + reason, (label, result)
    print(f"Rust accepted, Rattle explicitly declined: {label}")
for runtime in ("reference", "replay"):
    initial = execute(runtime, counter)
    for slot in (0, 99):
        result = execute(runtime, counter, [slot])
        assert result.returncode > 0 and result.stdout == initial.stdout, (runtime, slot)
print(f"PASS: {len(invalid)} invalid bundles, {len(unsupported)} unsupported bundles, 2 invalid clicks")
