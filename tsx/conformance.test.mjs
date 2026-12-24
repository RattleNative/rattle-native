import assert from "node:assert/strict";
import { test } from "node:test";
import { createTranslator, translate } from "./frontend.mjs";

// Check the inputs to rtnc even on hosts without a bootstrapped compiler.
for (const [file, fragments] of [
  ["examples/session-grid.tsx", ["key schedule pagedTable sessions search|current 6", "minutes!min=1,max=1440"]],
  ["examples/book-grid.tsx", ["key catalog pagedTable books filter|selected 8", "pages!min=1,max=5000"]],
  ["examples/streams.tsx", ["style @all gap=8 overflow-y=auto", "style @results gap=8 overflow-y=auto",
    "key all list tasks", "key results list tasks query", "checkbox {item.text}"]],
  ["examples/inbox.tsx", ["style item padding=4 radius=14", "style @queue gap=12", "md:col-span=3",
    "key queue list tasks query", "key add button push tasks draft", "checkbox {item.text}"]],
  ["examples/shell.tsx", ["md:display=none", "display=none md:display=flex", "display=none sm:display=block",
    "md:col-span=2", "key reader button 1 Preview", "key read button 1 Preview"]],
  ["examples/grid.tsx", ["display=grid grid-cols=1 sm:grid-cols=2 md:grid-cols=3",
    "sm:col-span=full md:col-span=1", "md:col-span=2", "gap=8 sm:gap=12 md:gap=16"]],
  ["examples/flex.tsx", ["height=auto line-clamp=4", "flex=1", "width=80 shrink=0",
    "width=64 grow=1", "key note input note Where did you go?"]],
  ["examples/wrap.tsx", ["style @actions flex-wrap=wrap gap=8 align=center justify=end",
    "line-clamp=1", "line-clamp=2", "line-clamp=3", "key note input note Add a note"]],
  ["examples/controls.tsx", ["style @note bg=#FFFFFF color=#0F172A border=#DBE3ED",
    "style @title bg=#FFFFFF color=#0F172A border=#CBD5E1 radius=8 size=14 padding=10",
    "style @tips radius=8 size=12 weight=semibold", "style @preview radius=8 size=16 weight=semibold"]],
  ["examples/board.tsx", ["states 2", "key toggle button 1 Finish", "key toggle button 0 Reopen"]],
  ["examples/virtual-list.tsx", ["key tasks list tasks", "checkbox {item.text}", "button remove Remove"]],
  ["tests/conformance/tasks.tsx", ["key add button push tasks draft", "key tasks list tasks query"]],
  ["tests/conformance/paged.tsx", ["key catalog pagedTable books filter|selected 8", "|author 4 Author"]],
  ["tests/conformance/editable.tsx", ["|title!required,maxLength=120", "|pages!min=1,max=5000"]],
]) {
  test(`tsgo and tsrs agree on ${file}`, async () => {
    const go = await translate(file, "tsgo");
    const rust = await translate(file, "tsrs");
    assert.equal(rust.source, go.source);
    assert.deepEqual(rust.locations, go.locations);
    for (const fragment of fragments) assert.ok(go.source.includes(fragment), fragment);
  });
}

test("theme pairs preserve explicit RGB even when it matches a semantic color", async () => {
  const file = "examples/semantic.tsx";
  let reference;
  for (const engine of ["tsgo", "tsrs"]) {
    const t = await createTranslator(file, engine);
    try {
      const { dark, ...light } = await t.build({ themePair: true });
      assert.deepEqual(light, await t.build());
      assert.deepEqual(light.locations, dark.locations);
      assert.match(light.source, /style @clear bg=#0F766E color=#FFFFFF hover=#115E59/);
      assert.match(dark.source, /style @clear bg=#5EEAD4 color=#042F2E hover=#99F6E4/);
      assert.match(dark.source, /style @name bg=#10131E color=#F0F3FF border=#687590/);
      for (const variant of [light, dark])
        assert.match(variant.source, /style @swatch bg=#0F766E color=#FFFFFF/);
      reference ??= { light, dark };
      assert.deepEqual({ light, dark }, reference);
    } finally {
      t.close();
    }
  }
});

test("measured labels use final recipe metrics and numeric widths in both palettes", async () => {
  let reference;
  for (const engine of ["tsgo", "tsrs"]) {
    const t = await createTranslator("examples/layout.tsx", engine);
    try {
      await assert.rejects(t.build(), /w-fit requires --measure/);
      await assert.rejects(t.build({ measure: () => [] }), /wrong number/);
      await assert.rejects(t.build({ measure: () => [10, -1, 20] }), /invalid label measurement/);
      const result = await t.build({
        themePair: true,
        measure(lines) {
          assert.deepEqual(lines, ["12 bold Draft", "14 bold Preview note", "14 bold Edit"]);
          return [36, 92, 26];
        },
      });
      for (const { source } of [result, result.dark]) {
        assert.match(source, /style @status .*width=52\n/);
        assert.match(source, /style @preview .*width=112\n/);
        assert.match(source, /style @edit .*width=64 min-w=64/);
        assert.doesNotMatch(source, /fit-content|\[object Object\]/);
      }
      reference ??= result;
      assert.deepEqual(result, reference);
    } finally {
      t.close();
    }
  }
});
