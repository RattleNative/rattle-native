#!/usr/bin/env bash
set -euo pipefail
fixtures=$(realpath "${1:?expected a staged synthetic Book fixture}")
cd "$(dirname "$0")/../.."
[[ -s "$fixtures/viewer/table/books.sqlite3" && -s "$fixtures/editable.rshb" ]]
if [[ -z ${RATTLE_ROOT:-} && -x "$fixtures/toolchain/build/rattle" ]]; then
    export RATTLE_ROOT="$fixtures/toolchain"
fi
run=$(mktemp -d "$fixtures/retry.XXXXXX")
echo "Retry evidence: $run"
mkdir -p "$run/src/sqlite/write"
cp "$fixtures/src/"{cache,fixture,sqlite,table}.rt "$run/src/"
cp "$fixtures/src/sqlite/"{write,short}.rt "$run/src/sqlite/"
printf '\npub mod retry;\n' >>"$run/src/sqlite/write.rt"
cp tests/conformance/{retry,retention,schedule}.rt "$run/src/sqlite/write/"
printf '\nmod retention;\nmod schedule;\n' >>"$run/src/sqlite/write.rt"
cp tests/conformance/retry_main.rt "$run/src/main.rt"
runtime/rattle/platform/linux/link.sh "$run" src/main.rt paging "$PWD/tests/conformance/retry_probe.c" --retry-test
sha256sum tests/conformance/{retry.sh,retry_probe.c,retry.rt,retry_main.rt,retry.py,retention.rt,retention.py,schedule.rt,schedule.py,segments.py,adaptive_retention.py,limit_recovery.py,regression.py} \
    "$run/desktop" "$run/src/"*.rt "$run/src/sqlite/"*.rt "$fixtures/desktop" \
    "$fixtures/reference" "$fixtures/editable.rshb" "$fixtures/viewer/table/books.sqlite3" >"$run/versions.txt"
python3 -I tests/conformance/retry.py "$fixtures" "$run" "${2:---retry-check}" | tee "$run/results.txt"
