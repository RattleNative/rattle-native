use super::*;
use rusqlite::Connection;
use std::{fs, path::PathBuf, time::Duration};

const DATA: &str = r#"RSH24 1 Queue
V books Book id:number,title:string,pages:number
G selected 0
P books test
K 1 grid
N G books -|selected 2|title!required 3 Title|pages!min=1,max=5000 1 Pages
S 1:0:0"#;

struct Store(PathBuf);
impl Store {
    fn open(label: &str) -> (Self, Connection, View, Worker) {
        let path = std::env::temp_dir().join(format!("rsh-queued-{label}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let store = Self(path);
        drop(Runtime::load_in(DATA, &store.0).unwrap());
        let db = Connection::open(store.0.join("test/books.sqlite3")).unwrap();
        db.execute_batch(
            "INSERT INTO records VALUES(17,0,0,50,'A'),(29,1,0,70,'B');
            UPDATE metadata SET last_id=29;",
        )
        .unwrap();
        drop(db);
        Runtime::rebuild_search_indexes(DATA, &store.0).unwrap();
        let db = Connection::open(store.0.join("test/books.sqlite3")).unwrap();
        let mut view = View::new(Runtime::load_in(DATA, &store.0).unwrap());
        assert!(view.writes.is_none());
        view.writes = Some(Queue::default());
        view.draw((520, 610), (520, 610)).unwrap();
        view.focus(Some(Target::TableRow("grid".into(), 17)));
        (store, db, view, Worker::start(false).unwrap())
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn key(key: Key) -> Event {
    Event::KeyDown {
        timestamp: 0,
        window_id: 1,
        keycode: Some(key),
        scancode: None,
        keymod: Mod::LCTRLMOD,
        repeat: false,
        which: 0,
        raw: 0,
    }
}

fn step(mut view: View, worker: &Worker) -> View {
    let deadline = Instant::now() + Duration::from_secs(5);
    let ((ui, write), result) = worker
        .run(view.ui, view.writes.as_mut().unwrap(), |_| {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        })
        .unwrap();
    view.ui = *ui;
    view.finish_write(write, result);
    view
}

#[test]
fn close_drains_accepted_commands_and_rejects_overflow() {
    let (_store, db, mut view, worker) = Store::open("close");
    view.paste_rows("Lake\t181\nRiver\t292");
    let q = view.writes.as_mut().unwrap();
    // Emulate events while the head owns the runtime.
    let head = q.pending.pop_front().unwrap();
    for keycode in [Key::Z, Key::Y].into_iter().cycle().take(CAPACITY - 1) {
        q.pump(key(keycode), || None, None);
    }
    assert!(!q.full);
    q.pump(key(Key::Y), || None, None);
    assert!(q.full);
    q.pump(Event::Quit { timestamp: 0 }, || None, None);
    q.pump(key(Key::Y), || None, None);
    q.pending.push_front(head);
    assert_eq!(q.pending.len(), CAPACITY);
    for _ in 0..CAPACITY {
        view = step(view, &worker);
    }
    assert!(matches!(
        view.writes.as_mut().unwrap().next_event(),
        Some(Event::Quit { .. })
    ));
    assert_eq!(
        db.query_row("SELECT f1_title FROM records WHERE id=17", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "A"
    );
}

#[test]
fn queued_paste_keeps_displayed_ids_across_sort_changes() {
    let (_store, db, mut view, worker) = Store::open("sort");
    view.ui.sort_table(0, "title").unwrap();
    let target = view.paste_target().unwrap();
    view.paste_rows("Zulu");
    view.writes.as_mut().unwrap().pump(
        key(Key::V),
        || Some("Lake\t101\nRiver\t102".into()),
        Some(&target),
    );
    view = step(view, &worker);
    assert_eq!(view.ui.table(0).unwrap().1.id_at(0), Some(29));
    view = step(view, &worker);
    assert!(view.writes.as_ref().unwrap().failed.is_none());
    assert_eq!(
        db.query_row(
            "SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH 'river'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        29
    );
}

#[test]
fn blocked_commit_cancels_close_and_tail_then_retries_only_the_head() {
    let (_store, db, mut view, worker) = Store::open("retry");
    db.execute_batch("BEGIN; SELECT id FROM records LIMIT 1;")
        .unwrap();
    let revision = view.ui.revision();
    view.paste_rows("Lake\t225");
    let q = view.writes.as_mut().unwrap();
    q.pump(key(Key::Z), || None, None);
    q.pump(Event::Quit { timestamp: 0 }, || None, None);
    view = step(view, &worker);
    db.execute_batch("ROLLBACK").unwrap();
    assert_eq!(view.ui.revision(), revision);
    let q = view.writes.as_mut().unwrap();
    assert!(q.pending.is_empty() && !q.closing && q.failed.is_some());
    assert!(
        q.notice
            .as_deref()
            .unwrap()
            .contains("cannot commit SQLite")
    );
    assert!(view.resolve_write(&Event::Quit { timestamp: 0 }));
    assert!(view.resolve_write(&key(Key::S)));
    view = step(view, &worker);
    assert_eq!(view.ui.revision(), revision + 1);
    assert_eq!(
        db.query_row(
            "SELECT rowid FROM rsh_fts_records WHERE rsh_fts_records MATCH 'lake'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        17
    );
}

#[test]
fn tab_advances_after_commit_and_failed_draft_can_be_corrected() {
    let (_store, db, mut view, worker) = Store::open("cell");
    assert!(view.start_cell(None));
    view.cell.as_mut().unwrap().edit.replace("Lake");
    view.advance_cell(false);
    assert_eq!(view.ui.value("selected"), Some(0));
    view = step(view, &worker);
    let edit = &mut view.cell.as_mut().unwrap().edit;
    assert_eq!(edit.text, "50");
    edit.replace("5001");
    view.save_cell();
    view = step(view, &worker);
    assert!(
        view.writes
            .as_ref()
            .unwrap()
            .notice
            .as_deref()
            .unwrap()
            .contains("Row #17 · pages")
    );
    assert!(view.resolve_write(&key(Key::Escape)));
    let edit = &mut view.cell.as_mut().unwrap().edit;
    assert_eq!(edit.text, "5001");
    edit.anchor = 0;
    edit.replace("500");
    view.save_cell();
    view = step(view, &worker);
    assert!(view.cell.is_none());
    assert_eq!(
        db.query_row("SELECT f0_pages FROM records WHERE id=17", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        500
    );
}
