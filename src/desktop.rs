//! Native host. SDL supplies the window, event queue, IME and clipboard.
//! Rattle Native owns application state and dispatches actions.
mod cairo_backend;
#[cfg(feature = "sqlite")]
mod cell;
mod dialog;
mod display;
pub mod drawing;
mod edit;
mod floating;
mod layout;
#[cfg(feature = "gpu")]
pub mod measure;
mod paint;
mod plot;
mod popup_paint;
mod render;
mod search;
mod table;
#[cfg(feature = "gpu")]
mod vello_backend;
#[cfg(feature = "sqlite")]
mod writes;

use super::dev;
use crate::{ListAction, Runtime};
use cairo_backend::CairoBackend;
use display::{Pixels, Viewport};
use edit::Edit;
use paint::Hit;
use sdl3::{
    event::{Event, WindowEvent},
    keyboard::{Keycode as Key, Mod},
    mouse::{Cursor, MouseButton, MouseWheelDirection, SystemCursor},
};
use std::{collections::HashMap, sync::mpsc};

#[derive(Clone, Debug, Eq, PartialEq)]
enum Target {
    Button(String),
    Header(String, String),
    TableRow(String, u64),
    Input(String, String),
    Task(String, u64, ListAction),
    Command(String, u64, String),
}

struct View {
    ui: Runtime,
    renderer: Option<render::Renderer>,
    backend: Option<CairoBackend>,
    error: Option<String>,
    build_error: Option<String>,
    save_failed: bool,
    hits: Vec<Hit>,
    floating: floating::Floating,
    dialog: Option<dialog::Dialog>,
    focus: Option<Target>,
    keyboard_focus: bool,
    pressed: Option<Target>,
    mouse: (f64, f64),
    scroll: f64,
    max_scroll: f64,
    edit: Edit,
    #[cfg(feature = "sqlite")]
    cell: Option<cell::Cell>,
    #[cfg(feature = "sqlite")]
    writes: Option<writes::Queue>,
    inactive: HashMap<String, (String, Edit)>,
    ime: Option<(i32, i32, u32)>,
}

impl View {
    fn new(ui: Runtime) -> Self {
        Self {
            ui,
            renderer: None,
            backend: None,
            error: None,
            build_error: None,
            save_failed: false,
            hits: vec![],
            floating: floating::Floating::default(),
            dialog: None,
            focus: None,
            keyboard_focus: false,
            pressed: None,
            mouse: (-1., -1.),
            scroll: 0.,
            max_scroll: 0.,
            edit: Edit::default(),
            #[cfg(feature = "sqlite")]
            cell: None,
            #[cfg(feature = "sqlite")]
            writes: None,
            inactive: HashMap::new(),
            ime: None,
        }
    }

    fn record_frame(&mut self, vp: Viewport) -> Result<(), pangocairo::cairo::Error> {
        let mut renderer = match self.renderer.take() {
            Some(r) if r.display.viewport.scale() == vp.scale() => r,
            _ => render::Renderer::new(vp, layout::text_context(vp)?),
        };
        renderer.record(self, vp);
        self.renderer = Some(renderer);
        Ok(())
    }

    fn draw(
        &mut self,
        size: (u32, u32),
        pixels: (u32, u32),
    ) -> Result<(), pangocairo::cairo::Error> {
        if self
            .renderer
            .as_ref()
            .is_none_or(|r| r.display.viewport.pixels != pixels)
        {
            self.backend = Some(CairoBackend::new(pixels)?);
        }
        self.record_frame(Viewport { size, pixels })?;
        let renderer = self.renderer.as_ref().unwrap();
        renderer
            .display
            .replay(self.backend.as_mut().unwrap(), &renderer.damage)
    }

    #[cfg(feature = "sqlite")]
    fn repair_search(&mut self) {
        match self.ui.start_search_rebuild() {
            Ok(true) => eprintln!("rattle-native: rebuilding search indexes in the background"),
            Ok(false) => {}
            Err(err) => eprintln!("rattle-native: {err}"),
        }
    }

    fn reload(&mut self, update: dev::Update) {
        match update
            .bundle
            .and_then(|b| self.ui.reload(&b).map_err(String::from))
        {
            Ok(()) => {
                self.pressed = None;
                self.floating = floating::Floating::default();
                #[cfg(feature = "sqlite")]
                {
                    self.cell = None;
                }
                self.error = None;
                self.build_error = None;
                #[cfg(feature = "sqlite")]
                self.repair_search();
                self.ui.print_effects();
                eprintln!(
                    "rattle-native dev: loaded {} (compile {} ms)",
                    self.ui.title(),
                    update.elapsed.as_millis()
                );
            }
            Err(error) => {
                eprintln!("rattle-native dev: {error}");
                self.build_error = Some(
                    error
                        .lines()
                        .take(3)
                        .collect::<Vec<_>>()
                        .join("\n")
                        .chars()
                        .take(480)
                        .collect(),
                );
            }
        }
    }

    fn focused(&self) -> Option<&Hit> {
        self.hits
            .iter()
            .find(|h| Some(&h.target) == self.focus.as_ref())
    }

    fn focus(&mut self, target: Option<Target>) {
        if self.focus != target {
            if let Some(Target::Input(key, signal)) = self.focus.take() {
                self.edit.preedit.clear();
                self.inactive
                    .insert(key, (signal, std::mem::take(&mut self.edit)));
            }
            self.focus = target;
            if let Some(Target::Input(key, signal)) = &self.focus {
                let value = self.ui.input_text(signal).unwrap_or("");
                self.edit = self
                    .inactive
                    .remove(key)
                    .filter(|(name, edit)| name == signal && edit.text == value)
                    .map(|(_, edit)| edit)
                    .unwrap_or_else(|| Edit::new(value));
            }
        }
    }

    fn activate(&mut self) {
        let Some(hit) = self.focused() else { return };
        let slot = hit.slot;
        let target = hit.target.clone();
        if matches!(self.ui.overlay(slot), Some(crate::Overlay::Tooltip { .. })) {
            self.floating.suppress_tip = true;
        }
        self.error = match target {
            Target::Button(_) => self.ui.click(slot),
            Target::Header(_, field) => self.ui.sort_table(slot, &field),
            Target::TableRow(_, id) => self.ui.select_table_row(slot, id),
            Target::Task(_, id, op) => self.ui.list_action(slot, id, op),
            Target::Command(_, id, name) => self.ui.request_row(slot, id, &name),
            Target::Input(..) => self.ui.submit_where(slot, |button| {
                self.hits.iter().any(|hit| hit.slot == button)
            }),
        }
        .err()
        .map(str::to_owned);
        self.ui.print_effects();
    }

    fn edit(&mut self, change: impl FnOnce(&mut Edit)) {
        let Some(hit) = self.focused() else { return };
        let Target::Input(_, signal) = &hit.target else {
            return;
        };
        let slot = hit.slot;
        let signal = signal.clone();
        change(&mut self.edit);
        if self.ui.input_text(&signal) != Some(&self.edit.text) {
            #[cfg(feature = "sqlite")]
            let result = self.ui.edit_deferred(slot, &self.edit.text);
            #[cfg(not(feature = "sqlite"))]
            let result = self.ui.edit(slot, &self.edit.text);
            self.error = result.err().map(str::to_owned);
            self.ui.print_effects();
        }
    }

    fn sync(&mut self) {
        if let Some(Target::Input(_, signal)) = &self.focus {
            let value = self.ui.input_text(signal).unwrap_or("");
            if value != self.edit.text {
                self.edit = Edit::new(value);
            }
        }
    }

    fn navigate(&mut self, back: bool, height: f64) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match self
            .hits
            .iter()
            .position(|h| Some(&h.target) == self.focus.as_ref())
        {
            Some(i) if back => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
            None if back => n - 1,
            None => 0,
        };
        let hit = &self.hits[self.table_tab_stop(i, back)];
        let b = hit.bounds;
        if let Some(dialog) = &mut self.dialog {
            let clip = dialog.bounds;
            dialog.scroll +=
                (b.y + b.h + 6. - clip.y - clip.h).max(0.) + (b.y - clip.y - 6.).min(0.);
        } else {
            self.scroll += (b.y + b.h + 12. - height).max(0.) + (b.y - 12.).min(0.);
        }
        self.keyboard_focus = true;
        self.floating.suppress_tip = false;
        self.floating.pointer_tip = false;
        self.focus(Some(hit.target.clone()));
    }

    fn event(
        &mut self,
        event: Event,
        clipboard: &sdl3::clipboard::ClipboardUtil,
        height: f64,
    ) -> bool {
        if let Some(popup) = self.ui.popup() {
            return self.popup_event(popup, event, height, clipboard);
        }
        #[cfg(feature = "sqlite")]
        if self.cell.is_some() && self.cell_event(&event, clipboard) {
            return true;
        }
        match event {
            Event::Window {
                win_event: WindowEvent::MouseLeave,
                ..
            } => self.mouse = (-1., -1.),
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => {
                self.pressed = None;
                self.floating.suppress_tip = true;
                self.edit.preedit.clear();
            }
            Event::Window { .. } => {}
            Event::MouseMotion { x, y, .. } => {
                let old = self.hit().map(|h| h.target.clone());
                let had_keyboard = self.keyboard_focus && !self.floating.pointer_tip;
                self.floating.pointer_tip = true;
                self.mouse = (x.into(), y.into());
                if let Some(Target::Input(..)) = &self.pressed
                    && let Some(hit) = self.focused()
                {
                    self.edit.select(hit.index(x.into()), true);
                } else if old.as_ref() == self.hit().map(|h| &h.target) {
                    return had_keyboard;
                } else {
                    self.floating.suppress_tip = false;
                }
            }
            Event::MouseWheel { y, direction, .. } => {
                if y != 0.
                    && let Some(hit) = self.hit()
                    && matches!(hit.target, Target::Header(..) | Target::TableRow(..))
                {
                    let down = (y < 0.) != (direction == MouseWheelDirection::Flipped);
                    let step = (y.abs().round() as isize).max(1);
                    match self
                        .ui
                        .scroll_table(hit.slot, if down { step } else { -step })
                    {
                        Ok(false) => {}
                        result => {
                            self.error = result.err().map(str::to_owned);
                            self.pressed = None;
                            return true;
                        }
                    }
                }
                let scroll = self
                    .dialog
                    .as_mut()
                    .map_or(&mut self.scroll, |d| &mut d.scroll);
                *scroll += y as f64
                    * if direction == MouseWheelDirection::Flipped {
                        42.
                    } else {
                        -42.
                    };
            }
            Event::MouseButtonDown {
                mouse_btn: MouseButton::Left,
                x,
                y,
                clicks,
                ..
            } => {
                self.mouse = (x.into(), y.into());
                self.keyboard_focus = false;
                if self
                    .dialog
                    .as_ref()
                    .is_some_and(|d| !d.bounds.contains(self.mouse))
                {
                    self.dismiss_dialog();
                    return true;
                }
                self.pressed = self.hit().map(|h| h.target.clone());
                self.focus(self.pressed.clone());
                #[cfg(feature = "sqlite")]
                if clicks >= 2 && self.start_cell(Some(x.into())) {
                    return true;
                }
                if let Some(hit) = self.focused()
                    && matches!(hit.target, Target::Input(..))
                {
                    if clicks >= 2 {
                        self.edit.anchor = 0;
                        self.edit.cursor = self.edit.text.len();
                    } else {
                        self.edit.select(hit.index(x.into()), false);
                    }
                }
            }
            Event::MouseButtonUp {
                mouse_btn: MouseButton::Left,
                x,
                y,
                ..
            } => {
                self.mouse = (x.into(), y.into());
                if let Some(t) = self.pressed.take()
                    && !matches!(t, Target::Input(..))
                    && self.hit().is_some_and(|h| h.target == t)
                    && self.focus.as_ref() == Some(&t)
                {
                    self.activate();
                }
            }
            Event::TextEditing { text, .. } => self.edit.preedit = text,
            Event::TextInput { text, .. } => self.edit(|e| e.replace(&text)),
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat,
                ..
            } => {
                let shift = keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
                let ctrl = keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
                match key {
                    Key::K if ctrl && !repeat && self.edit.preedit.is_empty() => {
                        self.open_command()
                    }
                    #[cfg(feature = "sqlite")]
                    Key::V
                        if ctrl && !repeat && matches!(self.focus, Some(Target::TableRow(..))) =>
                    {
                        if let Ok(text) = clipboard.clipboard_text() {
                            self.paste_rows(&text);
                        }
                    }
                    #[cfg(feature = "sqlite")]
                    Key::Z | Key::Y
                        if ctrl && !repeat && !matches!(self.focus, Some(Target::Input(..))) =>
                    {
                        if let Some(queue) = &mut self.writes {
                            queue.pending.push_back(if shift || key == Key::Y {
                                writes::Write::Redo
                            } else {
                                writes::Write::Undo
                            });
                            return true;
                        }
                        let result = if shift || key == Key::Y {
                            self.ui.redo_table_edit()
                        } else {
                            self.ui.undo_table_edit()
                        };
                        if result != Ok(false) {
                            self.error = result.err().map(str::to_owned);
                            self.ui.print_effects();
                        }
                    }
                    #[cfg(feature = "sqlite")]
                    Key::F2 if !repeat => {
                        self.start_cell(None);
                    }
                    Key::Tab => self.navigate(shift, height),
                    _ if self.table_key(key, height) => {}
                    Key::Escape if self.dialog.is_some() => {
                        if self.edit.preedit.is_empty() && !repeat {
                            self.dismiss_dialog();
                        } else {
                            self.edit.preedit.clear();
                        }
                    }
                    Key::Escape if self.layer_state(height).is_some() => {
                        self.floating.suppress_tip = true
                    }
                    Key::Escape => self.focus(None),
                    Key::Up | Key::Down
                        if !repeat
                            && self.focused().is_some_and(|hit| {
                                matches!(
                                    self.ui.overlay(hit.slot),
                                    Some(
                                        crate::Overlay::Select { .. }
                                            | crate::Overlay::Menu { .. }
                                            | crate::Overlay::Picker(_)
                                    )
                                )
                            }) =>
                    {
                        self.activate();
                        if key == Key::Up
                            && let Some(p) = self.ui.popup()
                            && p.count > 0
                            && (p.modal
                                || matches!(
                                    self.ui.overlay(p.slot),
                                    Some(crate::Overlay::Menu { .. })
                                ))
                        {
                            self.ui.focus_popup(p.count - 1).unwrap();
                        }
                    }
                    Key::Return | Key::KpEnter if !repeat && self.edit.preedit.is_empty() => {
                        self.activate()
                    }
                    Key::Space if !repeat && !matches!(self.focus, Some(Target::Input(..))) => {
                        self.activate()
                    }
                    _ => self.edit(|e| e.key(key, shift, ctrl, clipboard)),
                }
            }
            _ => return false,
        }
        true
    }
}

struct Background(mpsc::Sender<()>, Option<std::thread::JoinHandle<()>>);
impl Drop for Background {
    fn drop(&mut self) {
        let _ = self.0.send(());
        if let Some(handle) = self.1.take() {
            let _ = handle.join();
        }
    }
}

fn watch(
    mut watcher: dev::Watcher,
    events: &sdl3::EventSubsystem,
) -> Result<Background, sdl3::Error> {
    eprintln!("rattle-native dev: watching {}", watcher.source().display());
    events.register_custom_event::<dev::Update>()?;
    let sender = events.event_sender();
    let (stop, rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        loop {
            if let Some(update) = watcher.poll()
                && sender.push_custom_event(update).is_err()
            {
                break;
            }
            if rx.recv_timeout(dev::INTERVAL).is_ok() {
                break;
            }
        }
    });
    Ok(Background(stop, Some(handle)))
}

// SDL only sees the final pixels. An expose needs the whole backing
// store copied again, even when no commands needed to be replayed.
fn present(
    cpu: &mut CairoBackend,
    dest: &mut sdl3::video::WindowSurfaceRef<'_>,
    damage: &[Pixels],
) -> Result<(), Box<dyn std::error::Error>> {
    if damage.is_empty() {
        return Ok(());
    }
    let (w, h) = dest.size();
    let stride = cpu.surface.stride() as u32;
    let mut data = cpu.surface.data()?;
    let source = sdl3::surface::Surface::from_data(
        &mut data,
        w,
        h,
        stride,
        sdl3::pixels::PixelFormat::ARGB8888,
    )?;
    let rects = damage
        .iter()
        .map(|r| sdl3::rect::Rect::new(r.x as i32, r.y as i32, r.w, r.h))
        .collect::<Vec<_>>();
    for &rect in &rects {
        source.blit(rect, dest, rect)?;
    }
    dest.update_window_rects(&rects)?;
    Ok(())
}

/// Open the native window and drive registered host commands on the UI loop.
/// Pass a watcher for development, or None for a precompiled application.
pub fn show(
    mut ui: Runtime,
    watcher: Option<dev::Watcher>,
) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "sqlite")]
    let (name, writes) = crate::settings::read("RTN_TABLE_WRITES", "RSH_TABLE_WRITES");
    #[cfg(feature = "sqlite")]
    let queued = match writes.as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("sync") => false,
        Ok("queued") if watcher.is_some() => {
            return Err("queued table writes require run, not dev".into());
        }
        Ok("queued") => ui.graph.page_db().is_some(),
        _ => return Err(format!("{name} must be sync or queued").into()),
    };
    let (name, renderer) = crate::settings::read("RTN_RENDERER", "RSH_RENDERER");
    let use_gpu = match renderer.as_deref() {
        Err(std::env::VarError::NotPresent) | Ok("cairo") => false,
        #[cfg(feature = "gpu")]
        Ok("vello") => true,
        #[cfg(not(feature = "gpu"))]
        Ok("vello") => return Err("Vello requires --features gpu".into()),
        _ => return Err(format!("{name} must be cairo or vello").into()),
    };
    ui.print_effects();
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let mut builder = video.window(ui.title(), 520, 610);
    if use_gpu {
        builder.vulkan();
    }
    let window = builder
        .resizable()
        .position_centered()
        .high_pixel_density()
        .build()?;
    #[cfg(feature = "gpu")]
    let mut gpu = use_gpu
        .then(|| vello_backend::VelloBackend::new(Some(&window)))
        .transpose()?;
    let mut events = sdl.event_pump()?;
    let _watcher = watcher.map(|w| watch(w, &sdl.event()?)).transpose()?;
    let text = video.text_input();
    let clipboard = video.clipboard();
    let cursors = [SystemCursor::Arrow, SystemCursor::Hand, SystemCursor::IBeam]
        .map(|s| Cursor::from_system(s).ok());
    let mut view = View::new(ui);
    #[cfg(feature = "sqlite")]
    view.repair_search();
    let mut dirty = true;
    let trace = std::env::var_os("RTN_RENDER_STATS").is_some()
        || std::env::var_os("RSH_RENDER_STATS").is_some();
    #[cfg(feature = "sqlite")]
    let writer = if queued {
        view.writes = Some(writes::Queue::default());
        Some(writes::Worker::start(trace)?)
    } else {
        None
    };
    let mut exposed = true;
    loop {
        if view.ui.poll_host()? {
            if view.error.as_deref() == Some(crate::host::BUSY) {
                view.error = None;
            }
            view.ui.print_effects();
            dirty = true;
        }
        #[cfg(feature = "sqlite")]
        if view.ui.search_rebuild_pending() {
            match view.ui.poll_search_rebuild() {
                Ok(Some(n)) => eprintln!("rattle-native: search indexes rebuilt for {n} rows"),
                Ok(None) => {}
                Err(err) => eprintln!("rattle-native: search rebuild failed: {err}"),
            }
        }
        #[cfg(feature = "sqlite")]
        if view.ui.filters_pending() {
            match view.ui.poll_filters() {
                Ok(false) => {}
                Ok(true) => {
                    view.ui.print_effects();
                    dirty = true;
                }
                Err(err) => {
                    view.error = Some(err.into());
                    dirty = true;
                }
            }
        }
        let status = view.ui.save_status();
        let failed = status == crate::SaveStatus::Failed;
        if failed != view.save_failed {
            view.save_failed = failed;
            dirty = true;
            if failed {
                eprintln!("rattle-native: unsaved list changes, press Ctrl+S to retry");
            }
        }
        if dirty {
            let size = window.size();
            if size.0 > 0 && size.1 > 0 {
                view.sync();
                if !use_gpu {
                    let mut dest = window.surface(&events)?;
                    view.draw(size, dest.size())?;
                    let renderer = view.renderer.as_ref().unwrap();
                    let full = [renderer.display.viewport.full()];
                    let rects = if exposed { &full[..] } else { &renderer.damage };
                    present(view.backend.as_mut().unwrap(), &mut dest, rects)?;
                }
                #[cfg(feature = "gpu")]
                if let Some(gpu) = &mut gpu {
                    let pixels = window.size_in_pixels();
                    if pixels.0 > 0 && pixels.1 > 0 {
                        view.record_frame(Viewport { size, pixels })?;
                        let renderer = view.renderer.as_ref().unwrap();
                        renderer.display.replay(gpu, &renderer.damage)?;
                        if exposed || !renderer.damage.is_empty() {
                            gpu.present()?;
                        }
                    }
                }
                if trace && let Some(renderer) = &view.renderer {
                    renderer.trace();
                }
                exposed = false;
                if let Some((x, y, h)) = view.ime {
                    if !text.is_active(&window) {
                        text.start(&window);
                    }
                    text.set_rect(&window, sdl3::rect::Rect::new(x, y, 1, h), 0);
                } else if text.is_active(&window) {
                    text.stop(&window);
                }
                let cursor = if view
                    .floating
                    .search
                    .field
                    .as_ref()
                    .is_some_and(|f| f.bounds.contains(view.mouse))
                {
                    2
                } else if view.ui.popup().is_some() {
                    usize::from(
                        view.floating.hit(view.mouse).is_some()
                            || view
                                .floating
                                .search
                                .escape
                                .is_some_and(|b| b.contains(view.mouse)),
                    )
                } else {
                    match view.hit().map(|h| &h.target) {
                        None => 0,
                        Some(Target::Input(..)) => 2,
                        _ => 1,
                    }
                };
                if let Some(cursor) = &cursors[cursor] {
                    cursor.set();
                }
            }
        }
        // Sleep indefinitely only when all background work is idle.
        #[cfg(feature = "sqlite")]
        if let Some(writer) = &writer
            && view.writes.as_ref().is_some_and(|q| !q.pending.is_empty())
        {
            let target = view.paste_target();
            let ((ui, write), result) = writer.execute(
                view.ui,
                view.writes.as_mut().unwrap(),
                &mut events,
                &clipboard,
                &window,
                target,
            )?;
            view.ui = *ui;
            view.finish_write(write, result);
            dirty = true;
            continue;
        }
        let pending = view.ui.host_pending();
        #[cfg(not(feature = "sqlite"))]
        let deferred = None;
        #[cfg(feature = "sqlite")]
        let deferred = view.writes.as_mut().and_then(writes::Queue::next_event);
        #[cfg(feature = "sqlite")]
        let pending = pending || view.ui.filters_pending() || view.ui.search_rebuild_pending();
        let event = if let Some(event) = deferred {
            event
        } else if pending || status == crate::SaveStatus::Pending {
            let Some(event) = events.wait_event_timeout_ms(if pending { 16 } else { 50 }) else {
                dirty = false;
                continue;
            };
            event
        } else {
            events.wait_event()
        };
        if matches!(
            event,
            Event::Window {
                win_event: WindowEvent::Exposed
                    | WindowEvent::Restored
                    | WindowEvent::PixelSizeChanged(..)
                    | WindowEvent::Resized(..),
                ..
            }
        ) {
            exposed = true;
        }
        #[cfg(feature = "sqlite")]
        if view.resolve_write(&event) {
            dirty = true;
            continue;
        }
        match event {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            } => match view.ui.flush_saves() {
                Ok(()) => break,
                Err(error) => {
                    eprintln!("rattle-native: {error}");
                    dirty = true;
                }
            },
            Event::KeyDown {
                keycode: Some(Key::S),
                keymod,
                repeat: false,
                ..
            } if failed && keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) => {
                if let Err(error) = view.ui.flush_saves() {
                    eprintln!("rattle-native: {error}");
                }
                dirty = true;
            }
            Event::User { .. } => {
                if let Some(update) = event.as_user_event_type::<dev::Update>() {
                    view.reload(update);
                    window.set_title(view.ui.title())?;
                }
                dirty = true;
            }
            _ => dirty = view.event(event, &clipboard, window.size().1 as f64),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
