#!/usr/bin/env bash
# Linux/glibc only. The allocator and release calls exist solely in the staged copy.
set -euo pipefail
fixtures=$(realpath "${1:?expected the paged.sh --software directory}")
cd "$(dirname "$0")/../.."
run=$(mktemp -d "$PWD/out/table-allocator.XXXXXXXX")
echo "Allocator evidence: $run"
runtime/rattle/paging/build.sh "$run/control" --software
mkdir "$run/probe"
cp -R "$run/control/src" "$run/probe/"
cp tests/conformance/cache_alloc.rt "$run/probe/src/observed.rt"
echo 'mod observed;' >> "$run/probe/src/main.rt"
worker="$run/probe/src/filter.rt"
sed -i '/unsafe { paged_unwatch(page.source().handle(), generation); }/a\    crate::observed::observe(page.source().handle());' "$worker"
test "$(grep -Fc 'crate::observed::observe(' "$worker")" = 1
runtime/rattle/platform/linux/link.sh "$run/probe" src/main.rt paging "$PWD/tests/conformance/cache_alloc.c" --queries
{
    getconf GNU_LIBC_VERSION
    pkg-config --modversion sqlite3
    sha256sum "$run"/{control,probe}/desktop tests/conformance/cache_alloc.{rt,c,py}
} > "$run/versions.txt"
python3 -BI tests/conformance/cache_alloc.py "$fixtures" "$run" "${2:-2}"
