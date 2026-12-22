use rattle_native::{Bridge, Runtime, bridge_record};

bridge_record! {
    struct Lookup { query: String, limit: i64, books: Vec<String> }
}
bridge_record! {
    struct Reply { total: i64, summary: String, rows: Vec<String> }
}

fn bridge() -> Bridge {
    let mut bridge = Bridge::default();
    bridge
        .register("lookup", |arg: Lookup| {
            let mut rows = arg.books;
            rows.push(arg.query.clone());
            let total = match arg.query.as_str() {
                "overflow" => i64::MAX,
                "invalid" => {
                    rows.push("a\nb".into());
                    0
                }
                "empty" => {
                    rows.clear();
                    0
                }
                "large" => {
                    rows.resize(4, "extra".into());
                    4
                }
                _ => rows.len() as i64,
            };
            Ok(Reply {
                total,
                summary: format!("{} / {}", arg.query, arg.limit),
                rows,
            })
        })
        .unwrap();
    bridge
}

const DATA: &str = r#"RSH8 1 Typed
Q query "first"
G size 3
J source
Q draft "library"
G count 1
D doubled @5 * 2
Q label "unchanged"
J items
Q status "Idle"
F count
F label
F status
P items typed
K 4 add
K 1 input
K 3 rows
K 2 run
N I query
N B Fetch
N U items -
W X {item.text}
N B Add
N L {label} / {doubled} / {status}
S 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4
T 0 1 lookup query:query,limit:size,books:source rows:items,summary:label,total:count status
A 0 3 push source draft
"#;

fn run(ui: &mut Runtime, text: &str) {
    ui.set_text("query", text).unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("status"), Some("Working…"));
    ui.wait_host().unwrap();
}

#[test]
fn commits_list_strings_counts_and_dependents_once() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.install_bridge(bridge()).unwrap();
    ui.click_named("add").unwrap();
    ui.take_effects();
    ui.take_text_effects();
    ui.click_named("run").unwrap();
    let revision = ui.revision();
    ui.wait_host().unwrap();
    assert_eq!(ui.revision(), revision + 1);
    assert_eq!(ui.value("doubled"), Some(4));
    assert_eq!(ui.text("label"), Some("first / 3"));
    assert_eq!(ui.text("status"), Some("Ready"));
    assert_eq!(
        ui.tasks(2)
            .unwrap()
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>(),
        ["library", "first"]
    );
    assert_eq!(ui.take_effects()[0].value, 2);
    assert_eq!(
        ui.take_text_effects()
            .into_iter()
            .map(|e| e.value)
            .collect::<Vec<_>>(),
        ["Working…", "first / 3", "Ready"]
    );
    run(&mut ui, "empty");
    assert!(ui.tasks(2).unwrap().is_empty());
    assert_eq!(ui.value("doubled"), Some(0));
}

#[test]
fn failure_preserves_all_outputs_and_the_next_id_including_on_disk() {
    let root = std::env::temp_dir().join(format!("rsh-typed-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut ui = Runtime::load_with_list_limit(DATA, Some(&root), 3).unwrap();
    ui.install_bridge(bridge()).unwrap();
    run(&mut ui, "ok");
    assert_eq!(ui.tasks(2).unwrap()[0].id, 1);
    let file = root.join("typed/items.rshdata");
    let snapshot = std::fs::read(&file).unwrap();
    ui.take_effects();
    for arg in ["overflow", "invalid", "large"] {
        run(&mut ui, arg);
        assert!(ui.text("status").unwrap().starts_with("Error: "), "{arg}");
        assert_eq!(ui.text("label"), Some("ok / 3"));
        assert_eq!(ui.value("count"), Some(1));
        assert_eq!(ui.value("doubled"), Some(2));
        assert_eq!(ui.tasks(2).unwrap()[0].text, "ok");
        assert!(ui.take_effects().is_empty());
        assert_eq!(std::fs::read(&file).unwrap(), snapshot);
    }
    // Block creation of the synchronous snapshot, even when running as root.
    let blocked = file.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::create_dir(&blocked).unwrap();
    ui.click_named("add").unwrap();
    run(&mut ui, "blocked");
    assert_eq!(
        ui.text("status"),
        Some("Error: cannot create list snapshot")
    );
    assert_eq!(ui.text("label"), Some("ok / 3"));
    assert_eq!(ui.value("count"), Some(1));
    assert_eq!(ui.value("doubled"), Some(2));
    assert_eq!(ui.tasks(2).unwrap().len(), 1);
    assert_eq!(ui.tasks(2).unwrap()[0].text, "ok");
    assert!(ui.take_effects().is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), snapshot);
    std::fs::remove_dir(blocked).unwrap();
    run(&mut ui, "next");
    // ID 2 belongs to the source list. Only the successful reply allocates 3 and 4.
    assert_eq!(ui.tasks(2).unwrap()[0].id, 3);
    assert_eq!(ui.tasks(2).unwrap()[1].id, 4);
    drop(ui);
    let mut reopened = Runtime::load_in(DATA, &root).unwrap();
    reopened.install_bridge(bridge()).unwrap();
    assert_eq!(reopened.tasks(2).unwrap()[1].text, "next");
    run(&mut reopened, "again");
    assert_eq!(reopened.tasks(2).unwrap()[0].id, 5);
    drop(reopened);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejects_wrong_schemas_before_replacing_the_ui_or_registry() {
    let mut ui = Runtime::load(DATA).unwrap();
    assert!(ui.click_named("run").is_err());
    ui.install_bridge(bridge()).unwrap();
    assert!(ui.install_bridge(Bridge::default()).is_err());
    for (from, to) in [
        ("lookup query", "unknown query"),
        ("query:query", "term:query"),
        ("total:count", "missing:count"),
        ("limit:size", "limit:draft"),
        ("rows:items", "rows:draft"),
        ("summary:label,", ""),
    ] {
        let changed = DATA.replace(from, to);
        assert!(
            Runtime::load(&changed)
                .unwrap()
                .install_bridge(bridge())
                .is_err(),
            "{to}"
        );
        assert!(ui.reload(&changed).is_err(), "{to}");
    }
    assert_eq!(ui.revision(), 0);
    run(&mut ui, "valid");
    assert_eq!(ui.text("label"), Some("valid / 3"));
}

#[test]
fn loader_rechecks_binding_syntax_types_and_distinct_signals() {
    for (from, to) in [
        ("RSH8", "RSH7"),
        ("query:query", "query"),
        ("query:query", "query:status"),
        ("query:query", "query:missing"),
        ("limit:size", "query:size"),
        ("limit:size", "limit:count"),
        ("total:count", "total:doubled"),
        ("total:count", "total:label"),
        ("count status", "count size"),
        ("rows:items", "wrong-field:items"),
    ] {
        assert!(Runtime::load(&DATA.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn edits_invalidate_stale_typed_results_and_compatible_reloads_preserve_them() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.install_bridge(bridge()).unwrap();
    ui.click_named("run").unwrap();
    assert!(ui.install_bridge(bridge()).is_err());
    ui.click_named("add").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert!(ui.tasks(2).unwrap().is_empty());
    ui.click_named("run").unwrap();
    ui.reload(&DATA.replace("query:query,limit:size", "limit:size,query:query"))
        .unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    ui.click_named("run").unwrap();
    ui.toggle_task(2, 2).unwrap();
    ui.wait_host().unwrap();
    assert!(ui.tasks(2).unwrap()[0].done);
    assert_eq!(ui.text("status"), Some("Discarded"));
    ui.click_named("run").unwrap();
    ui.set_many(&[("size", 4)]).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
}

#[test]
fn generated_overloads_are_deterministic_and_reuse_record_declarations() {
    let mut bridge = bridge();
    bridge.register("copy", |v: Lookup| Ok(v)).unwrap();
    assert!(bridge.register("lookup", |v: Lookup| Ok(v)).is_err());
    assert!(bridge.register("not-valid", |v: Lookup| Ok(v)).is_err());
    let ts = bridge.typescript().unwrap();
    assert_eq!(ts.matches("interface Lookup ").count(), 1);
    assert_eq!(ts.matches("function request(").count(), 2);
    assert!(ts.contains("readonly books: readonly string[];"));
    assert!(ts.contains("input: Inputs<Records.Lookup>, output: Outputs<Records.Reply>"));
    assert_eq!(ts, bridge.typescript().unwrap());
}

#[test]
fn declarations_reject_conflicting_record_names_across_modules() {
    mod other {
        rattle_native::bridge_record! {
            pub struct Lookup { id: i64 }
        }
    }
    let mut bridge = bridge();
    bridge.register("other", |v: other::Lookup| Ok(v)).unwrap();
    assert_eq!(
        bridge.typescript().unwrap_err(),
        "conflicting bridge record names"
    );
}
