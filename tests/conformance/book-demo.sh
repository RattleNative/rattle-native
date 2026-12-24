#!/usr/bin/env bash
# Installed beside the synthetic Book store by paged.sh --software.
set -euo pipefail
root=$(cd "$(dirname "$0")" && pwd)
session=$(mktemp -d "$root/session.XXXXXX")
exec "$root/book-software" "$root/viewer/table/books.sqlite3" \
    "$(cat "$root/index-format.txt")" "$session/edit" "$@"
