import { spawnSync } from "node:child_process";
import { basename } from "node:path";
import { createInterface } from "node:readline";
import { createTranslator } from "./frontend.mjs";

const [file, compiler, mode] = process.argv.slice(2);
async function compile(translator) {
  const { source, locations } = await translator.build();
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

let translator;
try {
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
