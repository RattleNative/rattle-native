//! Exercise the public runtime on an isolated snapshot of the Todo example.
use rattle_native::Runtime;
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn report(mode: &str, n: usize, op: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let us = |v: Duration| v.as_secs_f64() * 1e6;
    println!(
        "{mode},{n},{op},{:.3},{:.3}",
        us(samples[samples.len() / 2]),
        us(samples[(samples.len() * 95).div_ceil(100) - 1])
    );
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let bundle = std::fs::read_to_string(&args[1]).unwrap();
    let root = Path::new(&args[2]);
    let mode = args[3].as_str();
    let open = || Runtime::load_with_list_limit(&bundle, Some(root), 10000).unwrap();
    let mut ui = if mode == "background" {
        Runtime::load_with_options(
            &bundle,
            Some(root),
            10000,
            rattle_native::SaveMode::Background,
        )
        .unwrap()
    } else {
        open()
    };
    if mode == "memory" {
        ui.reload(&bundle.replace("P tasks todo\n", "")).unwrap();
    }
    let slot = ui.slot("tasks").unwrap();
    let n = ui.list_view(slot).unwrap().len();
    let (mut toggle, mut add, mut search, mut clear) = (vec![], vec![], vec![], vec![]);
    for i in 0..55 {
        let now = Instant::now();
        ui.toggle_task(slot, n as u64 / 2).unwrap();
        let t = now.elapsed();
        let now = Instant::now();
        ui.set_text("query", "ITEM 00042").unwrap();
        let s = now.elapsed();
        assert_eq!(ui.list_view(slot).unwrap().len(), 1);
        let now = Instant::now();
        ui.set_text("query", "").unwrap();
        let c = now.elapsed();
        let last = ui.list_view(slot).unwrap().row(n - 1).unwrap().task.id;
        ui.remove_task(slot, last).unwrap();
        ui.set_text("draft", "New task").unwrap();
        let now = Instant::now();
        ui.click_named("add").unwrap();
        let a = now.elapsed();
        assert_eq!(ui.list_view(slot).unwrap().len(), n);
        if i >= 5 {
            toggle.push(t);
            search.push(s);
            clear.push(c);
            add.push(a);
        }
    }
    for (name, samples) in [
        ("toggle", toggle),
        ("add", add),
        ("search", search),
        ("clear", clear),
    ] {
        report(mode, n, name, samples);
    }
    let start = Instant::now();
    ui.flush_saves().unwrap();
    if mode == "background" {
        eprintln!("{n} rows, final flush {:?}", start.elapsed());
    }
    drop(ui);
    if mode != "memory" {
        let saved = open();
        assert_eq!(
            saved.list_view(slot).unwrap().row(n - 1).unwrap().task.id,
            n as u64 + 55
        );
    }
}
