#!/usr/bin/env bash
set -euo pipefail
fixtures=$(realpath "${1:?expected a staged paged.sh --window directory}")
cd "$(dirname "$0")/../.."
[[ -s "$fixtures/viewer/table/books.sqlite3" && -s "$fixtures/index-format.txt" ]]
run=$(mktemp -d "$fixtures/window.XXXXXX")
echo "Window evidence: $run"
tools=(sway swaymsg wtype grim magick wayland-scanner)
if [[ -f "$fixtures/editable.rshb" ]]; then tools+=(wl-copy wl-paste); fi
for tool in "${tools[@]}"; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
runtime/rattle/paging/build.sh "$run" --window
# Link a second test image with identical Rattle sources and controlled
# checkpoints. The normal viewer has no test gates or input pipe.
mkdir "$run/probe"
cp -R "$run/src" "$run/probe/"
runtime/rattle/platform/linux/link.sh "$run/probe" src/main.rt paged-window "$PWD/tests/conformance/progress_probe.c"
cmp "$run/desktop.object" "$run/probe/desktop.object"
tests/conformance/build-ime.sh "$run"
{
    pkg-config --modversion sdl3 pangocairo cairo sqlite3
    sha256sum tests/conformance/{paged_window.py,filter_window.py,write_window.py,progress_probe.c,query_probe.c,test_journal.h} \
        runtime/rattle/platform/linux/events.c runtime/rattle/paging/progress.c "$run/probe/desktop"
    sha256sum "$run/desktop" "$fixtures/paged.rshb" "$run/src/"*.rt "$run/src/sqlite/"*.rt
} >"$run/versions.txt"
cd poc/pure-rattle
source tests/wayland.sh
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
swaymsg -q 'output HEADLESS-1 mode 840x600'
python3 -I ../../tests/conformance/paged_window.py "$fixtures" "$run" | tee "$run/results.txt"
