//! A popup is transient interaction state. It never changes the compiled tree.
//! Successful reload replaces it, and a failed reload preserves the open popup.
use crate::{Checked, Node, Overlay, PickerAction, Runtime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Popup {
    pub slot: usize,
    pub focus: usize,
    pub count: usize,
    pub modal: bool,
}

impl Overlay {
    pub fn is_command(&self) -> bool {
        matches!(
            self,
            Self::Menu {
                search: Some(_),
                ..
            }
        ) || matches!(self, Self::Picker(p) if matches!(p.action, PickerAction::Row { .. }))
    }

    pub fn search(&self) -> Option<&crate::SearchSpec> {
        match self {
            Self::Picker(p) => Some(&p.search),
            Self::Select { search, .. } | Self::Menu { search, .. } => search.as_ref(),
            _ => None,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Picker(p) => p
                .selected
                .as_ref()
                .map(|(_, text)| text.as_str())
                .unwrap_or(&p.trigger),
            Self::Select {
                options,
                selected,
                placeholder,
                ..
            } => selected
                .and_then(|i| options.get(i))
                .map(String::as_str)
                .unwrap_or(placeholder),
            Self::Menu { trigger, .. }
            | Self::Dialog { trigger, .. }
            | Self::Popover { trigger, .. }
            | Self::Tooltip { trigger, .. } => trigger,
        }
    }

    pub(crate) fn open(&self, ui: &Runtime, slot: usize) -> Option<Popup> {
        let (count, focus, modal) = match self {
            Self::Picker(p) => (
                ui.picker_view(slot).len(),
                p.selected.as_ref().map_or(0, |(i, _)| *i),
                self.is_command(),
            ),
            Self::Dialog { .. } => (2, 0, true),
            Self::Menu { search, .. } => (
                ui.children(ui.mounted[slot].key).count(),
                0,
                search.is_some(),
            ),
            Self::Popover { .. } => (1, 0, false),
            Self::Select {
                options, selected, ..
            } => (options.len(), selected.unwrap_or(0), false),
            Self::Tooltip { .. } => return None,
        };
        Some(Popup {
            slot,
            count,
            focus,
            modal,
        })
    }
}

impl Runtime {
    pub(crate) fn picker_view(&self, slot: usize) -> &crate::ListView {
        self.graph
            .list_view(self.mounted[slot].id)
            .expect("validated picker")
    }

    /// Resolve a filtered result to a stable collection ID.
    pub fn popup_row_id(&self, index: usize) -> Option<u64> {
        let slot = self.popup()?.slot;
        let Overlay::Picker(_) = self.overlay(slot)? else {
            return None;
        };
        Some(
            self.picker_view(slot)
                .row_id(self.popup_source_index(index)?),
        )
    }

    pub fn overlay(&self, slot: usize) -> Option<&Overlay> {
        let row = self.mounted.get(slot)?;
        match &self.pool[row.id] {
            Node::Overlay(overlay) => Some(overlay),
            _ => None,
        }
    }

    /// The first dialog action cancels. Only its second action follows the
    /// checked edge. Selecting a row uses the ordinary atomic signal commit.
    pub fn accept_popup(&mut self) -> Checked<()> {
        let popup = self.popup().ok_or("no open popup")?;
        let source = self
            .popup_source_index(popup.focus)
            .ok_or("no matching results")?;
        match self.overlay(popup.slot) {
            Some(Overlay::Dialog { .. }) if popup.focus == 1 => self.dispatch_edge(popup.slot)?,
            Some(Overlay::Picker(p)) => {
                let id = self.popup_row_id(popup.focus).ok_or("missing picker row")?;
                match p.action.clone() {
                    PickerAction::Bind(name) => self.set_many(&[(&name, id as i64)])?,
                    PickerAction::Row { name, .. } => self.dispatch_row(popup.slot, id, &name)?,
                }
            }
            Some(Overlay::Select { signal, values, .. }) => {
                let name = signal.clone();
                let value = values[source];
                self.set_many(&[(&name, value)])?;
            }
            Some(Overlay::Menu { .. }) => {
                let key = self.mounted[popup.slot].key;
                let item = self
                    .children(key)
                    .nth(source)
                    .ok_or("menu item not mounted")?
                    .slot;
                self.dispatch_edge(item)?;
            }
            Some(Overlay::Dialog { .. } | Overlay::Popover { .. }) => {}
            _ => return Err("popup trigger is not mounted"),
        }
        self.dismiss_popup();
        Ok(())
    }
}
