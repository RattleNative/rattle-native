import { spawnSync } from "node:child_process";
import { basename } from "node:path";
import { createInterface } from "node:readline";
import { createTranslator } from "./frontend.mjs";

const [file, compiler, ...options] = process.argv.slice(2);
const mode = options.find(arg => !arg.startsWith("--measure="));
const tool = options.find(arg => arg.startsWith("--measure="))?.slice("--measure=".length);

// Both palettes share metrics. Launch the drawing host once per distinct batch.
function measurements(path) {
  let previous, widths;
  return lines => {
    const input = lines.join("\n") + "\n";
    if (previous === input) return widths;
    const result = spawnSync(path, ["--measure"], { input, encoding: "utf8", timeout: 30000 });
    if (result.error) throw result.error;
    if (result.status !== 0) throw new Error(result.stderr.trim() || "label measurement failed");
    if (!/^(?:[0-9]+\n)+$/.test(result.stdout)) throw new Error("invalid label measurements");
    previous = input;
    widths = result.stdout.trimEnd().split("\n").map(Number);
    return widths;
  };
}

function compileSource({ source, locations }) {
  if (!compiler) return source;
  const result = spawnSync(compiler, [], { input: source, encoding: "utf8", maxBuffer: 5 * 1024 * 1024 });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(
      result.stderr.trim().replace(/^line (\d+):/m, (_, n) => (locations[n - 1] ?? file) + ":")
      || basename(compiler) + " failed",
    );
  }
  return result.stdout;
}

async function compile(translator) {
  const themePair = mode === "--theme-pair";
  const light = await translator.build({ themePair, measure: tool && measurements(tool) });
  const bundle = compileSource(light);
  if (!themePair) return bundle;
  if (!bundle.startsWith("RSH6 ")) throw new Error("--theme-pair requires a styled RSH6 app");
  const dark = compileSource(light.dark);
  if (Buffer.byteLength(bundle) + Buffer.byteLength(dark) > 4 * 1024 * 1024)
    throw new Error("theme pair exceeds 4 MiB");
  return bundle + dark;
}

let translator;
try {
  if (options.length !== Number(Boolean(mode)) + Number(Boolean(tool)) ||
      (mode && !["--theme-pair", "--worker"].includes(mode)))
    throw new Error("expected --theme-pair or --worker and optional --measure=PATH");
  translator = await createTranslator(file);
  if (mode === "--worker") {
    // One request at a time. Length framing keeps arbitrary UTF-8 and diagnostics intact.
    for await (const request of createInterface({ input: process.stdin })) {
      let status = "ok", body;
      try {
        body = await compile(translator);
      } catch (error) {
        status = "error";
        body = "Rattle Native TSX: " + error.message;
      }
      if (request === "watch") {
        const paths = translator.dependencies().join("\0");
        process.stdout.write(`deps ${Buffer.byteLength(paths)}\n` + paths);
      }
      process.stdout.write(`${status} ${Buffer.byteLength(body)}\n` + body);
    }
  } else {
    process.stdout.write(await compile(translator));
  }
} catch (error) {
  console.error("Rattle Native TSX: " + error.message);
  process.exitCode = 2;
} finally {
  translator?.close();
}
