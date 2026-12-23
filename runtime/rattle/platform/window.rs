//! SDL owns the surface and mouse. A single Rattle child owns the mounted UI.
mod frames;
use frames::{Frames, Result};
use rattle_native::desktop::drawing::{Canvas, Pixels};
use sdl3::{
    event::{Event, WindowEvent},
    mouse::MouseButton,
    pixels::PixelFormat,
    rect::Rect,
    surface::Surface,
    sys::surface::SDL_SCALEMODE_LINEAR,
    video::WindowSurfaceRef,
};
use std::{
    io::{self, BufReader, Read, Write},
    process::{Child, Command, Stdio},
};

fn present(canvas: &mut Canvas, mut dest: WindowSurfaceRef<'_>, damage: &[Pixels]) -> Result<u32> {
    if damage.is_empty() {
        return Ok(0);
    }
    let (w, h) = canvas.viewport().pixels;
    let mut pixels = canvas.pixels()?;
    let pitch = pixels.stride.try_into()?;
    let src = Surface::from_data(pixels.bytes_mut(), w, h, pitch, PixelFormat::ARGB8888)?;
    if dest.size() != (w, h) {
        // Scale the entire image to keep interpolation consistent at patch edges.
        src.blit_scaled(None, &mut dest, None, SDL_SCALEMODE_LINEAR)?;
        dest.update_window()?;
        let (dw, dh) = dest.size();
        return Ok(dw * dh);
    }
    let rects: Vec<_> = damage
        .iter()
        .map(|r| Rect::new(r.x as i32, r.y as i32, r.w, r.h))
        .collect();
    for &r in &rects {
        src.blit(r, &mut dest, r)?;
    }
    dest.update_window_rects(&rects)?;
    Ok(damage.iter().map(|r| r.w * r.h).sum())
}

fn point(x: f32, y: f32, (w, h): (u32, u32), (vw, vh): (u32, u32)) -> Option<(u32, u32)> {
    if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) {
        return None;
    }
    Some((
        (f64::from(x) * f64::from(vw) / f64::from(w)) as u32,
        (f64::from(y) * f64::from(vh) / f64::from(h)) as u32,
    ))
}

fn show(child: &mut Child, bundle: &[u8]) -> Result<()> {
    let mut input = child.stdin.take().ok_or("missing producer input")?;
    input.write_all(bundle)?;
    let mut frames = Frames::open(BufReader::new(
        child.stdout.take().ok_or("missing producer output")?,
    ))?;
    let (state, damage) = frames.next()?.ok_or("missing initial frame")?;
    let vp = frames.canvas.viewport();
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = video
        .window("Rattle Native", vp.size.0, vp.size.1)
        .resizable()
        .position_centered()
        .build()?;
    let mut events = sdl.event_pump()?;
    let mut pressed = None;
    let copied = present(&mut frames.canvas, window.surface(&events)?, &damage)?;
    eprintln!("ready state {state} pixels {copied}");
    loop {
        match events.wait_event() {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            } => return Ok(()),
            Event::Window {
                win_event: WindowEvent::FocusLost | WindowEvent::MouseLeave,
                ..
            } => pressed = None,
            Event::Window {
                win_event:
                    WindowEvent::Exposed
                    | WindowEvent::Restored
                    | WindowEvent::Resized(..)
                    | WindowEvent::PixelSizeChanged(..),
                ..
            } => {
                pressed = None;
                present(&mut frames.canvas, window.surface(&events)?, &[vp.full()])?;
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                pressed = point(x, y, window.size(), vp.size);
            }
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                let (Some((px, py)), Some((x, y))) =
                    (pressed.take(), point(x, y, window.size(), vp.size))
                else {
                    continue;
                };
                writeln!(input, "{px},{py} {x},{y}")?;
                let (state, damage) = frames.next()?.ok_or("missing gesture frame")?;
                let copied = present(&mut frames.canvas, window.surface(&events)?, &damage)?;
                eprintln!("gesture state {state} pixels {copied}");
            }
            _ => {}
        }
    }
}

fn main() -> Result<()> {
    if cfg!(feature = "desktop") {
        return Err("disable default features to select software drawing".into());
    }
    let mut args = std::env::args_os().skip(1);
    let (Some(producer), None) = (args.next(), args.next()) else {
        return Err("usage: rattle-window PATH_TO_SOFTWARE < bundle.rshb".into());
    };
    let mut bundle = Vec::new();
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    io::stdin().take(MAX_BYTES + 1).read_to_end(&mut bundle)?;
    if bundle.len() as u64 > MAX_BYTES {
        return Err("oversized bundle".into());
    }
    let mut child = Command::new(producer)
        .arg("--live")
        .arg(bundle.len().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    // Closing the request pipe ends the Rattle loop, including on SDL errors.
    let result = show(&mut child, &bundle);
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(format!("Rattle exited with {status}").into());
    }
    Ok(())
}
