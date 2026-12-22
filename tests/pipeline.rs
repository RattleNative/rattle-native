// Invoked by ./rattle-native test after Bazel produces a verified executable.
use rattle_native::{Node, Runtime};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn compile(source: &str) -> Output {
    let compiler = std::env::var_os("RTNC")
        .or_else(|| std::env::var_os("RSHC"))
        .expect("use ./rattle-native test");
    let mut proc = Command::new(compiler)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    proc.stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    proc.wait_with_output().unwrap()
}

fn bundle(source: &str) -> String {
    let out = compile(source);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
#[ignore]
fn counter_clamps_resets_and_reuses_static_slots() {
    let data = bundle(include_str!("../examples/counter.rsh"));
    assert!(data.contains("E 0 2 1 . P2:0:2 . . .\n"));
    let mut ui = Runtime::load(&data).unwrap();
    let mut state = 0usize;
    for slot in [3, 2, 2, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 4] {
        state = match slot {
            2 => (state + 1).min(8),
            3 => state.saturating_sub(1),
            _ => 0,
        };
        ui.click(slot).unwrap();
        assert_eq!(ui.state(), state);
        assert_eq!(ui.nodes().nth(1), Some(&Node::Value(state)));
        assert_eq!(ui.nodes().count(), if state == 8 { 6 } else { 5 });
    }
}

#[test]
#[ignore]
fn selection_flow_reorders_and_removes_slots() {
    let mut ui = Runtime::load(&bundle(include_str!("../examples/flow.rsh"))).unwrap();
    for (slot, state, len) in [
        (1, 1, 4),
        (2, 2, 2),
        (1, 0, 3),
        (2, 2, 2),
        (1, 0, 3),
        (1, 1, 4),
        (3, 0, 3),
    ] {
        ui.click(slot).unwrap();
        assert_eq!((ui.state(), ui.nodes().count()), (state, len));
    }
}

#[test]
#[ignore]
fn rejects_invalid_source_without_a_partial_bundle() {
    for src in [
        "",
        "states 3",
        "title A\nstates 0",
        "title A\nstates 129\nvalue",
        "title A\nstates 2\nat 1 text missing first view",
        "title A\nstates 1\nbutton 1 invalid",
        "title A\nstates 1\nbutton next",
        "title A\nstates 1\nat 1 value",
        "title A\nstates 1\nscript alert",
        &format!("title A\nstates 1\n{}", "value\n".repeat(65)),
    ] {
        let out = compile(src);
        assert_eq!(out.status.code(), Some(2), "{src}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}

#[test]
#[ignore]
fn compare_generated_views_to_an_independent_model() {
    let mut source = String::from("title 轉場測試\nstates 128\nbutton next 下一頁\n");
    for i in 0..128 {
        for j in 0..(i * 37 % 63) {
            source.push_str(&format!("at {i} text {j}\n"));
        }
    }
    source.push_str("value\n");
    let mut ui = Runtime::load(&bundle(&source)).unwrap();
    for i in 0..128 {
        let mut expected = vec![Node::Button("下一頁".into())];
        for j in 0..(i * 37 % 63) {
            expected.push(Node::Text(j.to_string()));
        }
        expected.push(Node::Value(i));
        assert!(ui.nodes().eq(expected.iter()));
        ui.click(0).unwrap();
    }
}

#[test]
#[ignore]
fn moves_a_subtree_and_updates_its_button_in_place() {
    let data = bundle(include_str!("../examples/board.rsh"));
    assert!(data.starts_with("RSH2 2 Design board\n"));
    let mut ui = Runtime::load(&data).unwrap();
    let key = |ui: &Runtime, name: &str| ui.items().find(|x| x.name == Some(name)).unwrap().key;
    let card = key(&ui, "card");
    let task = key(&ui, "task");
    let toggle = key(&ui, "toggle");
    let work = key(&ui, "work");
    let done = key(&ui, "done");
    assert!(data.contains(&format!(" M{card}:{done} M{task}:{card} P{toggle}:{card}:")));
    assert!(data.contains(&format!(" M{card}:{work} M{task}:{card} P{toggle}:{card}:")));
    for _ in 0..10 {
        for (parent, slot, label) in [(done, 8, "Reopen"), (work, 5, "Finish")] {
            ui.click_named("toggle").unwrap();
            assert_eq!(key(&ui, "card"), card);
            assert!(ui.children(parent).any(|x| x.key == card));
            assert!(ui.children(card).map(|x| x.key).eq([task, toggle]));
            let button = ui.items().nth(slot).unwrap();
            assert_eq!(button.key, toggle);
            assert_eq!(button.node, &Node::Button(label.into()));
            assert!(ui.click_named("card").is_err());
            assert!(ui.click_named("unknown").is_err());
        }
    }
}

#[test]
#[ignore]
fn identical_labels_can_swap_keys_and_actions() {
    let data = bundle(
        "title Cycle\nstates 2\nkey bar row\n\
        at 0 key a button 1 Tap\nat 0 key b button 0 Tap\n\
        at 1 key b button 0 Tap\nat 1 key a button 1 Tap\nend\n",
    );
    let mut ui = Runtime::load(&data).unwrap();
    assert!(data.contains("E 0 1 1 . M3:1 M2:1"));
    ui.click_named("a").unwrap();
    assert!(ui.children(1).map(|item| item.name.unwrap()).eq(["b", "a"]));
    ui.click_named("a").unwrap();
    assert_eq!(ui.state(), 1);
    ui.click_named("b").unwrap();
    assert_eq!(ui.state(), 0);
}

#[test]
#[ignore]
fn compiler_rejects_invalid_trees() {
    for body in [
        "end",
        "row\ntext open",
        "column\nend\nend",
        "at 0 column\nat 1 text orphan\nend\nat 1 text valid",
        "key x text old\nat 0 key x text duplicate",
        "at 0 key x text old\nat 1 key x button 0 different",
        "key bad! value",
        "key a row\nkey a column\nend\nend",
        &format!("{}value\n{}", "row\n".repeat(17), "end\n".repeat(17)),
    ] {
        let output = compile(&format!("title Bad\nstates 2\n{body}"));
        assert_eq!(output.status.code(), Some(2), "{body}");
        assert!(output.stdout.is_empty());
    }
    let ok = format!(
        "title Deep\nstates 1\n{}value\n{}",
        "column\n".repeat(16),
        "end\n".repeat(16)
    );
    assert!(Runtime::load(&bundle(&ok)).is_ok());
}

#[test]
#[ignore]
fn replay_permutations_against_an_independent_tree() {
    let mut source = String::from("title Shuffles\nstates 32\nkey cycle button next Advance\n");
    // Every state rotates the same keys and assigns a different split between parents.
    for i in 0..32 {
        for group in 0..2 {
            source.push_str(&format!("at {i} key g{group} column\n"));
            for j in 0..12 {
                if usize::from(j >= i % 13) == group {
                    let k = (i * 5 + j) % 12;
                    source.push_str(&format!("key v{k} text Card {k}\n"));
                }
            }
            source.push_str("end\n");
        }
    }
    let mut ui = Runtime::load(&bundle(&source)).unwrap();
    for i in 0..32 {
        let parents: Vec<_> = ui.children(0).skip(1).map(|x| x.key).collect();
        assert_eq!(parents.len(), 2);
        let expected: Vec<_> = (0..12).map(|j| format!("v{}", (i * 5 + j) % 12)).collect();
        let (left, right) = expected.split_at(i % 13);
        for (parent, names) in parents.into_iter().zip([left, right]) {
            assert!(ui.children(parent).map(|item| item.name.unwrap()).eq(names));
        }
        ui.click_named("cycle").unwrap();
    }
}

#[test]
#[ignore]
fn focus_uses_one_screen_for_arbitrary_session_counts() {
    let data = bundle(include_str!("../examples/focus.rsh"));
    assert!(data.starts_with("RSH3 1 Focus log\n"));
    assert!(!data.lines().any(|line| line.starts_with("E ")));
    let mut ui = Runtime::load(&data).unwrap();
    assert_eq!(
        ui.take_effects(),
        [rattle_native::Effect {
            name: "hours".into(),
            previous: None,
            value: 0
        }]
    );
    for sessions in 1..=1000 {
        ui.click_named("log").unwrap();
        let minutes = sessions * 25;
        assert_eq!(ui.state(), 0);
        assert_eq!(ui.nodes().nth(1), Some(&Node::Number(minutes)));
        let hours = minutes / 60;
        let previous = (minutes - 25) / 60;
        assert_eq!(ui.value("hours"), Some(hours));
        let display = format!(
            "{} h {} min  •  Sessions logged  {}",
            hours,
            minutes % 60,
            sessions
        );
        assert_eq!(ui.nodes().nth(2), Some(&Node::Text(display)));
        let events = ui.take_effects();
        if hours != previous {
            assert_eq!(
                events,
                [rattle_native::Effect {
                    name: "hours".into(),
                    previous: Some(previous),
                    value: hours
                }]
            );
        } else {
            assert!(events.is_empty());
        }
    }
    ui.click_named("reset").unwrap();
    assert_eq!(ui.value("minutes"), Some(0));
    assert_eq!(ui.take_effects().len(), 1);
    ui.click_named("reset").unwrap();
    assert!(ui.take_effects().is_empty());
}

#[test]
#[ignore]
fn diamond_dependencies_commit_once_and_coalesce_writes() {
    let data = bundle(
        "title Batch
computed total = left + right
computed left = x * y
computed right = x - y
signal y = 3
signal x = 2
effect total
effect x
bind 總計 {total}（{left} + {right}）
",
    );
    let mut ui = Runtime::load(&data).unwrap();
    assert_eq!(ui.value("total"), Some(5));
    ui.take_effects();
    ui.set_many(&[("x", i64::MAX), ("y", 5), ("x", 8)]).unwrap();
    assert_eq!(ui.value("left"), Some(40));
    assert_eq!(ui.value("right"), Some(3));
    assert_eq!(
        ui.nodes().next(),
        Some(&Node::Text("總計 43（40 + 3）".into()))
    );
    assert_eq!(
        ui.take_effects(),
        [
            rattle_native::Effect {
                name: "total".into(),
                previous: Some(5),
                value: 43
            },
            rattle_native::Effect {
                name: "x".into(),
                previous: Some(2),
                value: 8
            },
        ]
    );
    ui.set_many(&[("x", 2), ("x", 8)]).unwrap();
    assert!(ui.take_effects().is_empty());
}

#[test]
#[ignore]
fn signal_actions_and_keyed_transitions_share_the_live_pool() {
    let data = bundle(
        "title Basket
states 2
signal qty 2
computed cost qty * 7
effect cost
at 0 key items column
  key add button add qty 1 Add
  key price bind Price {cost}
end
at 1 key price bind Price {cost}
at 1 key clear button set qty 0 Clear
at 0 key navigate button 1 Checkout
at 1 key navigate button 0 Back
",
    );
    let mut ui = Runtime::load(&data).unwrap();
    ui.take_effects();
    ui.click_named("add").unwrap();
    ui.click_named("navigate").unwrap();
    assert_eq!(ui.state(), 1);
    assert_eq!(ui.nodes().next(), Some(&Node::Text("Price 21".into())));
    assert!(ui.click_named("add").is_err());
    ui.click_named("clear").unwrap();
    ui.click_named("navigate").unwrap();
    assert_eq!(ui.nodes().nth(2), Some(&Node::Text("Price 0".into())));
    assert_eq!(
        ui.take_effects()
            .iter()
            .map(|event| event.value)
            .collect::<Vec<_>>(),
        [21, 0]
    );
}

#[test]
#[ignore]
fn compiler_rejects_cycles_invalid_arithmetic_and_unbound_reads() {
    for body in [
        "signal n 0\nsignal n 1",
        "signal not-valid 2",
        "computed x = x + 1",
        "computed a b * 2\ncomputed b c - 1\ncomputed c a + 1",
        "computed x 1 + missing",
        "computed x 1 ^ 3",
        "computed x 3 / 0",
        "computed x -9223372036854775808 % -1",
        "computed x 9223372036854775807 + 1",
        "signal n 0\neffect n\neffect n",
        "signal n 0\neffect missing",
        "signal n 0\nbind {unknown}",
        "signal n 0\nbind broken {n",
        "signal n 0\nbind plain",
        "signal n 0\nvalue missing",
        "signal n 0\ntext ok\nsignal late 1",
        "signal n 0\ncomputed x n + 1\nbutton set x 1 Invalid",
        "signal n 0\nbutton add m 2 Missing",
        "signal n 0\nbutton set n 9223372036854775808 Invalid",
    ] {
        let out = compile(&format!("title Invalid\n{body}\ntext End\n"));
        assert_eq!(out.status.code(), Some(2), "{body}");
        assert!(out.stdout.is_empty());
        assert!(!out.stderr.is_empty());
    }
}

#[test]
#[ignore]
fn compiler_orders_a_maximum_length_reverse_chain() {
    let mut source = String::from("title Chain\n");
    for n in (1..128).rev() {
        source.push_str(&format!("computed x{n} x{} + 1\n", n - 1));
    }
    source.push_str("signal x0 0\n");
    let mut ui = Runtime::load(&bundle(&format!("{source}value x127"))).unwrap();
    assert_eq!(ui.value("x127"), Some(127));
    ui.set_many(&[("x0", -100)]).unwrap();
    assert_eq!(ui.value("x127"), Some(27));
    assert_eq!(
        compile(&format!("{source}signal extra 1\nvalue extra"))
            .status
            .code(),
        Some(2)
    );
}

#[test]
#[ignore]
fn strings_sync_inputs_templates_and_effects_across_screens() {
    let data = bundle(
        r#"title Profile
states 2
signal name = "  你好 world  "
computed total = n + 2
signal n = 3
effect name
effect total
at 0 key first input name Display name
at 0 key second input name
bind {name} • {total}
key go button next Next
at 1 key last input name
key clear button clear name Reset
"#,
    );
    assert!(data.starts_with("RSH4 "));
    let mut ui = Runtime::load(&data).unwrap();
    assert_eq!(ui.text("name"), Some("  你好 world  "));
    assert_eq!(ui.value("total"), Some(5));
    assert_eq!(ui.value("name"), None);
    assert_eq!(ui.take_text_effects()[0].previous, None);
    let text = "🦀 {total} = \"Rust\"";
    ui.edit(ui.slot("first").unwrap(), text).unwrap();
    assert!(matches!(ui.nodes().nth(1), Some(Node::Input{value,..}) if value == text));
    ui.edit(ui.slot("second").unwrap(), text).unwrap();
    ui.set_many(&[("n", 8)]).unwrap();
    ui.click_named("go").unwrap();
    assert!(ui.slot("first").is_err());
    assert_eq!(ui.nodes().next(), Some(&Node::Text(format!("{text} • 10"))));
    assert!(matches!(ui.nodes().nth(2), Some(Node::Input{value,..}) if value == text));
    assert_eq!(
        ui.take_text_effects(),
        [rattle_native::Effect {
            name: "name".into(),
            previous: Some("  你好 world  ".into()),
            value: text.into()
        }]
    );
    ui.set_text("name", "程式更新").unwrap();
    assert!(matches!(ui.nodes().nth(2), Some(Node::Input{value,..}) if value == "程式更新"));
    ui.click_named("clear").unwrap();
    assert_eq!(ui.text("name"), Some(""));
    assert_eq!(ui.take_text_effects().len(), 2);
}

#[test]
#[ignore]
fn todo_filters_by_text_and_acts_on_stable_ids() {
    let data = bundle(include_str!("../examples/todo.rsh"));
    let mut ui = Runtime::load(&data).unwrap();
    let draft = ui.slot("draft").unwrap();
    let search = ui.slot("search").unwrap();
    let list = ui.slot("tasks").unwrap();
    ui.edit(draft, "  ").unwrap();
    assert!(ui.submit(draft).is_err());
    assert_eq!(ui.text("draft"), Some("  "));
    ui.edit(draft, "  買牛奶  ").unwrap();
    ui.submit(draft).unwrap();
    assert_eq!(ui.text("draft"), Some(""));
    ui.edit(draft, "Read Rust").unwrap();
    ui.click_named("add").unwrap();
    ui.edit(search, "  RUSt ").unwrap();
    ui.submit(search).unwrap();
    let shown = ui.tasks(list).unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].id, 2);
    assert!(ui.toggle_task(list, 1).is_err());
    assert!(ui.remove_task(list, 1).is_err());
    ui.toggle_task(list, 2).unwrap();
    assert!(ui.tasks(list).unwrap()[0].done);
    assert_eq!(
        ui.nodes().nth(6),
        Some(&Node::Text("1 open   •   1 completed".into()))
    );
    ui.click_named("clear").unwrap();
    assert_eq!(ui.tasks(list).unwrap()[0].text, "買牛奶");
    ui.remove_task(list, 2).unwrap();
    assert!(ui.remove_task(list, 2).is_err());
    ui.edit(draft, "買牛奶").unwrap();
    ui.submit(draft).unwrap();
    ui.edit(search, "牛").unwrap();
    assert_eq!(
        ui.tasks(list)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        [1, 3]
    );
}

#[test]
#[ignore]
fn todo_inspect_accepts_text_including_equals_and_colons() {
    let file = std::env::temp_dir().join(format!("rsh-todo-{}.rshb", std::process::id()));
    std::fs::write(&file, bundle(include_str!("../examples/todo.rsh"))).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rsh"))
        .arg("inspect")
        .arg(&file)
        .args([
            "@draft=a:b = 中文",
            "@add",
            "@search=中",
            "@tasks:toggle:1",
            "@tasks:remove:1",
        ])
        .output()
        .unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(out.status.success(), "{:?}", out.stderr);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("#1 [x] \"a:b = 中文\""));
    assert!(!text.rsplit_once("state 0").unwrap().1.contains("#1"));
}

#[test]
#[ignore]
fn compiler_rejects_mismatched_string_and_list_types() {
    for bad in [
        "signal text = \"open",
        "signal text = \"a\"b\"",
        "signal s = 1",
        "input n",
        "input missing",
        "value s",
        "computed x = s + 1",
        "computed y = 4 * list",
        "bind {list}",
        "bind {s.done}",
        "bind {list.size}",
        "effect list",
        "button add s 1 Bad",
        "button clear n Bad",
        "button push list n Bad",
        "button push s s Bad",
        "checklist list n",
        "checklist s s",
        "checklist list",
    ] {
        let out = compile(&format!(
            "title Test\nsignal s = \"\"\nsignal n = 1\nsignal list = []\n{bad}\ntext End"
        ));
        assert!(!out.status.success(), "{bad}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
#[ignore]
fn enter_does_not_guess_between_multiple_push_buttons() {
    let data = bundle(
        r#"title Route
states 2
signal draft = "hello"
signal one = []
signal two = []
input draft
button push one draft First
at 0 button push two draft Second
key next button next Next
bind {one.open} {two.open}
"#,
    );
    let mut ui = Runtime::load(&data).unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("draft"), Some("hello"));
    ui.click_named("next").unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.text("draft"), Some(""));
    assert_eq!(ui.nodes().last(), Some(&Node::Text("1 0".into())));
}

#[test]
#[ignore]
fn keyed_rows_survive_reorder_filter_and_unrelated_edits() {
    use rattle_native::ListAction;
    use std::sync::Arc;
    let mut ui = Runtime::load(&bundle(include_str!("../examples/todo.rsh"))).unwrap();
    for title in ["duplicate", "hidden", "duplicate"] {
        ui.set_text("draft", title).unwrap();
        ui.click_named("add").unwrap();
    }
    let slot = ui.slot("tasks").unwrap();
    let before = ui.list_view(slot).unwrap().rows().to_vec();
    ui.set_text("query", "dupl").unwrap();
    ui.list_action(slot, 3, ListAction::Up).unwrap();
    let rows = ui.list_view(slot).unwrap().rows();
    assert!(Arc::ptr_eq(&rows[0], &before[2]));
    assert!(Arc::ptr_eq(&rows[1], &before[0]));
    ui.set_text("query", "").unwrap();
    ui.toggle_task(slot, 1).unwrap();
    let rows = ui.list_view(slot).unwrap().rows();
    assert_eq!(
        rows.iter().map(|r| r.task.id).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert!(Arc::ptr_eq(&rows[0], &before[2]));
    assert!(!Arc::ptr_eq(&rows[2], &before[0]));
    assert!(rows[2].task.done);
    ui.list_action(slot, 3, ListAction::Down).unwrap();
    ui.remove_task(slot, 2).unwrap();
    assert!(Arc::ptr_eq(
        &ui.list_view(slot).unwrap().rows()[0],
        &before[2]
    ));
}

#[test]
#[ignore]
fn nested_templates_render_fields_as_data_and_scope_actions() {
    use rattle_native::{Cell, ListAction};
    let mut ui = Runtime::load(&bundle(include_str!("../examples/queue.rsh"))).unwrap();
    let title = "A {item.id} 🦀";
    ui.set_text("title", title).unwrap();
    ui.click_named("add").unwrap();
    let slot = ui.slot("books").unwrap();
    let row = &ui.list_view(slot).unwrap().rows()[0];
    let Cell::Row(children) = &row.cells[0] else {
        panic!()
    };
    assert_eq!(
        children[0],
        Cell::Column(vec![Cell::Text(title.into()), Cell::Text("Book #1".into())])
    );
    assert_eq!(
        children[3],
        Cell::Button(ListAction::Remove, "Remove".into())
    );
    assert!(ui.toggle_task(slot, 1).is_err());
    ui.remove_task(slot, 1).unwrap();
    assert!(ui.tasks(slot).unwrap().is_empty());
}

#[test]
#[ignore]
fn two_templates_for_one_source_keep_their_own_controls() {
    use rattle_native::Cell;
    let data = bundle(
        r#"title Shared
states 2
signal list = []
signal word = "A"
at 0 key view list list
  button toggle Change
  bind {item.done}
end
at 1 key view list list
  text Details
  bind {item.text} • {item.done}
end
button push list word Add
button next Next
"#,
    );
    let mut ui = Runtime::load(&data).unwrap();
    ui.click(1).unwrap();
    ui.toggle_task(0, 1).unwrap();
    ui.click(2).unwrap();
    assert_eq!(
        ui.list_view(0).unwrap().rows()[0].cells,
        [Cell::Text("Details".into()), Cell::Text("A • true".into())]
    );
    assert!(ui.toggle_task(0, 1).is_err());
}

#[test]
#[ignore]
fn compiler_rejects_invalid_list_templates_and_storage_names() {
    for body in [
        "list l\nend",
        "list l\nrow\nend\nend",
        "list l\nbind {item.unknown}\nend",
        "list l\ntext Test",
        "list l\nlist l\nend\nend",
        "list s\ntext label\nend",
        "list l l\ntext label\nend",
        "list l\nbutton set s bad\nend",
        "list l\ncheckbox {s}\nend",
        "persist l ../todo\ntext label",
        "persist s todo\ntext label",
        "text label\npersist l todo",
        "persist l a\npersist l b\ntext label",
        &format!(
            "list l\n{}text x\n{}end",
            "row\n".repeat(9),
            "end\n".repeat(9)
        ),
        &format!("list l\n{}end", "text x\n".repeat(33)),
    ] {
        let out = compile(&format!(
            "title Test\nsignal l = []\nsignal s = \"\"\n{body}"
        ));
        assert!(!out.status.success(), "{body}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
#[ignore]
fn nested_scoreboards_share_labels_but_not_keys_or_actions() {
    let data = bundle(include_str!("../examples/score.rsh"));
    assert!(data.starts_with("RSH3 "));
    assert_eq!(data.matches("N B + 1\n").count(), 1);
    let mut ui = Runtime::load(&data).unwrap();
    let keys = |ui: &Runtime| ui.items().map(|it| it.key).collect::<Vec<_>>();
    let initial = keys(&ui);
    assert_ne!(ui.slot("home.actions.add"), ui.slot("away.actions.add"));
    assert!(ui.click_named("add").is_err());
    for button in ["home.actions.add", "home.actions.add", "away.actions.add"] {
        ui.click_named(button).unwrap();
    }
    assert_eq!(ui.value("total"), Some(3));
    ui.click_named("away.actions.reset").unwrap();
    assert_eq!(ui.value("home"), Some(2));
    assert_eq!(ui.value("away"), Some(0));
    assert_eq!(
        ui.nodes().last(),
        Some(&Node::Text("Total points  •  2".into()))
    );
    assert_eq!(keys(&ui), initial);
}

#[test]
#[ignore]
fn component_instances_move_between_parents_and_rebind_events() {
    let data = bundle(
        r#"title Moves
states 2
component Card name:text jump:event
  column
    key caption text $name
    key go button $jump Move
  end
end
key left column
  at 0 key card use Card name="Use $jump {n}" jump=1
end
key right column
  at 1 key card use Card jump=prev name="Use $jump {n}"
end
"#,
    );
    assert!(data.starts_with("RSH2 "));
    assert!(data.contains(" M"));
    let mut ui = Runtime::load(&data).unwrap();
    let card = |ui: &Runtime| {
        ui.items()
            .filter_map(|it| it.name?.starts_with("card").then_some((it.key, it.parent)))
            .collect::<Vec<_>>()
    };
    let initial = card(&ui);
    assert_eq!(initial.len(), 3);
    assert_eq!(ui.nodes().nth(2), Some(&Node::Text("Use $jump {n}".into())));
    ui.click_named("card.go").unwrap();
    assert_eq!(ui.state(), 1);
    let moved = card(&ui);
    assert_eq!(initial[0].0, moved[0].0);
    assert_ne!(initial[0].1, moved[0].1);
    assert_eq!(initial[1..], moved[1..]);
    ui.click_named("card.go").unwrap();
    assert_eq!(ui.state(), 0);
    assert_eq!(card(&ui), initial);
}

#[test]
#[ignore]
fn component_props_bind_strings_computed_values_and_lists() {
    let data = bundle(
        r#"title Inbox
signal draft = ""
signal tasks = []
signal query = ""
signal n = 2
computed doubled = n * 2
component Inbox items:list draft:string search:string qty:number placeholder:text submit:event clear:event
  column
    key input input $draft $placeholder
    bind {$draft} • {$items.open} • {$qty}
    key add button $submit Add
    key reset button $clear Clear
    key entries list $items $search
      row
        checkbox {item.text}
        button remove Delete
      end
    end
  end
end
key inbox use Inbox qty=doubled items=tasks draft=draft search=query placeholder="待辦 名稱" submit="push tasks draft" clear="clear draft"
"#,
    );
    assert!(data.starts_with("RSH5 "));
    let mut ui = Runtime::load(&data).unwrap();
    let input = ui.slot("inbox.input").unwrap();
    let list = ui.slot("inbox.entries").unwrap();
    assert!(
        matches!(ui.nodes().nth(input),Some(Node::Input{placeholder,..}) if placeholder == "待辦 名稱")
    );
    ui.edit(input, "{item.text}").unwrap();
    ui.set_many(&[("n", 7)]).unwrap();
    assert_eq!(
        ui.nodes().nth(2),
        Some(&Node::Text("{item.text} • 0 • 14".into()))
    );
    ui.submit(input).unwrap();
    assert_eq!(ui.tasks(list).unwrap()[0].text, "{item.text}");
    assert_eq!(ui.nodes().nth(2), Some(&Node::Text(" • 1 • 14".into())));
    ui.toggle_task(list, 1).unwrap();
    ui.set_text("draft", "hello").unwrap();
    ui.click_named("inbox.reset").unwrap();
    assert_eq!(ui.text("draft"), Some(""));
    assert!(ui.tasks(list).unwrap()[0].done);
    ui.set_text("query", "absent").unwrap();
    assert!(ui.tasks(list).unwrap().is_empty());
}

#[test]
#[ignore]
fn static_component_with_no_arguments_defaults_to_one_screen() {
    let data =
        bundle("title T\ncomponent Tag\ntext Label\nend\nrow\nkey a use Tag\nkey b use Tag\nend");
    let ui = Runtime::load(&data).unwrap();
    assert_eq!(ui.state_count(), 1);
    assert_eq!(ui.slot("a"), Ok(1));
    assert_eq!(ui.slot("b"), Ok(2));
}

#[test]
#[ignore]
fn component_type_scope_and_event_errors_never_emit_partial_bundles() {
    let start = r#"title Invalid
signal n = 1
computed total = n + 1
signal s = ""
component Button caption:text val:number fire:event
  column
    value $val
    key action button $fire $caption
  end
end
"#;
    for bad in [
        "component Button\ntext oops\nend",
        "component Bad p:text p:event\ntext a\nend",
        "component Bad n:other\ntext a\nend",
        "component Bad\nuse Bad\nend",
        "component Bad\ntext a\ntext b\nend",
        "component Bad\nend",
        "component Bad\nrow\nkey a text a\nkey a text b\nend\nend",
        "component Bad\nbutton $unknown hi\nend",
        "component Bad\nvalue n\nend",
        "component Bad x:text\nbutton $x hi\nend",
        "component Bad x:number\ninput $x\nend",
        "component Bad x:number\nbind {$x.done}\nend",
        "component Bad x:string\nuse Button caption=hi val=$x fire=$x\nend",
        "component Bad\nrow\nend",
        "key a use Other",
        "use Button val=n fire=next caption=ok",
        "key x use Button val=n fire=next",
        "key x use Button val=n fire=next caption=ok extra=1",
        "key x use Button val=n val=n fire=next caption=ok",
        "key x use Button val=s fire=next caption=ok",
        "key x use Button val=n fire=2 caption=ok",
        "key x use Button val=n fire=\"add total 1\" caption=ok",
        "key x use Button val=n fire=\"set n 1 other\" caption=ok",
        "key x use Button val=n fire=\"clear n\" caption=ok",
        "key x use Button val=n fire=next caption=\"open",
        "key x use Button val=n fire=next caption=\"hi\"extra",
        "key x use Button val=n fire=next caption=ok\nkey x use Button val=n fire=prev caption=also",
        "key x.action text Reserved",
        "text before\ncomponent Late\ntext Label\nend",
    ] {
        let result = compile(&format!("{start}{bad}\ntext after"));
        assert!(!result.status.success(), "accepted {bad}");
        assert!(result.stdout.is_empty(), "{bad}");
    }
}

#[test]
#[ignore]
fn component_expansion_respects_depth_and_screen_node_limits() {
    let mut src = String::from("title Deep\ncomponent C1\ntext Leaf\nend\n");
    for i in 2..=17 {
        src.push_str(&format!("component C{i}\nuse C{}\nend\n", i - 1));
    }
    let data = bundle(&format!("{src}key root use C16"));
    let ui = Runtime::load(&data).unwrap();
    assert_eq!(ui.slot("root"), Ok(0));
    assert_eq!(ui.nodes().next(), Some(&Node::Text("Leaf".into())));
    let too_deep = compile(&format!("{src}key root use C17"));
    assert!(!too_deep.status.success() && too_deep.stdout.is_empty());
    for i in 0..64 {
        src.push_str(&format!("key leaf{i} use C1\n"));
    }
    assert_eq!(Runtime::load(&bundle(&src)).unwrap().nodes().count(), 64);
    let too_many = compile(&format!("{src}key extra use C1"));
    assert!(!too_many.status.success() && too_many.stdout.is_empty());
}

#[test]
#[ignore]
fn theme_tokens_and_component_paths_are_independent_of_shared_payloads() {
    let data = bundle(include_str!("../examples/score-theme.rsh"));
    assert!(data.starts_with("RSH6 "));
    assert!(!data.contains('$'));
    assert_eq!(data.matches("N B + 1\n").count(), 1);
    let mut ui = Runtime::load(&data).unwrap();
    assert_eq!(ui.style("panel").get("gap"), Some("14"));
    assert_eq!(ui.style("panel").get("font"), Some("Noto_Sans"));
    let style = |ui: &Runtime, key: &str| {
        ui.items()
            .find(|i| i.name == Some(key))
            .unwrap()
            .style
            .clone()
    };
    let add = style(&ui, "home.actions.add");
    assert_eq!(add.get("bg"), Some("#F8654B"));
    assert_eq!(add.get("radius"), Some("10"));
    assert_eq!(style(&ui, "away.actions.add").get("bg"), Some("#405ADC"));
    assert_eq!(style(&ui, "home.actions.reset").get("bg"), Some("#FFFEF9"));
    assert_eq!(style(&ui, "away").get("min-w"), Some("156"));
    ui.click_named("home.actions.add").unwrap();
    assert_eq!(ui.value("total"), Some(1));
    assert_eq!(style(&ui, "home.actions.add"), add);
    assert_eq!(style(&ui, "home.score").get("size"), Some("76"));
    assert_eq!(style(&ui, "total").get("text-align"), Some("center"));
}

#[test]
#[ignore]
fn styles_follow_keys_on_moves_without_changing_verified_patches() {
    let source = include_str!("../examples/board.rsh");
    let plain = bundle(source);
    let styled=bundle(&source.replace("states 2","states 2\nstyle @card min-w=80 padding=10\nstyle column padding=4 max-w=240\nstyle @toggle bg=#AA0011 hover=#EFEEEE"));
    let records = |s: &str| {
        s.lines()
            .skip(1)
            .filter(|line| !line.starts_with("Y "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(records(&plain), records(&styled));
    let mut ui = Runtime::load(&styled).unwrap();
    for _ in 0..3 {
        let card = ui.items().find(|it| it.name == Some("card")).unwrap();
        assert_eq!(card.style.get("min-w"), Some("80"));
        assert_eq!(card.style.get("max-w"), Some("240"));
        assert_eq!(card.style.get("padding"), Some("10"));
        ui.click_named("toggle").unwrap();
    }
}

#[test]
#[ignore]
fn themed_todo_keeps_storage_and_template_records() {
    let source=include_str!("../examples/todo.rsh").replace("persist tasks todo","persist tasks todo\nstyle item radius=6 bg=#bada55\nstyle @draft width=140 height=32\nstyle list gap=0");
    let data = bundle(&source);
    assert!(data.contains("\nP tasks todo\nY item "));
    let mut ui = Runtime::load(&data).unwrap();
    ui.edit(ui.slot("draft").unwrap(), "hello").unwrap();
    ui.click_named("add").unwrap();
    assert_eq!(
        ui.tasks(ui.slot("tasks").unwrap()).unwrap()[0].text,
        "hello"
    );
    assert_eq!(ui.style("item").get("radius"), Some("6"));
}

#[test]
#[ignore]
fn rejects_unknown_tokens_selectors_and_invalid_merged_dimensions() {
    for declaration in [
        "token x 12\ntoken x 13",
        "token 3x 3",
        "token x #f00",
        "style panel bg=$missing",
        "token c #00ff33\nstyle panel gap=$c",
        "token n 4\nstyle panel color=$n",
        "style title size=7",
        "style row gap=-4",
        "style row gap=3 gap=2",
        "style @missing color=#123456",
        "style text font=$missing",
        "style text size=10\nstyle text color=#113355",
        "style element bg=#FAFAFA",
        "style text hover=#000000",
        "style @msg align=end",
        "style @msg height=15 min-h=20",
        "style text max-w=120\nstyle @msg min-w=121",
        "style text min-h=20\nstyle @msg height=19",
        "style text text-align=middle",
        "style text width=NaN",
        "style text bad=1",
        "style canvas font=A",
        "style text size=14\ntext late\nstyle panel gap=1",
    ] {
        let result = compile(&format!(
            "title Invalid\nstates 1\n{declaration}\nkey msg text Message"
        ));
        assert!(!result.status.success(), "accepted {declaration}");
        assert!(result.stdout.is_empty());
    }
}

#[test]
#[ignore]
fn compiles_host_actions_and_rejects_invalid_commands_and_bindings() {
    let source = r#"title Search
signal query = "book"
signal output = ""
signal status = "Idle"
signal count = 0
key run button invoke lookup query output status Search
bind {output} / {status}
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH7 1 Search\n"));
    assert!(data.contains("H 0 0 lookup query output status\n"));
    let mut ui = Runtime::load(&data).unwrap();
    ui.register_host("lookup", |text| Ok(text.to_uppercase()))
        .unwrap();
    ui.click_named("run").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.nodes().nth(1), Some(&Node::Text("BOOK / Ready".into())));
    for bad in [
        "invoke ../bad query output status",
        "invoke lookup count output status",
        "invoke lookup query output count",
        "invoke lookup query query status",
        "invoke lookup query output output",
        "invoke lookup missing output status",
        "invoke lookup query output",
    ] {
        let result = compile(&source.replace("invoke lookup query output status", bad));
        assert!(
            !result.status.success() && result.stdout.is_empty(),
            "{bad}"
        );
    }
}

#[test]
#[ignore]
fn typed_actions_require_valid_record_bindings_before_emission() {
    let source = r#"title Search
signal q = ""
signal n = 2
computed limit = n + 1
signal rows = []
signal status = "Idle"
component Go submit:event
  button $submit Search
end
key go use Go submit="request search query:q,limit:limit titles:rows,total:n status"
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH8 "));
    assert!(data.contains("T 0 0 search query:q,limit:limit titles:rows,total:n status"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("query:q", "query"),
        ("query:q", "query:unknown"),
        ("query:q", "wrong-key:q"),
        ("limit:limit", "query:limit"),
        ("total:n", "total:status"),
        ("total:n", "total:limit"),
        ("total:n", "total:rows"),
        ("titles:rows", "titles:missing"),
    ] {
        let result = compile(&source.replace(from, to));
        assert!(!result.status.success() && result.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn typed_collection_schema_controls_row_templates_and_plain_list_operations() {
    let source = r#"title Books
signal books = collection Book id:number,title:string,pages:number
signal term = ""
key shelf list books term
  checkbox {item.title}
  bind {item.id} / {item.pages} / {item.done}
end
bind {books.done}
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH9 1 Books\nV books Book id:number,title:string,pages:number\n"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("id:number", "id:string"),
        ("id:number", "key:number"),
        ("title:string", "title:string,title:number"),
        ("pages:number", "pages:boolean"),
        ("item.pages", "item.author"),
        ("item.pages", "item.text"),
        ("pages:number", "pages:number,toggle:string"),
        ("key shelf", "persist books bad.namespace\nkey shelf"),
        ("key shelf", "button push books term Add\nkey shelf"),
        ("key shelf", "checklist books term\nkey shelf"),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn row_commands_require_a_typed_source_and_checked_inputs() {
    let source = r#"title Row
signal books = collection Book id:number,title:string
signal status = ""
signal draft = ""
signal count = 0
list books
  button requestRow edit title:draft status Rename
  button requestRow star - status Toggle
end
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH10 1 Row"));
    assert!(data.contains("W A edit title:draft status Rename\nW A star - status Toggle"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("collection Book id:number,title:string", "[]"),
        ("edit title", "star title"),
        ("edit title", "toggle title"),
        ("edit title", "bad-key title"),
        ("title:draft", "title:books"),
        ("title:draft", "title:status"),
        ("title:draft", "title:missing"),
        ("title:draft", "title:draft,title:count"),
        ("status Rename", "count Rename"),
        ("status Toggle", "status"),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn persisted_collections_and_inserts_select_rsh11_and_reject_invalid_targets() {
    let source = r#"title Books
signal books = collection Book id:number,title:string
signal draft = ""
signal status = ""
signal items = []
persist books library
button requestInsert addBook title:draft books status Add
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH11 "));
    assert!(data.contains("P books library\n"));
    assert!(data.contains("C 0 0 addBook title:draft books status\n"));
    Runtime::load(&data).unwrap();
    let persist_only = bundle(&source.replace(
        "button requestInsert addBook title:draft books status Add",
        "text Saved",
    ));
    assert!(persist_only.starts_with("RSH11 "));
    for (from, to) in [
        ("books status Add", "items status Add"),
        ("books status Add", "books books Add"),
        ("title:draft", "title:books"),
        ("title:draft", "title:status"),
        ("title:draft", "title:missing"),
        ("title:draft", "title:draft,title:items"),
        ("persist books", "persist draft"),
        ("addBook", "not-valid"),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn model_compiles_to_rsh12_and_limits_read_write_overlap_to_members() {
    let source = r#"title Files
signal folders = collection Folder id:number,name:string
signal entries = collection Entry id:number,folder:number
signal status = ""
signal draft = ""
model files folders,entries entries.folder=folders
button request sync items:entries,draft:draft items:entries status Save
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH12 "));
    assert!(data.contains("M files folders,entries entries.folder=folders\n"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("model files", "model ../files"),
        ("folders,entries", "folders,folders,entries"),
        ("folders,entries", "folders,draft"),
        ("entries.folder=folders", "entries.id=folders"),
        ("entries.folder=folders", "folders.name=entries"),
        (
            "entries.folder=folders",
            "entries.folder=folders entries.folder=entries",
        ),
        ("entries.folder=folders", "entries.folder=missing"),
        ("model files", "persist folders data\nmodel files"),
        ("items:entries status", "items:draft status"),
        ("items:entries status", "items:entries,other:entries status"),
        ("folders,entries entries.folder=folders", "folders"),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn query_checks_the_declared_path_and_exposes_read_only_aliases() {
    let source = r#"title Reading
signal authors = collection Author id:number,name:string
signal books = collection Book id:number,author:number,title:string
signal search = ""
signal order = 1
model library books,authors books.author=authors
list books search writer:author:authors:name writer @order
  checkbox {item.title} by {item.writer}
end
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH13 "));
    assert!(data.contains("N U books search writer:author:authors:name writer @order"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("model library books,authors books.author=authors", ""),
        ("writer:author", "title:author"),
        ("writer:author", "done:author"),
        ("writer:author", "writer:id"),
        ("writer:author", "writer:author:authors:name,writer:author"),
        ("authors:name", "authors:unknown"),
        ("authors:name", "books:title"),
        ("writer @order", "unknown @order"),
        ("writer @order", "writer @search"),
        ("writer @order", "writer reverse"),
        ("writer @order", "- desc"),
        ("{item.writer}", "{item.missing}"),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
    let sorted = source
        .replace("writer:author:authors:name writer @order", "- title desc")
        .replace("by {item.writer}", "by {item.author}");
    for storage in ["", "persist books library"] {
        let program = sorted.replace("model library books,authors books.author=authors", storage);
        let data = bundle(&program);
        assert!(data.starts_with("RSH13 "));
        Runtime::load(&data).unwrap();
    }
}

#[test]
#[ignore]
fn aggregation_requires_typed_fields_and_read_only_group_templates() {
    let source = r#"title Sales
signal authors = collection Author id:number,name:string
signal books = collection Book id:number,author:number,pages:number
signal filter = ""
signal plain = []
computed open = total - done
aggregate total = count books filter - - all
aggregate done = count books filter - - done
aggregate pages = sum books filter - pages open
aggregate report = groupBy books filter writer:author:authors:name writer pages
model sales books,authors books.author=authors
effect pages
bind {open} unfinished
list report
  bind {item.key} {item.count} {item.completed} {item.open} {item.percent} {item.sum}
end
"#;
    let data = bundle(source);
    assert!(data.starts_with("RSH14 "));
    assert!(data.contains("M sales books,authors books.author=authors\nB total count"));
    assert!(data.contains("D open @5 - @6"));
    Runtime::load(&data).unwrap();
    for (from, to) in [
        ("count books", "count report"),
        ("count books", "count filter"),
        ("pages open", "pages missing"),
        ("pages open", "bad open"),
        ("sum books", "sum plain"),
        (
            "books filter - pages open",
            "books filter writer:author:authors:name writer open",
        ),
        ("writer pages", "writer writer"),
        ("writer pages", "foo pages"),
        ("writer pages", "writer -"),
        ("writer:author", "writer:id"),
        ("{item.percent}", "{item.id}"),
        ("{item.percent}", "{item.done}"),
        ("bind {item.key}", "checkbox {item.key}"),
        ("bind {item.key}", "button up Up\nbind {item.key}"),
        ("effect pages", "effect report"),
        ("bind {open}", "bind {report.done}"),
        ("bind {open}", "button set pages 3"),
        (
            "bind {open}",
            "button request change name:filter items:report filter",
        ),
    ] {
        let out = compile(&source.replace(from, to));
        assert!(!out.status.success() && out.stdout.is_empty(), "{to}");
    }
}

#[test]
#[ignore]
fn visual_bindings_validate_measures_and_preserve_storage_order() {
    let source = r#"title Data
signal rows = collection Row id:number,name:string,n:number
signal x = 6
computed current = x + 1
signal max = 10
persist rows sample
effect current
progress current max
plot bar rows name n
plot line rows id n
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH15 "));
    assert!(output.contains("G max 10\nP rows sample\nD current @2 + 1\nF current"));
    let mut ui = Runtime::load(&output).unwrap();
    ui.set_many(&[("x", 8), ("max", 12)]).unwrap();
    assert!(matches!(ui.nodes().next(), Some(Node::Progress(p)) if p.fraction() == 0.75));
    for (from, to) in [
        ("current max", "rows max"),
        ("current max", "current missing"),
        ("name n", "name name"),
        ("name n", "title n"),
        ("line rows", "line x"),
        ("bar rows", "area rows"),
    ] {
        let result = compile(&source.replace(from, to));
        assert!(!result.status.success() && result.stdout.is_empty(), "{to}");
    }
    let grouped = source.replace(
        "effect current",
        "aggregate groups = groupBy rows - - name -",
    );
    for spec in ["key sum", "key key", "id count", "key id"] {
        assert!(
            !compile(&grouped.replace("rows name n", &format!("groups {spec}")))
                .status
                .success()
        );
    }
}

#[test]
#[ignore]
fn checkboxes_require_writable_signals_and_support_component_scopes() {
    let source = r#"title Options
signal n = 1
signal text = ""
computed double = n + n
style checkbox accent=#006655
component Step flag:number caption:text
  checkbox $flag $caption
end
key step use Step flag=n caption="Enable preview"
checkbox n Mirror
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH16 "));
    assert!(output.contains("N X n Enable preview"));
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("step").unwrap();
    assert_eq!(ui.value("double"), Some(0));
    for (from, to) in [
        ("flag=n", "flag=double"),
        ("n Mirror", "text Mirror"),
        ("n Mirror", "n"),
        ("n Mirror", "other Mirror"),
        ("style checkbox", "style input"),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
    }
}

#[test]
#[ignore]
fn overlay_components_forward_actions_through_checked_edges() {
    let source = r#"title Stages
states 2
signal n = 0
computed total = n + 1
component Controls mode:number go:event
  column
    key pick select $mode|One|Two
    key confirm dialog $go Go|Next screen?|Continue to the next step.|Back|Next
  end
end
at 0 key form use Controls mode=n go="next"
at 1 key back tooltip prev Back|Previous screen
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH17 "));
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("form.pick").unwrap();
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(1));
    ui.click_named("form.confirm").unwrap();
    assert_eq!(ui.state(), 0);
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.state(), 1);
    ui.click_named("back").unwrap();
    assert_eq!(ui.state(), 0);
    for (from, to) in [
        ("mode=n", "mode=total"),
        ("One|Two", "One|"),
        ("Back|Next", "Back"),
        ("Back|Previous screen", "Back"),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
    }
}

#[test]
#[ignore]
fn dialog_components_validate_the_expanded_tree_and_navigate() {
    let source = r#"title Steps
states 2
component Form caption:text go:event
  modal $caption
    column
      key cancel close Cancel
      key apply commit $go Apply
    end
  end
end
at 0 key form use Form caption="Edit" go="next"
at 1 key back button prev Back
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH18 "));
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("form").unwrap();
    ui.click_named("form.cancel").unwrap();
    ui.click_named("form").unwrap();
    ui.click_named("form.apply").unwrap();
    assert_eq!(ui.dialog(), None);
    assert_eq!(ui.state(), 1);
    ui.click_named("back").unwrap();
    assert!(ui.click_named("form.apply").is_err());
    for (from, to) in [
        ("column", "row"),
        ("modal $caption", "column"),
        ("close Cancel", "popover Open|Title|Description"),
        (
            "close Cancel",
            "modal Nested\ncolumn\nclose Cancel\nend\nend",
        ),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
    }
}

#[test]
#[ignore]
fn menus_expand_checked_component_actions_and_navigation() {
    let source = r#"title Plans
states 2
signal n = 5
component Actions flag:number go:event reset:event
  column
    key pick choices $flag|Choose|5|First|12|Second
    key open menu Actions
      key forward menuitem $go Continue
      key clear divided $reset Clear
    end
  end
end
at 0 key form use Actions flag=n go="next" reset="set n 0"
at 1 key back button prev Back
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH19 "));
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("form.open").unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.state(), 1);
    assert!(ui.popup().is_none());
    ui.click_named("back").unwrap();
    ui.click_named("form.open").unwrap();
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(0));
    for (from, to) in [
        ("12|Second", "5|Second"),
        ("12|Second", "Second"),
        ("menuitem $go", "divided $go"),
        ("menuitem $go", "button $go"),
        ("menu Actions", "column"),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
    }
}

#[test]
#[ignore]
fn nested_menu_version_follows_component_expansion_and_all_screens() {
    let source = r#"title Layouts
states 2
signal n = 0
component Controls choice:number go:event
  column
    key pick select $choice|Small|Large
    key open menu Actions
      key back menuitem $go Go back
    end
  end
end
at 0 key next button next Settings
at 1 key settings modal Edit
  key controls use Controls choice=n go="prev"
end
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH20 "));
    assert!(Runtime::load(&output.replace("RSH20 ", "RSH19 ")).is_err());
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("next").unwrap();
    ui.click_named("settings").unwrap();
    ui.click_named("controls.pick").unwrap();
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(1));
    ui.click_named("controls.open").unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.state(), 0);
    assert!(ui.dialog().is_none() && ui.popup().is_none());

    let siblings = source.replace("modal Edit", "column");
    assert!(bundle(&siblings).starts_with("RSH19 "));
    let siblings = source.replace(
        "modal Edit",
        "modal Edit\ncolumn\nclose Done\nend\nend\nat 1 column",
    );
    assert!(bundle(&siblings).starts_with("RSH19 "));
    let select = "title Pick\nsignal n = 0\nmodal Settings\ncolumn\nselect n|A|B\nend\nend\n";
    assert!(bundle(select).starts_with("RSH20 "));
    let menu = select.replace("select n|A|B", "menu More\nmenuitem add n 1 Add\nend");
    assert!(bundle(&menu).starts_with("RSH20 "));
}

#[test]
#[ignore]
fn filtered_component_commands_navigate_from_inside_dialogs() {
    let source = r#"title Search
states 2
signal n = 0
component Find mode:number go:event update:event
  column
    key pick combo $mode|Choose|Find|No match|0|Small|5|Large
    key palette command Actions|Search|No actions
      menuitem $update Update
      menuitem $go Continue
    end
  end
end
at 0 key open modal Edit
  key form use Find mode=n go="next" update="add n 1"
end
at 1 button prev Back
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH21 "));
    let mut ui = Runtime::load(&output).unwrap();
    ui.click_named("open").unwrap();
    ui.click_named("form.pick").unwrap();
    ui.search_popup("large").unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("n"), Some(5));
    assert!(ui.dialog().is_some());
    ui.click_named("form.palette").unwrap();
    ui.search_popup("continue").unwrap();
    ui.accept_popup().unwrap();
    assert_eq!(ui.state(), 1);
    assert!(ui.dialog().is_none() && ui.popup_query().is_none());
    for (from, to) in [
        ("5|Large", "0|Large"),
        ("Actions|Search|", "Actions||"),
        ("menuitem $go", "button $go"),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
    }
}

#[test]
#[ignore]
fn collection_picker_checks_source_fields_bindings_and_row_commands() {
    let source = r#"title Pick
signal rows = collection Item id:number,title:string
signal selected = 0
signal status = ""
modal Open
column
pick rows - - title asc|title,id|Choose|Search|Empty|bind selected
pick rows -|title|Archive|Search|Empty|requestRow archive - status
end
end
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH22 "));
    let mut ui = Runtime::load(&output).unwrap();
    assert!(Runtime::load(&output.replace("RSH22", "RSH21")).is_err());
    assert!(ui.click(2).is_err());
    ui.click(0).unwrap();
    ui.click(2).unwrap();
    assert_eq!(ui.popup().unwrap().count, 0);
    assert!(ui.accept_popup().is_err());
    ui.dismiss_popup();
    ui.click(3).unwrap();
    assert!(ui.popup().unwrap().modal);
    assert_eq!(ui.dialog(), Some(0));
    for (from, to) in [
        ("pick rows", "pick missing"),
        ("title asc", "typo asc"),
        ("|title,id|", "|title,unknown|"),
        ("|title,id|", "|done|"),
        ("|title|", "|title}{item.id|"),
        ("bind selected", "bind status"),
        ("bind selected", "bind selected selected"),
        ("requestRow archive", "requestRow toggle"),
        ("archive - status", "archive - selected"),
        ("|Archive|", "||"),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
        assert!(Runtime::load(&output.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
#[ignore]
fn table_columns_are_checked_in_both_compiler_and_loader() {
    let source = r#"title Table
signal rows = collection Data id:number,name:string
signal n = 0
signal filter = ""
key a table rows filter - name asc|n 4|name 3 Display name|id 1 ID
key b table rows filter - name asc|n 4|name 3 Display name|id 1 ID
"#;
    let output = bundle(source);
    assert!(output.starts_with("RSH23 "));
    assert_eq!(output.matches("N J ").count(), 2);
    assert!(Runtime::load(&output.replace("RSH23", "RSH22")).is_err());
    let mut ui = Runtime::load(&output).unwrap();
    let (table, _) = ui.table(0).unwrap();
    assert!(!table.columns[0].numeric && table.columns[1].numeric);
    ui.sort_table(0, "name").unwrap();
    assert_eq!(ui.table(0).unwrap().0.sort, Some(("name".into(), true)));
    assert_eq!(ui.table(1).unwrap().0.sort, Some(("name".into(), false)));
    for (from, to) in [
        ("rows filter", "rows n"),
        ("|n 4", "|filter 4"),
        ("|n 4", "|n 0"),
        ("|n 4", "|n 33"),
        ("name asc", "name @n"),
        ("name asc", "unknown asc"),
        ("name 3", "name 0"),
        ("name 3", "name 101"),
        ("name 3", "missing 3"),
        ("|id 1 ID", "|name 1 ID"),
        ("|id 1 ID", "|id 1 "),
        ("|name 3 Display name|id 1 ID", ""),
    ] {
        assert!(!compile(&source.replace(from, to)).status.success(), "{to}");
        assert!(Runtime::load(&output.replace(from, to)).is_err(), "{to}");
    }
    let nested = source
        .replace("key a table", "modal Edit\ncolumn\nkey a table")
        .replace("key b table", "end\nend\nkey b table");
    assert!(!compile(&nested).status.success());
}

#[test]
#[ignore]
fn paged_tables_limit_edits_to_explicit_columns_of_persisted_records() {
    let source = "title Paged\nsignal books = collection Book id:number,title:string\nsignal n = 0\npersist books library\npagedTable books -|n 3|title 2 Title\n";
    let data = bundle(source);
    assert!(data.starts_with("RSH24 "));
    assert!(data.contains("N G books -|n 3|title 2 Title"));
    let writable = source.replace("title 2", "title! 2");
    Runtime::load(&bundle(&writable)).unwrap();
    let validated = writable.replace("title!", "title!required,maxLength=120");
    Runtime::load(&bundle(&validated)).unwrap();
    for rule in [
        "min=0",
        "min=3,max=1",
        "required,required",
        "maxLength=513",
        "maxLength=0",
        "required,",
        "unknown",
    ] {
        let key = format!("title!{rule}");
        assert!(!compile(&writable.replace("title!", &key)).status.success());
        assert!(Runtime::load(&data.replace("title 2", &format!("{key} 2"))).is_err());
    }
    assert!(
        !compile(&writable.replace("pagedTable", "table"))
            .status
            .success()
    );
    for field in ["id!", "title!", "missing!"] {
        let suffix = format!("|{field} 1 Extra");
        assert!(
            !compile(&format!("{}{suffix}\n", source.trim()))
                .status
                .success()
        );
        assert!(Runtime::load(&data.replace("2 Title", &format!("2 Title{suffix}"))).is_err());
    }
    Runtime::load(&data).unwrap();
    assert!(Runtime::load(&data.replace("RSH24", "RSH23")).is_err());
    assert!(Runtime::load(&data.replace("P books library\n", "")).is_err());
    assert!(
        !compile(&source.replace("persist books library\n", ""))
            .status
            .success()
    );
    for conflict in ["table books -|n 3|title 2 Title", "bind {books.open}"] {
        let invalid = compile(&format!("{source}{conflict}\n"));
        assert!(!invalid.status.success());
    }
    assert!(Runtime::load(&data.replace("N G", "N J books -|n 3|title 2 Title\nN G")).is_err());
}

#[test]
fn all_cli_names_inspect_the_same_legacy_bundle() {
    let dir = std::env::temp_dir().join(format!("rattle-native-cli-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("legacy.rshb");
    std::fs::write(&file, "RSH2 1 Demo\nN T Hello\nS 1:0:0").unwrap();
    let inspect = |bin: &str| {
        let out = Command::new(bin)
            .arg("inspect")
            .arg(&file)
            .output()
            .unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        String::from_utf8(out.stdout).unwrap()
    };
    let current = inspect(env!("CARGO_BIN_EXE_rattle-native"));
    assert!(current.contains("Hello"));
    assert_eq!(current, inspect(env!("CARGO_BIN_EXE_rtn")));
    assert_eq!(current, inspect(env!("CARGO_BIN_EXE_rsh")));
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
