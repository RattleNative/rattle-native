#!/usr/bin/env bash
# Build all treatments from the same staged reader and the same CPU timer.
set -euo pipefail
fixtures=$(realpath "${1:?expected the paged.sh --software directory}")
rounds=${2:-20}
case "$rounds" in
    10|20|30|40) ;;
    *) echo 'Expected 10, 20, 30 or 40 rounds' >&2; exit 2 ;;
esac
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/table-builds.XXXXXXXX")
echo "Build evidence: $run"
timer="$PWD/tests/conformance/table_filter.c"
runtime/rattle/paging/build.sh "$run/control" --software "$timer"
for arm in direct dormant on off; do
    case "$arm" in
        direct) branch='if adaptive' ;;
        dormant) branch='if adaptive {} else' ;;
        on) branch='if adaptive == true ' ;;
        off) branch='if adaptive == false' ;;
    esac
    out="$run/$arm"
    mkdir "$out"
    cp -R "$run/control/src" "$out/"
    worker="$out/src/sqlite/short.rt"
    sed -i '/eprintln!("text cache limit {}", LIMIT);/a\                '"$branch"' { std::alloc::release_kept(); }' "$worker"
    test "$(grep -Fc 'std::alloc::release_kept();' "$worker")" = 1
    runtime/rattle/platform/linux/link.sh "$out" src/main.rt paging "$timer" --queries
done
for arm in control direct dormant on off; do
    nm -n "$run/$arm/desktop" > "$run/$arm/symbols.txt"
done
cmp "$run"/{direct,dormant}/symbols.txt
cmp "$run"/{on,off}/symbols.txt
for arm in on off; do
    objcopy -O binary --only-section=.rattle.text "$run/$arm/desktop" "$run/$arm/code.bin"
done
sha256sum "$run"/*/desktop tests/conformance/{table_filter.c,cache_release.py,cache_layout.py,cache_limit.py} > "$run/versions.txt"
unset PAGED_TRACE_QUERY RTN_TEST_TRIM
python3 -BI tests/conformance/cache_layout.py "$fixtures" "$run" "$rounds"
