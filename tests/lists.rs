use rattle_native::{ListAction, Runtime};
use std::{fs, path::PathBuf, process::Command};

const DATA: &str = r#"RSH5 1 Demo
Q draft ""
Q query ""
J tasks
F draft
P tasks sample
K 1 field
K 2 add
K 3 list
N I draft
N B Add
N U tasks query
W R
W X {item.text}
W B up ↑
W B remove ×
W E
N L {tasks.done} complete
S 1:0:0 2:0:1 3:0:2 4:0:3
A 0 1 push tasks draft"#;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rsh-list-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join("sample/tasks.rshdata")
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn loader_rejects_untrusted_templates_and_paths() {
    assert!(Runtime::load(DATA).is_ok());
    for (from, to) in [
        ("RSH5", "RSH4"),
        ("sample", "../escape"),
        ("P tasks", "P draft"),
        ("P tasks sample", "P tasks a\nP tasks b"),
        ("U tasks query", "U tasks tasks"),
        ("U tasks", "U draft"),
        ("W X", "W Q"),
        ("W E", "W E\nW E"),
        ("W E\n", ""),
        ("item.text", "name"),
        ("B up", "B drop"),
        ("W R", "W C\nW E\nW R"),
    ] {
        assert!(
            Runtime::load(&DATA.replace(from, to)).is_err(),
            "{from} -> {to}"
        );
    }
}

#[test]
fn persisted_list_restores_order_ids_counts_and_status_only() {
    let dir = Temp::new();
    {
        let mut ui = Runtime::load_in(DATA, &dir.0).unwrap();
        assert!(Runtime::load_in(DATA, &dir.0).is_err());
        for name in ["中文 \u{1f980}", "B", "C"] {
            ui.edit(0, name).unwrap();
            ui.submit(0).unwrap();
        }
        ui.toggle_task(2, 1).unwrap();
        ui.list_action(2, 2, ListAction::Up).unwrap();
        ui.remove_task(2, 3).unwrap();
        ui.edit(0, "private draft").unwrap();
        ui.set_text("query", "private search").unwrap();
    }
    assert!(!fs::read_to_string(dir.file()).unwrap().contains("private"));
    let mut ui = Runtime::load_in(DATA, &dir.0).unwrap();
    let rows = ui.tasks(2).unwrap();
    assert_eq!(rows[0].id, 2);
    assert_eq!(rows[1].text, "中文 🦀");
    assert!(rows[1].done);
    assert_eq!(ui.text("draft"), Some(""));
    assert_eq!(
        ui.nodes().last(),
        Some(&rattle_native::Node::Text("1 complete".into()))
    );
    ui.edit(0, "D").unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.tasks(2).unwrap()[2].id, 4);
    assert!(Runtime::load(DATA).unwrap().tasks(2).unwrap().is_empty());
}

#[test]
fn failed_rename_rolls_back_input_rows_ids_and_notifications() {
    let dir = Temp::new();
    let mut ui = Runtime::load_in(DATA, &dir.0).unwrap();
    fs::create_dir(dir.file()).unwrap();
    ui.edit(0, "Keep me").unwrap();
    ui.take_text_effects();
    assert!(ui.submit(0).is_err());
    assert_eq!(ui.text("draft"), Some("Keep me"));
    assert!(ui.take_text_effects().is_empty());
    assert!(ui.tasks(2).unwrap().is_empty());
    fs::remove_dir(dir.file()).unwrap();
    ui.submit(0).unwrap();
    assert_eq!(ui.tasks(2).unwrap()[0].id, 1);
}

#[test]
fn invalid_snapshots_remain_untouched() {
    let dir = Temp::new();
    fs::create_dir(dir.0.join("sample")).unwrap();
    for bad in [
        "",
        "RSH-LIST-1 1 1\n",
        "RSH-LIST-1 0 1\n1\t0\ttext\n",
        "RSH-LIST-1 2 2\n1\t0\ta\n1\t1\tb\n",
        "RSH-LIST-1 1 1\n1\t0\ttruncated",
        "RSH-LIST-1 1 1\n1\t0\tbad\tdata\n",
        "RSH-LIST-1 1 1\n1\t2\tdata\n",
        &"x".repeat(80000),
    ] {
        fs::write(dir.file(), bad).unwrap();
        assert!(Runtime::load_in(DATA, &dir.0).is_err());
        assert_eq!(fs::read_to_string(dir.file()).unwrap(), bad);
    }
}

#[test]
fn cli_prefers_explicit_rtn_settings_and_reports_the_effective_name() {
    let dir = Temp::new();
    let bundle = dir.0.join("settings.rshb");
    fs::write(&bundle, DATA).unwrap();
    let run = |command: &str, settings: &[(&str, &str)]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rtn"));
        for prefix in ["RTN", "RSH"] {
            for key in ["LIST_LIMIT", "SAVE_MODE", "TABLE_WRITES", "RENDERER"] {
                cmd.env_remove(format!("{prefix}_{key}"));
            }
        }
        cmd.arg(command)
            .arg(&bundle)
            .arg("--data-dir")
            .arg(&dir.0)
            .env("SDL_VIDEO_DRIVER", "unavailable")
            .envs(settings.iter().copied())
            .output()
            .unwrap()
    };
    let rejected = |settings: &[(&str, &str)], name: &str| {
        let out = run("run", settings);
        let message = String::from_utf8(out.stderr).unwrap();
        assert!(!out.status.success() && message.contains(name), "{message}");
    };
    assert!(
        run(
            "inspect",
            &[("RTN_LIST_LIMIT", "1"), ("RSH_LIST_LIMIT", "bad")]
        )
        .status
        .success()
    );
    rejected(&[("RSH_LIST_LIMIT", "bad")], "RSH_LIST_LIMIT");
    rejected(
        &[("RTN_LIST_LIMIT", ""), ("RSH_LIST_LIMIT", "1")],
        "RTN_LIST_LIMIT",
    );
    rejected(&[("RSH_SAVE_MODE", "bad")], "RSH_SAVE_MODE");
    rejected(
        &[("RTN_SAVE_MODE", "bad"), ("RSH_SAVE_MODE", "sync")],
        "RTN_SAVE_MODE",
    );
    #[cfg(feature = "desktop")]
    {
        rejected(
            &[
                ("RTN_SAVE_MODE", "sync"),
                ("RSH_SAVE_MODE", "bad"),
                ("RSH_RENDERER", "bad"),
            ],
            "RSH_RENDERER",
        );
        rejected(
            &[("RTN_RENDERER", ""), ("RSH_RENDERER", "cairo")],
            "RTN_RENDERER",
        );
        #[cfg(feature = "sqlite")]
        {
            rejected(&[("RSH_TABLE_WRITES", "bad")], "RSH_TABLE_WRITES");
            rejected(
                &[("RTN_TABLE_WRITES", "bad"), ("RSH_TABLE_WRITES", "sync")],
                "RTN_TABLE_WRITES",
            );
        }
    }
}

#[test]
fn inspect_uses_storage_only_on_request() {
    let dir = Temp::new();
    let bundle = dir.0.join("demo.rshb");
    fs::write(&bundle, DATA).unwrap();
    let run = |persist: bool, actions: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rsh"));
        cmd.arg("inspect").arg(&bundle).env("XDG_DATA_HOME", &dir.0);
        if persist {
            cmd.arg("--data-dir").arg(&dir.0);
        }
        let out = cmd.args(actions).output().unwrap();
        assert!(out.status.success(), "{:?}", out.stderr);
        String::from_utf8(out.stdout).unwrap()
    };
    run(
        true,
        &[
            "@field=A",
            "@add",
            "@field=B",
            "@add",
            "@list:up:2",
            "@list:toggle:2",
        ],
    );
    assert!(!run(false, &[]).contains("#2"));
    let text = run(true, &[]);
    assert!(text.find("#2 [x]").unwrap() < text.find("#1 [ ]").unwrap());
    assert!(text.contains("Checkbox(\"B\")"));
}

#[test]
fn reload_keeps_drafts_filters_list_identity_and_store_lock() {
    let dir = Temp::new();
    let mut ui = Runtime::load_in(DATA, &dir.0).unwrap();
    for name in ["A", "B", "C"] {
        ui.edit(0, name).unwrap();
        ui.submit(0).unwrap();
    }
    ui.toggle_task(2, 2).unwrap();
    ui.remove_task(2, 3).unwrap();
    ui.edit(0, "draft").unwrap();
    ui.set_text("query", "B").unwrap();
    ui.take_text_effects();
    let next = DATA
        .replace("Q draft", "G extra 1\nQ draft")
        .replace(" complete", " finished");
    ui.reload(&next).unwrap();
    assert!(Runtime::load_in(DATA, &dir.0).is_err());
    assert!(ui.take_text_effects().is_empty());
    assert_eq!(ui.text("draft"), Some("draft"));
    assert_eq!(ui.text("query"), Some("B"));
    assert_eq!(ui.list_view(2).unwrap().rows().len(), 1);
    let visible = ui.tasks(2).unwrap();
    assert_eq!(visible[0].id, 2);
    assert!(visible[0].done);
    assert_eq!(
        ui.nodes().last(),
        Some(&rattle_native::Node::Text("1 finished".into()))
    );
    ui.submit(0).unwrap();
    ui.reload(&DATA.replace("sample", "other")).unwrap();
    assert!(ui.tasks(2).unwrap().is_empty());
    let saved = Runtime::load_in(DATA, &dir.0).unwrap();
    assert_eq!(saved.tasks(2).unwrap()[2].id, 4);
}

#[test]
fn expanded_limit_round_trips_and_survives_reload_without_changing_defaults() {
    let dir = Temp::new();
    fs::create_dir(dir.0.join("sample")).unwrap();
    let mut data = String::from("RSH-LIST-1 10000 10000\n");
    for id in 1..=10000 {
        data.push_str(&format!("{id}\t0\tItem {id}\n"));
    }
    fs::write(dir.file(), &data).unwrap();
    assert!(Runtime::load_in(DATA, &dir.0).is_err());
    assert!(Runtime::load_with_list_limit(DATA, Some(&dir.0), 9999).is_err());
    assert!(Runtime::load_with_list_limit(DATA, None, 10001).is_err());
    assert!(Runtime::load_with_list_limit(DATA, None, 0).is_err());
    assert_eq!(fs::read_to_string(dir.file()).unwrap(), data);
    let open = || Runtime::load_with_list_limit(DATA, Some(&dir.0), 10000).unwrap();
    let mut ui = open();
    ui.reload(DATA).unwrap();
    let list = ui.list_view(2).unwrap();
    assert_eq!(list.len(), 10000);
    assert!(list.row(10000).is_none());
    let last = list.row(9999).unwrap().clone();
    ui.edit(0, "new").unwrap();
    assert!(ui.submit(0).is_err());
    assert_eq!(ui.text("draft"), Some("new"));
    ui.remove_task(2, 1).unwrap();
    ui.submit(0).unwrap();
    let list = ui.list_view(2).unwrap();
    assert_eq!(list.position(10000), Some(9998));
    assert!(std::sync::Arc::ptr_eq(&last, list.row(9998).unwrap()));
    drop(ui);
    let mut ui = open();
    ui.set_text("query", "new").unwrap();
    let list = ui.list_view(2).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list.row(0).unwrap().task.id, 10001);
}

#[test]
fn indexed_views_follow_swaps_hidden_rows_and_page_boundaries() {
    let data = DATA
        .replace("Q query \"\"", "Q query \"\"\nQ other \"\"")
        .replace(
            "S 1:0:0 2:0:1 3:0:2 4:0:3",
            "N U tasks other\nW X {item.text}\nS 1:0:0 2:0:1 3:0:2 4:0:3 5:0:4",
        );
    let mut ui = Runtime::load_with_list_limit(&data, None, 500).unwrap();
    let mut model = Vec::new();
    for id in 1..=200 {
        let text = match id % 5 {
            0 => format!("東京 ABCabc {id}"),
            1 => format!("서울 Abc {id}"),
            2 => format!("Crème {id}"),
            3 => format!("İstanbul {id}"),
            _ => format!("x🦀{id}"),
        };
        ui.set_text("draft", &text).unwrap();
        ui.submit(0).unwrap();
        model.push(rattle_native::Task {
            id,
            text,
            done: false,
        });
    }
    let check = |ui: &Runtime, model: &[rattle_native::Task]| {
        for (slot, name) in [(2, "query"), (4, "other")] {
            let q = ui.text(name).unwrap().trim().to_lowercase();
            let expected: Vec<_> = model
                .iter()
                .filter(|t| t.text.to_lowercase().contains(&q))
                .collect();
            let list = ui.list_view(slot).unwrap();
            assert_eq!(ui.tasks(slot).unwrap(), expected);
            for (i, t) in expected.iter().enumerate() {
                assert_eq!(list.position(t.id), Some(i));
                assert_eq!(&list.rows()[i].task, *t);
            }
        }
        let done = model.iter().filter(|t| t.done).count();
        assert_eq!(
            ui.nodes().nth(3),
            Some(&rattle_native::Node::Text(format!("{done} complete")))
        );
    };
    ui.set_text("other", "東京").unwrap();
    for q in [
        "  ABC  ", "İS", "🦀", "x", "è", "abcabc", "京", "crÈME", "001", " 없는 ", "  ", "abc",
    ] {
        ui.set_text("query", q).unwrap();
        check(&ui, &model);
    }
    // The move crosses pages and only one of the items matches the second view.
    ui.list_action(2, 65, ListAction::Up).unwrap();
    model.swap(64, 60);
    check(&ui, &model);
    ui.toggle_task(4, 65).unwrap();
    model[60].done = true;
    check(&ui, &model);
    for id in [65, 1, 200, 130, 131] {
        ui.remove_task(2, id).unwrap();
        model.retain(|task| task.id != id);
        check(&ui, &model);
    }
    ui.set_text("query", "").unwrap();
    check(&ui, &model);
}

#[test]
fn background_writes_drain_on_drop_and_transfer_the_lock_on_reload() {
    use rattle_native::{SaveMode, SaveStatus};
    let dir = Temp::new();
    let mut ui = Runtime::load_with_options(DATA, Some(&dir.0), 500, SaveMode::Background).unwrap();
    for i in 0..200 {
        ui.edit(0, &format!("entry {i}")).unwrap();
        ui.submit(0).unwrap();
        if i == 91 {
            ui.reload(DATA).unwrap();
            assert!(Runtime::load_in(DATA, &dir.0).is_err());
        }
    }
    ui.flush_saves().unwrap();
    assert_eq!(ui.save_status(), SaveStatus::Saved);
    ui.remove_task(2, 200).unwrap();
    ui.toggle_task(2, 71).unwrap();
    ui.list_action(2, 71, ListAction::Up).unwrap();
    drop(ui);
    let mut saved = Runtime::load_with_list_limit(DATA, Some(&dir.0), 500).unwrap();
    let rows = saved.tasks(2).unwrap();
    assert_eq!(rows.len(), 199);
    assert_eq!(rows[69].id, 71);
    assert!(rows[69].done);
    saved.edit(0, "new").unwrap();
    saved.submit(0).unwrap();
    assert_eq!(saved.list_view(2).unwrap().row(199).unwrap().task.id, 201);
}

#[test]
fn failed_background_save_is_retryable_and_blocks_namespace_switch() {
    use rattle_native::{SaveMode, SaveStatus};
    let dir = Temp::new();
    let mut ui = Runtime::load_with_options(DATA, Some(&dir.0), 128, SaveMode::Background).unwrap();
    fs::create_dir(dir.file()).unwrap();
    ui.edit(0, "Unsaved").unwrap();
    ui.submit(0).unwrap();
    assert!(ui.flush_saves().is_err());
    assert_eq!(ui.save_status(), SaveStatus::Failed);
    assert_eq!(ui.tasks(2).unwrap()[0].text, "Unsaved");
    ui.reload(DATA).unwrap();
    assert_eq!(ui.save_status(), SaveStatus::Failed);
    let other = DATA.replace("sample", "other");
    assert!(ui.reload(&other).is_err());
    ui.toggle_task(2, 1).unwrap();
    assert!(ui.flush_saves().is_err());
    fs::remove_dir(dir.file()).unwrap();
    ui.flush_saves().unwrap();
    ui.reload(&other).unwrap();
    let saved = Runtime::load_in(DATA, &dir.0).unwrap();
    assert!(saved.tasks(2).unwrap()[0].done);
}

#[test]
fn moving_past_a_filtered_boundary_preserves_cached_identity() {
    let mut ui = Runtime::load(DATA).unwrap();
    for text in ["hidden", "needle", "needle again"] {
        ui.edit(0, text).unwrap();
        ui.submit(0).unwrap();
    }
    ui.set_text("query", "needle").unwrap();
    let first = ui.list_view(2).unwrap().row(0).unwrap().clone();
    ui.list_action(2, 2, ListAction::Up).unwrap();
    ui.set_text("query", "").unwrap();
    assert!(std::sync::Arc::ptr_eq(
        &first,
        ui.list_view(2).unwrap().row(1).unwrap()
    ));
}
