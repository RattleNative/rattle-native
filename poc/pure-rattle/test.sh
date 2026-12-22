#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../../out/pure-rattle
out=$(realpath ../../out/pure-rattle)
run=$(mktemp -d "$out/test.XXXXXX")
echo "Evidence: $run"
./build.sh "$run"
source tests/wayland.sh
"$run/desktop" >"$run/app.log" 2>&1 &
app=$!
await_line() {
    for i in {1..150}; do
        if grep -qxF "$1" "$run/app.log"; then return; fi
        kill -0 "$app" 2>/dev/null || break
        sleep .05
    done
    cat "$run/app.log"
    echo "Timed out waiting for $1" >&2
    exit 1
}
capture() {
    sleep .15
    grim "$run/$1.png"
}
await_line 'present 0 0 600 420 count=0'
# First presentation can precede the compositor mapping the window.
for i in {1..30}; do
    capture zero
    [[ $(magick "$run/zero.png" -format '%k' info:) -gt 1 ]] && break
done
swaymsg -t get_tree >"$run/tree.json"
awk '$NF ~ /\.so(\.|$)/ {print $NF}' "/proc/$app/maps" | sort -u >"$run/loaded.txt"
"$run/click" 150 328
await_line ignored
capture outside
"$run/click" 300 328
await_line 'present 74 168 452 114 count=1'
capture one
"$run/click" 300 328
await_line 'present 74 168 452 114 count=2'
capture two
swaymsg -q "[pid=$app] kill"
await_line 'exit 0'
wait "$app"
app=
cat "$run/app.log"
python3 -I tests/verify.py "$run" | tee "$run/checks.txt"
