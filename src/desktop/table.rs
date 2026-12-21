//! Tab visits each sortable header and one body row per table. The body
//! moves by ID, so sorting never retargets a pending activation.
use super::{Key, Target, View};

impl View {
    pub(super) fn table_tab_stop(&self, next: usize, back: bool) -> usize {
        let hit = &self.hits[next];
        let Target::TableRow(key, _) = &hit.target else {
            return next;
        };
        let (table, rows) = self.ui.table(hit.slot).unwrap();
        let start = self
            .hits
            .iter()
            .position(|h| matches!(&h.target, Target::TableRow(k, _) if k == key))
            .unwrap();
        if matches!(&self.focus, Some(Target::TableRow(k, _)) if k == key) {
            return if back {
                start - 1
            } else {
                (start + table.window(rows).len()) % self.hits.len()
            };
        }
        self.ui
            .value(&table.signal)
            .and_then(|v| rows.position(v as u64))
            .filter(|i| table.window(rows).contains(i))
            .map_or(start, |i| start + i - table.first)
    }

    pub(super) fn table_key(&mut self, key: Key, height: f64) -> bool {
        if !matches!(
            key,
            Key::Left
                | Key::Right
                | Key::Up
                | Key::Down
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
        ) {
            return false;
        }
        let Some(hit) = self.focused() else {
            return false;
        };
        let slot = hit.slot;
        let Ok((table, rows)) = self.ui.table(slot) else {
            return false;
        };
        let (name, current) = match &hit.target {
            Target::Header(name, field) => {
                if matches!(key, Key::Left | Key::Right) {
                    let col = table.columns.iter().position(|c| &c.key == field).unwrap();
                    let next = if key == Key::Left {
                        col.saturating_sub(1)
                    } else {
                        (col + 1).min(table.columns.len() - 1)
                    };
                    self.focus(Some(Target::Header(
                        name.clone(),
                        table.columns[next].key.clone(),
                    )));
                    self.keyboard_focus = true;
                    return true;
                }
                (name, None)
            }
            Target::TableRow(name, id) => (name, rows.position(*id)),
            _ => return false,
        };
        if rows.is_empty() {
            return true;
        }
        let i = current.unwrap_or(table.first);
        let last = rows.len() - 1;
        let index = match key {
            Key::Home => 0,
            Key::End => last,
            Key::PageUp => i.saturating_sub(table.visible),
            Key::PageDown => (i + table.visible).min(last),
            Key::Down if current.is_none() => table.first,
            Key::Down => (i + 1).min(last),
            Key::Up if current.is_none() => table.window(rows).end - 1,
            Key::Up => i.saturating_sub(1),
            _ => return false,
        };
        let name = name.clone();
        let first = table
            .first
            .clamp((index + 1).saturating_sub(table.visible), index);
        let offset = index - first;
        let bounds = self
            .hits
            .iter()
            .filter(|h| h.slot == slot && matches!(h.target, Target::TableRow(..)))
            .nth(offset)
            .map(|h| h.bounds);
        let result = self.ui.select_table_index(slot, index);
        self.error = result.err().map(str::to_owned);
        if let Ok(id) = result {
            self.keyboard_focus = true;
            self.focus(Some(Target::TableRow(name, id)));
            if let Some(b) = bounds {
                self.scroll += (b.y + b.h + 12. - height).max(0.) + (b.y - 12.).min(0.);
            }
        }
        self.ui.print_effects();
        true
    }
}
