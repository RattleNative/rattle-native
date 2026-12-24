import assert from "node:assert/strict";
import { test, after } from "node:test";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { createTranslator, translate } from "./frontend.mjs";
import { designSystem, utilities } from "./tailwind.mjs";

const temp = mkdtempSync("out/tsx-test-");
after(() => rmSync(temp, { recursive: true, force: true }));

function bundle(source) {
  const result = spawnSync("bazel-bin/compiler/rtnc", [], { input: source });
  assert.equal(result.status, 0, result.stderr.toString());
  return result.stdout;
}

test("rtnc and the legacy rshc path have identical output and diagnostics", () => {
  const compile = (name, input) => spawnSync("bazel-bin/compiler/" + name, [], { input });
  for (const [input, status] of [
    [readFileSync("examples/counter.rsh"), 0],
    ["states 0", 2],
    [Buffer.from([0xff]), 2],
    [Buffer.alloc(65537, 32), 2],
  ]) {
    const current = compile("rtnc", input);
    const legacy = compile("rshc", input);
    assert.equal(current.status, status);
    assert.equal(legacy.status, status);
    assert.deepEqual(legacy.stdout, current.stdout);
    assert.deepEqual(legacy.stderr, current.stderr);
    if (status === 0) assert.match(current.stdout.toString(), /^RSH2 9 Studio tally\n/);
    else {
      assert.equal(current.stdout.length, 0);
      assert.ok(current.stderr.length > 0);
    }
  }
});

function inspect(bytes, ...actions) {
  const file = join(temp, "example.rshb");
  writeFileSync(file, bytes);
  const result = spawnSync("target/headless/debug/rsh", ["inspect", file, ...actions], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout;
}

test("all launchers share TSX output and prefer RTN_TS_ENGINE when set", () => {
  function transpile(command, settings) {
    const env = { ...process.env };
    delete env.RTN_TS_ENGINE;
    delete env.RSH_TS_ENGINE;
    return spawnSync(resolve(command), ["transpile", "examples/ui.tsx"], {
      cwd: temp, env: { ...env, ...settings }, encoding: "utf8",
    });
  }
  const original = transpile("rattle-native", {});
  assert.equal(original.status, 0, original.stderr);
  assert.ok(original.stdout.length > 0);
  for (const [command, settings] of [
    ["rtn", { RTN_TS_ENGINE: "tsrs", RSH_TS_ENGINE: "bad" }],
    ["rsh", { RSH_TS_ENGINE: "tsgo" }],
  ]) {
    const result = transpile(command, settings);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, original.stdout);
  }
  const invalid = transpile("rtn", { RTN_TS_ENGINE: "", RSH_TS_ENGINE: "tsgo" });
  assert.equal(invalid.status, 2);
  assert.match(invalid.stderr, /RTN_TS_ENGINE must be/);
  const legacy = transpile("rtn", { RSH_TS_ENGINE: "bad" });
  assert.equal(legacy.status, 2);
  assert.match(legacy.stderr, /RSH_TS_ENGINE must be/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " compiles scoped and legacy imports to the same SQLite table bundle", async () => {
    const source = readFileSync("examples/paged.tsx", "utf8");
    const expected = bundle((await translate("examples/paged.tsx", engine)).source);
    const file = join(temp, "imports-" + engine + ".tsx");
    for (const core of ["@rattlenative/core", "rsh"]) {
      for (const ui of ["@rattlenative/ui", "rsh/ui"]) {
        writeFileSync(file, source.replace("@rattlenative/core", core).replace("@rattlenative/ui", ui));
        assert.deepEqual(bundle((await translate(file, engine)).source), expected);
      }
    }
  });

  for (const name of ["score-theme", "mirror", "focus", "todo", "queue", "board", "flow"]) {
    test(engine + " produces identical bundle to handwritten " + name, async () => {
      const { source } = await translate("examples/" + name + ".tsx", engine);
      const bytes = bundle(source);
      assert.deepEqual(bytes, bundle(readFileSync("examples/" + name + ".rsh")));
      if (name === "board") {
        const result = inspect(bytes, "@toggle", "@toggle");
        assert.match(result, /state 1.*@done Column.*@card Column.*All tasks complete.*state 0.*1 task left/s);
      }
      if (name === "flow") {
        const result = inspect(bytes, "1", "2", "1");
        assert.match(result, /state 1.*Cotton • 300 gsm.*state 2.*Recycled • 200 gsm.*state 0.*Choose/s);
      }
      if (name === "queue") {
        const last = inspect(bytes, "@title=First", "@add", "@title=Second", "@add", "@books:up:2")
          .split("state 0").at(-1);
        assert.match(last, /Text\("Second"\).*Book #2.*Text\("First"\).*Book #1/s);
      }
      if (name === "mirror") assert.match(inspect(bytes, "@first=台灣 🦀", "@clear"), /Result • 台灣 🦀/);
      if (name === "focus") assert.match(inspect(bytes, "@log", "@log", "@log"), /effect hours = 1/);
      if (name === "score-theme")
        assert.match(inspect(bytes, "@home.actions.add", "@away.actions.add"), /Total points  •  2/);
    });
  }
  test(engine + " rejects a wrong call signature with TSX location", async () => {
    const file = join(temp, "bad-type.tsx");
    writeFileSync(
      file,
      readFileSync("examples/focus.tsx", "utf8").replace("sessions.add(1)", 'sessions.add("1")'),
    );
    await assert.rejects(translate(file, engine), /bad-type\.tsx\(\d+,\d+\).*TS2345/);
  });
}

test("filtered list actions target stable IDs even with duplicate labels", async () => {
  const bytes = bundle((await translate("examples/todo.tsx")).source);
  const states = inspect(
    bytes,
    "@draft=Alpha", "@add", "@draft=Beta", "@add", "@draft=Alpha", "@add",
    "@search=ALP", "@tasks:up:3", "@tasks:toggle:3", "@clear", "@tasks:remove:2",
  ).split("state 0");
  assert.doesNotMatch(states.at(-3), /Beta/);
  assert.match(states.at(-3), /#3 \[x\] "Alpha".*#1 \[ \] "Alpha"/s);
  assert.match(states.at(-2), /#3 .*#2 .*#1 /s);
  assert.match(states.at(-1), /1 open   •   1 completed/);
  assert.doesNotMatch(states.at(-1), /Beta/);
});

test("styled list props, actions and persistence survive reopening the bundle", async () => {
  const a = await translate("examples/checklist.tsx", "tsgo");
  const b = await translate("examples/checklist.tsx", "tsrs");
  assert.equal(a.source, b.source);
  assert.match(a.source, /persist tasks release-checklist/);
  assert.match(a.source, /style @tasks.rows gap=8/);
  assert.match(a.source, /style @entry.add bg=#FFB900/);
  const bytes = bundle(a.source);
  const storage = ["--data-dir", join(temp, "saved")];
  inspect(bytes, ...storage, "@entry.draft=Ship CLI", "@entry.add", "@tasks.rows:toggle:1");
  const reopened = inspect(bytes, ...storage, "@search=missing").split("state 0");
  assert.match(reopened.at(-2), /#1 \[x\] "Ship CLI"/);
  assert.doesNotMatch(reopened.at(-1), /Ship CLI/);
  assert.match(reopened.at(-1), /0 open   •   1 completed/);
});

test("nested list components keep independent styles and actions", async () => {
  const file = join(temp, "two-lists.tsx");
  writeFileSync(file, `
    import { App, Button, Checkbox, Column, List, signal, type Action, type ListSignal } from "rsh";
    const first = signal([]);
    const second = signal([]);
    const left = signal("Left");
    const right = signal("Right");
    function Rows({ items }: { items: ListSignal }) {
      return <List items={items} className="gap-2">{row => <Checkbox>{row.text}</Checkbox>}</List>;
    }
    function Group({ items, add }: { items: ListSignal; add: Action }) {
      return (
        <Column>
          <Button key="add" onClick={add}>Add</Button>
          <Rows key="rows" items={items} />
        </Column>
      );
    }
    export default (
      <App title="Two lists">
        <Group key="one" items={first} add={() => first.push(left)} className="gap-3" />
        <Group key="two" items={second} add={() => second.push(right)} className="gap-4" />
      </App>
    );
  `);
  const { source } = await translate(file);
  assert.match(source, /style @one gap=12/);
  assert.match(source, /style @two gap=16/);
  assert.match(source, /style @one.rows gap=8/);
  assert.match(source, /style @two.rows gap=8/);
  const last = inspect(bundle(source), "@one.add", "@two.add", "@two.rows:toggle:2")
    .split("state 0").at(-1);
  assert.match(last, /@one.rows List .*#1 \[ \] "Left".*@two.rows List .*#2 \[x\] "Right"/s);
});

test("ScrollArea uses the existing paged table viewport and keeps its action key", async () => {
  const expected = bundle((await translate("tests/conformance/editable.tsx", "tsrs")).source);
  const file = join(temp, "book-grid.tsx");
  const app = readFileSync("examples/book-grid.tsx", "utf8");
  for (const engine of ["tsgo", "tsrs"]) {
    assert.deepEqual(bundle((await translate("examples/book-grid.tsx", engine)).source), expected);
    for (const [before, after, why] of [
      [' paging="sqlite"', "", /SQLite paged DataTable/],
      ['"flex-1"', '"h-32"', /visibleRows/],
      ["<DataTable ", '<DataTable key="nested" ', /either ScrollArea or DataTable/],
    ]) {
      writeFileSync(file, app.replace(before, after));
      await assert.rejects(translate(file, engine), why);
    }
  }
});

test("ScrollArea keeps one list key, rejects ambiguous wrappers and supports fixed heights", async () => {
  const file = join(temp, "ports.tsx");
  const initial = readFileSync("examples/streams.tsx", "utf8");
  const translator = await createTranslator(file);
  try {
    for (const [before, after, why] of [
      ['<List items=', '<List key="duplicate" items=', /either ScrollArea or List/],
      ['key="all" className="flex-1"', 'key="all" className="gap-3"', /flex-1 or one fixed height/],
      ['<List items=', '<CardTitle>Bad</CardTitle><List items=', /TS2746/],
      ['<CardTitle>All tasks</CardTitle>', '<ScrollArea><CardTitle>Bad</CardTitle></ScrollArea>', /single List child/],
      ['items={tasks} className="gap-2"', 'items={tasks} className="h-16"', /height on ScrollArea/],
    ]) {
      writeFileSync(file, initial.replace(before, after));
      await assert.rejects(translator.build(), why);
    }
    writeFileSync(file, initial.replace('key="all" className="flex-1"', 'className="h-32"'));
    const { source } = await translator.build();
    assert.match(source, /style @__tw\d+ gap=8 overflow-y=auto height=128/);
    const last = inspect(bundle(source), "@draft=First", "@add", "@results:toggle:1", "@summary", "@back")
      .split("state 0").at(-1);
    assert.equal(last.match(/#1 \[x\] "First"/g)?.length, 2);
  } finally {
    translator.close();
  }
});

test("the styled inbox shares row identity, filters and counts with the Rust runtime", async () => {
  const bytes = bundle((await translate("examples/inbox.tsx", "tsrs")).source);
  const actions = ["@draft=First", "@add", "@draft=Next", "@add", "@queue:toggle:2", "@queue:up:2"];
  const state = (...steps) => inspect(bytes, ...actions, ...steps).split("state 0").at(-1);
  assert.match(state(), /#2 \[x\] "Next"[^]*#1 \[ \] "First"/);
  const filtered = state("@query=Next");
  assert.match(filtered, /1 open   •   1 completed/);
  assert.match(filtered, /Checkbox\("Next"\)/);
  assert.doesNotMatch(filtered, /Checkbox\("First"\)/);
  const back = state("@query=Next", "@queue:remove:2", "@stats", "@back", "@reset");
  assert.match(back, /1 open   •   0 completed/);
  assert.match(back, /Checkbox\("First"\)/);
  assert.doesNotMatch(back, /Checkbox\("Next"\)/);
});

test("list templates reject invalid bindings and recover on the next edit", async () => {
  const file = join(temp, "rows.tsx");
  const translator = await createTranslator(file);
  const initial = readFileSync("examples/todo.tsx", "utf8");
  try {
    for (const [before, after, why] of [
      ["tasks.push(draft)", "tasks.push(draft.value)", /TS2345/],
      ['"todo"', '"../todo"', /invalid storage namespace/],
      ['persist(tasks, "todo");', 'persist(tasks, "a"); persist(tasks, "b");', /only one list/],
      ["{task.text}", "Done", /Checkbox needs a row field/],
      ["{task.text}", "{draft.value}", /expected a row member/],
      ["{task.up}", "{() => query.clear()}", /expected a row member/],
      ["task => (", "task => (true ? <Text>Hi</Text> : ", /expected static JSX/],
      ["<Checkbox>", '<Checkbox key="row">', /cannot have key/],
      ["<Checkbox>", '<Checkbox className="p-2">', /cannot have key/],
      ["<Row>", "<Row><Checkbox>Outside</Checkbox>", /only available in a List/],
    ]) {
      writeFileSync(file, initial.replace(before, after));
      await assert.rejects(translator.build(), (e) => e.message.includes("rows.tsx") && why.test(e.message));
    }
    writeFileSync(file, initial.replace("{task.text}", "{task.id} {task.text} {task.done}")
      .replace("{task.up}", "{() => task.toggle()}"));
    const bytes = bundle((await translator.build()).source);
    assert.match(inspect(bytes, "@draft=Fix", "@add", "@tasks:toggle:1"), /Checkbox\("1 Fix true"\)/);
  } finally {
    translator.close();
  }
});

test("Tailwind classes follow their component instance and keep event keys", async () => {
  const a = await translate("examples/tailwind.tsx", "tsgo");
  const b = await translate("examples/tailwind.tsx", "tsrs");
  assert.equal(a.source, b.source);
  assert.match(a.source, /style @violet bg=#EDE9FE radius=16 padding=16 gap=12/);
  assert.match(a.source, /style @mint bg=#CBFBF1 radius=16 padding=16 gap=12/);
  assert.match(a.source, /style @mint.add bg=#0F172B hover=#314158/);
  assert.match(inspect(bundle(a.source), "@violet.add", "@mint.add", "@violet.add"), /Total points  •  3/);
});

test("Tailwind resolves tokens, absolute lengths, hover and alignment", async () => {
  await designSystem();
  const styles = utilities(
    "text-lg font-semibold gap-3 rounded-xl max-w-md bg-[#123456] hover:bg-white items-center justify-between w-[184px]",
  );
  assert.deepEqual(Object.fromEntries(styles), {
    size: "18",
    weight: "semibold",
    gap: "12",
    radius: "12",
    "max-w": "448",
    bg: "#123456",
    hover: "#FFFFFF",
    align: "center",
    justify: "between",
    width: "184",
  });
  for (const [name, key, value] of [
    ["flex-1", "flex", "1"], ["grow", "grow", "1"], ["shrink-0", "shrink", "0"],
  ]) assert.deepEqual([...utilities(name)], [[key, value]]);
  assert.equal(utilities("flex-wrap").get("flex-wrap"), "wrap");
  assert.equal(utilities("flex-nowrap").get("flex-wrap"), "nowrap");
  assert.deepEqual(Object.fromEntries(utilities("grid md:grid-cols-3 grid-cols-1 sm:grid-cols-2 md:p-4 sm:gap-2")), {
    display: "grid", "md:grid-cols": "3", "grid-cols": "1", "sm:grid-cols": "2", "md:padding": "16", "sm:gap": "8",
  });
  assert.deepEqual(Object.fromEntries(utilities("hidden sm:flex md:grid")), {
    display: "none", "sm:display": "flex", "md:display": "grid",
  });
  assert.deepEqual([...utilities("md:hidden sm:block")], [["md:display", "none"], ["sm:display", "block"]]);
  assert.deepEqual([...utilities("col-span-full sm:col-span-2")], [["col-span", "full"], ["sm:col-span", "2"]]);
  for (const css of [
    "line-clamp-0",
    "line-clamp-7",
    "truncate line-clamp-2",
    "overflow-hidden",
    "flex-1 grow",
    "grow-2",
    "flex-2",
    "flex-wrap-reverse",
    "flex-wrap flex-nowrap",
    "not-a-class",
    "lg:p-4",
    "sm:hidden sm:grid",
    "hidden block",
    "lg:hidden",
    "md:inline",
    "md:grid-cols-13",
    "sm:col-span-0",
    "md:grid-cols-2 md:grid-cols-3",
    "sm:md:grid-cols-2",
    "md:w-fit",
    "opacity-50",
    "hover:text-red-500",
    "text-xl text-2xl",
    "bg-black/50",
    "grid-flow-col",
    "w-full",
    "p-[1.5px]",
  ]) {
    assert.throws(() => utilities(css), /Tailwind/, css);
  }
});

test("reject dynamic expressions and executable statements instead of evaluating them", async () => {
  const file = join(temp, "unsupported.tsx");
  for (const [expr, why] of [
    ['<Text className={"p-" + 2}>Hi</Text>', /single-line string/],
    ['<Text className="hidden md:flex">Hi</Text>', /require a Row or Column/],
    ['<Text className="grid">Hi</Text>', /require a Row or Column/],
    ['<Text className="md:p-4">Hi</Text>', /require a Row or Column/],
    ['<Text className="md:text-lg">Hi</Text>', /unsupported Tailwind/],
    ['<Button className="h-auto" onClick={() => n.add(1)}>Hi</Button>', /h-auto requires Text/],
    ['<Button className="truncate" onClick={() => n.add(1)}>Hi</Button>', /line-clamp requires Text/],
    ['<Text className="flex-wrap">Hi</Text>', /flex-wrap requires a Row/],
    ['<Text className="w-fit">{n.value}</Text>', /w-fit requires a literal/],
    ["<Text>{n.value + 1}</Text>", /signal.value/],
    ["<Button onClick={() => { n.add(1); }}>Go</Button>", /zero-argument/],
    ["<Button onClick={() => n.add(1.2)}>Go</Button>", /integer/],
  ]) {
    writeFileSync(
      file,
      'import {App, Text, Button, signal} from "rsh";\nconst n = signal(0);\nexport default <App title="Demo">' +
        expr +
        "</App>;",
    );
    await assert.rejects(
      translate(file),
      (e) => why.test(e.message) && e.message.includes("unsupported.tsx:3:"),
    );
  }
  writeFileSync(
    file,
    'import { App, Text } from "rsh";\nthrow new Error("should not execute");\nexport default <App title="Example"><Text>Hi</Text></App>',
  );
  await assert.rejects(translate(file), /unsupported statement/);
});

test("Rattle diagnostics point back to TSX lines without partial output", () => {
  const file = join(temp, "duplicate.tsx");
  writeFileSync(
    file,
    'import {App,Text} from "rsh";\nexport default <App title="D">\n<Text key="x">First</Text>\n<Text key="x">Second</Text>\n</App>',
  );
  const result = spawnSync(process.execPath, ["tsx/cli.mjs", file, "bazel-bin/compiler/rtnc"], {
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.equal(result.stdout, "");
  assert.match(result.stderr, /duplicate\.tsx:4:1: duplicate key/);
});

test("static text-only programs have a single screen", async () => {
  const file = join(temp, "static.tsx");
  writeFileSync(file, 'import {App,Text} from "rsh";\nexport default <App title="D"><Text>歡迎</Text></App>');
  const { source } = await translate(file);
  assert.match(inspect(bundle(source)), /Text\("歡迎"\)/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " refreshes diagnostics, styles and actions on a retained snapshot", async () => {
    const file = join(temp, engine + ".tsx");
    const initial = readFileSync("examples/tailwind.tsx", "utf8");
    const translator = await createTranslator(file, engine);
    try {
      writeFileSync(file, initial);
      const first = (await translator.build()).source;
      writeFileSync(file, initial.replace("left.add(1)", 'left.add("bad")'));
      await assert.rejects(translator.build(), /TS2345/);
      const updated = initial.replace("violet-100", "amber-100").replace("left.add(1)", "left.add(2)");
      writeFileSync(file, updated);
      const next = (await translator.build()).source;
      assert.notEqual(first, next);
      assert.match(next, /add left 2/);
      assert.equal(next, (await translate(file, engine)).source);
      writeFileSync(file, initial);
      assert.equal(first, (await translator.build()).source);
    } finally {
      translator.close();
    }
  });
}

test("retained translator invalidates the theme, declarations and compiler settings", async () => {
  const { cpSync, copyFileSync } = await import("node:fs");
  const { pathToFileURL } = await import("node:url");
  const dir = join(temp, "isolated");
  cpSync("tsx", join(dir, "tsx"), { recursive: true });
  const config = join(dir, "tsconfig.json");
  copyFileSync("tsconfig.json", config);
  const file = join(dir, "score.tsx");
  copyFileSync("examples/tailwind.tsx", file);
  const local = await import(pathToFileURL(join(dir, "tsx/frontend.mjs")));
  const translator = await local.createTranslator(file);
  try {
    const first = (await translator.build()).source;
    const theme = join(dir, "tsx/theme.css");
    writeFileSync(theme, readFileSync(theme, "utf8").replace("#0f172b", "#fa805b"));
    const styled = (await translator.build()).source;
    assert.notEqual(styled, first);
    assert.match(styled, /#FA805B/);
    const declarations = join(dir, "tsx/rsh.d.ts");
    writeFileSync(declarations, readFileSync(declarations, "utf8").replace("add(amount: number)", "add(amount: string)"));
    await assert.rejects(translator.build(), /TS2345/);
    copyFileSync("tsx/rsh.d.ts", declarations);
    assert.equal((await translator.build()).source, styled);
    const bindings = join(dir, "tsx/commands.d.ts");
    copyFileSync("examples/catalog.tsx", file);
    const catalog = (await translator.build()).source;
    writeFileSync(bindings, readFileSync(bindings, "utf8").replace("matches: number", "matches: string"));
    await assert.rejects(translator.build(), /score\.tsx.*TS\d+/);
    copyFileSync("tsx/commands.d.ts", bindings);
    assert.equal((await translator.build()).source, catalog);
    copyFileSync("examples/tailwind.tsx", file);
    const options = JSON.parse(readFileSync(config, "utf8"));
    delete options.compilerOptions.jsx;
    writeFileSync(config, JSON.stringify(options));
    await assert.rejects(translator.build(), /TS17004/);
    copyFileSync("tsconfig.json", config);
    assert.equal((await translator.build()).source, styled);
  } finally {
    translator.close();
  }
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " reloads nested imports, reports errors and follows replacement files", async () => {
    const dir = mkdtempSync(join(temp, "project-"));
    const entry = join(dir, "main.tsx");
    const parent = join(dir, "Panel.tsx");
    const leaf = join(dir, "Label.tsx");
    const next = join(dir, "Next.tsx");
    const panel = `import { Column } from "rsh";
import { Label } from "./Label";
export function Panel() { return <Column><Label key="label" title="Ready" /></Column>; }`;
    const label = `import { Text } from "rsh";
export function Label({ title }: { title: string }) { return <Text className="text-sm">{title}</Text>; }`;
    writeFileSync(entry, `import { App } from "rsh";
import { Panel } from "./Panel.tsx";
export default <App title="Test"><Panel key="box" /></App>;`);
    writeFileSync(parent, panel);
    const t = await createTranslator(entry, engine);
    try {
      await assert.rejects(t.build(), /Panel\.tsx:2:.*cannot resolve.*Label\.tsx/);
      assert.deepEqual(t.dependencies(), [resolve(parent), resolve(leaf)]);
      writeFileSync(leaf, label);
      const first = await t.build();
      assert.match(first.source, /style @box.label size=14/);
      assert.ok(first.locations.some(loc => /Label\.tsx:2:\d+/.test(loc)));
      writeFileSync(leaf, label.replace("title: string", "title: number"));
      await assert.rejects(t.build(), /Panel\.tsx\(3,\d+\).*TS2322/);
      writeFileSync(leaf, label.replace("{title}</Text>", "{typo}</Text>"));
      await assert.rejects(t.build(), /Label\.tsx\(2,\d+\).*TS2304/);
      writeFileSync(leaf, label.replace("text-sm", "text-xl"));
      assert.match((await t.build()).source, /style @box.label size=20/);
      writeFileSync(next, label);
      writeFileSync(parent, panel.replace("./Label", "./Next"));
      assert.equal((await t.build()).source, first.source);
      assert.deepEqual(t.dependencies(), [resolve(parent), resolve(next)]);
      rmSync(next);
      await assert.rejects(t.build(), /cannot resolve.*Next\.tsx/);
      writeFileSync(next, label.replace("text-sm", "text-lg"));
      assert.match((await t.build()).source, /style @box.label size=18/);
      assert.equal((await t.build()).source, (await translate(entry, engine)).source);
      // Edit a file after its last importer switched away, then bring it back.
      writeFileSync(leaf, label.replace("text-sm", "text-xs"));
      writeFileSync(parent, panel);
      assert.match((await t.build()).source, /style @box.label size=12/);
      writeFileSync(parent, "import ;");
      await assert.rejects(t.build(), /Panel\.tsx\(1,/);
      writeFileSync(leaf, label);
      writeFileSync(parent, panel);
      assert.equal((await t.build()).source, first.source);
    } finally {
      t.close();
    }
  });
}

test("shared dependencies are emitted once and same-named exports stay local", async () => {
  const dir = mkdtempSync(join(temp, "shared-"));
  writeFileSync(join(dir, "Shared.tsx"), `import { Text } from "rsh";
export function Label({ name }: { name: string }) { return <Text>{name}</Text>; }`);
  for (const name of ["Left", "Right"]) {
    writeFileSync(join(dir, name + ".tsx"), `import { Column } from "rsh";
import { Label } from "./Shared";
export function Card() { return <Column><Label key="name" name="${name}" /></Column>; }`);
  }
  const file = join(dir, "main.tsx");
  writeFileSync(file, `import { App } from "rsh";
import { Card as First } from "./Left";
import { Card as Second } from "./Right";
export default <App title="Pair"><First key="a" /><Second key="b" /></App>;`);
  const { source } = await translate(file);
  assert.equal(source.match(/component Label /g).length, 1);
  assert.match(inspect(bundle(source)), /@a.name Text\("Left"\).*@b.name Text\("Right"\)/s);
});

test("imported modules reject cycles and executable code and preserve Rattle locations", async () => {
  const dir = mkdtempSync(join(temp, "errors-"));
  const entry = join(dir, "main.tsx");
  const leaf = join(dir, "Other.tsx");
  writeFileSync(entry, `import { App } from "rsh";
import { Other } from "./Other";
export default <App title="Errors"><Other key="child" /></App>;`);
  const valid = 'import { Text } from "rsh";\nexport function Other() { return <Text>Hi</Text>; }';
  writeFileSync(leaf, 'import { Missing } from "./main";\n' + valid);
  await assert.rejects(translate(entry), /Other\.tsx:1:.*circular component import/);
  writeFileSync(leaf, valid + '\nthrow new Error("never execute");');
  await assert.rejects(translate(entry), /Other\.tsx:3:1: component modules only/);
  writeFileSync(leaf, valid.replace("Hi", "{1 + 2}"));
  await assert.rejects(translate(entry), /Other\.tsx:2:.*signal.value/);
  writeFileSync(leaf, `import { Row, Text } from "rsh";
export function Other() { return <Row>
  <Text key="test">First</Text>
  <Text key="test">Second</Text>
</Row>; }`);
  const result = spawnSync(process.execPath, ["tsx/cli.mjs", entry, "bazel-bin/compiler/rtnc"], {
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.equal(result.stdout, "");
  assert.match(result.stderr, /Other\.tsx:4:3: duplicate component key/);
});

test("the dev worker reports UTF-8 dependency paths even when compilation fails", () => {
  const dir = mkdtempSync(join(temp, "watch-"));
  const entry = join(dir, "main.tsx");
  const card = join(dir, "工作 card.tsx");
  writeFileSync(entry, `import { App } from "rsh";
import { Card } from "./工作 card";
export default <App title="Test"><Card key="card" /></App>;`);
  for (const status of ["error", "ok"]) {
    const result = spawnSync(process.execPath, ["tsx/cli.mjs", entry, "bazel-bin/compiler/rtnc", "--worker"], {
      input: "watch\n",
    });
    assert.equal(result.status, 0, result.stderr.toString());
    const path = resolve(card);
    const prefix = `deps ${Buffer.byteLength(path)}\n${path}${status} `;
    assert.ok(result.stdout.toString().startsWith(prefix));
    const offset = Buffer.byteLength(prefix);
    const newline = result.stdout.indexOf(10, offset);
    const body = result.stdout.subarray(newline + 1);
    assert.equal(body.length, Number(result.stdout.subarray(offset, newline).toString()));
    if (status === "error") {
      assert.match(body.toString(), /cannot resolve component module/);
      writeFileSync(card, 'import { Text } from "rsh"; export function Card() { return <Text>你好</Text>; }');
    } else {
      assert.match(inspect(body), /Text\("你好"\)/);
    }
  }
});

test("Release desk passes destinations through props and retains form and list signals", async () => {
  const go = await translate("examples/release.tsx", "tsgo");
  const rs = await translate("examples/release.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  assert.match(go.source, /^title Release desk\nstates 3\nsignal /);
  const states = inspect(
    bundle(go.source), "@nav.settings", "@version=Rattle Native 0.2.0", "@done", "@open",
    "@draft=Ship CLI", "@add", "@rows:toggle:1", "@draft=Unsubmitted", "@back", "@nav.tasks",
  ).split(/(?=^state \d+$)/m);
  assert.match(states.at(-2), /^state 0.*Text\("Rattle Native 0.2.0"\).*0 open.*1 completed/s);
  assert.doesNotMatch(states.at(-2), /@rows List|@version Input/);
  assert.match(states.at(-1), /^state 1.*Checklist   \/   Rattle Native 0.2.0.*Unsubmitted.*#1 \[x\] "Ship CLI"/s);
});

test("relative navigation stops at the ends and scoped components keep shared key styles", async () => {
  const file = join(temp, "steps.tsx");
  writeFileSync(file, `import { App, Button, Screen, Text, nextScreen, previousScreen } from "rsh";
    function Label({ text }: { text: string }) { return <Text className="text-lg">{text}</Text>; }
    export default (
      <App title="Steps">
        <Button key="back" onClick={previousScreen}>Previous</Button>
        <Screen name="one"><Label key="caption" text="First" /></Screen>
        <Screen name="two"><Label key="caption" text="Last" /></Screen>
        <Button key="more" onClick={() => nextScreen()}>Next</Button>
      </App>
    );`);
  const { source } = await translate(file);
  assert.equal(source.match(/style @caption size=18/g).length, 1);
  assert.match(source, /at 1 key caption use Label/);
  const result = inspect(bundle(source), "@back", "@more", "@more", "@back");
  assert.deepEqual(result.match(/^state \d+$/gm), ["state 0", "state 0", "state 1", "state 1", "state 0"]);
  assert.match(result, /state 1.*@caption Text\("Last"\).*state 0.*@caption Text\("First"\)/s);
});

test("screen diagnostics reject unknown targets, invalid scopes and excess screens", async () => {
  const file = join(temp, "screens.tsx");
  const t = await createTranslator(file);
  const screen = '<Screen name="home"><Text>Home</Text></Screen>';
  const screens = Array.from({ length: 129 }, (_, i) => screen.replace("home", "s" + i));
  function write(body) {
    writeFileSync(file, `import { App, Button, Column, Screen, Text, navigate, signal } from "rsh";
const target = signal("home");
export default <App title="Routes">${body}</App>;`);
  }
  try {
    for (const [body, reason] of [
      [screen + '<Button onClick={() => navigate("missing")}>Go</Button>', /unknown screen "missing"/],
      [screen + '<Button onClick={() => navigate(target.value)}>Go</Button>', /single-line string/],
      [screen.replace('"home"', '{target.value}'), /single-line string/],
      [screen.replace("home", "two words"), /invalid screen name/],
      ['<Screen name="root"><Column>' + screen + '</Column></Screen>', /outside other screens/],
      [screens.join(""), /at most 128/],
    ]) {
      write(body);
      await assert.rejects(t.build(), (e) => e.message.includes("screens.tsx:3:") && reason.test(e.message));
    }
    write(screens.slice(0, 128).join(""));
    const { source } = await t.build();
    assert.match(source, /states 128/);
    assert.match(inspect(bundle(source)), /state 0/);
  } finally {
    t.close();
  }
});

test("host actions pass through component props and update an editable string binding", async () => {
  const go = await translate("examples/slug.tsx", "tsgo");
  const rs = await translate("examples/slug.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH7 1 Slug studio\n/);
  assert.match(bytes.toString(), /H 0 3 slugify title slug status\n/);
  const states = inspect(
    bytes, "@title=  Native UI • 台灣!", "@actions.generate", "@slug=custom",
    "@actions.clear", "@actions.generate",
  ).split("state 0");
  assert.match(states.at(-4), /value: "native-ui-台灣".*\/articles\/native-ui-台灣/s);
  assert.match(states.at(-4), /effect status = "Working…".*effect status = "Ready"/s);
  assert.match(states.at(-1), /Error: Enter a title.*\/articles\/custom/s);
});

test("invoke requires a static command name and distinct string signals", async () => {
  const file = join(temp, "host.tsx");
  const source = readFileSync("examples/slug.tsx", "utf8");
  const t = await createTranslator(file);
  try {
    for (const [args, reason] of [
      ['"bad/name", title, slug, status', /invalid host command/],
      ['title.value, title, slug, status', /single-line string/],
      ['"slugify", title, title, status', /host signals must be distinct/],
      ['"slugify", title.value, slug, status', /TS2345/],
      ['"slugify", title, slug', /TS2554/],
    ]) {
      writeFileSync(file, source.replace('"slugify", title, slug, status', args));
      await assert.rejects(t.build(), (e) => e.message.includes("host.tsx") && reason.test(e.message));
    }
  } finally {
    t.close();
  }
});

test("checked-in command declarations match the Rust registry", () => {
  const generated = spawnSync("target/headless/debug/rsh", ["bindings"], { encoding: "utf8" });
  assert.equal(generated.status, 0, generated.stderr);
  assert.equal(readFileSync("tsx/commands.d.ts", "utf8"), generated.stdout, "run ./rattle-native bindings");
});

test("typed commands replace a list, update counts and preserve data on errors", async () => {
  const go = await translate("examples/catalog.tsx", "tsgo");
  const rs = await translate("examples/catalog.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH8 1 Reading room/);
  assert.match(bytes.toString(), /T 0 2 search query:query,limit:limit matches:total,summary:summary,titles:results status/);
  const states = inspect(bytes, "@search", "@query=Native", "@search", "@less", "@less", "@less", "@search")
    .split("state 0");
  assert.match(states[2], /Showing 3 of 5 results.*Rust for desktop apps.*Testing Rust libraries/s);
  assert.match(states[4], /Showing 1 of 1 results.*#4 \[ \] "Native text input"/s);
  assert.doesNotMatch(states[4], /Testing Rust libraries/);
  assert.match(states.at(-1), /Error: Choose a limit.*Native text input.*Matches   1/s);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks both records and rejects invalid fields before emitting DSL", async () => {
    const file = join(temp, engine + "-catalog.tsx");
    const source = readFileSync("examples/catalog.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after, reason] of [
        ['request("search"', 'request("unknown"', /TS2769.*unknown/s],
        ["{ query, limit }", "{ query }", /TS2769.*limit/s],
        ["{ query, limit }", "{ query, limit, extra: total }", /TS2769.*extra/s],
        ["matches: total", "matches: query", /TS\d+/],
        ["titles: results", "titles: total", /TS\d+/],
        ["matches: total", "matches: limit", /host signals must be distinct/],
        ["summary, titles:", "summary: status, titles:", /host signals must be distinct/],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), (e) => e.message.includes("-catalog.tsx") && reason.test(e.message));
      }
      writeFileSync(file, source);
      assert.match((await t.build()).source, /button request search/);
    } finally {
      t.close();
    }
  });
}

test("typed book rows survive sort changes and filter on author", async () => {
  const go = await translate("examples/library.tsx", "tsgo");
  const rs = await translate("examples/library.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH9 1 Reading shelf\nV books Book id:number,title:string,author:string,pages:number/);
  const states = inspect(bytes, "@title", "@shelf:toggle:104", "@pages", "@filter=Nora").split("state 0");
  assert.match(states[2], /#104 .*Async Rust in practice.*#105 /s);
  assert.match(states[4], /1 read.*#107 .*96 pages.*#104 \[x\].*312 pages/s);
  assert.match(states[5], /Native text input.*Nora Lin.*Rust for desktop apps/s);
  assert.doesNotMatch(states[5], /Async Rust in practice/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " rejects bad collection names, fields and bindings", async () => {
    const file = join(temp, engine + "-library.tsx");
    const source = readFileSync("examples/library.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after] of [
        ['collection("Book")', 'collection("Shelf")'],
        ["book.author", "book.writer"],
        ["book.pages", "book.text"],
        ['collection("Book")', "signal([])"],
        ["{ books, summary }", "{ books: summary, summary }"],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), /-library\.tsx.*TS\d+/);
      }
      writeFileSync(file, source);
      assert.match((await t.build()).source, /checkbox \{item.title\}/);
    } finally {
      t.close();
    }
  });
}

test("row commands toggle, rename, validate and delete only the selected record", async () => {
  const go = await translate("examples/reading-list.tsx", "tsgo");
  const rs = await translate("examples/reading-list.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH10 1 Reading list/);
  assert.match(bytes.toString(), /W A rename title:draft status Rename/);
  const states = inspect(bytes, "@load", "@shelf:favorite:101", "@shelf:rename:101",
    "@draft=Native Rust interfaces", "@shelf:rename:101", "@shelf:deleteBook:102",
    "@shelf:favorite:101").split("state 0");
  assert.match(states[4], /Error: Enter a new title first.*★  Rust for desktop apps/s);
  assert.match(states[6], /Ready.*★  Native Rust interfaces.*#102 /s);
  assert.match(states[7], /2 unread.*#101 .*★  Native Rust interfaces.*#103 /s);
  assert.doesNotMatch(states[7], /#102 /);
  assert.match(states[8], /☆  Native Rust interfaces/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " enforces row identity, inputs and distinct actions", async () => {
    const file = join(temp, engine + "-reading.tsx");
    const source = readFileSync("examples/reading-list.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after, reason] of [
        ['"favorite"', '"missing"', /TS\d+/],
        ["book.id", "101", /TS\d+/],
        ["book.id", "book.title", /TS\d+/],
        ["book.id", "book.id as typeof book.id", /expected a row member/],
        ["title: draft", "title: limit", /TS\d+/],
        ["title: draft", "title: status", /host signals must be distinct/],
        ['"deleteBook"', '"favorite"', /duplicate row command/],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), e => e.message.includes("-reading.tsx") && reason.test(e.message));
      }
      writeFileSync(file, source);
      assert.match((await t.build()).source, /button requestRow favorite - status/);
    } finally {
      t.close();
    }
  });
}

test("SQLite books persist typed CRUD, ordering, stars and read state across CLI processes", async () => {
  const go = await translate("examples/books.tsx", "tsgo");
  const rs = await translate("examples/books.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH11 1 My bookshelf/);
  assert.match(bytes.toString(), /C 0 3 addBook title:title,author:author books status/);
  const root = join(temp, "my-library");
  const run = (...args) => inspect(bytes, "--data-dir", root, ...args).split("state 0").at(-1);
  const bad = run("@title=Rust", "@add");
  assert.match(bad, /value: "Rust".*Error: Enter a title and author/s);
  const created = run("@title=Rust", "@author=Nora", "@add", "@title=Native UI", "@author=Ari", "@add");
  assert.match(created, /@title Input .*value: "".*@author Input .*value: "".*#1 .*Rust.*#2 .*Native UI/s);
  run("@shelf:favorite:1", "@shelf:toggle:1", "@shelf:up:2", "@title=Rust UI", "@shelf:editBook:1");
  assert.match(run(), /1 read.*#2 .*Native UI.*#1 \[x\].*★  Rust UI.*Nora/s);
  run("@shelf:deleteBook:2");
  assert.doesNotMatch(run(), /#2 /);
  assert.match(run("@title=New", "@author=Evan", "@add"), /#3 .*New/);
  assert.doesNotMatch(inspect(bytes), /#1 /);
  assert.equal(readFileSync(join(root, "books/books.sqlite3")).subarray(0, 15).toString(), "SQLite format 3");
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks insert inputs, collection types and status bindings", async () => {
    const file = join(temp, engine + "-books.tsx");
    const source = readFileSync("examples/books.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after, reason] of [
        ['"addBook"', '"unknown"', /TS\d+/],
        ["{ title, author }", "{ title }", /TS\d+/],
        ["{ title, author }", "{ title, author: books }", /TS\d+/],
        ["}, books, status", "}, draftBooks, status", /TS\d+/],
        ["}, books, status", "}, books, title", /host signals must be distinct/],
      ]) {
        writeFileSync(file, source.replace(before, after).replace("const title =", 'const draftBooks = collection("Book");\nconst title ='));
        await assert.rejects(t.build(), e => e.message.includes("-books.tsx") && reason.test(e.message));
      }
      writeFileSync(file, source);
      assert.match((await t.build()).source, /persist books books/);
    } finally {
      t.close();
    }
  });
}

test("planner reuses model members and commits project, tag and task together", async () => {
  const go = await translate("examples/planner.tsx", "tsgo");
  const rs = await translate("examples/planner.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH14 1 Project planner/);
  assert.match(bytes.toString(), /M planner projects,tags,tasks tasks\.project_id=projects tasks\.tag_id=tags/);
  const root = join(temp, "my-planner");
  const run = (...args) => inspect(bytes, "--data-dir", root, ...args).split("state 0").at(-1);
  assert.match(run("@project=Launch", "@add"), /Error: Enter a project, tag and task/);
  assert.doesNotMatch(run(), /Launch/);
  run("@project=Launch", "@tag=Design", "@title=Icons", "@add", "@tasks:toggle:1");
  run("@project=Launch", "@tag=Writing", "@title=Notes", "@add");
  run("@project=Website", "@tag=Design", "@title=Mobile", "@add", "@tasks:up:3");
  const saved = run("@title=App icons", "@tasks:retitle:1");
  assert.match(saved, /@total Text\("3"\).*@remaining Text\("2"\).*@finished Text\("1"\)/s);
  assert.match(saved, /@projects List.*Launch +• +1\/2 +• +50%.*Website.*@tags List.*#Design.*#Writing/s);
  const filtered = run("@search=design");
  assert.match(filtered, /@total Text\("2"\).*@remaining Text\("1"\).*@finished Text\("1"\)/s);
  assert.match(filtered, /Launch +• +1\/1 +• +100%.*Website +• +0\/1 +• +0%/s);
  assert.doesNotMatch(filtered, /#Writing/);
  assert.match(saved, /\[x\] "App icons".*Launch +• +#Design.*Mobile.*Website +• +#Design.*Notes.*Launch +• +#Writing/s);
  assert.equal(saved.split("@projects List")[1].split("@tags List")[0].match(/\[ \]/g).length, 2);
  const tasks = (...args) => run(...args).split("@tasks List").at(-1);
  assert.match(tasks("@ascending"), /App icons.*Notes.*Mobile/s);
  assert.match(tasks("@descending"), /Mobile.*App icons.*Notes/s);
  assert.match(tasks("@descending", "@manual"), /App icons.*Mobile.*Notes/s);
  const design = tasks("@search=dESIGN", "@descending", "@tasks:toggle:3");
  assert.match(design, /#3 \[x\].*Mobile.*#1 \[x\].*App icons/s);
  assert.doesNotMatch(design, /Notes/);
  assert.doesNotMatch(tasks("@search=launch"), /Mobile/);
  assert.match(tasks(), /App icons.*Mobile.*Notes/s);
  assert.doesNotMatch(inspect(bytes), /Launch/);
  assert.equal(readFileSync(join(root, "planner/app.model.sqlite3")).subarray(0, 15).toString(), "SQLite format 3");
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks model membership and reference types", async () => {
    const file = join(temp, engine + "-model.tsx");
    const source = readFileSync("examples/planner.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after, reason] of [
        ['"project_id"', '"title"', /TS\d+/],
        ['"project_id"', '"id"', /TS\d+/],
        ['"project_id"', '"other"', /TS\d+/],
        ['"project_id"', '"tag_id"', /duplicate model relation/],
        ["[projects, tags, tasks]", "[projects, tasks]", /endpoints must belong/],
        ["[projects, tags, tasks]", "[projects, tags, tasks, tasks]", /distinct typed model/],
        ["[projects, tags, tasks]", "[project, tags, tasks]", /TS\d+/],
        ['lookup("project_id", projects, "name")', 'lookup("tag_id", projects, "name")', /declared model relation/],
        ['lookup("tag_id", tags, "label")', 'lookup("tag_id", tags, "name")', /TS\d+/],
        ['lookup("project_id"', 'lookup("title"', /TS\d+/],
        ['projectName: lookup', 'title: lookup', /duplicate lookup alias|TS\d+/],
        ['orderBy="projectName"', 'orderBy="missing"', /TS\d+/],
        ['orderBy="projectName"', '', /direction requires orderBy/],
        ['direction={order}', 'direction={search}', /TS\d+/],
        ['{task.tagLabel}', '{task.missing}', /TS\d+/],
        ['{ projects, tags, tasks }, status', '{ projects, tags, tasks: queue }, status', /TS\d+/],
        ['model("planner"', 'model("../bad"', /invalid storage namespace/],
        ["{ projects, tags, tasks }, status", "{ projects, tags, tasks: tags }, status", /TS\d+/],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), e => e.message.includes("-model.tsx") && reason.test(e.message));
      }
      writeFileSync(file, source);
      assert.match((await t.build()).source, /model planner projects,tags,tasks/);
    } finally {
      t.close();
    }
  });
}

test("a typed list can sort numerically without a model or projected columns", async () => {
  const file = join(temp, "sorted-library.tsx");
  const source = readFileSync("examples/library.tsx", "utf8");
  writeFileSync(file, source.replace("items={books}", 'items={books} orderBy="pages" direction="desc"'));
  const go = await translate(file, "tsgo");
  const rs = await translate(file, "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH13 1 Reading shelf/);
  assert.match(bytes.toString(), /N U books filter - pages desc/);
  const states = inspect(bytes, "@title", "@filter=Nora").split("state 0");
  assert.match(states[2], /#104 .*312 pages.*#107 .*96 pages/s);
  assert.match(states[3], /Rust for desktop apps.*Native text input/s);
});

test("reading dashboard recomputes filtered sums, counts and grouped totals", async () => {
  const go = await translate("examples/reading-stats.tsx", "tsgo");
  const rs = await translate("examples/reading-stats.tsx", "tsrs");
  assert.equal(go.source, rs.source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH14 1 Reading progress/);
  assert.match(bytes.toString(), /B authors groupBy books filter - author pages/);
  const states = inspect(bytes, "@load", "@filter=Nora", "@shelf:toggle:101", "@filter=missing").split("state 0");
  assert.match(states[1], /0 pages left.*0 matching titles/s);
  assert.match(states[2], /8 matching titles/);
  assert.match(states[3], /344 pages left.*2 matching titles.*Nora Lin +• +0\/2 read +• +344 pages/s);
  assert.match(states[4], /96 pages left.*Nora Lin +• +1\/2 read +• +344 pages/s);
  assert.match(states[5], /0 pages left.*0 matching titles/s);
  assert.doesNotMatch(states[5], /Nora Lin/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " enforces aggregate field types and read-only group rows", async () => {
    const file = join(temp, engine + "-stats.tsx");
    const source = readFileSync("examples/reading-stats.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after, reason] of [
        ['sum(books, "pages"', 'sum(books, "title"', /TS\d+/],
        ['sum: "pages"', 'sum: "author"', /TS\d+/],
        ['status: "open"', 'status: "closed"', /TS\d+/],
        ['count(books, { filter })', 'count(books, { filter: order })', /TS\d+/],
        ['groupBy(books, "author"', 'groupBy(books, "missing"', /TS\d+/],
        [', sum: "pages"', '', /TS\d+/],
        ['{author.key}', '{author.id}', /TS\d+/],
        ['{author.key}', '<Checkbox>{author.key}</Checkbox>', /TS\d+/],
        ['items={authors}', 'items={authors} filter={filter}', /TS\d+/],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), e => e.message.includes("-stats.tsx") && reason.test(e.message));
      }
      writeFileSync(file, source.replace(/<Text>\{author.key\}.*?<\/Text>/, "<Checkbox>{author.key}</Checkbox>"));
      await assert.rejects(t.build(), /grouped lists are read-only/);
    } finally {
      t.close();
    }
  });
}

test("chart components share a typed snapshot across progress, line and grouped bars", async () => {
  const go = await translate("examples/charts.tsx", "tsgo");
  assert.equal(go.source, (await translate("examples/charts.tsx", "tsrs")).source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH15 1 Study time/);
  assert.match(bytes.toString(), /N P minutes goal/);
  assert.match(bytes.toString(), /Y @daily color=#00786F/);
  assert.match(bytes.toString(), /Y @subjects color=#4F39F6/);
  assert.match(bytes.toString(), /bg=#CBFBF1 color=#0F766E/);
  assert.match(bytes.toString(), /N Z line sessions day minutes/);
  assert.match(bytes.toString(), /N Z bar subjects key sum/);
  const [, empty, week, weekdays] = inspect(bytes, "@week", "@weekdays").split("state 0");
  assert.match(empty, /0 of 480 minutes.*Line \[\].*Bar \[\]/s);
  assert.match(week, /value: 420, max: 480.*Line \[\("Mon", 45\).*\("Sun", 80\).*Bar \[\("Databases", 70\).*\("Rust", 165\)/s);
  assert.match(weekdays, /value: 300, max: 480.*\("Fri", 60\).*\("Databases", 30\)/s);
  assert.doesNotMatch(weekdays, /Sat|Sun|Graphics/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks chart keys and numeric progress types", async () => {
    const file = join(temp, engine + "-charts.tsx");
    const source = readFileSync("examples/charts.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [before, after] of [
        ['xKey="day"', 'xKey="date"'],
        ['dataKey="minutes"', 'dataKey="subject"'],
        ['dataKey="sum"', 'dataKey="key"'],
        [', { sum: "minutes" }', ''],
        ['max={target}', 'max="100"'],
      ]) {
        writeFileSync(file, source.replace(before, after));
        await assert.rejects(t.build(), /TS\d+/);
      }
      writeFileSync(file, 'import {App, Progress} from "rsh"; export default <App title="Test"><Progress value={25} /></App>;');
      assert.match(bundle((await t.build()).source).toString(), /N P 25 100/);
    } finally {
      t.close();
    }
  });
}

test("@rattlenative/ui uses native bindings and preserves component keys", async () => {
  const go = await translate("examples/ui.tsx", "tsgo");
  assert.equal(go.source, (await translate("examples/ui.tsx", "tsrs")).source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH16 1 Release checklist/);
  assert.match(bytes.toString(), /Y @notes accent=#0F766E color=#0F172A/);
  assert.match(bytes.toString(), /N X notes Review the release notes/);
  const [, initial, done, review, edited, reset] =
    inspect(bytes, "@notes", "@approve", "@name=Beta", "@reset").split("state 0");
  assert.match(initial, /@count Text\("1 of 2"\).*@notes Checkbox .*checked: false/s);
  assert.match(done, /@count Text\("2 of 2"\).*value: 2, max: 2.*@notes Checkbox .*checked: true/s);
  assert.match(review, /Desktop preview +• +1/);
  assert.match(edited, /Beta +• +1/);
  assert.match(reset, /Beta +• +0/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " resolves style layers, import aliases and literal variant names", async () => {
    const file = join(temp, engine + "-ui.tsx");
    const app = `import { App, Button, signal } from "rsh";
      import { Button as Save, Checkbox, Card } from "rsh/ui";
      const n = signal(0);
      export default <App title="Actions"><Card>
        <Button key="plain" onClick={() => n.add(1)}>Plain</Button>
        <Save key="save" variant="destructive" size="sm" className="p-3 bg-white"
          onClick={() => n.set(1)}>Save</Save>
        <Checkbox key="checked" bind={n}>Enabled</Checkbox>
      </Card></App>;`;
    const t = await createTranslator(file, engine);
    try {
      writeFileSync(file, app);
      const bytes = bundle((await t.build()).source);
      assert.deepEqual(t.dependencies(), [resolve("tsx/ui.tsx")]);
      assert.match(bytes.toString(), /Y @save .*size=12 .*bg=#FFFFFF .*hover=#9F1239 padding=12/);
      assert.doesNotMatch(bytes.toString(), /Y @plain/);
      assert.match(inspect(bytes, "@save", "@checked"), /checked: false.*checked: true.*checked: false/s);
      for (const [from, to, why] of [
        ['variant="destructive"', 'variant="unknown"', /TS\d+/],
        ['size="sm"', 'size="xs"', /TS\d+/],
        ['size="sm"', 'size={n.value ? "sm" : "lg"}', /string literal/],
        ['bind={n}', 'bind={n.value}', /TS\d+/],
        ['bind={n}', '', /TS\d+/],
        ['p-3 bg-white', 'p-2 p-3', /conflicting Tailwind/],
        ['<Card>', '<Card variant="default">', /TS\d+/],
      ]) {
        writeFileSync(file, app.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });

  test(engine + " watches editable styled exports and rejects dynamic styles", async () => {
    const file = join(temp, engine + "-custom.tsx");
    const styles = join(temp, engine + "-styles.tsx");
    const recipe = `import { styled } from "rsh";
       export const Tag = styled("Text", { base: "text-xs", variant: { default: "bg-primary" } });`;
    writeFileSync(styles, recipe);
    writeFileSync(file, `import { App } from "rsh";
      import { Tag } from "./${engine}-styles";
      export default <App title="Styles"><Tag key="tag">Test</Tag></App>;`);
    const t = await createTranslator(file, engine);
    try {
      assert.match((await t.build()).source, /style @tag size=12 bg=#0F766E/);
      writeFileSync(styles, recipe.replace("bg-primary", "bg-secondary"));
      assert.match((await t.build()).source, /style @tag size=12 bg=#CBFBF1/);
      writeFileSync(styles, recipe.replace('"text-xs"', '"text-" + "sm"'));
      await assert.rejects(t.build(), /string literal/);
      writeFileSync(styles, recipe.replace("text-xs", "text-lg"));
      assert.match((await t.build()).source, /style @tag size=18 bg=#0F766E/);
    } finally { t.close(); }
  });
}

test("native overlays share typed edges and stage changes until acceptance", async () => {
  const go = await translate("examples/overlays.tsx", "tsgo");
  assert.equal(go.source, (await translate("examples/overlays.tsx", "tsrs")).source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH17 1 Build queue/);
  assert.match(bytes.toString(), /N O select channel\|Nightly\|Beta\|Stable/);
  const states = inspect(bytes, "@channel", "focus:2", "accept", "@info", "dismiss",
    "@add", "@reset", "accept", "@reset", "focus:1", "accept").split("state 0");
  assert.match(states[3], /selected: Some\(1\).*popup slot=4 focus=2/s);
  assert.match(states[4], /selected: Some\(2\)/);
  assert.match(states[5], /popup slot=5 focus=0/);
  assert.doesNotMatch(states[7], /popup slot/);
  assert.match(states[9], /4 queued/);
  assert.match(states.at(-1), /0 queued/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " rejects malformed overlay props and computed option lists", async () => {
    const file = join(temp, engine + "-overlays.tsx");
    const source = readFileSync("examples/overlays.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [from, to, why] of [
        ['trigger="Clear queue"', 'trigger="Clear|queue"', /overlay text/],
        ['confirm="Clear queue"', 'confirm="   "', /overlay text/],
        ['bind={channel}', 'bind={channel.value}', /TS\d+/],
        ['onConfirm={() => builds.set(0)}', '', /TS\d+/],
        ['["Nightly", "Beta", "Stable"]', '[]', /1 to 32/],
        ['["Nightly", "Beta", "Stable"]', JSON.stringify(Array(33).fill("item")), /1 to 32/],
        ['"Nightly",', 'channel.value ? "Alpha" : "Nightly",', /string literal/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });
}

test("compound dialog content uses native controls and scoped actions on both parsers", async () => {
  const go = await translate("examples/dialog.tsx", "tsgo");
  assert.equal(go.source, (await translate("examples/dialog.tsx", "tsrs")).source);
  const bytes = bundle(go.source);
  assert.match(bytes.toString(), /^RSH18 1 Workspace/);
  const states = inspect(bytes, "@settings", "@clear", "@name=Studio", "@notify",
    "@preview", "@settings", "dismiss").split("state 0");
  assert.doesNotMatch(states[1], /@name Input/);
  assert.match(states[2], /@name Input .*Design studio/);
  assert.match(states[3], /@name Input .*value: ""/);
  assert.match(states[5], /@notify Checkbox .*checked: false/);
  assert.match(states[6], /@title Text\("Studio"\).*Previews · 1/s);
  assert.doesNotMatch(states[6], /@name Input/);
  assert.match(states[7], /@name Input .*Studio/);
  assert.doesNotMatch(states[8], /@name Input/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " validates compound dialog children and trigger aliases", async () => {
    const file = join(temp, engine + "-dialog.tsx");
    const source = readFileSync("examples/dialog.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      const alias = source.replace("DialogTrigger, Input", "DialogTrigger as Open, Input")
        .replace('<Dialog key="settings">', "<Dialog>")
        .replace("<DialogTrigger>", '<Open key="settings" className="bg-red-500">')
        .replace("</DialogTrigger>", "</Open>");
      writeFileSync(file, alias);
      const { source: dsl } = await t.build();
      assert.match(dsl, /key settings modal Preferences/);
      assert.match(dsl, /style @settings .*bg=#FB2C36/i);
      for (const [from, to, why] of [
        ["<DialogTrigger>Preferences</DialogTrigger>", "<DialogTitle>Settings</DialogTitle>", /expects one DialogTrigger/],
        ["<DialogTrigger>", '<DialogTrigger key="open">', /either Dialog or DialogTrigger/],
        ["<DialogTrigger>", '<DialogTrigger onClick={() => previews.add(1)}>', /TS\d+/],
        ["<DialogContent>", "<DialogContent><DialogTrigger>Nested</DialogTrigger>", /direct child/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });
}

test("two instances of a dialog component resolve their own trigger and action keys", async () => {
  const file = join(temp, "forms.tsx");
  writeFileSync(file, `import { App, signal, Text, type Action } from "rsh";
import { Dialog, DialogTrigger, DialogContent, DialogTitle, DialogClose } from "rsh/ui";
function Form({ caption, save }: { caption: string; save: Action }) {
  return <Dialog>
    <DialogTrigger>{caption}</DialogTrigger>
    <DialogContent>
      <DialogTitle>{caption}</DialogTitle>
      <DialogClose key="save" onClick={save}>Save</DialogClose>
    </DialogContent>
  </Dialog>;
}
const n = signal(0);
export default <App title="Forms">
  <Form key="first" caption="First" save={() => n.add(1)} />
  <Form key="second" caption="Second" save={() => n.add(10)} />
  <Text>{n.value} total</Text>
</App>;`);
  const { source } = await translate(file, "tsgo");
  assert.equal((await translate(file, "tsrs")).source, source);
  const states = inspect(bundle(source), "@second", "@second.save", "@first", "@first.save").split("state 0");
  assert.match(states[2], /@second.save Commit/);
  assert.doesNotMatch(states[2], /@first.save Commit/);
  assert.match(states[3], /10 total/);
  assert.match(states.at(-1), /11 total/);
});

test("compound selects and dropdowns share native popup focus on both parsers", async () => {
  const { source } = await translate("examples/menus.tsx", "tsgo");
  assert.equal((await translate("examples/menus.tsx", "tsrs")).source, source);
  const bytes = bundle(source);
  assert.match(bytes.toString(), /^RSH19 1 Focus planner/);
  const states = inspect(bytes, "@duration", "focus:2", "dismiss", "@duration", "focus:2",
    "accept", "@actions", "focus:1", "accept", "@actions", "focus:2", "accept").split("state 0");
  assert.match(states[2], /popup slot=4 focus=1/);
  assert.match(states[3], /selected: Some\(1\).*popup slot=4 focus=2/s);
  assert.match(states[4], /50 minutes of focus time/);
  assert.match(states[7], /90 minutes of focus time/);
  assert.doesNotMatch(states[7], /MenuItem/);
  assert.match(states[8], /@reset MenuItem .*separator: true.*style @reset color=#BE123C/s);
  assert.match(states[9], /2 sessions/);
  assert.match(states[10], /180 minutes of focus time/);
  assert.doesNotMatch(states[10], /MenuItem/);
  assert.match(states.at(-1), /0 sessions.*0 minutes of focus time/s);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " validates menu parts, values, styles and aliased triggers", async () => {
    const file = join(temp, engine + "-menus.tsx");
    const source = readFileSync("examples/menus.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      const alias = source.replace("SelectTrigger, SelectValue", "SelectTrigger as Open, SelectValue")
        .replace('key="duration" ', "").replace("<SelectTrigger>", '<Open key="duration" className="bg-secondary">')
        .replace("</SelectTrigger>", "</Open>").replace("onSelect=", "onClick=");
      writeFileSync(file, alias);
      const { source: dsl } = await t.build();
      assert.match(dsl, /style @duration .*bg=#CBFBF1/);
      assert.match(inspect(bundle(dsl), "@actions", "accept"), /75 minutes of focus time/);
      for (const [from, to, why] of [
        ["value={45}", "value={25}", /duplicate SelectItem/],
        ["value={45}", "value={minutes.value}", /decimal integer/],
        ["value={45}", 'value="45"', /TS\d+/],
        ["value={45}", "value={9223372036854775808}", /outside i64/],
        ["45 minutes", "45|minutes", /static option/],
        ["<SelectContent>", "<SelectContent><DropdownMenuSeparator />", /only accepts SelectItem/],
        ["<DropdownMenuContent>", "<DropdownMenuContent><DropdownMenuSeparator />", /between menu items/],
        ["</DropdownMenuContent>", "<DropdownMenuSeparator /></DropdownMenuContent>", /trailing menu/],
        ["<DropdownMenuSeparator />", "<DropdownMenuSeparator /><DropdownMenuSeparator />", /between menu items/],
        ["<DropdownMenuSeparator />", "<SelectValue />", /expected DropdownMenuItem/],
        ["onSelect={() => sessions.add(1)}", "", /TS\d+/],
        ["<DropdownMenuSeparator />", "<DropdownMenuSeparator className=\"p-2\" />", /unsupported DropdownMenuSeparator/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });
}

test("dialog menus dismiss one layer at a time and preserve the edited schedule", async () => {
  const { source } = await translate("examples/layers.tsx", "tsgo");
  assert.equal((await translate("examples/layers.tsx", "tsrs")).source, source);
  const bytes = bundle(source);
  assert.match(bytes.toString(), /^RSH20 1 Focus planner/);
  const states = inspect(bytes, "@plan", "@duration", "focus:2", "dismiss", "@duration",
    "focus:2", "accept", "@actions", "focus:1", "accept", "@actions", "dismiss",
    "dismiss").split("state 0");
  assert.doesNotMatch(states[1], /@duration Overlay/);
  assert.match(states[4], /dialog slot=3\npopup slot=8 focus=2/);
  assert.doesNotMatch(states[5], /popup slot=/);
  assert.match(states[5], /50 min total.*dialog slot=3/s);
  assert.match(states[8], /90 min total.*dialog slot=3/s);
  assert.match(states[10], /@pair MenuItem.*dialog slot=3\npopup slot=9 focus=1/s);
  assert.match(states[11], /180 min total.*dialog slot=3/s);
  assert.doesNotMatch(states[11], /MenuItem/);
  assert.match(states[13], /dialog slot=3/);
  assert.doesNotMatch(states[13], /popup slot=/);
  assert.doesNotMatch(states[14], /dialog slot=|@duration Overlay/);
  assert.match(states[14], /4 sessions · 180 minutes of focus time/);
});

test("searchable popups map filtered rows to source values and actions", async () => {
  const { source } = await translate("examples/search.tsx", "tsgo");
  assert.equal((await translate("examples/search.tsx", "tsrs")).source, source);
  const bytes = bundle(source);
  assert.match(bytes.toString(), /^RSH21 1 Project desk/);
  const states = inspect(bytes, "@project", "search:DESIGN", "focus:1", "accept",
    "@palette", "search:two add", "accept", "@project", "search:台北", "accept",
    "@palette", "search:unknown", "dismiss").split("state 0");
  assert.match(states[3], /results=\[1, 2\]/);
  assert.match(states[4], /selected: Some\(1\)/);
  assert.match(states[5], /selected: Some\(2\)/);
  assert.match(states[7], /results=\[1\]/);
  assert.match(states[8], /5 queued/);
  assert.match(states[11], /selected: Some\(4\)/);
  assert.match(states[13], /results=\[\]/);
  assert.doesNotMatch(states.at(-1), /popup slot|query=/);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks search structure, labels, and aliases", async () => {
    const file = join(temp, engine + "-search.tsx");
    const source = readFileSync("examples/search.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      const alias = source.replace("Command, CommandTrigger", "Command as Palette, CommandTrigger")
        .replace("<Command key=", "<Palette key=").replace("</Command>", "</Palette>")
        .replace('<CommandInput placeholder="Search actions…" />', "")
        .replace("<CommandEmpty>No matching actions</CommandEmpty>", "");
      writeFileSync(file, alias);
      assert.match((await t.build()).source, /command Quick actions\|Search…\|No results/);
      for (const [from, to, why] of [
        ["value={90}", "value={20}", /duplicate ComboboxItem/],
        ["value={90}", "value={project.value}", /decimal integer/],
        ["Search projects…", "Bad|label", /static search text/],
        ["No matching actions", "Bad|empty", /static search text/],
        ["<CommandContent>", "<CommandContent><CommandInput />", /expected CommandItem/],
        ["<ComboboxContent>", "<ComboboxContent><CommandItem onSelect={() => tasks.add(1)}>Wrong</CommandItem>", /only accepts ComboboxItem/],
        ["onSelect={() => tasks.set(0)}", "", /TS\d+/],
        ['<CommandTrigger>', '<CommandTrigger key="second">', /either Command or CommandTrigger/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });
}

test("collection pickers load SQLite rows, update favorites, and reopen by ID", async () => {
  const { source } = await translate("examples/picker.tsx", "tsgo");
  assert.equal((await translate("examples/picker.tsx", "tsrs")).source, source);
  const bytes = bundle(source);
  assert.match(bytes.toString(), /^RSH22 1 Reading desk/);
  const run = (...args) => inspect(bytes, "--data-dir", join(temp, "picker"), ...args).split("state 0").at(-1);
  assert.match(run("@book"), /results=\[\]/);
  assert.match(run("@load", "@book", "search:rcli"), /focused row id=105/);
  assert.match(run("@book", "search:rcli", "accept", "@star", "search:rcli", "accept"),
    /Building a Rust CLI +· +★.*Book ID · 105/s);
  assert.match(run("@book", "search:rcli", "accept"), /Building a Rust CLI +· +★/);
  assert.doesNotMatch(inspect(bytes), /Building a Rust CLI/);
});

test("projected labels search SQLite relations and dispatch the original row schema", async () => {
  const file = join(temp, "query-picker.tsx");
  const source = readFileSync("examples/planner.tsx", "utf8")
    .replace("App, Button,", "App, Button, Command, Combobox,")
    .replace("const order =", "const selected = signal(0);\nconst order =")
    .replace("</App>", `
      <Combobox key="choose" items={queue} labelKey="projectName" detailKey="title"
        bind={selected} filter={search} orderBy="projectName" direction={order} />
      <Command key="rename" items={queue} labelKey="projectName" detailKey="title"
        trigger="Retitle" orderBy="projectName" direction="asc"
        onSelect={task => requestRow("retitle", task.id, { title }, status)} />
      <Text>Selected {selected.value}</Text>
    </App>`);
  writeFileSync(file, source);
  const go = await translate(file, "tsgo");
  assert.equal((await translate(file, "tsrs")).source, go.source);
  const bytes = bundle(go.source);
  const run = (...args) => inspect(bytes, "--data-dir", join(temp, "picker-model"), ...args).split("state 0").at(-1);
  run("@project=Website", "@tag=Design", "@title=Mobile", "@add");
  run("@project=Launch", "@tag=Writing", "@title=Notes", "@add");
  assert.match(run("@ascending", "@choose", "accept"), /Launch +· +Notes.*Selected 2/s);
  assert.match(run("@search=writing", "@choose", "search:wst"), /results=\[\]/);
  assert.match(run("@title=Revised", "@rename", "search:wst", "accept"), /Ready/);
  assert.match(run("@choose", "search:wst", "accept"), /Website +· +Revised.*Selected 1/s);
});

for (const engine of ["tsgo", "tsrs"]) {
  test(engine + " checks picker fields, row IDs, and callback forms", async () => {
    const file = join(temp, engine + "-picker.tsx");
    const source = readFileSync("examples/picker.tsx", "utf8");
    const t = await createTranslator(file, engine);
    try {
      for (const [from, to, why] of [
        ['labelKey="title"', 'labelKey="typo"', /TS\d+/],
        ['detailKey="star"', 'detailKey="missing"', /TS\d+/],
        ['"favorite"', '"retitle"', /TS\d+/],
        ['book.id', 'selected.value', /TS\d+/],
        ['"Find a title…"', '"Find|titles"', /static picker text/],
        ['requestRow("favorite", book.id, status)', 'selected.set(book.id)', /expected item => requestRow/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  });
}

test("DataTable sorts SQLite rows numerically and keeps the selected source ID", async () => {
  const { source } = await translate("examples/table.tsx", "tsgo");
  assert.equal((await translate("examples/table.tsx", "tsrs")).source, source);
  const bytes = bundle(source);
  assert.match(bytes.toString(), /^RSH23 1 Library catalog/);
  const run = (...args) => inspect(bytes, "--data-dir", join(temp, "library-table"), ...args).split("state 0").at(-1);
  assert.match(run("@load"), /#104 .*Async Rust.*#105 .*Building a Rust CLI.*8 books/s);
  const page = run("@catalog:sort:pages");
  assert.match(page, /#107 .*96".*#108 .*112".*#103 .*120"/s);
  assert.doesNotMatch(page, /#104 \[/);
  assert.match(run("@catalog:sort:pages", "@catalog:scroll:2"), /#103 .*#104 .*312"/s);
  assert.match(run("@catalog:select:104", "@catalog:sort:pages"), /#104 \[x\].*Selected ID · 104/s);
  assert.match(run("@catalog:select:104", "@filter=Ivy"), /#105 .*#108 .*2 books.*Selected ID · 104/s);
  assert.match(run("@catalog:sort:pages", "@catalog:sort:pages"), /#104 .*312".*#101 .*248"/s);
  assert.match(run(), /#104 .*Async Rust.*#105 .*Building a Rust CLI/s);
});

test("DataTable accepts projected columns and both TSX engines check column definitions", async () => {
  const source = readFileSync("examples/planner.tsx", "utf8")
    .replace("App, Button,", "App, Button, DataTable,")
    .replace("const order =", "const selected = signal(0);\nconst order =")
    .replace("</App>", `<DataTable key="grid" items={queue} bind={selected} filter={search} visibleRows={4}
      columns={[{ key: "title", header: "Title", weight: 3 }, { key: "projectName", header: "Project" }]} />
    </App>`);
  for (const engine of ["tsgo", "tsrs"]) {
    const file = join(temp, engine + "-table.tsx");
    const t = await createTranslator(file, engine);
    try {
      writeFileSync(file, source);
      const bytes = bundle((await t.build()).source);
      const state = inspect(bytes, "@project=Zen", "@tag=Docs", "@title=Notes", "@add",
        "@project=Alpha", "@title=Icons", "@add", "@grid:sort:projectName", "@grid:select:1").split("@grid Table").at(-1);
      assert.match(state, /#2 \[ \] \["Icons", "Alpha"\].*#1 \[x\] \["Notes", "Zen"\]/s);
      for (const [from, to, why] of [
        ['key: "title"', 'key: "missing"', /TS\d+/],
        ['key: "title"', 'key: "projectName"', /duplicate table column/],
        ['header: "Title"', 'header: "A|B"', /column header/],
        ["weight: 3", "weight: 0", /column weight/],
        ['visibleRows={4}', 'visibleRows={33}', /visible rows/],
        ['bind={selected}', 'bind={search}', /TS\d+/],
        ['items={queue} bind', 'items={tasks} bind', /TS\d+/],
      ]) {
        writeFileSync(file, source.replace(from, to));
        await assert.rejects(t.build(), why);
      }
    } finally { t.close(); }
  }
});

test("paged TSX browses the same SQLite catalog with either TypeScript engine", async () => {
  const { source } = await translate("examples/paged.tsx", "tsgo");
  assert.equal((await translate("examples/paged.tsx", "tsrs")).source, source);
  const bytes = bundle(source.replace("|selected 8|", "|selected 2|"));
  assert.match(bytes.toString(), /^RSH24 .*\n[\s\S]*N G books filter\|selected 2\|/);
  const dir = join(temp, "paging");
  inspect(bundle((await translate("examples/table.tsx", "tsgo")).source), "--data-dir", dir, "@load");
  const [, initial, sorted, scrolled, selected, filtered] =
    inspect(bytes, "--data-dir", dir, "@catalog:sort:pages", "@catalog:scroll:6",
      "@catalog:select:107", "@filter=Ivy").split("state 0");
  assert.match(initial, /page 0\.\.2 of 8 \(2 resident\)/);
  assert.match(sorted, /#107 .*Native text input/);
  assert.match(scrolled, /page 6\.\.8 of 8/);
  assert.match(selected, /page 0\.\.2 of 8.*Selected ID · 107/s);
  assert.match(filtered, /Ivy Park.*Matches · 2.*Selected ID · 107/s);
  assert.doesNotMatch(filtered, /#107 /);
  const end = inspect(bytes, "--data-dir", dir, "@filter=Ivy", "@catalog:sort:pages",
    "@catalog:index:1").split("state 0").at(-1);
  assert.match(end, /#105 \[x\].*Selected ID · 105/s);
});

test("the two-column table in the localized guides compiles in the library explorer", async () => {
  const guide = readFileSync("docs/en-us/tsx.md", "utf8");
  const snippet = guide.match(/<DataTable[\s\S]*?\/>/)[0];
  const app = readFileSync("examples/paged.tsx", "utf8").replace(/<DataTable[\s\S]*?\/>/, snippet);
  const file = join(temp, "guide.tsx");
  writeFileSync(file, app);
  const { source } = await translate(file, "tsgo");
  assert.match(bundle(source).toString(), /N G books filter\|selected 8\|title! 4 Title\|pages! 1 Pages/);
});

test("index builds a reusable SQLite trigram index for the paged TSX catalog", async t => {
  const dir = join(temp, "indexed");
  const writer = bundle((await translate("examples/table.tsx", "tsgo")).source);
  inspect(writer, "--data-dir", dir, "@load");
  const bytes = bundle((await translate("examples/paged.tsx", "tsrs")).source);
  const file = join(temp, "indexed.rshb");
  writeFileSync(file, bytes);
  const build = spawnSync("target/headless/debug/rsh", ["index", file, "--data-dir", dir], { encoding: "utf8" });
  if (build.status !== 0 && build.stderr.includes("FTS5 trigram support is required")) {
    t.skip("SQLite has no FTS5 trigram tokenizer");
    return;
  }
  assert.equal(build.status, 0, build.stderr);
  assert.match(build.stdout, /FTS5 indexed 8 rows/);
  const [, initial, indexed, short] = inspect(bytes, "--data-dir", dir, "@filter=Ivy Park Building",
    "@filter=Iv").split("state 0");
  assert.doesNotMatch(initial, /search FTS5/);
  assert.match(indexed, /search FTS5 trigram.*#105 .*Matches · 1/s);
  assert.doesNotMatch(short, /search FTS5/);
  assert.match(short, /Native text input.*Matches · 3/s);
  inspect(writer, "--data-dir", dir, "@load");
  assert.match(inspect(bytes, "--data-dir", dir, "@filter=Ivy Park Building"),
    /search FTS5 trigram.*#105 .*Matches · 1/s);
});

test("paged TSX edits persist across launches and only direct columns can opt in", async () => {
  const app = readFileSync("examples/paged.tsx", "utf8");
  for (const engine of ["tsgo", "tsrs"]) {
    const file = join(temp, engine + "-cells.tsx");
    const t = await createTranslator(file, engine);
    try {
      for (const invalid of [
        app.replace('paging="sqlite"', ""),
        app.replace('header: "ID"', 'header: "ID", editable: true'),
      ]) {
        writeFileSync(file, invalid);
        await assert.rejects(t.build(), /editable columns require direct SQLite fields/);
      }
      for (const [from, to, why] of [
        ["maxLength: 120", "maxLength: 0", /maxLength must/],
        ["required: true", "min: 1", /column type/],
        ["min: 1", "required: true", /column type/],
        ["min: 1", "min: 10000", /minimum exceeds/],
        ["max: 5000", "max: 9223372036854775808", /signed 64-bit/],
        ["editable: true, required", "editable: false, required", /requires an editable column/],
      ]) {
        writeFileSync(file, app.replace(from,to));
        await assert.rejects(t.build(), why);
      }
      writeFileSync(file, app.replace('header: "ID"', 'header: "ID", editable: false'));
      const bytes = bundle((await t.build()).source);
      assert.match(bytes.toString(), /\|id 2 ID\|title!required,maxLength=120 6 Title\|author 3 Author\|pages!min=1,max=5000 2 Pages/);
      const dir = join(temp, engine + "-cells");
      inspect(bundle((await translate("examples/table.tsx", engine)).source), "--data-dir", dir, "@load");
      inspect(bytes, "--data-dir", dir, "@catalog:edit:105:title=資料庫 = SQLite", "@catalog:edit:105:pages=432");
      const result = inspect(bytes, "--data-dir", dir, "@filter=資料庫").split("state 0").at(-1);
      assert.match(result, /#105 .*資料庫 = SQLite.*432.*Matches · 1/s);
      // The sample was loaded in title order. ID 103 follows 101 in this window.
      const [, , pasted, undone, redone] = inspect(bytes, "--data-dir", dir,
        "@catalog:paste:101=Ocean Atlas\t286\nRiver Notes\t415", "undo", "redo").split("state 0");
      for (const state of [pasted, redone])
        assert.match(state, /#101 .*Ocean Atlas.*286.*#103 .*River Notes.*415/s);
      assert.doesNotMatch(undone, /Ocean Atlas|River Notes/);
      assert.match(inspect(bytes, "--data-dir", dir, "@filter=Ocean Atlas"), /#101 .*Matches · 1/s);
    } finally { t.close(); }
  }
});
