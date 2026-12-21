//! Acyclic dataflow. The compiler orders definitions, the loader
//! rechecks every operand, and a transaction visits each definition at most once.
use crate::{
    Checked, ListAction, ListView, Node, Overlay, PickerAction, RowChange,
    aggregate::{Aggregate, Selections},
    bridge::{Field, Fields, Kind, RowSchema},
    host::Command,
    storage::{Persistence, Plan, SaveMode, SaveStatus, Store},
    tasks::{Change, Tasks},
};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::sync::Arc;

#[cfg(feature = "sqlite")]
pub(crate) mod filters;

const LIMIT: usize = 128;

#[derive(Debug, PartialEq, Eq)]
pub struct Effect<T = i64> {
    pub name: String,
    pub previous: Option<T>,
    pub value: T,
}

pub fn valid_text(text: &str) -> bool {
    text.len() <= 512 && !text.chars().any(char::is_control)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: u64,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Number(i64),
    Text(Arc<str>),
    List(Arc<Tasks>),
}

impl Value {
    pub fn field(&self) -> Field {
        match self {
            Self::Number(n) => Field::Number(*n),
            Self::Text(s) => Field::Text(s.to_string()),
            Self::List(tasks) if tasks.schema.is_some() => Field::Rows(
                (0..tasks.len())
                    .map(|pos| tasks.record(pos).unwrap().clone())
                    .collect(),
            ),
            Self::List(tasks) => Field::List(tasks.iter().map(|t| t.text.clone()).collect()),
        }
    }

    pub(crate) fn number(&self) -> Checked<i64> {
        match self {
            Self::Number(n) => Ok(*n),
            _ => Err("expected numeric value"),
        }
    }

    pub(crate) fn text(&self) -> Checked<&str> {
        match self {
            Self::Text(s) => Ok(s),
            _ => Err("expected string signal"),
        }
    }

    pub(crate) fn list(&self) -> Checked<&Arc<Tasks>> {
        match self {
            Self::List(tasks) => Ok(tasks),
            _ => Err("expected list signal"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Operand {
    Constant(i64),
    Read(usize),
}

fn integer(raw: &str) -> Checked<i64> {
    raw.parse().map_err(|_| "invalid signed integer")
}

impl Operand {
    fn parse(token: &str, prior: usize) -> Checked<Self> {
        if let Some(raw) = token.strip_prefix('@') {
            let n: usize = raw.parse().map_err(|_| "invalid dependency")?;
            if n == 0 || n > prior {
                return Err("dependency must precede its reader");
            }
            Ok(Self::Read(n - 1))
        } else {
            Ok(Self::Constant(integer(token)?))
        }
    }

    fn get(self, values: &[Value]) -> Checked<i64> {
        match self {
            Self::Read(i) => values[i].number(),
            Self::Constant(n) => Ok(n),
        }
    }

    fn changed(self, dirty: &[bool]) -> bool {
        matches!(self, Self::Read(i) if dirty[i])
    }
}

#[derive(Debug)]
enum Expression {
    Arithmetic(Arithmetic),
    Aggregate(Box<Aggregate>),
}

#[derive(Debug)]
struct Arithmetic {
    a: Operand,
    op: char,
    b: Operand,
}

impl Arithmetic {
    fn eval(&self, values: &[Value]) -> Checked<i64> {
        let a = self.a.get(values)?;
        let b = self.b.get(values)?;
        match self.op {
            '+' => a.checked_add(b),
            '-' => a.checked_sub(b),
            '*' => a.checked_mul(b),
            '/' => a.checked_div(b),
            '%' => a.checked_rem(b),
            _ => return Err("invalid computed operator"),
        }
        .ok_or("computed overflow or division by zero")
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum WriteAction {
    Add(usize, i64),
    Set(usize, i64),
    Clear(usize),
    Push(usize, usize),
}

#[derive(Debug)]
enum Fragment {
    Literal(String),
    Read(usize),
    Count(usize, bool),
}

#[derive(Debug)]
enum Binding {
    Number(usize),
    Text(Vec<Fragment>),
    Input(usize, String, String),
    Checkbox(usize, String, String),
    Select(usize, Overlay),
    Progress(Operand, Operand),
    Chart(crate::chart::Plot),
}

impl Binding {
    fn changed(&self, dirty: &[bool]) -> bool {
        match self {
            Self::Progress(value, max) => value.changed(dirty) || max.changed(dirty),
            Self::Chart(plot) => dirty[plot.source],
            Self::Number(i) | Self::Input(i, ..) | Self::Checkbox(i, ..) | Self::Select(i, ..) => {
                dirty[*i]
            }
            Self::Text(parts) => parts
                .iter()
                .any(|part| matches!(part, Fragment::Read(i) | Fragment::Count(i, _) if dirty[*i])),
        }
    }

    fn render(&self, values: &[Value]) -> Node {
        match self {
            Self::Progress(value, max) => Node::Progress(crate::Progress {
                value: value.get(values).unwrap(),
                max: max.get(values).unwrap(),
            }),
            Self::Chart(plot) => Node::Chart(plot.bind(values)),
            Self::Number(i) => Node::Number(values[*i].number().unwrap()),
            Self::Select(i, spec) => {
                let mut control = spec.clone();
                if let Overlay::Select {
                    selected,
                    values: choices,
                    ..
                } = &mut control
                {
                    let value = values[*i].number().unwrap();
                    *selected = choices.iter().position(|v| *v == value);
                }
                Node::Overlay(control)
            }
            Self::Checkbox(i, signal, label) => Node::Checkbox {
                signal: signal.clone(),
                label: label.clone(),
                checked: values[*i].number().unwrap() != 0,
            },
            Self::Input(i, signal, placeholder) => Node::Input {
                signal: signal.clone(),
                placeholder: placeholder.clone(),
                value: values[*i].text().unwrap().to_owned(),
            },
            Self::Text(parts) => {
                let mut text = String::new();
                for part in parts {
                    match part {
                        Fragment::Literal(s) => text.push_str(s),
                        Fragment::Read(i) => match &values[*i] {
                            Value::Number(n) => write!(text, "{n}").unwrap(),
                            Value::Text(s) => text.push_str(s),
                            Value::List(_) => unreachable!("validated template"),
                        },
                        Fragment::Count(i, done) => {
                            let count = values[*i].list().unwrap().count(*done);
                            write!(text, "{count}").unwrap();
                        }
                    }
                }
                Node::Text(text)
            }
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Graph {
    indices: HashMap<String, usize>,
    values: Vec<Value>,
    expressions: Vec<Option<Expression>>,
    bindings: Vec<(usize, Binding)>,
    // Pool IDs for the last text-only update. A list change, navigation or
    // reload needs the host to reconcile the current mounted tree instead.
    pub(crate) label_updates: Option<Vec<usize>>,
    watchers: Vec<(usize, String)>,
    pending: Vec<Effect>,
    pending_text: Vec<Effect<String>>,
    last_task: u64,
    pub(crate) list_limit: usize,
    lists: HashMap<usize, ListView>,
    pub(crate) save_mode: SaveMode,
    storage: Option<Persistence>,
    members: Vec<usize>,
    model: bool,
    pub(crate) paged: bool,
    relations: Vec<(usize, String, usize)>,
}

impl Graph {
    fn index(&self, name: &str) -> Checked<usize> {
        self.indices
            .get(name)
            .copied()
            .ok_or("unknown reactive name")
    }

    fn writable(&self, name: &str) -> Checked<usize> {
        let i = self.index(name)?;
        if self.expressions[i].is_some() {
            return Err("computed values are read-only");
        }
        self.values[i].number()?;
        Ok(i)
    }

    pub fn host_kind(&self, name: &str, output: bool) -> Checked<Kind> {
        let i = self.index(name)?;
        if self.grouped(i) {
            return Err("grouped lists are read-only");
        }
        if output && self.expressions[i].is_some() {
            return Err("computed values are read-only");
        }
        Ok(match &self.values[i] {
            Value::Text(_) => Kind::Text,
            Value::Number(_) => Kind::Number,
            Value::List(_) => Kind::List,
        })
    }

    pub fn next_id(&self, name: &str) -> Checked<i64> {
        let tasks = self.values[self.list_index(name)?].list()?;
        if tasks.len() >= self.list_limit {
            return Err("collection is full");
        }
        tasks.next_id()
    }

    // Commit the insert, clearing text inputs and publishing Ready only after
    // validation and any synchronous database transaction have succeeded.
    pub fn publish_insert<'a>(
        &mut self,
        name: &str,
        row: Fields,
        inputs: impl Iterator<Item = &'a str>,
        status: &str,
        pool: &mut [Node],
    ) -> Checked<()> {
        let i = self.list_index(name)?;
        self.next_id(name)?;
        let mut next = self.values.clone();
        for signal in inputs {
            let j = self.index(signal)?;
            if matches!(next[j], Value::Text(_)) {
                next[j] = Value::Text("".into());
            }
        }
        next[self.string_index(status)?] = Value::Text("Ready".into());
        let Value::List(tasks) = &mut next[i] else {
            unreachable!()
        };
        Arc::make_mut(tasks).insert_row(row)?;
        self.commit_change(next, pool, Some((i, Change::Append)), self.last_task)
    }

    pub fn grouped(&self, source: usize) -> bool {
        self.expressions[source].is_some() && matches!(self.values[source], Value::List(_))
    }

    // Only writable collections can participate in storage and host commands.
    pub fn row_schema(&self, name: &str) -> Option<Arc<RowSchema>> {
        let i = self.index(name).ok()?;
        if self.grouped(i) {
            return None;
        }
        self.values[i].list().ok()?.schema.clone()
    }

    pub fn snapshot(&self, name: &str) -> Option<&Value> {
        self.indices.get(name).map(|&i| &self.values[i])
    }

    // Stage every output, including list IDs, before evaluating dependent
    // expressions or saving a snapshot. A failed reply consumes no IDs.
    pub fn publish(&mut self, changes: Vec<(&str, Field)>, pool: &mut [Node]) -> Checked<()> {
        let mut next = self.values.clone();
        let mut last = self.last_task;
        for (name, field) in changes {
            let i = self.index(name)?;
            next[i] = match (self.host_kind(name, true)?, field) {
                (Kind::Text, Field::Text(s)) if valid_text(&s) => Value::Text(s.into()),
                (Kind::Number, Field::Number(n)) => Value::Number(n),
                (Kind::List, Field::Rows(rows)) => {
                    if rows.len() > self.list_limit {
                        return Err("host list exceeds capacity");
                    }
                    Value::List(Arc::new(self.values[i].list()?.reconcile(rows)?))
                }
                (Kind::List, Field::List(rows)) if self.row_schema(name).is_none() => {
                    if rows.len() > self.list_limit {
                        return Err("host list exceeds capacity");
                    }
                    let mut tasks = Tasks::default();
                    for text in rows {
                        if !valid_text(&text) || text.is_empty() || text.trim() != text {
                            return Err("invalid host list item");
                        }
                        last = last.checked_add(1).ok_or("task ID overflow")?;
                        tasks.push(Task {
                            id: last,
                            text,
                            done: false,
                        });
                    }
                    Value::List(Arc::new(tasks))
                }
                _ => return Err("invalid host result"),
            };
        }
        self.commit_change(next, pool, None, last)
    }

    pub fn string_index(&self, name: &str) -> Checked<usize> {
        let i = self.index(name)?;
        self.values[i].text()?;
        Ok(i)
    }

    pub fn plain_list_index(&self, name: &str) -> Checked<usize> {
        let i = self.list_index(name)?;
        if self.values[i].list()?.schema.is_some() {
            return Err("expected plain list");
        }
        Ok(i)
    }

    pub fn list_index(&self, name: &str) -> Checked<usize> {
        let i = self.index(name)?;
        self.values[i].list()?;
        Ok(i)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.values[self.index(name).ok()?].text().ok()
    }

    pub fn take_text_effects(&mut self) -> Vec<Effect<String>> {
        std::mem::take(&mut self.pending_text)
    }

    pub fn value(&self, name: &str) -> Option<i64> {
        self.values[self.index(name).ok()?].number().ok()
    }

    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.pending)
    }

    pub fn define(&mut self, line: &str) -> Checked<()> {
        if line.len() > 512 {
            return Err("oversized reactive definition");
        }
        let fields = if line.starts_with("Q ") {
            line.splitn(3, ' ').collect::<Vec<_>>()
        } else {
            line.split(' ').collect::<Vec<_>>()
        };
        let (name, initial, expr) = match fields.as_slice() {
            ["G", name, raw] => (*name, Value::Number(integer(raw)?), None),
            ["Q", name, raw] => {
                let text = raw
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .filter(|s| valid_text(s) && !s.contains('"'))
                    .ok_or("invalid single-line string")?;
                (*name, Value::Text(text.into()), None)
            }
            ["V", name, record, fields] => {
                let tasks = Tasks::collection(RowSchema::parse(record, fields)?);
                (*name, Value::List(Arc::new(tasks)), None)
            }
            ["J", name] => (*name, Value::List(Arc::default()), None),
            ["B", name, fields @ ..] => {
                let agg = Aggregate::parse(self, fields)?;
                (
                    *name,
                    agg.initial(),
                    Some(Expression::Aggregate(Box::new(agg))),
                )
            }
            ["D", name, a, op, b] => {
                let expr = Arithmetic {
                    a: Operand::parse(a, self.values.len())?,
                    op: op.parse().map_err(|_| "invalid operator")?,
                    b: Operand::parse(b, self.values.len())?,
                };
                (
                    *name,
                    Value::Number(expr.eval(&self.values)?),
                    Some(Expression::Arithmetic(expr)),
                )
            }
            ["F", name] => {
                let i = self.index(name)?;
                if self.watchers.iter().any(|(id, _)| *id == i) {
                    return Err("duplicate effect");
                }
                self.watchers.push((i, name.to_string()));
                match &self.values[i] {
                    Value::Number(n) => self.pending.push(Effect {
                        name: name.to_string(),
                        previous: None,
                        value: *n,
                    }),
                    Value::Text(s) => self.pending_text.push(Effect {
                        name: name.to_string(),
                        previous: None,
                        value: s.to_string(),
                    }),
                    Value::List(_) => return Err("cannot subscribe to a list"),
                }
                return Ok(());
            }
            _ => return Err("invalid reactive definition"),
        };
        if name.is_empty()
            || name.len() > 64
            || name.as_bytes()[0].is_ascii_digit()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || self.indices.len() >= LIMIT
            || self.indices.contains_key(name)
            || !self.watchers.is_empty()
        {
            return Err("invalid, duplicate or misplaced reactive definition");
        }
        self.indices.insert(name.into(), self.values.len());
        self.values.push(initial);
        self.expressions.push(expr);
        Ok(())
    }

    fn template(&self, mut text: &str) -> Checked<Binding> {
        let mut parts = Vec::new();
        while let Some((prefix, tail)) = text.split_once('{') {
            if prefix.contains('}') {
                return Err("unexpected }");
            }
            let (name, rest) = tail.split_once('}').ok_or("missing }")?;
            if !prefix.is_empty() {
                parts.push(Fragment::Literal(prefix.to_owned()));
            }
            if let Some((list, prop)) = name.split_once('.') {
                let done = match prop {
                    "open" => false,
                    "done" => true,
                    _ => return Err("unknown list property"),
                };
                let source = self.list_index(list)?;
                if self.grouped(source) {
                    return Err("use grouped fields in a list");
                }
                parts.push(Fragment::Count(source, done));
            } else {
                let i = self.index(name)?;
                if matches!(self.values[i], Value::List(_)) {
                    return Err("expected .open or .done");
                }
                parts.push(Fragment::Read(i));
            }
            text = rest;
        }
        if parts.is_empty() || text.contains('}') {
            return Err("invalid template");
        }
        if !text.is_empty() {
            parts.push(Fragment::Literal(text.to_owned()));
        }
        Ok(Binding::Text(parts))
    }

    pub fn bind(&mut self, id: usize, kind: &str, text: &str) -> Checked<Node> {
        let binding = match kind {
            "G" | "J" => {
                let mut table = crate::Table::parse(text)?;
                self.writable(&table.signal)?;
                let (source, view, schema) = self.collection_view(&table.source)?;
                if table.columns.iter().any(|c| {
                    c.editable
                        && (kind != "G"
                            || !self
                                .row_schema(source)
                                .is_some_and(|s| s.columns.contains_key(&c.key)))
                }) {
                    return Err("editable columns require direct SQLite fields");
                }
                for col in &mut table.columns {
                    col.numeric = *schema.columns.get(&col.key).ok_or("unknown table column")?
                        == Kind::Number;
                    col.check_rules(col.numeric)?;
                }
                self.lists.insert(id, view);
                return Ok(Node::Table(Box::new(table)));
            }
            "O" => {
                let control = Overlay::parse(text)?;
                if let Overlay::Picker(picker) = &control {
                    self.add_picker(id, picker)?;
                }
                let Overlay::Select { signal, .. } = &control else {
                    return Ok(Node::Overlay(control));
                };
                Binding::Select(self.writable(signal)?, control)
            }
            "X" => {
                let (name, label) = text.split_once(' ').ok_or("missing checkbox label")?;
                if label.trim().is_empty() {
                    return Err("missing checkbox label");
                }
                Binding::Checkbox(self.writable(name)?, name.into(), label.into())
            }
            "P" => {
                let (value, max) = text.split_once(' ').ok_or("missing progress maximum")?;
                let scalar = |raw: &str| match integer(raw) {
                    Ok(n) => Ok(Operand::Constant(n)),
                    Err(_) => self.numeric_index(raw).map(Operand::Read),
                };
                Binding::Progress(scalar(value)?, scalar(max)?)
            }
            "Z" => Binding::Chart(crate::chart::Plot::parse(self, text)?),
            "D" => {
                let i = self.index(text)?;
                self.values[i].number()?;
                Binding::Number(i)
            }
            "I" => {
                let (name, hint) = text.split_once(' ').unwrap_or((text, ""));
                Binding::Input(self.string_index(name)?, name.into(), hint.trim().into())
            }
            "H" => {
                let (list, filter) = text.split_once(' ').ok_or("missing checklist filter")?;
                self.plain_list_index(list)?;
                self.add_list(
                    id,
                    list,
                    Some(filter),
                    None,
                    ["R", "X {item.text}", "B remove ×", "E"].into_iter(),
                    false,
                )?;
                return Ok(Node::Checklist {
                    list: list.into(),
                    filter: filter.into(),
                });
            }
            "L" => self.template(text)?,
            _ => return Err("invalid binding"),
        };
        let initial = binding.render(&self.values);
        self.bindings.push((id, binding));
        Ok(initial)
    }

    pub fn action(&self, fields: &[&str]) -> Checked<WriteAction> {
        match fields {
            ["set", name, raw] => Ok(WriteAction::Set(self.writable(name)?, integer(raw)?)),
            ["add", name, raw] => Ok(WriteAction::Add(self.writable(name)?, integer(raw)?)),
            ["clear", name] => Ok(WriteAction::Clear(self.string_index(name)?)),
            ["push", list, draft] => Ok(WriteAction::Push(
                self.plain_list_index(list)?,
                self.string_index(draft)?,
            )),
            _ => Err("invalid signal action"),
        }
    }

    pub fn set_text(&mut self, name: &str, text: &str, pool: &mut [Node]) -> Checked<()> {
        self.set_texts(&[(name, text)], pool)
    }

    pub fn set_texts(&mut self, changes: &[(&str, &str)], pool: &mut [Node]) -> Checked<()> {
        let mut next = self.values.clone();
        for &(name, text) in changes {
            let i = self.string_index(name)?;
            if !valid_text(text) {
                return Err("expected single-line text up to 512 bytes");
            }
            next[i] = Value::Text(text.into());
        }
        self.commit(next, pool)
    }

    pub fn has_relation(&self, source: usize, key: &str, target: usize) -> bool {
        self.relations
            .iter()
            .any(|(child, field, parent)| *child == source && field == key && *parent == target)
    }

    pub fn numeric_index(&self, name: &str) -> Checked<usize> {
        let i = self.index(name)?;
        self.values[i].number()?;
        Ok(i)
    }

    // Both lists and pickers read the same validated query plan. Only lists
    // have a cell template. Row commands always use the original source schema.
    fn data_view(
        &self,
        list: &str,
        filter: Option<&str>,
        options: Option<&str>,
    ) -> Checked<(ListView, Option<Arc<RowSchema>>)> {
        let source = self.list_index(list)?;
        let filter = filter.map(|s| self.string_index(s)).transpose()?;
        let grouped = self.grouped(source);
        if grouped && (options.is_some() || filter.is_some()) {
            return Err("apply filters in groupBy");
        }
        let mut schema = self.values[source].list()?.schema.clone();
        let plan = if let Some(options) = options {
            let schema = schema
                .as_mut()
                .ok_or("queries require a typed collection")?;
            crate::query::Query::parse(self, source, options, Arc::make_mut(schema))?
        } else {
            crate::query::Query::default()
        };
        Ok((ListView::new(source, filter, plan), schema))
    }

    #[cfg(feature = "sqlite")]
    pub(crate) fn page_db(&self) -> Option<&crate::storage::sqlite::Database> {
        match &self.storage {
            Some(Persistence::Sqlite(db)) if self.paged => Some(db),
            _ => None,
        }
    }

    #[cfg(feature = "sqlite")]
    pub(crate) fn page_db_mut(&mut self) -> Option<&mut crate::storage::sqlite::Database> {
        match &mut self.storage {
            Some(Persistence::Sqlite(db)) if self.paged => Some(db),
            _ => None,
        }
    }

    #[cfg(feature = "sqlite")]
    pub fn selection(&self, view: &ListView) -> Checked<crate::storage::sqlite::Selection<'_>> {
        let text = view
            .filter
            .map(|i| self.values[i].text())
            .transpose()?
            .unwrap_or("");
        self.page_db().ok_or("SQLite store is not open")?.selection(
            &self.members,
            view.source,
            &view.plan,
            text,
        )
    }

    #[cfg(feature = "sqlite")]
    pub fn move_page(
        &mut self,
        id: usize,
        table: &mut crate::Table,
        reveal: Option<i64>,
    ) -> Checked<()> {
        let view = self.list_view(id)?;
        // A sort change invalidates all cursors in the current window.
        let previous = view.page.as_ref().filter(|_| reveal.is_none());
        let page = self
            .selection(view)?
            .page(table, view.len(), reveal, previous)?;
        self.lists.get_mut(&id).unwrap().install_page(page, table);
        self.label_updates = None;
        Ok(())
    }

    // Keyboard navigation already knows the absolute index. Load the window
    // once, then publish it atomically with the signal and all dependent views.
    #[cfg(feature = "sqlite")]
    pub(crate) fn select_index(
        &mut self,
        id: usize,
        index: usize,
        pool: &mut [Node],
    ) -> Checked<u64> {
        let Node::Table(table) = &pool[id] else {
            return Err("expected table");
        };
        let view = self.list_view(id)?;
        let mut spec = table.clone();
        spec.first = table
            .first
            .clamp((index + 1).saturating_sub(table.visible), index);
        let page = self
            .selection(view)?
            .page(&spec, view.len(), None, view.page.as_ref())?;
        let selected = page
            .get(index)
            .ok_or("table index out of range")?
            .row
            .task
            .id;
        let mut next = self.values.clone();
        next[self.writable(&table.signal)?] = Value::Number(selected as i64);
        let mut cache = Selections::default();
        cache.pages.insert(id, page);
        self.commit_prepared(next, pool, None, self.last_task, cache)?;
        Ok(selected)
    }

    // Fetch every affected window before publishing any part of a filter or
    // selection change. SQLite errors leave the previous frame intact.
    #[cfg(feature = "sqlite")]
    fn stage_pages(
        &self,
        pool: &[Node],
        next: &[Value],
        dirty: &[bool],
        cache: &mut Selections,
    ) -> Checked<HashMap<usize, crate::list::Page>> {
        let mut pages = std::mem::take(&mut cache.pages);
        let Some(db) = self.page_db() else {
            return Ok(pages);
        };
        for (&id, view) in &self.lists {
            if !self.members.contains(&view.source) || pages.contains_key(&id) {
                continue;
            }
            let Node::Table(table) = &pool[id] else {
                return Err("expected paged table");
            };
            let signal = self.indices[&table.signal];
            let selected = next[signal].number()?;
            let reset = view.page.is_none() || view.filter.is_some_and(|i| dirty[i]);
            let refresh = reset || dirty[view.source] || view.plan.changed(dirty);
            if !refresh && (!dirty[signal] || view.position(selected as u64).is_some()) {
                continue;
            }
            let filter = view
                .filter
                .map(|i| next[i].text())
                .transpose()?
                .unwrap_or("");
            let selection = db.selection(&self.members, view.source, &view.plan, filter)?;
            let mut spec = table.clone();
            if reset {
                spec.first = 0;
            }
            let total = if refresh {
                selection.count(None, cache)?
            } else {
                view.len()
            };
            let previous = view.page.as_ref().filter(|_| !refresh);
            pages.insert(id, selection.page(&spec, total, Some(selected), previous)?);
        }
        db.check_version()?;
        Ok(pages)
    }

    pub fn sort_table(&mut self, id: usize, table: &mut crate::Table) {
        let selected = self.value(&table.signal).unwrap();
        let rows = self.lists.get_mut(&id).unwrap();
        rows.sort_table(table, &self.values);
        table.first = 0;
        table.reveal(rows, selected);
        self.label_updates = None;
    }

    fn collection_view<'a>(&self, source: &'a str) -> Checked<(&'a str, ListView, Arc<RowSchema>)> {
        let (list, rest) = source.split_once(' ').ok_or("missing collection filter")?;
        let (filter, options) = rest
            .split_once(' ')
            .map_or((rest, None), |(f, q)| (f, Some(q)));
        let (view, schema) = self.data_view(list, (filter != "-").then_some(filter), options)?;
        let schema = schema
            .filter(|_| !self.grouped(view.source))
            .ok_or("expected typed collection")?;
        Ok((list, view, schema))
    }

    fn add_picker(&mut self, id: usize, picker: &crate::Picker) -> Checked<()> {
        let (list, mut view, schema) = self.collection_view(&picker.source)?;
        for key in std::iter::once(&picker.field).chain(&picker.detail) {
            if !schema.columns.contains_key(key) {
                return Err("unknown picker field");
            }
        }
        match &picker.action {
            PickerAction::Bind(signal) => {
                self.writable(signal)?;
            }
            PickerAction::Row {
                name,
                inputs,
                status,
            } => {
                let command = Command::parse_row(self, list, name, inputs, status)?;
                view.commands.insert(name.clone(), command);
            }
        }
        self.lists.insert(id, view);
        Ok(())
    }

    pub fn add_list<'a>(
        &mut self,
        id: usize,
        list: &str,
        filter: Option<&str>,
        options: Option<&str>,
        lines: impl Iterator<Item = &'a str>,
        row_actions: bool,
    ) -> Checked<()> {
        let (mut view, schema) = self.data_view(list, filter, options)?;
        view.set_template(
            lines,
            schema.as_deref(),
            self.grouped(view.source),
            |name, input, status| {
                if !row_actions {
                    return Err("row commands require RSH10");
                }
                Command::parse_row(self, list, name, input, status)
            },
        )?;
        self.lists.insert(id, view);
        Ok(())
    }

    pub fn row_commands(&self) -> impl Iterator<Item = &Command> {
        self.lists.values().flat_map(|view| view.commands.values())
    }

    fn row_position(&self, source: usize, id: u64) -> Option<usize> {
        self.lists
            .values()
            .find(|v| v.source == source)?
            .source_position(id)
    }

    pub fn row_record(&self, name: &str, id: u64) -> Option<&Fields> {
        let source = self.index(name).ok()?;
        self.values[source]
            .list()
            .ok()?
            .record(self.row_position(source, id)?)
    }

    pub fn publish_row(
        &mut self,
        name: &str,
        id: u64,
        patch: RowChange<Fields>,
        status: &str,
        pool: &mut [Node],
    ) -> Checked<()> {
        let i = self.list_index(name)?;
        let pos = self.row_position(i, id).ok_or("missing row")?;
        let mut next = self.values.clone();
        next[self.string_index(status)?] = Value::Text("Ready".into());
        let Value::List(tasks) = &mut next[i] else {
            unreachable!()
        };
        let tasks = Arc::make_mut(tasks);
        let change = match patch {
            RowChange::Update(row) => tasks.update_row(pos, row)?,
            RowChange::Remove => tasks.edit(pos, ListAction::Remove, pos),
        };
        self.commit_change(next, pool, Some((i, change)), self.last_task)
    }

    pub fn list_view(&self, id: usize) -> Checked<&ListView> {
        self.lists.get(&id).ok_or("expected list")
    }

    /// Populate an already validated replacement without modifying the live
    /// graph until evaluation succeeds. Always use the new computed formulas.
    pub fn inherit(
        &mut self,
        old: &mut Self,
        pool: &mut [Node],
        shared_store: bool,
    ) -> Checked<()> {
        let mut next = self.values.clone();
        for (name, &i) in &self.indices {
            let Some(&j) = old.indices.get(name) else {
                continue;
            };
            // A freshly opened namespace owns its data, even if empty.
            if ((self.storage.is_some() || self.paged || old.paged) && self.members.contains(&i))
                || self.expressions[i].is_some()
                || old.expressions[j].is_some()
                || self.row_schema(name) != old.row_schema(name)
                || std::mem::discriminant(&next[i]) != std::mem::discriminant(&old.values[j])
            {
                continue;
            }
            next[i] = old.values[j].clone();
        }

        // Boot-time values never reach the host during a reload.
        let watchers = std::mem::take(&mut self.watchers);
        if shared_store && self.paged {
            self.storage = old.storage.take();
        }
        if let Err(err) = self.commit(next, pool) {
            if shared_store && self.paged {
                old.storage = self.storage.take();
            }
            return Err(err);
        }
        self.watchers = watchers;
        self.last_task = self.last_task.max(old.last_task);
        if shared_store && !self.paged {
            self.storage = old.storage.take();
        }
        self.pending = old.take_effects();
        self.pending_text = old.take_text_effects();
        for (i, name) in &self.watchers {
            let prev = old
                .watchers
                .iter()
                .find(|(_, n)| n == name)
                .map(|(j, _)| &old.values[*j]);
            if prev == Some(&self.values[*i]) {
                continue;
            }
            match &self.values[*i] {
                Value::Number(n) => self.pending.push(Effect {
                    name: name.clone(),
                    previous: prev.and_then(|v| v.number().ok()),
                    value: *n,
                }),
                Value::Text(s) => self.pending_text.push(Effect {
                    name: name.clone(),
                    previous: prev.and_then(|v| v.text().ok()).map(str::to_owned),
                    value: s.to_string(),
                }),
                Value::List(_) => unreachable!("list effects are rejected at load time"),
            }
        }
        Ok(())
    }

    pub fn save_status(&self) -> SaveStatus {
        self.storage
            .as_ref()
            .map_or(SaveStatus::Saved, Persistence::status)
    }

    pub fn flush(&self) -> Checked<()> {
        if let Some(p) = &self.storage {
            p.flush()?;
        }
        Ok(())
    }

    pub fn model_member(&self, name: &str) -> bool {
        self.model
            && self
                .indices
                .get(name)
                .is_some_and(|i| self.members.contains(i))
    }

    pub fn bind_storage(&mut self, plan: &Plan) -> Checked<()> {
        self.model = plan.model;
        self.members = plan
            .names
            .iter()
            .map(|name| self.list_index(name))
            .collect::<Checked<_>>()?;
        self.relations = plan
            .relations
            .iter()
            .map(|r| {
                (
                    self.members[r.child],
                    r.field.clone(),
                    self.members[r.parent],
                )
            })
            .collect();
        Ok(())
    }

    // Validate the proposed graph as a whole. Parents and children can arrive
    // in either order, including during startup and in-memory hot reload.
    fn check_relations(
        &self,
        next: &[Value],
        dirty: &[bool],
        change: Option<(usize, Change)>,
    ) -> Checked<()> {
        if matches!(change, Some((_, Change::Swap(..) | Change::Toggle(_)))) {
            return Ok(());
        }
        for (child, field, parent) in &self.relations {
            if !dirty[*child] && !dirty[*parent] {
                continue;
            }
            let children = next[*child].list()?;
            let parents = next[*parent].list()?;
            let id = |pos| match children.record(pos).and_then(|row| row.get(field)) {
                Some(Field::Number(n)) if *n > 0 => Ok(*n as u64),
                _ => Err("expected positive reference ID"),
            };
            if let Some((source, edit)) = change {
                // A single edit can only introduce a new reference on append
                // or update, and only a removal can invalidate existing ones.
                match edit {
                    Change::Remove(_) if source == *parent => (),
                    Change::Append | Change::Update(_) if source == *child => {
                        let pos = if let Change::Update(pos) = edit {
                            pos
                        } else {
                            children.len() - 1
                        };
                        let target = id(pos)?;
                        if !parents.iter().any(|p| p.id == target) {
                            return Err("referenced record does not exist");
                        }
                        continue;
                    }
                    _ => continue,
                }
            }
            let ids: HashSet<_> = parents.iter().map(|p| p.id).collect();
            for pos in 0..children.len() {
                if !ids.contains(&id(pos)?) {
                    return Err("referenced record does not exist");
                }
            }
        }
        Ok(())
    }

    pub fn open_storage(
        &mut self,
        root: &std::path::Path,
        plan: &Plan,
        pool: &mut [Node],
    ) -> Checked<()> {
        let name = &plan.names[0];
        let namespace = &plan.namespace;
        let i = self.members[0];
        if self.row_schema(name).is_some() {
            #[cfg(not(feature = "sqlite"))]
            return Err("persistent collections require the sqlite feature");
            #[cfg(feature = "sqlite")]
            {
                let schemas = plan
                    .names
                    .iter()
                    .map(|name| self.row_schema(name).unwrap())
                    .collect();
                let (db, rows) = crate::storage::sqlite::Database::open(
                    root,
                    plan,
                    schemas,
                    self.list_limit,
                    self.paged,
                )?;
                if self.paged {
                    self.storage = Some(Persistence::Sqlite(Box::new(db)));
                    return self.commit(self.values.clone(), pool);
                }
                let mut next = self.values.clone();
                for (&member, tasks) in self.members.iter().zip(rows) {
                    next[member] = Value::List(Arc::new(tasks));
                }
                self.commit(next, pool)?;
                self.storage = Some(Persistence::Sqlite(Box::new(db)));
                return Ok(());
            }
        }
        let (store, last, tasks) = Store::open(root, namespace, name, self.list_limit)?;
        let mut next = self.values.clone();
        next[i] = Value::List(Arc::new(Tasks::new(tasks)));
        self.commit(next, pool)?;
        self.last_task = last;
        self.storage = Some(Persistence::new(store, self.save_mode)?);
        Ok(())
    }

    pub fn change_task(
        &mut self,
        i: usize,
        pos: usize,
        action: ListAction,
        target: usize,
        pool: &mut [Node],
    ) -> Checked<()> {
        let mut next = self.values.clone();
        // At a filtered boundary the target is the row itself. Keep the
        // source Arc so a later query can reuse the view's index and rows.
        if pos == target && matches!(action, ListAction::Up | ListAction::Down) {
            return self.commit(next, pool);
        }
        let Value::List(tasks) = &mut next[i] else {
            unreachable!()
        };
        let change = Arc::make_mut(tasks).edit(pos, action, target);
        self.commit_change(next, pool, Some((i, change)), self.last_task)
    }

    pub fn set_many(&mut self, changes: &[(&str, i64)], pool: &mut [Node]) -> Checked<()> {
        let mut next = self.values.clone();
        for &(name, value) in changes {
            next[self.writable(name)?] = Value::Number(value);
        }
        self.commit(next, pool)
    }

    pub fn dispatch(&mut self, action: WriteAction, pool: &mut [Node]) -> Checked<()> {
        let mut next = self.values.clone();
        match action {
            WriteAction::Add(i, n) => {
                next[i] = Value::Number(next[i].number()?.checked_add(n).ok_or("signal overflow")?)
            }
            WriteAction::Set(i, n) => next[i] = Value::Number(n),
            WriteAction::Clear(i) => next[i] = Value::Text("".into()),
            WriteAction::Push(i, draft) => {
                let text = self.values[draft].text()?.trim();
                if text.is_empty() {
                    return Err("Enter a task first");
                }
                let Value::List(tasks) = &mut next[i] else {
                    unreachable!()
                };
                if tasks.len() >= self.list_limit {
                    return Err("List is full");
                }
                let id = self.last_task.checked_add(1).ok_or("task ID overflow")?;
                Arc::make_mut(tasks).push(Task {
                    id,
                    text: text.into(),
                    done: false,
                });
                next[draft] = Value::Text("".into());
                return self.commit_change(next, pool, Some((i, Change::Append)), id);
            }
        }
        self.commit(next, pool)
    }

    fn commit(&mut self, next: Vec<Value>, pool: &mut [Node]) -> Checked<()> {
        self.commit_change(next, pool, None, self.last_task)
    }

    fn commit_change(
        &mut self,
        next: Vec<Value>,
        pool: &mut [Node],
        change: Option<(usize, Change)>,
        last_task: u64,
    ) -> Checked<()> {
        self.commit_prepared(next, pool, change, last_task, Selections::default())
    }

    fn commit_prepared(
        &mut self,
        next: Vec<Value>,
        pool: &mut [Node],
        change: Option<(usize, Change)>,
        last_task: u64,
        mut cache: Selections,
    ) -> Checked<()> {
        // Failures during evaluation leave the whole previous commit observable.
        let (next, dirty) = self.evaluate(next, change, None, &mut cache)?;
        if self.paged && self.members.iter().any(|&i| dirty[i]) {
            return Err("paged SQLite collections are read-only");
        }
        #[cfg(feature = "sqlite")]
        {
            cache.pages = self.stage_pages(pool, &next, &dirty, &mut cache)?;
        }
        // A failed write must leave the draft, rows and pending events untouched.
        if let Some(store) = &mut self.storage {
            let mut writes = Vec::new();
            for (member, &i) in self.members.iter().enumerate() {
                if dirty[i] {
                    writes.push(crate::storage::CollectionWrite {
                        member,
                        tasks: next[i].list()?,
                        #[cfg(feature = "sqlite")]
                        edit: change
                            .filter(|(source, _)| *source == i)
                            .map(|(_, edit)| edit),
                    });
                }
            }
            if !writes.is_empty() {
                store.save(last_task, &writes)?;
            }
        }
        self.last_task = last_task;
        self.publish_frame(pool, next, dirty, change, cache);
        Ok(())
    }

    #[cfg(feature = "sqlite")]
    pub(crate) fn edit_cells(
        &mut self,
        batch: &crate::table_edit::Batch,
        undo: bool,
        pool: &mut [Node],
    ) -> Checked<()> {
        let node = batch.node;
        let Node::Table(table) = &pool[node] else {
            return Err("expected table");
        };
        let source = self.list_view(node)?.source;
        let member = self
            .members
            .iter()
            .position(|&m| m == source)
            .ok_or("expected persisted table")?;
        let db = self.page_db().ok_or("expected SQLite paging")?;
        let mut next = self.values.clone();
        next[self.writable(&table.signal)?] = Value::Number(batch.anchor as i64);
        let mut cache = Selections::default();
        let (next, dirty) = db.edit_cells(member, &batch.changes, undo, || {
            let (next, mut dirty) = self.evaluate(next, None, Some(source), &mut cache)?;
            cache.pages = self.stage_pages(pool, &next, &dirty, &mut cache)?;
            // The collection signal itself remains an empty schema placeholder.
            dirty[source] = false;
            Ok((next, dirty))
        })?;
        self.publish_frame(pool, next, dirty, None, cache);
        Ok(())
    }

    // All fallible reads and writes have completed. Publish a single frame.
    fn publish_frame(
        &mut self,
        pool: &mut [Node],
        next: Vec<Value>,
        dirty: [bool; LIMIT],
        change: Option<(usize, Change)>,
        _cache: Selections,
    ) {
        #[cfg(feature = "sqlite")]
        let mut pages = _cache.pages;
        self.label_updates.get_or_insert_default().clear();
        for (&id, view) in &mut self.lists {
            #[cfg(feature = "sqlite")]
            if self.paged && self.members.contains(&view.source) {
                if let Node::Table(table) = &mut pool[id] {
                    if let Some(page) = pages.remove(&id) {
                        view.install_page(page, table);
                        self.label_updates = None;
                    } else if dirty[self.indices[&table.signal]] {
                        self.label_updates = None;
                    }
                }
                continue;
            }
            let changed = dirty[view.source]
                || view.filter.is_some_and(|i| dirty[i])
                || view.plan.changed(&dirty);
            if changed {
                let query = view.filter.map(|i| next[i].text().unwrap()).unwrap_or("");
                self.label_updates = None;
                let edit = change
                    .filter(|(i, _)| *i == view.source)
                    .map(|(_, edit)| edit);
                view.update(&next, &dirty, query, edit);
            }
            if let Node::Table(table) = &mut pool[id] {
                let signal = self.indices[&table.signal];
                if changed || dirty[signal] {
                    if view.filter.is_some_and(|i| dirty[i]) {
                        table.first = 0;
                    }
                    table.reveal(view, next[signal].number().unwrap());
                    self.label_updates = None;
                }
            }
            if let Node::Overlay(Overlay::Picker(picker)) = &mut pool[id]
                && let PickerAction::Bind(name) = &picker.action
            {
                let signal = self.indices[name];
                if changed || dirty[signal] {
                    let selected = next[signal].number().unwrap();
                    picker.selected = view
                        .position(selected as u64)
                        .map(|i| (i, view.picker_label(i, picker)));
                    self.label_updates = None;
                }
            }
        }
        for (id, binding) in &self.bindings {
            if binding.changed(&dirty) {
                pool[*id] = binding.render(&next);
                if matches!(
                    binding,
                    Binding::Progress(..)
                        | Binding::Chart(_)
                        | Binding::Checkbox(..)
                        | Binding::Select(..)
                ) {
                    self.label_updates = None;
                } else if let Some(ids) = &mut self.label_updates {
                    ids.push(*id);
                }
            }
        }
        for (i, name) in &self.watchers {
            if dirty[*i] {
                match (&self.values[*i], &next[*i]) {
                    (Value::Number(old), Value::Number(n)) => self.pending.push(Effect {
                        name: name.clone(),
                        previous: Some(*old),
                        value: *n,
                    }),
                    (Value::Text(old), Value::Text(s)) => self.pending_text.push(Effect {
                        name: name.clone(),
                        previous: Some(old.to_string()),
                        value: s.to_string(),
                    }),
                    _ => unreachable!("effect types are fixed at load time"),
                }
            }
        }
        self.values = next;
    }

    fn evaluate(
        &self,
        mut next: Vec<Value>,
        change: Option<(usize, Change)>,
        edited_source: Option<usize>,
        cache: &mut Selections,
    ) -> Checked<(Vec<Value>, [bool; LIMIT])> {
        let mut dirty = [false; LIMIT];
        for (i, expression) in self.expressions.iter().enumerate() {
            if expression.is_none() {
                dirty[i] = next[i] != self.values[i];
            }
        }
        // Aggregate lookups must see a valid proposed model, even when a
        // single host reply replaces several related collections.
        self.check_relations(&next, &dirty, change)?;
        // The SQLite transaction already contains the proposed row. Only
        // invalidate counts and windows that read it directly or via a lookup.
        if let Some(source) = edited_source {
            dirty[source] = true;
        }
        let initialize = self.paged
            && self
                .lists
                .values()
                .any(|v| self.members.contains(&v.source) && v.page.is_none());
        for (i, expression) in self.expressions.iter().enumerate() {
            next[i] = match expression {
                Some(Expression::Arithmetic(expr))
                    if expr.a.changed(&dirty) || expr.b.changed(&dirty) =>
                {
                    Value::Number(expr.eval(&next)?)
                }
                Some(Expression::Aggregate(agg)) if initialize || agg.changed(&dirty) => {
                    #[cfg(feature = "sqlite")]
                    if let Some(db) = self.page_db()
                        && let Some(count) = agg.sqlite_count(db, &self.members, &next, cache)?
                    {
                        next[i] = count;
                        dirty[i] = next[i] != self.values[i];
                        continue;
                    }
                    agg.eval(&next, cache)?
                }
                _ => continue,
            };
            dirty[i] = next[i] != self.values[i];
        }
        Ok((next, dirty))
    }
}
