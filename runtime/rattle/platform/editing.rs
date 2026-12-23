//! Translate SDL events into byte ranges for the mounted Rattle editor.
use crate::frames::field::{Editing, Field, valid};
use sdl3::{
    clipboard::ClipboardUtil,
    keyboard::{Keycode as Key, Mod},
};
use unicode_segmentation::UnicodeSegmentation;

fn stops(text: &str) -> impl DoubleEndedIterator<Item = usize> + '_ {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .chain(std::iter::once(text.len()))
}

pub fn place(
    fields: &[Field],
    active: Option<&Editing>,
    (x, y): (u32, u32),
    end: u32,
    mods: Mod,
) -> Option<String> {
    let f = fields.iter().find(|f| {
        let r = f.bounds;
        (r.x..r.x + r.w).contains(&f64::from(x)) && (r.y..r.y + r.h).contains(&f64::from(y))
    })?;
    let nearest = |x| {
        let distance = |i| (f.origin + f.run.cursor(i).map_or(0., |r| r.x) - f64::from(x)).abs();
        stops(&f.value)
            .min_by(|&i, &j| distance(i).total_cmp(&distance(j)))
            .unwrap_or(0)
    };
    let anchor = active
        .filter(|e| e.key == f.key && mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD))
        .map_or_else(|| nearest(x), |e| e.anchor);
    Some(format!("place {x},{y} {anchor} {}", nearest(end)))
}

pub fn preedit(text: &str, start: i32) -> String {
    if !valid(text) {
        return "edit cancel".into();
    }
    let pos = text
        .char_indices()
        .nth(start as usize)
        .map_or(text.len(), |(i, _)| i);
    format!("edit preedit {pos} {text}")
}

pub fn commit(text: &str) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    Some(if valid(text) {
        format!("edit commit {text}")
    } else {
        "edit reject".into()
    })
}

pub fn key(
    e: &Editing,
    key: Key,
    mods: Mod,
    repeat: bool,
    clipboard: &ClipboardUtil,
) -> Option<String> {
    if mods.intersects(Mod::LALTMOD | Mod::RALTMOD | Mod::LGUIMOD | Mod::RGUIMOD) {
        return None;
    }
    if !e.pending.is_empty() {
        return match key {
            Key::Escape if !repeat => Some("edit cancel".into()),
            Key::Tab => super::key_event(key, mods, repeat).map(str::to_owned),
            _ => None,
        };
    }
    if mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
        if repeat {
            return None;
        }
        let (a, b) = e.range();
        return match key {
            Key::A => Some("edit select".into()),
            Key::Z if !mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("edit undo".into()),
            Key::Z | Key::Y => Some("edit redo".into()),
            Key::C | Key::X if a != b => {
                clipboard.set_clipboard_text(&e.value[a..b]).ok()?;
                (key == Key::X).then(|| "edit cut".into())
            }
            Key::V => commit(&clipboard.clipboard_text().ok()?),
            _ => None,
        };
    }
    match key {
        Key::Return | Key::KpEnter
            if !repeat && !mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) =>
        {
            Some("edit submit".into())
        }
        Key::Tab | Key::PageUp | Key::PageDown | Key::Escape if !repeat || key != Key::Escape => {
            super::key_event(key, mods, repeat).map(str::to_owned)
        }
        _ => movement(e, key, mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)),
    }
}

fn movement(e: &Editing, key: Key, extend: bool) -> Option<String> {
    let (a, b) = e.range();
    let pos = match key {
        Key::Home => 0,
        Key::End => e.value.len(),
        Key::Left if !extend && a != b => a,
        Key::Right if !extend && a != b => b,
        Key::Left | Key::Backspace => stops(&e.value).rfind(|&i| i < e.cursor).unwrap_or(0),
        Key::Right | Key::Delete => stops(&e.value)
            .find(|&i| i > e.cursor)
            .unwrap_or(e.value.len()),
        _ => return None,
    };
    let op = if matches!(key, Key::Backspace | Key::Delete) {
        "erase"
    } else if extend {
        "extend"
    } else {
        "move"
    };
    Some(format!("edit {op} {pos}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphemes_and_reverse_selections() {
        let e = Editing::parse("1 3 3 0 0 e\u{301}👩‍💻中").unwrap();
        assert_eq!(movement(&e, Key::Backspace, false).unwrap(), "edit erase 0");
        assert_eq!(movement(&e, Key::Right, true).unwrap(), "edit extend 14");
        let e = Editing::parse("1 14 3 0 0 e\u{301}👩‍💻中").unwrap();
        assert_eq!(movement(&e, Key::Right, false).unwrap(), "edit move 14");
        assert_eq!(movement(&e, Key::Left, false).unwrap(), "edit move 3");
    }

    #[test]
    fn text_cannot_inject_events() {
        assert_eq!(preedit("注音", 1), "edit preedit 3 注音");
        assert_eq!(preedit("", -1), "edit preedit 0 ");
        assert_eq!(commit("  ").unwrap(), "edit commit   ");
        for invalid in ["\nactivate", "\r", "a\tb", "\0", &"a".repeat(513)] {
            assert_eq!(commit(invalid).unwrap(), "edit reject");
            assert_eq!(preedit(invalid, 1), "edit cancel");
        }
    }
}
