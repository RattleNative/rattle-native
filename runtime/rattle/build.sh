#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p "${1:-../../out/rattle-window}"
out=$(realpath "${1:-../../out/rattle-window}")
# Keep the Bazel verdict target free of platform imports. Stage a separate crate
# with the same loader and state machine, using the same C host as the POC.
mkdir -p "$out/src"
cp src/{bundle,form,list,state,layout,tokens,trace,style,theme}.rt platform/linux/{main,paint,edit}.rt \
    platform/linux/ffi.rt "$out/src/"
platform/linux/link.sh "$out" src/main.rt
