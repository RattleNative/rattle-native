//! One bounded command reader shared by the offline and live presenters.
use rattle_native::desktop::drawing::{Bounds, Canvas, Font, Pixels, Slot, Viewport};
use std::io::{BufRead, Read};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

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

fn line(reader: &mut impl BufRead) -> Result<Option<String>> {
    let mut text = String::new();
    if reader.take(642).read_line(&mut text)? == 0 {
        return Ok(None);
    }
    if !text.ends_with('\n') || text.len() > 641 {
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
    initial: bool,
}

impl<R: BufRead> Frames<R> {
    pub fn open(mut reader: R) -> Result<Self> {
        let header = line(&mut reader)?.ok_or("missing viewport")?;
        let vp = viewport(&header)?;
        Ok(Self {
            reader,
            canvas: Canvas::new(vp)?,
            initial: true,
        })
    }

    pub fn next(&mut self) -> Result<Option<(u8, Vec<Pixels>)>> {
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
        canvas.set_background(color(bg)?);
        canvas.clear_content();
        let mut damage = Vec::new();
        let mut slot = 0;
        loop {
            let line = line(&mut self.reader)?.ok_or("incomplete frame")?;
            if line == "end" {
                break;
            }
            // Preserve every space in the last field of a text command.
            let words: Vec<_> = line.splitn(9, ' ').collect();
            let r = rect(words.get(1..5).ok_or("incomplete command")?, vp)?;
            if words[0] == "dirty" && words.len() == 5 && slot == 0 && damage.len() < 128 {
                damage.push(r);
                continue;
            }
            // Two commands per mounted node, title and marker, two focus bands.
            if slot >= 2 * 64 + 4 {
                return Err("too many drawing commands".into());
            }
            let b = Bounds::new(r.x.into(), r.y.into(), r.w.into(), r.h.into());
            match words.as_slice() {
                ["fill", _, _, _, _, ink, radius] => {
                    let radius = radius.parse::<u16>()?;
                    let ink = color(ink)?;
                    canvas.set_layer(Slot::Content(slot), b, |layer| {
                        layer.fill(b, radius.into(), ink)
                    })?;
                }
                ["text", _, _, _, _, ink, size, weight, label] => {
                    let ink = color(ink)?;
                    let size = size.parse::<u8>()?;
                    if !(8..=160).contains(&size)
                        || label.len() > 512
                        || label.chars().any(char::is_control)
                    {
                        return Err("invalid label".into());
                    }
                    let mut font = Font::new("Sans", size.into());
                    font.bold = match *weight {
                        "bold" => true,
                        "normal" => false,
                        _ => return Err("invalid font weight".into()),
                    };
                    let run = context.layout(label, font)?;
                    let (w, h) = run.size();
                    let origin = (b.x + (b.w - w) / 2., b.y + (b.h - h) / 2.);
                    canvas.set_layer(Slot::Content(slot), b, |layer| {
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
        canvas.replay(&damage)?;
        self.initial = false;
        Ok(Some((state, damage)))
    }
}
