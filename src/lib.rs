//! Rattle Native desktop runtime.
//!
//! RSH2 through RSH24 represent an ordered forest in preorder. Key 0 is the implicit root.
mod aggregate;
pub mod bridge;
mod chart;
pub use chart::{Chart, ChartKind, Progress};
#[cfg(feature = "desktop")]
pub mod desktop;
/// Drawing-only build for hosts that supply their own event loop.
#[cfg(all(feature = "software-drawing", not(feature = "desktop")))]
pub mod desktop {
    mod display;
    pub mod drawing;
}
#[cfg(any(feature = "desktop", test))]
pub mod dev;
pub use bridge::{Bridge, RowChange};
mod host;
mod list;
#[path = "../compiler/src/modal.rt"]
mod modal;
#[path = "../compiler/src/overlay.rt"]
mod overlay;
mod overlay_manager;
mod popup;
pub use overlay::{Overlay, Picker, PickerAction, SearchSpec};
pub use popup::Popup;
mod query;
mod reactive;
#[cfg(feature = "desktop")]
mod settings;
mod storage;
#[path = "../compiler/src/style.rt"]
mod style;
#[path = "../compiler/src/table.rt"]
mod table_spec;
mod tasks;
pub use table_spec::{Column, Table};
mod table;
#[cfg(feature = "sqlite")]
mod table_edit;
pub use list::{Cell, ListAction, ListRow, ListView};
pub use reactive::{Effect, Task, valid_text};
use reactive::{Graph, WriteAction};
use std::collections::{HashMap, HashSet};
use std::mem::discriminant;
pub use storage::{SaveMode, SaveStatus};
pub use style::Style;
#[cfg(feature = "sqlite")]
pub use table_edit::TableEditError;

pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_LIST_LIMIT: usize = 128;
pub const MAX_LIST_LIMIT: usize = 10_000;
const MAX_NODES: usize = 64;
const MAX_DEPTH: usize = 16;
type Checked<T> = Result<T, &'static str>;

#[derive(Debug, PartialEq)]
pub enum Node {
    Text(String),
    Value(usize),
    Number(i64),
    Progress(Progress),
    Chart(Chart),
    Button(String),
    Overlay(Overlay),
    Table(Box<Table>),
    MenuItem {
        label: String,
        separator: bool,
    },
    Dialog(String),
    Close(String),
    Commit(String),
    Checkbox {
        signal: String,
        label: String,
        checked: bool,
    },
    Input {
        signal: String,
        placeholder: String,
        value: String,
    },
    List {
        list: String,
        filter: Option<String>,
    },
    Checklist {
        list: String,
        filter: String,
    },
    Row,
    Column,
}

impl Node {
    fn has_edge(&self) -> bool {
        matches!(
            self,
            Self::Button(_)
                | Self::MenuItem { .. }
                | Self::Commit(_)
                | Self::Overlay(Overlay::Dialog { .. } | Overlay::Tooltip { .. })
        )
    }

    fn role(&self) -> &'static str {
        match self {
            Self::Text(_) => "text",
            Self::Value(_) => "value",
            Self::Number(_) => "number",
            Self::Progress(_) => "progress",
            Self::Chart(_) => "chart",
            Self::Table(_) => "table",
            Self::Button(_)
            | Self::Overlay(_)
            | Self::Dialog(_)
            | Self::Close(_)
            | Self::Commit(_) => "button",
            Self::MenuItem { .. } => "menuitem",
            Self::Checkbox { .. } => "checkbox",
            Self::Input { .. } => "input",
            Self::List { .. } | Self::Checklist { .. } => "list",
            Self::Row => "row",
            Self::Column => "column",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    key: usize,
    parent: usize,
    id: usize,
}

#[derive(Debug)]
pub struct Item<'a> {
    pub slot: usize,
    pub key: usize,
    pub parent: usize,
    pub name: Option<&'a str>,
    pub node: &'a Node,
    pub style: &'a Style,
}

#[derive(Debug, PartialEq, Eq)]
enum Op {
    Keep,
    Move(usize, usize),
    Put(Entry),
}

#[derive(Debug)]
enum Edge {
    Navigate { to: usize, patch: Vec<Op> },
    Write(WriteAction),
    Host(host::Command),
}

#[derive(Debug)]
pub struct Runtime {
    #[cfg(feature = "sqlite")]
    filters: reactive::filters::Filters,
    #[cfg(feature = "sqlite")]
    history: table_edit::History,
    revision: u64,
    host: host::Host,
    title: String,
    persistence: Option<storage::Plan>,
    data_dir: Option<std::path::PathBuf>,
    pool: Vec<Node>,
    styles: style::Sheet,
    graph: Graph,
    names: HashMap<usize, String>,
    edges: HashMap<(usize, usize), Edge>,
    state: usize,
    count: usize,
    has_inputs: bool,
    mounted: Vec<Entry>,
    overlays: overlay_manager::OverlayManager,
}

fn number(word: &str) -> Checked<usize> {
    word.parse::<u32>()
        .map(|n| n as usize)
        .map_err(|_| "invalid integer")
}

fn pair(word: &str) -> Checked<(usize, usize)> {
    let (key, parent) = word.split_once(':').ok_or("expected key:parent")?;
    Ok((number(key)?, number(parent)?))
}

fn entry(word: &str, slot: usize, tree: bool) -> Checked<Entry> {
    let (key, parent, id) = if tree {
        let (path, payload) = word.rsplit_once(':').ok_or("expected key:parent:node")?;
        let (key, parent) = pair(path)?;
        (key, parent, number(payload)?)
    } else {
        (slot + 1, 0, number(word)?)
    };
    Ok(Entry { key, parent, id })
}

fn operation(word: &str, slot: usize, tree: bool) -> Checked<Op> {
    if word == "." {
        return Ok(Op::Keep);
    }
    if !tree {
        return Ok(Op::Put(entry(word, slot, false)?));
    }
    if let Some(path) = word.strip_prefix('M') {
        let (key, parent) = pair(path)?;
        return Ok(Op::Move(key, parent));
    }
    let row = word.strip_prefix('P').ok_or("unknown tree operation")?;
    Ok(Op::Put(entry(row, slot, true)?))
}

// All moves read the same old tree. Two keys can exchange positions in one patch.
fn apply(old: &[Entry], patch: &[Op]) -> Checked<Vec<Entry>> {
    patch
        .iter()
        .enumerate()
        .map(|(i, op)| match *op {
            Op::Keep => old.get(i).copied().ok_or("keep past end of view"),
            Op::Move(key, parent) => {
                let source = old
                    .iter()
                    .find(|x| x.key == key)
                    .ok_or("unknown move source")?;
                Ok(Entry { parent, ..*source })
            }
            Op::Put(row) => Ok(row),
        })
        .collect()
}

// Check that the compiler actually reused unchanged keyed nodes.
fn canonical(old: &[Entry], slot: usize, row: Entry) -> Op {
    if old.get(slot) == Some(&row) {
        Op::Keep
    } else if old.iter().any(|x| x.key == row.key && x.id == row.id) {
        Op::Move(row.key, row.parent)
    } else {
        Op::Put(row)
    }
}

fn parse_node(line: &str, version: u8, graph: &mut Graph, id: usize) -> Checked<Node> {
    match line {
        "R" if version >= 2 => return Ok(Node::Row),
        "C" if version >= 2 => return Ok(Node::Column),
        _ => {}
    }
    let (kind, payload) = line.split_once(' ').ok_or("missing payload")?;
    if payload.trim().is_empty() || payload.len() > 512 {
        return Err("invalid node payload");
    }
    match kind {
        "T" => Ok(Node::Text(payload.into())),
        "B" => Ok(Node::Button(payload.into())),
        "V" => Ok(Node::Value(number(payload)?)),
        "M" if version >= 18 => Ok(Node::Dialog(payload.into())),
        "K" if version >= 18 => Ok(Node::Close(payload.into())),
        "W" if version >= 18 => Ok(Node::Commit(payload.into())),
        "G" if version >= 24 => graph.bind(id, kind, payload),
        "J" if version >= 23 => graph.bind(id, kind, payload),
        "Q" if version >= 21 => Ok(Node::Overlay(Overlay::command(payload)?)),
        "O" if version < 22 && payload.starts_with("pick ") => Err("data picker requires RSH22"),
        "O" if version < 21 && payload.starts_with("combo ") => Err("combobox requires RSH21"),
        "Y" if version >= 19 => Ok(Node::Overlay(Overlay::Menu {
            search: None,
            trigger: payload.into(),
        })),
        "A" | "F" if version >= 19 => Ok(Node::MenuItem {
            label: payload.into(),
            separator: kind == "F",
        }),
        "O" if version < 19 && payload.starts_with("choices ") => {
            Err("explicit choices require RSH19")
        }
        "O" if version >= 17 => graph.bind(id, kind, payload),
        "X" if version >= 16 => graph.bind(id, kind, payload),
        "P" | "Z" if version >= 15 => graph.bind(id, kind, payload),
        "D" | "L" | "I" | "H" => graph.bind(id, kind, payload),
        _ => Err("unknown node type"),
    }
}

fn snapshot(
    line: &str,
    state: usize,
    pool: &[Node],
    tree: bool,
    kinds: &mut HashMap<usize, std::mem::Discriminant<Node>>,
) -> Checked<Vec<Entry>> {
    let mut view = Vec::new();
    let mut seen = HashSet::new();
    let mut path = vec![0];
    for word in line.split(' ') {
        if view.len() == MAX_NODES {
            return Err("oversized snapshot");
        }
        let row = entry(word, view.len(), tree)?;
        let node = pool.get(row.id).ok_or("invalid node index")?;
        if row.key == 0 || !seen.insert(row.key) {
            return Err("zero or duplicate key");
        }
        if tree && *kinds.entry(row.key).or_insert(discriminant(node)) != discriminant(node) {
            return Err("key changed node type");
        }
        // A parent must still be open. This rejects cycles, leaves as parents
        // and attempts to go back into a subtree after it was closed.
        while path.last().is_some_and(|p| *p != row.parent) {
            path.pop();
        }
        if path.is_empty() {
            return Err("parent is not an open container");
        }
        match node {
            Node::Value(n) if *n != state => return Err("incorrect state value"),
            Node::Row | Node::Column | Node::Dialog(_) | Node::Overlay(Overlay::Menu { .. }) => {
                if path.len() > MAX_DEPTH {
                    return Err("nesting limit exceeded");
                }
                path.push(row.key);
            }
            _ => {}
        }
        view.push(row);
    }
    Ok(view)
}

impl Runtime {
    /// Drain signal effects to stdout, as in the CLI and built-in desktop host.
    pub fn print_effects(&mut self) {
        for event in self.take_text_effects() {
            println!("effect {} = {:?}", event.name, event.value);
        }
        for event in self.take_effects() {
            println!("effect {} = {}", event.name, event.value);
        }
    }

    pub fn load(bundle: &str) -> Checked<Self> {
        Self::load_at(bundle, 0)
    }

    fn load_at(bundle: &str, preferred: usize) -> Checked<Self> {
        if bundle.len() > MAX_BYTES {
            return Err("oversized bundle");
        }
        let mut lines = bundle.lines().peekable();
        let (version, header) = lines
            .next()
            .and_then(|line| line.split_once(' '))
            .ok_or("missing version")?;
        let version = match version {
            "PSH1" => 1,
            raw => raw
                .strip_prefix("RSH")
                .filter(|v| !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|v| (1..=24).contains(v))
                .ok_or("unknown bundle version")?,
        };
        let tree = version >= 2;
        let (count, title) = header.split_once(' ').ok_or("missing title")?;
        let count = number(count)?;
        if !(1..=128).contains(&count) || title.trim().is_empty() || title.len() > 512 {
            return Err("invalid title or state count");
        }
        let mut graph = Graph::default();
        if version >= 24 {
            table_spec::check_paging(bundle)?;
            graph.paged = true;
        }
        graph.list_limit = DEFAULT_LIST_LIMIT;
        let lists = version >= 5;
        let extended = version >= 4;
        let reactive = version >= 3;
        if reactive {
            while let Some(line) = lines.next_if(|line| {
                line.starts_with("G ")
                    || (version < 14 && (line.starts_with("D ") || line.starts_with("F ")))
                    || (version >= 9 && line.starts_with("V "))
                    || (extended && (line.starts_with("Q ") || line.starts_with("J ")))
            }) {
                graph.define(line)?;
            }
        }
        let persistence = if version == 12
            || (version >= 13 && lines.peek().is_some_and(|s| s.starts_with("M ")))
        {
            let line = lines
                .next_if(|s| s.starts_with("M ") && s.len() <= 512)
                .ok_or("expected application model")?;
            Some(storage::Plan::parse(line, &graph, true)?)
        } else if let Some(line) = lines.next_if(|s| lists && s.starts_with("P ")) {
            Some(storage::Plan::parse(line, &graph, version >= 11)?)
        } else {
            None
        };
        if let Some(plan) = &persistence {
            graph.bind_storage(plan)?;
        }
        // RSH14 resolves base signals and storage before query-dependent values.
        if version >= 14 {
            while let Some(line) = lines.next_if(|line| {
                line.starts_with("B ") || line.starts_with("D ") || line.starts_with("F ")
            }) {
                graph.define(line)?;
            }
        }
        let mut styles = style::Sheet::default();
        while let Some(line) = lines.next_if(|s| version >= 6 && s.starts_with("Y ")) {
            styles.add(&line[2..])?;
        }
        let mut names = HashMap::new();
        let mut used = HashSet::new();
        while let Some(line) = lines.next_if(|s| tree && s.starts_with("K ")) {
            let (raw, name) = line[2..].split_once(' ').ok_or("invalid key name")?;
            if names.len() >= count * MAX_NODES
                || name.is_empty()
                || name.len() > 512
                || !name.split('.').all(|segment| {
                    !segment.is_empty()
                        && segment
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                })
                || !used.insert(name)
                || names.insert(number(raw)?, name.to_owned()).is_some()
            {
                return Err("invalid or duplicate key name");
            }
        }
        let mut pool = Vec::new();
        while let Some(line) = lines.next_if(|s| s.starts_with("N ")) {
            if pool.len() >= count * MAX_NODES {
                return Err("oversized pool");
            }
            if let Some(header) = line.strip_prefix("N U ") {
                if !lists {
                    return Err("list requires RSH5 or later");
                }
                let (list, filter) = header.split_once(' ').ok_or("missing list filter")?;
                let (filter, options) = if let Some((name, options)) = filter.split_once(' ') {
                    if version < 13 || header.len() > 512 {
                        return Err("invalid list query");
                    }
                    (name, Some(options))
                } else {
                    (filter, None)
                };
                let filter = (filter != "-").then_some(filter);
                let template =
                    std::iter::from_fn(|| lines.next_if(|s| s.starts_with("W ")).map(|s| &s[2..]));
                graph.add_list(pool.len(), list, filter, options, template, version >= 10)?;
                pool.push(Node::List {
                    list: list.into(),
                    filter: filter.map(str::to_owned),
                });
            } else {
                pool.push(parse_node(&line[2..], version, &mut graph, pool.len())?);
            }
        }
        let mut views = Vec::new();
        let mut buttons = 0;
        let mut dialog_scopes = Vec::new();
        let mut kinds = HashMap::new();
        for state in 0..count {
            let line = lines
                .next()
                .and_then(|s| s.strip_prefix("S "))
                .ok_or("expected snapshot")?;
            let view = snapshot(line, state, &pool, tree, &mut kinds)?;
            if version >= 18 {
                let rows: Vec<_> = view
                    .iter()
                    .map(|row| {
                        let kind = match pool[row.id] {
                            Node::Dialog(_) => b'M',
                            Node::Column => b'C',
                            Node::Close(_) => b'K',
                            Node::Commit(_) => b'W',
                            Node::Overlay(Overlay::Menu { .. }) => b'Y',
                            Node::MenuItem {
                                separator: true, ..
                            } => b'F',
                            Node::MenuItem {
                                separator: false, ..
                            } => b'A',
                            Node::Overlay(Overlay::Select { .. } | Overlay::Picker(_)) => b'S',
                            Node::Overlay(_) => b'O',
                            Node::List { .. } | Node::Checklist { .. } | Node::Table(_) => b'U',
                            _ => b'-',
                        };
                        (row.key, row.parent, kind)
                    })
                    .collect();
                let scopes = modal::validate(&rows)?;
                if scopes.nested_menu && version < 20 {
                    return Err("menus inside dialogs require RSH20");
                }
                dialog_scopes.push(scopes.owners);
            }
            buttons += view.iter().filter(|row| pool[row.id].has_edge()).count();
            views.push(view);
        }
        if names.keys().any(|k| !kinds.contains_key(k)) {
            return Err("name for unknown key");
        }
        let mut styled = HashSet::new();
        let mut has_inputs = false;
        for (screen, view) in views.iter().enumerate() {
            for (slot, row) in view.iter().enumerate() {
                has_inputs |= matches!(pool[row.id], Node::Input { .. })
                    && dialog_scopes
                        .get(screen)
                        .is_none_or(|scopes| scopes[slot].is_none());
                if let Some(name) = names.get(&row.key)
                    && styled.insert(row.key)
                {
                    styles.attach(name, pool[row.id].role())?;
                }
            }
        }
        styles.finish()?;
        let mut edges = HashMap::new();
        for line in lines {
            let mut words = line.split(' ');
            let kind = words.next();
            let from = number(words.next().ok_or("missing source")?)?;
            let slot = number(words.next().ok_or("missing button slot")?)?;
            let old = views.get(from).ok_or("unknown source")?;
            if !old.get(slot).is_some_and(|row| pool[row.id].has_edge()) {
                return Err("event source must be a button");
            }
            let typed = kind == Some("T") && version >= 8;
            let insert = kind == Some("C") && version >= 11;
            if insert || typed || (kind == Some("H") && version >= 7) {
                let fields = words.take(5).collect::<Vec<_>>();
                let command = host::Command::parse(&graph, &fields, typed, insert)?;
                if edges.insert((from, slot), Edge::Host(command)).is_some() {
                    return Err("duplicate host action");
                }
                continue;
            }
            if kind == Some("A") && reactive {
                let fields = words.by_ref().take(3).collect::<Vec<_>>();
                let action = graph.action(&fields)?;
                if words.next().is_some()
                    || edges.insert((from, slot), Edge::Write(action)).is_some()
                {
                    return Err("invalid or duplicate signal action");
                }
                continue;
            }
            if kind != Some("E") {
                return Err("expected edge");
            }
            let to = number(words.next().ok_or("missing destination")?)?;
            let new = views.get(to).ok_or("unknown destination")?;
            let patch = words
                .take(MAX_NODES + 1)
                .enumerate()
                .map(|(i, w)| operation(w, i, tree))
                .collect::<Checked<Vec<_>>>()?;
            if apply(old, &patch)? != *new {
                return Err("patch disagrees with snapshot");
            }
            if tree
                && patch
                    .iter()
                    .enumerate()
                    .any(|(i, op)| *op != canonical(old, i, new[i]))
            {
                return Err("noncanonical tree patch");
            }
            if edges
                .insert((from, slot), Edge::Navigate { to, patch })
                .is_some()
            {
                return Err("duplicate edge");
            }
        }
        if edges.len() != buttons {
            return Err("missing button edge");
        }
        let state = if preferred < count { preferred } else { 0 };
        Ok(Self {
            data_dir: None,
            revision: 0,
            #[cfg(feature = "sqlite")]
            filters: Default::default(),
            #[cfg(feature = "sqlite")]
            history: Default::default(),
            host: host::Host::default(),
            count,
            title: title.into(),
            persistence,
            styles,
            names,
            pool,
            graph,
            edges,
            state,
            has_inputs,
            mounted: views.swap_remove(state),
            overlays: overlay_manager::OverlayManager::new(dialog_scopes),
        })
    }

    /// A host can skip reconciliation between successful writes, navigation
    /// and reloads. A changed revision need not imply changed pixels.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Text, number and input bindings affected by one successful commit.
    /// None means the renderer needs a fresh snapshot, including when it
    /// skipped a revision. Multiple mounted items may share a pool entry.
    pub fn changed_labels_since(&self, revision: u64) -> Option<impl Iterator<Item = Item<'_>>> {
        if self.revision != revision.wrapping_add(1) {
            return None;
        }
        let ids = self.graph.label_updates.as_ref()?;
        Some(
            self.items()
                .filter(move |item| ids.contains(&self.mounted[item.slot].id)),
        )
    }

    fn committed(&mut self) -> Checked<()> {
        self.refresh_picker();
        self.host.observe(&self.graph);
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    /// Look up or update a string signal even when no input is mounted.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.graph.text(name)
    }

    #[cfg(not(feature = "sqlite"))]
    pub fn input_text(&self, name: &str) -> Option<&str> {
        self.text(name)
    }

    #[cfg(feature = "desktop")]
    fn draft_generation(&self) -> u64 {
        #[cfg(feature = "sqlite")]
        {
            self.filters.generation
        }
        #[cfg(not(feature = "sqlite"))]
        {
            0
        }
    }

    pub fn set_text(&mut self, name: &str, value: &str) -> Checked<()> {
        self.graph.set_text(name, value, &mut self.pool)?;
        #[cfg(feature = "sqlite")]
        self.filters.discard(name);
        self.committed()
    }

    pub fn take_text_effects(&mut self) -> Vec<Effect<String>> {
        self.graph.take_text_effects()
    }

    pub fn edit(&mut self, slot: usize, value: &str) -> Checked<()> {
        self.require_scope(slot)?;
        let row = self.mounted.get(slot).ok_or("input not mounted")?;
        let Node::Input { signal, .. } = &self.pool[row.id] else {
            return Err("expected input");
        };
        let signal = signal.clone();
        self.set_text(&signal, value)
    }

    pub fn is_clear(&self, slot: usize) -> bool {
        matches!(
            self.edges.get(&(self.state, slot)),
            Some(Edge::Write(WriteAction::Clear(_)))
        )
    }

    /// Enter submits when exactly one mounted push or host action reads the input.
    pub fn submit(&mut self, slot: usize) -> Checked<()> {
        self.submit_where(slot, |_| true)
    }

    // The desktop knows which mounted controls participate in its current layout.
    fn submit_where(&mut self, slot: usize, visible: impl Fn(usize) -> bool) -> Checked<()> {
        self.require_scope(slot)?;
        let row = self.mounted.get(slot).ok_or("input not mounted")?;
        let Node::Input { signal, .. } = &self.pool[row.id] else {
            return Err("expected input");
        };
        let draft = self.graph.string_index(signal)?;
        let mut buttons = self.edges.iter().filter_map(|(&(state, slot), edge)| {
            let matches = match edge {
                Edge::Write(WriteAction::Push(_, i)) => *i == draft,
                Edge::Host(command) => command.reads(signal),
                _ => false,
            };
            (state == self.state && self.in_scope(slot) && matches && visible(slot)).then_some(slot)
        });
        if let (Some(button), None) = (buttons.next(), buttons.next()) {
            self.click(button)?;
        }
        Ok(())
    }

    pub fn list_view(&self, slot: usize) -> Checked<&ListView> {
        let row = self.mounted.get(slot).ok_or("list not mounted")?;
        if !matches!(
            self.pool[row.id],
            Node::List { .. } | Node::Checklist { .. }
        ) {
            return Err("expected list");
        }
        self.graph.list_view(row.id)
    }

    pub fn tasks(&self, slot: usize) -> Checked<Vec<&Task>> {
        Ok(self.list_view(slot)?.tasks().collect())
    }

    pub fn list_action(&mut self, slot: usize, id: u64, action: ListAction) -> Checked<()> {
        self.require_scope(slot)?;
        let view = self.list_view(slot)?;
        let (pos, target) = view.target(id, action)?;
        self.graph
            .change_task(view.source, pos, action, target, &mut self.pool)?;
        self.committed()
    }

    pub fn toggle_task(&mut self, slot: usize, id: u64) -> Checked<()> {
        self.list_action(slot, id, ListAction::Toggle)
    }

    pub fn remove_task(&mut self, slot: usize, id: u64) -> Checked<()> {
        self.list_action(slot, id, ListAction::Remove)
    }

    /// Opt in to restoring and saving the list declared by persist.
    /// Plain load() always runs in memory, even for a bundle with a persist record.
    pub fn load_in(bundle: &str, root: &std::path::Path) -> Checked<Self> {
        Self::load_with_list_limit(bundle, Some(root), DEFAULT_LIST_LIMIT)
    }

    /// Applies to both persisted snapshots and pushes, including after reload.
    pub fn load_with_list_limit(
        bundle: &str,
        root: Option<&std::path::Path>,
        limit: usize,
    ) -> Checked<Self> {
        Self::load_with_options(bundle, root, limit, SaveMode::Synchronous)
    }

    /// Background mode queues plain-list snapshots. SQLite collections commit synchronously.
    /// Inspect save_status() and call flush_saves() before releasing the runtime.
    pub fn load_with_options(
        bundle: &str,
        root: Option<&std::path::Path>,
        limit: usize,
        mode: SaveMode,
    ) -> Checked<Self> {
        if !(1..=MAX_LIST_LIMIT).contains(&limit) {
            return Err("list limit must be between 1 and 10000");
        }
        let mut ui = Self::load(bundle)?;
        ui.graph.list_limit = limit;
        ui.graph.save_mode = mode;
        ui.data_dir = root.map(std::path::Path::to_owned);
        ui.open_storage()?;
        Ok(ui)
    }

    pub fn save_status(&self) -> SaveStatus {
        self.graph.save_status()
    }

    /// Wait for the latest snapshot, retrying a previous background failure.
    pub fn flush_saves(&mut self) -> Checked<()> {
        self.graph.flush()
    }

    fn open_storage(&mut self) -> Checked<()> {
        if let (Some(root), Some(plan)) = (&self.data_dir, &self.persistence) {
            self.graph.open_storage(root, plan, &mut self.pool)?;
        }
        Ok(())
    }

    /// Replace the program atomically, carrying over compatible writable
    /// signals by name. Snapshot selection uses the original screen number.
    pub fn reload(&mut self, bundle: &str) -> Checked<()> {
        let mut next = Self::load_at(bundle, self.state)?;
        self.host.validate_program(&next)?;
        next.data_dir = self.data_dir.clone();
        next.graph.list_limit = self.graph.list_limit;
        next.graph.save_mode = self.graph.save_mode;
        let shared = if next.persistence == self.persistence {
            if next.graph.paged != self.graph.paged {
                return Err("reopen the application to change SQLite paging mode");
            }
            if self.persistence.as_ref().is_some_and(|p| {
                p.names
                    .iter()
                    .any(|name| next.graph.row_schema(name) != self.graph.row_schema(name))
            }) {
                return Err("persisted collection schema changed");
            }
            true
        } else {
            // A changed declaration in the same namespace still names the
            // live database. Reject it before attempting to acquire our lock.
            if self.data_dir.is_some()
                && let (Some(old), Some(new)) = (&self.persistence, &next.persistence)
                && old.model
                && new.model
                && old.namespace == new.namespace
            {
                return Err("persisted model members or relations changed");
            }
            self.flush_saves()?;
            next.open_storage()?;
            false
        };
        next.graph
            .inherit(&mut self.graph, &mut next.pool, shared)?;
        next.graph.label_updates = None;
        self.host.reload(&next, self.persistence.as_ref());
        next.host = std::mem::take(&mut self.host);
        next.revision = self.revision;
        *self = next;
        self.committed()
    }

    /// Current signal or computed value, independent of the mounted screen.
    pub fn value(&self, name: &str) -> Option<i64> {
        self.graph.value(name)
    }

    /// Commit a batch atomically. The last assignment to each signal wins.
    pub fn set_many(&mut self, changes: &[(&str, i64)]) -> Checked<()> {
        self.graph.set_many(changes, &mut self.pool)?;
        self.committed()
    }

    /// Drain initial and committed effects, in declaration order per commit.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.graph.take_effects()
    }

    /// Global style for a role. Item::style also includes any keyed override.
    pub fn style(&self, role: &str) -> &Style {
        self.styles.get(role, None)
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn state(&self) -> usize {
        self.state
    }
    pub fn state_count(&self) -> usize {
        self.count
    }
    /// Whether any screen contains a text input outside a dialog.
    pub fn has_inputs(&self) -> bool {
        self.has_inputs
    }
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.items().map(|item| item.node)
    }
    pub fn items(&self) -> impl Iterator<Item = Item<'_>> {
        self.mounted.iter().enumerate().map(|(slot, row)| Item {
            slot,
            key: row.key,
            parent: row.parent,
            name: self.names.get(&row.key).map(String::as_str),
            node: &self.pool[row.id],
            style: self.styles.get(
                self.pool[row.id].role(),
                self.names.get(&row.key).map(String::as_str),
            ),
        })
    }
    pub fn children(&self, parent: usize) -> impl Iterator<Item = Item<'_>> {
        self.items().filter(move |item| item.parent == parent)
    }
    pub fn slot(&self, name: &str) -> Checked<usize> {
        self.items()
            .find(|item| item.name == Some(name))
            .map(|item| item.slot)
            .ok_or("key not mounted")
    }
    pub fn click_named(&mut self, name: &str) -> Checked<()> {
        self.click(self.slot(name)?)
    }

    pub fn click(&mut self, slot: usize) -> Checked<()> {
        self.require_scope(slot)?;
        if self.open_overlay(slot) {
            return Ok(());
        }
        let node = &self.pool[self.mounted[slot].id];
        if matches!(node, Node::Close(_) | Node::Commit(_)) {
            if matches!(node, Node::Commit(_)) {
                self.dispatch_edge(slot)?;
            }
            self.dismiss_dialog();
            return Ok(());
        }
        // The checkbox's only action is intrinsic to its validated binding.
        if let Node::Checkbox {
            signal, checked, ..
        } = node
        {
            let (name, next) = (signal.clone(), i64::from(!checked));
            return self.set_many(&[(&name, next)]);
        }
        self.dispatch_edge(slot)
    }

    fn dispatch_edge(&mut self, slot: usize) -> Checked<()> {
        let edge = self
            .edges
            .get(&(self.state, slot))
            .ok_or("no button in that slot")?;
        match edge {
            Edge::Navigate { to, patch } => {
                self.mounted = apply(&self.mounted, patch)?;
                self.graph.label_updates = None;
                self.state = *to;
                self.overlays.clear();
            }
            Edge::Write(action) => {
                self.graph.dispatch(*action, &mut self.pool)?;
                #[cfg(feature = "sqlite")]
                if let WriteAction::Clear(index) = action {
                    self.filters.discard_index(&self.graph, *index);
                }
            }
            Edge::Host(command) => self.start_host(command.clone())?,
        }
        self.committed()
    }
}
