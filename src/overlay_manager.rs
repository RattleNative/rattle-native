//! Only a dialog can own a second interactive layer. Keep the parent in the
//! popup state so dismissal cannot accidentally reactivate the page.
use crate::{Checked, Node, Overlay, Popup, Runtime};

#[derive(Debug)]
struct Search {
    query: String,
    // Map visible result positions to the original values or checked actions.
    // No allocation or scan for an empty query.
    rows: Option<Vec<usize>>,
    generation: u64,
    focus_id: Option<u64>,
}

impl Search {
    fn source(&self, index: usize) -> usize {
        self.rows.as_ref().map_or(index, |rows| rows[index])
    }

    fn position(&self, source: usize) -> Option<usize> {
        self.rows
            .as_ref()
            .map_or(Some(source), |rows| rows.iter().position(|&i| i == source))
    }
}

// Earlier tuple entries dominate. Prefer contiguous terms, then prefixes,
// then short gaps. Stable sorting preserves query order for equal scores.
fn fuzzy_score(label: &str, terms: &[&str]) -> Option<(usize, usize, usize)> {
    let label = label.to_lowercase();
    let mut score = (0, 0, 0);
    for &term in terms {
        if let Some(start) = label.find(term) {
            score.1 += usize::from(start != 0);
            continue;
        }
        let mut chars = label.chars();
        for (i, c) in term.chars().enumerate() {
            let skipped = chars.position(|v| v == c)?;
            if i == 0 {
                score.1 += usize::from(skipped != 0);
            } else {
                score.2 += skipped;
            }
        }
        score.0 += 1;
    }
    Some(score)
}

#[derive(Debug, Default)]
enum Layer {
    #[default]
    Page,
    Dialog(usize),
    Popup {
        parent: Option<usize>,
        popup: Popup,
        search: Option<Search>,
    },
}

#[derive(Debug)]
pub(crate) struct OverlayManager {
    active: Layer,
    // Indexed by screen then slot. Children belong to their trigger's slot.
    scopes: Vec<Vec<Option<usize>>>,
}

impl OverlayManager {
    pub fn new(scopes: Vec<Vec<Option<usize>>>) -> Self {
        Self {
            active: Layer::Page,
            scopes,
        }
    }

    pub fn clear(&mut self) {
        self.active = Layer::Page;
    }
}

impl Runtime {
    /// Slot of the active compound dialog, including while its menu is open.
    pub fn dialog(&self) -> Option<usize> {
        match self.overlays.active {
            Layer::Page => None,
            Layer::Dialog(slot) => Some(slot),
            Layer::Popup { parent, .. } => parent,
        }
    }

    /// Hosts track transient focus independently of data revisions.
    pub fn popup(&self) -> Option<Popup> {
        match self.overlays.active {
            Layer::Popup { popup, .. } => Some(popup),
            _ => None,
        }
    }

    /// Dismiss exactly one layer, returning false when already on the page.
    pub fn dismiss_overlay(&mut self) -> bool {
        self.overlays.active = match self.overlays.active {
            Layer::Page => return false,
            Layer::Popup {
                parent: Some(slot), ..
            } => Layer::Dialog(slot),
            Layer::Popup { parent: None, .. } | Layer::Dialog(_) => Layer::Page,
        };
        true
    }

    pub fn dismiss_popup(&mut self) {
        if self.popup().is_some() {
            self.dismiss_overlay();
        }
    }

    /// Explicitly close the dialog and any popup it owns.
    pub fn dismiss_dialog(&mut self) {
        if self.dialog().is_some() {
            self.overlays.clear();
        }
    }

    /// Current transient query, present only in a command palette or combobox.
    pub fn popup_query(&self) -> Option<&str> {
        match &self.overlays.active {
            Layer::Popup {
                search: Some(search),
                ..
            } => Some(&search.query),
            _ => None,
        }
    }

    pub fn popup_source_index(&self, index: usize) -> Option<usize> {
        let Layer::Popup { popup, search, .. } = &self.overlays.active else {
            return None;
        };
        if index >= popup.count {
            return None;
        }
        Some(search.as_ref().map_or(index, |s| s.source(index)))
    }

    /// Static choices use substring matching. Collection pickers also match
    /// ordered subsequences and rank the results without rendering any cells.
    pub fn search_popup(&mut self, query: &str) -> Checked<()> {
        if !crate::valid_text(query) {
            return Err("invalid search text");
        }
        let popup = self.popup().ok_or("no searchable popup")?;
        let spec = self
            .overlay(popup.slot)
            .filter(|s| s.search().is_some())
            .ok_or("no searchable popup")?;
        let mut next = spec.open(self, popup.slot).unwrap();
        let normalized = query.to_lowercase();
        let terms: Vec<_> = normalized.split_whitespace().collect();
        let mut search = Search {
            query: query.into(),
            rows: None,
            generation: 0,
            focus_id: None,
        };
        if !terms.is_empty() {
            let contains = |label: &str| {
                let label = label.to_lowercase();
                terms.iter().all(|term| label.contains(term))
            };
            let rows: Vec<usize> = match spec {
                Overlay::Picker(picker) => {
                    let view = self.picker_view(popup.slot);
                    let mut ranked: Vec<_> = (0..view.len())
                        .filter_map(|i| {
                            fuzzy_score(&view.label(i, &picker.field), &terms)
                                .map(|score| (score, i))
                        })
                        .collect();
                    ranked.sort_by_key(|r| r.0);
                    ranked.into_iter().map(|(_, i)| i).collect()
                }
                Overlay::Select { options, .. } => options
                    .iter()
                    .enumerate()
                    .filter_map(|(i, label)| contains(label).then_some(i))
                    .collect(),
                Overlay::Menu { .. } => self
                    .children(self.mounted[popup.slot].key)
                    .enumerate()
                    .filter_map(|(i, item)| {
                        matches!(item.node, Node::MenuItem { label, .. } if contains(label))
                            .then_some(i)
                    })
                    .collect(),
                _ => unreachable!(),
            };
            next.count = rows.len();
            next.focus = 0;
            search.rows = Some(rows);
        }
        if matches!(spec, Overlay::Picker(_)) {
            let view = self.picker_view(popup.slot);
            search.generation = view.generation;
            if next.count != 0 {
                search.focus_id = Some(view.row_id(search.source(next.focus)));
            }
        }
        self.overlays.active = Layer::Popup {
            parent: self.dialog(),
            popup: next,
            search: Some(search),
        };
        Ok(())
    }

    // External writes and host replies can reorder a picker between key events.
    // If its highlighted row disappears, never dispatch the replacement row.
    pub(crate) fn refresh_picker(&mut self) {
        let Layer::Popup {
            popup,
            search: Some(search),
            ..
        } = &self.overlays.active
        else {
            return;
        };
        let slot = popup.slot;
        if !matches!(self.overlay(slot), Some(Overlay::Picker(_)))
            || self.picker_view(slot).generation == search.generation
        {
            return;
        }
        let focus = search.focus_id;
        let query = search.query.clone();
        self.search_popup(&query)
            .expect("previously validated search");
        if let Some(id) = focus {
            let Layer::Popup {
                search: Some(search),
                ..
            } = &self.overlays.active
            else {
                unreachable!()
            };
            let position = self
                .picker_view(slot)
                .position(id)
                .and_then(|source| search.position(source));
            if let Some(i) = position {
                self.focus_popup(i).unwrap();
            } else {
                self.dismiss_popup();
            }
        }
    }

    pub fn focus_popup(&mut self, index: usize) -> Checked<()> {
        let id = self.popup_row_id(index);
        let Layer::Popup { popup, search, .. } = &mut self.overlays.active else {
            return Err("no open popup");
        };
        if index >= popup.count {
            return Err("popup index out of range");
        }
        popup.focus = index;
        if let Some(search) = search {
            search.focus_id = id;
        }
        Ok(())
    }

    /// The dialog trigger that owns this slot, if it belongs to dialog content.
    pub fn dialog_owner(&self, slot: usize) -> Option<usize> {
        self.overlays
            .scopes
            .get(self.state)
            .and_then(|slots| slots.get(slot))
            .copied()
            .flatten()
    }

    pub(crate) fn in_scope(&self, slot: usize) -> bool {
        self.dialog_owner(slot) == self.dialog()
            && self
                .mounted
                .get(slot)
                .is_some_and(|r| !matches!(self.pool[r.id], Node::MenuItem { .. }))
    }

    pub(crate) fn require_scope(&self, slot: usize) -> Checked<()> {
        if self.popup().is_some() {
            return Err("dismiss the open popup first");
        }
        if !self.in_scope(slot) {
            return Err("control is outside the active dialog scope");
        }
        Ok(())
    }

    /// Called after the event source passes the active scope check.
    pub(crate) fn open_overlay(&mut self, slot: usize) -> bool {
        let next = match &self.pool[self.mounted[slot].id] {
            Node::Dialog(_) => Layer::Dialog(slot),
            Node::Overlay(spec) => {
                let Some(popup) = spec.open(self, slot) else {
                    return false;
                };
                Layer::Popup {
                    parent: self.dialog(),
                    search: None,
                    popup,
                }
            }
            _ => return false,
        };
        self.overlays.active = next;
        if self.overlay(slot).is_some_and(|s| s.search().is_some()) {
            self.search_popup("").expect("searchable popup");
        }
        true
    }
}
