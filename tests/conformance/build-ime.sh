#!/usr/bin/env bash
set -euo pipefail
run=$1
cd "$(dirname "$0")"
wayland-scanner client-header ime.xml "$run/ime.h"
wayland-scanner private-code ime.xml "$run/ime-protocol.c"
cc -I"$run" ime.c "$run/ime-protocol.c" $(pkg-config --cflags --libs wayland-client) -o "$run/ime"
