# Sourced by both window tests from the POC directory. Requires a private $run.
# Keep build-time compiler symbols separate from the app's symbol table.
nm "${RATTLE_ROOT:-../../../rattle/rattle}/build/rattle" | awk '/antt_/ && ++n<=3' >"$run/compiler-antt.txt"
readelf -d "$run/desktop" >"$run/dynamic.txt"
nm -u "$run/imports.o" >"$run/imports.txt"
nm "$run/desktop" >"$run/symbols.txt"
source tests/compositor.sh
