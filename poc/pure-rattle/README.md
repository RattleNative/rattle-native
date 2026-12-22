# Pure Rattle Desktop

[English (US)](README.md) · [Español](docs/es.md) · [日本語](docs/ja.md) · [한국어](docs/ko.md) · [简体中文](docs/zh-cn.md) · [繁體中文](docs/zh-tw.md)

This optional experiment opens a 600 × 420 desktop window with a multilingual greeting and a counter. It runs independently of the TSX pipeline, the Rust runtime, and application data. Closing the window discards the count.

## Run from the repository root

Use x86-64 Linux with a desktop session, Bash, a C compiler, pkg-config, development files for SDL3, PangoCairo and Cairo, and Noto Sans CJK fonts. The build reads the [bootstrapped Rattle toolchain](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/README.md#building-from-source) at `../rattle/rattle` (`build/rattle` and `build/stage5`, tested with `5584ef617`). Set `RATTLE_ROOT` to an absolute path to use another checkout.

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

## Test in a private Wayland session

Install Sway, grim, wayland-scanner, Wayland client development files, binutils, Python 3, and ImageMagick 7. Set `POINTER_XML` to the absolute path to `wlr-virtual-pointer-unstable-v1.xml` if it is outside the system wlr-protocols directory and the Cargo source cache.

```sh
./poc/pure-rattle/test.sh
```

The test builds a separate executable, starts headless Sway, and uses a test-only Wayland pointer. It checks an outside click, two increments, missing glyphs, and a normal window close. The printed `out/pure-rattle/test.*` directory retains screenshots, logs, and linkage evidence. Only the 452 × 114 counter rectangle should change. SDL may present a larger area internally.

## What runs where

- **Compiler.** The self-hosted Rattle compiler embeds AnTT built with Rust. The test samples its symbols in `compiler-antt.txt`. The standalone [FFI link](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/compiler/backend/abi/ffi/README.md#building) requires `--unproved`. This experiment has no proof verdict.
- **Application.** [main.rt](src/main.rt) owns the event loop, hit testing, state, clipping, drawing, presentation, and cleanup. The executable includes Rattle library objects. The C compiler links the host image directly, bypassing the Rust standard library used by Rattle's Bazel foreign link.
- **Native dependencies.** [ffi.rt](src/ffi.rt) declares the C ABI. [events.c](events.c) reads the SDL event union. SDL3, PangoCairo, Pango, GObject, Cairo, and libc remain direct dependencies on the tested system. Inspect `imports.txt`, `image.map`, `symbols.txt`, `dynamic.txt`, and `loaded.txt` together. Marker checks cannot establish the implementation language of every transitive system library.
