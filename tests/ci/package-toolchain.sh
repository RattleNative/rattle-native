#!/usr/bin/env bash
# Package an existing Linux bootstrap for CI. This script never uploads files.
set -euo pipefail
export LC_ALL=C
repo=$(realpath "${1:?expected a Rattle checkout with a completed bootstrap}")
dest=$(realpath -m "${2:?expected a new output directory}")
rev=3237c1496bb7566637d2bacf51c67d8c984d4e56
archive=rattle-ci-${rev:0:12}-linux-x86_64.tar.gz
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/source" "$work/package/build/stage5"
build=$work/package/build

# Do not ship the mutable build/rattle, Bazel caches, or unrelated build files.
files=(rattle {core,global,alloc,os,access,heap,std}.{interface,codegen-interface,object})
for f in "${files[@]}"; do
    cp "$repo/rattle/build/stage5/$f" "$build/stage5/"
    cmp "$repo/rattle/build/stage4/$f" "$build/stage5/$f"
done
(cd "$build/stage5" && sha256sum "${files[@]}") > "$build/SHA256SUMS"
# This preview is tied to the exact stage 5 inputs tested for this revision.
echo "12491c6546a1546028bd9b7f7e0a778a6bb7293b8657bd36ad448776a1a6931c  $build/SHA256SUMS" | sha256sum -c -
ln "$build/stage5/rattle" "$build/rattle"

# Collect notices from the pinned sources in isolation. Reuse AnTT's lockfile
# for each metadata query so Cargo can find the locked, yanked serde_core.
git -C "$repo" archive "$rev" | tar -xf - -C "$work/source"
cd "$work/source"
sed '/^  manifest=$(cargo metadata/i\  install -m 644 Cargo.lock "$work/fetch/"' \
    rattle/bootstrap/notices.sh > rattle/bootstrap/ci-notices.sh
bash rattle/bootstrap/ci-notices.sh
mv rattle/build/notices "$build/"
cp LICENSE NOTICE "$build/notices/"
cp antt/mathlib/NOTICE.md "$build/notices/antt/mathlib-NOTICE.md"
cat > "$build/SOURCE.md" <<INFO
# Rattle CI preview for x86-64 Linux

Source and bootstrap instructions are in [Rattle at $rev](https://github.com/RattleNative/rattle/blob/$rev/rattle/README.md#building-from-source).
This archive includes the matching stage 5 compiler and seven library crates for Rattle Native headless tests.
The compiler itself is outside the proof guarantee. See notices/LICENSE, notices/NOTICE and notices/README.md for licensing and third-party credits.
Run (cd build/stage5 && sha256sum -c ../SHA256SUMS) after extracting into the rattle/ subdirectory of that checkout.
INFO

mkdir "$dest"
cd "$dest"
tar --sort=name --format=gnu --mtime=@0 --owner=0 --group=0 --numeric-owner \
    --mode='u+rwX,go+rX,go-w' -C "$work/package" -cf - build | gzip -n > "$archive"
sha256sum "$archive" > "$archive.sha256"
cat "$archive.sha256"
