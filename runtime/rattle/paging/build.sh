#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(realpath -m "${1:?expected a staging directory}")
mkdir -p "$out/src/sqlite"
cp paging/sqlite/{write,short}.rt "$out/src/sqlite/"
cp paging/src/cache.rt paging/{sqlite,fixture}.rt ../../compiler/src/table.rt "$out/src/"
case ${2:-} in
    --software)
        cp paging/software.rt "$out/src/main.rt"
        cp paging/{actions,columns,filter,filters,layout,model,paint,queries,viewport}.rt src/text.rt "$out/src/"
        platform/linux/link.sh "$out" src/main.rt paging "${3:-paging/progress.c}" --queries ;;
    --window)
        cp paging/window.rt "$out/src/main.rt"
        cp paging/{grid,filter,cell,queue}.rt platform/linux/ffi.rt "$out/src/"
        platform/linux/link.sh "$out" src/main.rt paged-window ;;
    "")
        cp paging/replay.rt "$out/src/main.rt"
        platform/linux/link.sh "$out" src/main.rt paging ;;
    *) echo "usage: $0 OUTPUT [--window|--software]" >&2; exit 2 ;;
esac
