#!/usr/bin/env bash
# Run after --software. The compositor and the virtual mouse are private.
set -euo pipefail
fixtures=$(realpath "${1:?expected the evidence directory from --software}")
command -v wtype >/dev/null || { echo "Install wtype for private keyboard input" >&2; exit 1; }
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/software-window.XXXXXX")
echo "Window evidence: $run"
flags=(--locked --offline --no-default-features --features software-window
       --example rattle-window -j 2 --target-dir "$fixtures/target")
cargo test "${flags[@]}"
cargo build "${flags[@]}"
cp "$fixtures/target/debug/examples/rattle-window" "$run/"
{
    pkg-config --modversion sdl3
    sha256sum "$run/rattle-window" "$fixtures/software"
    readelf -d "$run/rattle-window"
} >"$run/versions.txt"
cd poc/pure-rattle
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
source tests/compositor.sh
python3 -I ../../tests/conformance/software_window.py "$fixtures" "$run" | tee "$run/results.txt"
