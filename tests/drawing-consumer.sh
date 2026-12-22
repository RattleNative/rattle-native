#!/usr/bin/env bash
# Build a standalone host without a display, SQLite, GPU or the TSX compiler.
set -euo pipefail
cd "$(dirname "$0")/.."
app=$(mktemp -d "${TMPDIR:-/tmp}/rtn-drawing.XXXXXXXX")
trap 'rm -rf -- "$app"' EXIT
mkdir "$app/src"
cp examples/drawing.rs "$app/src/main.rs"
ln -s "$PWD" "$app/rtn"
cat > "$app/Cargo.toml" <<'TOML'
[workspace]
[package]
name = "drawing-consumer"
version = "0.0.0"
edition = "2024"

[dependencies]
rattle_native = { path = "rtn", default-features = false, features = ["desktop"] }

[profile.dev]
debug = 0
TOML
unset DISPLAY WAYLAND_DISPLAY
cargo run --quiet --manifest-path "$app/Cargo.toml"
