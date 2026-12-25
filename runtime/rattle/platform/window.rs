//! SDL owns the surface and input devices. A single Rattle child owns the mounted UI.
mod editing;
pub mod frames;
mod wake;
use frames::{Frames, Result};
use rattle_native::desktop::drawing::{Canvas, Pixels};
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::{Keycode as Key, Mod},
    mouse::{MouseButton, MouseWheelDirection},
    pixels::PixelFormat,
    rect::Rect,
    surface::Surface,
    sys::surface::SDL_SCALEMODE_LINEAR,
    video::WindowSurfaceRef,
};
use std::{
    io::{self, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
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

fn key_event(key: Key, mods: Mod, repeat: bool) -> Option<&'static str> {
    if mods.intersects(Mod::LALTMOD | Mod::RALTMOD | Mod::LGUIMOD | Mod::RGUIMOD) {
        return None;
    }
    // Focused fields dispatch to editing::key before reaching this branch.
    if mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
        return match key {
            Key::Z if !repeat && !mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
                Some("history undo")
            }
            Key::Z | Key::Y if !repeat => Some("history redo"),
            _ => None,
        };
    }
    match key {
        Key::F6 if !repeat && !mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
            Some("theme toggle")
        }
        Key::Tab if mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("backtab"),
        Key::Tab => Some("tab"),
        Key::Return | Key::KpEnter | Key::Space if !repeat => Some("activate"),
        Key::Left if mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("extend left"),
        Key::Right if mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("extend right"),
        Key::Up if mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("extend up"),
        Key::Down if mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) => Some("extend down"),
        Key::Left => Some("nav left"),
        Key::Right => Some("nav right"),
        Key::Up => Some("nav up"),
        Key::Down => Some("nav down"),
        Key::PageUp => Some("pageup"),
        Key::PageDown => Some("pagedown"),
        Key::Home => Some("home"),
        Key::End => Some("end"),
        Key::Escape => Some("clear"),
        _ => None,
    }
}

// Shift navigation can extend an outstanding page request. A pending
// frame never grants clipboard, editing or column-management shortcuts.
fn table_input(
    target: bool,
    pending: bool,
    key: Key,
    mods: Mod,
    repeat: bool,
) -> Option<&'static str> {
    let navigation = pending && !mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
    table_key(target || navigation, key, mods, repeat)
}

fn table_key(enabled: bool, key: Key, mods: Mod, repeat: bool) -> Option<&'static str> {
    if !enabled || mods.intersects(Mod::LALTMOD | Mod::RALTMOD | Mod::LGUIMOD | Mod::RGUIMOD) {
        return None;
    }
    let shift = mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
    if mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
        return match key {
            Key::C if !shift && !repeat => Some("copy"),
            Key::V if !shift && !repeat => Some("paste"),
            Key::A if !shift && !repeat => Some("select-all"),
            Key::F if !repeat && !shift => Some("filter-column"),
            Key::S if shift && !repeat => Some("add-sort"),
            Key::P if !shift && !repeat => Some("pin-column"),
            Key::Left if !shift => Some("column-left"),
            Key::Right if !shift => Some("column-right"),
            Key::H if !repeat && shift => Some("show-columns"),
            Key::H if !repeat => Some("hide-column"),
            _ => None,
        };
    }
    match key {
        Key::PageUp if shift => Some("extend pageup"),
        Key::PageDown if shift => Some("extend pagedown"),
        Key::Home if shift => Some("extend home"),
        Key::End if shift => Some("extend end"),
        _ => None,
    }
}

// SDL reports positive x to the right and positive y upward. Only a
// producer with horizontal overflow opts into Shift+wheel and the x axis.
fn wheel_axis(
    wide: bool,
    shift: bool,
    x: f32,
    y: f32,
    flipped: bool,
) -> Option<(&'static str, i32)> {
    let horizontal = wide && x.is_finite() && x.abs() > y.abs();
    let lines = if horizontal { x } else { -y };
    if !lines.is_finite() || lines == 0.0 {
        return None;
    }
    let op = if horizontal || (wide && shift) {
        "horizontal"
    } else {
        "wheel"
    };
    let delta = (lines.abs() * 48.).round().clamp(1., 4096.) * lines.signum();
    Some((op, if flipped { -delta } else { delta } as i32))
}

fn table_paste(text: &str) -> String {
    // Maximum 32 x 16 single-line fields, with tabs and CRLF.
    if text.len() > 32 * (16 * 513 + 1) {
        "paste-limit".into()
    } else {
        format!("paste {}\n{text}", text.len())
    }
}

fn show(child: &mut Child, bundle: &[u8], channel: wake::Channel) -> Result<()> {
    let mut input = child.stdin.take().ok_or("missing producer input")?;
    input.write_all(bundle)?;
    let mut frames = Frames::open(
        BufReader::new(child.stdout.take().ok_or("missing producer output")?),
        Some(&mut input),
    )?;
    let (state, damage) = frames
        .next_frame(Some(&mut input))?
        .ok_or("missing initial frame")?;
    let vp = frames.canvas.viewport();
    sdl3::hint::set("SDL_IME_IMPLEMENTED_UI", "composition");
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let window = video
        .window("Rattle Native", vp.size.0, vp.size.1)
        .resizable()
        .position_centered()
        .build()?;
    let mut events = sdl.event_pump()?;
    let relay = channel.start(&sdl);
    // An absolute watchdog covers dropped hints and a saturated SDL queue.
    let interval = Duration::from_millis(if relay.is_some() { 100 } else { 16 });
    if relay.is_some() {
        eprintln!("query notifications enabled");
    }
    let mut pressed = None;
    let mut queued = None;
    let text = video.text_input();
    let clipboard = video.clipboard();
    let mut focused = None;
    let copied = present(&mut frames.canvas, window.surface(&events)?, &damage)?;
    eprintln!("ready state {state} pixels {copied}");
    let mut poll_at = None;
    let mut logical = vp.size;
    loop {
        // SDL can negotiate a different initial size. Coalesce duplicate size
        // notifications and use logical coordinates for both layout and input.
        let size = window.size();
        if size != logical && size.0 != 0 && size.1 != 0 {
            pressed = None;
            logical = size;
            writeln!(input, "resize {} {}", size.0, size.1)?;
            frames
                .next_frame(Some(&mut input))?
                .ok_or("missing resize frame")?;
            let full = frames.canvas.viewport().full();
            present(&mut frames.canvas, window.surface(&events)?, &[full])?;
        }
        let vp = frames.canvas.viewport();
        let editor = frames.editing.as_ref();
        let next = editor.map(|e| e.key);
        if next != focused {
            if focused.is_some() {
                text.stop(&window);
            }
            if next.is_some() {
                text.start(&window);
            }
            focused = next;
        }
        if let Some(r) = frames.fields.iter().find_map(|f| f.caret) {
            let sx = f64::from(logical.0) / f64::from(vp.size.0);
            let sy = f64::from(logical.1) / f64::from(vp.size.1);
            text.set_rect(
                &window,
                Rect::new(
                    (r.x * sx).round() as i32,
                    (r.y * sy).round() as i32,
                    1,
                    (r.h * sy).ceil() as u32,
                ),
                0,
            );
        }
        // Collapse adjacent motion samples only. A button, key or window
        // event is a boundary and must be processed in its original order.
        // Poll only during a query. An absolute deadline also handles a
        // continuous stream of motion events without starving the result.
        let mut event = if frames.query_pending {
            let deadline = *poll_at.get_or_insert_with(|| Instant::now() + interval);
            let remaining = deadline.saturating_duration_since(Instant::now());
            let event = if remaining.is_zero() {
                None
            } else {
                queued
                    .take()
                    .or_else(|| events.wait_event_timeout(remaining.max(Duration::from_millis(1))))
            };
            let via = if event.is_some() { "notify" } else { "poll" };
            let Some(event) = event.filter(|e| !relay.as_ref().is_some_and(|r| r.matches(e)))
            else {
                writeln!(input, "poll")?;
                poll_at = Some(Instant::now() + interval);
                if !frames.waiting()? {
                    let (state, damage) = frames
                        .next_frame(Some(&mut input))?
                        .ok_or("missing query frame")?;
                    let copied = present(&mut frames.canvas, window.surface(&events)?, &damage)?;
                    eprintln!("query state {state} pixels {copied} via {via}");
                }
                continue;
            };
            event
        } else {
            poll_at = None;
            queued.take().unwrap_or_else(|| events.wait_event())
        };
        if matches!(event, Event::MouseMotion { .. }) {
            for _ in 0..63 {
                match events.poll_event() {
                    Some(next @ Event::MouseMotion { .. }) => event = next,
                    other => {
                        queued = other;
                        break;
                    }
                }
            }
        }
        let (kind, request) = match event {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            } => {
                if focused.is_some() {
                    text.stop(&window);
                }
                return Ok(());
            }
            Event::TextEditing { text, start, .. } if editor.is_some() => {
                ("composition", editing::preedit(&text, start))
            }
            Event::TextInput { text, .. } if editor.is_some() => (
                "commit",
                editing::commit(&text).unwrap_or_else(|| "edit cancel".into()),
            ),
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => ("blur", "blur".to_owned()),
            Event::Window {
                win_event: WindowEvent::MouseLeave,
                ..
            } => ("pointer", "leave".to_owned()),
            Event::MouseMotion { x, y, .. } => match point(x, y, logical, vp.size) {
                Some((x, y)) => ("motion", format!("move {x},{y}")),
                None => ("pointer", "leave".to_owned()),
            },
            Event::Window {
                win_event:
                    WindowEvent::Exposed
                    | WindowEvent::Restored
                    | WindowEvent::Resized(..)
                    | WindowEvent::PixelSizeChanged(..),
                ..
            } => {
                if window.size() == logical {
                    present(&mut frames.canvas, window.surface(&events)?, &[vp.full()])?;
                }
                continue;
            }
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat,
                ..
            } => {
                let request = match editor {
                    Some(e) if key != Key::F6 => editing::key(e, key, keymod, repeat, &clipboard),
                    None if frames.table
                        && matches!(key, Key::F | Key::R)
                        && !repeat
                        && keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD)
                        && keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)
                        && !keymod.intersects(
                            Mod::LALTMOD | Mod::RALTMOD | Mod::LGUIMOD | Mod::RGUIMOD,
                        ) =>
                    {
                        Some(
                            if key == Key::R {
                                "reset-layout"
                            } else {
                                "clear-filters"
                            }
                            .into(),
                        )
                    }
                    None => match table_input(
                        frames.paste_target,
                        frames.query_pending,
                        key,
                        keymod,
                        repeat,
                    ) {
                        Some("paste") => clipboard.clipboard_text().ok().map(|s| table_paste(&s)),
                        Some(other) => Some(other.to_owned()),
                        None => key_event(key, keymod, repeat).map(str::to_owned),
                    },
                    _ => key_event(key, keymod, repeat).map(str::to_owned),
                };
                match request {
                    Some(request) => ("key", request),
                    None if pressed.is_some() => ("pointer", "leave".to_owned()),
                    None => continue,
                }
            }
            Event::MouseWheel {
                x,
                y,
                direction,
                mouse_x,
                mouse_y,
                ..
            } => {
                let shift = sdl
                    .keyboard()
                    .mod_state()
                    .intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
                let Some((op, delta)) = wheel_axis(
                    frames.horizontal_table,
                    shift,
                    x,
                    y,
                    direction == MouseWheelDirection::Flipped,
                ) else {
                    continue;
                };
                // Only the producer knows which list is under the pointer.
                let Some((x, y)) = point(mouse_x, mouse_y, logical, vp.size) else {
                    continue;
                };
                ("wheel", format!("{op} {x},{y} {delta}"))
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                pressed = point(x, y, logical, vp.size);
                match pressed {
                    Some((x, y)) => ("press", format!("press {x},{y}")),
                    None => ("pointer", "leave".to_owned()),
                }
            }
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                let Some(down) = pressed.take() else {
                    continue;
                };
                if let Some((x, y)) = point(x, y, logical, vp.size) {
                    let mods = sdl.keyboard().mod_state();
                    let action = if frames.table && mods.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) {
                        "release-filter"
                    } else if frames.table && mods.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) {
                        "release-shift"
                    } else {
                        "release"
                    };
                    let request = editing::place(&frames.fields, editor, down, x, mods)
                        .unwrap_or_else(|| format!("{action} {x},{y}"));
                    ("gesture", request)
                } else {
                    ("pointer", "leave".to_owned())
                }
            }
            _ => continue,
        };
        if editor.is_some_and(|e| !e.pending.is_empty())
            && (request == "edit cancel" || request.starts_with("place "))
        {
            text.stop(&window);
            focused = None;
        }
        // A keyboard action can replace the button under a held pointer.
        if !matches!(kind, "motion" | "press") {
            pressed = None;
        }
        writeln!(input, "{request}")?;
        let selection = if kind == "key" && request == "copy" && frames.paste_target {
            frames.copy_reply()?
        } else {
            None
        };
        let (state, damage) = frames
            .next_frame(Some(&mut input))?
            .ok_or("missing event frame")?;
        let copied = present(&mut frames.canvas, window.surface(&events)?, &damage)?;
        if let Some(value) = selection {
            if let Err(error) = clipboard.set_clipboard_text(&value) {
                eprintln!("clipboard unavailable: {error}");
            }
        }
        if kind != "motion" || copied != 0 {
            eprintln!("{kind} state {state} pixels {copied}");
        }
    }
}

fn main() -> Result<()> {
    if cfg!(feature = "desktop") {
        return Err("disable default features to select software drawing".into());
    }
    let mut args = std::env::args_os().skip(1);
    let usage = "usage: rattle-window PATH_TO_SOFTWARE [--demo-rows=N] [--theme=light|dark] [--theme-pair] [--disabled=KEY] [--scroll-area=KEY] < input";
    let producer = args.next().ok_or(usage)?;
    let mut demo = None;
    let mut theme = None;
    let mut pair = None;
    let mut disabled = None;
    let mut scroll_area = None;
    for arg in args {
        let option = arg.to_str().ok_or(usage)?;
        if option.starts_with("--demo-rows=") && demo.is_none() {
            demo = Some(arg);
        } else if option == "--theme-pair" && pair.is_none() {
            pair = Some(arg);
        } else if option.starts_with("--disabled=") && disabled.is_none() {
            disabled = Some(arg);
        } else if option.starts_with("--scroll-area=") && scroll_area.is_none() {
            scroll_area = Some(arg);
        } else if theme.is_none()
            && option
                .strip_prefix("--theme=")
                .and_then(frames::tokens::Theme::parse)
                .is_some()
        {
            theme = Some(arg);
        } else {
            return Err(usage.into());
        }
    }
    let mut bundle = Vec::new();
    const MAX_BYTES: u64 = 4 * 1024 * 1024;
    io::stdin().take(MAX_BYTES + 1).read_to_end(&mut bundle)?;
    if bundle.len() as u64 > MAX_BYTES {
        return Err("oversized bundle".into());
    }
    let mut command = Command::new(producer);
    command
        .arg("--live")
        .arg(bundle.len().to_string())
        .arg("--metrics")
        .args(demo)
        .args(theme)
        .args(pair)
        .args(disabled)
        .args(&scroll_area)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let (mut child, channel) = wake::spawn(command)?;
    // Closing the request pipe ends the Rattle loop, including on SDL errors.
    let result = show(&mut child, &bundle, channel);
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(format!("Rattle exited with {status}").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_ignores_repeats_and_shortcuts() {
        for key in [Key::Return, Key::KpEnter, Key::Space] {
            assert_eq!(key_event(key, Mod::empty(), false), Some("activate"));
            assert_eq!(key_event(key, Mod::empty(), true), None);
            for modifier in [Mod::LCTRLMOD, Mod::RALTMOD, Mod::LGUIMOD] {
                assert_eq!(key_event(key, modifier, false), None);
            }
        }
        assert_eq!(key_event(Key::Tab, Mod::RSHIFTMOD, true), Some("backtab"));
    }

    #[test]
    fn arrows_allow_repeat_outside_text_fields() {
        for (key, request) in [
            (Key::Up, "nav up"),
            (Key::Down, "nav down"),
            (Key::Left, "nav left"),
            (Key::Right, "nav right"),
        ] {
            assert_eq!(key_event(key, Mod::empty(), true), Some(request));
            assert_eq!(
                key_event(key, Mod::RSHIFTMOD, true),
                Some(request.replace("nav", "extend").as_str())
            );
            assert_eq!(key_event(key, Mod::LCTRLMOD, false), None);
        }
    }

    #[test]
    fn horizontal_wheel_requires_a_wide_table() {
        assert_eq!(
            wheel_axis(false, true, 1., -0.5, false),
            Some(("wheel", 24))
        );
        assert_eq!(wheel_axis(false, false, 1., 0., false), None);
        assert_eq!(
            wheel_axis(true, false, 1., 0.1, false),
            Some(("horizontal", 48))
        );
        assert_eq!(
            wheel_axis(true, false, 1., 0., true),
            Some(("horizontal", -48))
        );
        assert_eq!(
            wheel_axis(true, true, 0., -1., false),
            Some(("horizontal", 48))
        );
        assert_eq!(
            wheel_axis(true, false, 0.1, 1., false),
            Some(("wheel", -48))
        );
        assert_eq!(wheel_axis(true, true, 0., f32::NAN, false), None);
        let input = b"viewport 2 2\nframe 0 #FFFFFF\ndirty 0 0 2 2\ntable scroll\nfill 0 0 2 2 #000000 0\nend\nframe 0 #FFFFFF\nfill 0 0 2 2 #000000 0\nend\n";
        let mut frames = Frames::open(input.as_slice(), None).unwrap();
        frames.next_frame(None).unwrap();
        assert!(frames.horizontal_table);
        frames.next_frame(None).unwrap();
        assert!(!frames.horizontal_table);
    }

    #[test]
    fn pending_table_keeps_shift_navigation_without_enabling_paste() {
        assert_eq!(
            table_input(false, true, Key::PageDown, Mod::LSHIFTMOD, true),
            Some("extend pagedown")
        );
        assert_eq!(
            table_input(false, true, Key::End, Mod::RSHIFTMOD, false),
            Some("extend end")
        );
        assert_eq!(table_input(false, true, Key::V, Mod::LCTRLMOD, false), None);
        assert_eq!(
            table_input(false, true, Key::H, Mod::RCTRLMOD | Mod::LSHIFTMOD, false),
            None
        );
    }

    #[test]
    fn pending_table_acknowledges_idle_polls_and_resets_on_completion() {
        let start = "viewport 2 2\nframe 0 #FFFFFF\ndirty 0 0 2 2\n";
        let end = "fill 0 0 2 2 #000000 0\nend\n";
        let input = format!(
            "{start}table fit\nquery-pending\n{end}waiting\nframe 0 #FFFFFF\ntable fit\npaste-target\n{end}"
        );
        let mut frames = Frames::open(input.as_bytes(), None).unwrap();
        frames.next_frame(None).unwrap();
        assert!(frames.query_pending && !frames.paste_target);
        assert!(frames.waiting().unwrap());
        assert!(!frames.waiting().unwrap());
        frames.next_frame(None).unwrap();
        assert!(!frames.query_pending && frames.paste_target);
        assert!(frames.waiting().is_err());
        for flags in [
            "query-pending",
            "table fit\nquery-pending\nquery-pending",
            "table fit\npaste-target\nquery-pending",
            "table fit\nquery-pending\npaste-target",
        ] {
            let invalid = format!("{start}{flags}\n{end}");
            let mut frames = Frames::open(invalid.as_bytes(), None).unwrap();
            assert!(frames.next_frame(None).is_err());
        }
    }

    #[test]
    fn clipboard_reply_is_bounded_and_separate_from_frames() {
        for (reply, expected) in [
            ("clipboard 0\n\n", None),
            ("clipboard 8\n書\nend\n\n", Some("書\nend\n")),
        ] {
            let input = format!("viewport 1 1\n{reply}frame 0\nend\n");
            let mut frames = Frames::open(input.as_bytes(), None).unwrap();
            assert!(frames.copy_reply().is_err());
            frames.paste_target = true;
            assert_eq!(frames.copy_reply().unwrap().as_deref(), expected);
        }
        for reply in [
            "clipboard 1048577\n",
            "clipboard 3\nx\n",
            "clipboard 1\nx!",
            "clipboard 1\n\0\n",
            "frame 1\n",
        ] {
            let input = format!("viewport 1 1\n{reply}");
            let mut frames = Frames::open(input.as_bytes(), None).unwrap();
            frames.paste_target = true;
            assert!(frames.copy_reply().is_err());
        }
    }

    #[test]
    fn clipboard_requires_a_focused_table_and_a_single_plain_shortcut() {
        let ctrl = Mod::LCTRLMOD;
        for (key, command) in [(Key::C, "copy"), (Key::V, "paste"), (Key::A, "select-all")] {
            assert_eq!(table_key(true, key, ctrl, false), Some(command));
            assert_eq!(table_key(false, key, ctrl, false), None);
            assert_eq!(table_key(true, key, ctrl, true), None);
            for mods in [ctrl | Mod::LALTMOD, ctrl | Mod::RSHIFTMOD, Mod::empty()] {
                assert_eq!(table_key(true, key, mods, false), None);
            }
        }
        for (key, command) in [
            (Key::PageUp, "extend pageup"),
            (Key::PageDown, "extend pagedown"),
            (Key::Home, "extend home"),
            (Key::End, "extend end"),
        ] {
            assert_eq!(table_key(true, key, Mod::LSHIFTMOD, true), Some(command));
            assert_eq!(table_key(false, key, Mod::LSHIFTMOD, false), None);
        }
        assert_eq!(table_key(true, Key::P, ctrl, false), Some("pin-column"));
        assert_eq!(table_key(true, Key::P, ctrl, true), None);
        assert_eq!(table_key(false, Key::P, ctrl, false), None);
        assert_eq!(
            table_key(true, Key::Right, ctrl, true),
            Some("column-right")
        );
        assert_eq!(table_key(true, Key::Left, ctrl, true), Some("column-left"));
        assert_eq!(table_key(true, Key::H, ctrl, false), Some("hide-column"));
        assert_eq!(
            table_key(true, Key::H, ctrl | Mod::LSHIFTMOD, false),
            Some("show-columns")
        );
        assert_eq!(table_key(false, Key::H, ctrl, false), None);
        assert_eq!(table_key(true, Key::H, ctrl, true), None);
        assert_eq!(table_paste("書\t7\r\nend"), "paste 10\n書\t7\r\nend");
        assert_eq!(
            table_paste(&"x".repeat(32 * (16 * 513 + 1) + 1)),
            "paste-limit"
        );
    }

    #[test]
    fn history_shortcuts_ignore_key_repeat_and_other_modifiers() {
        let ctrl = Mod::RCTRLMOD;
        assert_eq!(key_event(Key::Z, ctrl, false), Some("history undo"));
        assert_eq!(key_event(Key::Y, ctrl, false), Some("history redo"));
        assert_eq!(
            key_event(Key::Z, ctrl | Mod::LSHIFTMOD, false),
            Some("history redo")
        );
        for key in [Key::Z, Key::Y] {
            assert_eq!(key_event(key, ctrl, true), None);
            assert_eq!(key_event(key, ctrl | Mod::LALTMOD, false), None);
            assert_eq!(key_event(key, Mod::empty(), false), None);
        }
    }

    #[test]
    fn only_plain_f6_switches_the_palette_once() {
        assert_eq!(
            key_event(Key::F6, Mod::empty(), false),
            Some("theme toggle")
        );
        assert_eq!(key_event(Key::F6, Mod::empty(), true), None);
        for modifier in [Mod::LSHIFTMOD, Mod::RCTRLMOD, Mod::LALTMOD, Mod::LGUIMOD] {
            assert_eq!(key_event(Key::F6, modifier, false), None);
        }
    }

    #[test]
    fn scaled_fallback_preserves_half_open_pointer_bounds() {
        let map = |x, y| point(x, y, (240, 210), (320, 420));
        assert_eq!(map(120., 105.), Some((160, 210)));
        assert_eq!(map(239.9, 209.9), Some((319, 419)));
        assert_eq!(map(240., 105.), None);
        assert_eq!(map(0., 210.), None);
        assert_eq!(map(-1., 0.), None);
    }
}
