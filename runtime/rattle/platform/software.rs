//! Render the private command stream from //runtime/rattle:software to one PPM.
//! No bundle loader, event handling, or UI state machine in this process.
pub mod frames;
use frames::{Frames, Result};
use rattle_native::desktop::drawing::Canvas;
use std::io::{self, Read, Write};

const LIMIT: u64 = 4 * 1024 * 1024;

fn render(input: &str, check: bool) -> Result<Canvas> {
    let mut stream = Frames::open(input.as_bytes())?;
    let mut frames = 0;
    while let Some((state, damage)) = stream.next_frame()? {
        if frames >= 65 {
            return Err("too many frames".into());
        }
        let canvas = &mut stream.canvas;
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
    Ok(stream.canvas)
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
