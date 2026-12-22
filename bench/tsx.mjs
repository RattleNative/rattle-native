// Measure a fresh process, including Node startup and type checking, excluding Bazel and rendering.
import { execFileSync } from "node:child_process";
import { performance } from "node:perf_hooks";

for (const name of ["score-theme", "tailwind"]) {
  const engines = ["tsgo", "tsrs"];
  const timings = { tsgo: [], tsrs: [] };
  let reference;
  for (let i = 0; i < 9; i++) {
    for (const engine of engines) {
      const start = performance.now();
      const source = execFileSync(process.execPath, ["tsx/cli.mjs", "examples/" + name + ".tsx"], {
        env: { ...process.env, RTN_TS_ENGINE: engine },
        encoding: "utf8",
      });
      timings[engine].push(performance.now() - start);
      reference ??= source;
      if (reference !== source) throw new Error("different transpiler output for " + name);
    }
    engines.reverse();
  }
  for (const [engine, times] of Object.entries(timings)) {
    times.sort((a, b) => a - b);
    console.log(name, engine, "median", times[4].toFixed(1), "ms, range", times[0].toFixed(1), times[8].toFixed(1));
  }
}
