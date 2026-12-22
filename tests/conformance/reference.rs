// Test adapter over the existing public Rust runtime. No bundle parsing here.
use rattle_native::{Cell, ListAction, Node, Runtime};
use std::io::{self, Read};

fn cells(items: &[Cell]) -> Result<(), &'static str> {
    for item in items {
        match item {
            Cell::Row(parts) | Cell::Column(parts) => cells(parts)?,
            Cell::Text(text) => println!("W\tT\t\t{text}"),
            Cell::Checkbox(text) => println!("W\tX\ttoggle\t{text}"),
            Cell::Button(action, text) => {
                let action = match action {
                    ListAction::Up => "up",
                    ListAction::Down => "down",
                    ListAction::Toggle => "toggle",
                    ListAction::Remove => "remove",
                };
                println!("W\tB\t{action}\t{text}");
            }
            _ => return Err("outside trace subset"),
        }
    }
    Ok(())
}

fn frame(ui: &Runtime) -> Result<(), &'static str> {
    println!("S\t{}", ui.state());
    for item in ui.items() {
        let (kind, text) = match item.node {
            Node::Text(s) => ("T", s.clone()),
            Node::Value(n) => ("V", n.to_string()),
            Node::Input { value, .. } => ("I", value.clone()),
            Node::Checkbox { checked, .. } => ("X", u8::from(*checked).to_string()),
            Node::Button(s) => ("B", s.clone()),
            Node::List { list, filter } => {
                ("U", format!("{list} {}", filter.as_deref().unwrap_or("-")))
            }
            Node::Row => ("R", String::new()),
            Node::Column => ("C", String::new()),
            _ => return Err("outside trace subset"),
        };
        if let Some(name) = item.name {
            println!("K\t{}\t{name}", item.key);
        }
        for (property, value) in &item.style.values {
            println!("Y\t{}\t{property}\t{value}", item.slot);
        }
        match item.node {
            Node::Input {
                signal,
                placeholder: label,
                ..
            }
            | Node::Checkbox { signal, label, .. } => {
                println!("F\t{}\t{signal}\t{label}", item.slot)
            }
            Node::List { .. } => {
                for row in ui.list_view(item.slot)?.rows() {
                    let task = &row.task;
                    println!(
                        "D\t{}\t{}\t{}\t{}",
                        item.slot,
                        task.id,
                        u8::from(task.done),
                        task.text
                    );
                    cells(&row.cells)?;
                }
            }
            _ => {}
        }
        println!(
            "N\t{}\t{}\t{}\t{kind}\t{text}",
            item.slot, item.key, item.parent
        );
    }
    Ok(())
}

fn apply(ui: &mut Runtime, arg: &str) -> Result<(), &'static str> {
    if let Some((key, value)) = arg.split_once('=') {
        ui.set_text(key, value)?;
    } else if let Some((slot, rest)) = arg.split_once(':') {
        let (id, op) = rest.split_once(':').ok_or("invalid task action")?;
        ui.list_action(
            slot.parse().map_err(|_| "invalid slot")?,
            id.parse().map_err(|_| "invalid ID")?,
            op.parse()?,
        )?;
    } else {
        ui.click(arg.parse().map_err(|_| "invalid slot")?)?;
    }
    Ok(())
}

fn main() -> Result<(), &'static str> {
    let mut bundle = String::new();
    io::stdin()
        .take(rattle_native::MAX_BYTES as u64 + 1)
        .read_to_string(&mut bundle)
        .map_err(|_| "expected UTF-8")?;
    let mut args = std::env::args().skip(1).peekable();
    let mut ui = if let Some(raw) = args.peek().and_then(|a| a.strip_prefix("--list-limit=")) {
        let limit = raw.parse().map_err(|_| "invalid list limit")?;
        args.next();
        Runtime::load_with_list_limit(&bundle, None, limit)?
    } else {
        Runtime::load(&bundle)?
    };
    while let Some(action) = args.peek().and_then(|a| a.strip_prefix("--prime=")) {
        apply(&mut ui, action)?;
        args.next();
    }
    if args.peek().is_some_and(|s| s == "--load-only") {
        return Ok(());
    }
    println!("H\t{}\t{}", ui.state_count(), ui.title());
    frame(&ui)?;
    for arg in args {
        apply(&mut ui, &arg)?;
        frame(&ui)?;
    }
    Ok(())
}
