use rattle_native::{Bridge, RowChange, Runtime, bridge_record};
#[cfg(feature = "sqlite")]
use rattle_native::{ListAction, bridge::Field};

bridge_record! { struct Book { id: i64, title: String, pages: i64 } }
bridge_record! { struct Form { title: String, pages: i64 } }
const DATA: &str = r#"RSH11 1 Library
V shelf Book id:number,title:string,pages:number
Q title ""
G pages 10
Q status ""
Q query ""
P shelf library
N I title
N B Add
N U shelf query
W X {item.title}
W L {item.pages}
W B up Up
W A rename title:title,pages:pages status Rename
W A erase - status Delete
S 1:0:0 2:0:1 3:0:2
C 0 1 addBook title:title,pages:pages shelf status
"#;

fn bridge() -> Bridge {
    let mut bridge = Bridge::default();
    bridge
        .register_insert("addBook", |id, input: Form| {
            let title = input.title;
            if title.is_empty() {
                return Err("empty title".into());
            }
            Ok(Book {
                id: if title == "wrong" { id + 1 } else { id },
                title: if title == "invalid" {
                    "bad\nvalue".into()
                } else {
                    title
                },
                pages: input.pages,
            })
        })
        .unwrap();
    bridge
        .register_row_with("rename", |mut row: Book, input: Form| {
            row.title = input.title;
            row.pages = input.pages;
            Ok(RowChange::Update(row))
        })
        .unwrap();
    bridge
        .register_row("erase", |_: Book| Ok(RowChange::Remove))
        .unwrap();
    bridge
}

fn insert(ui: &mut Runtime, title: &str) {
    ui.set_text("title", title).unwrap();
    ui.submit(0).unwrap();
    ui.wait_host().unwrap();
}

fn ids(ui: &Runtime) -> Vec<u64> {
    ui.tasks(2).unwrap().into_iter().map(|t| t.id).collect()
}

#[test]
fn invalid_and_stale_inserts_keep_drafts_and_consume_no_ids() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.install_bridge(bridge()).unwrap();
    for title in ["", "wrong", "invalid"] {
        insert(&mut ui, title);
        assert_eq!(ui.text("title"), Some(title));
        assert!(ui.text("status").unwrap().starts_with("Error:"));
        assert!(ids(&ui).is_empty());
    }
    ui.click(1).unwrap();
    ui.set_text("title", "Revised").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert_eq!(ui.text("title"), Some("Revised"));
    ui.click(1).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    assert_eq!(ui.text("title"), Some(""));
    assert_eq!(ui.value("pages"), Some(10));
    assert_eq!(ids(&ui), [1]);
}

#[test]
fn capacity_errors_preserve_the_form_and_deleting_does_not_recycle_ids() {
    let mut ui = Runtime::load_with_list_limit(DATA, None, 1).unwrap();
    ui.install_bridge(bridge()).unwrap();
    insert(&mut ui, "First");
    insert(&mut ui, "Second");
    assert_eq!(ui.text("status"), Some("Error: collection is full"));
    assert_eq!(ui.text("title"), Some("Second"));
    ui.request_row(2, 1, "erase").unwrap();
    ui.wait_host().unwrap();
    ui.submit(0).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ids(&ui), [2]);
}

#[test]
fn insert_bindings_are_checked_at_load_and_installation() {
    for (from, to) in [
        ("RSH11", "RSH10"),
        (
            "title:title,pages:pages shelf",
            "title:shelf,pages:pages shelf",
        ),
        ("pages:pages shelf", "pages:status shelf"),
        ("pages:pages shelf", "pages:pages title"),
        ("C 0 1", "C 0 2"),
    ] {
        assert!(Runtime::load(&DATA.replace(from, to)).is_err(), "{to}");
    }
    for (from, to) in [
        ("addBook", "erase"),
        ("title:title,pages:pages shelf", "title:title shelf"),
        ("pages:pages shelf", "pages:query shelf"),
        ("V shelf Book", "V shelf Other"),
    ] {
        let mut ui = Runtime::load(&DATA.replace(from, to)).unwrap();
        assert!(ui.install_bridge(bridge()).is_err(), "{to}");
    }
    let mut b = bridge();
    assert!(
        b.register_insert("rename", |_: i64, book: Book| Ok(book))
            .is_err()
    );
    assert!(
        b.typescript()
            .unwrap()
            .contains("target: CollectionSignal<Records.Book>")
    );
}

#[cfg(feature = "sqlite")]
mod sqlite {
    use super::*;
    use rusqlite::Connection;
    use std::path::PathBuf;

    struct Temp(PathBuf);
    impl Temp {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!("rsh-db-{label}-{}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn db(&self) -> Connection {
            Connection::open(self.0.join("library/shelf.sqlite3")).unwrap()
        }
        fn open(&self) -> Runtime {
            let mut ui = Runtime::load_in(DATA, &self.0).unwrap();
            ui.install_bridge(bridge()).unwrap();
            ui
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    const PAGED: &str = r#"RSH24 1 Reader
V shelf Book id:number,title:string,pages:number
Q query ""
G selected 0
P shelf library
B matches count shelf query - - all
N G shelf query|selected 2|title 1 Title
S 1:0:0"#;

    #[test]
    fn indexed_writer_keeps_postings_in_the_same_transaction_as_each_edit() {
        if Connection::open_in_memory()
            .unwrap()
            .execute_batch(
                "CREATE VIRTUAL TABLE probe USING fts5(body,tokenize='trigram case_sensitive 1')",
            )
            .is_err()
        {
            return;
        }
        let root = Temp::new("indexed");
        let mut ui = root.open();
        insert(&mut ui, "東京の本");
        insert(&mut ui, "Library");
        drop(ui);
        assert_eq!(Runtime::rebuild_search_indexes(PAGED, &root.0).unwrap(), 2);
        let mut ui = root.open();
        insert(&mut ui, "서울도서관");
        assert_eq!(ids(&ui), [1, 2, 3]);
        ui.toggle_task(2, 2).unwrap();
        ui.list_action(2, 2, ListAction::Up).unwrap();
        ui.set_text("title", "台北圖書館").unwrap();
        ui.request_row(2, 1, "rename").unwrap();
        ui.wait_host().unwrap();
        ui.request_row(2, 2, "erase").unwrap();
        ui.wait_host().unwrap();
        assert_eq!(ids(&ui), [1, 3]);
        drop(ui);
        // Failure after FTS writes must roll the postings and readiness back too.
        root.db()
            .execute_batch(
                "CREATE TRIGGER fail BEFORE UPDATE ON metadata
          BEGIN SELECT RAISE(ABORT, 'test'); END;",
            )
            .unwrap();
        let mut ui = root.open();
        insert(&mut ui, "Discarded");
        assert_eq!(ids(&ui), [1, 3]);
        assert!(ui.text("status").unwrap().contains("cannot commit"));
        drop(ui);
        let mut reader = Runtime::load_in(PAGED, &root.0).unwrap();
        for (term, expected) in [
            ("東京の本", None),
            ("Library", None),
            ("Discarded", None),
            ("圖書館", Some(1)),
            ("도서관", Some(3)),
        ] {
            reader.set_text("query", term).unwrap();
            let view = reader.table(0).unwrap().1;
            assert!(view.uses_fts5(), "{term}");
            assert_eq!(view.id_at(0), expected);
            assert_eq!(view.len(), usize::from(expected.is_some()));
        }
    }

    #[test]
    fn sqlite_restores_order_checks_typed_fields_and_last_id_after_delete() {
        let root = Temp::new("restore");
        let mut ui = root.open();
        assert!(Runtime::load_in(DATA, &root.0).is_err());
        insert(&mut ui, "A");
        insert(&mut ui, "B");
        insert(&mut ui, "C");
        ui.toggle_task(2, 2).unwrap();
        ui.list_action(2, 2, ListAction::Up).unwrap();
        ui.set_text("title", "台灣 ' 📚").unwrap();
        ui.set_many(&[("pages", i64::MAX)]).unwrap();
        ui.request_row(2, 2, "rename").unwrap();
        ui.wait_host().unwrap();
        ui.request_row(2, 3, "erase").unwrap();
        ui.wait_host().unwrap();
        assert_eq!(ids(&ui), [2, 1]);
        drop(ui);
        assert!(Runtime::load_with_list_limit(DATA, Some(&root.0), 1).is_err());
        let mut ui = root.open();
        assert_eq!(ids(&ui), [2, 1]);
        assert!(ui.tasks(2).unwrap()[0].done);
        assert_eq!(ui.tasks(2).unwrap()[0].text, "台灣 ' 📚");
        assert_eq!(
            ui.list_view(2).unwrap().record(0).unwrap()["pages"],
            Field::Number(i64::MAX)
        );
        insert(&mut ui, "D");
        assert_eq!(ids(&ui), [2, 1, 4]);
        ui.request_row(2, 1, "erase").unwrap();
        ui.wait_host().unwrap();
        drop(ui);
        assert_eq!(ids(&root.open()), [2, 4]);
    }

    #[test]
    fn failed_final_statement_rolls_back_the_insert_and_draft_then_allows_retry() {
        let root = Temp::new("transaction");
        drop(root.open());
        root.db().execute_batch("CREATE TRIGGER block BEFORE UPDATE ON metadata WHEN NEW.last_id=1 AND EXISTS(SELECT 1 FROM records) BEGIN SELECT RAISE(ABORT,'fail after insert'); END;").unwrap();
        let mut ui = root.open();
        insert(&mut ui, "retry");
        assert_eq!(ui.text("title"), Some("retry"));
        assert!(ui.text("status").unwrap().contains("cannot commit SQLite"));
        assert!(ids(&ui).is_empty());
        let db = root.db();
        assert_eq!(
            db.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("SELECT last_id FROM metadata", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(ui);
        db.execute_batch("DROP TRIGGER block").unwrap();
        let mut ui = root.open();
        insert(&mut ui, "retry");
        assert_eq!(ids(&ui), [1]);
    }

    #[test]
    fn live_reload_guards_the_schema_and_namespace_and_rejects_foreign_changes() {
        let root = Temp::new("reload");
        let mut ui = root.open();
        insert(&mut ui, "First");
        let bad = DATA.replace("pages:number", "pages:string");
        assert!(ui.reload(&bad).is_err());
        ui.reload(&DATA.replace(
            "id:number,title:string,pages:number",
            "pages:number,title:string,id:number",
        ))
        .unwrap();
        assert_eq!(ids(&ui), [1]);
        ui.set_text("title", "old namespace").unwrap();
        ui.click(1).unwrap();
        ui.reload(&DATA.replace("shelf library", "shelf other"))
            .unwrap();
        ui.wait_host().unwrap();
        assert!(ids(&ui).is_empty());
        assert_eq!(ui.text("status"), Some("Discarded"));
        ui.reload(DATA).unwrap();
        assert_eq!(ids(&ui), [1]);
        root.db().execute("UPDATE records SET done=1", []).unwrap();
        insert(&mut ui, "stale");
        assert!(ui.text("status").unwrap().contains("externally"));
        assert_eq!(ids(&ui), [1]);
        drop(ui);
        assert!(Runtime::load_in(&bad, &root.0).is_err());
        let ui = root.open();
        assert!(ui.tasks(2).unwrap()[0].done);
    }

    #[test]
    fn invalid_disk_values_are_rejected_without_rewriting_records() {
        let root = Temp::new("invalid");
        let mut ui = root.open();
        insert(&mut ui, "book");
        drop(ui);
        let db = root.db();
        db.execute("UPDATE records SET position=7", []).unwrap();
        assert!(Runtime::load_in(DATA, &root.0).is_err());
        assert_eq!(
            db.query_row("SELECT position FROM records", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            7
        );
        db.execute("UPDATE records SET position=0", []).unwrap();
        db.execute("UPDATE metadata SET last_id=0", []).unwrap();
        assert!(Runtime::load_in(DATA, &root.0).is_err());
        db.execute("UPDATE metadata SET last_id=1", []).unwrap();
        assert_eq!(ids(&root.open()), [1]);
    }

    #[test]
    fn a_snapshot_and_an_insert_share_the_same_persisted_id_sequence() {
        bridge_record! { struct Library { rows: Vec<Book> } }
        let root = Temp::new("snapshot");
        let data=DATA.replace("S 1:0:0 2:0:1 3:0:2","N B Refresh\nS 1:0:0 2:0:1 3:0:2 4:0:3\nT 0 3 refresh title:title,pages:pages rows:shelf status");
        let mut b = bridge();
        b.register("refresh", |f: Form| {
            Ok(Library {
                rows: vec![Book {
                    id: 90,
                    title: f.title,
                    pages: f.pages,
                }],
            })
        })
        .unwrap();
        let mut ui = Runtime::load_with_options(
            &data,
            Some(&root.0),
            10,
            rattle_native::SaveMode::Background,
        )
        .unwrap();
        ui.install_bridge(b).unwrap();
        insert(&mut ui, "replace me");
        ui.set_text("title", "From Rust").unwrap();
        ui.click(3).unwrap();
        ui.wait_host().unwrap();
        assert_eq!(ids(&ui), [90]);
        assert_eq!(ui.save_status(), rattle_native::SaveStatus::Saved);
        drop(ui);
        let mut ui = root.open();
        insert(&mut ui, "Appended");
        assert_eq!(ids(&ui), [90, 91]);
    }
}
