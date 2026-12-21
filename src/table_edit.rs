//! Resolve cell coordinates against a single published window. History stores
//! typed deltas by stable ID, never page offsets or a full copy of the store.
use crate::{Checked, Column, Runtime, bridge::Field};
use rusqlite::types::Value;
use std::collections::{HashSet, VecDeque};

/// The first rejected cell, or a batch-level error without a row or field.
#[derive(Debug)]
pub struct TableEditError {
    pub reason: &'static str,
    pub row: Option<u64>,
    pub field: Option<String>,
    detail: Option<String>,
}

impl From<&'static str> for TableEditError {
    fn from(reason: &'static str) -> Self {
        Self {
            reason,
            row: None,
            field: None,
            detail: None,
        }
    }
}

impl std::fmt::Display for TableEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let (Some(id), Some(field)) = (self.row, &self.field) {
            write!(f, "Row #{id} · {field} · ")?;
        }
        f.write_str(self.reason)?;
        if let Some(detail) = &self.detail {
            write!(f, " ({detail})")?;
        }
        Ok(())
    }
}

impl std::error::Error for TableEditError {}

const HISTORY: usize = 32;
const OUTSIDE: &str = "table row outside the loaded page";

#[derive(Debug)]
pub(crate) struct Change {
    pub id: u64,
    pub key: String,
    pub before: Value,
    pub after: Value,
}

#[derive(Debug)]
pub(crate) struct Batch {
    pub node: usize,
    pub anchor: u64,
    pub changes: Vec<Change>,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    entries: VecDeque<Batch>,
    // Entries before the cursor have been saved. The rest can be redone.
    cursor: usize,
}

impl History {
    fn push(&mut self, batch: Batch) {
        self.entries.truncate(self.cursor);
        if self.entries.len() == HISTORY {
            self.entries.pop_front();
        }
        self.entries.push_back(batch);
        self.cursor = self.entries.len();
    }
}

impl Column {
    fn rejection(&self, id: u64, reason: &'static str) -> TableEditError {
        let detail = match (self.min, self.max, self.max_length) {
            (Some(lo), Some(hi), _) => Some(format!("{lo} to {hi}")),
            (Some(lo), None, _) => Some(format!("minimum {lo}")),
            (None, Some(hi), _) => Some(format!("maximum {hi}")),
            (_, _, Some(n)) => Some(format!("up to {n} characters")),
            _ => None,
        };
        TableEditError {
            reason,
            row: Some(id),
            field: Some(self.key.clone()),
            detail,
        }
    }

    fn parse_edit(&self, text: &str) -> Checked<Value> {
        if self.numeric {
            let value = text
                .parse::<i64>()
                .map_err(|_| "expected a signed 64-bit integer")?;
            if self.min.is_some_and(|n| value < n) {
                return Err("value is below the column minimum");
            }
            if self.max.is_some_and(|n| value > n) {
                return Err("value exceeds the column maximum");
            }
            return Ok(Value::Integer(value));
        }
        if !crate::valid_text(text) {
            return Err("expected single-line text up to 512 bytes");
        }
        if self.required && text.trim().is_empty() {
            return Err("this field requires nonblank text");
        }
        if self.max_length.is_some_and(|n| text.chars().count() > n) {
            return Err("text exceeds the column length limit");
        }
        Ok(Value::Text(text.into()))
    }
}

impl Runtime {
    /// Save a batch of (row ID, column key, text) edits in a single transaction.
    /// All rows must be loaded in this table. Duplicate cells are rejected.
    pub fn edit_table_cells(
        &mut self,
        slot: usize,
        edits: &[(u64, &str, &str)],
    ) -> Result<(), TableEditError> {
        self.require_scope(slot)?;
        let (table, rows) = self.table(slot)?;
        if rows.page.is_none() {
            return Err("expected a paged SQLite table".into());
        }
        let anchor = edits.first().ok_or("empty table edit")?.0;
        let mut seen = HashSet::new();
        let mut changes = Vec::new();
        for &(id, key, text) in edits {
            let column = table
                .columns
                .iter()
                .find(|c| c.key == key && c.editable)
                .ok_or("table column is read-only")?;
            let index = rows.position(id).ok_or(OUTSIDE)?;
            if !seen.insert((id, key)) {
                return Err("duplicate cell in table edit".into());
            }
            let before = match rows.field(index, key) {
                Some(Field::Text(s)) => Value::Text(s.clone()),
                Some(Field::Number(n)) => Value::Integer(*n),
                _ => return Err("unknown table field".into()),
            };
            let after = column
                .parse_edit(text)
                .map_err(|reason| column.rejection(id, reason))?;
            if before != after {
                changes.push(Change {
                    id,
                    key: key.into(),
                    before,
                    after,
                });
            }
        }
        if changes.is_empty() {
            return self.select_table_row(slot, anchor).map_err(Into::into);
        }
        let batch = Batch {
            node: self.mounted[slot].id,
            anchor,
            changes,
        };
        self.graph.edit_cells(&batch, false, &mut self.pool)?;
        self.history.push(batch);
        self.committed().map_err(Into::into)
    }

    /// Paste a rectangle of tab-separated values into editable columns in
    /// display order. A trailing newline from spreadsheet software is optional.
    pub fn paste_table_cells(
        &mut self,
        slot: usize,
        id: u64,
        text: &str,
    ) -> Result<(), TableEditError> {
        let ids = self.paste_targets(slot, id)?;
        self.paste_by_id(slot, &ids, text)
    }

    // Capture display order before an earlier queued write can reorder the page.
    pub(crate) fn paste_targets(&self, slot: usize, id: u64) -> Checked<Vec<u64>> {
        self.require_scope(slot)?;
        let (_, rows) = self.table(slot)?;
        if rows.page.is_none() {
            return Err("expected a paged SQLite table");
        }
        let first = rows.position(id).ok_or(OUTSIDE)?;
        (first..rows.resident_range().end)
            .map(|i| rows.id_at(i).ok_or(OUTSIDE))
            .collect()
    }

    pub(crate) fn paste_by_id(
        &mut self,
        slot: usize,
        ids: &[u64],
        text: &str,
    ) -> Result<(), TableEditError> {
        let (table, _) = self.table(slot)?;
        let columns: Vec<_> = table
            .columns
            .iter()
            .filter(|c| c.editable)
            .map(|c| c.key.clone())
            .collect();
        let mut edits = Vec::new();
        let mut width = None;
        for (offset, line) in text.lines().enumerate() {
            let &row = ids.get(offset).ok_or("paste exceeds the loaded page")?;
            let mut count = 0;
            for value in line.split('\t') {
                let col = columns.get(count).ok_or("paste exceeds editable columns")?;
                edits.push((row, col.as_str(), value));
                count += 1;
            }
            if width.replace(count).is_some_and(|n| n != count) {
                return Err("paste requires the same number of fields on every row".into());
            }
        }
        self.edit_table_cells(slot, &edits)
    }

    /// Undo the last saved table batch, even when its rows are now filtered out.
    /// History is local to this runtime and resets on a successful program reload.
    pub fn undo_table_edit(&mut self) -> Checked<bool> {
        self.replay_table_edit(true)
    }

    /// Reapply the last undone batch. A new successful edit clears the redo tail.
    pub fn redo_table_edit(&mut self) -> Checked<bool> {
        self.replay_table_edit(false)
    }

    fn replay_table_edit(&mut self, undo: bool) -> Checked<bool> {
        let index = if undo {
            let Some(i) = self.history.cursor.checked_sub(1) else {
                return Ok(false);
            };
            i
        } else {
            self.history.cursor
        };
        let Some(batch) = self.history.entries.get(index) else {
            return Ok(false);
        };
        let slot = self
            .mounted
            .iter()
            .position(|e| e.id == batch.node)
            .ok_or("return to the edited table to change its history")?;
        self.require_scope(slot)?;
        self.graph.edit_cells(batch, undo, &mut self.pool)?;
        self.history.cursor = if undo { index } else { index + 1 };
        self.committed()?;
        Ok(true)
    }
}
