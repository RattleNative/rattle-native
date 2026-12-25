#!/usr/bin/env bash
# Pass the Evidence directory from paged.sh --software.
set -euo pipefail
fixtures=$(realpath "${1:?expected the paged software evidence directory}")
cd "$(dirname "$0")/../.."
for tool in wl-copy wl-paste wtype; do
    command -v "$tool" >/dev/null || { echo "Missing Wayland test tool: $tool" >&2; exit 1; }
done
run=$(mktemp -d "$PWD/out/table-window.XXXXXX")
echo "Window evidence: $run"
flags=(--locked --offline --no-default-features --features software-window
       --example rattle-window -j 2 --target-dir "$fixtures/target")
cargo test "${flags[@]}"
cargo build "${flags[@]}"
cp "$fixtures/target/debug/examples/rattle-window" "$run/"
sha256sum "$run/rattle-window" "$fixtures"/{book-software,book-grid.rshb,session-grid.rshb,portfolio-grid.rshb,rattle-frame} >"$run/versions.txt"
cd poc/pure-rattle
# Persist test preferences only on this private compositor run.
unset RTN_TABLE_POLL
export RTN_TABLE_LAYOUT_DIR="$run"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
source tests/compositor.sh
swaymsg -q 'output HEADLESS-1 mode 840x600'
for model in book session portfolio; do
    python3 -I ../../tests/conformance/table_window.py "$fixtures" "$run" "$model" | tee -a "$run/results.txt"
done
