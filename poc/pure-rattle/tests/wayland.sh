# Sourced by both window tests from the POC directory. Requires a private $run.
# Keep build-time compiler symbols separate from the app's symbol table.
nm "${RATTLE_ROOT:-../../../rattle/rattle}/build/rattle" | awk '/antt_/ && ++n<=3' >"$run/compiler-antt.txt"
readelf -d "$run/desktop" >"$run/dynamic.txt"
nm -u "$run/imports.o" >"$run/imports.txt"
nm "$run/desktop" >"$run/symbols.txt"
protocol=${POINTER_XML:-$(find /usr/share/wlr-protocols "${CARGO_HOME:-$HOME/.cargo}/registry/src" \
    -name wlr-virtual-pointer-unstable-v1.xml -print -quit 2>/dev/null || true)}
[[ -f "$protocol" ]] || { echo "Set POINTER_XML to wlr-virtual-pointer-unstable-v1.xml" >&2; exit 1; }
wayland-scanner client-header "$protocol" "$run/pointer.h"
wayland-scanner private-code "$protocol" "$run/pointer.c"
cc -I"$run" tests/click.c "$run/pointer.c" $(pkg-config --cflags --libs wayland-client) -o "$run/click"
export XDG_RUNTIME_DIR="$run" XDG_DATA_HOME="$run/data" XDG_CACHE_HOME="$run/cache"
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export SDL_VIDEO_DRIVER=wayland
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK I3SOCK WAYLAND_SOCKET
printf 'output HEADLESS-1 mode 600x420\ndefault_border none\n' >"$run/config"
sway -c "$run/config" >"$run/sway.log" 2>&1 &
wm=$!
cleanup() {
    if [[ -n ${app:-} ]]; then kill "$app" 2>/dev/null || true; fi
    kill "$wm" 2>/dev/null || true
    wait "$wm" 2>/dev/null || true
}
trap cleanup EXIT
for i in {1..100}; do
    [[ -S "$run/wayland-1" && -S "$run/sway-ipc.$UID.$wm.sock" ]] && break
    sleep .05
done
export WAYLAND_DISPLAY=wayland-1 SWAYSOCK="$run/sway-ipc.$UID.$wm.sock"
[[ -S "$run/$WAYLAND_DISPLAY" && -S "$SWAYSOCK" ]]
