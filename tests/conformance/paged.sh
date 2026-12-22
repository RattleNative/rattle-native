#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
modes=(--window --edit --bench --bench-journals --bench-io --bench-wal --bench-passive
       --bench-hybrid --bench-async-hybrid --bench-backpressure --bench-adaptive --bench-soak
       --bench-reclaim --bench-limits --recover-limit --retry-check --retention-check --schedule-check --segment-check
       --adaptive-retention-check --wal-check --regression-check)
valid=false
for option in "${modes[@]}"; do
    if [[ ${1:-} == "$option" ]]; then valid=true; break; fi
done
if (( $# > 1 )) || [[ $# == 1 && $valid == false ]]; then
    echo "usage: $0 [$(IFS='|'; echo "${modes[*]}")]" >&2
    exit 2
fi
mkdir -p out
run=$(mktemp -d "$PWD/out/paged.XXXXXX")
echo "Evidence: $run"
bazel=${BAZEL:-../rattle/rattle/build/bazel}
if [[ -z ${BAZEL:-} && ! -x "$bazel" ]]; then bazel=bazel; fi
if ! cargo --version >/dev/null 2>&1 && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
"$bazel" build --jobs=1 //compiler:rtnc //runtime/rattle/paging:cache_test
cp bazel-bin/compiler/rtnc bazel-bin/runtime/rattle/paging/cache_test "$run/"
"$run/cache_test" | tee "$run/results.txt"
node tsx/cli.mjs tests/conformance/paged.tsx "$run/rtnc" >"$run/paged.rshb"
cargo build --quiet --locked --offline -j 1 --lib --no-default-features --features sqlite \
    --target-dir "$run/target"
rustc --edition 2024 tests/conformance/page_reference.rs \
    --extern rattle_native="$run/target/debug/librattle_native.rlib" -L dependency="$run/target/debug/deps" -o "$run/reference"
# Keep the test image compiler paired with its interfaces even if another
# build has replaced build/rattle. Honor an explicit toolchain root.
mode=${1:-}
editable=false
if [[ $mode == --edit || $mode == --bench* || $mode == --recover-limit || $mode == --*-check ]]; then editable=true; fi
if [[ $editable == true && -z ${RATTLE_ROOT:-} && -x ../rattle/rattle/build/stage5/rattle ]]; then
    stage=$(realpath ../rattle/rattle/build/stage5)
    export RATTLE_ROOT="$run/toolchain"
    mkdir -p "$RATTLE_ROOT/build"
    ln -s "$stage" "$RATTLE_ROOT/build/stage5"
    ln -s "$stage/rattle" "$RATTLE_ROOT/build/rattle"
fi
runtime/rattle/paging/build.sh "$run"
(
    git rev-parse HEAD
    git -C ../rattle/rattle rev-parse HEAD
    sha256sum "${RATTLE_ROOT:-../rattle/rattle}/build/rattle"
    rustc --version
    pkg-config --modversion sqlite3
    sha256sum tests/conformance/{paged.tsx,page_reference.rs,paged.py}
    cd "$run"
    sha256sum src/*.rt src/sqlite/*.rt reference cache_test desktop paged.rshb
    readelf -d desktop
    nm -u image
) >"$run/versions.txt"
if [[ $editable == true ]]; then
    node tsx/cli.mjs tests/conformance/editable.tsx "$run/rtnc" >"$run/editable.rshb"
    sha256sum tests/conformance/{editable.tsx,editable.py,cell_window.py} "$run/editable.rshb" >>"$run/versions.txt"
    set -- --window
fi
python3 -I tests/conformance/paged.py "$run" "$@" | tee -a "$run/results.txt"
if [[ $mode == --edit || $mode == --regression-check ]]; then
    python3 -I tests/conformance/editable.py "$run" | tee -a "$run/results.txt"
fi
if [[ $mode == --regression-check ]]; then
    # Build one synthetic viewer, then give both suites private edit copies.
    tests/conformance/wal-recovery.sh "$run" | tee -a "$run/results.txt"
    tests/conformance/retry.sh "$run" "$mode" | tee -a "$run/results.txt"
elif [[ $mode == --bench* || $mode == --recover-limit ]]; then
    tests/conformance/paged-bench.sh "$run" "$mode"
    if [[ $mode == --bench-wal ]]; then tests/conformance/wal-recovery.sh "$run"; fi
elif [[ $mode == --wal-check ]]; then
    tests/conformance/wal-recovery.sh "$run"
elif [[ $mode == --*-check ]]; then
    tests/conformance/retry.sh "$run" "$mode"
elif [[ ${1:-} == --window ]]; then
    tests/conformance/paged-window.sh "$run"
fi
