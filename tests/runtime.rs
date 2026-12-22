use rattle_native::{Node, Runtime};

const FLOW: &str = "RSH1 2 範例
N T Hello
N B Go
N B Back
S 0 1
S 2
E 0 1 1 2
E 1 0 0 0 1
";

#[test]
fn reloads_the_correct_actions_after_resize() {
    let mut ui = Runtime::load(FLOW).unwrap();
    assert_eq!(ui.title(), "範例");
    for _ in 0..100 {
        ui.click(1).unwrap();
        assert_eq!(
            ui.nodes().collect::<Vec<_>>(),
            [&Node::Button("Back".into())]
        );
        ui.click(0).unwrap();
        assert_eq!(ui.nodes().count(), 2);
    }
}

#[test]
fn invalid_input_leaves_state_untouched() {
    let mut ui = Runtime::load(FLOW).unwrap();
    assert!(ui.click(0).is_err());
    assert!(ui.click(usize::MAX).is_err());
    assert_eq!(ui.state(), 0);
    assert_eq!(ui.nodes().next(), Some(&Node::Text("Hello".into())));
}

#[test]
fn validates_all_edges_and_nodes_before_loading() {
    for broken in [
        FLOW.replace("RSH1", "RSH2"),
        FLOW.replace("S 2", "S 12"),
        FLOW.replace("N T", "N X"),
        FLOW.replace("N T Hello", "N V 1"),
        FLOW.replace("E 0 1 1 2", "E 0 1 1 ."),
        FLOW.replace("E 1 0 0 0 1", "E 1 0 0 0 ."),
        FLOW.replace("E 1 0 0 0 1", "E 1 0 0 0"),
        FLOW.replace("E 1 0 0 0 1\n", ""),
        FLOW.replace("E 0 1", "E 0 0"),
        FLOW.replace("E 1 0", "E 2 0"),
        FLOW.replace("E 0 1 1", "E 0 1 2"),
        format!("{FLOW}E 0 1 1 2\n"),
        "RSH1 1 Bad\nN T Too many\nS".to_owned() + &" 0".repeat(65),
        "x".repeat(rattle_native::MAX_BYTES + 1),
    ] {
        assert!(Runtime::load(&broken).is_err());
    }
}

#[test]
fn legacy_flat_bundle_remains_readable() {
    let mut ui = Runtime::load(&FLOW.replace("RSH1", "PSH1")).unwrap();
    ui.click(1).unwrap();
    ui.click(0).unwrap();
    assert_eq!(ui.state(), 0);
}

#[test]
fn loader_rejects_malformed_preorder_and_keys() {
    let header = "RSH2 1 Tree\nN C\nN T Label\n";
    for view in [
        "0:0:1",             // root used as a key
        "1:0:0 1:1:1",       // duplicate
        "1:0:1 2:1:1",       // leaf parent
        "1:2:0 2:1:0",       // cycle
        "1:0:0 2:0:0 3:1:1", // re-enter a closed subtree
        "1:0:0 2:99:1",
        "1:0:3",
        "1:0:0:0",
    ] {
        assert!(
            Runtime::load(&format!("{header}S {view}\n")).is_err(),
            "{view}"
        );
    }
    let mut deep = format!("{header}S");
    for i in 1..=17 {
        deep.push_str(&format!(" {i}:{}:0", i - 1));
    }
    assert!(Runtime::load(&deep).is_err());
    for names in ["K 1 x\nK 2 x", "K 1 x\nK 1 y", "K 0 x", "K 3 y", "K 2 ?"] {
        let bad = format!("RSH2 1 Bad\n{names}\nN T Item\nS 1:0:0 2:0:0");
        assert!(Runtime::load(&bad).is_err());
    }
    assert!(Runtime::load("RSH2 2 Bad\nN C\nN T Item\nS 1:0:0\nS 1:0:1").is_err());
}

#[test]
fn loader_rejects_forged_moves_and_redundant_puts() {
    let valid = "RSH2 2 Swap\nN R\nN B Flip\nN T Title\nS 1:0:0 2:1:1 3:1:2\nS 1:0:0 3:1:2 2:1:1\nE 0 1 1 . M3:1 M2:1\nE 1 2 0 . M2:1 M3:1";
    assert!(Runtime::load(valid).is_ok());
    for op in [
        "M9:1", "M3:0", "M2:1", ".", "P3:1:2", "P3:1:9", "M3", "M3:1:2", "3",
    ] {
        let bad = valid.replacen("M3:1", op, 1);
        assert!(Runtime::load(&bad).is_err(), "{op}");
    }
}

#[test]
fn invalid_batch_does_not_publish_partial_values_or_effects() {
    let data = "RSH3 1 Atomic
G x 2
G y 5
D doubled @1 * 2
D quotient @3 / @2
F doubled
F quotient
N L {x} {doubled} {quotient}
N B Zero denominator
S 1:0:0 2:0:1
A 0 1 set y 0";
    let mut ui = Runtime::load(data).unwrap();
    ui.set_many(&[("x", 10)]).unwrap();
    assert!(ui.set_many(&[("x", 11), ("y", 0)]).is_err());
    assert!(ui.set_many(&[("x", 11), ("doubled", 3)]).is_err());
    assert!(ui.set_many(&[("x", 11), ("absent", 1)]).is_err());
    assert!(ui.set_many(&[("x", i64::MAX)]).is_err());
    assert!(ui.click(1).is_err());
    assert_eq!(ui.value("x"), Some(10));
    assert_eq!(ui.value("y"), Some(5));
    assert_eq!(ui.nodes().next(), Some(&Node::Text("10 20 4".into())));
    let events = ui.take_effects();
    assert_eq!(
        events.iter().map(|e| e.value).collect::<Vec<_>>(),
        [4, 0, 20, 4]
    );
    assert!(ui.take_effects().is_empty());
    ui.set_many(&[("x", 2), ("y", 2)]).unwrap();
    assert_eq!(ui.value("quotient"), Some(2));
}

#[test]
fn overflowing_signal_action_is_atomic() {
    let mut ui = Runtime::load(
        "RSH3 1 Counter\nG n 9223372036854775807\nF n\nN B More\nS 1:0:0\nA 0 0 add n 1",
    )
    .unwrap();
    ui.take_effects();
    assert!(ui.click(0).is_err());
    assert_eq!(ui.value("n"), Some(i64::MAX));
    assert!(ui.take_effects().is_empty());
}

#[test]
fn loader_rechecks_reactive_programs_and_event_targets() {
    let valid =
        "RSH3 1 Test\nG n 1\nD x @1 + 1\nF x\nN L {x}\nN B Push\nS 1:0:0 2:0:1\nA 0 1 add n 1";
    assert!(Runtime::load(valid).is_ok());
    for (from, to) in [
        ("@1", "@0"),
        ("@1", "@2"),
        ("@1", "@3"),
        ("@1", "@-1"),
        ("+ 1", "/ 0"),
        ("+ 1", "^ 1"),
        ("D x", "D n"),
        ("F x", "F missing"),
        ("F x", "F x\nF x"),
        ("{x}", "{n"),
        ("{x}", "{foo}"),
        ("add n", "add x"),
        ("add n", "add bad"),
        ("add n", "run n"),
        ("add n 1", "set n 1 extra"),
        ("A 0 1", "A 0 0"),
        ("RSH3", "RSH2"),
    ] {
        assert!(
            Runtime::load(&valid.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
    assert!(Runtime::load(&format!("{valid}\nE 0 1 0 . .")).is_err());
    assert!(Runtime::load(&format!("{valid}\nA 0 1 add n 1")).is_err());
}

const FORM: &str = r#"RSH4 1 Draft
Q s "hello"
J list
G n 2
D total @3 + 1
F s
N I s Type here
N H list s
N B Add
N L {list.open} {s}
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 2 push list s"#;

#[test]
fn loader_enforces_string_types_and_bundle_versions() {
    assert!(Runtime::load(FORM).is_ok());
    for (from, to) in [
        ("RSH4", "RSH3"),
        ("Q s \"hello\"", "Q s hello"),
        ("Q s", "Q n"),
        ("@3", "@1"),
        ("@3", "@2"),
        ("F s", "F list"),
        ("I s Type here", "D s"),
        ("I s", "I n"),
        ("H list s", "H list n"),
        ("H list s", "H n s"),
        ("list.open", "list.broken"),
        ("list.open", "s.open"),
        ("list.open", "list"),
        ("push list s", "push list n"),
        ("push list s", "push s list"),
        ("push list s", "set s 1"),
        ("push list s", "clear list"),
        ("push list s", "clear s extra"),
    ] {
        assert!(
            Runtime::load(&FORM.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn invalid_edits_are_atomic_and_limits_count_utf8_bytes() {
    let mut ui = Runtime::load(FORM).unwrap();
    ui.take_text_effects();
    let limit = "🦀".repeat(128);
    ui.edit(0, &limit).unwrap();
    assert!(ui.edit(0, &format!("{limit}!")).is_err());
    assert!(ui.edit(0, "a\nb").is_err());
    assert!(ui.edit(0, "a\0b").is_err());
    assert!(ui.edit(2, "hi").is_err());
    assert!(ui.set_text("n", "0").is_err());
    assert!(ui.set_many(&[("n", 5), ("s", 2)]).is_err());
    assert_eq!(ui.text("s"), Some(limit.as_str()));
    assert_eq!(ui.value("n"), Some(2));
    assert_eq!(ui.take_text_effects().len(), 1);
}

#[test]
fn full_list_does_not_consume_draft_or_publish_a_clear() {
    let mut ui = Runtime::load(FORM).unwrap();
    for id in 1..=128 {
        ui.edit(0, &format!("task {id}")).unwrap();
        ui.submit(0).unwrap();
    }
    ui.edit(0, "task 1").unwrap();
    ui.take_text_effects();
    assert!(ui.click(2).is_err());
    assert_eq!(ui.text("s"), Some("task 1"));
    assert!(ui.take_text_effects().is_empty());
    ui.remove_task(1, 1).unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.tasks(1).unwrap().last().unwrap().id, 129);
    assert_eq!(ui.text("s"), Some(""));
}

#[test]
fn scoped_keys_require_nonempty_segments() {
    for name in ["a.", ".a", "a..b", "a.b+c", "a.b:c", "a.b=c"] {
        assert!(Runtime::load(&format!("RSH2 1 Demo\nK 1 {name}\nN T A\nS 1:0:0")).is_err());
    }
    let ui = Runtime::load("RSH2 1 Demo\nK 1 team-a.score_1.add\nN T A\nS 1:0:0").unwrap();
    assert_eq!(ui.slot("team-a.score_1.add"), Ok(0));
}

#[test]
fn loader_rechecks_resolved_styles_and_names() {
    let data = "RSH6 1 Demo\nY text color=#2244AA min-w=40\nY @note width=50\nK 1 note\nN T Example\nS 1:0:0";
    let ui = Runtime::load(data).unwrap();
    assert_eq!(
        ui.items().next().unwrap().style.get("color"),
        Some("#2244AA")
    );
    for (from, to) in [
        ("RSH6", "RSH5"),
        ("Y text", "Y unknown"),
        ("#2244AA", "#FF1133zz"),
        ("#2244AA", "$token"),
        ("@note", "@other"),
        ("width=50", "width=1"),
        ("width=50", "radius=-1"),
        ("width=50", "height=4097"),
        ("width=50", "hover=#112233"),
        ("width=50", "width=42 width=43"),
        ("Y @note", "Y text"),
    ] {
        assert!(
            Runtime::load(&data.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn reload_preserves_the_screen_when_available_and_validates_new_edges() {
    let mut ui = Runtime::load(FLOW).unwrap();
    ui.click(1).unwrap();
    assert!(
        ui.reload(&FLOW.replace("E 1 0 0 0 1", "E 1 0 0 ."))
            .is_err()
    );
    assert_eq!(ui.state(), 1);
    ui.reload(&FLOW.replace("Back", "Return")).unwrap();
    assert_eq!(ui.nodes().next(), Some(&Node::Button("Return".into())));
    ui.click(0).unwrap();
    ui.click(1).unwrap();
    ui.reload("RSH2 1 Single\nN T Hello\nS 1:0:0").unwrap();
    assert_eq!(ui.state(), 0);
}

const SCORE: &str = "RSH3 1 Score
G points 1
G bonus 2
D total @1 + @2
F total
N L {total}
N B More
S 1:0:0 2:0:1
A 0 1 add points 1";

#[test]
fn reload_matches_names_recomputes_and_installs_new_actions() {
    let mut ui = Runtime::load(SCORE).unwrap();
    ui.set_many(&[("points", 4), ("bonus", 5)]).unwrap();
    ui.take_effects();
    let next = SCORE
        .replace(
            "G points 1\nG bonus 2\nD total @1 + @2",
            "G bonus 0\nG points 0\nG extra 7\nD total @2 * @1",
        )
        .replace("F total", "F total\nF extra")
        .replace("add points 1", "add points 2");
    ui.reload(&next).unwrap();
    assert_eq!(ui.value("points"), Some(4));
    assert_eq!(ui.nodes().next(), Some(&Node::Text("20".into())));
    let events = ui.take_effects();
    assert_eq!(events.len(), 2);
    assert_eq!((events[0].previous, events[0].value), (Some(9), 20));
    assert_eq!((events[1].previous, events[1].value), (None, 7));
    ui.reload(&next).unwrap();
    assert!(ui.take_effects().is_empty());
    ui.click(1).unwrap();
    assert_eq!(ui.value("total"), Some(30));
}

#[test]
fn reload_resets_changed_types_and_derived_values() {
    let mut ui = Runtime::load(SCORE).unwrap();
    ui.take_effects();
    ui.reload(
        "RSH4 1 New\nQ points \"new\"\nG total 10\nD bonus @2 + 1\nF points\nN L {points}\nS 1:0:0",
    )
    .unwrap();
    assert_eq!(ui.text("points"), Some("new"));
    assert_eq!(ui.value("total"), Some(10));
    assert_eq!(ui.value("bonus"), Some(11));
    assert_eq!(ui.take_text_effects()[0].previous, None);
}

#[test]
fn reload_failure_keeps_pending_effects_and_the_working_program() {
    let mut ui = Runtime::load(SCORE).unwrap();
    ui.take_effects();
    ui.set_many(&[("bonus", 0)]).unwrap();
    let next = SCORE
        .replace("Score", "Broken")
        .replace("@1 + @2", "@1 / @2");
    assert!(Runtime::load(&next).is_ok());
    assert!(ui.reload(&next).is_err());
    assert_eq!(ui.title(), "Score");
    ui.click(1).unwrap();
    ui.reload(SCORE).unwrap();
    let events = ui.take_effects();
    assert_eq!(events.len(), 2);
    assert_eq!((events[0].value, events[1].value), (1, 2));
}

#[test]
fn bound_checkboxes_share_state_and_roll_back_failed_toggles() {
    let data = "RSH16 1 Options\nG flag -1\nD ratio 10 / @1\nF flag\nK 1 first\nK 2 other\nN X flag First\nN X flag Other\nS 1:0:0 2:0:1";
    let mut ui = Runtime::load(data).unwrap();
    let both = |ui: &Runtime, state| {
        assert!(
            ui.nodes()
                .all(|n| matches!(n, Node::Checkbox { checked, .. } if *checked == state))
        );
    };
    both(&ui, true);
    ui.take_effects();
    let rev = ui.revision();
    assert!(ui.click_named("first").is_err());
    assert_eq!(ui.revision(), rev);
    assert!(ui.take_effects().is_empty());
    both(&ui, true);
    ui.reload(&data.replace("10 /", "10 +")).unwrap();
    ui.click_named("other").unwrap();
    assert_eq!(ui.value("flag"), Some(0));
    both(&ui, false);
    ui.click_named("first").unwrap();
    assert_eq!(ui.value("flag"), Some(1));
    both(&ui, true);
    ui.set_many(&[("flag", 0)]).unwrap();
    both(&ui, false);
}

#[test]
fn loader_checks_checkbox_version_type_and_intrinsic_action() {
    let data = "RSH16 1 Options\nG n 0\nQ s \"\"\nD c @1 + 1\nN X n Label\nS 1:0:0";
    Runtime::load(data).unwrap();
    for (from, to) in [
        ("RSH16", "RSH15"),
        ("n Label", "n"),
        ("n Label", "n   "),
        ("n Label", "s Label"),
        ("n Label", "c Label"),
        ("n Label", "missing Label"),
        ("1:0:0", "1:0:0\nA 0 0 set n 7"),
        ("N X", "Y button accent=#FF0000\nN X"),
    ] {
        assert!(Runtime::load(&data.replace(from, to)).is_err(), "{to}");
    }
}
