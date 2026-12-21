//! A table owns one query view. Its viewport and sort order are transient,
//! while selection is a numeric signal shared with other controls.
use crate::{Checked, ListView, Node, Runtime, Table};

impl crate::Column {
    /// Format a single source or lookup field without materializing list cells.
    pub fn text(&self, rows: &ListView, index: usize) -> Option<String> {
        match rows.field(index, &self.key)? {
            crate::bridge::Field::Text(value) => Some(value.clone()),
            crate::bridge::Field::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }
}

impl Table {
    pub fn window(&self, rows: &ListView) -> std::ops::Range<usize> {
        self.first..(self.first + self.visible).min(rows.len())
    }

    pub(crate) fn reveal(&mut self, rows: &ListView, selected: i64) {
        self.first = self.first.min(rows.len().saturating_sub(self.visible));
        if let Some(i) = rows.position(selected as u64) {
            self.first = self.first.clamp((i + 1).saturating_sub(self.visible), i);
        }
    }
}

impl Runtime {
    pub fn table(&self, slot: usize) -> Checked<(&Table, &ListView)> {
        let entry = self.mounted.get(slot).ok_or("table not mounted")?;
        let Node::Table(table) = &self.pool[entry.id] else {
            return Err("expected table");
        };
        Ok((table, self.graph.list_view(entry.id)?))
    }

    /// Save one explicitly editable field of a resident SQLite row. Keep
    /// selection tied to the ID even if the edit removes it from the filter.
    #[cfg(feature = "sqlite")]
    pub fn edit_table_cell(
        &mut self,
        slot: usize,
        id: u64,
        field: &str,
        text: &str,
    ) -> Checked<()> {
        self.edit_table_cells(slot, &[(id, field, text)])
            .map_err(|e| e.reason)
    }

    /// Cycle ascending, descending, then source order. Ties keep source order.
    pub fn sort_table(&mut self, slot: usize, field: &str) -> Checked<()> {
        self.require_scope(slot)?;
        let (table, rows) = self.table(slot)?;
        if !table.columns.iter().any(|c| c.key == field) {
            return Err("unknown table column");
        }
        let id = self.mounted[slot].id;
        let mut spec = table.clone();
        spec.sort = match &table.sort {
            Some((key, true)) if key == field => None,
            Some((key, false)) if key == field => Some((field.into(), true)),
            _ => Some((field.into(), false)),
        };
        if rows.page.is_some() {
            #[cfg(feature = "sqlite")]
            {
                spec.first = 0;
                self.graph
                    .move_page(id, &mut spec, self.value(&table.signal))?;
            }
        } else {
            self.graph.sort_table(id, &mut spec);
        }
        self.pool[id] = Node::Table(Box::new(spec));
        self.committed()
    }

    /// Scroll by rows, returning false at a boundary so the page can scroll.
    pub fn scroll_table(&mut self, slot: usize, delta: isize) -> Checked<bool> {
        self.require_scope(slot)?;
        let (table, rows) = self.table(slot)?;
        let first = table
            .first
            .saturating_add_signed(delta)
            .min(rows.len().saturating_sub(table.visible));
        if first == table.first {
            return Ok(false);
        }
        #[cfg(feature = "sqlite")]
        if rows.page.is_some() {
            let id = self.mounted[slot].id;
            let mut spec = table.clone();
            spec.first = first;
            self.graph.move_page(id, &mut spec, None)?;
            self.pool[id] = Node::Table(Box::new(spec));
            self.committed()?;
            return Ok(true);
        }
        let Node::Table(table) = &mut self.pool[self.mounted[slot].id] else {
            unreachable!()
        };
        table.first = first;
        self.graph.label_updates = None;
        self.committed()?;
        Ok(true)
    }

    /// Resolve a global result index, including a row outside the loaded page.
    pub fn table_id_at(&self, slot: usize, index: usize) -> Checked<u64> {
        let (_table, rows) = self.table(slot)?;
        if index >= rows.len() {
            return Err("table index out of range");
        }
        if let Some(id) = rows.id_at(index) {
            return Ok(id);
        }
        #[cfg(feature = "sqlite")]
        if let Some(page) = &rows.page {
            return self.graph.selection(rows)?.id_at(_table, index, page);
        }
        Err("table row unavailable")
    }

    /// Select a zero-based index in the current result order and return its stable ID.
    pub fn select_table_index(&mut self, slot: usize, index: usize) -> Checked<u64> {
        self.require_scope(slot)?;
        let (_, rows) = self.table(slot)?;
        if index >= rows.len() {
            return Err("table index out of range");
        }
        if let Some(id) = rows.id_at(index) {
            self.select_table_row(slot, id)?;
            return Ok(id);
        }
        #[cfg(feature = "sqlite")]
        if rows.page.is_some() {
            return self.select_page_index(slot, index);
        }
        Err("table row unavailable")
    }

    #[cfg(feature = "sqlite")]
    fn select_page_index(&mut self, slot: usize, index: usize) -> Checked<u64> {
        let id = self
            .graph
            .select_index(self.mounted[slot].id, index, &mut self.pool)?;
        self.committed()?;
        Ok(id)
    }

    /// Only matching IDs can be selected, including rows beyond the viewport.
    pub fn select_table_row(&mut self, slot: usize, id: u64) -> Checked<()> {
        self.require_scope(slot)?;
        let (table, rows) = self.table(slot)?;
        let signal = table.signal.clone();
        let position = rows.position(id);
        #[cfg(feature = "sqlite")]
        if rows.page.is_some() && position.is_none() {
            let index = self
                .graph
                .selection(rows)?
                .rank(table, id as i64)?
                .ok_or("item not visible")?;
            return self.select_page_index(slot, index).map(|_| ());
        }
        let index = position.ok_or("item not visible")?;
        if self.value(&signal) == Some(id as i64) {
            // Re-selecting the current row can bypass both commit and paging.
            #[cfg(feature = "sqlite")]
            if rows.page.is_some()
                && let Some(db) = self.graph.page_db()
            {
                db.check_version()?;
            }
            let first = table
                .first
                .clamp((index + 1).saturating_sub(table.visible), index);
            self.scroll_table(slot, first as isize - table.first as isize)?;
            return Ok(());
        }
        self.set_many(&[(&signal, id as i64)])
    }
}
