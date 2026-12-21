import { dirname, resolve } from "node:path";
import { statSync } from "node:fs";
import { fileURLToPath } from "node:url";

export function isCore(name) {
  return name === "@rattlenative/core" || name === "rsh";
}

export function location(node) {
  const file = node.getSourceFile();
  const p = file.getLineAndCharacterOfPosition(node.getStart());
  return `${file.fileName}:${p.line + 1}:${p.character + 1}`;
}

export function fail(node, message) {
  throw new Error(location(node) + ": " + message);
}

// Visit each module once, dependencies first. Remember missing targets as well
// so a new file can repair a running dev session without editing its importer.
export function collectModules(program, entry, inputs, K, checkSyntax) {
  const modules = new Map();
  const visiting = new Set();

  function visit(path, from) {
    if (visiting.has(path)) fail(from, "circular component import: " + path);
    if (modules.has(path)) return modules.get(path);
    if (modules.size + visiting.size >= 64) fail(from, "at most 64 TSX files per app");
    visiting.add(path);
    inputs.set(path, undefined);
    if (statSync(path).size > 65536) throw new Error(path + ": expected TSX up to 64 KiB");
    const file = program.getSourceFile(path);
    if (!file) throw new Error("cannot parse " + path);
    inputs.set(path, file.text);
    checkSyntax(path);
    const mod = { file, imports: new Map(), exports: new Map() };
    for (const stmt of file.statements) {
      if (stmt.kind !== K.ImportDeclaration) continue;
      const spec = stmt.moduleSpecifier;
      const name = spec.text;
      const c = stmt.importClause;
      if (c?.name || c?.namedBindings?.kind !== K.NamedImports || stmt.attributes)
        fail(stmt, "use named imports from @rattlenative/core, @rattlenative/ui, or a relative TSX file");
      if (isCore(name)) {
        if (c.namedBindings.elements.some((e) => e.propertyName))
          fail(stmt, name + " imports cannot be renamed");
        continue;
      }
      const ui = name === "@rattlenative/ui" || name === "rsh/ui";
      if ((!ui && !/^\.\.?\//.test(name)) || /[\\\x00-\x1f]/.test(name))
        fail(spec, "expected a relative TSX module path");
      if (c.isTypeOnly || !c.namedBindings.elements.length || c.namedBindings.elements.some(e => e.isTypeOnly))
        fail(stmt, "import named components from TSX modules");
      const target = ui ? fileURLToPath(new URL("./ui.tsx", import.meta.url))
        : resolve(dirname(path), name.endsWith(".tsx") ? name : name + ".tsx");
      const resolved = program.getResolvedModuleFromModuleSpecifier(spec);
      if (!resolved) {
        inputs.set(target, undefined);
        fail(spec, "cannot resolve component module " + target);
      }
      if (resolved.resolvedFileName !== target)
        fail(spec, "expected a direct import of a .tsx file, got " + resolved.resolvedFileName);
      mod.imports.set(stmt, visit(target, spec));
    }
    visiting.delete(path);
    modules.set(path, mod);
    return mod;
  }

  visit(entry);
  return [...modules.values()];
}
