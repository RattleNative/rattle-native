#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
extra=()
case "${1:-}" in
    --software|--software-window|--regression) extra=(//runtime/rattle:software) ;;
    ""|--window) ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
esac
if (( $# > 1 )); then
    echo "usage: $0 [--window|--software|--software-window|--regression]" >&2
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
"$bazel" build --jobs=2 //compiler:rtnc //runtime/rattle:replay "${extra[@]}"
python3 -I tests/conformance/build_reference.py "$run" tests/conformance/reference.rs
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
if (( ${#extra[@]} )); then
    node tsx/cli.mjs examples/virtual-list.tsx "$run/rtnc" >"$run/virtual-list.rshb"
    sha256sum examples/virtual-list.tsx "$run/virtual-list.rshb" >>"$run/versions.txt"
    cargo build --locked --offline --no-default-features --features software-drawing \
        --example rattle-frame -j 2 --target-dir "$run/target"
    cp bazel-bin/runtime/rattle/software "$run/target/debug/examples/rattle-frame" "$run/"
    (cd "$run" && sha256sum software rattle-frame && readelf -d software rattle-frame) >>"$run/versions.txt"
    python3 -I tests/conformance/software.py "$run" | tee -a "$run/results.txt"
    python3 -I tests/conformance/software_list.py "$run" | tee -a "$run/results.txt"
    node tsx/cli.mjs examples/semantic.tsx "$run/rtnc" >"$run/semantic.rshb"
    node tsx/cli.mjs examples/semantic.tsx "$run/rtnc" --theme-pair >"$run/semantic.pair"
    sha256sum examples/semantic.tsx "$run/semantic.rshb" "$run/semantic.pair" >>"$run/versions.txt"
    node tsx/cli.mjs examples/controls.tsx "$run/rtnc" --theme-pair >"$run/controls.pair"
    sha256sum examples/controls.tsx "$run/controls.pair" >>"$run/versions.txt"
    python3 -I tests/conformance/software_theme.py "$run" | tee -a "$run/results.txt"
    node tsx/cli.mjs examples/layout.tsx "$run/rtnc" --theme-pair --measure="$run/rattle-frame" >"$run/layout.pair"
    sha256sum examples/layout.tsx "$run/layout.pair" >>"$run/versions.txt"
    node tsx/cli.mjs examples/wrap.tsx "$run/rtnc" --theme-pair >"$run/wrap.pair"
    sha256sum examples/wrap.tsx "$run/wrap.pair" >>"$run/versions.txt"
    node tsx/cli.mjs examples/grid.tsx "$run/rtnc" --theme-pair >"$run/grid.pair"
    sha256sum examples/grid.tsx "$run/grid.pair" >>"$run/versions.txt"
    node tsx/cli.mjs examples/shell.tsx "$run/rtnc" --theme-pair >"$run/shell.pair"
    sha256sum examples/shell.tsx "$run/shell.pair" >>"$run/versions.txt"
    node tsx/cli.mjs examples/inbox.tsx "$run/rtnc" --theme-pair >"$run/inbox.pair"
    sha256sum examples/inbox.tsx "$run/inbox.pair" >>"$run/versions.txt"
    python3 -I tests/conformance/software_inbox.py "$run" | tee -a "$run/results.txt"
    node tsx/cli.mjs examples/streams.tsx "$run/rtnc" --theme-pair >"$run/streams.pair"
    sha256sum examples/streams.tsx "$run/streams.pair" >>"$run/versions.txt"
    python3 -I tests/conformance/software_scroll.py "$run" | tee -a "$run/results.txt"
    python3 -I tests/conformance/software_layout.py "$run" | tee -a "$run/results.txt"
    node tsx/cli.mjs examples/flex.tsx "$run/rtnc" --theme-pair >"$run/flex.pair"
    sha256sum examples/flex.tsx "$run/flex.pair" >>"$run/versions.txt"
    python3 -I tests/conformance/software_metrics.py "$run" | tee -a "$run/results.txt"
fi
if [[ ${1:-} == --window ]]; then
    tests/conformance/window.sh "$run"
elif [[ ${1:-} == --software-window ]]; then
    tests/conformance/software-window.sh "$run"
elif [[ ${1:-} == --regression ]]; then
    RATTLE_FRAME="$run/rattle-frame" tests/conformance/paged.sh --regression-check 2>&1 | tee -a "$run/results.txt"
    echo "PASS headless regression" | tee -a "$run/results.txt"
fi
