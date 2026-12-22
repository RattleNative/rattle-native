# Rattle Native · Getting started

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native is an experimental framework for native desktop apps. Write your UI in TSX, compile it with Rattle, and run the resulting `.rshb` bundle with Rust. The compiler resolves `@rattlenative/core` and `@rattlenative/ui` locally. Existing projects can keep using `./rsh`, `rsh`, and `rsh/ui`.

Use `./rtn` as a shortcut for `./rattle-native`. Both launchers accept the same arguments. Settings such as `RTN_RENDERER` take precedence over their `RSH_*` equivalents. The launcher and runtime use the old value only when the new variable is unset.

[TSX, components, and data](tsx.md)

## Set up the toolchain

Start in the repository root on x86-64 Linux. Build Rattle at `../rattle/rattle` first. Install Bazel 9.3.1, a Rust toolchain supporting edition 2024, Node.js, npm, `pkg-config`, and the development packages for SDL3, Pango, Cairo, and SQLite.

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

The launcher prefers `../rattle/rattle/build/bazel`. Set `BAZEL` to override it. The first build may take several minutes. Only TSX needs npm packages. To open a window, use a graphical session with fonts for the text you plan to display.

## Run your first screen

Use `./rattle-native` to run the local launcher. On a machine without a display, run just the first command. It prints the initial state and the result of each action.

```sh
./rtn inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![The design board with one card in progress](../board.png)

Open the [board](../../examples/board.rsh) and click **Finish**. The card moves to the completed column. The second `@toggle` moves it back.

## Edit a TSX screen

In the [scoreboard](../../examples/tailwind.tsx), the first command scores two points for Violet and one for Mint. The second opens a fresh window and watches your files.

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

Score a point, change `bg-violet-100` to `bg-amber-100`, and save. The color changes and the score stays. A type error leaves the last working version interactive.

## Browse 100,000 books

With Python 3 installed, run either command. Each creates a separate temporary SQLite database and removes it on exit. The first opens the [library](../../examples/paged.tsx). The second runs without a window.

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

Focus the table and press End. The last eight rows appear. In the terminal, look for `page 99992..100000 of 100000 (8 resident)`. Sorting by page count keeps ID 100000 selected. Searching for `099999` then leaves one matching title.

![The last eight books with ID 100000 selected](../paged.png)

## Cargo and Bazel dependencies

The Cargo package and Bazel module are named `rattle_native`. To keep existing `use rsh::…` imports, add `package = "rattle_native"` to the `rsh` dependency in `Cargo.toml`. To keep `@rsh//…` labels, use `bazel_dep(name = "rattle_native", repo_name = "rsh")` and update the module name in overrides.

The launcher uses `//compiler:rtnc`. Building `//compiler:rshc` still produces the same compiler at `bazel-bin/compiler/rshc` for existing scripts.

[Dependency examples](../../README.md#cargo-and-bazel-dependencies)

## Verify your changes

The first command checks the compiler and runtime. The second checks TypeScript, both TSX engines, and the examples.

```sh
./rattle-native test
npm test
```

To check clipped text without opening a window, run `cargo test --locked --no-default-features --features software-drawing`. The [drawing benchmark](../software-drawing.md) measures repeated redraws of an 18-pixel strip after the first render at a fixed scroll position.

The [tree update proof](../../diff/proofs/Lib.antt) covers replaying patches to reconstruct a target tree. Rust event handling, drawing, and SQLite queries are tested separately.

[TSX, components, and data](tsx.md)

## License

Rattle Native is licensed under the [Apache License, Version 2.0](../../LICENSE).
