#!/usr/bin/env bash
set -euo pipefail
fixtures=$(realpath "${1:?supply the output directory from run.sh}")
for tool in wtype wl-copy wl-paste; do
    command -v "$tool" >/dev/null || { echo "Missing $tool (install wtype and wl-clipboard)" >&2; exit 1; }
done
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/window.XXXXXX")
echo "Window evidence: $run"
if ! cargo --version >/dev/null 2>&1 && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
RATTLE_CONFORMANCE_DIR="$fixtures" cargo test --offline --locked --lib -j 2 \
    conformance_window_replay -- --ignored | tee "$run/rust.txt"
grep -q '1 passed' "$run/rust.txt"
runtime/rattle/build.sh "$run"
{
    pkg-config --modversion sdl3 pangocairo cairo
    fc-match Sans
    sha256sum "$run/desktop" "$fixtures"/*.rshb
} >"$run/versions.txt"
tests/conformance/build-ime.sh "$run"
cd poc/pure-rattle
source tests/wayland.sh
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
python3 -I ../../tests/conformance/window.py "$fixtures" "$run" | tee "$run/results.txt"
