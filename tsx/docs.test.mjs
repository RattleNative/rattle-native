import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";

const locales = ["en-us", "es", "ja", "ko", "zh-cn", "zh-tw"];
const read = path => readFileSync(path, "utf8");
const links = text => Array.from(text.matchAll(/\]\(([^)]+)\)/g), match => match[1]);

for (const page of ["README.md", "tsx.md"]) {
  test(`all translations of ${page} link to the same topic and share working examples`, () => {
    const entry = page === "README.md" ? page : "docs/tsx.md";
    const files = locales.map(locale => join("docs", locale, page));
    function checkMenu(path) {
      const menu = read(path).split("\n")[2];
      assert.deepEqual(links(menu).map(url => join(dirname(path), url)), files, path);
    }
    checkMenu(entry);
    let reference;
    for (const path of files) {
      checkMenu(path);
      const text = read(path);
      const targets = links(text);
      for (const target of targets) {
        const [relative, anchor] = target.split("#");
        const file = relative ? join(dirname(path), relative) : path;
        assert.ok(statSync(file).isFile(), `${path} → ${target}`);
        if (anchor) {
          const headings = Array.from(read(file).matchAll(/^#{1,6} (.+)$/gm), match =>
            match[1].trim().toLowerCase().replace(/[^\p{L}\p{N} _-]/gu, "").replaceAll(" ", "-"));
          assert.ok(headings.includes(anchor), `${path} → ${target}`);
        }
      }
      const examples = text.match(/```[\s\S]*?```/g);
      const structure = { targets, examples, sections: text.match(/^## /gm).length };
      reference ??= structure;
      assert.deepEqual(structure, reference, path);
      if (page === "tsx.md") {
        assert.ok(examples.includes("```tsx\n" + read("examples/mirror.tsx") + "```"), path);
      }
    }
  });
}

test("the documentation index includes both guides for every locale", () => {
  const pages = locales.flatMap(locale => [locale + "/README.md", locale + "/tsx.md"]);
  assert.deepEqual(links(read("docs/README.md")), pages);
  assert.deepEqual(links(read("README.md")).filter(url => url.endsWith("/tsx.md") && url !== "docs/tsx.md"),
    locales.map(locale => "docs/" + locale + "/tsx.md"));
});
