//! One bounded command reader shared by the offline and live presenters.
pub mod field;
#[path = "../src/tokens.rt"]
pub mod tokens;
use field::{Editing, Field};
use rattle_native::desktop::drawing::{Bounds, Canvas, Font, Pixels, Slot, TextAlign, Viewport};
use std::io::{BufRead, Read};
use tokens::Theme;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn label_font(size: &str, weight: &str, label: &str) -> Result<Font<'static>> {
    let size = size.parse::<u8>()?;
    if !(8..=160).contains(&size) || label.len() > 2048 || label.chars().any(char::is_control) {
        return Err("invalid label".into());
    }
    let mut font = Font::new("Sans", size.into());
    font.bold = match weight {
        "bold" => true,
        "normal" => false,
        _ => return Err("invalid font weight".into()),
    };
    Ok(font)
}

fn color(word: &str) -> Result<u32> {
    let hex = word.strip_prefix('#').ok_or("expected #RRGGBB")?;
    if hex.len() != 6 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid color".into());
    }
    Ok(u32::from_str_radix(hex, 16)?)
}

fn rect(words: &[&str], viewport: Viewport) -> Result<Pixels> {
    let [x, y, w, h] = words else {
        return Err("expected rectangle".into());
    };
    let r = Pixels {
        x: x.parse()?,
        y: y.parse()?,
        w: w.parse()?,
        h: h.parse()?,
    };
    if r.w == 0
        || r.h == 0
        || r.x.checked_add(r.w).is_none_or(|v| v > viewport.pixels.0)
        || r.y.checked_add(r.h).is_none_or(|v| v > viewport.pixels.1)
    {
        return Err("rectangle outside viewport".into());
    }
    Ok(r)
}

// Preserve the original geometry of partially visible rows. Clipping the
// shape itself would move the text baseline and round the cut edges.
fn clipped_rect(words: &[&str], clip: Pixels) -> Result<(Bounds, Bounds)> {
    let [x, y, w, h] = words else {
        return Err("expected content rectangle".into());
    };
    let x = x.parse::<u32>()?;
    let y = y.parse::<i32>()?;
    let w = w.parse::<u32>()?;
    let h = h.parse::<i32>()?;
    let bottom = y.checked_add(h).ok_or("invalid content rectangle")?;
    let top = y.max(clip.y as i32);
    let end = bottom.min((clip.y + clip.h) as i32);
    if x < clip.x
        || x.checked_add(w).is_none_or(|r| r > clip.x + clip.w)
        || w == 0
        || h > 1_300_000
        || end <= top
    {
        return Err("outside content clip".into());
    }
    Ok((
        Bounds::new(x.into(), y.into(), w.into(), h.into()),
        Bounds::new(x.into(), top.into(), w.into(), (end - top).into()),
    ))
}

fn line(reader: &mut impl BufRead) -> Result<Option<String>> {
    let mut text = String::new();
    if reader.take(2178).read_line(&mut text)? == 0 {
        return Ok(None);
    }
    if !text.ends_with('\n') || text.len() > 2177 {
        return Err("oversized or unterminated command".into());
    }
    text.pop();
    Ok(Some(text))
}

fn viewport(header: &str) -> Result<Viewport> {
    let Some((w, h)) = header
        .strip_prefix("viewport ")
        .and_then(|s| s.split_once(' '))
    else {
        return Err("expected viewport".into());
    };
    let size = (w.parse::<u32>()?, h.parse::<u32>()?);
    if size.0 > 4096 || size.1 > 4096 {
        return Err("oversized viewport".into());
    }
    Ok(Viewport { size, pixels: size })
}

pub struct Frames<R> {
    reader: R,
    pub canvas: Canvas,
    pub editing: Option<Editing>,
    pub fields: Vec<Field>,
    initial: bool,
    theme: Theme,
}

impl<R: BufRead> Frames<R> {
    pub fn open(mut reader: R) -> Result<Self> {
        let header = line(&mut reader)?.ok_or("missing viewport")?;
        let vp = viewport(&header)?;
        Ok(Self {
            reader,
            canvas: Canvas::new(vp)?,
            initial: true,
            theme: Theme::Light,
            editing: None,
            fields: Vec::new(),
        })
    }

    pub fn next_frame(&mut self) -> Result<Option<(u8, Vec<Pixels>)>> {
        let Some(mut header) = line(&mut self.reader)? else {
            return Ok(None);
        };
        if !self.initial && header.starts_with("viewport ") {
            self.canvas.resize(viewport(&header)?)?;
            self.initial = true;
            header = line(&mut self.reader)?.ok_or("missing resize frame")?;
        }
        let canvas = &mut self.canvas;
        let vp = canvas.viewport();
        let context = canvas.text_context();
        let Some((state, bg)) = header
            .strip_prefix("frame ")
            .and_then(|s| s.split_once(' '))
        else {
            return Err("expected frame".into());
        };
        let state: u8 = state.parse()?;
        let (bg, theme) = match bg.split_once(' ') {
            None => (bg, Theme::Light),
            Some((color, "dark")) => (color, Theme::Dark),
            _ => return Err("invalid frame theme".into()),
        };
        let palette = theme.palette();
        canvas.set_background(color(bg)?);
        canvas.clear_content();
        let mut damage = Vec::new();
        let mut slot = 0;
        let mut clip = None;
        self.editing = None;
        self.fields.clear();
        loop {
            let line = line(&mut self.reader)?.ok_or("incomplete frame")?;
            if line == "end" {
                break;
            }
            if let Some(body) = line.strip_prefix("editing ") {
                if slot != 0 || self.editing.is_some() {
                    return Err("unexpected editor".into());
                }
                self.editing = Some(Editing::parse(body)?);
                continue;
            }
            // Preserve every space in the last field of a text command.
            let words: Vec<_> = line.splitn(9, ' ').collect();
            let coords = words.get(1..5).ok_or("incomplete command")?;
            if words[0] == "dirty" && words.len() == 5 && slot == 0 && damage.len() < 128 {
                damage.push(rect(coords, vp)?);
                continue;
            }
            if words[0] == "clip" && words.len() == 5 && slot > 0 && clip.is_none() {
                clip = Some(rect(coords, vp)?);
                continue;
            }
            // Bound the command count by viewport capacity, never list length.
            // Allow 64 static nodes with border, fill and label, plus
            // the fixed header, scrollbar and two focus bands.
            if slot
                >= 64 * 3
                    + 8
                    + 12 * (vp
                        .pixels
                        .1
                        .div_ceil((tokens::CONTROL_HEIGHT + tokens::GAP) as u32)
                        as usize
                        + 1)
            {
                return Err("too many drawing commands".into());
            }
            let (b, coverage) = if let Some(clip) = clip {
                clipped_rect(coords, clip)?
            } else {
                let r = rect(coords, vp)?;
                let b = Bounds::new(r.x.into(), r.y.into(), r.w.into(), r.h.into());
                (b, b)
            };
            match words.as_slice() {
                ["field" | "invalid-field", ..] => {
                    self.fields.push(Field::record(
                        canvas,
                        slot,
                        b,
                        coverage,
                        &line,
                        self.editing.as_ref(),
                        &palette,
                    )?);
                }
                ["fill", _, _, _, _, ink, radius] => {
                    let radius = radius.parse::<u16>()?;
                    let ink = color(ink)?;
                    canvas.set_layer(Slot::Content(slot), coverage, |layer| {
                        layer.fill(b, radius.into(), ink)
                    })?;
                }
                [op, _, _, _, _, ink, size, weight, label] => {
                    let (op, clamp) = match op.split_once(':') {
                        Some((name, count)) if count.bytes().all(|c| c.is_ascii_digit()) => {
                            (name, Some(count.parse::<u8>()?))
                        }
                        _ => (*op, None),
                    };
                    let align = match op {
                        "text-start" => TextAlign::Left,
                        "text-end" => TextAlign::Right,
                        "text" => TextAlign::Center,
                        _ => return Err("invalid drawing command".into()),
                    };
                    let ink = color(ink)?;
                    let font = label_font(size, weight, label)?;
                    let run = if let Some(lines) = clamp {
                        context.layout_clamped(label, font, b.w, lines, align)?
                    } else {
                        context.layout(label, font)?
                    };
                    let (w, h) = run.size();
                    let x = match align {
                        _ if clamp.is_some() => b.x,
                        TextAlign::Left => b.x,
                        TextAlign::Right => b.x + b.w - w,
                        TextAlign::Center => b.x + (b.w - w) / 2.,
                    };
                    let origin = (x, b.y + (b.h - h) / 2.);
                    canvas.set_layer(Slot::Content(slot), coverage, |layer| {
                        layer.text(origin, &run, ink)
                    })?;
                }
                _ => return Err("invalid drawing command".into()),
            }
            slot += 1;
        }
        if slot == 0 || (self.initial && damage != [vp.full()]) {
            return Err("missing drawing or initial full damage".into());
        }
        if self.theme != theme && damage != [vp.full()] {
            return Err("theme change requires full damage".into());
        }
        self.theme = theme;
        canvas.replay(&damage)?;
        self.initial = false;
        Ok(Some((state, damage)))
    }
}
