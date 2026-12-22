#!/usr/bin/env bash
# Reuse the synthetic headless fixture created by paged.sh --bench-wal.
set -euo pipefail
fixtures=$(realpath "${1:?supply a staged --bench-wal fixture}")
cd "$(dirname "$0")/../.."
[[ -s "$fixtures/viewer/table/books.sqlite3" && -s "$fixtures/editable.rshb" ]]
if [[ -z ${RATTLE_ROOT:-} && -x "$fixtures/toolchain/build/rattle" ]]; then
    export RATTLE_ROOT="$fixtures/toolchain"
fi
run=$(mktemp -d "$fixtures/wal.XXXXXX")
echo "WAL recovery evidence: $run"
cp -R "$fixtures/src" "$run/"
runtime/rattle/platform/linux/link.sh "$run" src/main.rt paging "$PWD/tests/conformance/wal_probe.c" --wal-test
cmp "$fixtures/desktop.object" "$run/desktop.object"
sha256sum tests/conformance/{wal_probe.c,wal_recovery.py,test_journal.h} "$run/desktop" \
    "$fixtures/desktop" "$fixtures/reference" "$fixtures/editable.rshb" >"$run/versions.txt"
python3 -I tests/conformance/wal_recovery.py "$fixtures" "$run" | tee "$run/results.txt"
