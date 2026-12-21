//! Read-only columns and order for a single list. The model validates the
//! entire proposed snapshot before any of these indexes become observable.
use crate::{
    Checked, Graph,
    bridge::{Field, Fields, RowSchema},
    host::validate,
    reactive::Value,
    tasks::Tasks,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Debug, Clone)]
struct Lookup {
    alias: String,
    key: String,
    parent: usize,
    column: String,
    rows: Arc<HashMap<i64, Arc<Fields>>>,
}

impl Lookup {
    fn read(&self, record: &Fields) -> &Field {
        let Field::Number(id) = record[&self.key] else {
            unreachable!("validated relation key")
        };
        &self.rows[&id][&self.column]
    }
}

#[derive(Debug, Clone)]
enum Direction {
    Ascending,
    Descending,
    Signal(usize),
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Query {
    lookups: Vec<Lookup>,
    sort: Option<(String, Direction)>,
}

// The reverse mapping keeps keyboard focus and row actions keyed by ID
// even when the visible sequence is no longer in source order.
#[derive(Debug)]
pub(crate) struct Order {
    all: Vec<usize>,
    indices: Vec<usize>,
    ranks: Vec<Option<usize>>,
}

impl Order {
    // Search results contain source positions. Mark those positions and
    // walk the cached permutation once instead of sorting on each keystroke.
    pub fn filter(&mut self, visible: Option<&[usize]>) {
        self.indices.clear();
        self.ranks.fill(None);
        if let Some(visible) = visible {
            for &pos in visible {
                self.ranks[pos] = Some(0);
            }
        }
        for &pos in &self.all {
            if visible.is_none() || self.ranks[pos].is_some() {
                self.ranks[pos] = Some(self.indices.len());
                self.indices.push(pos);
            }
        }
    }

    pub fn source_index(&self, index: usize) -> usize {
        self.indices[index]
    }
    pub fn position(&self, source: usize) -> Option<usize> {
        self.ranks[source]
    }
}

impl Query {
    pub fn parse(
        graph: &Graph,
        source: usize,
        options: &str,
        schema: &mut RowSchema,
    ) -> Checked<Self> {
        let mut parts = options.split_whitespace();
        let (Some(columns), Some(order), Some(direction), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err("invalid list query");
        };
        let mut query = Self::default();
        if columns != "-" {
            for spec in columns.split(',') {
                let mut path = spec.split(':');
                let (Some(alias), Some(key), Some(target), Some(column), None) = (
                    path.next(),
                    path.next(),
                    path.next(),
                    path.next(),
                    path.next(),
                ) else {
                    return Err("invalid lookup");
                };
                validate(alias)?;
                if query.lookups.len() >= 16
                    || matches!(alias, "done" | "toggle" | "up" | "down" | "remove")
                    || schema.columns.contains_key(alias)
                {
                    return Err("invalid or duplicate lookup alias");
                }
                let parent = graph.list_index(target)?;
                if !graph.has_relation(source, key, parent) {
                    return Err("lookup must follow a declared model relation");
                }
                let kind = graph
                    .row_schema(target)
                    .and_then(|s| s.columns.get(column).copied())
                    .ok_or("unknown lookup column")?;
                schema.columns.insert(alias.into(), kind);
                query.lookups.push(Lookup {
                    alias: alias.into(),
                    key: key.into(),
                    parent,
                    column: column.into(),
                    rows: Arc::default(),
                });
            }
        }
        if order == "-" {
            if direction != "-" || columns == "-" {
                return Err("expected query or sort key");
            }
        } else {
            if !schema.columns.contains_key(order) {
                return Err("unknown sort key");
            }
            let dir = match direction {
                "asc" => Direction::Ascending,
                "desc" => Direction::Descending,
                s => Direction::Signal(
                    graph.numeric_index(s.strip_prefix('@').ok_or("invalid sort direction")?)?,
                ),
            };
            query.sort = Some((order.into(), dir));
        }
        Ok(query)
    }

    pub fn changed(&self, dirty: &[bool]) -> bool {
        matches!(self.sort, Some((_, Direction::Signal(i))) if dirty[i])
            || self.lookups.iter().any(|l| dirty[l.parent])
    }

    // Keep the previous indexes just long enough to compare projected values
    // by source ID. Unrelated parent edits can reuse the rendered cells.
    pub fn refresh(&mut self, values: &[Value], dirty: &[bool]) -> Option<Self> {
        if !self.lookups.iter().any(|l| dirty[l.parent]) {
            return None;
        }
        let old = self.clone();
        self.index_parents(values, |i| dirty[i]);
        Some(old)
    }

    pub fn snapshot(&self, values: &[Value]) -> Self {
        let mut query = self.clone();
        query.index_parents(values, |_| true);
        query
    }

    fn index_parents(&mut self, values: &[Value], changed: impl Fn(usize) -> bool) {
        let mut indexes = HashMap::new();
        for lookup in &mut self.lookups {
            if changed(lookup.parent) {
                lookup.rows = indexes
                    .entry(lookup.parent)
                    .or_insert_with(|| {
                        let tasks = values[lookup.parent].list().unwrap();
                        Arc::new(
                            tasks
                                .iter()
                                .enumerate()
                                .map(|(i, t)| (t.id as i64, tasks.snapshot(i).unwrap()))
                                .collect::<HashMap<_, _>>(),
                        )
                    })
                    .clone();
            }
        }
    }

    pub fn unchanged(&self, old: &Self, before: &Fields, after: &Fields) -> bool {
        self.lookups
            .iter()
            .zip(&old.lookups)
            .all(|(a, b)| a.read(after) == b.read(before))
    }

    pub fn field<'a>(&'a self, record: &'a Fields, key: &str) -> Option<&'a Field> {
        record.get(key).or_else(|| {
            self.lookups
                .iter()
                .find(|l| l.alias == key)
                .map(|l| l.read(record))
        })
    }

    pub fn searchable(&self, text: &str, row: Option<&Fields>) -> String {
        let mut result = text.to_lowercase();
        for lookup in &self.lookups {
            if let Field::Text(value) = lookup.read(row.unwrap()) {
                result.push(' ');
                result.push_str(&value.to_lowercase());
            }
        }
        result
    }

    pub fn has_sort(&self) -> bool {
        self.sort.is_some()
    }

    #[cfg(feature = "sqlite")]
    pub fn projections(&self) -> impl Iterator<Item = (&str, &str, usize, &str)> {
        self.lookups.iter().map(|l| {
            (
                l.alias.as_str(),
                l.key.as_str(),
                l.parent,
                l.column.as_str(),
            )
        })
    }

    pub fn set_order(&mut self, sort: Option<&(String, bool)>) {
        self.sort = sort.map(|(key, desc)| {
            (
                key.clone(),
                if *desc {
                    Direction::Descending
                } else {
                    Direction::Ascending
                },
            )
        });
    }

    pub fn order(&self, tasks: &Tasks, values: &[Value]) -> Option<Order> {
        let (key, direction) = self.sort.as_ref()?;
        let descending = match direction {
            Direction::Ascending => false,
            Direction::Descending => true,
            Direction::Signal(i) => match values[*i].number().unwrap() {
                0 => return None,
                n => n < 0,
            },
        };
        let mut indices: Vec<_> = (0..tasks.len()).collect();
        // Stable sorting retains source order for equal keys in both directions.
        indices.sort_by(|&a, &b| {
            let read = |i| self.field(tasks.record(i).unwrap(), key).unwrap();
            let cmp = match (read(a), read(b)) {
                (Field::Text(x), Field::Text(y)) => x.cmp(y),
                (Field::Number(x), Field::Number(y)) => x.cmp(y),
                _ => unreachable!("validated scalar sort key"),
            };
            if descending { cmp.reverse() } else { cmp }
        });
        Some(Order {
            all: indices,
            indices: Vec::new(),
            ranks: vec![None; tasks.len()],
        })
    }
}
