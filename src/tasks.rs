//! Immutable snapshots for transactions and the background writer. Editing a
//! row copies its page and the page table. Source order is independent of IDs.
use crate::{
    Checked, ListAction, Task,
    bridge::{Field, Fields, Kind, RowSchema},
    valid_text,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const PAGE: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    task: Task,
    record: Option<Arc<Fields>>,
}

impl Entry {
    fn from_record(schema: &RowSchema, row: Fields) -> Checked<Self> {
        let id = match row.get("id") {
            Some(Field::Number(n)) if *n > 0 => *n as u64,
            _ => return Err("expected positive collection ID"),
        };
        if row.len() != schema.columns.len() {
            return Err("invalid collection row");
        }
        let mut strings = Vec::new();
        for (key, kind) in &schema.columns {
            match (kind, row.get(key)) {
                (Kind::Text, Some(Field::Text(s))) if valid_text(s) => strings.push(s.as_str()),
                (Kind::Number, Some(Field::Number(_))) => (),
                _ => return Err("invalid collection field"),
            }
        }
        Ok(Self {
            task: Task {
                id,
                text: strings.join(" "),
                done: false,
            },
            record: Some(Arc::new(row)),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tasks {
    pages: Vec<Arc<Vec<Entry>>>,
    len: usize,
    done: usize,
    pub schema: Option<Arc<RowSchema>>,
    // Highest issued ID, including removed records. Scoped to one collection.
    pub last_id: i64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
    Append,
    Toggle(usize),
    Update(usize),
    Remove(usize),
    Swap(usize, usize),
}

impl Tasks {
    pub fn collection(schema: RowSchema) -> Self {
        Self {
            schema: Some(Arc::new(schema)),
            ..Self::default()
        }
    }

    pub fn record(&self, pos: usize) -> Option<&Fields> {
        self.entry(pos).record.as_deref()
    }

    pub fn snapshot(&self, pos: usize) -> Option<Arc<Fields>> {
        self.entry(pos).record.clone()
    }

    // Only copy the affected page. Keep the latest local checkbox state,
    // even if it changed while the Rust handler ran.
    pub fn update_row(&mut self, pos: usize, row: Fields) -> Checked<Change> {
        let schema = self.schema.as_ref().ok_or("expected a collection")?;
        let mut entry = Entry::from_record(schema, row)?;
        if entry.task.id != self.get(pos).id {
            return Err("row command changed the ID");
        }
        entry.task.done = self.get(pos).done;
        *self.entry_mut(pos) = entry;
        Ok(Change::Update(pos))
    }

    pub fn next_id(&self) -> Checked<i64> {
        self.last_id.checked_add(1).ok_or("collection ID overflow")
    }

    pub fn insert_row(&mut self, row: Fields) -> Checked<()> {
        let schema = self.schema.as_ref().ok_or("expected a collection")?;
        let entry = Entry::from_record(schema, row)?;
        if entry.task.id != self.next_id()? as u64 {
            return Err("insert command changed the ID");
        }
        self.last_id += 1;
        self.push_entry(entry);
        Ok(())
    }

    #[cfg(feature = "sqlite")]
    pub fn restore(&mut self, row: Fields, done: bool) -> Checked<()> {
        let schema = self.schema.as_ref().ok_or("expected a collection")?;
        let mut entry = Entry::from_record(schema, row)?;
        if entry.task.id > self.last_id as u64 {
            return Err("invalid stored collection ID");
        }
        entry.task.done = done;
        self.push_entry(entry);
        Ok(())
    }

    pub fn reconcile(&self, rows: Vec<Fields>) -> Checked<Self> {
        let schema = self.schema.as_ref().ok_or("expected a collection")?;
        let previous: HashMap<_, _> = self
            .pages
            .iter()
            .flat_map(|p| p.iter())
            .map(|e| (e.task.id, e))
            .collect();
        let mut seen = HashSet::with_capacity(rows.len());
        let mut next = Self {
            schema: self.schema.clone(),
            last_id: self.last_id,
            ..Self::default()
        };
        for row in rows {
            let mut entry = Entry::from_record(schema, row)?;
            if !seen.insert(entry.task.id) {
                return Err("duplicate collection ID");
            }
            if let Some(old) = previous.get(&entry.task.id) {
                entry.task.done = old.task.done;
                if entry.record == old.record {
                    entry.record = old.record.clone();
                }
            }
            next.last_id = next.last_id.max(entry.task.id as i64);
            next.push_entry(entry);
        }
        Ok(next)
    }

    pub fn new(rows: Vec<Task>) -> Self {
        let mut tasks = Self::default();
        for row in rows {
            tasks.push(row);
        }
        tasks
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn count(&self, done: bool) -> usize {
        if done {
            self.done
        } else {
            self.len - self.done
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Task> {
        self.pages.iter().flat_map(|p| p.iter().map(|e| &e.task))
    }

    pub fn get(&self, index: usize) -> &Task {
        &self.entry(index).task
    }

    fn entry(&self, index: usize) -> &Entry {
        &self.pages[index / PAGE][index % PAGE]
    }

    fn entry_mut(&mut self, index: usize) -> &mut Entry {
        &mut Arc::make_mut(&mut self.pages[index / PAGE])[index % PAGE]
    }

    pub fn push(&mut self, task: Task) {
        self.push_entry(Entry { task, record: None });
    }

    fn push_entry(&mut self, entry: Entry) {
        if self.len.is_multiple_of(PAGE) {
            self.pages.push(Arc::new(Vec::with_capacity(PAGE)));
        }
        self.done += usize::from(entry.task.done);
        self.len += 1;
        Arc::make_mut(self.pages.last_mut().unwrap()).push(entry);
    }

    // Both indices come from the originating view's checked visible ID lookup.
    pub fn edit(&mut self, pos: usize, action: ListAction, other: usize) -> Change {
        match action {
            ListAction::Toggle => {
                let done = !self.get(pos).done;
                self.entry_mut(pos).task.done = done;
                if done {
                    self.done += 1
                } else {
                    self.done -= 1
                }
                Change::Toggle(pos)
            }
            ListAction::Up | ListAction::Down => {
                let item = self.entry(pos).clone();
                *self.entry_mut(pos) = self.entry(other).clone();
                *self.entry_mut(other) = item;
                Change::Swap(pos, other)
            }
            ListAction::Remove => {
                self.done -= usize::from(self.get(pos).done);
                // Fill each gap with the first item from the following page.
                let page = pos / PAGE;
                Arc::make_mut(&mut self.pages[page]).remove(pos % PAGE);
                for i in page + 1..self.pages.len() {
                    let first = Arc::make_mut(&mut self.pages[i]).remove(0);
                    Arc::make_mut(&mut self.pages[i - 1]).push(first);
                }
                self.len -= 1;
                if self.len.is_multiple_of(PAGE) {
                    self.pages.pop();
                }
                Change::Remove(pos)
            }
        }
    }
}
