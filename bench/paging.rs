//! Measure the runtime alone, after the fixture has been created and opened.
use rattle_native::Runtime;
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn measure(name: &str, mut step: impl FnMut(usize)) {
    let mut us = Vec::new();
    for n in 0..22 {
        let start = Instant::now();
        step(n);
        if n >= 2 {
            us.push(start.elapsed().as_secs_f64() * 1e6);
        }
    }
    report(name, us);
}

fn report(name: &str, mut us: Vec<f64>) {
    us.sort_by(f64::total_cmp);
    println!("{name},{:.1},{:.1}", (us[9] + us[10]) / 2., us[18]);
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let bundle = std::fs::read_to_string(&args[1]).unwrap();
    let mut ui = Runtime::load_in(&bundle, Path::new(&args[2])).unwrap();
    let slot = ui.slot("catalog").unwrap();
    assert_eq!(ui.table(slot).unwrap().1.len(), 100_000);
    println!("operation,median_us,p95_us");
    let input = ui.slot("filter").unwrap();
    let mut edits = Vec::new();
    let mut polls = Vec::new();
    for n in 0..22 {
        let term = if n % 2 == 0 { "099999" } else { "Rust" };
        let start = Instant::now();
        ui.edit_deferred(input, term).unwrap();
        let edit = start.elapsed();
        let mut longest = Duration::ZERO;
        while ui.filters_pending() {
            let tick = Instant::now();
            ui.poll_filters().unwrap();
            longest = longest.max(tick.elapsed());
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(ui.text("filter"), Some(term));
        assert_eq!(
            ui.table(slot).unwrap().1.len(),
            if n % 2 == 0 { 1 } else { 20_000 }
        );
        if n >= 2 {
            edits.push(edit.as_secs_f64() * 1e6);
            polls.push(longest.as_secs_f64() * 1e6);
        }
    }
    report("deferred_edit", edits);
    report("longest_poll_per_search", polls);
    measure("search", |n| {
        ui.set_text("filter", if n % 2 == 0 { "099999" } else { "Rust" })
            .unwrap();
        assert_eq!(
            ui.table(slot).unwrap().1.len(),
            if n % 2 == 0 { 1 } else { 20_000 }
        );
    });
    measure("one_match", |n| {
        ui.set_text("filter", if n % 2 == 0 { "099999" } else { "098731" })
            .unwrap();
        assert_eq!(ui.table(slot).unwrap().1.len(), 1);
    });
    measure("20000_matches", |n| {
        ui.set_text("filter", if n % 2 == 0 { "Desktop" } else { "Rust" })
            .unwrap();
        assert_eq!(ui.table(slot).unwrap().1.len(), 20_000);
    });
    ui.scroll_table(slot, 16_000).unwrap();
    measure("filtered_scroll", |n| {
        assert!(
            ui.scroll_table(slot, if n % 2 == 0 { 8 } else { -8 })
                .unwrap()
        );
    });
    ui.sort_table(slot, "pages").unwrap();
    measure("filtered_home_end", |n| {
        let index = if n % 2 == 0 { 19_999 } else { 0 };
        let id = ui.select_table_index(slot, index).unwrap();
        assert_eq!(ui.table(slot).unwrap().1.position(id), Some(index));
    });
    assert_eq!(ui.table(slot).unwrap().1.resident_range().len(), 8);
}
