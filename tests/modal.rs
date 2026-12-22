use rattle_native::Runtime;

const DATA: &str = r#"RSH18 1 Demo
Q draft ""
G n 2
D inverse 10 / @2
N I draft
N M Edit
N C
N B Clear
N K Close
N W Apply
N M Other
S 1:0:0 2:0:1 3:2:2 4:3:0 5:3:3 6:3:4 7:3:5 8:0:6 9:8:2 10:9:4
A 0 4 clear draft
A 0 6 add n -1"#;

#[test]
fn only_the_active_dialog_receives_control_events() {
    let mut ui = Runtime::load(DATA).unwrap();
    let revision = ui.revision();
    assert!(ui.edit(3, "hidden").is_err());
    assert!(ui.click(5).is_err());
    assert!(ui.click(6).is_err());
    ui.click(1).unwrap();
    assert_eq!(ui.dialog(), Some(1));
    assert_eq!(ui.dialog_owner(3), Some(1));
    assert_eq!(ui.dialog_owner(9), Some(7));
    assert!(ui.edit(0, "outside").is_err());
    assert!(ui.submit(0).is_err());
    assert!(ui.click(7).is_err());
    assert!(ui.click(9).is_err());
    ui.click(5).unwrap();
    assert_eq!(ui.revision(), revision);
    ui.click(1).unwrap();
    ui.edit(3, "inside").unwrap();
    ui.click(4).unwrap();
    assert_eq!(ui.dialog(), Some(1));
    assert_eq!(ui.text("draft"), Some(""));
    ui.edit(3, "live").unwrap();
    ui.dismiss_dialog();
    assert_eq!(ui.text("draft"), Some("live"));
    ui.click(7).unwrap();
    ui.click(9).unwrap();
    assert_eq!(ui.dialog(), None);
}

#[test]
fn failed_dispatch_and_invalid_reload_keep_the_form_open() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.click(1).unwrap();
    ui.click(6).unwrap();
    assert_eq!(ui.dialog(), None);
    ui.click(1).unwrap();
    let revision = ui.revision();
    assert!(ui.click(6).is_err());
    assert!(ui.reload("bad").is_err());
    assert_eq!(ui.dialog(), Some(1));
    assert_eq!(ui.value("n"), Some(1));
    assert_eq!(ui.revision(), revision);
    ui.reload(DATA).unwrap();
    assert_eq!(ui.dialog(), None);
}

#[test]
fn submit_only_finds_actions_in_the_same_layer() {
    let mut ui = Runtime::load(
        r#"RSH18 1 Submit
Q draft ""
J tasks
N I draft
N B Add
N M Edit
N C
N W Save
S 1:0:0 2:0:1 3:0:2 4:3:3 5:4:0 6:4:4
A 0 1 push tasks draft
A 0 5 push tasks draft"#,
    )
    .unwrap();
    ui.edit(0, "one").unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("draft"), Some(""));
    ui.click(2).unwrap();
    ui.edit(4, "two").unwrap();
    ui.submit(4).unwrap();
    assert_eq!(ui.text("draft"), Some(""));
    assert_eq!(ui.dialog(), None);
}

#[test]
fn invalid_modal_snapshots_and_edges_are_rejected() {
    for (from, to) in [
        ("RSH18", "RSH17"),
        ("N C", "N R"),
        ("N B Clear", "N O tooltip Clear|Clear draft"),
        ("10:9:4", "10:0:4"),
        ("10:9:4", "10:8:2"),
        (" 9:8:2 10:9:4", ""),
        (" 10:9:4", ""),
        ("A 0 6", "A 0 5"),
        ("\nA 0 6 add n -1", ""),
    ] {
        assert!(
            Runtime::load(&DATA.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}

const LAYERS: &str = r#"RSH20 1 Planner
Q name ""
G n 2
D inverse 10 / @2
N M Edit
N C
N I name
N O choices n|Choose|2|Two|5|Five|0|Zero
N Y Actions
N A Add
N F Clear
N K Close
N B Background
S 1:0:0 2:1:1 3:2:2 4:2:3 5:2:4 6:5:5 7:5:6 8:2:7 9:0:8
A 0 5 add n 1
A 0 6 set n 0
A 0 8 set n 1"#;

#[test]
fn nested_popups_only_release_their_own_input_scope() {
    let mut ui = Runtime::load(LAYERS).unwrap();
    let revision = ui.revision();
    assert!(!ui.dismiss_overlay());
    assert!(ui.click(3).is_err());
    assert!(ui.click(4).is_err());
    ui.click(0).unwrap();
    ui.click(3).unwrap();
    assert_eq!(ui.dialog(), Some(0));
    assert_eq!(ui.popup().unwrap().slot, 3);
    ui.focus_popup(1).unwrap();
    assert!(ui.click(8).is_err());
    assert!(ui.click(4).is_err());
    assert!(ui.click(7).is_err());
    assert!(ui.edit(2, "blocked").is_err());
    assert!(ui.dismiss_overlay());
    assert_eq!(ui.value("n"), Some(2));
    assert_eq!(ui.revision(), revision);
    assert!(ui.popup().is_none());
    assert!(ui.click(8).is_err());
    ui.edit(2, "live").unwrap();
    ui.click(3).unwrap();
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(5));
    ui.click(4).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.dialog(), Some(0));
    assert_eq!(ui.value("n"), Some(6));
    assert!(ui.click(5).is_err());
    assert!(ui.dismiss_overlay());
    assert_eq!(ui.dialog(), None);
    assert!(!ui.dismiss_overlay());
    ui.click(8).unwrap();
}

#[test]
fn nested_errors_reload_and_parent_dismissal_never_orphan_a_popup() {
    for slot in [3, 4] {
        let mut ui = Runtime::load(LAYERS).unwrap();
        ui.click(0).unwrap();
        ui.click(slot).unwrap();
        let last = ui.popup().unwrap().count - 1;
        ui.focus_popup(last).unwrap();
        assert!(ui.accept_popup().is_err());
        assert_eq!(ui.value("n"), Some(2));
        assert!(ui.reload("invalid").is_err());
        assert_eq!(ui.popup().unwrap().focus, last);
        assert_eq!(ui.dialog(), Some(0));
        ui.dismiss_dialog();
        assert!(ui.popup().is_none());
        assert!(ui.accept_popup().is_err());
        ui.click(0).unwrap();
        ui.click(slot).unwrap();
        ui.reload(LAYERS).unwrap();
        assert!(ui.dialog().is_none() && ui.popup().is_none());
    }
}

#[test]
fn nested_menu_permissions_are_versioned_and_checked_per_snapshot() {
    for (from, to) in [
        ("RSH20", "RSH19"),
        (
            "O choices n|Choose|2|Two|5|Five|0|Zero",
            "O popover Info|Title|Body",
        ),
        (
            "O choices n|Choose|2|Two|5|Five|0|Zero",
            "O dialog Reset|Title|Body|No|Yes",
        ),
        ("8:2:7", "8:5:7"),
    ] {
        assert!(Runtime::load(&LAYERS.replace(from, to)).is_err(), "{to}");
    }
    let legacy = "RSH18 1 Legacy\nG n 0\nN M Edit\nN C\nN O select n|One|Two\nS 1:0:0 2:1:1 3:2:2";
    assert!(Runtime::load(legacy).is_err());
    assert!(Runtime::load(&legacy.replace("RSH18", "RSH20")).is_ok());
}
