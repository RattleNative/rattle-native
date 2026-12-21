//! UTF-8 byte positions match Pango. Move and delete by grapheme cluster.
use sdl3::{clipboard::ClipboardUtil, keyboard::Keycode as Key};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Edit {
    pub cursor: usize,
    pub anchor: usize,
    pub preedit: String,
    pub text: String,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
}

impl Edit {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            cursor: text.len(),
            anchor: text.len(),
            ..Self::default()
        }
    }

    pub fn range(&self) -> std::ops::Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn select(&mut self, pos: usize, extend: bool) {
        self.cursor = self
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|i| *i >= pos)
            .unwrap_or(self.text.len());
        if !extend {
            self.anchor = self.cursor;
        }
    }

    pub fn replace(&mut self, s: &str) {
        self.preedit.clear();
        let range = self.range();
        if self.text.len() - range.len() + s.len() > 512 || !crate::valid_text(s) {
            return;
        }
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo.push((self.text.clone(), self.cursor));
        self.redo.clear();
        let at = range.start + s.len();
        self.text.replace_range(range, s);
        self.select(at, false);
    }

    pub fn key(&mut self, key: Key, shift: bool, ctrl: bool, clipboard: &ClipboardUtil) {
        if !self.preedit.is_empty() {
            return;
        }
        let range = self.range();
        let prev = self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.cursor
            + self.text[self.cursor..]
                .graphemes(true)
                .next()
                .map_or(0, str::len);
        match key {
            Key::Left => self.select(
                if !shift && !range.is_empty() {
                    range.start
                } else {
                    prev
                },
                shift,
            ),
            Key::Right => self.select(
                if !shift && !range.is_empty() {
                    range.end
                } else {
                    next
                },
                shift,
            ),
            Key::Home => self.select(0, shift),
            Key::End => self.select(self.text.len(), shift),
            Key::Backspace | Key::Delete => {
                if range.is_empty() {
                    self.anchor = if key == Key::Backspace { prev } else { next };
                }
                if self.cursor != self.anchor {
                    self.replace("");
                }
            }
            Key::A if ctrl => {
                self.anchor = 0;
                self.cursor = self.text.len();
            }
            Key::C | Key::X if ctrl && !range.is_empty() => {
                if clipboard.set_clipboard_text(&self.text[range]).is_ok() && key == Key::X {
                    self.replace("");
                }
            }
            Key::V if ctrl => {
                if let Ok(s) = clipboard.clipboard_text() {
                    self.replace(&s);
                }
            }
            Key::Z | Key::Y if ctrl => {
                let (from, to) = if shift || key == Key::Y {
                    (&mut self.redo, &mut self.undo)
                } else {
                    (&mut self.undo, &mut self.redo)
                };
                if let Some((text, pos)) = from.pop() {
                    to.push((std::mem::replace(&mut self.text, text), self.cursor));
                    self.select(pos, false);
                }
            }
            _ => {}
        }
    }
}
