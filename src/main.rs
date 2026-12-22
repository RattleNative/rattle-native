use rattle_native::{Cell, Runtime};
use std::path::PathBuf;
use std::{env, fs::File, io::Read, process::ExitCode};

#[cfg(feature = "desktop")]
use rattle_native::{desktop, dev};

mod catalog;
mod commands;
mod planner;
mod settings;
mod study;

fn install_commands(mut ui: Runtime) -> Result<Runtime, &'static str> {
    ui.register_host("slugify", commands::slugify)?;
    ui.install_bridge(catalog::bridge()?)?;
    Ok(ui)
}

fn inspect_style(style: &rattle_native::Style, label: &str, depth: usize) {
    if !style.values.is_empty() {
        print!("{}style", "  ".repeat(depth));
        if !label.is_empty() {
            print!(" {label}");
        }
        for (name, value) in &style.values {
            print!(" {name}={value}");
        }
        println!();
    }
}

fn inspect(ui: &mut Runtime) {
    for role in [
        "canvas", "panel", "title", "marker", "item", "popup", "option", "tooltip",
    ] {
        inspect_style(ui.style(role), role, 0);
    }
    println!("state {}", ui.state());
    inspect_branch(ui, 0, 1);
    if let Some(slot) = ui.dialog() {
        println!("dialog slot={slot}");
    }
    if let Some(popup) = ui.popup() {
        println!("popup slot={} focus={}", popup.slot, popup.focus);
        if let Some(query) = ui.popup_query() {
            let rows: Vec<_> = (0..popup.count)
                .filter_map(|i| ui.popup_source_index(i))
                .collect();
            println!("query={query:?} results={rows:?}");
            if let Some(id) = ui.popup_row_id(popup.focus) {
                println!("focused row id={id}");
            }
        }
    }
    ui.print_effects();
}

fn inspect_cells(cells: &[Cell], depth: usize) {
    for cell in cells {
        let indent = "  ".repeat(depth);
        match cell {
            Cell::Row(children) | Cell::Column(children) => {
                println!(
                    "{indent}{}",
                    if matches!(cell, Cell::Row(_)) {
                        "Row"
                    } else {
                        "Column"
                    }
                );
                inspect_cells(children, depth + 1);
            }
            _ => println!("{indent}{cell:?}"),
        }
    }
}

fn inspect_branch(ui: &Runtime, parent: usize, depth: usize) {
    for item in ui.children(parent) {
        let name = item.name.map(|s| format!(" @{s}")).unwrap_or_default();
        println!(
            "{}{}{} {:?}",
            "  ".repeat(depth),
            item.slot,
            name,
            item.node
        );
        inspect_style(item.style, name.trim(), depth + 1);
        if let Ok((table, rows)) = ui.table(item.slot) {
            let selected = ui.value(&table.signal);
            if rows.uses_fts5() {
                println!("{}search FTS5 trigram", "  ".repeat(depth + 1));
            }
            if rows.resident_range() != (0..rows.len()) {
                println!(
                    "{}page {:?} of {} ({} resident)",
                    "  ".repeat(depth + 1),
                    rows.resident_range(),
                    rows.len(),
                    rows.resident_range().len()
                );
            }
            for i in table.window(rows) {
                let id = rows.id_at(i).unwrap();
                let cells: Vec<_> = table
                    .columns
                    .iter()
                    .map(|col| col.text(rows, i).unwrap())
                    .collect();
                println!(
                    "{}#{} [{}] {:?}",
                    "  ".repeat(depth + 1),
                    id,
                    if selected == Some(id as i64) {
                        "x"
                    } else {
                        " "
                    },
                    cells
                );
            }
        } else if let Ok(list) = ui.list_view(item.slot) {
            for row in list.rows() {
                let task = &row.task;
                println!(
                    "{}#{} [{}] {:?}",
                    "  ".repeat(depth + 1),
                    task.id,
                    if task.done { "x" } else { " " },
                    task.text
                );
                inspect_cells(&row.cells, depth + 2);
            }
        }
        let expanded = match item.node {
            rattle_native::Node::Dialog(_) => ui.dialog() == Some(item.slot),
            rattle_native::Node::Overlay(rattle_native::Overlay::Menu { .. }) => {
                ui.popup().is_some_and(|p| p.slot == item.slot)
            }
            _ => true,
        };
        if expanded {
            inspect_branch(ui, item.key, depth + 1);
        }
    }
}

#[cfg(feature = "desktop")]
fn data_root() -> Result<PathBuf, &'static str> {
    if let Some(root) = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(root.join("rsh"));
    }
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("set HOME or pass --data-dir")?;
    Ok(home.join(".local/share/rsh"))
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1).peekable();
    let usage = concat!(
        "usage: ",
        env!("CARGO_BIN_NAME"),
        " (dev|run|inspect|index) FILE [--data-dir DIR] [SLOT|@KEY|@KEY=TEXT|@KEY:ACTION:ID|@KEY:paste:ID=TSV|undo|redo|search:TEXT|focus:INDEX|accept|dismiss ...] | bindings"
    );
    let command = args.next().ok_or(usage)?;
    if command == "bindings" {
        if args.peek().is_some() {
            return Err(usage.into());
        }
        print!("{}", catalog::bridge()?.typescript()?);
        return Ok(());
    }
    let (name, limit) = settings::read("RTN_LIST_LIMIT", "RSH_LIST_LIMIT");
    let limit = match limit {
        Err(env::VarError::NotPresent) => rattle_native::DEFAULT_LIST_LIMIT,
        Ok(value) => value.parse().map_err(|_| format!("invalid {name}"))?,
        Err(_) => return Err(format!("invalid {name}").into()),
    };
    let file = args.next().ok_or(usage)?;
    let (name, mode) = settings::read("RTN_SAVE_MODE", "RSH_SAVE_MODE");
    let mode = match (command.as_str(), mode.as_deref()) {
        ("dev" | "run", Ok("background")) => rattle_native::SaveMode::Background,
        ("dev" | "run", Ok("sync") | Err(env::VarError::NotPresent)) => {
            rattle_native::SaveMode::Synchronous
        }
        ("dev" | "run", _) => return Err(format!("{name} must be sync or background").into()),
        _ => rattle_native::SaveMode::Synchronous,
    };
    let root = if args.peek().is_some_and(|s| s == "--data-dir") {
        args.next();
        Some(PathBuf::from(
            args.next()
                .filter(|s| !s.is_empty())
                .ok_or("missing data directory")?,
        ))
    } else {
        None
    };
    #[cfg(feature = "desktop")]
    if command == "dev" {
        if args.next().is_some() {
            return Err(usage.into());
        }
        let watcher = dev::Watcher::new(PathBuf::from(file))?;
        let placeholder = "RSH2 1 Rattle Native dev\nN T Waiting for the first build…\nS 1:0:0";
        let ui = Runtime::load_with_options(placeholder, root.as_deref(), limit, mode)?;
        desktop::show(install_commands(ui)?, Some(watcher))?;
        return Ok(());
    }
    let mut data = String::new();
    File::open(file)?
        .take(rattle_native::MAX_BYTES as u64 + 1)
        .read_to_string(&mut data)?;
    let open =
        |root: Option<PathBuf>| Runtime::load_with_options(&data, root.as_deref(), limit, mode);
    match command.as_str() {
        #[cfg(feature = "gpu")]
        "bench-scroll" => {
            let mode = args.next().ok_or("missing scroll benchmark mode")?;
            if args.next().is_some() {
                return Err(usage.into());
            }
            desktop::measure::scroll(open(root)?, &mode)?;
        }
        #[cfg(feature = "gpu")]
        "bench-render" => {
            let mode = args.next().ok_or("missing benchmark mode")?;
            let key = args.next().ok_or("missing button key")?;
            let scale = args.next().map(|n| n.parse()).transpose()?.unwrap_or(1);
            if args.next().is_some() {
                return Err(usage.into());
            }
            desktop::measure::run(open(root)?, &mode, &key, scale)?;
        }
        #[cfg(feature = "sqlite")]
        "index" => {
            let root = root.ok_or("index requires --data-dir DIR")?;
            if args.next().is_some() {
                return Err(usage.into());
            }
            let start = std::time::Instant::now();
            let rows = Runtime::rebuild_search_indexes(&data, &root)?;
            println!(
                "FTS5 indexed {rows} rows in {} ms",
                start.elapsed().as_millis()
            );
        }
        "inspect" => {
            let mut ui = install_commands(open(root)?)?;
            println!("{}", ui.title());
            inspect(&mut ui);
            for slot in args {
                if slot == "dismiss" {
                    if !ui.dismiss_overlay() {
                        return Err("no open overlay".into());
                    }
                } else if ui.popup().is_some() {
                    match slot.as_str() {
                        "accept" => ui.accept_popup()?,
                        arg if arg.starts_with("search:") => ui.search_popup(&arg[7..])?,
                        _ => ui.focus_popup(
                            slot.strip_prefix("focus:")
                                .ok_or("expected search:TEXT, focus:INDEX, accept or dismiss")?
                                .parse()?,
                        )?,
                    }
                } else if let Some(name) = slot.strip_prefix('@') {
                    if let Some((key, text)) = name.split_once('=') {
                        #[cfg(feature = "sqlite")]
                        if let Some((key, cell)) = key.split_once(":edit:") {
                            let (id, field) =
                                cell.split_once(':').ok_or("expected edit:ID:FIELD=VALUE")?;
                            ui.edit_table_cell(ui.slot(key)?, id.parse()?, field, text)?;
                        } else if let Some((key, id)) = key.split_once(":paste:") {
                            ui.paste_table_cells(ui.slot(key)?, id.parse()?, text)?;
                        } else {
                            ui.edit(ui.slot(key)?, text)?;
                        }
                        #[cfg(not(feature = "sqlite"))]
                        ui.edit(ui.slot(key)?, text)?;
                    } else if let Some((key, action)) = name.split_once(':') {
                        let (op, id) = action.split_once(':').ok_or("expected task ID")?;
                        let slot = ui.slot(key)?;
                        if ui.table(slot).is_ok() {
                            match op {
                                "sort" => ui.sort_table(slot, id)?,
                                "select" => ui.select_table_row(slot, id.parse()?)?,
                                "index" => {
                                    ui.select_table_index(slot, id.parse()?)?;
                                }
                                "scroll" => {
                                    ui.scroll_table(slot, id.parse()?)?;
                                }
                                _ => {
                                    return Err(
                                        "expected sort:FIELD, select:ID, index:INDEX or scroll:DELTA".into()
                                    );
                                }
                            }
                        } else {
                            let id = id.parse()?;
                            match op.parse() {
                                Ok(action) => ui.list_action(slot, id, action)?,
                                Err(_) => ui.request_row(slot, id, op)?,
                            }
                        }
                    } else {
                        ui.click_named(name)?;
                    }
                } else {
                    match slot.as_str() {
                        #[cfg(feature = "sqlite")]
                        "undo" => {
                            if !ui.undo_table_edit()? {
                                return Err("nothing to undo".into());
                            }
                        }
                        #[cfg(feature = "sqlite")]
                        "redo" => {
                            if !ui.redo_table_edit()? {
                                return Err("nothing to redo".into());
                            }
                        }
                        _ => ui.click(slot.parse()?)?,
                    }
                }
                ui.wait_host()?;
                inspect(&mut ui);
            }
        }
        #[cfg(feature = "desktop")]
        "run" if args.next().is_none() => {
            let root = match root {
                None if data
                    .lines()
                    .any(|l| l.starts_with("P ") || l.starts_with("M ")) =>
                {
                    Some(data_root()?)
                }
                other => other,
            };
            desktop::show(install_commands(open(root)?)?, None)?;
        }
        _ => return Err(usage.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", env!("CARGO_BIN_NAME"));
            ExitCode::FAILURE
        }
    }
}
