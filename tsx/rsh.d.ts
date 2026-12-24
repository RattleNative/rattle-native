// Compile-time vocabulary for Rattle Native TSX. There is no JavaScript implementation.
declare namespace JSX {
  interface Element {
    readonly __rsh: unique symbol;
  }
  interface ElementChildrenAttribute {
    children: unknown;
  }
  interface IntrinsicAttributes {
    key?: string;
    className?: string;
  }
}

declare module "rsh" {
  export type Action = () => void;
  /** Jump to a named Screen. The compiler checks the literal destination. */
  export function navigate(name: string): void;
  /** Run a registered Rust handler with a snapshot of the input text. */
  export function invoke(command: string, input: StringSignal, output: StringSignal, status: StringSignal): void;
  type BoundField<T, N> = T extends string ? StringSignal :
    T extends number ? N : T extends readonly string[] ? ListSignal :
    T extends readonly (infer Row extends { readonly id: number })[] ? CollectionSignal<Row> : never;
  export type Inputs<T> = { [P in keyof T]: BoundField<T[P], Signal<number>> };
  export type Outputs<T> = { [P in keyof T]: BoundField<T[P], NumberSignal> };
  export function nextScreen(): void;
  export function previousScreen(): void;
  export interface Signal<T> {
    readonly value: T;
  }
  export interface NumberSignal extends Signal<number> {
    add(amount: number): void;
    set(value: number): void;
  }
  export interface StringSignal extends Signal<string> {
    clear(): void;
  }
  export interface ListSignal {
    readonly open: number;
    readonly done: number;
    /** Append the trimmed draft and clear it on success. */
    push(draft: StringSignal): void;
  }
  const rowType: unique symbol;
  export type RowId<T> = number & { readonly [rowType]: (record: T) => T };
  export interface CollectionSignal<T extends { readonly id: number }> {
    readonly open: number;
    readonly done: number;
    readonly __row: (row: T) => T;
  }
  export interface ListItem {
    readonly id: number;
    readonly text: string;
    readonly done: boolean;
    readonly toggle: Action;
    readonly up: Action;
    readonly down: Action;
    readonly remove: Action;
  }
  export function signal(initial: readonly []): ListSignal;
  export function signal(initial: number): NumberSignal;
  export function signal(initial: string): StringSignal;
  export function persist(source: ListSignal, namespace: string): void;
  export function persist<T extends { readonly id: number }>(source: CollectionSignal<T>, namespace: string): void;
  type ReferenceField<T> = Exclude<{
    [K in keyof T]: T[K] extends number ? K : never
  }[keyof T], "id">;
  interface Relation { readonly __relation: unique symbol }
  export function relation<T extends { readonly id: number }, U extends { readonly id: number }>(
    source: CollectionSignal<T>, field: ReferenceField<T>, target: CollectionSignal<U>,
  ): Relation;
  type ModelMember = { readonly __row: (row: never) => { readonly id: number } };
  export function model(namespace: string, members: readonly ModelMember[], ...relations: Relation[]): void;
  interface Lookup<K, V> {
    readonly key: K;
    readonly value: V;
  }
  interface Query<T, P> {
    readonly __source: T;
    readonly __columns: P;
  }
  export function lookup<K extends string, T extends { readonly id: number }, F extends keyof T>(
    key: K, target: CollectionSignal<T>, field: F,
  ): Lookup<K, T[F]>;
  export function query<T extends { readonly id: number }, P extends Record<string, Lookup<ReferenceField<T>, string | number>>>(
    source: CollectionSignal<T>, columns: P,
  ): Query<T, { readonly [K in keyof P]: P[K]["value"] }>;
  type Source = ModelMember | Query<unknown, unknown>;
  type SourceRow<S> = S extends Query<infer T, infer P> ? T & P :
    S extends CollectionSignal<infer T> ? T : never;
  type NumericKey<S> = {
    [K in keyof SourceRow<S>]: SourceRow<S>[K] extends number ? K : never
  }[keyof SourceRow<S>] & string;
  type Scope = { filter?: StringSignal; status?: "all" | "open" | "done" };
  export function count(source: Source | ListSignal, scope?: Scope): Signal<number>;
  export function sum<S extends Source>(source: S, key: NumericKey<S>, scope?: Scope): Signal<number>;
  interface Group<K> {
    readonly key: K;
    readonly count: number;
    readonly open: number;
    readonly completed: number;
    readonly percent: number;
  }
  interface Groups<T> { readonly __groups: T }
  export function groupBy<S extends Source, K extends keyof SourceRow<S> & string>(
    source: S, key: K, options: { filter?: StringSignal; sum: NumericKey<S> },
  ): Groups<Group<SourceRow<S>[K]> & { readonly sum: number }>;
  export function groupBy<S extends Source, K extends keyof SourceRow<S> & string>(
    source: S, key: K, options?: { filter?: StringSignal },
  ): Groups<Group<SourceRow<S>[K]>>;
  export function computed(read: () => number): Signal<number>;
  export function effect(source: Signal<number | string>): void;

  type Color = `#${string}`;
  type Alignment = "start" | "center" | "end";
  interface Style {
    bg?: Color;
    color?: Color;
    hover?: Color;
    border?: Color;
    accent?: Color;
    padding?: number;
    gap?: number;
    radius?: number;
    width?: number;
    height?: number | "auto";
    minWidth?: number;
    maxWidth?: number;
    minHeight?: number;
    maxHeight?: number;
    font?: string;
    size?: number;
    weight?: "normal" | "medium" | "semibold" | "bold";
    align?: Alignment;
    justify?: Alignment | "between";
    textAlign?: Alignment;
    flex?: 1;
    grow?: 1;
    shrink?: 0;
    display?: "grid" | "flex" | "block" | "none";
    gridColumns?: number;
    columnSpan?: number | "full";
    flexWrap?: "wrap" | "nowrap";
    lineClamp?: 1 | 2 | 3 | 4 | 5 | 6;
  }
  type Selector =
    | "canvas"
    | "panel"
    | "title"
    | "marker"
    | "row"
    | "column"
    | "text"
    | "button"
    | "number"
    | "chart"
    | "popup"
    | "option"
    | "menuitem"
    | "tooltip"
    | "checkbox"
    | "progress"
    | "input"
    | "table"
    | "list"
    | "item"
    | `@${string}`;
  export function token<T extends Color | number>(value: T): T;
  export function theme(styles: Partial<Record<Selector, Style>>): void;

  type Children = JSX.Element | JSX.Element[];
  export function App(props: { title: string; children: Children }): JSX.Element;
  /** A conditional group with no layout node. First appearance determines order. */
  export function Screen(props: { name: string; children: Children; key?: never; className?: never }): JSX.Element;
  /** One virtual task list with an independent vertical viewport in the software window. */
  export function ScrollArea(props: { children: JSX.Element }): JSX.Element;
  export function Row(props: { children: Children }): JSX.Element;
  export function Column(props: { children: Children }): JSX.Element;
  type Label = string | number | boolean;
  export function Text(props: { children: Label | Label[] }): JSX.Element;
  type Order<T> = {
    orderBy?: keyof T & string;
    /** Positive sorts ascending, negative descending, and zero restores source order. */
    direction?: "asc" | "desc" | Signal<number>;
  };
  /** The child is a static row template. The native runtime supplies item identity. */
  export function List<T>(props: {
    items: Groups<T>;
    children: (group: T) => JSX.Element;
  }): JSX.Element;
  export function List<T extends { readonly id: number }, P>(props: Order<T & P> & {
    items: Query<T, P>;
    filter?: StringSignal;
    children: (item: T & P & Omit<ListItem, "text"> & { readonly id: RowId<T> }) => JSX.Element;
  }): JSX.Element;
  export function List<T extends { readonly id: number }>(props: Order<T> & {
    items: CollectionSignal<T>;
    filter?: StringSignal;
    children: (item: T & Omit<ListItem, "text"> & { readonly id: RowId<T> }) => JSX.Element;
  }): JSX.Element;
  export function List(props: {
    items: ListSignal;
    filter?: StringSignal;
    children: (item: ListItem) => JSX.Element;
  }): JSX.Element;
  type ToggleProps = { bind: NumberSignal; children: string };
  export function Checkbox(props: { children: Label | Label[] } | ToggleProps): JSX.Element;
  export function Progress(props: { value: number; max?: number }): JSX.Element;
  type ChartSource = ModelMember | Groups<unknown>;
  type ChartRow<S> = S extends Groups<infer T> ? T : SourceRow<S>;
  type ChartProps<S extends ChartSource> = {
    data: S;
    xKey: keyof ChartRow<S> & string;
    dataKey: S extends Groups<infer T> ? Exclude<keyof T, "key"> & string : NumericKey<S>;
  };
  export function BarChart<S extends ChartSource>(props: ChartProps<S>): JSX.Element;
  export function LineChart<S extends ChartSource>(props: ChartProps<S>): JSX.Element;
  export function Value(props: { value: number }): JSX.Element;
  export function Button(props: { onClick: Action; children: string }): JSX.Element;
  export function Input(props: { bind: StringSignal; placeholder?: string }): JSX.Element;

  export function Dialog(props: {
    trigger: string; title: string; description: string;
    confirm?: string; cancel?: string; onConfirm: Action; children?: never;
  } | { children: [JSX.Element, JSX.Element]; trigger?: never }): JSX.Element;
  export function DialogTrigger(props: { children: string }): JSX.Element;
  export function DialogContent(props: { children: Children }): JSX.Element;
  export function DialogTitle(props: Parameters<typeof Text>[0]): JSX.Element;
  export function DialogDescription(props: Parameters<typeof Text>[0]): JSX.Element;
  export function DialogClose(props: { children: string; onClick?: Action }): JSX.Element;
  export function Popover(props: { trigger: string; title: string; description: string }): JSX.Element;
  export function Tooltip(props: { trigger: string; content: string; onClick: Action }): JSX.Element;
  type TriggerAndContent = [JSX.Element, JSX.Element];
  export function Select(props: { bind: NumberSignal } & (
    { options: readonly string[]; children?: never } |
    { options?: never; children: TriggerAndContent }
  )): JSX.Element;
  export function SelectTrigger(props: { children?: JSX.Element }): JSX.Element;
  export function SelectValue(props: { placeholder?: string }): JSX.Element;
  export function SelectContent(props: { children: Children }): JSX.Element;
  export function SelectItem(props: { value: number; children: string }): JSX.Element;
  export function DropdownMenu(props: { children: TriggerAndContent }): JSX.Element;
  export function DropdownMenuTrigger(props: { children: string }): JSX.Element;
  export function DropdownMenuContent(props: { children: Children }): JSX.Element;
  export function DropdownMenuItem(props: { children: string } & (
    { onSelect: Action; onClick?: never } | { onSelect?: never; onClick: Action }
  )): JSX.Element;
  export function DropdownMenuSeparator(props: {}): JSX.Element;

  /** Static columns over a typed collection or query. Selection stores the source ID. */
  export function DataTable<S extends Source>(props: {
    items: S;
    bind: NumberSignal;
    columns: readonly {
      key: keyof SourceRow<S> & string;
      header: string;
      weight?: number;
      /** Allow edits to a direct SQLite field. ID and lookup columns stay read-only. */
      editable?: boolean;
      /** Text rules apply to new edits. maxLength counts Unicode code points. */
      required?: boolean;
      maxLength?: number;
      /** Inclusive bounds for integer columns. */
      min?: number;
      max?: number;
    }[];
    visibleRows?: number;
    /** Read matching rows from a persisted SQLite store on demand. */
    paging?: "sqlite";
    filter?: StringSignal;
    orderBy?: keyof SourceRow<S> & string;
    direction?: "asc" | "desc";
  }): JSX.Element;
  type PickerProps<S extends Source> = Order<SourceRow<S>> & {
    items: S;
    labelKey: keyof SourceRow<S> & string;
    detailKey?: keyof SourceRow<S> & string;
    filter?: StringSignal;
    searchPlaceholder?: string;
    empty?: string;
    children?: never;
  };
  type OriginalRow<S> = S extends Query<infer T, unknown> ? T : SourceRow<S>;
  export function Command<S extends Source>(props: PickerProps<S> & {
    trigger: string;
    onSelect: (item: { readonly id: RowId<OriginalRow<S>> }) => void;
  }): JSX.Element;
  export function Command(props: { children: TriggerAndContent }): JSX.Element;
  export function CommandTrigger(props: { children: string }): JSX.Element;
  export function CommandContent(props: { children: Children }): JSX.Element;
  export function CommandInput(props: { placeholder?: string }): JSX.Element;
  export function CommandEmpty(props: { children: string }): JSX.Element;
  export function CommandItem(props: Parameters<typeof DropdownMenuItem>[0]): JSX.Element;
  export function Combobox<S extends Source>(props: PickerProps<S> & {
    bind: NumberSignal;
    placeholder?: string;
  }): JSX.Element;
  export function Combobox(props: { bind: NumberSignal; children: TriggerAndContent }): JSX.Element;
  export function ComboboxTrigger(props: { placeholder?: string }): JSX.Element;
  export function ComboboxContent(props: { children: Children }): JSX.Element;
  export function ComboboxInput(props: { placeholder?: string }): JSX.Element;
  export function ComboboxEmpty(props: { children: string }): JSX.Element;
  export function ComboboxItem(props: Parameters<typeof SelectItem>[0]): JSX.Element;

  interface Primitives {
    Command: Parameters<typeof Command>[0];
    Combobox: Parameters<typeof Combobox>[0];
    Dialog: Parameters<typeof Dialog>[0];
    DialogTrigger: Parameters<typeof DialogTrigger>[0];
    DialogContent: Parameters<typeof DialogContent>[0];
    DialogTitle: Parameters<typeof DialogTitle>[0];
    DialogDescription: Parameters<typeof DialogDescription>[0];
    DialogClose: Parameters<typeof DialogClose>[0];
    Popover: Parameters<typeof Popover>[0];
    Tooltip: Parameters<typeof Tooltip>[0];
    DropdownMenu: Parameters<typeof DropdownMenu>[0];
    Select: Parameters<typeof Select>[0];
    Button: Parameters<typeof Button>[0];
    Column: Parameters<typeof Column>[0];
    Row: Parameters<typeof Row>[0];
    Text: Parameters<typeof Text>[0];
    Input: Parameters<typeof Input>[0];
    Checkbox: ToggleProps;
    Progress: Parameters<typeof Progress>[0];
  }
  type Choices = { default: string } & Record<string, string>;
  type Recipe = { base: string; variant?: Choices; size?: Choices };
  /** A static style declaration. No function is invoked at runtime. */
  export function styled<K extends keyof Primitives, const R extends Recipe>(
    primitive: K, recipe: R,
  ): ((props: Primitives[K] & { [P in Extract<keyof R, "variant" | "size">]?: keyof R[P] & string }) => JSX.Element)
    & (K extends "Command" ? typeof Command : K extends "Combobox" ? typeof Combobox : unknown);
}

// Keep one declaration space for legacy imports and generated Rust bindings.
declare module "@rattlenative/core" {
  export * from "rsh";
}
