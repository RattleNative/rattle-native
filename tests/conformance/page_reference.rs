//! Rust oracle and schema/index builder for the synthetic paged fixture.
use rattle_native::Runtime;
use std::io::{self, Read};
use std::path::PathBuf;

fn frame(ui: &Runtime, selection: bool) {
    let (table, rows) = ui.table(1).unwrap();
    assert_eq!(ui.value("matches"), Some(rows.len() as i64));
    assert_eq!(rows.resident_range(), table.window(rows));
    println!(
        "P\t{}\t{}\t{}",
        rows.len(),
        table.first,
        u8::from(rows.uses_fts5())
    );
    for index in table.window(rows) {
        print!(
            "R\t{}\t{}\t{}",
            rows.id_at(index).unwrap(),
            table.columns[1].text(rows, index).unwrap(),
            table.columns[2].text(rows, index).unwrap()
        );
        if let Some(pages) = table.columns.get(3) {
            print!("\t{}", pages.text(rows, index).unwrap());
        }
        println!();
    }
    if selection {
        println!(
            "S\t{}\t{}",
            ui.value("selected").unwrap(),
            ui.text("filter").unwrap()
        );
    }
}

fn main() {
    let mut bundle = String::new();
    io::stdin().read_to_string(&mut bundle).unwrap();
    let mut args = std::env::args().skip(1).peekable();
    let root = PathBuf::from(args.next().unwrap());
    if args.peek().is_some_and(|arg| arg == "--init") {
        std::fs::create_dir(&root).unwrap();
        drop(Runtime::load_in(&bundle, &root).unwrap());
        println!("trigram-1-{:?}", char::UNICODE_VERSION);
        return;
    }
    if args.peek().is_some_and(|arg| arg == "--index") {
        println!(
            "{}",
            Runtime::rebuild_search_indexes(&bundle, &root).unwrap()
        );
        return;
    }
    // Inspect a schema-driven test copy in its declared display order.
    if args.next_if(|arg| arg == "--inspect").is_some() {
        let mut ui = Runtime::load_in(&bundle, &root).unwrap();
        while let Some(key) = args.next() {
            let arg = args.next().unwrap();
            if key == "--sort" {
                ui.sort_table(1, &arg).unwrap();
            } else {
                ui.set_text(&key, &arg).unwrap();
            }
        }
        let (table, rows) = ui.table(1).unwrap();
        println!("{}\t{}", rows.len(), u8::from(rows.uses_fts5()));
        for index in table.window(rows) {
            let cells: Vec<_> = table
                .columns
                .iter()
                .map(|col| col.text(rows, index).unwrap())
                .collect();
            println!("{}", cells.join("\t"));
        }
        return;
    }
    let editing = args.next_if(|arg| arg == "--edit-copy").is_some();
    let root = if editing {
        let target = PathBuf::from(args.next().unwrap());
        std::fs::create_dir(&target).unwrap();
        std::fs::create_dir(target.join("table")).unwrap();
        // The conformance source is a closed, single-file SQLite snapshot.
        std::fs::copy(
            root.join("table/books.sqlite3"),
            target.join("table/books.sqlite3"),
        )
        .unwrap();
        target
    } else {
        root
    };
    let mut ui = Runtime::load_in(&bundle, &root).unwrap();
    let selection = args.next_if(|arg| arg == "--selection").is_some();
    frame(&ui, selection);
    for action in args {
        if let Some(query) = action.strip_prefix("query=") {
            ui.set_text("filter", query).unwrap();
        } else if let Some(cell) = action.strip_prefix("edit=") {
            assert!(editing);
            let (id, cell) = cell.split_once(':').unwrap();
            let (field, text) = cell.split_once(':').unwrap();
            let result = ui.edit_table_cell(1, id.parse().unwrap(), field, text);
            println!("E\t{}", result.err().unwrap_or("ok"));
        } else if let Some(paste) = action.strip_prefix("paste=") {
            assert!(editing);
            let (id, text) = paste.split_once(':').unwrap();
            let result = ui.paste_table_cells(1, id.parse().unwrap(), text);
            println!("E\t{}", result.err().map_or("ok", |e| e.reason));
        } else if let Some(batch) = action.strip_prefix("batch=") {
            assert!(editing);
            let edits: Vec<_> = batch
                .lines()
                .map(|line| {
                    let (id, cell) = line.split_once(':').unwrap();
                    let (key, text) = cell.split_once(':').unwrap();
                    (id.parse().unwrap(), key, text)
                })
                .collect();
            let result = ui.edit_table_cells(1, &edits);
            println!("E\t{}", result.err().map_or("ok", |e| e.reason));
        } else if action == "undo" || action == "redo" {
            assert!(editing);
            let result = if action == "undo" {
                ui.undo_table_edit()
            } else {
                ui.redo_table_edit()
            };
            println!(
                "E\t{}",
                match result {
                    Ok(true) => "ok",
                    Ok(false) => "empty",
                    Err(reason) => reason,
                }
            );
        } else if let Some(index) = action.strip_prefix("select=") {
            ui.select_table_index(1, index.parse().unwrap()).unwrap();
        } else {
            ui.scroll_table(1, action.strip_prefix("scroll=").unwrap().parse().unwrap())
                .unwrap();
        }
        frame(&ui, selection);
    }
}
