//! One bounded command reader shared by the offline and live presenters.
pub mod field;
#[path = "../src/tokens.rt"]
pub mod tokens;
use field::{Editing, Field};
use rattle_native::desktop::drawing::{
    Bounds, Canvas, Font, Pixels, Slot, TextAlign, TextContext, TextRun, Viewport,
};
use std::io::{BufRead, Read, Write};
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

fn paragraph(
    context: &TextContext,
    label: &str,
    font: Font<'_>,
    width: f64,
    limit: &str,
    align: TextAlign,
) -> Result<TextRun> {
    if limit == "wrap" {
        Ok(context.layout_wrapped(label, font, width, align)?)
    } else if limit.bytes().all(|c| c.is_ascii_digit()) {
        Ok(context.layout_clamped(label, font, width, limit.parse()?, align)?)
    } else {
        Err("invalid line limit".into())
    }
}

// A single batch can cover every mounted slot. Return logical pixel heights
// only after the entire request has been validated and shaped.
pub fn heights(header: &str, reader: &mut impl BufRead) -> Result<String> {
    let count = header
        .strip_prefix("measure ")
        .ok_or("missing measure header")?
        .parse::<usize>()?;
    if !(1..=64).contains(&count) {
        return Err("invalid measure count".into());
    }
    let context = Canvas::new(Viewport {
        size: (1, 1),
        pixels: (1, 1),
    })?
    .text_context();
    let mut reply = String::from("heights");
    for _ in 0..count {
        let row = line(reader)?.ok_or("missing measure row")?;
        let fields: Vec<_> = row.splitn(5, ' ').collect();
        let [width, limit, size, weight, label] = fields.as_slice() else {
            return Err("invalid measure row".into());
        };
        let font = label_font(size, weight, label)?;
        let run = paragraph(
            &context,
            label,
            font,
            width.parse::<u16>()?.into(),
            limit,
            TextAlign::Left,
        )?;
        reply.push_str(&format!(" {}", run.size().1.ceil() as u32));
    }
    Ok(reply)
}

fn header(reader: &mut impl BufRead, reply: Option<&mut dyn Write>) -> Result<Option<String>> {
    let Some(first) = line(reader)? else {
        return Ok(None);
    };
    if !first.starts_with("measure ") {
        return Ok(Some(first));
    }
    let output = reply.ok_or("measurement requires a live host")?;
    writeln!(output, "{}", heights(&first, reader)?)?;
    output.flush()?;
    Ok(Some(
        line(reader)?.ok_or("missing frame after measurement")?,
    ))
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
    pub paste_target: bool,
    pub horizontal_table: bool,
    pub table: bool,
    pub query_pending: bool,
    pub fields: Vec<Field>,
    initial: bool,
    theme: Theme,
}

impl<R: BufRead> Frames<R> {
    pub fn open(mut reader: R, reply: Option<&mut dyn Write>) -> Result<Self> {
        let header = header(&mut reader, reply)?.ok_or("missing viewport")?;
        let vp = viewport(&header)?;
        Ok(Self {
            reader,
            canvas: Canvas::new(vp)?,
            initial: true,
            theme: Theme::Light,
            editing: None,
            paste_target: false,
            horizontal_table: false,
            table: false,
            query_pending: false,
            fields: Vec::new(),
        })
    }

    // A pending table may answer a poll without resending the old frame.
    // Leave the frame header untouched when the result is ready.
    pub fn waiting(&mut self) -> Result<bool> {
        if !self.query_pending {
            return Err("no pending query".into());
        }
        if self.reader.fill_buf()?.first() != Some(&b'w') {
            return Ok(false);
        }
        if line(&mut self.reader)?.as_deref() != Some("waiting") {
            return Err("invalid poll response".into());
        }
        Ok(true)
    }

    // Called only in response to a focused table's Ctrl+C. A normal frame
    // cannot request a clipboard write, even if its producer is malformed.
    pub fn copy_reply(&mut self) -> Result<Option<String>> {
        if !self.paste_target {
            return Err("unexpected clipboard reply".into());
        }
        let size = line(&mut self.reader)?
            .and_then(|s| s.strip_prefix("clipboard ")?.parse::<usize>().ok())
            .filter(|n| *n <= 1_048_576)
            .ok_or("invalid clipboard size")?;
        let mut bytes = vec![0; size + 1];
        self.reader.read_exact(&mut bytes)?;
        if bytes.pop() != Some(b'\n') || bytes.contains(&0) {
            return Err("invalid clipboard payload".into());
        }
        Ok(if size == 0 {
            None
        } else {
            Some(String::from_utf8(bytes)?)
        })
    }

    pub fn next_frame(
        &mut self,
        reply: Option<&mut dyn Write>,
    ) -> Result<Option<(u8, Vec<Pixels>)>> {
        let Some(mut header) = header(&mut self.reader, reply)? else {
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
        let mut clips: Vec<Pixels> = Vec::new();
        // Bound drawing work by the visible rows in each independent area.
        let row_budget = |h: u32| 12 * (h.div_ceil(tokens::CONTROL_HEIGHT as u32) as usize + 1);
        let mut limit = 64 * 3 + 8 + row_budget(vp.pixels.1);
        self.editing = None;
        // The same cell value can appear hundreds of times in a pasted
        // rectangle. Shape identical single-line labels once per frame,
        // including font fallback. Wrapped text also depends on geometry.
        let mut labels = std::collections::HashMap::new();
        self.paste_target = false;
        self.table = false;
        self.query_pending = false;
        self.horizontal_table = false;
        self.fields.clear();
        loop {
            let line = line(&mut self.reader)?.ok_or("incomplete frame")?;
            if line == "end" {
                break;
            }
            if matches!(line.as_str(), "table scroll" | "table fit") {
                if slot != 0 || self.table || self.paste_target || self.editing.is_some() {
                    return Err("unexpected table layout".into());
                }
                self.table = true;
                self.horizontal_table = line == "table scroll";
                // At most 32 rows of 16 labels plus backgrounds, 16 headers
                // with controls and 32 commands for the toolbar and rails.
                limit = limit.max(32 * 17 + 16 * 6 + 32);
                continue;
            }
            if line == "query-pending" {
                if slot != 0
                    || !self.table
                    || self.query_pending
                    || self.paste_target
                    || self.editing.is_some()
                {
                    return Err("unexpected pending query".into());
                }
                self.query_pending = true;
                continue;
            }
            if line == "paste-target" {
                if slot != 0 || self.paste_target || self.query_pending || self.editing.is_some() {
                    return Err("unexpected paste target".into());
                }
                self.paste_target = true;
                // At most one selection fill for each visible table row.
                limit += 32;
                continue;
            }
            if let Some(body) = line.strip_prefix("editing ") {
                if slot != 0 || self.editing.is_some() || self.paste_target {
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
            if words[0] == "clip" && words.len() == 5 && slot > 0 {
                // A new group replaces the previous clip. The producer emits
                // disjoint list viewports after all static content.
                let next = rect(coords, vp)?;
                if clips.len() >= 64
                    || clips.iter().any(|r| {
                        r.x < next.x + next.w
                            && next.x < r.x + r.w
                            && r.y < next.y + next.h
                            && next.y < r.y + r.h
                    })
                {
                    return Err("invalid drawing command: overlapping or excess clips".into());
                }
                if !clips.is_empty() {
                    limit += row_budget(next.h);
                }
                clips.push(next);
                continue;
            }
            if slot >= limit {
                return Err("too many drawing commands".into());
            }
            let (b, coverage) = if let Some(&clip) = clips.last() {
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
                        Some((name, limit)) => (name, Some(limit)),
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
                        paragraph(&context, label, font, b.w, lines, align)?
                    } else if clips.is_empty() {
                        context.layout(label, font)?
                    } else {
                        // label_font fixes the family and accepts integer sizes.
                        let key = (font.size as u8, font.bold, (*label).to_owned());
                        if let Some(run) = labels.get(&key) {
                            TextRun::clone(run)
                        } else {
                            let run = context.layout(label, font)?;
                            if labels.len() < 64 {
                                labels.insert(key, run.clone());
                            }
                            run
                        }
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
