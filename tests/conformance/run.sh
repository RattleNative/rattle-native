#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
if (( $# > 1 )) || [[ -n ${1:-} && $1 != --window && $1 != --regression ]]; then
    echo "usage: $0 [--window|--regression]" >&2
    exit 2
fi
mkdir -p out
run=$(mktemp -d "$PWD/out/conformance.XXXXXX")
echo "Evidence: $run"
bazel=${BAZEL:-../rattle/rattle/build/bazel}
if [[ -z ${BAZEL:-} && ! -x "$bazel" ]]; then bazel=bazel; fi
if ! cargo --version >/dev/null 2>&1 && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
"$bazel" build --jobs=2 //compiler:rtnc //runtime/rattle:replay
cargo build --quiet --locked --offline -j 1 --lib --no-default-features --target-dir "$run/target"
rustc --edition 2024 tests/conformance/reference.rs \
    --extern rattle_native="$run/target/debug/librattle_native.rlib" -o "$run/reference"
cp bazel-bin/runtime/rattle/replay "$run/replay"
cp bazel-bin/compiler/rtnc "$run/rtnc"
# Same compiler as ./rattle-native build, with no shared out/counter.rshb.
"$run/rtnc" <examples/counter.rsh >"$run/counter.rshb"
"$run/rtnc" <tests/conformance/alternate.rsh >"$run/alternate.rshb"
"$run/rtnc" <tests/conformance/styled.rsh >"$run/styled.rshb"
"$run/rtnc" <examples/mirror.rsh >"$run/mirror.rshb"
"$run/rtnc" <tests/conformance/form.rsh >"$run/form.rshb"
"$run/rtnc" <examples/queue.rsh >"$run/queue.rshb"
node tsx/cli.mjs tests/conformance/tasks.tsx "$run/rtnc" >"$run/tasks.rshb"
node tsx/cli.mjs examples/board.tsx "$run/rtnc" >"$run/board.rshb"
(
    git rev-parse HEAD
    git -C ../rattle/rattle rev-parse HEAD
    "$bazel" --version
    rustc --version
    sha256sum examples/queue.rsh tests/conformance/tasks.tsx examples/counter.rsh examples/board.tsx examples/mirror.rsh tests/conformance/{alternate,styled,form}.rsh
    cd "$run"
    sha256sum rtnc reference replay *.rshb
    head -n1 *.rshb
) >"$run/versions.txt"
python3 -I tests/conformance/check.py "$run" | tee "$run/results.txt"
python3 -I tests/conformance/virtual.py "$run" | tee -a "$run/results.txt"
if [[ ${1:-} == --window ]]; then
    tests/conformance/window.sh "$run"
elif [[ ${1:-} == --regression ]]; then
    tests/conformance/paged.sh --regression-check 2>&1 | tee -a "$run/results.txt"
    echo "PASS headless regression" | tee -a "$run/results.txt"
fi
