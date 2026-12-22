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

[features]
desktop = ["rattle_native/desktop"]
software-drawing = ["rattle_native/software-drawing"]

[dependencies]
rattle_native = { path = "rtn", default-features = false }

[profile.dev]
debug = 0
TOML
unset DISPLAY WAYLAND_DISPLAY
if (( $# == 0 )); then set -- desktop software-drawing; fi
for backend in "$@"; do
    case "$backend" in
        desktop|software-drawing) ;;
        *) echo "Expected desktop or software-drawing" >&2; exit 2 ;;
    esac
    echo "Testing $backend"
    # Separate invocations prevent Cargo feature unification from selecting
    # Cairo for both runs.
    cargo run --quiet --manifest-path "$app/Cargo.toml" --features "$backend"
done
