#!/usr/bin/env bash
# Installed beside the synthetic stores by paged.sh --software.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
case ${0##*/} in
    book-demo) source=viewer/table/books.sqlite3 ;;
    session-demo) source=study/table/sessions.sqlite3 ;;
    portfolio-demo) source=portfolio/table/projects.sqlite3 ;;
    *) echo "Run the staged book-demo, session-demo or portfolio-demo" >&2; exit 2 ;;
esac
session=$(mktemp -d "$root/session.XXXXXX")
exec "$root/book-software" "$root/$source" \
    "$(cat "$root/index-format.txt")" "$session/edit" --layout-dir "${RTN_TABLE_LAYOUT_DIR:-$root}" --async-queries "$@"
