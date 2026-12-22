use rattle_native::Runtime;

const SEARCH: &str = r#"RSH21 1 Search
G project 20
G n 1
N O combo project|Choose|Search projects|No projects|10|Brand|20|Design system|40|Mobile design|90|台北工作室
N Q Actions|Search actions|No results
N A Add one
N A Add two
N A Clear
N O select project|One|Two
S 1:0:0 2:0:1 3:2:2 4:2:3 5:2:4 6:0:5
A 0 2 add n 1
A 0 3 add n 2
A 0 4 set n 0"#;

#[test]
fn combo_keeps_selection_until_accept_and_maps_unicode_results() {
    let mut ui = Runtime::load(SEARCH).unwrap();
    let rev = ui.revision();
    ui.click(0).unwrap();
    assert_eq!(ui.popup().unwrap().focus, 1);
    ui.search_popup("DESIGN").unwrap();
    assert_eq!(ui.popup().unwrap().count, 2);
    assert_eq!(ui.popup_source_index(0), Some(1));
    assert_eq!(ui.popup_source_index(1), Some(2));
    ui.focus_popup(1).unwrap();
    assert_eq!(ui.overlay(0).unwrap().label(), "Design system");
    ui.dismiss_popup();
    assert_eq!(ui.revision(), rev);
    assert_eq!(ui.popup_query(), None);
    ui.click(0).unwrap();
    assert_eq!(ui.popup_query(), Some(""));
    ui.search_popup("工作 台北").unwrap();
    assert_eq!(ui.popup_source_index(0), Some(3));
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("project"), Some(90));
    assert_eq!(ui.overlay(0).unwrap().label(), "台北工作室");
}

#[test]
fn command_search_is_transient_and_never_dispatches_a_hidden_action() {
    let mut ui = Runtime::load(SEARCH).unwrap();
    let rev = ui.revision();
    assert!(ui.click(3).is_err());
    ui.click(1).unwrap();
    assert!(ui.popup().unwrap().modal);
    ui.search_popup("missing").unwrap();
    assert_eq!(ui.popup().unwrap().count, 0);
    assert!(ui.accept_popup().is_err());
    assert!(ui.focus_popup(0).is_err());
    assert!(ui.click(4).is_err());
    ui.search_popup("  Two   ADD ").unwrap();
    assert!(ui.search_popup("a\nb").is_err());
    assert!(ui.search_popup(&"東".repeat(171)).is_err());
    assert_eq!(ui.popup_source_index(0), Some(1));
    assert_eq!(ui.popup_source_index(1), None);
    assert!(ui.reload("bad").is_err());
    assert_eq!(ui.popup_query(), Some("  Two   ADD "));
    assert_eq!(ui.revision(), rev);
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(3));
    assert!(ui.popup().is_none());
    ui.click(1).unwrap();
    ui.search_popup("clear").unwrap();
    ui.reload(SEARCH).unwrap();
    assert!(ui.popup_query().is_none());
    assert_eq!(ui.value("n"), Some(3));
    ui.click(5).unwrap();
    assert!(ui.search_popup("One").is_err());
}

#[test]
fn loader_validates_search_versions_bindings_fields_and_menu_edges() {
    for (from, to) in [
        ("RSH21", "RSH20"),
        ("combo project", "combo unknown"),
        ("40|Mobile", "20|Mobile"),
        ("|No projects|", "||"),
        ("|90|台北工作室", "|90"),
        ("N Q Actions", "N Q Actions|extra"),
        ("Actions|Search actions", "Actions| "),
        ("N A Add one", "N B Add one"),
        ("A 0 3 add n 2\n", ""),
    ] {
        assert!(Runtime::load(&SEARCH.replace(from, to)).is_err(), "{to}");
    }
    assert!(
        Runtime::load("RSH20 1 Old\nN Q Find|Search|Empty\nN A Go\nS 1:0:0 2:1:1\nE 0 1 0 . .")
            .is_err()
    );
}
