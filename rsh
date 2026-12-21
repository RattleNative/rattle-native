#!/usr/bin/env bash
# Compatibility entry point for existing scripts.
exec "$(dirname "$0")/rattle-native" "$@"
