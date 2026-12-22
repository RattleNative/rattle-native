#!/usr/bin/env bash
# Compile external consumers so Cargo must resolve the package and the old alias.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p out
run=$(mktemp -d "$PWD/out/crate-compat.XXXXXX")
for name in rattle_native rsh; do
    app="$run/$name"
    mkdir -p "$app/src"
    alias_key=""
    if [[ $name == rsh ]]; then alias_key='package = "rattle_native", '; fi
    cat > "$app/Cargo.toml" <<EOF
[workspace]
[package]
name = "consumer_$name"
version = "0.0.0"
edition = "2024"

[dependencies]
$name = { ${alias_key}path = "../../..", default-features = false }
EOF
    cat > "$app/src/main.rs" <<EOF
use $name::{Runtime, bridge::Record};
$name::bridge_record! { struct Book { id: i64 } }
fn main() {
    assert_eq!(Book::SCHEMA.name, "Book");
    let ui = Runtime::load("RSH2 1 Demo\nN T Hello\nS 1:0:0").unwrap();
    assert_eq!(ui.title(), "Demo");
}
EOF
    cargo run --offline --quiet --manifest-path "$app/Cargo.toml" --target-dir "$run/target"
    echo "PASS external Cargo dependency $name"
done
