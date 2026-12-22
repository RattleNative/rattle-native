//! Opt-in desktop SQLite writes. The worker receives exclusive ownership of
//! the runtime for one transaction. SDL retains the last committed display
//! and the FIFO, so it can stop dispatch immediately on the first failure.
use super::{Event, Key, Mod, Runtime, Target, View, WindowEvent};
use sdl3::{EventPump, clipboard::ClipboardUtil, video::Window};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread::{self, JoinHandle},
    time::Instant,
};

const CAPACITY: usize = 8;
const FULL: &str = "Write queue full. The extra command was not accepted.";
const LOST: &str = "SQLite worker stopped. Reopen to check the last commit.";

#[derive(Debug)]
pub(super) enum Write {
    Cell {
        slot: usize,
        id: u64,
        key: String,
        text: String,
        next: Option<f64>,
    },
    Paste {
        slot: usize,
        ids: Vec<u64>,
        text: String,
    },
    Undo,
    Redo,
}

impl Write {
    fn apply(&self, ui: &mut Runtime) -> Result<(), String> {
        match self {
            Self::Cell {
                slot,
                id,
                key,
                text,
                ..
            } => ui
                .edit_table_cells(*slot, &[(*id, key, text)])
                .map_err(|e| e.to_string()),
            Self::Paste { slot, ids, text } => {
                ui.paste_by_id(*slot, ids, text).map_err(|e| e.to_string())
            }
            Self::Undo => ui.undo_table_edit().map(|_| ()).map_err(str::to_owned),
            Self::Redo => ui.redo_table_edit().map(|_| ()).map_err(str::to_owned),
        }
    }
}

type Job = (Box<Runtime>, Write);
type Reply = (Job, Result<(), String>);

pub(super) struct Worker {
    trace: bool,
    send: Option<Sender<Job>>,
    replies: Receiver<Reply>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(trace: bool) -> std::io::Result<Self> {
        let (send, jobs) = mpsc::channel::<Job>();
        let (done, replies) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("rsh-table-writer".into())
            .spawn(move || {
                for (mut ui, write) in jobs {
                    let start = Instant::now();
                    let result = write.apply(&mut ui);
                    if trace {
                        eprintln!(
                            "rattle-native write: ok={} transaction_us={}",
                            result.is_ok(),
                            start.elapsed().as_micros()
                        );
                    }
                    if done.send(((ui, write), result)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            trace,
            send: Some(send),
            replies,
            thread: Some(thread),
        })
    }

    // The only job in the channel is the current head. Pump SDL even when a
    // reader blocks SQLite COMMIT. Always test for completion between events.
    pub fn execute(
        &self,
        ui: Runtime,
        queue: &mut Queue,
        events: &mut EventPump,
        clipboard: &ClipboardUtil,
        window: &Window,
        target: Option<(usize, Vec<u64>)>,
    ) -> Result<Reply, &'static str> {
        let title = ui.title().to_owned();
        let mut status = None;
        let reply = self.run(ui, queue, |queue| {
            if let Some(event) = events.wait_event_timeout_ms(2) {
                let start = Instant::now();
                let trace = self.trace
                    && matches!(
                        event,
                        Event::KeyDown { .. }
                            | Event::Quit { .. }
                            | Event::Window {
                                win_event: WindowEvent::CloseRequested,
                                ..
                            }
                    );
                queue.pump(event, || clipboard.clipboard_text().ok(), target.as_ref());
                let message = if queue.closing {
                    Some("Finishing saves before closing…")
                } else if queue.full {
                    Some(FULL)
                } else {
                    None
                };
                if status != message
                    && let Some(text) = message
                {
                    let _ = window.set_title(text);
                    status = message;
                }
                if trace {
                    eprintln!(
                        "rattle-native write event: dispatch_us={} pending={}",
                        start.elapsed().as_micros(),
                        queue.pending.len() + 1
                    );
                }
            }
        });
        if status.is_some() {
            let _ = window.set_title(&title);
        }
        reply
    }

    fn run(
        &self,
        ui: Runtime,
        queue: &mut Queue,
        mut pump: impl FnMut(&mut Queue),
    ) -> Result<Reply, &'static str> {
        let write = queue.pending.pop_front().unwrap();
        // Tab continues in a text editor, where Ctrl+V/Z/Y are local edits.
        queue.defer_shortcuts |= matches!(write, Write::Cell { next: Some(_), .. });
        self.send
            .as_ref()
            .unwrap()
            .send((Box::new(ui), write))
            .map_err(|_| LOST)?;
        loop {
            match self.replies.try_recv() {
                Ok(reply) => return Ok(reply),
                Err(TryRecvError::Disconnected) => return Err(LOST),
                Err(TryRecvError::Empty) => pump(queue),
            }
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.send.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub(super) struct Queue {
    pub pending: VecDeque<Write>,
    deferred: VecDeque<Event>,
    defer_shortcuts: bool,
    pub notice: Option<String>,
    closing: bool,
    failed: Option<Write>,
    full: bool,
}

impl Queue {
    pub fn next_event(&mut self) -> Option<Event> {
        if self.deferred.is_empty() {
            self.defer_shortcuts = false;
        }
        if std::mem::take(&mut self.closing) {
            Some(Event::Quit { timestamp: 0 })
        } else {
            self.deferred.pop_front()
        }
    }

    // Called with one active transaction. Capture paste data now, including
    // the displayed IDs. Never resolve a queued paste against a newer sort.
    fn enqueue(&mut self, write: Write) {
        if self.pending.len() + 1 >= CAPACITY {
            self.full = true;
        } else {
            self.pending.push_back(write);
        }
    }

    fn pump(
        &mut self,
        event: Event,
        clipboard: impl FnOnce() -> Option<String>,
        target: Option<&(usize, Vec<u64>)>,
    ) {
        if self.closing {
            return;
        }
        match event {
            Event::Quit { .. }
            | Event::Window {
                win_event: WindowEvent::CloseRequested,
                ..
            } => {
                self.closing = true;
            }
            Event::KeyDown {
                keycode: Some(key),
                keymod,
                repeat: false,
                ..
            } if !self.defer_shortcuts
                && keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD)
                && matches!(key, Key::Z | Key::Y | Key::V) =>
            {
                let shift = keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
                if key == Key::V {
                    if let Some((slot, ids)) = target
                        && let Some(text) = clipboard()
                    {
                        self.enqueue(Write::Paste {
                            slot: *slot,
                            ids: ids.clone(),
                            text,
                        });
                    }
                } else {
                    self.enqueue(if key == Key::Y || shift {
                        Write::Redo
                    } else {
                        Write::Undo
                    });
                }
            }
            // Keep ordinary input in order for the next committed frame.
            Event::MouseMotion { .. }
                if matches!(self.deferred.back(), Some(Event::MouseMotion { .. })) =>
            {
                *self.deferred.back_mut().unwrap() = event;
            }
            _ => {
                // A click or navigation may change the destination of later shortcuts.
                self.defer_shortcuts |= match event {
                    Event::KeyDown {
                        keycode: Some(Key::LCtrl | Key::RCtrl | Key::LShift | Key::RShift),
                        ..
                    } => false,
                    Event::KeyDown { .. }
                    | Event::MouseButtonDown { .. }
                    | Event::MouseWheel { .. }
                    | Event::TextInput { .. } => true,
                    _ => false,
                };
                self.deferred.push_back(event);
            }
        }
    }
}

impl View {
    pub(super) fn paste_target(&self) -> Option<(usize, Vec<u64>)> {
        let hit = self.focused()?;
        let Target::TableRow(_, id) = hit.target else {
            return None;
        };
        Some((hit.slot, self.ui.paste_targets(hit.slot, id).ok()?))
    }

    pub(super) fn finish_write(&mut self, write: Write, result: Result<(), String>) {
        let queue = self.writes.as_mut().unwrap();
        if let Err(error) = result {
            let canceled = queue.pending.len();
            queue.pending.clear();
            // No input from before the error was visible can acknowledge it.
            queue.deferred.clear();
            queue.defer_shortcuts = false;
            queue.closing = false;
            queue.full = false;
            queue.failed = Some(write);
            let canceled = match canceled {
                0 => String::new(),
                1 => "1 queued command canceled. ".into(),
                n => format!("{n} queued commands canceled. "),
            };
            self.error = None;
            queue.notice = Some(format!(
                "{error}\n{canceled}Ctrl+S to retry, Esc to acknowledge."
            ));
            return;
        }
        self.ui.print_effects();
        self.error = None;
        queue.notice = queue.full.then(|| FULL.to_owned());
        if queue.pending.is_empty() {
            queue.full = false;
        }
        if let Write::Cell { next, .. } = write {
            self.cell = None;
            if let Some(x) = next {
                self.start_cell(Some(x));
            }
        }
    }

    pub(super) fn resolve_write(&mut self, event: &Event) -> bool {
        let Some(queue) = self.writes.as_mut() else {
            return false;
        };
        if queue.failed.is_none() {
            if matches!(event, Event::KeyDown { .. } | Event::MouseButtonDown { .. }) {
                queue.notice = None;
            }
            return false;
        }
        if let Event::KeyDown {
            keycode: Some(key),
            keymod,
            repeat: false,
            ..
        } = event
        {
            match *key {
                Key::S if keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD) => {
                    queue.pending.push_back(queue.failed.take().unwrap());
                    queue.notice = None;
                }
                Key::Escape => {
                    queue.failed = None;
                    queue.notice = None;
                }
                _ => {}
            }
        }
        true
    }
}

#[cfg(test)]
mod tests;
