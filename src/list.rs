//! List templates are static. Rows are reconciled by item ID, never by label or position.
use crate::{
    Checked, Task,
    bridge::{Field as Value, Fields, RowSchema},
    host::Command,
    query::{Order, Query},
    tasks::{Change, Tasks},
};
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListAction {
    Toggle,
    Remove,
    Up,
    Down,
}

impl std::str::FromStr for ListAction {
    type Err = &'static str;
    fn from_str(word: &str) -> Checked<Self> {
        match word {
            "toggle" => Ok(Self::Toggle),
            "remove" => Ok(Self::Remove),
            "up" => Ok(Self::Up),
            "down" => Ok(Self::Down),
            _ => Err("unknown list action"),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Cell {
    Row(Vec<Cell>),
    Column(Vec<Cell>),
    Text(String),
    Checkbox(String),
    Button(ListAction, String),
    Command(String, String),
}

#[derive(Debug)]
enum Field {
    Literal(String),
    Column(String),
    Text,
    Id,
    Done,
}

fn fields(mut text: &str, schema: Option<&RowSchema>, grouped: bool) -> Checked<Vec<Field>> {
    let mut parts = Vec::new();
    while let Some((prefix, rest)) = text.split_once('{') {
        if prefix.contains('}') {
            return Err("unexpected } in list");
        }
        let (name, tail) = rest.split_once('}').ok_or("missing } in list")?;
        if !prefix.is_empty() {
            parts.push(Field::Literal(prefix.into()));
        }
        parts.push(match name {
            "item.text" if schema.is_none() => Field::Text,
            "item.id" | "item.done" if grouped => return Err("unknown group field"),
            "item.id" => Field::Id,
            "item.done" => Field::Done,
            _ => {
                let key = name.strip_prefix("item.").ok_or("unknown item field")?;
                if !schema.is_some_and(|s| s.columns.contains_key(key)) {
                    return Err("unknown item field");
                }
                Field::Column(key.into())
            }
        });
        text = tail;
    }
    if parts.is_empty() || text.contains('}') {
        return Err("expected an item binding");
    }
    if !text.is_empty() {
        parts.push(Field::Literal(text.into()));
    }
    Ok(parts)
}

#[derive(Debug)]
enum Template {
    Group(bool, Vec<Template>),
    Label(bool, Vec<Field>),
    Button(ListAction, String),
    Command(String, String),
}

impl Template {
    fn parse<'a>(
        lines: &mut impl Iterator<Item = &'a str>,
        depth: usize,
        count: &mut usize,
        schema: Option<&RowSchema>,
        grouped: bool,
        command: &mut impl FnMut(&str, &str, &str) -> Checked<()>,
    ) -> Checked<Vec<Self>> {
        if depth > 8 {
            return Err("list template too deep");
        }
        let mut children = Vec::new();
        loop {
            let line = lines.next();
            match line {
                None if depth == 0 => break,
                Some("E") if depth > 0 => break,
                Some("E") | None => return Err("unbalanced list template"),
                _ => {}
            }
            *count += 1;
            if *count > 32 {
                return Err("oversized list template");
            }
            let line = line.unwrap();
            children.push(if matches!(line, "R" | "C") {
                Self::Group(
                    line == "R",
                    Self::parse(lines, depth + 1, count, schema, grouped, command)?,
                )
            } else {
                let (kind, value) = line.split_once(' ').ok_or("missing list payload")?;
                if value.trim().is_empty() || value.len() > 512 {
                    return Err("invalid list payload");
                }
                match kind {
                    "A" | "B" | "X" if grouped => return Err("grouped lists are read-only"),
                    "T" => Self::Label(false, vec![Field::Literal(value.into())]),
                    "L" | "X" => Self::Label(kind == "X", fields(value, schema, grouped)?),
                    "A" => {
                        let mut parts = value.splitn(4, ' ');
                        let name = parts.next().unwrap();
                        let inputs = parts.next().ok_or("missing row inputs")?;
                        let status = parts.next().ok_or("missing row status")?;
                        let label = parts
                            .next()
                            .filter(|s| !s.trim().is_empty())
                            .ok_or("missing row label")?;
                        command(name, inputs, status)?;
                        Self::Command(name.into(), label.into())
                    }
                    "B" => {
                        let (op, label) =
                            value.split_once(' ').ok_or("missing list button label")?;
                        if label.trim().is_empty() {
                            return Err("empty list button label");
                        }
                        Self::Button(op.parse()?, label.into())
                    }
                    _ => return Err("invalid list template node"),
                }
            });
        }
        if children.is_empty() {
            return Err("empty list template or container");
        }
        Ok(children)
    }

    fn allows(&self, action: ListAction) -> bool {
        match self {
            Self::Group(_, children) => children.iter().any(|c| c.allows(action)),
            Self::Label(check, _) => *check && action == ListAction::Toggle,
            Self::Button(op, _) => *op == action,
            Self::Command(..) => false,
        }
    }

    fn render(&self, task: &Task, record: Option<&Fields>, plan: &Query) -> Cell {
        match self {
            Self::Group(row, children) => {
                let cells = children
                    .iter()
                    .map(|c| c.render(task, record, plan))
                    .collect();
                if *row {
                    Cell::Row(cells)
                } else {
                    Cell::Column(cells)
                }
            }
            Self::Label(check, fields) => {
                let mut label = String::new();
                for field in fields {
                    match field {
                        Field::Literal(s) => label.push_str(s),
                        Field::Column(key) => match plan.field(record.unwrap(), key).unwrap() {
                            Value::Text(text) => label.push_str(text),
                            Value::Number(n) => label.push_str(&n.to_string()),
                            _ => unreachable!("validated scalar column"),
                        },
                        Field::Text => label.push_str(&task.text),
                        Field::Id => label.push_str(&task.id.to_string()),
                        Field::Done => label.push_str(if task.done { "true" } else { "false" }),
                    }
                }
                if *check {
                    Cell::Checkbox(label)
                } else {
                    Cell::Text(label)
                }
            }
            Self::Button(op, label) => Cell::Button(*op, label.clone()),
            Self::Command(name, label) => Cell::Command(name.clone(), label.clone()),
        }
    }
}

#[derive(Debug)]
pub struct ListRow {
    pub task: Task,
    pub cells: Vec<Cell>,
}

// Index the normalized UTF-8 bytes. A matching string must contain every
// three-byte window, even if a window cuts across a character boundary.
// Always verify candidates with the original substring predicate.
#[derive(Debug, Default)]
struct Search {
    folded: HashMap<u64, String>,
    postings: HashMap<[u8; 3], Vec<u64>>,
}

impl Search {
    fn insert(&mut self, task: &Task, record: Option<&Fields>, plan: &Query) {
        let text = plan.searchable(&task.text, record);
        for gram in text.as_bytes().array_windows::<3>() {
            let ids = self.postings.entry(*gram).or_default();
            if ids.last() != Some(&task.id) {
                ids.push(task.id);
            }
        }
        self.folded.insert(task.id, text);
    }

    fn remove(&mut self, id: u64) {
        let text = self.folded.remove(&id).unwrap();
        for gram in text.as_bytes().array_windows::<3>() {
            if let Some(ids) = self.postings.get_mut(gram) {
                if let Some(i) = ids.iter().rposition(|&v| v == id) {
                    ids.swap_remove(i);
                }
                if ids.is_empty() {
                    self.postings.remove(gram);
                }
            }
        }
    }

    fn find(&self, query: &str, positions: &HashMap<u64, usize>, tasks: &Tasks) -> Vec<usize> {
        let mut candidates: Option<&Vec<u64>> = None;
        for gram in query.as_bytes().array_windows::<3>() {
            let Some(ids) = self.postings.get(gram) else {
                return vec![];
            };
            if candidates.is_none_or(|old| ids.len() < old.len()) {
                candidates = Some(ids);
            }
        }
        if let Some(ids) = candidates
            && ids.len() < tasks.len() / 2
        {
            let mut indices: Vec<_> = ids
                .iter()
                .filter(|id| self.folded[id].contains(query))
                .map(|id| positions[id])
                .collect();
            indices.sort_unstable();
            indices
        } else {
            tasks
                .iter()
                .enumerate()
                .filter_map(|(i, t)| self.folded[&t.id].contains(query).then_some(i))
                .collect()
        }
    }
}

#[derive(Debug)]
pub(crate) struct PageRow {
    #[cfg(feature = "sqlite")]
    pub position: i64,
    pub row: Arc<ListRow>,
    pub record: Fields,
    pub projected: Fields,
}

#[derive(Debug)]
pub(crate) struct Page {
    pub fts: bool,
    pub first: usize,
    pub total: usize,
    pub rows: Vec<PageRow>,
}

impl Page {
    pub(crate) fn get(&self, index: usize) -> Option<&PageRow> {
        self.rows.get(index.checked_sub(self.first)?)
    }
}

#[derive(Debug)]
pub struct ListView {
    pub(crate) page: Option<Page>,
    pub(crate) generation: u64,
    pub(crate) source: usize,
    pub(crate) filter: Option<usize>,
    template: Vec<Template>,
    pub(crate) plan: Query,
    order: Option<Order>,
    pub(crate) commands: HashMap<String, Command>,
    tasks: Arc<Tasks>,
    positions: HashMap<u64, usize>,
    search: Option<Search>,
    query: String,
    // None is the identity mapping. Clearing a filter needs no row rebuild.
    visible: Option<Vec<usize>>,
    rendered: Vec<OnceLock<Arc<ListRow>>>,
    all: OnceLock<Vec<Arc<ListRow>>>,
}

impl ListView {
    pub(crate) fn new(source: usize, filter: Option<usize>, plan: Query) -> Self {
        Self {
            page: None,
            generation: 0,
            source,
            filter,
            template: Vec::new(),
            plan,
            order: None,
            commands: HashMap::new(),
            tasks: Arc::default(),
            positions: HashMap::new(),
            search: filter.map(|_| Search::default()),
            query: String::new(),
            visible: None,
            rendered: Vec::new(),
            all: OnceLock::new(),
        }
    }

    pub(crate) fn set_template<'a>(
        &mut self,
        mut lines: impl Iterator<Item = &'a str>,
        schema: Option<&RowSchema>,
        grouped: bool,
        mut parse: impl FnMut(&str, &str, &str) -> Checked<Command>,
    ) -> Checked<()> {
        self.template = Template::parse(
            &mut lines,
            0,
            &mut 0,
            schema,
            grouped,
            &mut |name, inputs, status| {
                let cmd = parse(name, inputs, status)?;
                if self.commands.insert(name.into(), cmd).is_some() {
                    return Err("duplicate row command");
                }
                Ok(())
            },
        )?;
        Ok(())
    }

    #[cfg(feature = "sqlite")]
    pub(crate) fn install_page(&mut self, page: Page, table: &mut crate::Table) {
        table.first = page.first;
        self.page = Some(page);
        self.plan.set_order(table.sort.as_ref());
        self.all.take();
    }

    /// True when SQLite used FTS5 to count this filter's matches.
    pub fn uses_fts5(&self) -> bool {
        self.page.as_ref().is_some_and(|page| page.fts)
    }

    /// Absolute indices currently available without reading another SQLite page.
    pub fn resident_range(&self) -> std::ops::Range<usize> {
        match &self.page {
            Some(page) => page.first..page.first + page.rows.len(),
            None => 0..self.len(),
        }
    }

    /// Total matching rows, including rows outside the current SQLite page.
    pub fn len(&self) -> usize {
        if let Some(page) = &self.page {
            return page.total;
        }
        self.visible.as_ref().map_or(self.tasks.len(), Vec::len)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_sorted(&self) -> bool {
        self.order.is_some() || (self.page.is_some() && self.plan.has_sort())
    }

    fn source_index(&self, i: usize) -> usize {
        if let Some(order) = &self.order {
            return order.source_index(i);
        }
        self.visible.as_ref().map_or(i, |v| v[i])
    }
    pub(crate) fn source_position(&self, id: u64) -> Option<usize> {
        self.positions.get(&id).copied()
    }

    pub fn position(&self, id: u64) -> Option<usize> {
        if let Some(page) = &self.page {
            return page
                .rows
                .iter()
                .position(|r| r.row.task.id == id)
                .map(|i| page.first + i);
        }
        let pos = *self.positions.get(&id)?;
        if let Some(order) = &self.order {
            return order.position(pos);
        }
        self.visible
            .as_ref()
            .map_or(Some(pos), |v| v.binary_search(&pos).ok())
    }
    pub fn id_at(&self, index: usize) -> Option<u64> {
        self.resident_range()
            .contains(&index)
            .then(|| self.row_id(index))
    }

    pub(crate) fn sort_table(&mut self, table: &crate::Table, values: &[crate::reactive::Value]) {
        self.plan.set_order(table.sort.as_ref());
        self.order = self.plan.order(&self.tasks, values);
        if let Some(order) = &mut self.order {
            order.filter(self.visible.as_deref());
        }
        self.all.take();
    }

    pub(crate) fn row_id(&self, index: usize) -> u64 {
        if let Some(page) = &self.page {
            return page.get(index).unwrap().row.task.id;
        }
        self.tasks.get(self.source_index(index)).id
    }

    // Pickers never populate the cell cache while searching.
    pub(crate) fn label(&self, index: usize, field: &str) -> std::borrow::Cow<'_, str> {
        match self.field(index, field).expect("validated picker column") {
            Value::Text(text) if !text.trim().is_empty() => text.as_str().into(),
            Value::Text(_) => format!("#{}", self.row_id(index)).into(),
            Value::Number(n) => n.to_string().into(),
            _ => unreachable!("validated scalar column"),
        }
    }

    pub(crate) fn picker_label(&self, index: usize, picker: &crate::Picker) -> String {
        let mut text = self.label(index, &picker.field).into_owned();
        if let Some(detail) = &picker.detail {
            text.push_str("   ·   ");
            text.push_str(&self.label(index, detail));
        }
        text
    }

    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.resident_range().map(|i| match &self.page {
            Some(page) => &page.get(i).unwrap().row.task,
            None => self.tasks.get(self.source_index(i)),
        })
    }

    pub(crate) fn snapshot(&self, id: u64) -> Checked<Arc<Fields>> {
        let index = self.position(id).ok_or("item not visible")?;
        self.tasks
            .snapshot(self.source_index(index))
            .ok_or("missing row record")
    }

    /// Return typed fields for a visible collection row, without rendering it.
    pub fn record(&self, index: usize) -> Option<&Fields> {
        if let Some(page) = &self.page {
            return Some(&page.get(index)?.record);
        }
        if index >= self.len() {
            return None;
        }
        self.tasks.record(self.source_index(index))
    }

    /// Read a source or projected field from a visible row. record() and
    /// command snapshots retain the original Rust record schema.
    pub fn field(&self, index: usize, name: &str) -> Option<&Value> {
        if let Some(page) = &self.page {
            let entry = page.get(index)?;
            return entry.record.get(name).or_else(|| entry.projected.get(name));
        }
        self.plan.field(self.record(index)?, name)
    }

    pub fn row(&self, index: usize) -> Option<&Arc<ListRow>> {
        if let Some(page) = &self.page {
            return Some(&page.get(index)?.row);
        }
        if index >= self.len() {
            return None;
        }
        let pos = self.source_index(index);
        Some(self.rendered[pos].get_or_init(|| {
            let task = self.tasks.get(pos);
            let record = self.tasks.record(pos);
            Arc::new(ListRow {
                task: task.clone(),
                cells: self
                    .template
                    .iter()
                    .map(|t| t.render(task, record, &self.plan))
                    .collect(),
            })
        }))
    }

    /// Materializes every resident row. Desktop layout uses row() for just the viewport.
    pub fn rows(&self) -> &[Arc<ListRow>] {
        self.all.get_or_init(|| {
            self.resident_range()
                .map(|i| self.row(i).unwrap().clone())
                .collect()
        })
    }

    pub fn allows(&self, action: ListAction) -> bool {
        self.template.iter().any(|t| t.allows(action))
    }

    fn insert(&mut self, task: &Task, record: Option<&Fields>) {
        let pos = self.rendered.len();
        self.positions.insert(task.id, pos);
        self.rendered.push(OnceLock::new());
        if let Some(index) = &mut self.search {
            index.insert(task, record, &self.plan);
            if let Some(visible) = &mut self.visible
                && index.folded[&task.id].contains(&self.query)
            {
                visible.push(pos);
            }
        }
    }

    // Reorder cached cells by domain ID. A numeric-only edit must invalidate
    // the rendered row even though its searchable text has not changed.
    fn reconcile(&mut self, tasks: &Tasks, previous_plan: Option<&Query>) {
        let mut positions = HashMap::with_capacity(tasks.len());
        let mut rendered = Vec::with_capacity(tasks.len());
        let mut additions = Vec::new();
        let mut removals = Vec::new();
        for (pos, task) in tasks.iter().enumerate() {
            positions.insert(task.id, pos);
            let mut cached = OnceLock::new();
            if let Some(&old) = self.positions.get(&task.id) {
                let previous = self.tasks.get(old);
                let before = self.tasks.record(old).unwrap();
                let after = tasks.record(pos).unwrap();
                let same = self
                    .plan
                    .unchanged(previous_plan.unwrap_or(&self.plan), before, after);
                if self.search.is_some() && (previous.text != task.text || !same) {
                    removals.push(task.id);
                    additions.push(pos);
                }
                if same && previous == task && before == after {
                    cached = std::mem::take(&mut self.rendered[old]);
                }
            } else if self.search.is_some() {
                additions.push(pos);
            }
            rendered.push(cached);
        }
        if let Some(index) = &mut self.search {
            removals.extend(
                self.positions
                    .keys()
                    .filter(|id| !positions.contains_key(id)),
            );
            // Removing an ID scans its posting lists. Bound that cost on
            // broad replacements by rebuilding once for the entire snapshot.
            if removals.len() > 16 {
                *index = Search::default();
                for (pos, task) in tasks.iter().enumerate() {
                    index.insert(task, tasks.record(pos), &self.plan);
                }
            } else {
                for id in removals {
                    index.remove(id);
                }
                for pos in additions {
                    index.insert(tasks.get(pos), tasks.record(pos), &self.plan);
                }
            }
        }
        self.positions = positions;
        self.rendered = rendered;
    }

    pub(crate) fn update(
        &mut self,
        values: &[crate::reactive::Value],
        dirty: &[bool],
        query: &str,
        change: Option<Change>,
    ) {
        self.generation = self.generation.wrapping_add(1);
        let tasks = values[self.source].list().unwrap();
        let previous_plan = self.plan.refresh(values, dirty);
        // A changed parent can affect any number of source rows.
        let change = if previous_plan.is_some() {
            None
        } else {
            change
        };
        self.all.take();
        let mut refilter = false;
        match change {
            Some(Change::Append) => {
                self.insert(tasks.get(tasks.len() - 1), tasks.record(tasks.len() - 1))
            }
            Some(Change::Update(pos)) => {
                self.rendered[pos].take();
                let task = tasks.get(pos);
                if let Some(index) = &mut self.search
                    && (self.tasks.get(pos).text != task.text
                        || !self.plan.unchanged(
                            &self.plan,
                            self.tasks.record(pos).unwrap(),
                            tasks.record(pos).unwrap(),
                        ))
                {
                    index.remove(task.id);
                    index.insert(task, tasks.record(pos), &self.plan);
                    if let Some(visible) = &mut self.visible {
                        let matches = index.folded[&task.id].contains(&self.query);
                        match visible.binary_search(&pos) {
                            Ok(i) if !matches => {
                                visible.remove(i);
                            }
                            Err(i) if matches => visible.insert(i, pos),
                            _ => {}
                        }
                    }
                }
            }
            Some(Change::Toggle(pos)) => {
                self.rendered[pos].take();
            }
            Some(Change::Swap(a, b)) => {
                self.positions.insert(tasks.get(a).id, a);
                self.positions.insert(tasks.get(b).id, b);
                self.rendered.swap(a, b);
                // Another view of this source can have a different filter.
                if let Some(v) = &mut self.visible {
                    match (v.binary_search(&a), v.binary_search(&b)) {
                        (Ok(i), Err(_)) | (Err(_), Ok(i)) => {
                            let new = if v.remove(i) == a { b } else { a };
                            v.insert(v.partition_point(|&x| x < new), new);
                        }
                        _ => {}
                    }
                }
            }
            Some(Change::Remove(pos)) => {
                let id = self.tasks.get(pos).id;
                self.positions.remove(&id);
                self.rendered.remove(pos);
                if let Some(index) = &mut self.search {
                    index.remove(id);
                }
                for i in pos..tasks.len() {
                    self.positions.insert(tasks.get(i).id, i);
                }
                if let Some(v) = &mut self.visible {
                    if let Ok(i) = v.binary_search(&pos) {
                        v.remove(i);
                    }
                    let after = v.partition_point(|&x| x < pos);
                    for x in &mut v[after..] {
                        *x -= 1;
                    }
                }
            }
            None if tasks.schema.is_some()
                && (previous_plan.is_some() || !Arc::ptr_eq(tasks, &self.tasks)) =>
            {
                self.reconcile(tasks, previous_plan.as_ref());
                refilter = true;
            }
            None if !Arc::ptr_eq(tasks, &self.tasks) => {
                self.positions.clear();
                self.rendered.clear();
                self.visible = None;
                self.search = self.filter.map(|_| Search::default());
                for task in tasks.iter() {
                    self.insert(task, None);
                }
                refilter = true;
            }
            None => {}
        }
        self.tasks = tasks.clone();
        let query = query.trim().to_lowercase();
        if refilter || query != self.query {
            self.visible = (!query.is_empty()).then(|| {
                self.search
                    .as_ref()
                    .unwrap()
                    .find(&query, &self.positions, tasks)
            });
            self.query = query;
        }
        let resort = self.plan.changed(dirty)
            || (dirty[self.source] && !matches!(change, Some(Change::Toggle(_))));
        if resort {
            self.order = self.plan.order(tasks, values);
        }
        if (resort || self.filter.is_some_and(|i| dirty[i]))
            && let Some(order) = &mut self.order
        {
            order.filter(self.visible.as_deref());
        }
    }

    // Resolve both indices against the same filtered view before the transaction.
    pub(crate) fn target(&self, id: u64, action: ListAction) -> Checked<(usize, usize)> {
        if !self.allows(action) {
            return Err("action not present in template");
        }
        if self.is_sorted() && matches!(action, ListAction::Up | ListAction::Down) {
            return Err("manual reordering requires source order");
        }
        let pos = self.position(id).ok_or("item not visible")?;
        let target = match action {
            ListAction::Up => pos.saturating_sub(1),
            ListAction::Down => (pos + 1).min(self.len() - 1),
            _ => pos,
        };
        Ok((self.source_index(pos), self.source_index(target)))
    }
}
