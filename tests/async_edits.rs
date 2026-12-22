//! Opt-in experiment. No production hooks, live databases or schema changes.
//! SDL_VIDEO_DRIVER=dummy cargo test --offline --locked --test async_edits -- --ignored --test-threads=1
#![cfg(all(feature = "sqlite", feature = "desktop"))]

use rattle_native::{Runtime, bridge::Field};
use rusqlite::{Connection, OpenFlags};
use sdl3::event::{Event, WindowEvent};
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const BUNDLE: &str = r#"RSH24 1 Queue experiment
V books Book id:number,title:string,pages:number
Q filter "samplebook"
G selected 0
P books library
B matches count books filter - - all
N G books filter|selected 8|title!required,maxLength=120 3 Title|pages!min=1,max=5000 1 Pages
N L {matches}
S 1:0:0 2:0:1"#;
const TIMEOUT: Duration = Duration::from_secs(15);
const CAPACITY: usize = 8;
const SKIPPED: &str = "preceding edit failed";
type Rows = Vec<(u64, String, i64)>;

fn batch(tag: &str, pages: i64) -> Rows {
    (1..=8)
        .map(|i| (i * 3, format!("samplebook {tag} {i}"), pages + i as i64))
        .collect()
}

struct Fixture(PathBuf);

impl Fixture {
    fn new(label: &str) -> Self {
        // Never reuse an existing directory, even if a prior run was interrupted.
        let root = std::env::temp_dir().join(format!("rsh-queue-{label}-{}", std::process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(&root).unwrap();
        let fixture = Self(root);
        drop(Runtime::load_in(BUNDLE, &fixture.0).unwrap());
        let db = Connection::open(fixture.path()).unwrap();
        db.execute_batch(
            "WITH RECURSIVE ids(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM ids WHERE i<100000)
             INSERT INTO records SELECT i*3,i-1,0,100+i%500,
             CASE WHEN i<=8 THEN 'samplebook original ' ELSE 'other book ' END || i FROM ids;
             UPDATE metadata SET last_id=300000;",
        )
        .unwrap();
        drop(db);
        assert_eq!(
            Runtime::rebuild_search_indexes(BUNDLE, &fixture.0).unwrap(),
            100_000
        );
        fixture
    }

    fn path(&self) -> PathBuf {
        self.0.join("library/books.sqlite3")
    }

    fn reader(&self) -> Connection {
        Connection::open_with_flags(self.path(), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
    }

    // Compare original values and actual FTS postings in one independent snapshot.
    // A search fallback or an invalid readiness marker must not hide a stale index.
    fn verify(&self, tag: &str, pages: i64) {
        let db = self.reader();
        db.execute_batch("BEGIN").unwrap();
        let rows: Rows = db
            .prepare("SELECT id,f1_title,f0_pages FROM records ORDER BY position LIMIT 8")
            .unwrap()
            .query_map([], |r| {
                Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows, batch(tag, pages));
        assert_eq!(
            db.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            100000
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM rsh_fts_ready WHERE source='records'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            1
        );
        for term in ["original", "amber", "indigo", "broken"] {
            let hits: Vec<u64> = db
                .prepare("SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH ?1 ORDER BY rowid")
                .unwrap()
                .query_map([term], |r| Ok(r.get::<_, i64>(0)? as u64))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            if term == tag {
                assert_eq!(hits, rows.iter().map(|r| r.0).collect::<Vec<_>>());
            } else {
                assert!(hits.is_empty(), "stale postings for {term}");
            }
        }
    }

    fn hold_reader(&self) -> Connection {
        let db = self.reader();
        assert_eq!(
            db.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "delete"
        );
        // A SHARED lock allows BEGIN IMMEDIATE and updates, but blocks COMMIT.
        db.execute_batch("BEGIN; SELECT id FROM records LIMIT 1;")
            .unwrap();
        db
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

enum Action {
    Save(Rows),
    Undo,
    Redo,
}

impl Action {
    fn apply(self, rt: &mut Runtime) -> Result<(), String> {
        match self {
            Self::Save(rows) => {
                let edits: Vec<_> = rows
                    .iter()
                    .flat_map(|(id, title, pages)| {
                        [
                            (*id, "title", title.clone()),
                            (*id, "pages", pages.to_string()),
                        ]
                    })
                    .collect();
                let cells: Vec<_> = edits
                    .iter()
                    .map(|(id, key, text)| (*id, *key, text.as_str()))
                    .collect();
                rt.edit_table_cells(0, &cells).map_err(|e| e.to_string())
            }
            Self::Undo => rt
                .undo_table_edit()?
                .then_some(())
                .ok_or("nothing to undo".into()),
            Self::Redo => rt
                .redo_table_edit()?
                .then_some(())
                .ok_or("nothing to redo".into()),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Frame {
    revision: u64,
    rows: Rows,
}

impl Frame {
    fn read(rt: &Runtime) -> Self {
        let view = rt.table(0).unwrap().1;
        assert_eq!(rt.value("matches"), Some(8));
        assert!(view.uses_fts5());
        assert_eq!(view.resident_range(), 0..8);
        let rows = (0..8)
            .map(|i| {
                let Some(Field::Text(title)) = view.field(i, "title") else {
                    panic!("missing title")
                };
                let Some(Field::Number(pages)) = view.field(i, "pages") else {
                    panic!("missing pages")
                };
                (view.id_at(i).unwrap(), title.clone(), *pages)
            })
            .collect();
        Self {
            revision: rt.revision(),
            rows,
        }
    }
}

struct Request {
    ticket: u64,
    parent: u64,
    action: Action,
    wait: Option<Receiver<()>>,
}
struct Reply {
    ticket: u64,
    result: Result<(), String>,
    frame: Frame,
}

// This test actor owns the only Runtime. The SDL thread sees committed frames
// and submits immutable batches by ID. Credits cover queued and in-flight work.
struct Queue {
    inbox: Option<SyncSender<Request>>,
    replies: Receiver<Reply>,
    worker: Option<JoinHandle<()>>,
    next_gate: Option<Receiver<()>>,
    sent: u64,
    received: u64,
    applied: u64,
    visible: Frame,
    closing: bool,
    failure: Option<String>,
}

impl Queue {
    fn new(fixture: &Fixture) -> Self {
        let root = fixture.0.clone();
        let (inbox, rx) = mpsc::sync_channel::<Request>(CAPACITY);
        let (tx, replies) = mpsc::channel();
        let (ready, initial) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || {
            let mut rt = Runtime::load_in(BUNDLE, &root).unwrap();
            ready.send(Frame::read(&rt)).unwrap();
            let mut applied = 0;
            for req in rx {
                if let Some(wait) = req.wait {
                    wait.recv_timeout(TIMEOUT).unwrap();
                }
                let result = if req.parent == applied {
                    req.action.apply(&mut rt)
                } else {
                    Err(SKIPPED.into())
                };
                if result.is_ok() {
                    applied = req.ticket;
                }
                tx.send(Reply {
                    ticket: req.ticket,
                    result,
                    frame: Frame::read(&rt),
                })
                .unwrap();
            }
            rt.flush_saves().unwrap();
        });
        let visible = initial.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(visible.rows, batch("original", 100));
        Self {
            inbox: Some(inbox),
            replies,
            worker: Some(worker),
            next_gate: None,
            sent: 0,
            received: 0,
            applied: 0,
            visible,
            closing: false,
            failure: None,
        }
    }

    // Hold a specific request independently of CPU and disk speeds.
    fn hold_next(&mut self) -> SyncSender<()> {
        let (release, wait) = mpsc::sync_channel(1);
        assert!(self.next_gate.replace(wait).is_none());
        release
    }

    fn submit(&mut self, action: Action) -> Result<u64, &'static str> {
        if self.closing {
            return Err("closing");
        }
        if self.failure.is_some() {
            return Err("resolve failure first");
        }
        if self.sent - self.received >= CAPACITY as u64 {
            return Err("queue full");
        }
        let ticket = self.sent + 1;
        let parent = if self.sent == self.received {
            self.applied
        } else {
            self.sent
        };
        self.inbox
            .as_ref()
            .unwrap()
            .try_send(Request {
                ticket,
                parent,
                action,
                wait: self.next_gate.take(),
            })
            .map_err(|_| "worker unavailable")?;
        self.sent = ticket;
        Ok(ticket)
    }

    fn accept(&mut self, reply: Reply) -> Result<(), String> {
        assert_eq!(reply.ticket, self.received + 1);
        self.received = reply.ticket;
        if let Err(error) = &reply.result {
            assert_eq!(reply.frame, self.visible);
            self.failure.get_or_insert_with(|| error.clone());
        } else {
            assert_eq!(reply.frame.revision, self.visible.revision + 1);
            self.visible = reply.frame;
            self.applied = reply.ticket;
        }
        reply.result
    }

    fn receive(&mut self) -> Result<(), String> {
        let reply = self.replies.recv_timeout(TIMEOUT).unwrap();
        self.accept(reply)
    }

    // Only an explicit decision after all dependent requests are accounted
    // for lets the experiment accept new work or attempt another close.
    fn acknowledge_failure(&mut self) {
        assert_eq!(self.sent, self.received);
        assert!(self.failure.take().is_some());
        self.closing = false;
    }

    fn poll_close(&mut self) -> Result<bool, String> {
        assert!(self.closing);
        while self.received < self.sent {
            match self.replies.try_recv() {
                Ok(reply) => {
                    let _ = self.accept(reply);
                }
                Err(mpsc::TryRecvError::Empty) => return Ok(false),
                Err(mpsc::TryRecvError::Disconnected) => return Err("worker lost".into()),
            }
        }
        if let Some(error) = &self.failure {
            return Err(format!("close blocked by failed write: {error}"));
        }
        self.inbox.take();
        if !self.worker.as_ref().unwrap().is_finished() {
            return Ok(false);
        }
        self.worker.take().unwrap().join().unwrap();
        Ok(true)
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.inbox.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[test]
#[ignore = "isolated 100k-row queue experiment"]
fn fifo_history_and_backpressure() {
    let fixture = Fixture::new("fifo");
    let mut queue = Queue::new(&fixture);
    let release = queue.hold_next();
    use Action::*;
    let actions = [
        Save(batch("amber", 200)),
        Save(batch("indigo", 300)),
        Undo,
        Undo,
        Redo,
        Redo,
        Undo,
        Save(batch("indigo", 400)),
    ];
    for (i, action) in actions.into_iter().enumerate() {
        assert_eq!(queue.submit(action), Ok(1 + i as u64));
    }
    assert_eq!(queue.submit(Undo), Err("queue full"));
    fixture.verify("original", 100);
    release.send(()).unwrap();
    for (tag, pages) in [
        ("amber", 200),
        ("indigo", 300),
        ("amber", 200),
        ("original", 100),
        ("amber", 200),
        ("indigo", 300),
        ("amber", 200),
        ("indigo", 400),
    ] {
        queue.receive().unwrap();
        assert_eq!(queue.visible.rows, batch(tag, pages));
    }
    fixture.verify("indigo", 400);
    queue.submit(Redo).unwrap();
    assert_eq!(queue.receive().unwrap_err(), "nothing to redo");
    queue.acknowledge_failure();
    queue.submit(Undo).unwrap();
    queue.receive().unwrap();
    fixture.verify("amber", 200);
}

#[test]
#[ignore = "isolated 100k-row queue experiment"]
fn failed_commit_and_validation_preserve_rows_postings_and_redo() {
    let fixture = Fixture::new("rollback");
    let mut queue = Queue::new(&fixture);
    use Action::*;
    queue.submit(Save(batch("amber", 200))).unwrap();
    queue.receive().unwrap();
    fixture.verify("amber", 200);
    queue.submit(Save(batch("indigo", 300))).unwrap();
    queue.receive().unwrap();
    fixture.verify("indigo", 300);
    queue.submit(Undo).unwrap();
    queue.receive().unwrap();
    fixture.verify("amber", 200);

    // Compare versions on the same observer to catch even a compensating
    // write that restores the original contents after a partial commit.
    let observer = fixture.reader();
    let version = || {
        observer
            .query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let before = version();
    let mut invalid = batch("broken", 400);
    invalid.last_mut().unwrap().2 = 5001;
    queue.submit(Save(invalid)).unwrap();
    let error = queue.receive().unwrap_err();
    assert!(error.contains("Row #24 · pages"), "{error}");
    assert_eq!(version(), before);
    fixture.verify("amber", 200);
    queue.acknowledge_failure();

    let reader = fixture.hold_reader();
    queue.submit(Save(batch("broken", 400))).unwrap();
    queue.submit(Undo).unwrap();
    queue.submit(Redo).unwrap();
    let error = queue.receive().unwrap_err();
    assert!(error.contains("cannot commit SQLite"), "{error}");
    drop(reader);
    assert_eq!(queue.receive().unwrap_err(), SKIPPED);
    assert_eq!(queue.receive().unwrap_err(), SKIPPED);
    assert_eq!(queue.submit(Undo), Err("resolve failure first"));
    assert_eq!(version(), before);
    fixture.verify("amber", 200);
    queue.acknowledge_failure();
    queue.submit(Redo).unwrap();
    queue.receive().unwrap();
    assert_ne!(version(), before);
    fixture.verify("indigo", 300);
    queue.submit(Undo).unwrap();
    queue.receive().unwrap();
    fixture.verify("amber", 200);
}

#[test]
#[ignore = "isolated 100k-row queue experiment"]
fn failed_undo_and_redo_can_retry_the_same_history_entry() {
    let fixture = Fixture::new("history");
    let mut queue = Queue::new(&fixture);
    use Action::*;
    for (tag, pages) in [("amber", 200), ("indigo", 300)] {
        queue.submit(Save(batch(tag, pages))).unwrap();
        queue.receive().unwrap();
    }
    for (action, retry, before, after) in [
        (Undo, Undo, ("indigo", 300), ("amber", 200)),
        (Redo, Redo, ("amber", 200), ("indigo", 300)),
    ] {
        let reader = fixture.hold_reader();
        queue.submit(action).unwrap();
        let error = queue.receive().unwrap_err();
        assert!(error.contains("cannot commit SQLite"), "{error}");
        drop(reader);
        fixture.verify(before.0, before.1);
        queue.acknowledge_failure();
        queue.submit(retry).unwrap();
        queue.receive().unwrap();
        fixture.verify(after.0, after.1);
    }
}

// Feed an actual SDL event pump. The writer is held until a second window
// event has been processed after CloseRequested. No sleep-based race.
#[test]
#[ignore = "requires an isolated SDL video driver"]
fn sdl_close_waits_for_the_tail_and_reports_failure_before_retry() {
    let fixture = Fixture::new("close");
    let sdl = sdl3::init().unwrap();
    let video = sdl.video().unwrap();
    let window = video
        .window("Isolated rsh queue test", 320, 180)
        .hidden()
        .build()
        .unwrap();
    let events = sdl.event().unwrap();
    let mut pump = sdl.event_pump().unwrap();
    let send = |win_event| {
        events
            .push_event(Event::Window {
                timestamp: 0,
                window_id: window.id(),
                win_event,
            })
            .unwrap()
    };
    let mut close = |queue: &mut Queue, release: SyncSender<()>| -> Result<(), String> {
        send(WindowEvent::CloseRequested);
        send(WindowEvent::Moved(47, 93));
        let deadline = Instant::now() + TIMEOUT;
        loop {
            assert!(Instant::now() < deadline);
            if let Some(Event::Window {
                window_id,
                win_event,
                ..
            }) = pump.wait_event_timeout_ms(2)
            {
                assert_eq!(window_id, window.id());
                match win_event {
                    WindowEvent::CloseRequested => {
                        queue.closing = true;
                        assert_eq!(queue.submit(Action::Undo), Err("closing"));
                        assert!(!queue.poll_close()?);
                    }
                    WindowEvent::Moved(47, 93) => {
                        assert!(queue.closing && queue.received < queue.sent);
                        release.send(()).unwrap();
                    }
                    _ => {}
                }
            }
            if queue.closing && queue.poll_close()? {
                return Ok(());
            }
        }
    };
    let mut queue = Queue::new(&fixture);
    let reader = fixture.hold_reader();
    let release = queue.hold_next();
    queue.submit(Action::Save(batch("broken", 400))).unwrap();
    queue.submit(Action::Undo).unwrap();
    let error = close(&mut queue, release).unwrap_err();
    assert!(error.contains("cannot commit SQLite"), "{error}");
    drop(reader);
    assert_eq!(queue.applied, 0);
    assert!(Runtime::load_in(BUNDLE, &fixture.0).is_err());
    fixture.verify("original", 100);

    queue.acknowledge_failure();
    queue.submit(Action::Save(batch("broken", 400))).unwrap();
    queue.submit(Action::Save(batch("indigo", 300))).unwrap();
    queue.submit(Action::Undo).unwrap();
    queue.submit(Action::Redo).unwrap();
    let release = queue.hold_next();
    let tail = queue.submit(Action::Save(batch("amber", 200))).unwrap();
    close(&mut queue, release).unwrap();
    assert_eq!(queue.applied, tail);
    assert_eq!(queue.received, queue.sent);
    assert!(queue.worker.is_none());
    drop(window);
    fixture.verify("amber", 200);
    let reopened = Runtime::load_in(BUNDLE, &fixture.0).unwrap();
    assert_eq!(Frame::read(&reopened).rows, batch("amber", 200));
}
