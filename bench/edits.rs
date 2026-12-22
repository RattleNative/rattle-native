//! Run through ./rattle-native bench-paging --edits. Each invocation mutates a private
//! copy of the fixture. Only the synchronous Runtime calls are timed.
use rattle_native::{Runtime, bridge::Field};
use std::{fs, path::Path, time::Instant};

const WARM: usize = 4;
const SAMPLES: usize = 40;

fn rss() -> Option<u64> {
    fs::read_to_string("/proc/self/smaps_rollup")
        .ok()?
        .lines()
        .find(|line| line.starts_with("Rss:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn queued_ns() -> Option<u64> {
    fs::read_to_string("/proc/self/schedstat")
        .ok()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

fn display(value: Option<u64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn contents(ui: &Runtime, slot: usize, n: usize) -> Vec<(u64, String, i64)> {
    let rows = ui.table(slot).unwrap().1;
    assert_eq!(rows.resident_range(), 0..n.max(8));
    (0..n)
        .map(|i| {
            let Some(Field::Text(title)) = rows.field(i, "title") else {
                panic!("missing title")
            };
            let Some(Field::Number(pages)) = rows.field(i, "pages") else {
                panic!("missing pages")
            };
            (rows.id_at(i).unwrap(), title.clone(), *pages)
        })
        .collect()
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let scenario = args[3].as_str();
    let index = &args[4];
    let n = match scenario {
        "one" => 1,
        "eight" | "sorted" | "filtered" => 8,
        "full" => 32,
        _ => panic!("unknown edit scenario"),
    };
    let mut bundle = fs::read_to_string(&args[1]).unwrap();
    if n == 32 {
        bundle = bundle.replace("|selected 8|", "|selected 32|");
    }
    let mut ui = Runtime::load_in(&bundle, Path::new(&args[2])).unwrap();
    let slot = ui.slot("catalog").unwrap();
    assert_eq!(ui.table(slot).unwrap().1.len(), 100_000);
    if scenario == "filtered" {
        ui.set_text("filter", "Rust").unwrap();
        assert_eq!(ui.table(slot).unwrap().1.uses_fts5(), index == "fts5");
    } else if scenario == "sorted" {
        ui.sort_table(slot, "title").unwrap();
    }
    let count = if scenario == "filtered" {
        20_000
    } else {
        100_000
    };
    let open = rss();
    let mut warm = None;
    let mut peak = open;
    let mut timings = [[0.0; SAMPLES]; 3];
    let mut wait = [0; 3];
    let mut has_wait = true;
    for i in 0..WARM + SAMPLES {
        let before = contents(&ui, slot, n);
        // Keep title sort order and filter membership stable. Every iteration
        // changes both values on every row, including after history fills up.
        let after: Vec<_> = before
            .iter()
            .enumerate()
            .map(|(j, &(id, _, _))| {
                (
                    id,
                    format!("AAA Rust edition {i:02} · {j:02}"),
                    (600 + i * 32 + j) as i64,
                )
            })
            .collect();
        let tsv = after
            .iter()
            .map(|(_, title, pages)| format!("{title}\t{pages}"))
            .collect::<Vec<_>>()
            .join("\n");
        for op in 0..3 {
            let revision = ui.revision();
            let queued = queued_ns();
            let start = Instant::now();
            match op {
                0 => ui.paste_table_cells(slot, before[0].0, &tsv).unwrap(),
                1 => assert!(ui.undo_table_edit().unwrap()),
                _ => assert!(ui.redo_table_edit().unwrap()),
            }
            let elapsed = start.elapsed();
            let delay = queued.zip(queued_ns());
            if i >= WARM {
                timings[op][i - WARM] = elapsed.as_secs_f64() * 1e3;
                if let Some((a, b)) = delay {
                    wait[op] += b.saturating_sub(a);
                } else {
                    has_wait = false;
                }
            }
            assert_eq!(ui.revision(), revision + 1);
            assert_eq!(ui.value("matches"), Some(count));
            assert_eq!(
                &contents(&ui, slot, n),
                if op == 1 { &before } else { &after }
            );
        }
        let current = rss();
        peak = peak.max(current);
        if i + 1 == WARM {
            warm = current;
        }
    }
    let end = rss();
    for (i, op) in ["paste", "undo", "redo"].iter().enumerate() {
        let t = &mut timings[i];
        t.sort_by(f64::total_cmp);
        let median = (t[SAMPLES / 2 - 1] + t[SAMPLES / 2]) / 2.;
        let p95 = t[(SAMPLES * 95).div_ceil(100) - 1];
        let over = t.iter().filter(|&&ms| ms > 1000. / 60.).count();
        let queued = if has_wait {
            format!("{:.2}", wait[i] as f64 / 1e4 / t.iter().sum::<f64>())
        } else {
            String::new()
        };
        println!(
            "{index},{scenario},{n},{op},{SAMPLES},{median:.3},{p95:.3},{over},{},{},{},{},{queued}",
            display(open),
            display(warm),
            display(end),
            display(peak)
        );
    }
}
