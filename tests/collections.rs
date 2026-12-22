use rattle_native::{Bridge, Cell, Runtime, bridge::Field, bridge_record};
use std::sync::Arc;

bridge_record! { struct Query { mode: i64 } }
bridge_record! { struct Book { id: i64, title: String, pages: i64 } }
bridge_record! { struct Shelf { books: Vec<Book>, count: i64 } }
bridge_record! { struct Selection { books: Vec<Book> } }
bridge_record! { struct Report { label: String } }

const DATA: &str = r#"RSH9 1 Books
V shelf Book id:number,title:string,pages:number
G mode 0
G total 0
Q query ""
Q label ""
Q status ""
N U shelf query
W X {item.title}
W L {item.id} / {item.pages} / {item.done}
W B remove Delete
N B Refresh
N B Summarize
N L {shelf.open} / {shelf.done}
S 1:0:0 2:0:1 3:0:2 4:0:3
T 0 1 read mode:mode books:shelf,count:total status
T 0 2 report books:shelf label:label status
"#;

fn registry() -> Bridge {
    let mut bridge = Bridge::default();
    bridge
        .register("read", |input: Query| {
            let rows = match input.mode {
                0 => vec![(41, "A", 1), (12, "A", 2), (33, "Third", 3)],
                1 => vec![(33, "Third", 3), (12, "A", 20), (41, "A", 1)],
                2 => vec![(12, "Revised", 20), (77, "Last", 4)],
                3 => vec![],
                4 => vec![(41, "same", 1), (41, "other", 2)],
                5 => vec![(0, "zero", 1)],
                6 => vec![(-1, "negative", 2)],
                7 => vec![(33, "bad\nrow", 3)],
                _ => vec![(1, "ok", 1), (2, "ok", 2), (3, "ok", 3), (4, "extra", 4)],
            };
            let books: Vec<Book> = rows
                .into_iter()
                .map(|(id, title, pages)| Book {
                    id,
                    title: title.into(),
                    pages,
                })
                .collect();
            Ok(Shelf {
                count: books.len() as i64,
                books,
            })
        })
        .unwrap();
    bridge
        .register("report", |input: Selection| {
            Ok(Report {
                label: input
                    .books
                    .iter()
                    .map(|b| format!("{}:{}:{}", b.id, b.title, b.pages))
                    .collect::<Vec<_>>()
                    .join(","),
            })
        })
        .unwrap();
    bridge
}

fn load() -> Runtime {
    let mut ui = Runtime::load_with_list_limit(DATA, None, 3).unwrap();
    ui.install_bridge(registry()).unwrap();
    refresh(&mut ui, 0);
    ui
}

fn refresh(ui: &mut Runtime, mode: i64) {
    ui.set_many(&[("mode", mode)]).unwrap();
    ui.click(1).unwrap();
    ui.wait_host().unwrap();
}

#[test]
fn moves_reuse_cells_and_numeric_edits_redraw_only_the_changed_row() {
    let mut ui = load();
    ui.toggle_task(0, 12).unwrap();
    let before = ui.list_view(0).unwrap().rows().to_vec();
    refresh(&mut ui, 1);
    let list = ui.list_view(0).unwrap();
    assert_eq!(list.position(41), Some(2));
    assert!(Arc::ptr_eq(&before[2], list.row(0).unwrap()));
    assert!(Arc::ptr_eq(&before[0], list.row(2).unwrap()));
    assert!(!Arc::ptr_eq(&before[1], list.row(1).unwrap()));
    assert_eq!(
        list.row(1).unwrap().cells[1],
        Cell::Text("12 / 20 / true".into())
    );
    assert_eq!(list.record(1).unwrap()["pages"], Field::Number(20));
    assert!(list.record(3).is_none());
    ui.set_text("query", "Third").unwrap();
    assert_eq!(ui.list_view(0).unwrap().len(), 1);
    refresh(&mut ui, 2);
    assert!(ui.list_view(0).unwrap().is_empty());
    ui.set_text("query", "VISED").unwrap();
    assert_eq!(ui.tasks(0).unwrap()[0].id, 12);
    assert!(ui.tasks(0).unwrap()[0].done);
    ui.set_text("query", "").unwrap();
    assert!(!ui.tasks(0).unwrap()[1].done);
    ui.remove_task(0, 12).unwrap();
    refresh(&mut ui, 2);
    assert!(!ui.tasks(0).unwrap()[0].done);
    refresh(&mut ui, 3);
    assert!(ui.tasks(0).unwrap().is_empty());
    assert_eq!(ui.value("total"), Some(0));
}

#[test]
fn worker_reads_complete_records_in_source_order_and_discards_stale_replies() {
    let mut ui = load();
    ui.set_text("query", "Third").unwrap();
    ui.click(2).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("label"), Some("41:A:1,12:A:2,33:Third:3"));
    ui.click(2).unwrap();
    ui.remove_task(0, 33).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    ui.click(2).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("label"), Some("41:A:1,12:A:2"));
    ui.set_text("query", "").unwrap();
    ui.click(1).unwrap();
    ui.toggle_task(0, 12).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert_eq!(ui.tasks(0).unwrap().len(), 2);
}

#[test]
fn invalid_ids_text_and_capacity_preserve_previous_rows_counts_and_checks() {
    let mut ui = load();
    ui.toggle_task(0, 41).unwrap();
    let row = ui.list_view(0).unwrap().row(0).unwrap().clone();
    for mode in 4..=8 {
        refresh(&mut ui, mode);
        assert!(ui.text("status").unwrap().starts_with("Error:"));
        assert_eq!(ui.value("total"), Some(3));
        assert!(Arc::ptr_eq(&row, ui.list_view(0).unwrap().row(0).unwrap()));
        assert!(ui.tasks(0).unwrap()[0].done);
    }
}

#[test]
fn loader_and_live_registry_check_columns_and_guard_reload() {
    let mut ui = load();
    for (from, to) in [
        ("RSH9", "RSH8"),
        ("id:number", "id:string"),
        ("id:number", "other:number"),
        ("title:string", "title:list"),
        ("title:string", "title:string,title:string"),
        ("title:string", "title:string,done:string"),
        ("item.pages", "item.unknown"),
        ("N U shelf query", "P shelf library\nN U shelf query"),
        (
            "T 0 1 read mode:mode books:shelf,count:total status",
            "A 0 1 push shelf query",
        ),
    ] {
        assert!(Runtime::load(&DATA.replace(from, to)).is_err(), "{to}");
    }
    for (from, to) in [
        ("Book id", "Article id"),
        ("pages:number", "pages:string"),
        ("pages:number", "pages:number,year:number"),
    ] {
        let input = DATA.replace(from, to);
        assert!(
            Runtime::load(&input)
                .unwrap()
                .install_bridge(registry())
                .is_err()
        );
        assert!(ui.reload(&input).is_err());
    }
    ui.toggle_task(0, 41).unwrap();
    ui.reload(&DATA.replace("title:string,pages:number", "pages:number,title:string"))
        .unwrap();
    assert!(ui.tasks(0).unwrap()[0].done);
    assert_eq!(
        ui.list_view(0).unwrap().record(1).unwrap()["pages"],
        Field::Number(2)
    );
}

#[test]
fn row_registrations_require_scalar_fields_and_an_integer_id() {
    bridge_record! { struct NoKey { name: String } }
    bridge_record! { struct Invalid { rows: Vec<NoKey> } }
    bridge_record! { struct Nested { id: i64, tags: Vec<String> } }
    bridge_record! { struct TooDeep { rows: Vec<Nested> } }
    let mut bridge = registry();
    assert!(bridge.register("missing", |v: Invalid| Ok(v)).is_err());
    assert!(bridge.register("nested", |v: TooDeep| Ok(v)).is_err());
    let ts = bridge.typescript().unwrap();
    assert_eq!(ts.matches("interface Book ").count(), 1);
    assert_eq!(ts.matches("function collection(").count(), 1);
    assert!(ts.contains("readonly books: readonly Book[];"));
}

#[test]
fn filtered_snapshots_match_a_full_scan_across_pages_and_bulk_replacements() {
    let mut bridge = Bridge::default();
    bridge
        .register("read", |input: Query| {
            let mut books: Vec<_> = (1..=512)
                .filter(|id| input.mode != 2 || id % 3 != 0)
                .map(|id| Book {
                    id,
                    title: if (id % 29 == 0) ^ (input.mode == 1 && matches!(id, 29 | 65)) {
                        format!("圖書館 {id}")
                    } else {
                        format!("Book {id}")
                    },
                    pages: id * 10,
                })
                .collect();
            if input.mode != 0 {
                books.reverse();
            }
            Ok(Shelf {
                count: books.len() as i64,
                books,
            })
        })
        .unwrap();
    bridge
        .register("report", |_: Selection| {
            Ok(Report {
                label: String::new(),
            })
        })
        .unwrap();
    let mut ui = Runtime::load_with_list_limit(DATA, None, 512).unwrap();
    ui.install_bridge(bridge).unwrap();
    ui.set_text("query", "圖書館").unwrap();
    for mode in [0, 1, 2, 0] {
        refresh(&mut ui, mode);
        assert_eq!(ui.text("status"), Some("Ready"));
        let mut expected: Vec<_> = (1..=512)
            .filter(|id| id % 29 == 0 && (mode != 2 || id % 3 != 0))
            .collect();
        if mode == 1 {
            expected.retain(|&id| id != 29);
            expected.push(65);
            expected.sort_unstable();
        }
        if mode != 0 {
            expected.reverse();
        }
        let view = ui.list_view(0).unwrap();
        assert_eq!(view.tasks().map(|t| t.id).collect::<Vec<_>>(), expected);
        for (index, id) in expected.into_iter().enumerate() {
            assert_eq!(view.position(id), Some(index));
            assert_eq!(
                view.record(index).unwrap()["pages"],
                Field::Number(id as i64 * 10)
            );
        }
    }
}

bridge_record! { struct Rename { title: String } }

fn row_bundle() -> String {
    DATA.replace("RSH9", "RSH10")
        .replace("W B remove Delete", "W B remove Delete\nW B up Up\nW A rename title:label status Rename\nW A discard - status Discard")
        .replace("S 1:0:0 2:0:1 3:0:2 4:0:3","N U shelf -\nW L {item.title}\nS 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4")
}

fn row_registry() -> Bridge {
    let mut bridge = registry();
    bridge
        .register_row_with("rename", |mut book: Book, input: Rename| {
            match input.title.as_str() {
                "bad id" => book.id = 41,
                "invalid" => book.title = "bad\nvalue".into(),
                "panic" => panic!("row worker failed"),
                "" => return Err("empty title".into()),
                _ => book.title = input.title,
            }
            Ok(rattle_native::RowChange::Update(book))
        })
        .unwrap();
    bridge
        .register_row("discard", |_: Book| Ok(rattle_native::RowChange::Remove))
        .unwrap();
    bridge
}

fn load_actions() -> Runtime {
    let mut ui = Runtime::load(&row_bundle()).unwrap();
    ui.install_bridge(row_registry()).unwrap();
    refresh(&mut ui, 0);
    ui
}

#[test]
fn row_reply_follows_id_across_moves_and_changes_only_its_own_cached_cells() {
    let mut ui = load_actions();
    let before = ui.list_view(0).unwrap().rows().to_vec();
    ui.set_text("label", "Edited").unwrap();
    ui.request_row(0, 12, "rename").unwrap();
    assert_eq!(ui.text("status"), Some("Working…"));
    assert!(ui.request_row(0, 41, "discard").is_err());
    assert!(ui.click(1).is_err());
    ui.list_action(0, 12, rattle_native::ListAction::Up)
        .unwrap();
    ui.toggle_task(0, 12).unwrap();
    let revision = ui.revision();
    ui.wait_host().unwrap();
    assert_eq!(ui.revision(), revision + 1);
    assert_eq!(ui.text("status"), Some("Ready"));
    let list = ui.list_view(0).unwrap();
    assert_eq!(list.position(12), Some(0));
    assert!(list.row(0).unwrap().task.done);
    assert_eq!(
        list.record(0).unwrap()["title"],
        Field::Text("Edited".into())
    );
    assert!(Arc::ptr_eq(list.row(1).unwrap(), &before[0]));
    assert!(Arc::ptr_eq(list.row(2).unwrap(), &before[2]));
    assert_eq!(
        ui.list_view(4).unwrap().row(0).unwrap().cells,
        [Cell::Text("Edited".into())]
    );
    ui.request_row(0, 12, "discard").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.tasks(0).unwrap().len(), 2);
    assert!(Arc::ptr_eq(
        ui.list_view(0).unwrap().row(0).unwrap(),
        &before[0]
    ));
    assert!(ui.list_view(4).unwrap().position(12).is_none());
}

#[test]
fn row_commands_require_visible_targets_and_refilter_every_view_on_reply() {
    let mut ui = load_actions();
    assert!(ui.request_row(0, 99, "rename").is_err());
    assert!(ui.request_row(0, 12, "unknown").is_err());
    assert!(ui.request_row(4, 12, "rename").is_err());
    ui.set_text("query", "Third").unwrap();
    assert!(ui.request_row(0, 12, "discard").is_err());
    ui.set_text("label", "Rust").unwrap();
    ui.request_row(0, 33, "rename").unwrap();
    ui.wait_host().unwrap();
    assert!(ui.tasks(0).unwrap().is_empty());
    assert_eq!(ui.tasks(4).unwrap()[2].text, "Rust");
    ui.set_text("query", "Rust").unwrap();
    ui.request_row(0, 33, "rename").unwrap();
    ui.set_text("query", "missing").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    ui.set_text("query", "").unwrap();
    ui.set_text("label", "Visible").unwrap();
    ui.request_row(0, 12, "rename").unwrap();
    ui.set_text("query", "visible").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.tasks(0).unwrap()[0].id, 12);
}

#[test]
fn row_failures_cannot_change_identity_or_corrupt_siblings() {
    let mut ui = load_actions();
    let rows = ui.list_view(0).unwrap().rows().to_vec();
    for title in ["bad id", "invalid", "panic", ""] {
        ui.set_text("label", title).unwrap();
        ui.request_row(0, 12, "rename").unwrap();
        ui.wait_host().unwrap();
        assert!(ui.text("status").unwrap().starts_with("Error:"));
        for (a, b) in rows.iter().zip(ui.list_view(0).unwrap().rows()) {
            assert!(Arc::ptr_eq(a, b));
        }
    }
}

#[test]
fn removed_rows_changed_inputs_and_replaced_actions_discard_old_replies() {
    let mut ui = load_actions();
    ui.set_text("label", "Renamed").unwrap();
    ui.request_row(0, 12, "rename").unwrap();
    ui.set_text("label", "edited").unwrap();
    ui.set_text("label", "Renamed").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    ui.request_row(0, 12, "rename").unwrap();
    ui.remove_task(0, 12).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert_eq!(ui.tasks(0).unwrap().len(), 2);
    ui.request_row(0, 33, "rename").unwrap();
    ui.reload(&row_bundle().replace("status Rename", "status Edit"))
        .unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.tasks(0).unwrap()[1].text, "Renamed");
    ui.request_row(0, 33, "discard").unwrap();
    ui.reload(&row_bundle().replace("W A discard - status Discard\n", ""))
        .unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert_eq!(ui.tasks(0).unwrap().len(), 2);
}

#[test]
fn row_actions_reject_forged_bundles_and_mismatched_registry_entries() {
    let data = row_bundle();
    let mut bridge = row_registry();
    assert!(
        bridge
            .register_row("up", |_: Book| Ok(rattle_native::RowChange::Remove))
            .is_err()
    );
    assert!(
        bridge
            .register_row("read", |_: Book| Ok(rattle_native::RowChange::Remove))
            .is_err()
    );
    assert!(
        bridge
            .register_row("discard", |_: Book| Ok(rattle_native::RowChange::Remove))
            .is_err()
    );
    let types = bridge.typescript().unwrap();
    assert!(types.contains("id: RowId<Records.Book>, input: Inputs<Records.Rename>"));
    for (from, to) in [
        ("RSH10", "RSH9"),
        ("A rename", "A up"),
        ("A rename", "A discard"),
        ("title:label", "title:status"),
        ("title:label", "title:shelf"),
        ("title:label", "title:missing"),
        ("status Rename", "mode Rename"),
        ("status Rename", "status"),
        ("W A rename", "W A bad-key"),
    ] {
        assert!(Runtime::load(&data.replace(from, to)).is_err(), "{to}");
    }
    let mut ui = load_actions();
    for (from, to) in [
        ("A rename", "A missing"),
        ("title:label", "title:mode"),
        ("title:label", "name:label"),
        ("title:label", "-"),
        ("discard -", "discard title:label"),
    ] {
        let bad = data.replace(from, to);
        assert!(
            Runtime::load(&bad)
                .unwrap()
                .install_bridge(row_registry())
                .is_err()
        );
        assert!(ui.reload(&bad).is_err());
    }
    assert!(ui.install_bridge(registry()).is_err());
    ui.request_row(0, 12, "discard").unwrap();
    ui.wait_host().unwrap();
    assert!(ui.list_view(0).unwrap().position(12).is_none());
}
