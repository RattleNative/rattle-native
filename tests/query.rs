use rattle_native::{Bridge, Cell, ListAction, RowChange, Runtime, bridge::Field, bridge_record};
use std::sync::Arc;

bridge_record! { struct Group { id: i64, name: String, priority: i64 } }
bridge_record! { struct Item { id: i64, parent: i64, title: String } }
bridge_record! { struct Dataset { groups: Vec<Group>, items: Vec<Item> } }
bridge_record! { struct Form { name: String } }

const DATA: &str = r#"RSH13 1 Query
V groups Group id:number,name:string,priority:number
V items Item id:number,parent:number,title:string
Q filter ""
Q name ""
Q status ""
G order 1
M library groups,items items.parent=groups
N U groups -
W L {item.name}
W A rename name:name status Rename
N U items filter label:parent:groups:name,rank:parent:groups:priority label @order
W X {item.title} {item.label} {item.rank}
W A move - status Move
W B up Up
W B down Down
W B remove Delete
N U items - - id desc
W L {item.title}
N B Load
N B Add
S 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4
T 0 3 load name:name groups:groups,items:items status
C 0 4 append name:name items status
"#;

fn fixture() -> Runtime {
    load(|| Dataset {
        groups: vec![
            Group {
                id: 1,
                name: "Zulu".into(),
                priority: -1,
            },
            Group {
                id: 2,
                name: "Beta".into(),
                priority: 10,
            },
        ],
        items: vec![
            Item {
                id: 2,
                parent: 1,
                title: "two".into(),
            },
            Item {
                id: 10,
                parent: 2,
                title: "ten".into(),
            },
            Item {
                id: 1,
                parent: 1,
                title: "one".into(),
            },
        ],
    })
}

fn load(dataset: fn() -> Dataset) -> Runtime {
    let mut bridge = Bridge::default();
    bridge
        .register("load", move |_: Form| Ok(dataset()))
        .unwrap();
    bridge
        .register_row_with("rename", |mut row: Group, input: Form| {
            row.name = input.name;
            Ok(RowChange::Update(row))
        })
        .unwrap();
    bridge
        .register_row("move", |mut row: Item| {
            row.parent = 2;
            Ok(RowChange::Update(row))
        })
        .unwrap();
    bridge
        .register_insert("append", |id, form: Form| {
            Ok(Item {
                id,
                parent: 1,
                title: form.name,
            })
        })
        .unwrap();
    let mut ui = Runtime::load_with_list_limit(DATA, None, 10_000).unwrap();
    ui.install_bridge(bridge).unwrap();
    ui.click(3).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    ui
}

fn ids(ui: &Runtime, slot: usize) -> Vec<u64> {
    let list = ui.list_view(slot).unwrap();
    list.tasks()
        .enumerate()
        .map(|(i, t)| {
            assert_eq!(list.position(t.id), Some(i));
            t.id
        })
        .collect()
}

#[test]
fn parent_changes_reindex_only_affected_labels_and_preserve_command_schema() {
    let mut ui = fixture();
    assert_eq!(ids(&ui, 1), [10, 2, 1]);
    let unchanged = ui.list_view(1).unwrap().row(0).unwrap().clone();
    let changed = ui.list_view(1).unwrap().row(1).unwrap().clone();
    ui.set_text("filter", "ZULU").unwrap();
    assert_eq!(ids(&ui, 1), [2, 1]);
    ui.set_text("name", "Alpha").unwrap();
    ui.request_row(0, 1, "rename").unwrap();
    ui.wait_host().unwrap();
    assert!(ids(&ui, 1).is_empty());
    ui.set_text("filter", "").unwrap();
    assert_eq!(ids(&ui, 1), [2, 1, 10]);
    let list = ui.list_view(1).unwrap();
    assert!(Arc::ptr_eq(&unchanged, list.row(2).unwrap()));
    assert!(!Arc::ptr_eq(&changed, list.row(0).unwrap()));
    assert_eq!(
        list.row(0).unwrap().cells[0],
        Cell::Checkbox("two Alpha -1".into())
    );
    assert_eq!(list.field(0, "label"), Some(&Field::Text("Alpha".into())));
    assert_eq!(list.field(0, "rank"), Some(&Field::Number(-1)));
    assert!(!list.record(0).unwrap().contains_key("label"));
    ui.set_text("filter", "aLPhA").unwrap();
    ui.request_row(1, 2, "move").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    assert_eq!(ids(&ui, 1), [1]);
    ui.set_text("filter", "beta").unwrap();
    assert_eq!(ids(&ui, 1), [2, 10]);
}

#[test]
fn filtered_sorted_actions_use_source_ids_and_never_persist_display_order() {
    let mut ui = fixture();
    assert_eq!(ids(&ui, 2), [10, 2, 1]);
    ui.set_many(&[("order", -1)]).unwrap();
    assert_eq!(ids(&ui, 1), [2, 1, 10]);
    assert!(ui.list_action(1, 1, ListAction::Up).is_err());
    ui.toggle_task(1, 1).unwrap();
    assert!(ui.tasks(2).unwrap()[2].done);
    ui.set_text("filter", "zul").unwrap();
    ui.set_many(&[("order", 0)]).unwrap();
    assert!(ui.toggle_task(1, 10).is_err());
    ui.list_action(1, 1, ListAction::Up).unwrap();
    assert_eq!(ids(&ui, 1), [1, 2]);
    ui.set_many(&[("order", 1)]).unwrap();
    ui.set_text("name", "new").unwrap();
    ui.click(4).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ids(&ui, 1), [1, 2, 11]);
    ui.remove_task(1, 2).unwrap();
    ui.set_text("filter", "").unwrap();
    assert_eq!(ids(&ui, 1), [10, 1, 11]);
    assert_eq!(ids(&ui, 2), [11, 10, 1]);
    ui.set_many(&[("order", 0)]).unwrap();
    assert_eq!(ids(&ui, 1), [1, 10, 11]);
    ui.reload(&DATA.replace("label @order", "rank asc"))
        .unwrap();
    assert_eq!(ids(&ui, 1), [1, 11, 10]);
    ui.reload(&DATA.replace("label @order", "- -")).unwrap();
    assert_eq!(ids(&ui, 1), [1, 10, 11]);
}

#[test]
fn query_loader_rejects_unbound_aliases_wrong_paths_and_bad_ordering() {
    for (from, to) in [
        ("RSH13", "RSH12"),
        (" items.parent=groups", ""),
        ("label:parent", "title:parent"),
        ("label:parent", "done:parent"),
        ("rank:parent", "label:parent"),
        ("label:parent", "label:id"),
        ("parent:groups:name", "parent:items:title"),
        ("parent:groups:name", "parent:groups:unknown"),
        ("label @order", "missing desc"),
        ("label @order", "label @name"),
        ("label @order", "label @missing"),
        ("label @order", "label none"),
        ("label @order", "- asc"),
        ("id desc", "id desc extra"),
        ("{item.label}", "{item.unknown}"),
    ] {
        assert!(Runtime::load(&DATA.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn large_query_tracks_parent_renames_across_filters_and_pages() {
    let mut ui = load(|| Dataset {
        groups: (1..=100)
            .map(|id| Group {
                id,
                name: format!("Team {id:03}"),
                priority: id,
            })
            .collect(),
        items: (1..=10_000)
            .map(|id| Item {
                id,
                parent: (id - 1) % 100 + 1,
                title: format!("Item {id:05}"),
            })
            .collect(),
    });
    let dashboard = DATA.replace("RSH13", "RSH14")
        .replace("N U groups -", "B matches count items filter label:parent:groups:name,rank:parent:groups:priority - all
B teams groupBy items filter label:parent:groups:name,rank:parent:groups:priority label rank
N U groups -")
        .replace("N B Add", "N B Add\nN U teams -\nW L {item.key} {item.completed} {item.sum}")
        .replace("5:0:4","5:0:4 6:0:5");
    ui.reload(&dashboard).unwrap();
    assert_eq!(ui.list_view(5).unwrap().len(), 100);
    let cached = ui.list_view(1).unwrap().row(9_999).unwrap().clone();
    for order in [-1, 0, 1] {
        ui.set_many(&[("order", order)]).unwrap();
        for text in ["t", "TEAM", "team 04", "team 042", "Item 09942", ""] {
            ui.set_text("filter", text).unwrap();
            let result = ids(&ui, 1);
            assert_eq!(ui.value("matches"), Some(result.len() as i64));
            match text {
                "team 04" => assert_eq!(result.len(), 1000),
                "team 042" => {
                    assert_eq!(result, (0..100).map(|i| i * 100 + 42).collect::<Vec<_>>())
                }
                "Item 09942" => assert_eq!(result, [9942]),
                _ => {
                    assert_eq!(result.len(), 10_000);
                    assert_eq!(result[0], if order < 0 { 100 } else { 1 });
                }
            }
        }
    }
    ui.set_text("filter", "Team 042").unwrap();
    ui.toggle_task(1, 9942).unwrap();
    ui.set_text("name", "新專案").unwrap();
    ui.request_row(0, 42, "rename").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.text("status"), Some("Ready"));
    assert!(ids(&ui, 1).is_empty());
    assert!(ui.list_view(5).unwrap().is_empty());
    ui.set_text("filter", "專案").unwrap();
    let teams = ui.list_view(5).unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams.field(0, "completed"), Some(&Field::Number(1)));
    assert_eq!(teams.field(0, "percent"), Some(&Field::Number(1)));
    assert_eq!(teams.field(0, "sum"), Some(&Field::Number(4200)));
    assert_eq!(ui.list_view(1).unwrap().position(9942), Some(99));
    assert!(ui.tasks(1).unwrap()[99].done);
    ui.set_text("filter", "").unwrap();
    let list = ui.list_view(1).unwrap();
    assert!(Arc::ptr_eq(
        &cached,
        list.row(list.position(10_000).unwrap()).unwrap()
    ));
}

fn picker_bundle() -> String {
    DATA.replace("RSH13", "RSH22")
        .replace("G order", "G selected 0\nG order")
        .replace("N B Add", "N B Add
N O pick items filter label:parent:groups:name label @order|label|Choose|Search|Empty|bind selected
N O pick items filter label:parent:groups:name label @order|label,title|Move|Search|Empty|requestRow move - status")
        .replace("5:0:4", "5:0:4 6:0:5 7:0:6")
}

#[test]
fn picker_tracks_identity_through_reorder_duplicate_labels_and_live_replies() {
    let mut ui = fixture();
    ui.reload(&picker_bundle()).unwrap();
    assert!(ui.request_row(6, 1, "move").is_err());
    ui.click(5).unwrap();
    let revision = ui.revision();
    ui.search_popup("ZL").unwrap();
    assert_eq!(ui.popup().unwrap().count, 2);
    assert_eq!(ui.popup_row_id(0), Some(2));
    assert_eq!(ui.popup_row_id(1), Some(1));
    assert_eq!(ui.popup_row_id(2), None);
    ui.focus_popup(1).unwrap();
    assert_eq!(ui.revision(), revision);
    ui.set_many(&[("order", -1)]).unwrap();
    assert_eq!(ui.popup_source_index(1), Some(1));
    ui.accept_popup().unwrap();
    assert_eq!(ui.value("selected"), Some(1));
    assert_eq!(ui.overlay(5).unwrap().label(), "Zulu");
    ui.click(5).unwrap();
    ui.set_many(&[("order", 1)]).unwrap();
    assert_eq!(ui.popup().unwrap().focus, 2);
    assert_eq!(ui.popup_row_id(2), Some(1));
    ui.dismiss_popup();

    ui.set_text("name", "台北工作室").unwrap();
    ui.request_row(0, 1, "rename").unwrap();
    ui.click(6).unwrap();
    ui.focus_popup(2).unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.overlay(5).unwrap().label(), "台北工作室");
    assert_eq!(ui.popup_row_id(ui.popup().unwrap().focus), Some(1));
    ui.search_popup("作室 台工").unwrap();
    assert_eq!(ui.popup().unwrap().count, 2);
    ui.focus_popup(1).unwrap();
    ui.accept_popup().unwrap();
    ui.wait_host().unwrap();
    assert_eq!(ui.overlay(5).unwrap().label(), "Beta");
    assert_eq!(ids(&ui, 1), [10, 1, 2]);
    ui.click(6).unwrap();
    ui.focus_popup(1).unwrap();
    ui.set_text("filter", "two").unwrap();
    assert!(ui.popup().is_none());
    assert!(ui.accept_popup().is_err());
    assert_eq!(ui.overlay(5).unwrap().label(), "Choose");
    assert_eq!(ui.value("selected"), Some(1));
    ui.set_text("filter", "").unwrap();
    assert_eq!(ui.overlay(5).unwrap().label(), "Beta");
    ui.remove_task(1, 1).unwrap();
    assert_eq!(ui.overlay(5).unwrap().label(), "Choose");
}

#[test]
fn picker_ranks_contiguous_matches_and_preserves_source_order_on_ties() {
    let mut ui = load(|| Dataset {
        groups: ["Riddle stone", "Rust", "Rustic", "rst", "A rst", "Test"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Group {
                id: i as i64 + 1,
                name: name.into(),
                priority: 0,
            })
            .collect(),
        items: (1..=6)
            .map(|id| Item {
                id,
                parent: id,
                title: id.to_string(),
            })
            .collect(),
    });
    ui.reload(&picker_bundle()).unwrap();
    ui.set_many(&[("order", 0)]).unwrap();
    ui.click(5).unwrap();
    ui.search_popup("  RsT  ").unwrap();
    assert_eq!(
        (0..5)
            .map(|i| ui.popup_row_id(i).unwrap())
            .collect::<Vec<_>>(),
        [4, 5, 2, 3, 1]
    );
    ui.search_popup("nobody").unwrap();
    assert_eq!(ui.popup().unwrap().count, 0);
    assert!(ui.accept_popup().is_err());
    assert!(ui.search_popup("a\nb").is_err());
    ui.search_popup("").unwrap();
    assert_eq!(ui.popup().unwrap().count, 6);
    assert!(ui.reload("RSH22 bad").is_err());
    assert!(ui.popup().is_some());
    ui.reload(&picker_bundle()).unwrap();
    assert!(ui.popup().is_none());
}

fn table_bundle() -> String {
    let spec = "N J items filter label:parent:groups:name,rank:parent:groups:priority - -|selected 2|title 3 Title|label 2 Group|rank 1 Priority";
    DATA.replace("RSH13", "RSH23")
        .replace("G order", "G selected 0\nG order")
        .replace(
            "N B Add",
            &format!("N B Add\n{spec}\n{spec}\nN M Open\nN C\nN K Close"),
        )
        .replace("5:0:4", "5:0:4 6:0:5 7:0:6 8:0:7 9:8:8 10:9:9")
}

fn table_ids(ui: &Runtime, slot: usize) -> Vec<u64> {
    let (table, rows) = ui.table(slot).unwrap();
    table.window(rows).map(|i| rows.id_at(i).unwrap()).collect()
}

#[test]
fn table_sorts_projected_and_numeric_columns_without_changing_source_order() {
    let mut ui = fixture();
    ui.reload(&table_bundle()).unwrap();
    assert_eq!(table_ids(&ui, 5), [2, 10]);
    ui.sort_table(5, "label").unwrap();
    assert_eq!(table_ids(&ui, 5), [10, 2]);
    assert_eq!(table_ids(&ui, 6), [2, 10]);
    ui.sort_table(5, "label").unwrap();
    assert_eq!(table_ids(&ui, 5), [2, 1]);
    ui.sort_table(5, "label").unwrap();
    assert_eq!(table_ids(&ui, 5), [2, 10]);
    assert!(ui.table(5).unwrap().0.sort.is_none());
    ui.sort_table(5, "rank").unwrap();
    assert_eq!(table_ids(&ui, 5), [2, 1]);
    ui.sort_table(5, "title").unwrap();
    assert_eq!(table_ids(&ui, 5), [1, 10]);
    ui.select_table_row(5, 2).unwrap();
    assert_eq!(table_ids(&ui, 5), [10, 2]);
    assert_eq!(ui.value("selected"), Some(2));
    assert_eq!(ids(&ui, 2), [10, 2, 1]);
    assert!(ui.sort_table(5, "parent").is_err());
    assert!(ui.select_table_row(5, 99).is_err());
    assert!(ui.list_view(5).is_err());
    ui.click(7).unwrap();
    assert!(ui.sort_table(5, "label").is_err());
    assert!(ui.scroll_table(5, -1).is_err());
    assert!(ui.select_table_row(5, 10).is_err());
    ui.dismiss_dialog();
    assert_eq!(ui.value("selected"), Some(2));
}

#[test]
fn table_reconciles_filters_parent_edits_and_selection_by_id() {
    let mut ui = fixture();
    ui.reload(&table_bundle()).unwrap();
    assert!(ui.scroll_table(5, isize::MAX).unwrap());
    assert!(!ui.scroll_table(5, 1).unwrap());
    assert_eq!(table_ids(&ui, 5), [10, 1]);
    assert_eq!(table_ids(&ui, 6), [2, 10]);
    assert!(ui.scroll_table(5, isize::MIN).unwrap());
    ui.set_many(&[("selected", 1)]).unwrap();
    assert_eq!(table_ids(&ui, 5), [10, 1]);
    ui.set_text("filter", "beta").unwrap();
    assert_eq!(table_ids(&ui, 5), [10]);
    assert!(ui.select_table_row(5, 1).is_err());
    ui.set_text("filter", "missing").unwrap();
    assert!(table_ids(&ui, 5).is_empty());
    ui.sort_table(5, "label").unwrap();
    ui.set_text("filter", "").unwrap();
    assert_eq!(ui.value("selected"), Some(1));
    assert_eq!(table_ids(&ui, 5), [2, 1]);
    ui.set_text("name", "Alpha").unwrap();
    ui.request_row(0, 1, "rename").unwrap();
    ui.wait_host().unwrap();
    assert_eq!(table_ids(&ui, 5), [1, 10]);
    ui.remove_task(1, 1).unwrap();
    assert_eq!(table_ids(&ui, 5), [2, 10]);
    assert_eq!(ui.value("selected"), Some(1));
}
