//! Transient input routing above the retained tree. The trigger stays in
//! the focus chain while its popup owns keyboard and pointer events.
use super::{
    Event, Key, Mod, MouseButton, MouseWheelDirection, View, WindowEvent, display::Bounds,
};
use crate::{Overlay, Popup};

#[derive(Default)]
pub(super) struct Floating {
    pub search: super::search::Search,
    pub panel: Option<Bounds>,
    pub hits: Vec<(usize, Bounds)>,
    pressed: Option<(usize, Option<u64>)>,
    hover: Option<usize>,
    pub suppress_tip: bool,
    pub pointer_tip: bool,
}

pub(super) fn window(popup: Popup, height: f64, searching: bool) -> std::ops::Range<usize> {
    let header = if searching { 48. } else { 0. };
    let visible = (((height - 32. - header) / 36.) as usize)
        .clamp(1, 7)
        .min(popup.count);
    let start = popup
        .focus
        .saturating_sub(visible / 2)
        .min(popup.count - visible);
    start..start + visible
}

impl Floating {
    pub fn reset_pointer(&mut self) {
        self.hover = None;
        self.pressed = None;
        self.search.escape_pressed = false;
    }
    pub fn hit(&self, point: (f64, f64)) -> Option<usize> {
        self.hits
            .iter()
            .find(|(_, b)| b.contains(point))
            .map(|(i, _)| *i)
    }
}

#[derive(PartialEq)]
pub(super) struct MenuRow {
    pub label: String,
    pub separator: bool,
    pub color: Option<u32>,
}

#[derive(PartialEq)]
pub(super) struct LayerState {
    pub search: Option<super::search::QueryPaint>,
    pub menu: Vec<MenuRow>,
    pub anchor: Bounds,
    pub content: Overlay,
    pub popup: Option<Popup>,
    pub hover: Option<usize>,
    pub accent: u32,
    pub bg: u32,
    pub ink: u32,
    pub border: u32,
    pub option_bg: u32,
    pub option_ink: u32,
}

impl View {
    pub fn layer_state(&self, height: f64) -> Option<LayerState> {
        let popup = self.ui.popup();
        let hit = if let Some(p) = popup {
            self.hits.iter().find(|hit| hit.slot == p.slot)?
        } else if self.floating.suppress_tip {
            return None;
        } else if self.keyboard_focus && !self.floating.pointer_tip {
            self.focused()?
        } else {
            self.hit()?
        };
        let content = self.ui.overlay(hit.slot)?;
        if popup.is_none() && !matches!(content, Overlay::Tooltip { .. }) {
            return None;
        }
        let trigger = self.ui.items().nth(hit.slot)?;
        let menu = if matches!(content, Overlay::Menu { .. }) {
            self.ui
                .children(trigger.key)
                .map(|item| {
                    let crate::Node::MenuItem { label, separator } = item.node else {
                        unreachable!()
                    };
                    MenuRow {
                        label: label.clone(),
                        separator: *separator,
                        color: item.style.get("color").map(super::layout::color),
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        let accent = trigger
            .style
            .get("bg")
            .map(super::layout::color)
            .unwrap_or(0x0f766e);
        let tip = matches!(content, Overlay::Tooltip { .. });
        let surface = self.ui.style(if tip { "tooltip" } else { "popup" });
        let option = self.ui.style("option");
        let ink = surface
            .get("color")
            .map(super::layout::color)
            .unwrap_or(if tip { 0xffffff } else { 0x0f172a });
        Some(LayerState {
            search: self.query_paint(height),
            menu,
            bg: surface
                .get("bg")
                .map(super::layout::color)
                .unwrap_or(if tip { 0x0f172a } else { 0xffffff }),
            ink,
            border: surface
                .get("border")
                .map(super::layout::color)
                .unwrap_or(0xdbe3ed),
            option_bg: option
                .get("bg")
                .map(super::layout::color)
                .unwrap_or(0xccfbf1),
            option_ink: option
                .get("color")
                .map(super::layout::color)
                .unwrap_or(0x115e59),
            anchor: hit.bounds,
            content: content.clone(),
            popup,
            hover: self.floating.hover,
            accent,
        })
    }

    pub(super) fn close_popup(&mut self) {
        self.ui.dismiss_popup();
        if let Some(previous) = self.floating.search.restore.take() {
            self.focus(previous);
        }
        self.floating = Floating::default();
        self.pressed = None;
    }

    fn accept_popup(&mut self) {
        self.error = self.ui.accept_popup().err().map(str::to_owned);
        self.ui.print_effects();
        // Dispatch errors belong on the surface that owns the trigger.
        self.close_popup();
    }

    pub fn popup_key(&mut self, p: Popup, key: Key, shift: bool, repeat: bool, height: f64) {
        self.floating.reset_pointer();
        self.keyboard_focus = true;
        if self.ui.popup_query().is_some() {
            if !self.floating.search.edit.preedit.is_empty() {
                if key == Key::Escape {
                    self.floating.search.edit.preedit.clear();
                }
                return;
            }
            if key == Key::Space {
                return;
            }
        }
        let index = match key {
            Key::Escape => return self.close_popup(),
            Key::Tab if !p.modal => {
                self.close_popup();
                return self.navigate(shift, height);
            }
            _ if p.count == 0 => return,
            Key::Return | Key::KpEnter | Key::Space if !repeat => return self.accept_popup(),
            Key::Tab if shift => (p.focus + p.count - 1) % p.count,
            Key::Tab => (p.focus + 1) % p.count,
            Key::Up | Key::Left => p.focus.saturating_sub(1),
            Key::Down | Key::Right => (p.focus + 1).min(p.count - 1),
            Key::PageUp => p
                .focus
                .saturating_sub(window(p, height, self.ui.popup_query().is_some()).len()),
            Key::PageDown => (p.focus + window(p, height, self.ui.popup_query().is_some()).len())
                .min(p.count - 1),
            Key::Home => 0,
            Key::End => p.count - 1,
            _ => return,
        };
        self.ui.focus_popup(index).unwrap();
    }

    pub fn popup_down(&mut self, point: (f64, f64)) {
        self.mouse = point;
        self.pressed = None;
        let search = &mut self.floating.search;
        search.escape_pressed = search.escape.is_some_and(|b| b.contains(point));
        if search.escape_pressed {
            self.floating.pressed = None;
            return;
        }
        if let Some(field) = &search.field
            && field.bounds.contains(point)
        {
            if search.edit.preedit.is_empty() {
                search.edit.select(field.index(point.0), false);
                search.dragging = true;
            }
            self.floating.reset_pointer();
            return;
        }
        self.floating.pressed = self
            .floating
            .hit(point)
            .map(|i| (i, self.ui.popup_row_id(i)));
        if !self.floating.panel.is_some_and(|b| b.contains(point)) {
            self.close_popup();
        }
    }

    pub fn popup_up(&mut self, point: (f64, f64)) {
        self.mouse = point;
        self.floating.search.dragging = false;
        if std::mem::take(&mut self.floating.search.escape_pressed) {
            if self
                .floating
                .search
                .escape
                .is_some_and(|b| b.contains(point))
            {
                self.close_popup();
            }
            return;
        }
        if let Some((i, id)) = self.floating.pressed.take()
            && self.ui.popup_row_id(i) == id
            && self.floating.hit(point) == Some(i)
            && self.ui.focus_popup(i).is_ok()
        {
            self.accept_popup();
        }
    }

    pub fn popup_event(
        &mut self,
        p: Popup,
        event: Event,
        height: f64,
        clipboard: &sdl3::clipboard::ClipboardUtil,
    ) -> bool {
        let searching = self.ui.popup_query().is_some();
        match event {
            Event::TextEditing { text, .. } if searching => self.edit_query(|e| e.preedit = text),
            Event::TextInput { text, .. } if searching => self.edit_query(|e| e.replace(&text)),
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat,
                ..
            } => {
                let shift = keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
                if searching
                    && !matches!(
                        key,
                        Key::Escape
                            | Key::Tab
                            | Key::Up
                            | Key::Down
                            | Key::PageUp
                            | Key::PageDown
                            | Key::Return
                            | Key::KpEnter
                    )
                {
                    let ctrl = keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
                    self.edit_query(|e| e.key(key, shift, ctrl, clipboard));
                } else {
                    self.popup_key(p, key, shift, repeat, height);
                }
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => self.popup_down((x.into(), y.into())),
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => self.popup_up((x.into(), y.into())),
            Event::MouseMotion { x, y, .. } => {
                self.mouse = (x.into(), y.into());
                let search = &mut self.floating.search;
                if search.dragging
                    && let Some(field) = &search.field
                {
                    search.edit.select(field.index(self.mouse.0), true);
                    return true;
                }
                let hovered = self.floating.hit(self.mouse);
                if self.floating.hover == hovered {
                    return false;
                }
                self.floating.hover = hovered;
            }
            Event::MouseWheel { y, direction, .. }
                if matches!(
                    self.ui.overlay(p.slot),
                    Some(Overlay::Select { .. } | Overlay::Menu { .. } | Overlay::Picker(_))
                ) && y != 0. =>
            {
                let up = (y > 0.) != (direction == MouseWheelDirection::Flipped);
                self.popup_key(
                    p,
                    if up { Key::Up } else { Key::Down },
                    false,
                    false,
                    height,
                );
            }
            Event::Window {
                win_event: WindowEvent::MouseLeave,
                ..
            } => {
                self.mouse = (-1., -1.);
                self.floating.hover = None;
            }
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => self.close_popup(),
            Event::Window { .. } => {}
            _ => return false,
        }
        true
    }
}
