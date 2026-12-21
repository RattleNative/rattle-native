//! A single transient draft follows a stable row ID. Reuse the header and
//! row hit regions so editing adds no per-cell tab stops or layout nodes.
use super::writes::Write;
use super::{
    Edit, Event, Key, Mod, MouseButton, Target, View, WindowEvent,
    display::{Bounds, Layer},
    layout::TextRun,
    search::{EditorPaint, Field},
};
use sdl3::clipboard::ClipboardUtil;

pub(super) struct Cell {
    slot: usize,
    id: u64,
    key: String,
    pub edit: Edit,
    field: Option<Field>,
    dragging: bool,
}

impl View {
    pub(super) fn paste_rows(&mut self, text: &str) {
        let Some(hit) = self.focused() else { return };
        let Target::TableRow(_, id) = hit.target else {
            return;
        };
        let slot = hit.slot;
        if !self
            .ui
            .table(slot)
            .is_ok_and(|(t, _)| t.columns.iter().any(|c| c.editable))
        {
            return;
        }
        if self.ui.filters_pending() {
            self.error = Some("finish filtering before pasting".into());
            return;
        }
        if let Some(queue) = &mut self.writes {
            match self.ui.paste_targets(slot, id) {
                Ok(ids) => queue.pending.push_back(Write::Paste {
                    slot,
                    ids,
                    text: text.into(),
                }),
                Err(error) => self.error = Some(error.into()),
            }
            return;
        }
        self.error = self
            .ui
            .paste_table_cells(slot, id, text)
            .err()
            .map(|e| e.to_string());
        self.ui.print_effects();
    }

    pub(super) fn start_cell(&mut self, x: Option<f64>) -> bool {
        let Some(hit) = self.focused() else {
            return false;
        };
        let Target::TableRow(_, id) = hit.target else {
            return false;
        };
        let slot = hit.slot;
        let Ok((table, rows)) = self.ui.table(slot) else {
            return false;
        };
        let Some(index) = rows.position(id) else {
            return false;
        };
        let Some(column) = table.columns.iter().find(|c| {
            c.editable
                && x.is_none_or(|x| {
                    self.hits.iter().any(|h| {
                        h.slot == slot
                            && matches!(&h.target, Target::Header(_, k) if *k == c.key)
                            && x >= h.bounds.x
                            && x < h.bounds.x + h.bounds.w
                    })
                })
        }) else {
            return false;
        };
        if self.ui.filters_pending() {
            self.error = Some("finish filtering before editing".into());
            return true;
        }
        let mut edit = Edit::new(&column.text(rows, index).unwrap());
        edit.anchor = 0;
        self.cell = Some(Cell {
            slot,
            id,
            key: column.key.clone(),
            edit,
            field: None,
            dragging: false,
        });
        self.error = None;
        self.pressed = None;
        true
    }

    pub(super) fn save_cell(&mut self) {
        self.submit_cell(None);
    }

    fn submit_cell(&mut self, next: Option<f64>) {
        let cell = self.cell.as_ref().unwrap();
        if let Some(queue) = &mut self.writes {
            queue.pending.push_back(Write::Cell {
                slot: cell.slot,
                id: cell.id,
                key: cell.key.clone(),
                text: cell.edit.text.clone(),
                next,
            });
            self.error = None;
            return;
        }
        self.error = self
            .ui
            .edit_table_cells(cell.slot, &[(cell.id, &cell.key, &cell.edit.text)])
            .err()
            .map(|e| e.to_string());
        if self.error.is_none() {
            self.cell = None;
            self.ui.print_effects();
            if let Some(x) = next {
                self.start_cell(Some(x));
            }
        }
    }

    pub(super) fn advance_cell(&mut self, back: bool) {
        let cell = self.cell.as_ref().unwrap();
        let slot = cell.slot;
        let columns = &self.ui.table(slot).unwrap().0.columns;
        let current = columns.iter().position(|c| c.key == cell.key).unwrap();
        let next = if back {
            columns[..current].iter().rev().find(|c| c.editable)
        } else {
            columns[current + 1..].iter().find(|c| c.editable)
        };
        let x = next
            .and_then(|c| {
                self.hits.iter().find(|h| {
                    h.slot == slot && matches!(&h.target, Target::Header(_, k) if *k == c.key)
                })
            })
            .map(|h| h.bounds.x + h.bounds.w * 0.5);
        self.submit_cell(x);
    }

    pub(super) fn cell_event(&mut self, event: &Event, clipboard: &ClipboardUtil) -> bool {
        let cell = self.cell.as_mut().unwrap();
        let edit = &mut cell.edit;
        match event {
            Event::TextEditing { text, .. } => edit.preedit.clone_from(text),
            Event::TextInput { text, .. } => edit.replace(text),
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat,
                ..
            } => {
                let shift = keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
                let ctrl = keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
                match key {
                    Key::Tab if !repeat && edit.preedit.is_empty() => self.advance_cell(shift),
                    Key::Escape if !edit.preedit.is_empty() => edit.preedit.clear(),
                    Key::Escape if !repeat => {
                        self.cell = None;
                        self.error = None;
                    }
                    Key::Return | Key::KpEnter if !repeat && edit.preedit.is_empty() => {
                        self.save_cell()
                    }
                    _ => edit.key(*key, shift, ctrl, clipboard),
                }
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                clicks,
                ..
            } => {
                self.mouse = ((*x).into(), (*y).into());
                if let Some(field) = &cell.field
                    && field.bounds.contains(self.mouse)
                {
                    if *clicks >= 2 {
                        edit.anchor = 0;
                        edit.cursor = edit.text.len();
                    } else {
                        edit.select(field.index(self.mouse.0), false);
                        cell.dragging = true;
                    }
                } else if edit.preedit.is_empty() {
                    // Consume this click. Saving may move or remove the row.
                    self.save_cell();
                }
            }
            Event::MouseMotion { x, y, .. } => {
                self.mouse = ((*x).into(), (*y).into());
                if cell.dragging
                    && let Some(field) = &cell.field
                {
                    edit.select(field.index(self.mouse.0), true);
                }
            }
            Event::MouseButtonUp { .. } => cell.dragging = false,
            Event::MouseWheel { .. } => {}
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                edit.preedit.clear();
                cell.dragging = false;
                return false;
            }
            _ => return false,
        }
        true
    }

    pub(super) fn paint_cell(
        &mut self,
        out: &mut Layer<TextRun>,
        metrics: &pangocairo::pango::Context,
    ) -> Option<Bounds> {
        let cell = self.cell.as_mut()?;
        let row = self
            .hits
            .iter()
            .find(|h| {
                h.slot == cell.slot && matches!(h.target, Target::TableRow(_, id) if id == cell.id)
            })?
            .bounds;
        let col = self
            .hits
            .iter()
            .find(|h| {
                h.slot == cell.slot && matches!(&h.target, Target::Header(_, k) if *k == cell.key)
            })?
            .bounds;
        let b = Bounds::new(col.x + 1., row.y + 1., col.w - 2., row.h - 2.);
        out.fill(b, 5., 0xffffff);
        out.stroke(
            b,
            5.,
            2.,
            if self.error.is_some()
                || self
                    .writes
                    .as_ref()
                    .is_some_and(|queue| queue.notice.is_some())
            {
                0xb91c1c
            } else {
                0x0f766e
            },
        );
        let inset = Bounds::new(b.x + 8., b.y, (b.w - 16.).max(1.), b.h);
        let field = EditorPaint::from(&cell.edit).paint(out, metrics, inset, "", 0x0f172a);
        self.ime = Some(field.ime);
        cell.field = Some(field);
        Some(b)
    }
}
