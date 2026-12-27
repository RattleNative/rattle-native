#!/usr/bin/env bash
# Opt-in Linux experiment. Only the staged worker can release on overflow.
set -euo pipefail
fixtures=$(realpath "${1:?expected the paged.sh --software directory}")
rounds=${2:-24}
case "$rounds" in
    6|12|18|24|30|36|42|48) ;;
    *) echo 'Expected a multiple of 6 from 6 to 48 rounds' >&2; exit 2 ;;
esac
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/table-release.XXXXXXXX")
echo "Release evidence: $run"
timer="$PWD/tests/conformance/table_filter.c"
runtime/rattle/paging/build.sh "$run/control" --software "$timer"
mkdir "$run/probe"
cp -R "$run/control/src" "$run/probe/"
worker="$run/probe/src/sqlite/short.rt"
sed -i '/eprintln!("text cache limit {}", LIMIT);/r tests/conformance/cache_release.rt' "$worker"
test "$(grep -Fc 'std::alloc::release_kept();' "$worker")" = 1
runtime/rattle/platform/linux/link.sh "$run/probe" src/main.rt paging "$timer" --queries
sha256sum "$run"/{control,probe}/desktop tests/conformance/{table_filter.c,cache_release.rt,cache_release.py} > "$run/versions.txt"
unset PAGED_TRACE_QUERY
python3 -BI tests/conformance/cache_release.py "$fixtures" "$run" "$rounds"
