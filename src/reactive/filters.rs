//! Draft input is visible immediately. SQL work is isolated from the UI
//! connection and only a complete result for the current revision can commit.
use super::{Expression, Selections, Value};
use crate::{Checked, Edge, Node, Runtime, Table, WriteAction, query::Query, valid_text};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const DEBOUNCE: Duration = Duration::from_millis(120);
const FAILED: &str = "SQLite filter worker failed";

#[derive(Debug, Default)]
pub(crate) struct Filters {
    drafts: HashMap<String, Draft>,
    deadline: Option<Instant>,
    active: Option<Flight>,
    pub(crate) generation: u64,
}

#[derive(Debug)]
struct Draft {
    base: String,
    text: String,
}

#[derive(Debug)]
struct Flight {
    revision: u64,
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Checked<Selections>>,
}

impl Filters {
    fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if let Some(job) = &self.active {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn discard(&mut self, name: &str) {
        if self.drafts.remove(name).is_some() {
            self.invalidate();
        }
    }

    pub(crate) fn discard_index(&mut self, graph: &super::Graph, index: usize) {
        if let Some(name) = self
            .drafts
            .keys()
            .find(|name| graph.indices[*name] == index)
            .cloned()
        {
            self.discard(&name);
        }
    }

    fn clear(&mut self) {
        self.drafts.clear();
        self.deadline = None;
        self.invalidate();
    }
}

impl Drop for Filters {
    fn drop(&mut self) {
        if let Some(job) = self.active.take() {
            job.cancel.store(true, Ordering::Relaxed);
            let _ = job.handle.join();
        }
    }
}

struct Request {
    source: usize,
    query: Query,
    term: String,
    target: Target,
}

enum Target {
    Count(Option<bool>),
    Window(usize, Table, i64),
}

impl Runtime {
    /// Text to show in an editor, including an uncommitted SQLite filter.
    /// `text` continues to return the value matching the published rows.
    pub fn input_text(&self, name: &str) -> Option<&str> {
        self.filters
            .drafts
            .get(name)
            .map(|d| d.text.as_str())
            .or_else(|| self.text(name))
    }

    /// Queue an interactive filter edit. Other inputs retain synchronous edits.
    /// Call poll_filters while filters_pending is true.
    pub fn edit_deferred(&mut self, slot: usize, text: &str) -> Checked<()> {
        self.require_scope(slot)?;
        let item = self.mounted.get(slot).ok_or("input not mounted")?;
        let Node::Input { signal, .. } = &self.pool[item.id] else {
            return Err("expected input");
        };
        let filter = self.graph.string_index(signal)?;
        // Submit handlers must always see the latest edited value.
        if self.graph.page_db().is_none()
            || !self
                .graph
                .lists
                .values()
                .any(|view| view.page.is_some() && view.filter == Some(filter))
            || self.edges.values().any(|edge| match edge {
                Edge::Host(command) => command.reads(signal),
                Edge::Write(WriteAction::Push(_, i)) => *i == filter,
                _ => false,
            })
        {
            return self.edit(slot, text);
        }
        if !valid_text(text) {
            return Err("expected single-line text up to 512 bytes");
        }
        if self.input_text(signal) == Some(text) {
            return Ok(());
        }
        let base = self.graph.values[filter].text()?;
        if text == base {
            self.filters.drafts.remove(signal);
        } else {
            self.filters.drafts.insert(
                signal.clone(),
                Draft {
                    base: base.into(),
                    text: text.into(),
                },
            );
        }
        self.filters.invalidate();
        self.filters.deadline = Some(Instant::now() + DEBOUNCE);
        Ok(())
    }

    /// Includes a canceled worker until its read-only connection has closed.
    pub fn filters_pending(&self) -> bool {
        !self.filters.drafts.is_empty() || self.filters.active.is_some()
    }

    fn start_filters(&self) -> Checked<Flight> {
        let graph = &self.graph;
        let reader = graph.page_db().ok_or(FAILED)?.reader();
        let mut requests = Vec::new();
        for (name, draft) in &self.filters.drafts {
            let index = graph.string_index(name)?;
            for expression in graph.expressions.iter().flatten() {
                if let Expression::Aggregate(agg) = expression
                    && let Some((source, query, status)) = agg.filtered_count(index)
                    && graph.members.contains(&source)
                {
                    requests.push(Request {
                        source,
                        query: query.clone(),
                        term: draft.text.clone(),
                        target: Target::Count(status),
                    });
                }
            }
            for (&id, view) in &graph.lists {
                if view.page.is_some() && view.filter == Some(index) {
                    let Node::Table(spec) = &self.pool[id] else {
                        return Err(FAILED);
                    };
                    let mut table = (**spec).clone();
                    table.first = 0;
                    let selected = graph.values[graph.indices[&table.signal]].number()?;
                    requests.push(Request {
                        source: view.source,
                        query: view.plan.clone(),
                        term: draft.text.clone(),
                        target: Target::Window(id, table, selected),
                    });
                }
            }
        }
        let members = graph.members.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let handle = thread::Builder::new()
            .name("rsh-filter".into())
            .spawn(move || {
                let db = reader(stop.clone())?;
                let mut cache = Selections::default();
                for request in requests {
                    if stop.load(Ordering::Relaxed) {
                        return Err(FAILED);
                    }
                    let selection =
                        db.selection(&members, request.source, &request.query, &request.term)?;
                    match request.target {
                        Target::Count(status) => {
                            selection.count(status, &mut cache)?;
                        }
                        Target::Window(id, table, selected) => {
                            let total = selection.count(None, &mut cache)?;
                            cache
                                .pages
                                .insert(id, selection.page(&table, total, Some(selected), None)?);
                        }
                    }
                }
                Ok(cache)
            })
            .map_err(|_| FAILED)?;
        Ok(Flight {
            revision: self.revision(),
            cancel,
            handle,
        })
    }

    /// Nonblocking. Returns true when a new frame is ready. An error discards
    /// the draft and leaves the previous rows, signals, and effects intact.
    pub fn poll_filters(&mut self) -> Checked<bool> {
        let result = self.poll_filters_at(Instant::now());
        if result.is_err() {
            self.filters.clear();
        }
        result
    }

    fn poll_filters_at(&mut self, now: Instant) -> Checked<bool> {
        let filters = &mut self.filters;
        // Explicit signal writes override drafts. Sort and selection changes
        // invalidate the snapshot but keep the user's pending search.
        let old = filters.drafts.len();
        filters
            .drafts
            .retain(|name, draft| self.graph.text(name) == Some(&draft.base));
        let changed = filters.drafts.len() != old;
        if changed {
            filters.invalidate();
        }
        if let Some(job) = &filters.active {
            if job.revision != self.revision {
                job.cancel.store(true, Ordering::Relaxed);
            }
            if !job.handle.is_finished() {
                return Ok(changed);
            }
            let job = filters.active.take().unwrap();
            let result = job.handle.join();
            if !job.cancel.load(Ordering::Relaxed) {
                let cache = result.map_err(|_| FAILED)??;
                let mut next = self.graph.values.clone();
                for (name, draft) in &filters.drafts {
                    next[self.graph.string_index(name)?] = Value::Text(draft.text.as_str().into());
                }
                self.graph.commit_prepared(
                    next,
                    &mut self.pool,
                    None,
                    self.graph.last_task,
                    cache,
                )?;
                filters.clear();
                self.committed()?;
                return Ok(true);
            }
        }
        if !filters.drafts.is_empty() && filters.deadline.is_some_and(|at| now >= at) {
            self.filters.active = Some(self.start_filters()?);
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"RSH24 1 Filter
V books Book id:number,title:string
Q term ""
G selected 0
P books test
B matches count books term - - all
N I term
N G books term|selected 2|title 1 Title
S 1:0:0 2:0:1"#;

    #[test]
    fn debounce_restarts_and_superseded_reply_never_publishes() {
        let dir = std::env::temp_dir().join(format!("rsh-filter-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut ui = Runtime::load_in(DATA, &dir).unwrap();
        ui.edit_deferred(0, "a").unwrap();
        let first = ui.filters.deadline.unwrap();
        ui.edit_deferred(0, "ab").unwrap();
        let second = ui.filters.deadline.unwrap();
        assert!(second >= first);
        assert!(
            !ui.poll_filters_at(second - Duration::from_nanos(1))
                .unwrap()
        );
        assert!(ui.filters.active.is_none());
        assert!(!ui.poll_filters_at(second).unwrap());
        let canceled = ui.filters.active.as_ref().unwrap().cancel.clone();
        ui.edit_deferred(0, "台北").unwrap();
        assert!(canceled.load(Ordering::Relaxed));
        let revision = ui.revision();
        let now = ui.filters.deadline.unwrap();
        let stop = Instant::now() + Duration::from_secs(5);
        while ui.filters_pending() {
            assert!(Instant::now() < stop);
            ui.poll_filters_at(now).unwrap();
            assert_ne!(ui.text("term"), Some("ab"));
            thread::yield_now();
        }
        assert_eq!(ui.revision(), revision + 1);
        assert_eq!(ui.text("term"), Some("台北"));
        ui.edit_deferred(0, "pending").unwrap();
        ui.poll_filters_at(ui.filters.deadline.unwrap()).unwrap();
        ui.reload(DATA).unwrap();
        assert!(!ui.filters_pending());
        assert_eq!(ui.input_text("term"), Some("台北"));
        drop(ui);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
