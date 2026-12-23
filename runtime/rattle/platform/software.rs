//! Render the private command stream from //runtime/rattle:software to one PPM.
//! No bundle loader, event handling, or UI state machine in this process.
use rattle_native::desktop::drawing::{Bounds, Canvas, Font, Pixels, Slot, Viewport};
use std::io::{self, Read, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LIMIT: u64 = 4 * 1024 * 1024;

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

fn render(input: &str, check: bool) -> Result<Canvas> {
    let mut lines = input.lines();
    let header = lines.next().ok_or("missing viewport")?;
    let Some((w, h)) = header
        .strip_prefix("viewport ")
        .and_then(|s| s.split_once(' '))
    else {
        return Err("expected viewport".into());
    };
    let size = (w.parse::<u32>()?, h.parse::<u32>()?);
    if size.0 > 1024 || size.1 > 768 {
        return Err("oversized viewport".into());
    }
    let vp = Viewport { size, pixels: size };
    let mut canvas = Canvas::new(vp)?;
    let context = canvas.text_context();
    let mut frames = 0;
    while let Some(header) = lines.next() {
        let Some((state, bg)) = header
            .strip_prefix("frame ")
            .and_then(|s| s.split_once(' '))
        else {
            return Err("expected frame".into());
        };
        let state: u8 = state.parse()?;
        if frames >= 65 {
            return Err("too many frames".into());
        }
        canvas.set_background(color(bg)?);
        canvas.clear_content();
        let mut damage = Vec::new();
        let mut slot = 0;
        loop {
            let line = lines.next().ok_or("incomplete frame")?;
            if line == "end" {
                break;
            }
            if line.len() > 640 {
                return Err("oversized command".into());
            }
            // Preserve every space in the last field of a text command.
            let words: Vec<_> = line.splitn(9, ' ').collect();
            let r = rect(words.get(1..5).ok_or("incomplete command")?, vp)?;
            if words[0] == "dirty" && words.len() == 5 && slot == 0 && damage.len() < 128 {
                damage.push(r);
                continue;
            }
            if slot >= 130 {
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
        if slot == 0 || (frames == 0 && damage != [vp.full()]) {
            return Err("missing drawing or initial full damage".into());
        }
        canvas.replay(&damage)?;
        if check {
            let partial = canvas.pixels()?.bytes().to_vec();
            canvas.replay_full()?;
            if canvas.pixels()?.bytes() != partial {
                return Err(format!("incomplete damage at frame {frames}").into());
            }
            eprintln!("frame {frames} state {state} damage {}", damage.len());
        }
        frames += 1;
    }
    if frames == 0 {
        return Err("no frames".into());
    }
    Ok(canvas)
}

fn main() -> Result<()> {
    if cfg!(feature = "desktop") {
        return Err("disable default features to select software drawing".into());
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !args.is_empty() && args != ["--check"] {
        return Err("usage: rattle-frame [--check]".into());
    }
    let mut input = String::new();
    io::stdin().take(LIMIT + 1).read_to_string(&mut input)?;
    if input.len() as u64 > LIMIT {
        return Err("oversized drawing stream".into());
    }
    let mut canvas = render(&input, !args.is_empty())?;
    let (w, h) = canvas.viewport().pixels;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(out, "P6\n{w} {h}\n255")?;
    for &pixel in canvas.pixels()?.bytes().as_chunks::<4>().0 {
        out.write_all(&u32::from_ne_bytes(pixel).to_be_bytes()[1..])?;
    }
    Ok(out.flush()?)
}
