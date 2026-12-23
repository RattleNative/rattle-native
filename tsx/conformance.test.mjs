import assert from "node:assert/strict";
import { test } from "node:test";
import { translate } from "./frontend.mjs";

// Check the inputs to rtnc even on hosts without a bootstrapped compiler.
for (const [file, fragments] of [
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
