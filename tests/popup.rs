use rattle_native::{Overlay, Runtime};

const DATA: &str = r#"RSH17 1 Demo
G channel 1
G n 4
D doubled @1 * 2
F channel
K 1 menu
K 2 reset
K 3 help
K 4 add
N O select channel|One|Two|Three
N O dialog Clear|Clear entries?|Remove all entries.|Cancel|Clear
N O popover Help|Information|More text
N O tooltip Add|Add one
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 set n 0
A 0 3 add n 1"#;

#[test]
fn selection_is_tentative_and_only_publishes_on_accept() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.take_effects();
    let revision = ui.revision();
    ui.click_named("menu").unwrap();
    let popup = ui.popup().unwrap();
    assert_eq!((popup.slot, popup.focus, popup.count), (0, 1, 3));
    assert!(ui.focus_popup(3).is_err());
    ui.focus_popup(2).unwrap();
    assert!(ui.click_named("add").is_err());
    assert_eq!(ui.value("channel"), Some(1));
    ui.dismiss_popup();
    assert_eq!(ui.revision(), revision);
    assert!(ui.take_effects().is_empty());
    ui.click_named("menu").unwrap();
    ui.focus_popup(2).unwrap();
    ui.accept_popup().unwrap();
    assert!(ui.popup().is_none());
    assert_eq!(ui.value("doubled"), Some(4));
    assert_eq!(ui.take_effects()[0].value, 2);
    assert_eq!(ui.overlay(0).unwrap().label(), "Three");
    ui.set_many(&[("channel", -1)]).unwrap();
    assert!(matches!(
        ui.overlay(0),
        Some(Overlay::Select { selected: None, .. })
    ));
    ui.click(0).unwrap();
    assert_eq!(ui.popup().unwrap().focus, 0);
}

#[test]
fn confirmation_defaults_to_cancel_and_reload_discards_only_on_success() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.click_named("reset").unwrap();
    assert!(ui.popup().unwrap().modal);
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(4));
    ui.click_named("help").unwrap();
    assert_eq!(ui.popup().unwrap().count, 1);
    ui.accept_popup().unwrap();
    ui.click_named("add").unwrap();
    assert_eq!(ui.value("n"), Some(5));
    assert!(ui.popup().is_none());
    ui.click_named("reset").unwrap();
    ui.focus_popup(1).unwrap();
    assert!(ui.reload("bad").is_err());
    assert_eq!(ui.popup().unwrap().focus, 1);
    ui.reload(DATA).unwrap();
    assert!(ui.popup().is_none());
    assert!(ui.accept_popup().is_err());
    assert_eq!(ui.value("n"), Some(5));
    ui.click_named("reset").unwrap();
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(0));
    assert!(ui.accept_popup().is_err());
}

#[test]
fn failed_selection_does_not_replace_the_previous_label_or_value() {
    let mut ui = Runtime::load(&DATA.replace("@1 * 2", "5 / @1")).unwrap();
    ui.click(0).unwrap();
    ui.focus_popup(0).unwrap();
    assert!(ui.accept_popup().is_err());
    assert_eq!(ui.value("channel"), Some(1));
    assert_eq!(ui.overlay(0).unwrap().label(), "Two");
}

#[test]
fn forged_overlay_records_and_edges_fail_at_load_time() {
    for (from, to) in [
        ("RSH17", "RSH16"),
        ("One|Two", "One|  "),
        ("channel|", "doubled|"),
        ("channel|", "other|"),
        ("select channel|One|Two|Three", "select channel"),
        ("|Cancel|Clear", "|Clear"),
        ("popover Help", "invalid Help"),
        ("Help|Information", "Help|Information|More"),
        ("Add|Add one", "Add"),
        ("A 0 1", "A 0 0"),
        ("A 0 3", "A 0 2"),
        ("\nA 0 1 set n 0", ""),
    ] {
        assert!(Runtime::load(&DATA.replace(from, to)).is_err(), "{to}");
    }
    assert!(Runtime::load(&DATA.replace("One|Two|Three", &["o"; 33].join("|"))).is_err());
}

#[test]
fn overlay_roles_only_accept_their_supported_properties() {
    for role in ["option", "tooltip", "popup"] {
        let styled = DATA.replace(
            "K 1 menu",
            &format!("Y {role} bg=#234567 color=#FFFFFF\nK 1 menu"),
        );
        let ui = Runtime::load(&styled).unwrap();
        assert_eq!(ui.style(role).get("bg"), Some("#234567"));
        assert!(Runtime::load(&styled.replace("bg=#234567", "width=50")).is_err());
        assert_eq!(
            Runtime::load(&styled.replace("bg=", "border=")).is_ok(),
            role == "popup"
        );
    }
}

const MENUS: &str = r#"RSH19 1 Menus
G duration 25
G n 1
D inverse 10 / @2
K 1 choose
K 2 actions
K 3 add
K 4 clear
N O choices duration|Choose duration|45|Long|25|Medium|-3|Short
N Y Manage
N A Add
N F Clear
S 1:0:0 2:0:1 3:2:2 4:2:3
A 0 2 add n 1
A 0 3 set n 0"#;

#[test]
fn select_uses_stable_numeric_values_and_preserves_unmatched_state() {
    let mut ui = Runtime::load(MENUS).unwrap();
    ui.click(0).unwrap();
    assert_eq!(ui.popup().unwrap().focus, 1);
    ui.focus_popup(2).unwrap();
    assert_eq!(ui.value("duration"), Some(25));
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("duration"), Some(-3));
    ui.reload(&MENUS.replace("45|Long|25|Medium|-3|Short", "-3|Short|45|Long|25|Medium"))
        .unwrap();
    assert_eq!(ui.overlay(0).unwrap().label(), "Short");
    ui.click(0).unwrap();
    assert_eq!(ui.popup().unwrap().focus, 0);
    ui.dismiss_popup();
    ui.set_many(&[("duration", 99)]).unwrap();
    assert_eq!(ui.overlay(0).unwrap().label(), "Choose duration");
    ui.click(0).unwrap();
    ui.dismiss_popup();
    assert_eq!(ui.value("duration"), Some(99));
}

#[test]
fn only_accept_dispatches_menu_edges_and_failure_preserves_data() {
    let mut ui = Runtime::load(MENUS).unwrap();
    let revision = ui.revision();
    assert!(ui.click_named("add").is_err());
    ui.click_named("actions").unwrap();
    assert_eq!(ui.popup().unwrap().count, 2);
    assert!(ui.click_named("add").is_err());
    assert!(ui.focus_popup(2).is_err());
    ui.focus_popup(1).unwrap();
    assert!(ui.accept_popup().is_err());
    assert_eq!(ui.revision(), revision);
    assert_eq!(ui.value("n"), Some(1));
    ui.focus_popup(0).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(2));
    assert!(ui.accept_popup().is_err());
    ui.click(1).unwrap();
    assert!(ui.reload("bad").is_err());
    assert!(ui.popup().is_some());
    ui.reload(MENUS).unwrap();
    assert!(ui.popup().is_none());
}

#[test]
fn loader_rejects_bad_menu_structure_and_ambiguous_values() {
    for (from, to) in [
        ("RSH19", "RSH18"),
        ("25|Medium", "45|Medium"),
        ("45|Long", "Long"),
        ("-3|Short", "other|Short"),
        ("N A Add", "N F Add"),
        ("4:2:3", "4:0:3"),
        ("N A Add", "N B Add"),
        ("A 0 2", "A 0 1"),
        ("\nA 0 3 set n 0", ""),
        ("K 1 choose", "Y @add padding=8\nK 1 choose"),
    ] {
        assert!(
            Runtime::load(&MENUS.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
    assert!(Runtime::load("RSH19 1 Empty\nN Y Menu\nS 1:0:0").is_err());
}

#[test]
fn hidden_menu_actions_do_not_participate_in_enter_submission() {
    let mut ui = Runtime::load(
        r#"RSH19 1 Tasks
Q draft "Buy milk"
J tasks
N I draft
N Y Actions
N A Add
S 1:0:0 2:0:1 3:2:2
A 0 2 push tasks draft"#,
    )
    .unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("draft"), Some("Buy milk"));
    ui.click(1).unwrap();
    assert!(ui.edit(0, "blocked").is_err());
    assert!(ui.submit(0).is_err());
    ui.accept_popup().unwrap();
    assert_eq!(ui.text("draft"), Some(""));
}
