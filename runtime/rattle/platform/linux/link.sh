#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
rt=$(realpath -m "${RATTLE_ROOT:-../../../rattle/rattle}")
compiler=$rt/build/rattle
lib=$rt/build/stage5
out=$1
entry=$2
mkdir -p "$out"
crates=(core global alloc os access heap std)
flags=(--crate-name desktop --library-crates "$(IFS=,; echo "${crates[*]}")")
wal_link=()
timing=${5:-}
if [[ $timing == --timing-recovery ]]; then timing=--timing-soak; fi
if [[ $timing == --timing-passive || $timing == --timing-soak || $timing == --timing-reclaim ]]; then
    timing=--timing-wal
    wal_link=(-Wl,--wrap=sqlite3_close -pthread)
fi
if [[ $timing == --timing-wal || $timing == --wal-test ]]; then
    wal_link+=(-Wl,--wrap=sqlite3_backup_init,--wrap=sqlite3_backup_finish)
fi
if [[ ! -x "$compiler" || ! -r "$lib/std.object" ]]; then
    echo "Expected a bootstrapped Rattle tree at $rt (build/rattle and build/stage5)." >&2
    exit 1
fi
if [[ ${3:-} == paging ]]; then
    packages=(sqlite3)
    host=()
    if [[ ${5:-} == --queries || ${5:-} == --reader-test ]]; then
        cc -Wall -Wextra -Werror $(pkg-config --cflags sqlite3) -c "$4" -o "$out/progress.o"
        host+=("$out/progress.o" -pthread)
        if [[ ${5:-} == --reader-test ]]; then
            host+=(-Wl,--wrap=sqlite3_open_v2,--wrap=sqlite3_close)
        fi
    elif [[ ${5:-} == --wal-test ]]; then
        cc -Wall -Wextra -DPAGED_WAL $(pkg-config --cflags sqlite3) -c "$4" -o "$out/wal-test.o"
        host+=("$out/wal-test.o" -Wl,--wrap=sqlite3_step,--wrap=sqlite3_close)
    elif [[ ${5:-} == --retry-test ]]; then
        cc -Wall -Wextra -Werror $(pkg-config --cflags sqlite3) -c "$4" -o "$out/retry.o"
        host+=("$out/retry.o" -Wl,--wrap=sqlite3_step)
    fi
else
    packages=(sdl3 pangocairo cairo)
    host=("$out/events.o")
    flags_c=()
    timing_flags=()
    if [[ ${3:-} == paged-window ]]; then
        packages+=(sqlite3)
        flags_c+=(-DRATTLE_PAGED)
        if [[ $timing == --timing || $timing == --timing-io || $timing == --timing-wal ]]; then
            host+=(-Wl,--wrap=SDL_WaitEvent,--wrap=SDL_UpdateWindowSurfaceRects,--wrap=sqlite3_prepare_v2)
            if [[ $timing == --timing-io || $timing == --timing-wal ]]; then
                host+=(-Wl,--wrap=sqlite3_open_v2)
                timing_flags=(-DPAGED_COMMIT_IO)
                if [[ $timing == --timing-wal ]]; then timing_flags+=(-DPAGED_WAL); fi
                case $5 in
                    --timing-recovery) timing_flags+=(-DPAGED_PASSIVE -pthread -DPAGED_SOAK -DPAGED_RECOVERY) ;;
                    --timing-passive|--timing-soak|--timing-reclaim) timing_flags+=(-DPAGED_PASSIVE -pthread) ;;
                esac
                if [[ $5 == --timing-soak || $5 == --timing-reclaim ]]; then timing_flags+=(-DPAGED_SOAK); fi
                if [[ $5 == --timing-reclaim ]]; then timing_flags+=(-DPAGED_RECLAIM); fi
            fi
        elif [[ -n ${4:-} ]]; then
            host+=(-Wl,--wrap=SDL_PushEvent)
        fi
        cc -Wall -Wextra "${timing_flags[@]}" $(pkg-config --cflags sdl3 sqlite3) -c "${4:-paging/progress.c}" -o "$out/progress.o"
        host+=("$out/progress.o")
        if [[ -n ${4:-} ]]; then host+=(-Wl,--wrap=sqlite3_step); fi
    fi
fi
pkg-config --exists "${packages[@]}"
deps=()
objects=()
for name in "${crates[@]}"; do
    deps+=(--interface "$lib/$name.interface" --codegen-interface "$lib/$name.codegen-interface")
    objects+=("$lib/$name.object")
done
# Source locations are embedded in the object. Keep staged paths stable across runs.
(cd "$out" && "$compiler" object --baseline "${flags[@]}" "${deps[@]}" --output desktop.object "$entry")
objects+=("$out/desktop.object")
"$compiler" imports "${flags[@]}" --output "$out/imports.o" "${objects[@]}"
# Use a C host image. Rattle's Bazel cc_deps path would link Rust std.
if [[ ${3:-} != paging ]]; then
    cc -Wall -Wextra "${flags_c[@]}" $(pkg-config --cflags sdl3 pangocairo) -c platform/linux/events.c -o "$out/events.o"
fi
cc "$out/imports.o" "${host[@]}" "${wal_link[@]}" -Wl,--as-needed $(pkg-config --libs "${packages[@]}") \
    -Wl,-Map="$out/image.map" -o "$out/image"
# The standalone image linker requires --unproved. No proof verdict for this experiment.
"$compiler" link --unproved "${flags[@]}" --image "$out/image" --foreign-stack 1048576 \
    --output "$out/desktop" "${objects[@]}"
