use rattle_native::{Bridge, Runtime, bridge::Field, bridge_record};

bridge_record! { struct Line { id:i64, owner:i64, points:i64 } }
bridge_record! { struct Team { id:i64, name:String, weight:i64 } }
bridge_record! { struct Batch { lines:Vec<Line>, teams:Vec<Team> } }
bridge_record! { struct Input { mode:i64 } }

const DATA: &str = r#"RSH14 1 Summary
V lines Line id:number,owner:number,points:number
V teams Team id:number,name:string,weight:number
G mode 0
Q filter ""
Q status ""
M stats lines,teams lines.owner=teams
B total count lines filter label:owner:teams:name - all
B checked count lines filter label:owner:teams:name - done
D remaining @6 - @7
B points sum lines filter label:owner:teams:name points open
B weighted sum lines filter label:owner:teams:name,priority:owner:teams:weight priority all
B overview groupBy lines filter label:owner:teams:name label points
B byID groupBy lines - - owner -
F points
N B Load
N U lines -
W X {item.points}
N U overview -
W L {item.key} {item.count} {item.open} {item.completed} {item.percent} {item.sum}
N U byID -
W L {item.key} {item.percent}
N L {remaining} / {total}
S 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4
T 0 0 load mode:mode lines:lines,teams:teams status
"#;

fn registry() -> Bridge {
    let mut bridge = Bridge::default();
    bridge
        .register("load", |input: Input| {
            let name = if input.mode == 1 { "Gamma" } else { "Beta" };
            let points = match input.mode {
                2 => [i64::MAX, 1, 1, -2],
                3 => [i64::MAX, 1, 1, -1],
                4 => [i64::MAX, 1, -1, 0],
                _ => [4, 2, -1, 8],
            };
            let teams = vec![
                Team {
                    id: 10,
                    name: name.into(),
                    weight: 2,
                },
                Team {
                    id: 2,
                    name: "Alpha".into(),
                    weight: 5,
                },
            ];
            let lines = points
                .into_iter()
                .enumerate()
                .map(|(i, n)| Line {
                    id: i as i64 + 1,
                    owner: if input.mode == 5 {
                        88
                    } else if i == 3 {
                        2
                    } else {
                        10
                    },
                    points: n,
                })
                .collect();
            Ok(Batch { lines, teams })
        })
        .unwrap();
    bridge
}

fn load(ui: &mut Runtime, mode: i64) {
    ui.set_many(&[("mode", mode)]).unwrap();
    ui.click(0).unwrap();
    ui.wait_host().unwrap();
}

#[test]
fn summaries_follow_parent_edits_filtering_checkboxes_and_reload() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.install_bridge(registry()).unwrap();
    assert_eq!(ui.value("points"), Some(0));
    assert_eq!(ui.take_effects()[0].value, 0);
    load(&mut ui, 0);
    assert_eq!(ui.text("status"), Some("Ready"));
    assert_eq!(ui.value("total"), Some(4));
    assert_eq!(ui.value("points"), Some(13));
    assert_eq!(ui.value("weighted"), Some(11));
    let groups = ui.list_view(2).unwrap();
    assert_eq!(groups.field(0, "key"), Some(&Field::Text("Alpha".into())));
    assert_eq!(groups.field(1, "sum"), Some(&Field::Number(5)));
    assert_eq!(
        ui.list_view(3).unwrap().field(0, "key"),
        Some(&Field::Number(2))
    );
    ui.toggle_task(1, 1).unwrap();
    ui.set_text("filter", "beTA").unwrap();
    assert_eq!(ui.value("total"), Some(3));
    assert_eq!(ui.value("remaining"), Some(2));
    assert_eq!(ui.value("points"), Some(1));
    let groups = ui.list_view(2).unwrap();
    for (field, n) in [
        ("completed", 1),
        ("open", 2),
        ("percent", 33),
        ("count", 3),
        ("sum", 5),
    ] {
        assert_eq!(groups.field(0, field), Some(&Field::Number(n)));
    }
    assert!(ui.toggle_task(2, 1).is_err());
    assert!(ui.set_many(&[("total", 9)]).is_err());
    assert_eq!(
        ui.take_effects()
            .iter()
            .map(|e| e.value)
            .collect::<Vec<_>>(),
        [13, 9, 1]
    );
    load(&mut ui, 1);
    assert_eq!(ui.value("total"), Some(0));
    assert_eq!(ui.value("points"), Some(0));
    assert!(ui.list_view(2).unwrap().is_empty());
    ui.set_text("filter", "gamma").unwrap();
    ui.reload(&DATA.replace("points open", "points done"))
        .unwrap();
    assert_eq!(ui.value("points"), Some(4));
    assert_eq!(
        ui.list_view(2).unwrap().field(0, "key"),
        Some(&Field::Text("Gamma".into()))
    );
}

#[test]
fn invalid_references_and_overflow_preserve_prior_data_and_effects() {
    let mut ui = Runtime::load(DATA).unwrap();
    ui.install_bridge(registry()).unwrap();
    load(&mut ui, 0);
    ui.take_effects();
    for mode in [2, 3, 5] {
        load(&mut ui, mode);
        assert!(ui.text("status").unwrap().starts_with("Error:"), "{mode}");
        assert_eq!(ui.value("points"), Some(13));
        assert_eq!(
            ui.list_view(2).unwrap().field(1, "sum"),
            Some(&Field::Number(5))
        );
        assert!(ui.take_effects().is_empty());
    }
    load(&mut ui, 4);
    assert_eq!(ui.value("points"), Some(i64::MAX));
    assert!(ui.toggle_task(1, 3).is_err());
    assert!(!ui.tasks(1).unwrap()[2].done);
}

#[test]
fn groups_and_aggregates_cannot_be_written_or_forged() {
    for (before, after) in [
        ("RSH14", "RSH13"),
        ("count lines filter", "count lines mode"),
        ("count lines filter", "count lines missing"),
        ("points open", "owner closed"),
        ("points open", "label open"),
        ("label points", "label label"),
        ("label points", "unknown points"),
        ("label:owner:teams:name", "label:id:teams:name"),
        ("lines.owner=teams", ""),
        ("groupBy lines -", "groupBy overview -"),
        ("W L {item.key}", "W X {item.key}"),
        ("W L {item.key}", "W B remove Delete\nW L {item.key}"),
        ("{item.percent}", "{item.done}"),
        ("{item.percent}", "{item.id}"),
        ("{remaining}", "{overview.done}"),
        ("mode:mode", "mode:overview"),
        ("lines:lines", "lines:total"),
        ("lines:lines", "lines:overview"),
        ("N U byID -", "N U byID filter"),
        ("F points", "F overview"),
    ] {
        assert!(
            Runtime::load(&DATA.replace(before, after)).is_err(),
            "{after}"
        );
    }
}

#[test]
fn plain_list_counts_resolve_status_and_filter() {
    let mut ui = Runtime::load(
        r#"RSH14 1 Plain
J items
Q draft ""
Q filter ""
B matches count items filter - - open
N B Add
N U items -
W X {item.text}
S 1:0:0 2:0:1
A 0 0 push items draft
"#,
    )
    .unwrap();
    ui.set_text("draft", "Rust").unwrap();
    ui.click(0).unwrap();
    ui.set_text("filter", "rust").unwrap();
    assert_eq!(ui.value("matches"), Some(1));
    ui.toggle_task(1, 1).unwrap();
    assert_eq!(ui.value("matches"), Some(0));
}

#[cfg(feature = "sqlite")]
#[test]
fn sqlite_restores_sources_and_recomputes_views_after_a_failed_batch() {
    let root = std::env::temp_dir().join(format!("rsh-summary-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let mut ui = Runtime::load_in(DATA, &root).unwrap();
    ui.install_bridge(registry()).unwrap();
    load(&mut ui, 0);
    load(&mut ui, 2);
    assert!(ui.text("status").unwrap().contains("sum exceeds"));
    ui.toggle_task(1, 1).unwrap();
    ui.set_text("filter", "Alpha").unwrap();
    assert_eq!(ui.value("points"), Some(8));
    drop(ui);
    let ui = Runtime::load_in(DATA, &root).unwrap();
    assert_eq!(ui.value("points"), Some(9));
    assert_eq!(ui.value("remaining"), Some(3));
    assert_eq!(
        ui.list_view(2).unwrap().field(1, "completed"),
        Some(&Field::Number(1))
    );
    drop(ui);
    let db = rusqlite::Connection::open(root.join("stats/app.model.sqlite3")).unwrap();
    let members: i64 = db
        .query_row("SELECT count(*) FROM metadata", [], |r| r.get(0))
        .unwrap();
    assert_eq!(members, 2);
    drop(db);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn charts_follow_group_edits_and_reject_failed_transactions() {
    let data = DATA.replace("RSH14", "RSH15").replace(
        "S 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4",
        "N P checked total\nN Z bar overview key percent\nS 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4 6:0:5 7:0:6",
    );
    let mut ui = Runtime::load(&data).unwrap();
    ui.install_bridge(registry()).unwrap();
    let read = |ui: &Runtime| {
        let mut nodes = ui.nodes().skip(5);
        let Some(rattle_native::Node::Progress(progress)) = nodes.next() else {
            panic!()
        };
        let Some(rattle_native::Node::Chart(chart)) = nodes.next() else {
            panic!()
        };
        (progress.fraction(), chart.clone())
    };
    load(&mut ui, 0);
    let (_, initial) = read(&ui);
    ui.toggle_task(1, 1).unwrap();
    ui.set_text("filter", "beta").unwrap();
    let (ratio, bars) = read(&ui);
    assert_eq!(initial.values().collect::<Vec<_>>(), [0, 0]);
    assert_eq!(ratio, 1. / 3.);
    assert_eq!(bars.values().collect::<Vec<_>>(), [33]);
    assert_eq!(bars.label(0).as_deref(), Some("Beta"));
    assert_eq!(bars.label(1), None);
    load(&mut ui, 5);
    assert!(ui.text("status").unwrap().starts_with("Error:"));
    assert_eq!(read(&ui), (ratio, bars));
    ui.set_text("filter", "missing").unwrap();
    let (ratio, bars) = read(&ui);
    assert_eq!(ratio, 0.);
    assert_eq!(bars.values().len(), 0);
}
