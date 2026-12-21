//! Transient popup editor. The runtime owns the committed query and row map.
//! Composition and selection never change which commands are available.
use super::{
    Edit, Target, View,
    display::{Bounds, Ink, Layer},
    layout::{Font, TextRun},
    paint::{caret, hit_index},
};
use pangocairo::pango;

pub(super) struct Field {
    pub bounds: Bounds,
    pub ime: (i32, i32, u32),
    layout: pango::Layout,
    left: f64,
}

impl Field {
    pub fn index(&self, x: f64) -> usize {
        hit_index(&self.layout, self.left, x)
    }
}

#[derive(Default)]
pub(super) struct Search {
    pub edit: Edit,
    pub field: Option<Field>,
    pub dragging: bool,
    pub escape: Option<Bounds>,
    pub escape_pressed: bool,
    pub restore: Option<Option<Target>>,
}

#[derive(PartialEq)]
pub(super) struct QueryPaint {
    pub rows: Vec<usize>,
    pub labels: Vec<String>,
    pub total: usize,
    pub editor: EditorPaint,
}

#[derive(PartialEq)]
pub(super) struct EditorPaint {
    text: String,
    cursor: usize,
    anchor: usize,
    preedit: String,
}

impl View {
    pub fn open_command(&mut self) {
        let Some(hit) = self.hits.iter().find(|h| {
            self.ui
                .overlay(h.slot)
                .is_some_and(crate::Overlay::is_command)
        }) else {
            return;
        };
        let target = hit.target.clone();
        self.floating.search.restore = Some(self.focus.clone());
        self.pressed = None;
        self.keyboard_focus = true;
        self.focus(Some(target));
        self.activate();
    }

    pub fn edit_query(&mut self, change: impl FnOnce(&mut Edit)) {
        let edit = &mut self.floating.search.edit;
        change(edit);
        if self.ui.popup_query() != Some(&edit.text) {
            self.ui
                .search_popup(&edit.text)
                .expect("validated popup editor text");
        }
        self.floating.reset_pointer();
    }

    pub fn query_paint(&self, height: f64) -> Option<QueryPaint> {
        self.ui.popup_query()?;
        let edit = &self.floating.search.edit;
        let popup = self.ui.popup()?;
        let rows: Vec<_> = super::floating::window(popup, height, true)
            .map(|i| self.ui.popup_source_index(i).unwrap())
            .collect();
        let (total, labels) = if let crate::Overlay::Picker(p) = self.ui.overlay(popup.slot)? {
            let view = self.ui.picker_view(popup.slot);
            (
                view.len(),
                rows.iter().map(|&i| view.picker_label(i, p)).collect(),
            )
        } else {
            (
                self.ui
                    .children(self.ui.items().nth(popup.slot)?.key)
                    .count(),
                Vec::new(),
            )
        };
        Some(QueryPaint {
            rows,
            total,
            labels,
            editor: EditorPaint::from(edit),
        })
    }
}

impl From<&Edit> for EditorPaint {
    fn from(edit: &Edit) -> Self {
        Self {
            text: edit.text.clone(),
            cursor: edit.cursor,
            anchor: edit.anchor,
            preedit: edit.preedit.clone(),
        }
    }
}

impl EditorPaint {
    pub fn paint(
        &self,
        out: &mut Layer<TextRun>,
        metrics: &pango::Context,
        bounds: Bounds,
        prompt: &str,
        ink: u32,
    ) -> Field {
        let font = Font {
            size: 15.,
            ..Font::default()
        };
        let mut text = self.text.clone();
        let start = self.cursor.min(self.anchor);
        let mut end = self.cursor.max(self.anchor);
        let mut cursor = self.cursor;
        if !self.preedit.is_empty() {
            text.replace_range(start..end, &self.preedit);
            end = start + self.preedit.len();
            cursor = end;
        }
        let layout = font.layout(metrics, &text);
        let (_, h) = layout.pixel_size();
        let top = (bounds.y + (bounds.h - h as f64) * 0.5).round();
        let pos = caret(&layout, cursor);
        let left = bounds.x - (pos + 2. - bounds.w).max(0.);
        let x = left + pos;
        out.clipped(bounds, |out| {
            if start != end {
                let a = left + caret(&layout, start);
                let b = left + caret(&layout, end);
                out.fill(
                    Bounds::new(a.min(b), top, (b - a).abs(), h as f64),
                    0.,
                    Ink::new(0x5288cd, 0.35),
                );
            }
            if text.is_empty() {
                out.text(
                    (left + 3., top),
                    TextRun::capture(&font.layout(metrics, prompt)),
                    Ink::new(ink, 0.6),
                );
            } else {
                out.text((left, top), TextRun::capture(&layout), ink);
            }
            out.fill(Bounds::new(x, top, 1.5, h as f64), 0., ink);
        });
        Field {
            bounds,
            layout,
            left,
            ime: (x as i32, top as i32, h as u32),
        }
    }
}
