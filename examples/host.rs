//! Build examples/slug.tsx first, then run with cargo run --example host.
#[path = "../src/commands.rs"]
mod commands;

use rattle_native::{Runtime, desktop};
use std::{fs, thread, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Runtime::load(&fs::read_to_string("out/slug.tsx.rshb")?)?;
    let reserved = ["new", "edit", "admin"];
    ui.register_host("slugify", move |title| {
        // Simulate a slow catalog lookup so pending edits are easy to test.
        thread::sleep(Duration::from_secs(2));
        let slug = commands::slugify(title)?;
        if reserved.contains(&slug.as_str()) {
            return Err("This slug is reserved".into());
        }
        Ok(slug)
    })?;
    desktop::show(ui, None)
}
