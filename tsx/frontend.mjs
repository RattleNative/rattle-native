import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readFileSync, statSync } from "node:fs";
import { collectModules, fail, isCore, location } from "./modules.mjs";
import { designSystem, utilities } from "./tailwind.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));

export async function createTranslator(path, engine) {
  let setting = "TypeScript engine";
  if (engine === undefined) {
    setting = process.env.RTN_TS_ENGINE === undefined ? "RSH_TS_ENGINE" : "RTN_TS_ENGINE";
    engine = process.env[setting] ?? "tsgo";
  }
  if (!["tsgo", "tsrs"].includes(engine)) throw new Error(setting + " must be tsgo or tsrs");
  const pkg = engine === "tsgo" ? "typescript" : "tsrs";
  const { API, formatDiagnostics } = await import(pkg + "/sync");
  const ast = await import(pkg + "/ast");
  const source = resolve(path);
  const config = resolve(root, "tsconfig.json");
  const types = resolve(root, "tsx/rsh.d.ts");
  const bindings = resolve(root, "tsx/commands.d.ts");
  const rootFiles = [types, bindings, source];
  let api, snapshot, program, configText;
  let inputs = new Map();

  function close() {
    snapshot?.dispose();
    api?.close();
    snapshot = api = program = undefined;
  }

  async function build({ themePair = false, measure } = {}) {
    if (statSync(source).size > 65536) throw new Error("expected TSX up to 64 KiB");
    const settings = readFileSync(config, "utf8");
    const declarations = new Map([types, bindings].map(file => [file, readFileSync(file, "utf8")]));
    const changed = [];
    if (settings !== configText) close();
    if (snapshot) {
      for (const [file, previous] of inputs) {
        // Recreate the resolver after deletion or a failed lookup. Ordinary
        // edits share the existing program, including unchanged dependencies.
        const stat = statSync(file, { throwIfNoEntry: false });
        if (previous === undefined || !stat || stat.size > 65536) {
          close();
          break;
        }
        if ((declarations.get(file) ?? readFileSync(file, "utf8")) !== previous)
          changed.push(file);
      }
    }
    if (!snapshot) {
      api = new API({ cwd: root });
      try {
        const { options, errors } = api.parseConfigFile(config);
        if (errors?.length) throw new Error(formatDiagnostics(errors, api).trim());
        snapshot = api.createSnapshot({ createPrograms: [{ rootFiles, compilerOptions: options }] });
        program = snapshot.operation.createdPrograms[0];
        configText = settings;
      } catch (error) {
        close();
        throw error;
      }
    } else if (changed.length) {
      const previous = snapshot;
      snapshot = previous.update({ fileNotifications: { changed }, ensurePrograms: true });
      program = snapshot.getProgram(program.id);
      previous.dispose();
    }
    const previousInputs = inputs;
    inputs = declarations;
    function check(errors) {
      if (errors.length) throw new Error(formatDiagnostics(errors, api).trim());
    }
    let modules;
    try {
      check(program.getSyntacticDiagnostics(bindings));
      check(program.getSemanticDiagnostics(bindings));
      modules = collectModules(program, source, inputs, ast.SyntaxKind,
        (path) => check(program.getSyntacticDiagnostics(path)));
    } catch (error) {
      // A partial traversal may have skipped files already in the TS program.
      close();
      throw error;
    }
    try {
      for (const { file } of modules) check(program.getSemanticDiagnostics(file.fileName));
      if (modules.some(({ file }) => /className|styled/.test(file.text))) await designSystem();
      const commands = program.getSourceFile(bindings);
      const light = lower(modules, ast, commands, measure);
      if (!themePair) return light;
      // Reuse the checked AST. Each lowering resolves its own component recipes.
      for (const mod of modules) mod.exports.clear();
      return { ...light, dark: lower(modules, ast, commands, measure, true) };
    } finally {
      // Do not retain cached contents of files that can now change outside
      // the watch set. A later import must read them from disk again.
      if ([...previousInputs.keys()].some(path => !inputs.has(path))) close();
    }
  }
  function dependencies() {
    return [...inputs.keys()].filter(file => file !== types && file !== bindings && file !== source);
  }
  return { build, close, dependencies };
}

export async function translate(path, engine) {
  const translator = await createTranslator(path, engine);
  try {
    return await translator.build();
  } finally {
    translator.close();
  }
}

// Only explicit syntax is lowered. No eval, JSX runtime or user module loading.
function lower(modules, { SyntaxKind: K, NodeFlags }, bindings, measure, dark = false) {
  const declarations = [],
    components = [],
    view = [];
  const screens = new Map(),
    styles = new Map(),
    fits = new Map(),
    names = new Set(),
    signals = new Set(),
    lists = new Set(),
    collections = new Map(),
    members = new Set(),
    relations = new Map(),
    queries = new Map(),
    groups = new Map(),
    tokens = new Set();
  let file, definitions, title, activeScreen,
    scope,
    persistence,
    nextKey = 0;
  function id(n) {
    if (n?.kind !== K.Identifier || !/^[A-Za-z_]\w*$/.test(n.text)) fail(n ?? file, "expected a Rattle Native identifier");
    return n.text;
  }
  function literal(n) {
    if (n?.kind !== K.StringLiteral || /[\x00-\x1f\x7f]/.test(n.text))
      fail(n, "expected single-line string literal");
    return n.text;
  }
  function integer(n) {
    const raw = n.getText();
    if (!/^-?(0|[1-9]\d*)$/.test(raw)) fail(n, "expected decimal integer literal");
    return raw;
  }
  function unwrap(n) {
    while (n?.kind === K.ParenthesizedExpression) n = n.expression;
    return n;
  }
  function thunk(n) {
    if (n.kind !== K.ArrowFunction || n.parameters.length || n.modifiers?.length || n.body.kind === K.Block)
      fail(n, "expected a zero-argument arrow with one expression");
    return unwrap(n.body);
  }
  function call(n, count) {
    if (
      n.kind !== K.CallExpression ||
      n.questionDotToken ||
      n.arguments.length !== count ||
      n.arguments.some((a) => a.kind === K.SpreadElement)
    )
      fail(n, `expected call with ${count} argument(s)`);
    return n.arguments[0];
  }
  function reference(n) {
    const name = id(n);
    if (scope?.props.has(name)) return "$" + name;
    if (scope || !signals.has(name)) fail(n, "expected a local prop or previously declared signal");
    return name;
  }
  function listRef(n) {
    const name = id(n);
    if (scope ? scope.props.get(name) !== "list" : !lists.has(name))
      fail(n, "expected a list signal or ListSignal prop");
    return reference(n);
  }
  function value(n) {
    if (n.kind === K.Identifier && scope) return reference(n);
    if (n.kind !== K.PropertyAccessExpression || n.name.text !== "value" || n.questionDotToken)
      fail(n, "expected signal.value or a number prop");
    return reference(n.expression);
  }
  function scalar(n) {
    return n.kind === K.PropertyAccessExpression || n.kind === K.Identifier ? value(n) : integer(n);
  }
  function step(n) {
    if (n?.kind !== K.Identifier) return;
    if (n.text === "nextScreen") return "next";
    if (n.text === "previousScreen") return "prev";
  }
  function recordBindings(n, used) {
    if (n.kind !== K.ObjectLiteralExpression || !n.properties.length || n.properties.length > 16)
      fail(n, "expected a record with 1..16 signal bindings");
    return Array.from(n.properties, (p) => {
      if (p.kind !== K.PropertyAssignment && p.kind !== K.ShorthandPropertyAssignment)
        fail(p, "expected a named signal binding");
      const name = id(p.name);
      const signal = reference(p.kind === K.PropertyAssignment ? p.initializer : p.name);
      if (used.has(signal)) fail(p, "host signals must be distinct");
      used.add(signal);
      return name + ":" + signal;
    }).join(",");
  }
  function action(n) {
    if (scope) {
      if (n.kind !== K.Identifier || scope.props.get(n.text) !== "event")
        fail(n, "pass an Action prop to the component and use it as the handler");
      return reference(n);
    }
    const direct = step(n);
    if (direct) return direct;
    const body = thunk(n);
    const access = body.expression;
    if (body.kind === K.CallExpression && access.kind === K.Identifier) {
      if (["invoke", "request", "requestInsert"].includes(access.text)) {
        const target = call(body, 4);
        const command = literal(target);
        if (!/^[A-Za-z_][A-Za-z0-9_]{0,63}$/.test(command)) fail(target, "invalid host command");
        if (access.text !== "invoke") {
          const status = reference(body.arguments[3]);
          const used = new Set([status]);
          const input = recordBindings(body.arguments[1], used);
          if (access.text === "requestInsert") {
            const output = reference(body.arguments[2]);
            if (!collections.has(output)) fail(body.arguments[2], "insert needs a typed collection");
            if (used.has(output)) fail(body.arguments[2], "host signals must be distinct");
            return `requestInsert ${command} ${input} ${output} ${status}`;
          }
          // A request may read a model collection and publish its replacement.
          for (const member of members) used.delete(member);
          const output = recordBindings(body.arguments[2], used);
          return `request ${command} ${input} ${output} ${status}`;
        }
        const args = Array.from(body.arguments).slice(1).map(reference);
        if (new Set(args).size !== args.length) fail(body, "host signals must be distinct");
        return "invoke " + command + " " + args.join(" ");
      }
      if (access.text === "navigate") {
        const target = call(body, 1);
        const name = literal(target);
        if (!screens.has(name)) fail(target, "unknown screen " + JSON.stringify(name));
        return String(screens.get(name));
      }
      const move = step(access);
      if (move) {
        call(body, 0);
        return move;
      }
    }
    if (
      body.kind !== K.CallExpression ||
      access.kind !== K.PropertyAccessExpression ||
      access.questionDotToken
    )
      fail(body, "expected a signal write, list.push(draft), invoke or navigation action");
    const op = access.name.text;
    if (op === "push") return "push " + listRef(access.expression) + " " + reference(call(body, 1));
    if (!["add", "set", "clear"].includes(op)) fail(access, "unknown signal action");
    const arg = call(body, op === "clear" ? 0 : 1);
    return op + " " + reference(access.expression) + (arg ? " " + integer(arg) : "");
  }
  // Use the same declaration AST that checked the call. No JS value or
  // separate JSON schema is needed at runtime.
  function collectionColumns(arg) {
    const name = literal(arg);
    const module = bindings.statements.find(s => s.kind === K.ModuleDeclaration && s.name.text === "rsh");
    const records = module?.body.statements.find(s => s.kind === K.ModuleDeclaration && s.name.text === "Records");
    const record = records?.body.statements.find(s => s.kind === K.InterfaceDeclaration && s.name.text === name);
    if (!record) fail(arg, "unknown row record " + name);
    return Array.from(record.members, field => {
      if (field.kind !== K.PropertySignature || ![K.StringKeyword, K.NumberKeyword].includes(field.type?.kind))
        fail(field, "collection columns must be strings or numbers");
      return [id(field.name), field.type.kind === K.NumberKeyword ? "number" : "string"];
    });
  }

  // Inline a query into each consuming list. Projected values are read-only
  // and never become inputs to Rust handlers or columns in storage.
  function query(init) {
    const source = listRef(call(init, 2));
    const specs = properties(init.arguments[1]);
    if (!collections.has(source) || !specs.length || specs.length > 16)
      fail(init, "expected a typed collection and 1 to 16 lookups");
    const columns = [...collections.get(source).keys()];
    const projections = specs.map(([alias, expr]) => {
      if (!/^[A-Za-z_]\w{0,63}$/.test(alias) || columns.includes(alias) ||
          ["done", "toggle", "up", "down", "remove"].includes(alias))
        fail(expr, "invalid or duplicate lookup alias");
      const key = literal(call(expr, 3));
      if (id(expr.expression) !== "lookup") fail(expr, "expected lookup(key, target, field)");
      const target = listRef(expr.arguments[1]);
      const field = literal(expr.arguments[2]);
      if (relations.get(source + "." + key) !== target || !collections.get(target)?.has(field))
        fail(expr, "lookup must follow a declared model relation");
      columns.push(alias);
      return [alias, key, target, field].join(":");
    });
    return { source, columns, projections: projections.join(",") };
  }

  function aggregate(stmt, name, init) {
    const op = id(init.expression);
    const required = op === "count" ? 1 : 2;
    const input = call(init, init.arguments.length === required ? required : required + 1);
    const view = queries.get(id(input));
    const source = view?.source ?? listRef(input);
    const columns = view?.columns ?? [...(collections.get(source)?.keys() ?? [])];
    const key = op === "count" ? "-" : literal(init.arguments[1]);
    if (op !== "count" && !columns.includes(key)) fail(init, "unknown aggregate field");
    const options = init.arguments[required];
    let filter = "-", option = op === "groupBy" ? "-" : "all";
    if (options) {
      if (options.kind !== K.ObjectLiteralExpression) fail(options, "expected static aggregate options");
      for (const prop of options.properties) {
        if (![K.ShorthandPropertyAssignment, K.PropertyAssignment].includes(prop.kind))
          fail(prop, "expected a named aggregate option");
        const key = id(prop.name);
        const arg = prop.initializer ?? prop.name;
        if (key === "filter") filter = reference(arg);
        else if (key === "sum" && op === "groupBy") {
          option = literal(arg);
          if (!columns.includes(option)) fail(arg, "unknown sum field");
        } else if (key === "status" && op !== "groupBy") {
          option = literal(arg);
          if (!["all", "open", "done"].includes(option)) fail(arg, "invalid aggregate status");
        } else fail(prop, "unknown aggregate option");
      }
    }
    if (op === "groupBy") {
      const fields = ["key", "count", "open", "completed", "percent"];
      if (option !== "-") fields.push("sum");
      groups.set(name, fields);
    } else signals.add(name);
    declarations.push([stmt, ["aggregate", name, "=", op, source, filter, view?.projections ?? "-", key, option].join(" ")]);
  }

  function declaration(stmt) {
    const list = stmt.declarationList;
    if (!(list.flags & NodeFlags.Const) || list.declarations.length !== 1 || stmt.modifiers?.length)
      fail(stmt, "declare one const per statement");
    const d = list.declarations[0],
      name = id(d.name),
      init = d.initializer;
    if (!init) fail(d, "missing initializer");
    if (init.kind === K.CallExpression && ["count", "sum", "groupBy"].includes(init.expression.text))
      return aggregate(stmt, name, init);
    if (init.kind === K.CallExpression && init.expression.text === "query") {
      queries.set(name, query(init));
      return;
    }
    const arg = call(init, 1),
      fn = id(init.expression);
    let rhs;
    if (fn === "collection") {
      const columns = collectionColumns(arg);
      lists.add(name);
      signals.add(name);
      collections.set(name, new Map(columns));
      declarations.push([stmt, "signal " + name + " = collection " + literal(arg) + " " +
        columns.map(([k, t]) => k + ":" + t).join(",")]);
      return;
    }
    if (fn === "computed") {
      const b = thunk(arg);
      if (b.kind !== K.BinaryExpression || !["+", "-", "*", "/", "%"].includes(b.operatorToken.getText()))
        fail(b, "expected one integer operation per computed signal");
      const operand = (x) => (x.kind === K.PropertyAccessExpression ? value(x) : integer(x));
      rhs = operand(b.left) + " " + b.operatorToken.getText() + " " + operand(b.right);
    } else if (fn === "signal" && arg.kind === K.ArrayLiteralExpression) {
      if (arg.elements.length) fail(arg, "a list signal must start with []");
      lists.add(name);
      rhs = "[]";
    } else if (fn === "signal" || fn === "token") {
      if (arg.kind === K.StringLiteral) {
        const s = literal(arg);
        if (s.includes('"')) fail(arg, "double quotes are not supported in Rattle Native initializers");
        if (fn === "token" && !/^#[a-fA-F0-9]{6}$/.test(s)) fail(arg, "expected #RRGGBB");
        rhs = fn === "token" ? s : '"' + s + '"';
      } else rhs = integer(arg);
    } else fail(init, "expected signal, collection, query, count, sum, groupBy, computed or token");
    (fn === "token" ? tokens : signals).add(name);
    declarations.push([stmt, fn + " " + name + (fn === "token" ? " " : " = ") + rhs]);
  }

  function properties(n) {
    if (n.kind !== K.ObjectLiteralExpression) fail(n, "expected a static object");
    return n.properties.map((p) => {
      if (p.kind !== K.PropertyAssignment) fail(p, "expected an explicit property");
      return [p.name.kind === K.StringLiteral ? literal(p.name) : id(p.name), p.initializer];
    });
  }
  function addStyle(n, selector, props) {
    const rule = styles.get(selector) ?? { n, values: new Map() };
    for (const [k, v] of props) {
      // A keyed widget can recur on disjoint screens. It has one global
      // style in the bundle, so identical declarations need only one rule.
      if (activeScreen && rule.values.get(k) === v) continue;
      if (rule.values.has(k)) fail(n, "duplicate style " + selector + " " + k);
      rule.values.set(k, v);
    }
    styles.set(selector, rule);
  }
  function styleValues(n) {
    const classes = literal(n);
    try {
      return utilities(classes, dark);
    } catch (e) {
      fail(n, e.message);
    }
  }

  // A styled export is an alias for a primitive with static defaults.
  // Parse each layer separately, so a className can override a variant
  // without concealing conflicting utilities inside a single layer.
  function recipe(stmt, mod) {
    const list = stmt.declarationList;
    const d = list.declarations[0];
    if (stmt.modifiers?.length !== 1 || stmt.modifiers[0].kind !== K.ExportKeyword ||
        !(list.flags & NodeFlags.Const) || list.declarations.length !== 1 ||
        d.initializer?.expression?.text !== "styled" || d.initializer.expression.kind !== K.Identifier)
      fail(stmt, "component modules only support imports and function components or exported styled constants");
    const name = id(d.name);
    const tag = literal(call(d.initializer, 2));
    if (!["Column", "Row", "Text", "Button", "Input", "Progress", "Checkbox", ...overlays, ...dialogParts, "DropdownMenu", "Command", "Combobox"].includes(tag))
      fail(d, "unsupported styled primitive");
    if (name !== tag) componentName(d.name);
    const layers = new Map();
    for (const [layer, styles] of properties(d.initializer.arguments[1])) {
      if (layers.has(layer)) fail(styles, "duplicate style layer");
      if (layer === "base") layers.set(layer, styleValues(styles));
      else if (layer === "variant" || layer === "size") {
        const choices = new Map();
        for (const [choice, css] of properties(styles)) {
          if (choices.has(choice)) fail(css, "duplicate style choice");
          choices.set(choice, styleValues(css));
        }
        if (!choices.has("default")) fail(styles, "expected a default style");
        layers.set(layer, choices);
      } else fail(styles, "unsupported style layer " + layer);
    }
    if (!layers.has("base")) fail(d, "expected a base style");
    const def = { tag, layers };
    definitions.set(name, def);
    mod.exports.set(name, def);
  }

  function resolveStyle(def, take, css) {
    const props = new Map(def?.layers.get("base"));
    for (const layer of ["variant", "size"]) {
      const choices = def?.layers.get(layer);
      if (!choices) continue;
      const attr = take(layer);
      const selected = choices.get(attr ? literal(attr) : "default");
      if (!selected) fail(attr, "unknown " + layer);
      for (const [key, value] of selected) props.set(key, value);
    }
    if (css) for (const [key, value] of styleValues(css)) props.set(key, value);
    return props;
  }

  function theme(n) {
    const names = new Map(
      Object.entries({
        minWidth: "min-w",
        maxWidth: "max-w",
        minHeight: "min-h",
        maxHeight: "max-h",
        textAlign: "text-align",
        gridColumns: "grid-cols",
        columnSpan: "col-span",
        flexWrap: "flex-wrap",
        lineClamp: "line-clamp",
      }),
    );
    for (const [selector, obj] of properties(n)) {
      if (!/^(@[\w.-]+|[a-z]+)$/.test(selector)) fail(obj, "invalid selector");
      addStyle(
        obj,
        selector,
        properties(obj).map(([key, v]) => {
          let raw;
          if (v.kind === K.Identifier && tokens.has(v.text)) raw = "$" + v.text;
          else if (v.kind === K.StringLiteral) raw = literal(v);
          else raw = integer(v);
          if (key === "font") raw = raw.replaceAll(" ", "_");
          if (!/^[\w-]+$/.test(key) || !/^[#$]?[\w-]+$/.test(raw)) fail(v, "invalid style value");
          return [names.get(key) ?? key, raw];
        }),
      );
    }
  }

  function attributes(open) {
    const attrs = new Map();
    for (const a of open.attributes.properties) {
      if (a.kind !== K.JsxAttribute || !a.initializer) fail(a, "expected an explicit JSX attribute");
      const key = id(a.name);
      const expr = a.initializer.kind === K.JsxExpression ? a.initializer.expression : a.initializer;
      if (!expr || attrs.has(key)) fail(a, "empty or duplicate attribute");
      attrs.set(key, expr);
    }
    return attrs;
  }
  function dataSource(open, take, explicitFilter) {
    const input = take("items", true);
    const view = !scope && queries.get(id(input));
    const grouped = !scope && groups.get(id(input));
    const items = grouped ? id(input) : view?.source ?? listRef(input);
    const columns = view?.columns ?? [...(collections.get(items)?.keys() ?? ["text", "id"])];
    const filter = take("filter"), order = take("orderBy"), direction = take("direction");
    if (grouped && (filter || order || direction)) fail(open, "apply filters in groupBy");
    if (direction && !order) fail(direction, "direction requires orderBy");
    let header = items + (filter ? " " + reference(filter) : explicitFilter ? " -" : "");
    if (view || order) {
      const key = order ? literal(order) : "-";
      if (!collections.has(items) || (order && !columns.includes(key))) fail(open, "unknown sort key");
      const dir = !direction ? (order ? "asc" : "-") :
        direction.kind === K.StringLiteral ? literal(direction) : "@" + reference(direction);
      header = [items, filter ? reference(filter) : "-", view?.projections ?? "-", key, dir].join(" ");
    }
    return { items, grouped, columns, header };
  }
  function dataTable(open, take) {
    if (scope) fail(open, "DataTable needs a collection or query in the app tree");
    const { items, columns, header } = dataSource(open, take, true);
    if (!collections.has(items)) fail(open, "DataTable expects a typed collection or query");
    const signal = reference(take("bind", true));
    const size = take("visibleRows");
    const visible = size ? Number(integer(size)) : 8;
    if (visible < 1 || visible > 32) fail(size, "expected 1 to 32 visible rows");
    const paging = take("paging");
    const specs = take("columns", true);
    if (specs.kind !== K.ArrayLiteralExpression || !specs.elements.length || specs.elements.length > 16)
      fail(specs, "expected 1 to 16 inline table columns");
    const seen = new Set();
    const cells = Array.from(specs.elements, spec => {
      const props = new Map(properties(spec));
      if (!props.has("key") || !props.has("header") ||
          [...props.keys()].some(k => !["key", "header", "weight", "editable", "required", "maxLength", "min", "max"].includes(k)))
        fail(spec, "expected key, header and optional weight, editable or validation rules");
      const key = literal(props.get("key"));
      const label = literal(props.get("header")).trim();
      const weight = props.has("weight") ? Number(integer(props.get("weight"))) : 1;
      if (!columns.includes(key) || seen.has(key)) fail(spec, "unknown or duplicate table column");
      if (!label || label.includes("|")) fail(spec, "expected a nonempty column header without |");
      if (weight < 1 || weight > 100) fail(spec, "expected column weight from 1 to 100");
      const flag = props.get("editable");
      if (flag && ![K.TrueKeyword, K.FalseKeyword].includes(flag.kind))
        fail(flag, "editable must be a literal boolean");
      const editable = flag?.kind === K.TrueKeyword;
      if (editable && (!paging || key === "id" || !collections.get(items).has(key)))
        fail(spec, "editable columns require direct SQLite fields other than id");
      const rules = [];
      const numeric = collections.get(items).get(key) === "number";
      for (const name of ["required", "maxLength", "min", "max"]) {
        const rule = props.get(name);
        if (!rule) continue;
        if (!editable) fail(rule, "validation requires an editable column");
        if (numeric !== (name === "min" || name === "max"))
          fail(rule, "validation rule does not match column type");
        if (name === "required") {
          if (![K.TrueKeyword, K.FalseKeyword].includes(rule.kind)) fail(rule, "required must be a literal boolean");
          if (rule.kind === K.TrueKeyword) rules.push(name);
          continue;
        }
        const n = BigInt(integer(rule));
        if (name === "maxLength" && (n < 1n || n > 512n)) fail(rule, "maxLength must be between 1 and 512");
        if (n < -(1n << 63n) || n >= (1n << 63n)) fail(rule, "expected a signed 64-bit integer");
        rules.push(name + "=" + n);
      }
      if (props.has("min") && props.has("max") && BigInt(integer(props.get("min"))) > BigInt(integer(props.get("max"))))
        fail(spec, "minimum exceeds maximum");
      seen.add(key);
      return [editable ? key + "!" + rules.join(",") : key, weight, label].join(" ");
    });
    if (paging && literal(paging) !== "sqlite") fail(paging, "expected sqlite paging");
    return (paging ? "pagedTable " : "table ") + [header, signal + " " + visible, ...cells].join("|");
  }
  function dataPicker(open, tag, take, children) {
    if (scope || children.some(isContent)) fail(open, "data pickers need a top-level collection or query and no children");
    const { items, columns, header } = dataSource(open, take, true);
    const fields = [literal(take("labelKey", true))];
    const detail = take("detailKey");
    if (detail) fields.push(literal(detail));
    if (!collections.has(items) || fields.some(key => !columns.includes(key)))
      fail(open, "expected a collection or query field");
    function label(key, fallback) {
      const node = take(key, !fallback);
      const text = node ? literal(node).trim() : fallback;
      if (!text || text.includes("|")) fail(open, "expected static picker text without |");
      return text;
    }
    const combo = tag === "Combobox";
    const trigger = combo ? label("placeholder", "Choose…") : label("trigger");
    let action;
    if (combo) action = "bind " + reference(take("bind", true));
    else {
      const fn = take("onSelect", true);
      const body = unwrap(fn.body);
      if (fn.kind !== K.ArrowFunction || fn.parameters.length !== 1 || fn.modifiers?.length ||
          fn.typeParameters || fn.parameters[0].initializer || fn.parameters[0].dotDotDotToken ||
          fn.parameters[0].questionToken || body?.kind !== K.CallExpression ||
          body.expression.kind !== K.Identifier || body.expression.text !== "requestRow")
        fail(fn, "expected item => requestRow(name, item.id, ..., status)");
      action = rowRequest(body, { name: id(fn.parameters[0].name), source: items, commands: new Set() });
    }
    return "pick " + [header, fields.join(","), trigger, label("searchPlaceholder", "Search…"), label("empty", "No results"), action].join("|");
  }
  // The lambda is syntax for one row template. Its parameter is local to the
  // template and always maps to the DSL's item, regardless of its TSX name.
  function rowTemplate(children, open) {
    const content = children.filter(isContent);
    const fn = unwrap(content[0]?.expression);
    if (
      content.length !== 1 || content[0].kind !== K.JsxExpression ||
      fn?.kind !== K.ArrowFunction || fn.parameters.length !== 1 ||
      fn.modifiers?.length || fn.typeParameters || fn.body.kind === K.Block
    )
      fail(open, "List expects one row expression, e.g. {item => <Text>{item.text}</Text>}");
    const param = fn.parameters[0];
    if (param.initializer || param.dotDotDotToken || param.questionToken)
      fail(param, "expected one row parameter without defaults");
    return { item: id(param.name), body: fn.body };
  }
  function member(n, item, allowed) {
    if (
      n.kind !== K.PropertyAccessExpression || n.questionDotToken ||
      n.expression.kind !== K.Identifier || n.expression.text !== item ||
      !allowed.includes(n.name.text)
    )
      fail(n, "expected a row member on " + item + " (" + allowed.join(", ") + ")");
    return n.name.text;
  }
  function rowRequest(body, item) {
    if (!item.source || scope) fail(body, "requestRow requires a typed collection");
    const extra = body.arguments.length === 4;
    const name = literal(call(body, extra ? 4 : 3));
    if (!/^[A-Za-z_]\w{0,63}$/.test(name)) fail(body, "invalid row command");
    member(body.arguments[1], item.name, ["id"]);
    if (item.commands.has(name)) fail(body, "duplicate row command");
    item.commands.add(name);
    const status = reference(body.arguments[extra ? 3 : 2]);
    const input = extra ? recordBindings(body.arguments[2], new Set([status, item.source])) : "-";
    return `requestRow ${name} ${input} ${status}`;
  }
  function rowAction(n, item) {
    if (n.kind === K.ArrowFunction) {
      const body = thunk(n);
      if (body.kind === K.CallExpression && body.expression.kind === K.Identifier && body.expression.text === "requestRow") {
        return rowRequest(body, item);
      }
      call(body, 0);
      n = body.expression;
    }
    return member(n, item.name, ["up", "down", "toggle", "remove"]);
  }
  function isContent(child) {
    if (child.kind === K.JsxText) return !!child.text.trim();
    return child.kind !== K.JsxExpression || !!child.expression;
  }
  function text(children, node, tag, item) {
    const button = tag === "Button" || (tag === "Checkbox" && !item);
    let dynamic = false;
    const parts = children.map((child) => {
      if (child.kind === K.JsxText) {
        if (/&(#\d+|\w+);/.test(child.text)) fail(child, "use literal Unicode instead of JSX entities");
        return child.text.replace(/\s*\r?\n\s*/g, " ");
      }
      const n = child.expression;
      if (child.kind !== K.JsxExpression || !n) fail(child, "expected plain text or signal interpolation");
      if (n.kind === K.StringLiteral) return literal(n);
      if (item) {
        if (button) fail(n, "row button labels must be static");
        dynamic = true;
        return "{item." + member(n, item.name, item.fields) + "}";
      }
      if (scope && n.kind === K.Identifier && scope.props.get(n.text) === "text") {
        if (children.length !== 1) fail(n, "a text prop must be the whole label");
        return reference(n);
      }
      if (button) fail(n, tag.toLowerCase() + " labels must be static");
      dynamic = true;
      if (n.kind === K.PropertyAccessExpression && !n.questionDotToken && ["open", "done"].includes(n.name.text))
        return "{" + listRef(n.expression) + "." + n.name.text + "}";
      return "{" + value(n) + "}";
    });
    const label = parts.join("").trim();
    if (!label) fail(node, "missing label");
    if (
      dynamic &&
      children.some(
        (child, i) =>
          (child.kind === K.JsxText || child.expression?.kind === K.StringLiteral) && /[{}]/.test(parts[i]),
      )
    )
      fail(node, "literal braces cannot appear in a binding");
    if (tag === "Checkbox" && item) {
      if (!dynamic) fail(node, "Checkbox needs a row field in its label");
      return "checkbox " + label;
    }
    return (button ? "" : dynamic ? "bind " : "text ") + label;
  }

  // Collect destinations before lowering handlers, including handlers in a
  // shared sidebar that precedes every screen. Names may recur in other slots.
  function collectScreens(n, depth = 0) {
    n = unwrap(n);
    if (depth > 18) fail(n, "JSX tree too deep");
    if (n.kind !== K.JsxElement) return;
    const open = n.openingElement;
    const tag = definitions.get(open.tagName.text)?.tag ?? open.tagName.text;
    if (tag === "Screen") {
      const attr = attributes(open).get("name");
      if (!attr) fail(open, "missing screen name");
      const name = literal(attr);
      if (!/^[A-Za-z0-9_-]+$/.test(name)) fail(attr, "invalid screen name");
      if (!screens.has(name)) screens.set(name, screens.size);
      if (screens.size > 128) fail(attr, "at most 128 screens");
    } else if (["App", "Row", "Column"].includes(tag)) {
      for (const child of n.children) collectScreens(child, depth + 1);
    }
  }

  function bindStyle(n, key, props) {
    if (scope) scope.styles.push({ n, key, props });
    else addStyle(n, "@" + key, props);
  }
  const overlays = ["Dialog", "Popover", "Tooltip", "Select"];
  function overlay(tag, take) {
    function field(n) {
      const label = literal(n).trim();
      if (!label || label.includes("|")) fail(n, "overlay text must be nonempty and cannot contain |");
      return label;
    }
    const prop = (name, fallback) => {
      const attr = take(name, fallback === undefined);
      return attr ? field(attr) : fallback;
    };
    if (tag === "Select") {
      const signal = reference(take("bind", true));
      const choices = take("options", true);
      if (choices.kind !== K.ArrayLiteralExpression || !choices.elements.length || choices.elements.length > 32)
        fail(choices, "expected 1 to 32 literal options");
      return "select " + [signal, ...choices.elements.map(field)].join("|");
    }
    const trigger = prop("trigger");
    if (tag === "Tooltip")
      return "tooltip " + action(take("onClick", true)) + " " + trigger + "|" + prop("content");
    const labels = [trigger, prop("title"), prop("description")];
    if (tag === "Popover") return "popover " + labels.join("|");
    labels.push(prop("cancel", "Cancel"), prop("confirm", "Confirm"));
    return "dialog " + action(take("onConfirm", true)) + " " + labels.join("|");
  }

  const dialogParts = ["DialogTrigger", "DialogContent", "DialogTitle", "DialogDescription", "DialogClose"];
  // These parts describe a single native popup. They are never standalone nodes.
  const menuParts = [
    "CommandTrigger", "CommandContent", "CommandInput", "CommandEmpty", "CommandItem",
    "ComboboxTrigger", "ComboboxContent", "ComboboxInput", "ComboboxEmpty", "ComboboxItem",
    "SelectTrigger", "SelectValue", "SelectContent", "SelectItem",
    "DropdownMenuTrigger", "DropdownMenuContent", "DropdownMenuItem", "DropdownMenuSeparator"];
  function partTag(part) {
    const name = (part?.openingElement ?? part)?.tagName?.text;
    return definitions.get(name)?.tag ?? name;
  }
  function partAttrs(part, allowed = []) {
    const attrs = attributes(part.openingElement ?? part);
    for (const key of attrs.keys()) {
      if (!allowed.includes(key)) fail(part, "unsupported " + partTag(part) + " attribute " + key);
    }
    return attrs;
  }
  function searchParts(kind, content) {
    const entries = content.children.filter(isContent);
    let prompt = "Search…", empty = "No results";
    if (partTag(entries[0]) === kind + "Input") {
      const input = entries.shift();
      const placeholder = partAttrs(input, ["placeholder"]).get("placeholder");
      if (input.children?.some(isContent)) fail(input, "search input cannot have children");
      if (placeholder) prompt = literal(placeholder).trim();
    }
    if (partTag(entries[0]) === kind + "Empty") {
      const message = entries.shift();
      partAttrs(message);
      empty = text(message.children ?? [], message, "Button");
    }
    if (!prompt || prompt.includes("|") || empty.includes("|") || (scope && empty.startsWith("$")))
      fail(content, "expected static search text without |");
    if (!entries.length) fail(content, "expected at least one " + kind + "Item");
    return { entries, search: [prompt, empty] };
  }

  function compoundParts(kind, children, parent) {
    const parts = children.filter(isContent).map(unwrap);
    if (parts.length !== 2 || partTag(parts[0]) !== kind + "Trigger" || partTag(parts[1]) !== kind + "Content")
      fail(parent, kind + " expects one " + kind + "Trigger followed by one " + kind + "Content");
    const [trigger, content] = parts;
    if (!content.children?.some(isContent)) fail(content, "empty " + kind + "Content");
    if (kind !== "Dialog") partAttrs(content);
    const open = trigger.openingElement ?? trigger;
    const attrs = attributes(open);
    const take = (key) => {
      const value = attrs.get(key);
      attrs.delete(key);
      return value;
    };
    const key = take("key");
    const props = resolveStyle(kind === "Dialog" ? definitions.get(id(open.tagName)) : undefined, take, take("className"));
    const placeholderAttr = kind === "Combobox" && take("placeholder");
    if (attrs.size) fail(open, "unsupported trigger attribute");
    if (kind === "Combobox" || kind === "Command") {
      const parts = searchParts(kind, content);
      if (kind === "Combobox") {
        const placeholder = placeholderAttr ? literal(placeholderAttr).trim() : "Choose…";
        if (!placeholder || placeholder.includes("|") || trigger.children?.some(isContent))
          fail(trigger, "ComboboxTrigger expects a static placeholder without |");
        return { key, props, placeholder, ...parts };
      }
      const label = text(trigger.children ?? [], trigger, "Button");
      if (label.includes("|")) fail(trigger, "command trigger cannot contain |");
      return { key, props, label, ...parts };
    }
    if (kind !== "Select")
      return { key, props, label: text(trigger.children ?? [], trigger, "Button"), content };
    const values = (trigger.children ?? []).filter(isContent);
    let placeholder = "Choose…";
    if (values.length) {
      const value = values[0];
      if (values.length !== 1 || partTag(value) !== "SelectValue" || value.children?.some(isContent))
        fail(trigger, "SelectTrigger accepts one SelectValue");
      const attr = partAttrs(value, ["placeholder"]).get("placeholder");
      if (attr) placeholder = literal(attr).trim();
    }
    if (!placeholder || placeholder.includes("|")) fail(trigger, "invalid SelectValue placeholder");
    return { key, props, placeholder, content };
  }

  function choices(parts, signal) {
    const entries = parts.entries ?? parts.content.children.filter(isContent);
    const kind = parts.search ? "Combobox" : "Select";
    if (entries.length > 32) fail(entries[32], "expected 1 to 32 " + kind + "Item elements");
    const fields = [signal, parts.placeholder, ...(parts.search ?? [])];
    const seen = new Set();
    for (const item of entries) {
      if (partTag(item) !== kind + "Item") fail(item, kind + "Content only accepts " + kind + "Item");
      const value = partAttrs(item, ["value"]).get("value");
      if (!value) fail(item, "missing " + kind + "Item value");
      const number = BigInt(integer(value));
      if (BigInt.asIntN(64, number) !== number) fail(value, kind + "Item value outside i64");
      if (seen.has(number)) fail(value, "duplicate " + kind + "Item value");
      seen.add(number);
      const label = text(item.children ?? [], item, "Button");
      if (label.includes("|") || (scope && label.startsWith("$"))) fail(item, "expected static option text without |");
      fields.push(number.toString(), label);
    }
    return (parts.search ? "combo " : "choices ") + fields.join("|");
  }

  function element(n, lines, depth, rootNode = false, item = undefined, part = undefined, scroll = undefined) {
    n = unwrap(n);
    if (depth > 18) fail(n, "JSX tree too deep");
    if (![K.JsxElement, K.JsxSelfClosingElement].includes(n.kind)) fail(n, "expected static JSX element");
    const open = n.openingElement ?? n,
      name = id(open.tagName),
      definition = definitions.get(name),
      styled = definition?.layers ? definition : undefined,
      tag = definition?.tag ?? name;
    const attrs = attributes(open),
      children = n.children ?? [];
    const take = (k, required = false) => {
      const expr = attrs.get(k);
      if (required && !expr) fail(open, "missing " + k);
      attrs.delete(k);
      return expr;
    };
    if (tag === "ScrollArea") {
      const content = children.filter(isContent);
      const child = partTag(content[0]);
      if (rootNode || item || part || content.length !== 1 || !["List", "DataTable"].includes(child))
        fail(open, "ScrollArea requires a single List child or a paged DataTable");
      const key = take("key"), css = take("className");
      const size = css ? styleValues(css) : new Map();
      if (attrs.size || size.size > 1 || (size.size && size.get("flex") !== "1" &&
          !/^[1-9]\d*$/.test(size.get("height"))))
        fail(open, "ScrollArea accepts flex-1 or one fixed height");
      // A paged table already has a viewport in RSH24. Preserve the table
      // record and its key without adding a layout node or a style record.
      if (child === "DataTable" && size.has("height"))
        fail(open, "set visibleRows on a paged DataTable instead of a fixed height");
      element(content[0], lines, depth, false, undefined, undefined, { key, height: size.get("height") });
      return;
    }
    if (tag === "Screen") {
      if (rootNode || scope || item || activeScreen)
        fail(open, "Screen must be in the App tree, outside other screens and list templates");
      const name = literal(take("name", true));
      if (attrs.size) fail(open, "Screen only accepts name and children");
      const content = children.filter(isContent);
      if (!content.length) fail(open, "empty Screen");
      // Prefix each direct child once. The native compiler propagates the
      // state to descendants, component expansions and list templates.
      if (!screens.has(name)) fail(open, "Screen must be inside App, Row or Column");
      activeScreen = { index: screens.get(name), depth };
      for (const child of content) element(child, lines, depth);
      activeScreen = undefined;
      return;
    }
    if (tag === "DialogTrigger" || (tag === "DialogContent" && part !== "content"))
      fail(open, tag + " must be a direct child of Dialog");
    if (menuParts.includes(tag) && !(["DropdownMenuItem", "CommandItem"].includes(tag) && part))
      fail(open, tag + " must be inside its matching popup");
    const picker = (tag === "Command" || tag === "Combobox") && attrs.has("items");
    const parts = (!picker && ["DropdownMenu", "Command", "Combobox"].includes(tag)) || (["Dialog", "Select"].includes(tag) && children.some(isContent))
      ? compoundParts(tag, children, open) : undefined;
    if (parts?.key && attrs.has("key")) fail(open, "give either " + tag + " or " + tag + "Trigger a key");
    if (scroll?.key && attrs.has("key")) fail(open, "give either ScrollArea or " + tag + " a key");
    const keyNode = take("key") ?? parts?.key ?? scroll?.key,
      css = take("className");
    if (item) {
      if (styled) fail(open, "styled components cannot be used inside list templates");
      if (item.grouped && ["Checkbox", "Button"].includes(tag)) fail(open, "grouped lists are read-only");
      if (keyNode || css) fail(open, "list template nodes cannot have key or className, style List or theme.item");
      if (!["Row", "Column", "Text", "Checkbox", "Button"].includes(tag))
        fail(open, "unsupported element inside a list template");
    } else if (tag === "Checkbox" && !attrs.has("bind")) fail(open, "Checkbox is only available in a List template unless bound to a NumberSignal");
    let key = keyNode ? literal(keyNode) : "";
    if (keyNode && !/^[\w-]+$/.test(key)) fail(keyNode, "invalid Rattle Native key");
    if (scroll && tag === "DataTable" && !attrs.has("paging"))
      fail(open, "ScrollArea requires a SQLite paged DataTable");
    if (css || styled || parts?.props.size || (scroll && tag === "List")) {
      const props = resolveStyle(styled, take, css);
      if (scroll && tag === "List") {
        if (props.has("height")) fail(open, "set height on ScrollArea");
        props.set("overflow-y", "auto");
        if (scroll.height) props.set("height", scroll.height);
      }
      if (parts) for (const [k, v] of parts.props) props.set(k, v);
      if (props.get("height") === "auto" && tag !== "Text") fail(open, "h-auto requires Text");
      if (props.has("line-clamp") && tag !== "Text") fail(open, "line-clamp requires Text");
      for (const name of props.keys()) {
        const prop = name.replace(/^(sm|md):/, "");
        if (prop === "flex-wrap" && tag !== "Row") fail(open, "flex-wrap requires a Row");
        if (((prop === "display" && ["grid", "flex"].includes(props.get(name)))
            || prop === "grid-cols" || (name !== prop && prop === "padding"))
            && !["Row", "Column"].includes(tag)) fail(open, "grid, flex and responsive padding require a Row or Column");
      }
      if (props.get("width") === "fit-content") {
        if (!["Button", "Text"].includes(tag) || children.some(c =>
          c.kind !== K.JsxText && c.expression?.kind !== K.StringLiteral))
          fail(open, "w-fit requires a literal Button or Text label");
        const raw = text(children, n, tag);
        const label = tag === "Text" ? raw.slice("text ".length) : raw;
        // Intern equal declarations for a key reused on disjoint screens.
        const id = tag + ":" + label;
        if (!fits.has(id)) fits.set(id, { label, role: tag.toLowerCase() });
        props.set("width", fits.get(id));
      }
      if (tag === "App") addStyle(css, "panel", props);
      else {
        if (!key && !(scope && depth === 0)) key = "__tw" + ++nextKey;
        bindStyle(css ?? open, key, props);
      }
    }
    const at = activeScreen?.depth === depth ? "at " + activeScreen.index + " " : "";
    const emit = (s) => lines.push([open, "  ".repeat(depth) + at + (key ? "key " + key + " " : "") + s]);
    if (rootNode !== (tag === "App")) fail(open, "export default must be a single App");
    if (picker) {
      emit(dataPicker(open, tag, take, children));
    } else if (parts && (tag === "Select" || tag === "Combobox")) {
      emit(choices(parts, reference(take("bind", true))));
    } else if (tag === "DropdownMenu" || tag === "Command") {
      emit(tag === "Command" ? "command " + [parts.label, ...parts.search].join("|") : "menu " + parts.label);
      let count = 0, divided = false;
      for (const child of parts.entries ?? parts.content.children.filter(isContent)) {
        if (tag === "DropdownMenu" && partTag(child) === "DropdownMenuSeparator") {
          partAttrs(child);
          if (!count || divided || child.children?.some(isContent)) fail(child, "expected a separator between menu items");
          divided = true;
          continue;
        }
        if (partTag(child) !== tag + "Item") fail(child, tag === "Command" ? "expected CommandItem" : "expected DropdownMenuItem or DropdownMenuSeparator");
        if (++count > 32) fail(child, "expected at most 32 menu items");
        element(child, lines, depth + 1, false, undefined, divided ? "divided" : "menuitem");
        divided = false;
      }
      if (divided) fail(parts.content, "trailing menu separator");
      lines.push([n.closingElement, "  ".repeat(depth) + "end"]);
    } else if (tag === "DropdownMenuItem" || tag === "CommandItem") {
      const handler = take("onSelect") ?? take("onClick", true);
      emit(part + " " + action(handler) + " " + text(children, n, "Button"));
    } else if (parts) {
      emit("modal " + parts.label);
      element(parts.content, lines, depth + 1, false, undefined, "content");
      lines.push([n.closingElement, "  ".repeat(depth) + "end"]);
    } else if (["App", "Row", "Column", "DialogContent"].includes(tag)) {
      if (tag === "App") {
        if (key || title) fail(n, "expected one unkeyed App");
        title = [open, "title " + literal(take("title", true))];
      } else emit(tag === "DialogContent" ? "column" : tag.toLowerCase());
      for (const child of children) {
        if (isContent(child)) element(child, lines, rootNode ? 0 : depth + 1, false, item);
      }
      if (!rootNode) lines.push([n.closingElement ?? open, "  ".repeat(depth) + "end"]);
    } else if (tag === "List") {
      const { items, grouped, columns, header } = dataSource(open, take, false);
      if (scroll && (grouped || collections.has(items))) fail(open, "ScrollArea requires a task list");
      emit("list " + header);
      const row = rowTemplate(children, open);
      // The software virtualizer consumes row templates, even for one cell.
      const single = scroll && ["Checkbox", "Text"].includes(partTag(unwrap(row.body)));
      if (single) lines.push([open, "  ".repeat(depth + 1) + "row"]);
      element(row.body, lines, depth + (single ? 2 : 1), false, {
        name: row.item, grouped, fields: grouped || [...columns, "done"],
        source: collections.has(items) ? items : undefined, commands: new Set(),
      });
      if (single) lines.push([n.closingElement, "  ".repeat(depth + 1) + "end"]);
      lines.push([n.closingElement, "  ".repeat(depth) + "end"]);
    } else if (tag === "Checkbox" && !item) {
      emit("checkbox " + reference(take("bind", true)) + " " + text(children, n, tag));
    } else if (tag === "DialogClose") {
      const handler = take("onClick");
      emit((handler ? "commit " + action(handler) : "close") + " " + text(children, n, "Button"));
    } else if (tag === "DialogTitle" || tag === "DialogDescription") {
      emit(text(children, n, "Text"));
    } else if (tag === "Text" || tag === "Checkbox") {
      emit(text(children, n, tag, item));
    } else if (tag === "Button") {
      const handler = take("onClick", true);
      const op = item ? rowAction(handler, item) : action(handler);
      emit("button " + op + " " + text(children, n, tag, item));
    } else {
      if (children.length) fail(n, "this element does not accept children");
      if (overlays.includes(tag)) emit(overlay(tag, take));
      else if (tag === "DataTable") emit(dataTable(open, take));
      else if (tag === "Value") emit("value " + value(take("value", true)));
      else if (tag === "Progress") {
        const current = scalar(take("value", true));
        const max = take("max");
        emit("progress " + current + " " + (max ? scalar(max) : "100"));
      } else if (tag === "BarChart" || tag === "LineChart") {
        const data = id(take("data", true));
        const x = literal(take("xKey", true));
        const y = literal(take("dataKey", true));
        const fields = collections.get(data);
        const grouped = groups.get(data);
        if (scope || (!fields && !grouped)) fail(open, "chart data must be a collection or groupBy result in the app tree");
        if (!(fields?.has(x) || grouped?.includes(x))) fail(open, "unknown chart label");
        if (!(fields?.get(y) === "number" || (y !== "key" && grouped?.includes(y))))
          fail(open, "expected a numeric chart measure");
        emit(["plot", tag === "BarChart" ? "bar" : "line", data, x, y].join(" "));
      } else if (tag === "Input") {
        const hint = take("placeholder");
        emit("input " + reference(take("bind", true)) + (hint ? " " + literal(hint) : ""));
      } else {
        const def = definition;
        if (!def || !keyNode) fail(open, "use a previously declared component with a key");
        let line = "use " + def.name;
        for (const [name, kind] of def.props) {
          const v = take(name, true);
          let raw;
          if (scope && v.kind === K.Identifier) raw = reference(v);
          else if (kind === "event") raw = '"' + action(v) + '"';
          else if (kind === "number") raw = value(v);
          else if (kind === "string" || kind === "mutable") raw = reference(v);
          else if (kind === "list") raw = listRef(v);
          else {
            const s = literal(v);
            if (s.includes('"')) fail(v, "quotes inside text props are unsupported");
            raw = '"' + s + '"';
          }
          line += " " + name + "=" + raw;
        }
        emit(line);
        for (const s of def.styles) bindStyle(s.n, key + (s.key ? "." + s.key : ""), s.props);
      }
    }
    if (attrs.size) fail(open, "unsupported attribute " + attrs.keys().next().value);
  }

  function component(fn, mod) {
    const local = componentName(fn.name),
      exported = fn.modifiers?.length === 1 && fn.modifiers[0].kind === K.ExportKeyword,
      param = fn.parameters[0],
      props = new Map();
    if (
      (fn.modifiers?.length && !exported) ||
      fn.asteriskToken ||
      fn.typeParameters ||
      fn.parameters.length > 1 ||
      fn.body?.statements.length !== 1 ||
      fn.body.statements[0].kind !== K.ReturnStatement
    )
      fail(fn, "a component must return one JSX tree");
    if (param) {
      if (
        param.name.kind !== K.ObjectBindingPattern ||
        param.type?.kind !== K.TypeLiteral ||
        param.initializer
      )
        fail(param, "use destructured props with inline types");
      const kinds = new Map([
        ["string", "text"],
        ["number", "number"],
        ["Action", "event"],
        ["StringSignal", "string"],
        ["NumberSignal", "mutable"],
        ["ListSignal", "list"],
      ]);
      for (const m of param.type.members) {
        const kind = kinds.get(m.type?.getText());
        if (m.kind !== K.PropertySignature || m.questionToken || !kind) fail(m, "unsupported prop type");
        props.set(id(m.name), kind);
      }
      if (
        param.name.elements.length !== props.size ||
        param.name.elements.some(
          (e) => e.propertyName || e.initializer || e.dotDotDotToken || !props.has(id(e.name)),
        )
      )
        fail(param, "destructure all declared props without aliases or defaults");
    }
    // Rattle has one component namespace. Keep JS bindings local to
    // each file and give colliding declarations distinct internal names.
    let name = local;
    for (let i = 1; names.has(name); i++) name = "__rsh" + i + "_" + local.slice(0, 48);
    names.add(name);
    scope = { name, props, styles: [] };
    const header = [name, ...Array.from(props, ([k, v]) => k + ":" + (v === "mutable" ? "number" : v))].join(" ");
    components.push([fn, "component " + header]);
    const lines = [];
    element(fn.body.statements[0].expression, lines, 0);
    for (const [node, line] of lines) components.push([node, "  " + line]);
    components.push([fn, "end"]);
    definitions.set(local, scope);
    if (exported) mod.exports.set(local, scope);
    scope = undefined;
  }

  function componentName(n) {
    const name = id(n);
    if (["App", "Screen", "ScrollArea", "Row", "Column", "Text", "Checkbox", "List", "DataTable", "Button", "Input", "Value", "Progress", "BarChart", "LineChart", ...overlays, ...dialogParts, "DropdownMenu", "Command", "Combobox", ...menuParts].includes(name))
      fail(n, "component name conflicts with a Rattle Native element");
    return name;
  }

  function model(expr) {
    if (expr.questionDotToken || expr.arguments.length < 2 || expr.arguments.some(a => a.kind === K.SpreadElement))
      fail(expr, "expected model(namespace, collections, ...relations)");
    const namespace = literal(expr.arguments[0]);
    if (!/^[A-Za-z0-9_-]{1,64}$/.test(namespace)) fail(expr.arguments[0], "invalid storage namespace");
    const array = expr.arguments[1];
    if (array.kind !== K.ArrayLiteralExpression || !array.elements.length || array.elements.length > 16)
      fail(array, "expected an array of 1 to 16 typed collections");
    for (const element of array.elements) {
      const name = listRef(element);
      if (!collections.has(name) || members.has(name)) fail(element, "expected distinct typed model collections");
      members.add(name);
    }
    const parts = ["model", namespace, [...members].join(",")];
    for (const rel of Array.from(expr.arguments).slice(2)) {
      const source = listRef(call(rel, 3));
      if (id(rel.expression) !== "relation") fail(rel, "expected relation(source, field, target)");
      const column = literal(rel.arguments[1]);
      const target = listRef(rel.arguments[2]);
      if (!members.has(source) || !members.has(target)) fail(rel, "relation endpoints must belong to the model");
      if (column === "id" || collections.get(source).get(column) !== "number")
        fail(rel, "relation requires a numeric column other than id");
      const key = source + "." + column;
      if (relations.has(key)) fail(rel, "duplicate model relation");
      relations.set(key, target);
      parts.push(key + "=" + target);
    }
    return parts.join(" ");
  }

  function lowerModule(mod, entry) {
    file = mod.file;
    definitions = new Map();
    for (const [stmt, dependency] of mod.imports) {
      for (const binding of stmt.importClause.namedBindings.elements) {
        const def = dependency.exports.get(id(binding.propertyName ?? binding.name));
        if (!def) fail(binding, "expected an exported component");
        const local = id(binding.name);
        if (local !== def.tag) componentName(binding.name);
        definitions.set(local, def);
      }
    }
    for (const stmt of file.statements) {
      if (title) fail(stmt, "place export default last");
      if (stmt.kind === K.ImportDeclaration) continue;
      if (!entry && stmt.kind === K.ExportDeclaration && isCore(stmt.moduleSpecifier?.text) &&
          stmt.exportClause?.kind === K.NamedExports && !stmt.isTypeOnly && !stmt.attributes) {
        for (const binding of stmt.exportClause.elements) {
          const name = id(binding.name);
          if (binding.propertyName || binding.isTypeOnly || !(menuParts.includes(name) || name === "DataTable"))
            fail(binding, "only native popup parts and DataTable can be re-exported");
          mod.exports.set(name, { tag: name });
        }
      } else if (stmt.kind === K.FunctionDeclaration) component(stmt, mod);
      else if (!entry && stmt.kind === K.VariableStatement) recipe(stmt, mod);
      else if (!entry) fail(stmt, "component modules only support imports and function components or exported styled constants");
      else if (stmt.kind === K.VariableStatement) declaration(stmt);
      else if (stmt.kind === K.ExpressionStatement) {
        const expr = stmt.expression;
        if (expr.kind !== K.CallExpression) fail(stmt, "expected a top-level Rattle Native call");
        const op = id(expr.expression);
        if (op === "model") {
          if (persistence) fail(stmt, "only one model or persist declaration is allowed");
          persistence = [stmt, model(expr)];
        } else if (op === "persist") {
          if (persistence) fail(stmt, "only one list can be persisted");
          const source = listRef(call(expr, 2));
          const namespace = literal(expr.arguments[1]);
          if (!/^[A-Za-z0-9_-]{1,64}$/.test(namespace)) fail(expr.arguments[1], "invalid storage namespace");
          persistence = [stmt, "persist " + source + " " + namespace];
        } else if (op === "theme") theme(call(expr, 1));
        else if (op === "effect") declarations.push([stmt, "effect " + reference(call(expr, 1))]);
        else fail(stmt, "unsupported top-level call");
      } else if (stmt.kind === K.ExportAssignment && !stmt.isExportEquals) {
        collectScreens(stmt.expression);
        element(stmt.expression, view, 0, true);
      } else fail(stmt, "unsupported statement in static TSX");
    }
  }
  for (const mod of modules) lowerModule(mod, mod === modules.at(-1));
  if (!title) fail(file, "missing export default <App>");
  if (fits.size) resolveWidths(styles, measure);
  const rules = Array.from(styles, ([selector, rule]) => [
    rule.n,
    "style " + selector + " " + Array.from(rule.values, ([k, v]) => k + "=" + v).join(" "),
  ]);
  if (persistence) declarations.push(persistence);
  if (screens.size || !signals.size) declarations.unshift([title[0], "states " + (screens.size || 1)]);
  const lines = [title, ...declarations, ...rules, ...components, ...view];
  for (const [n, line] of lines) {
    if (/[\r\n\0]/.test(line) || Buffer.byteLength(line.trim()) > 512)
      fail(n, "invalid or oversized Rattle Native instruction");
  }
  return {
    source: lines.map(([, s]) => s + "\n").join(""),
    locations: lines.map(([node]) => location(node)),
  };
}

// Keep the portable stylesheet numeric. Measure only final, mounted style
// declarations, after component expansion and instance overrides.
function resolveWidths(styles, measure) {
  const requests = [];
  for (const { n, values } of styles.values()) {
    const fit = values.get("width");
    if (typeof fit !== "object") continue;
    if (!measure) fail(n, "w-fit requires --measure=PATH_TO_RATTLE_FRAME");
    const base = styles.get(fit.role)?.values;
    const get = key => values.get(key) ?? base?.get(key);
    const button = fit.role === "button";
    const size = get("size") ?? (button ? "17" : "18");
    const weight = get("weight") ?? (button ? "bold" : "normal");
    const padding = Number(get("padding") ?? 0);
    const min = Number(get("min-w") ?? 1), max = Number(get("max-w") ?? 4096);
    if (get("font") || !/^\d+$/.test(size) || !["normal", "semibold", "bold"].includes(weight)
        || ![padding, min, max].every(Number.isInteger) || /[\x00-\x1f\x7f]/.test(fit.label))
      fail(n, "unsupported w-fit font, label or dimensions");
    const inset = Math.max(padding, (button ? 4 : 0) + (get("border") ? 1 : 0));
    const line = [size, weight === "semibold" ? "bold" : weight, fit.label].join(" ");
    requests.push({ line, inset, min, max, values, n });
  }
  if (!requests.length) return;
  const widths = measure(requests.map(r => r.line));
  if (widths.length !== requests.length) fail(requests[0].n, "wrong number of label measurements");
  for (const [i, { values, inset, min, max, n }] of requests.entries()) {
    const width = widths[i];
    if (!Number.isSafeInteger(width) || width < 0) fail(n, "invalid label measurement");
    values.set("width", String(Math.max(min, Math.min(max, width + 2 * inset))));
  }
}
