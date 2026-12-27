#!/usr/bin/env bash
# Opt-in Linux timing harness. Use the synthetic paged.sh --software directory.
set -euo pipefail
fixtures=$(realpath "${1:?expected the paged software evidence directory}")
control=poll
driver=table_latency
if [[ ${3:-} == --limit ]]; then
    driver=cache_limit
    case ${4:-} in
        exact|over|flat|budget) ;;
        *) echo "Expected --limit exact, over, flat or budget" >&2; exit 2 ;;
    esac
elif [[ ${3:-} == --pressure || ${3:-} == --sweep || ${3:-} == --scale || ${3:-} == --cold ]]; then
    pressure_driver=cache_pressure
    if [[ ${3:-} == --sweep ]]; then pressure_driver=cache_sweep; fi
    if [[ ${3:-} == --scale ]]; then pressure_driver=cache_scale; fi
    if [[ ${3:-} == --cold ]]; then pressure_driver=cache_cold; fi
    driver=cache_pressure
    export RTN_TEST_RUNTIME_DIR="${XDG_RUNTIME_DIR:?expected a user systemd session}"
    export RTN_TEST_BUS="${DBUS_SESSION_BUS_ADDRESS:-unix:path=$XDG_RUNTIME_DIR/bus}"
elif [[ ${3:-} == --windows ]]; then
    driver=cache_windows
elif [[ ${3:-} == --frequency ]]; then
    driver=cache_frequency
elif [[ ${3:-} == --cache ]]; then
    driver=cache_window
    for tool in wl-copy wl-paste; do command -v "$tool" >/dev/null; done
elif [[ -n ${3:-} ]]; then
    baseline=$(realpath "$3")
    test -x "$baseline"
    control=baseline
fi
for tool in wtype grim magick; do command -v "$tool" >/dev/null; done
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/table-latency.XXXXXX")
echo "Latency evidence: $run"
if [[ $control == baseline ]]; then
    # Reuse the same launcher, bundle, index format and synthetic source.
    # Both producers still get independent session databases.
    cp "$fixtures/book-demo" "$run/"
    ln -s "$baseline" "$run/book-software"
    ln -s "$fixtures/viewer" "$fixtures/index-format.txt" "$run/"
fi
if [[ ${3:-} != --sweep && ${3:-} != --scale && ${3:-} != --cold ]]; then
    xml=$(pkg-config --variable=pkgdatadir wayland-protocols)/stable/presentation-time/presentation-time.xml
    wayland-scanner client-header "$xml" "$run/presentation.h"
    wayland-scanner private-code "$xml" "$run/presentation.c"
    cc -Wall -Werror -I"$run" $(pkg-config --cflags wayland-client sdl3) \
       -c tests/conformance/table_latency.c -o "$run/observer.o"
    cc $(pkg-config --cflags wayland-client) -c "$run/presentation.c" -o "$run/presentation.o"
    cargo rustc --locked --offline --no-default-features --features software-window \
        --example rattle-window -j 2 --target-dir "$fixtures/latency-target" -- \
        -C link-arg="$run/observer.o" -C link-arg="$run/presentation.o" \
        -C link-arg=-Wl,--wrap=SDL_UpdateWindowSurface,--wrap=SDL_UpdateWindowSurfaceRects \
        -C link-arg=-lwayland-client -C link-arg=-lSDL3
    cp "$fixtures/latency-target/debug/examples/rattle-window" "$run/"
fi
cd poc/pure-rattle
export RTN_TABLE_LAYOUT_DIR="$run"
export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/no-bus"
source tests/compositor.sh
swaymsg -q 'output HEADLESS-1 mode 840x600'
if [[ $driver == cache_pressure ]]; then
    swaymsg -q 'output HEADLESS-1 mode 3360x1200'
    swaymsg -q 'focus_follows_mouse no'
    swaymsg -q 'for_window [shell="xdg_shell"] floating enable'
    (cd ../.. && python3 -BI "tests/conformance/$pressure_driver.py" "$fixtures" "$run" "${2:-2}")
elif [[ $driver == cache_limit ]]; then
    python3 -BI ../../tests/conformance/cache_limit.py "$fixtures" "$run" "${2:-2}" "$4"
elif [[ $driver == cache_windows ]]; then
    python3 -BI ../../tests/conformance/cache_windows.py "$fixtures" "$run" "${2:-4}"
elif [[ $driver == cache_frequency ]]; then
    python3 -BI ../../tests/conformance/cache_frequency.py "$fixtures" "$run" "${2:-6}"
elif [[ $driver == cache_window ]]; then
    python3 -BI ../../tests/conformance/cache_window.py "$fixtures" "$run" "${2:-8}"
else
    python3 -BI ../../tests/conformance/table_latency.py "$fixtures" "$run" "${2:-5}" "$control"
fi
