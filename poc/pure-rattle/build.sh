#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p "${1:-../../out/pure-rattle}"
../../runtime/rattle/platform/linux/link.sh "$(realpath "${1:-../../out/pure-rattle}")" "$PWD/src/main.rt"
