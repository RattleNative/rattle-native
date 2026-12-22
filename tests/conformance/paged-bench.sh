#!/usr/bin/env bash
set -euo pipefail
fixtures=$(realpath "${1:?expected the synthetic paged.sh --bench directory}")
cd "$(dirname "$0")/../.."
[[ -s "$fixtures/viewer/table/books.sqlite3" && -s "$fixtures/editable.rshb" ]]
for tool in sway swaymsg wtype wl-copy wl-paste wayland-scanner; do
    command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
run=$(mktemp -d "$fixtures/timing.XXXXXX")
echo "Timing evidence: $run"
runtime/rattle/paging/build.sh "$run/normal" --window
cp -R "$run/normal/src" "$run/"
probe=--timing
if [[ ${2:-} == --bench-io ]]; then probe=--timing-io; fi
if [[ ${2:-} == --bench-wal ]]; then probe=--timing-wal; fi
case ${2:-} in
    --recover-limit) probe=--timing-recovery ;;
    --bench-reclaim) probe=--timing-reclaim; tests/conformance/build-ime.sh "$run" ;;
    --bench-soak|--bench-limits) probe=--timing-soak; tests/conformance/build-ime.sh "$run" ;;
    --bench-passive|--bench-hybrid|--bench-async-hybrid|--bench-backpressure|--bench-adaptive) probe=--timing-passive ;;
esac
runtime/rattle/platform/linux/link.sh "$run" src/main.rt paged-window "$PWD/tests/conformance/write_timing.c" "$probe"
cmp "$run/normal/desktop.object" "$run/desktop.object"
{
    uname -srmo
    pkg-config --modversion sdl3 pangocairo cairo sqlite3
    if [[ $probe == --timing-recovery ]]; then
        sha256sum tests/conformance/limit_recovery.py "$fixtures/desktop" "$fixtures/reference" "$fixtures/paged.rshb"
    fi
    sha256sum tests/conformance/{write_timing.c,write_timing.py,test_journal.h,commit_io.h,passive_worker.h} "$run/desktop" "$run/normal/desktop" \
        "$fixtures/editable.rshb" "$run/src/"*.rt "$run/src/sqlite/"*.rt
} >"$run/versions.txt"
cd poc/pure-rattle
source tests/wayland.sh
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
swaymsg -q 'output HEADLESS-1 mode 840x600'
python3 -I ../../tests/conformance/write_timing.py "$fixtures" "$run" "${2:---bench}" | tee "$run/results.txt"
