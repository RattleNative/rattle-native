use rattle_native::{Node, Runtime};
use std::sync::{Arc, Barrier};

const LOOKUP: &str = r#"RSH7 2 Lookup
Q query "Book"
Q result "old"
Q status "Idle"
G n 0
F result
F status
K 3 answer
K 5 count
K 4 edit
K 1 query
K 2 run
K 6 switch
N I query
N B Find
N L Result {result} / {status}
N I result
N B Count
N B Details
N B Back
S 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4 6:0:5
S 3:0:2 4:0:3 5:0:4 6:0:6
H 0 1 lookup query result status
A 0 4 add n 1
A 1 2 add n 1
E 0 5 1 M3:0 M4:0 M5:0 P6:0:6
E 1 3 0 P1:0:0 P2:0:1 M3:0 M4:0 M5:0 P6:0:5"#;

fn lookup() -> Runtime {
    let mut ui = Runtime::load(LOOKUP).unwrap();
    ui.register_host("lookup", |s| Ok(s.to_uppercase()))
        .unwrap();
    ui
}

#[test]
fn host_reply_updates_bindings_and_effects_in_one_commit_after_navigation() {
    let gate = Arc::new(Barrier::new(2));
    let mut ui = Runtime::load(LOOKUP).unwrap();
    let worker = gate.clone();
    ui.register_host("lookup", move |s| {
        worker.wait();
        Ok(format!("Found {s}"))
    })
    .unwrap();
    ui.take_text_effects();
    ui.edit(0, "書").unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("status"), Some("Working…"));
    assert_eq!(ui.take_text_effects()[0].value, "Working…");
    assert!(ui.host_pending());
    assert!(!ui.poll_host().unwrap());
    assert!(ui.click_named("run").is_err());
    ui.click_named("switch").unwrap();
    ui.click_named("count").unwrap();
    assert_eq!(ui.state(), 1);
    assert_eq!(ui.value("n"), Some(1));
    let revision = ui.revision();
    gate.wait();
    assert!(ui.wait_host().unwrap());
    assert!(!ui.wait_host().unwrap());
    assert!(!ui.host_pending());
    assert_eq!(ui.revision(), revision + 1);
    let labels: Vec<_> = ui
        .changed_labels_since(revision)
        .unwrap()
        .map(|x| x.node)
        .collect();
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0], &Node::Text("Result Found 書 / Ready".into()));
    assert!(matches!(labels[1], Node::Input{value, ..} if value == "Found 書"));
    let changes: Vec<_> = ui
        .take_text_effects()
        .into_iter()
        .map(|e| e.value)
        .collect();
    assert_eq!(changes, ["Found 書", "Ready"]);
}

#[test]
fn changing_any_bound_signal_invalidates_the_reply_even_after_undo() {
    let mut ui = lookup();
    ui.click_named("run").unwrap();
    ui.set_text("query", "Changed").unwrap();
    ui.set_text("query", "Book").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert_eq!(ui.text("result"), Some("old"));
    ui.click_named("run").unwrap();
    ui.edit(ui.slot("edit").unwrap(), "manual").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("result"), Some("manual"));
    ui.click_named("run").unwrap();
    ui.set_text("status", "Canceled").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Canceled"));
    assert_eq!(ui.text("result"), Some("manual"));
}

#[test]
fn reload_keeps_the_registry_and_only_accepts_compatible_replies() {
    let mut ui = lookup();
    ui.click_named("run").unwrap();
    assert!(ui.reload("invalid").is_err());
    ui.reload(&LOOKUP.replace("N B Find", "N B Search"))
        .unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("result"), Some("BOOK"));
    ui.set_text("query", "new").unwrap();
    ui.click_named("run").unwrap();
    ui.reload(&LOOKUP.replace("lookup query", "other query"))
        .unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("result"), Some("BOOK"));
    assert_eq!(ui.text("status"), Some("Discarded"));
    assert!(ui.click_named("run").is_err());
    ui.reload(LOOKUP).unwrap();
    ui.click_named("run").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("result"), Some("NEW"));
}

#[test]
fn failures_preserve_the_last_output_and_leave_the_worker_slot_reusable() {
    let mut ui = Runtime::load(LOOKUP).unwrap();
    assert!(ui.click_named("run").is_err());
    assert_eq!(ui.revision(), 0);
    assert!(ui.register_host("../bad", |_| Ok(String::new())).is_err());
    ui.register_host("lookup", |s| match s {
        "Book" => Err("Out of stock".into()),
        "newline" => Ok("a\nb".into()),
        "too big" => Ok("書".repeat(171)),
        "bad error" => Err("bad\nmessage".into()),
        "panic" => panic!("handler panic"),
        _ => Ok("ok".into()),
    })
    .unwrap();
    assert!(
        ui.register_host("lookup", |_| Ok("override".into()))
            .is_err()
    );
    for (input, expected) in [
        ("Book", "Error: Out of stock"),
        ("newline", "Error: invalid host result"),
        ("too big", "Error: invalid host result"),
        ("bad error", "Error: host command failed"),
        ("panic", "Error: host worker panicked"),
        ("retry", "Ready"),
    ] {
        ui.set_text("query", input).unwrap();
        ui.click_named("run").unwrap();
        ui.wait_host().unwrap();
        assert_eq!(ui.text("status"), Some(expected));
        assert_eq!(
            ui.text("result"),
            Some(if input == "retry" { "ok" } else { "old" })
        );
    }
}

#[test]
fn loader_rechecks_host_edges_and_enter_requires_one_target() {
    for (a, b) in [
        ("RSH7", "RSH6"),
        ("lookup", "a/b"),
        ("lookup", "2abc"),
        ("lookup query", "lookup n"),
        ("lookup query", "lookup unknown"),
        ("query result status", "query query status"),
        ("result status", "result result"),
        ("result status", "result status extra"),
        ("result status", "result"),
        ("H 0 1", "H 0 0"),
        ("H 0 1", "H 0 4"),
    ] {
        assert!(Runtime::load(&LOOKUP.replace(a, b)).is_err(), "{b}");
    }
    let mut ui =
        Runtime::load(&LOOKUP.replace("A 0 4 add n 1", "H 0 4 other query result status")).unwrap();
    ui.submit(0).unwrap();
    assert!(!ui.host_pending());
}
