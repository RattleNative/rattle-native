use rattle_native::{Bridge, RowChange, Runtime, bridge_record};

bridge_record! { struct Folder { id: i64, name: String } }
bridge_record! { struct Entry { id: i64, folder: i64 } }
bridge_record! { struct Batch { folders: Vec<Folder>, entries: Vec<Entry>, count: i64 } }
bridge_record! { struct Query { version: i64 } }

const MODEL: &str = r#"RSH12 1 Files
V folders Folder id:number,name:string
V entries Entry id:number,folder:number
G version 1
G count 0
Q status ""
Q filter ""
M files folders,entries entries.folder=folders
N U folders filter
W L {item.name}
W B remove Delete
N U entries filter
W X {item.folder}
W B remove Delete
W A move version:version status Move
N B Replace
N B Add
S 1:0:0 2:0:1 3:0:2 4:0:3
T 0 2 replace version:version folders:folders,entries:entries,count:count status
C 0 3 add version:version entries status
"#;

fn registry() -> Bridge {
    let mut bridge = Bridge::default();
    bridge
        .register("replace", |q: Query| {
            let id = q.version;
            Ok(Batch {
                folders: vec![Folder {
                    id,
                    name: format!("Folder {id}"),
                }],
                entries: vec![Entry {
                    id,
                    folder: if id == 3 { 1 } else { id },
                }],
                count: id,
            })
        })
        .unwrap();
    bridge
        .register_insert("add", |id, q: Query| {
            Ok(Entry {
                id,
                folder: q.version,
            })
        })
        .unwrap();
    bridge
        .register_row_with("move", |mut entry: Entry, q: Query| {
            entry.folder = q.version;
            Ok(RowChange::Update(entry))
        })
        .unwrap();
    bridge
}

fn replace(ui: &mut Runtime, version: i64) {
    ui.set_many(&[("version", version)]).unwrap();
    ui.click(2).unwrap();
    ui.wait_host().unwrap();
}

fn check_pair(ui: &Runtime, id: u64) {
    for slot in [0, 1] {
        let rows = ui.tasks(slot).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, id);
    }
}

#[test]
fn proposed_references_are_checked_before_publishing_any_output() {
    let mut ui = Runtime::load(MODEL).unwrap();
    ui.install_bridge(registry()).unwrap();
    replace(&mut ui, 1);
    check_pair(&ui, 1);
    // Folder 1 only exists in the old snapshot.
    replace(&mut ui, 3);
    assert_eq!(
        ui.text("status"),
        Some("Error: referenced record does not exist")
    );
    assert_eq!(ui.value("count"), Some(1));
    check_pair(&ui, 1);
    assert!(ui.remove_task(0, 1).is_err());
    ui.request_row(1, 1, "move").unwrap();
    ui.wait_host().unwrap();
    assert!(ui.text("status").unwrap().contains("referenced"));
    ui.click(3).unwrap();
    ui.wait_host().unwrap();
    assert!(ui.text("status").unwrap().contains("referenced"));
    check_pair(&ui, 1);
    ui.set_many(&[("version", 1)]).unwrap();
    ui.click(3).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.tasks(1).unwrap()[1].id, 2);
    ui.remove_task(1, 1).unwrap();
    ui.remove_task(1, 2).unwrap();
    ui.remove_task(0, 1).unwrap();
}

#[test]
fn model_loader_rejects_invalid_members_relations_and_command_aliases() {
    for (from, to) in [
        ("RSH12", "RSH11"),
        ("M files", "M ../files"),
        ("M files", "P folders files\nM files"),
        ("folders,entries", "folders,folders,entries"),
        ("folders,entries", "entries"),
        ("folders,entries", "filter,entries"),
        ("entries.folder=folders", "folders.name=entries"),
        ("entries.folder=folders", "entries.id=folders"),
        ("entries.folder=folders", "entries.missing=folders"),
        (
            "entries.folder=folders",
            "entries.folder=folders entries.folder=entries",
        ),
        ("entries.folder=folders", "entries.folder=unknown"),
        ("count:count", "count:version"),
        ("count:count", "count:entries"),
    ] {
        assert!(Runtime::load(&MODEL.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn a_local_edit_invalidates_a_model_read_modify_write_reply() {
    bridge_record! { struct Rows { entries: Vec<Entry> } }
    let data = MODEL
        .replace("N B Add", "N B Add\nN B Clear")
        .replace("4:0:3", "4:0:3 5:0:4")
        + "T 0 4 clearRows entries:entries entries:entries status\n";
    let mut ui = Runtime::load(&data).unwrap();
    let mut bridge = registry();
    bridge
        .register("clearRows", |mut rows: Rows| {
            rows.entries.clear();
            Ok(rows)
        })
        .unwrap();
    ui.install_bridge(bridge).unwrap();
    replace(&mut ui, 1);
    ui.click(4).unwrap();
    ui.toggle_task(1, 1).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert!(ui.tasks(1).unwrap()[0].done);
    ui.click(4).unwrap();
    ui.wait_host().unwrap();
    assert!(ui.tasks(1).unwrap().is_empty());
    ui.remove_task(0, 1).unwrap();
}

#[cfg(feature = "sqlite")]
mod sqlite {
    use super::*;
    use rusqlite::Connection;
    use std::path::PathBuf;

    struct Temp(PathBuf);
    impl Temp {
        fn new(label: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("rsh-model-{label}-{}", std::process::id()));
            std::fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn open(&self) -> Runtime {
            let mut ui = Runtime::load_in(MODEL, &self.0).unwrap();
            ui.install_bridge(registry()).unwrap();
            ui
        }
        fn db(&self) -> Connection {
            Connection::open(self.0.join("files/app.model.sqlite3")).unwrap()
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn deferred_foreign_keys_allow_replacing_children_before_parents() {
        let root = Temp::new("foreign");
        let mut ui = root.open();
        replace(&mut ui, 1);
        replace(&mut ui, 2);
        check_pair(&ui, 2);
        ui.toggle_task(1, 2).unwrap();
        drop(ui);
        let ui = root.open();
        assert!(ui.tasks(1).unwrap()[0].done);
        check_pair(&ui, 2);
        drop(ui);
        let db = root.db();
        db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
        assert!(db.execute("DELETE FROM c1_folders", []).is_err());
        db.execute_batch("PRAGMA foreign_keys=OFF; DELETE FROM c1_folders")
            .unwrap();
        assert!(Runtime::load_in(MODEL, &root.0).is_err());
    }

    #[test]
    fn abort_on_second_table_rolls_back_first_table_metadata_and_signals() {
        let root = Temp::new("atomic");
        let mut ui = root.open();
        replace(&mut ui, 1);
        drop(ui);
        let db = root.db();
        db.execute_batch(
            "CREATE TRIGGER block BEFORE INSERT ON c1_folders
            WHEN EXISTS(SELECT 1 FROM c0_entries WHERE id=2)
            BEGIN SELECT RAISE(ABORT,'second table'); END;",
        )
        .unwrap();
        let mut ui = root.open();
        replace(&mut ui, 2);
        assert!(ui.text("status").unwrap().contains("cannot commit SQLite"));
        assert_eq!(ui.value("count"), Some(0));
        check_pair(&ui, 1);
        drop(ui);
        assert_eq!(
            db.query_row("SELECT sum(last_id) FROM metadata", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            2
        );
        check_pair(&root.open(), 1);
    }

    #[test]
    fn reordered_members_survive_reload_and_namespace_switch_discards_pending_work() {
        let root = Temp::new("reload");
        let mut ui = root.open();
        replace(&mut ui, 1);
        let reordered = MODEL
            .replace("folders,entries entries.", "entries,folders entries.")
            .replace("G version 1\n", "")
            .replace("V folders", "G version 1\nV folders");
        ui.reload(&reordered).unwrap();
        ui.toggle_task(1, 1).unwrap();
        assert_eq!(
            ui.reload(&MODEL.replace(" entries.folder=folders", "")),
            Err("persisted model members or relations changed")
        );
        ui.toggle_task(1, 1).unwrap();
        assert!(!ui.tasks(1).unwrap()[0].done);
        ui.toggle_task(1, 1).unwrap();
        ui.click(2).unwrap();
        ui.reload(&MODEL.replace("M files", "M work")).unwrap();
        ui.wait_host().unwrap();
        assert_eq!(ui.text("status"), Some("Discarded"));
        for slot in [0, 1] {
            assert!(ui.tasks(slot).unwrap().is_empty());
        }
        ui.reload(MODEL).unwrap();
        check_pair(&ui, 1);
        assert!(ui.tasks(1).unwrap()[0].done);
        drop(ui);
        assert!(Runtime::load_in(&MODEL.replace(" entries.folder=folders", ""), &root.0).is_err());
    }
}
