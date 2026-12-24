// Adapt Tailwind's resolved CSS declarations, never execute user CSS or plugins.
import { readFileSync } from "node:fs";
import { __unstable__loadDesignSystem } from "tailwindcss";
import { formatHex, parse } from "culori";

let system, theme;
export async function designSystem() {
  const css = readFileSync(new URL("./theme.css", import.meta.url), "utf8");
  if (theme === css) return system;
  system = await __unstable__loadDesignSystem(
    css,
    {
      async loadStylesheet(id, base) {
        if (id !== "tailwindcss") throw new Error("only the Tailwind stylesheet can be imported");
        const url = new URL(import.meta.resolve("tailwindcss/index.css"));
        return { path: url.pathname, base, content: readFileSync(url, "utf8") };
      },
    },
  );
  theme = css;
  return system;
}

const lengths = new Map(
  Object.entries({
    "font-size": "size",
    "border-radius": "radius",
    padding: "padding",
    gap: "gap",
    width: "width",
    height: "height",
    "min-width": "min-w",
    "max-width": "max-w",
    "min-height": "min-h",
    "max-height": "max-h",
  }),
);

function pixels(value) {
  const match = /^(?:calc\(([-.\d]+)(px|rem) \* ([.\d]+)\)|([.\d]+)(px|rem))$/.exec(value);
  if (!match) return;
  const px =
    Number(match[1] ?? match[4]) * Number(match[3] ?? 1) * ((match[2] ?? match[5]) === "rem" ? 16 : 1);
  if (Number.isInteger(px)) return String(px);
}

const colors = new Map([
  ["background-color", "bg"], ["color", "color"], ["border-color", "border"], ["accent-color", "accent"],
]);

function convert(property, value, hover, dark) {
  // Only a direct semantic variable can select a second color. Matching
  // already-resolved RGB would also recolor unrelated literal utilities.
  if (dark && colors.has(property)) {
    const variable = /^var\(--([\w-]+)\)$/.exec(value);
    if (variable) value = system.resolveThemeValue("--dark-" + variable[1]) ?? value;
  }
  value = value.replace(/var\((--[\w-]+)\)/g, (_, name) => system.resolveThemeValue(name) ?? "");
  if (hover && property !== "background-color") return;
  if (colors.has(property)) {
    const color = parse(value);
    if (color && (color.alpha ?? 1) === 1) {
      return [hover ? "hover" : colors.get(property), formatHex(color).toUpperCase()];
    }
  }
  if (property === "height" && value === "auto") return ["height", "auto"];
  if (property === "width" && value === "fit-content") return ["width", "fit-content"];
  if (lengths.has(property)) return [lengths.get(property), pixels(value)];
  if (property === "font-weight") {
    return [
      "weight",
      new Map([
        ["400", "normal"],
        ["500", "medium"],
        ["600", "semibold"],
        ["700", "bold"],
      ]).get(value),
    ];
  }
  const align = new Map([
    ["flex-start", "start"],
    ["flex-end", "end"],
    ["start", "start"],
    ["end", "end"],
    ["center", "center"],
  ]);
  if (property === "display" && ["grid", "none", "flex", "block"].includes(value)) return ["display", value];
  if (property === "grid-template-columns") {
    const columns = /^repeat\(([1-9]|1[0-2]), minmax\(0, 1fr\)\)$/.exec(value);
    if (columns) return ["grid-cols", columns[1]];
  }
  if (property === "grid-column") {
    if (value === "1 / -1") return ["col-span", "full"];
    const span = /^span ([1-9]|1[0-2]) \/ span \1$/.exec(value);
    if (span) return ["col-span", span[1]];
  }
  if (property === "flex" && value === "1") return ["flex", "1"];
  if (property === "flex-grow" && value === "1") return ["grow", "1"];
  if (property === "flex-shrink" && value === "0") return ["shrink", "0"];
  if (property === "flex-wrap" && ["wrap", "nowrap"].includes(value)) return ["flex-wrap", value];
  if (property === "text-align")
    return ["text-align", value === "left" ? "start" : value === "right" ? "end" : align.get(value)];
  if (property === "align-items") return ["align", align.get(value)];
  if (property === "justify-content")
    return ["justify", value === "space-between" ? "between" : align.get(value)];
}

export function utilities(className, dark = false) {
  const result = new Map();
  const classes = className.trim().split(/\s+/);
  const ast = system.candidatesToAst(classes);
  for (const [i, name] of classes.entries()) {
    const error = () => {
      throw new Error(`unsupported Tailwind utility "${name}"`);
    };
    const hover = name.startsWith("hover:");
    let rules = ast[i].filter((n) => n.name !== "@property");
    if (hover && rules.length === 1 && rules[0].name === "@media" && rules[0].params === "(hover: hover)") {
      rules = rules[0].nodes;
    }
    const prefix = name.startsWith("sm:") ? "sm:" : name.startsWith("md:") ? "md:" : "";
    if (prefix) {
      const query = prefix === "sm:" ? "(width >= 40rem)" : "(width >= 48rem)";
      if (rules.length !== 1 || rules[0].name !== "@media" || rules[0].params !== query) error();
      rules = rules[0].nodes;
    }
    const rule = rules[0];
    if (
      rules.length !== 1 ||
      rule.kind !== "rule" ||
      !rule.selector.startsWith(".") ||
      rule.selector !== "." + name.replace(/([^a-zA-Z0-9_-])/g, "\\$1") + (hover ? ":hover" : "")
    )
      error();
    // These are compound utilities. Accept only Tailwind's complete rule,
    // without enabling arbitrary overflow or display declarations.
    if (name === "truncate" || /^line-clamp-[1-6]$/.test(name)) {
      const count = name === "truncate" ? "1" : name.slice(-1);
      const expected = new Map(name === "truncate"
        ? [["overflow", "hidden"], ["text-overflow", "ellipsis"], ["white-space", "nowrap"]]
        : [["overflow", "hidden"], ["display", "-webkit-box"], ["-webkit-box-orient", "vertical"],
           ["-webkit-line-clamp", count]]);
      for (const d of rule.nodes) {
        if (d.kind !== "declaration" || d.important || expected.get(d.property) !== d.value) error();
        expected.delete(d.property);
      }
      if (expected.size) error();
      if (result.has("line-clamp")) throw new Error(`conflicting Tailwind utilities for line-clamp at "${name}"`);
      result.set("line-clamp", count);
      continue;
    }
    const hasSize = rule.nodes.some((d) => d.property === "font-size");
    let count = 0;
    for (const d of rule.nodes) {
      if (d.kind !== "declaration" || d.important) error();
      // Rattle Native owns line height. only accept Tailwind's implicit font-size companion.
      if (
        d.property === "--tw-font-weight" ||
        (hasSize && d.property === "line-height" && d.value.startsWith("var(--tw-leading,"))
      )
        continue;
      const [key, value] = convert(d.property, d.value, hover, dark) ?? [];
      if (!value) error();
      if (prefix && (value === "fit-content" || ![
        "display", "grid-cols", "col-span", "gap", "padding", "align", "justify", "flex-wrap",
        "width", "min-w", "max-w",
      ].includes(key))) error();
      const prop = prefix + key;
      if (result.has(prop)) throw new Error(`conflicting Tailwind utilities for ${prop} at "${name}"`);
      result.set(prop, value);
      count++;
    }
    if (!count) error();
  }
  if (result.has("flex") && result.has("grow")) throw new Error("conflicting Tailwind utilities flex-1 and grow");
  return result;
}
