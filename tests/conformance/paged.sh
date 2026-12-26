#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
modes=(--window --software --edit --bench --bench-journals --bench-io --bench-wal --bench-passive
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
python3 -I tests/conformance/build_reference.py "$run" tests/conformance/page_reference.rs --features sqlite
# Keep the test image compiler paired with its interfaces even if another
# build has replaced build/rattle. Honor an explicit toolchain root.
mode=${1:-}
editable=false
if [[ $mode == --edit || $mode == --software || $mode == --bench* || $mode == --recover-limit || $mode == --*-check ]]; then editable=true; fi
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
if [[ $mode == --software || $mode == --regression-check ]]; then
    node tsx/cli.mjs examples/book-grid.tsx "$run/rtnc" >"$run/book-grid.rshb"
    node tsx/cli.mjs examples/session-grid.tsx "$run/rtnc" >"$run/session-grid.rshb"
    cmp "$run/book-grid.rshb" "$run/editable.rshb"
    runtime/rattle/paging/build.sh "$run/soft" --software
    cp "$run/soft/desktop" "$run/book-software"
    cp tests/conformance/book-demo.sh "$run/book-demo"
    cp tests/conformance/book-demo.sh "$run/session-demo"
    cp tests/conformance/book-demo.sh "$run/portfolio-demo"
    python3 -I tests/conformance/portfolio.py "$run"
    sha256sum tests/conformance/portfolio.py "$run/portfolio-grid.rshb" "$run/portfolio-demo" >>"$run/versions.txt"
    if [[ -n ${RATTLE_FRAME:-} ]]; then
        cp "$RATTLE_FRAME" "$run/rattle-frame"
    else
        cargo build --locked --offline --no-default-features --features software-drawing \
            --example rattle-frame -j 2 --target-dir "$run/target"
        cp "$run/target/debug/examples/rattle-frame" "$run/"
    fi
    (cd "$run" && sha256sum soft/src/*.rt book-software book-demo book-grid.rshb session-demo session-grid.rshb rattle-frame &&
        readelf -d book-software rattle-frame) >>"$run/versions.txt"
    python3 -I tests/conformance/software_table.py "$run" | tee -a "$run/results.txt"
    python3 -I tests/conformance/software_model.py "$run" | tee -a "$run/results.txt"
    python3 -I tests/conformance/software_grid.py "$run" | tee -a "$run/results.txt"
    # Pause inside SQLite or after a completed read with the same Rattle object.
    runtime/rattle/paging/build.sh "$run/query-probe" --software "$PWD/tests/conformance/query_probe.c"
    cmp "$run/soft/desktop.object" "$run/query-probe/desktop.object"
    sha256sum tests/conformance/{query_probe.c,software_driver.py,software_async.py} runtime/rattle/paging/progress.c \
        "$run/query-probe/desktop" >>"$run/versions.txt"
    python3 -I tests/conformance/software_async.py "$run" | tee -a "$run/results.txt"
    if [[ $mode == --software ]]; then exit 0; fi
    # Check statement counts on synthetic first pages, with no latency threshold.
    runtime/rattle/paging/build.sh "$run/filter-trace" --software "$PWD/tests/conformance/table_filter.c"
    cmp "$run/soft/desktop.object" "$run/filter-trace/desktop.object"
    sha256sum tests/conformance/{table_filter.c,table_filter.py,table_cache.py,cache_stress.py,cache_batch.py,cache_compare.py,cache_distribution.py,cache_soak.py,table_paging.py} "$run/filter-trace/desktop" >>"$run/versions.txt"
    python3 -I tests/conformance/table_filter.py "$run" "$run/filter-trace/desktop" --first-page --rounds 1 | tee -a "$run/results.txt"
    # Assert policy decisions and edit invalidation without timing thresholds.
    python3 -I tests/conformance/table_cache.py "$run" "$run/filter-trace/desktop" --rounds 1 | tee -a "$run/results.txt"
    python3 -I tests/conformance/cache_stress.py "$run" "$run/filter-trace/desktop" --check | tee -a "$run/results.txt"
    python3 -I tests/conformance/cache_compare.py "$run" "$run/filter-trace/desktop" --check | tee -a "$run/results.txt"
    # Keep SQLite lifetime probes out of the timing executable.
    mkdir "$run/reader-test"
    cp -R "$run/soft/src" "$run/reader-test/"
    runtime/rattle/platform/linux/link.sh "$run/reader-test" src/main.rt paging "$PWD/tests/conformance/reader_memory.c" --reader-test
    cmp "$run/soft/desktop.object" "$run/reader-test/desktop.object"
    sha256sum tests/conformance/reader_memory.c "$run/reader-test/desktop" >>"$run/versions.txt"
    python3 -I tests/conformance/cache_batch.py "$run" "$run/reader-test/desktop" --check-readers | tee -a "$run/results.txt"
    python3 -I tests/conformance/cache_distribution.py "$run" "$run/reader-test/desktop" --check | tee -a "$run/results.txt"
    sha256sum tests/conformance/cache_merge.py >>"$run/versions.txt"
    python3 -I tests/conformance/cache_merge.py "$run" "$run/reader-test/desktop" --check | tee -a "$run/results.txt"
    # Only the activity experiment needs a modified copy of the worker.
    mkdir "$run/activity-reader"
    cp -R "$run/soft/src" "$run/activity-reader/"
    git apply --no-index --directory="${run#"$PWD"/}/activity-reader" tests/conformance/cache_activity.patch
    runtime/rattle/platform/linux/link.sh "$run/activity-reader" src/main.rt paging "$PWD/tests/conformance/reader_memory.c" --reader-test
    sha256sum tests/conformance/cache_activity.{py,patch} "$run/activity-reader/desktop" >>"$run/versions.txt"
    python3 -I tests/conformance/cache_activity.py "$run" "$run/reader-test/desktop" "$run/activity-reader/desktop" --check | tee -a "$run/results.txt"
    python3 -I tests/conformance/cache_soak.py "$run" "$run/reader-test/desktop" --check | tee -a "$run/results.txt"
fi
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
