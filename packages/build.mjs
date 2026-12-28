// Builds the npm type packages into target/npm and checks them as a consumer would.
// Usage: node packages/build.mjs   (or: npm run packages)
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "target", "npm");
const tsc = join(root, "node_modules", ".bin", "tsc");
const read = path => readFileSync(path, "utf8");

function run(args, cwd) {
  const result = spawnSync(tsc, args, { cwd, encoding: "utf8" });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    process.stderr.write(result.stdout + result.stderr);
    throw new Error(`tsc ${args.join(" ")} failed in ${cwd}`);
  }
}

function writeJson(path, value) {
  writeFileSync(path, JSON.stringify(value, null, 2) + "\n");
}

// Each package: files kept in packages/<name>, plus sources copied from the checkout.
const packages = {
  core: { "rsh.d.ts": "tsx/rsh.d.ts" },
  ui: { "ui.tsx": "tsx/ui.tsx" },
};

rmSync(out, { recursive: true, force: true });
for (const [name, sources] of Object.entries(packages)) {
  const dir = join(out, name);
  cpSync(join(root, "packages", name), dir, { recursive: true });
  cpSync(join(root, "LICENSE"), join(dir, "LICENSE"));
  for (const [file, source] of Object.entries(sources)) cpSync(join(root, source), join(dir, file));
}

const core = JSON.parse(read(join(out, "core", "package.json")));
const ui = JSON.parse(read(join(out, "ui", "package.json")));
assert.equal(ui.dependencies["@rattlenative/core"], `^${core.version}`,
  "@rattlenative/ui must depend on the @rattlenative/core version in packages/core");

// ui.d.ts: declarations emitted from ui.tsx. Its types refer to the "rsh" module that core declares.
const emit = join(out, ".emit");
mkdirSync(emit);
writeJson(join(emit, "tsconfig.json"), {
  compilerOptions: {
    target: "ES2022", lib: ["ES2022"], module: "ESNext", moduleResolution: "Bundler", jsx: "preserve",
    strict: true, types: [], declaration: true, emitDeclarationOnly: true, rootDir: join(out, "ui"), outDir: ".",
  },
  files: [join(out, "core", "rsh.d.ts"), join(out, "ui", "ui.tsx")],
});
run(["-p", "."], emit);
writeFileSync(join(out, "ui", "ui.d.ts"),
  `/// <reference types="@rattlenative/core" />\n${read(join(emit, "ui.d.ts"))}`);

// Consumer check: install copies of both packages in node_modules (not symlinks, which resolve
// from their real path), then type-check the README examples and every example app.
// tsx/commands.d.ts stands in for an app's generated bindings.
const check = join(out, ".check");
for (const name of Object.keys(packages)) {
  cpSync(join(out, name), join(check, "node_modules", "@rattlenative", name), { recursive: true });
}
cpSync(join(root, "examples"), join(check, "src", "examples"), { recursive: true });
cpSync(join(root, "tsx", "commands.d.ts"), join(check, "commands.d.ts"));
for (const name of Object.keys(packages)) {
  const blocks = read(join(out, name, "README.md")).match(/```tsx\n[\s\S]*?```/g) ?? [];
  assert.ok(blocks.length > 0, `packages/${name}/README.md has no tsx example`);
  blocks.forEach((block, i) => writeFileSync(join(check, "src", `${name}-readme-${i}.tsx`), block.slice(7, -3)));
}
for (const resolution of ["Bundler", "NodeNext"]) {
  writeJson(join(check, "tsconfig.json"), {
    compilerOptions: {
      target: "ES2022", lib: ["ES2022"], module: resolution === "Bundler" ? "ESNext" : "NodeNext",
      moduleResolution: resolution, jsx: "preserve", strict: true, noEmit: true, types: [],
      allowImportingTsExtensions: true,
    },
    include: ["src", "commands.d.ts"],
  });
  run(["-p", "."], check);
}

const examples = readdirSync(join(check, "src", "examples")).filter(file => file.endsWith(".tsx")).length;
console.log(`Built @rattlenative/core@${core.version} and @rattlenative/ui@${ui.version} in ${out}`);
console.log(`Checked ${examples} examples and the README examples with Bundler and NodeNext resolution.`);
