# Rattle Native

[English (US)](docs/en-us/README.md) · [Español](docs/es/README.md) · [日本語](docs/ja/README.md) · [한국어](docs/ko/README.md) · [简体中文](docs/zh-cn/README.md) · [繁體中文](docs/zh-tw/README.md)

**Build native desktop apps in TSX.** Rattle Native is an experimental framework that compiles screens, state transitions, and data dependencies with Rattle. A Rust runtime handles input, layout, and painting. Compiled apps run without a JavaScript engine or a web view.

[Explore the library demo](examples/paged.tsx) · [Learn TSX and Tailwind](#tsx-and-tailwind) · [See what the proofs cover](#verification-boundaries)

![Library explorer showing the last eight of 100,000 books](docs/paged.png)

The library demo searches 100,000 sample books with SQLite FTS5. Edit a cell, paste a batch, or undo a change. The runtime keeps just the current page of rows in memory. Writes are synchronous by default. The [desktop write queue](#paste-and-undo-a-batch) is experimental.

## Quick start

Clone this repository next to the [Rattle repository](https://github.com/relationalproof/rattle). The build expects Rattle at `../rattle/rattle`. After cloning, run the launcher from the Rattle Native repository root.

```sh
git clone https://github.com/RattleNative/rattle-native.git
cd rattle-native
```

- **Compiler.** Use x86-64 Linux, a [bootstrapped Rattle checkout](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/README.md#building-from-source) at `../rattle/rattle`, Bazel 9.3.1, and a Rust toolchain supporting edition 2024. The launcher prefers `../rattle/rattle/build/bazel` when available. Set `BAZEL` to choose another executable. The first build can take several minutes to check the Rattle standard library.
- **Desktop.** Install `pkg-config` and the development files for SDL3, Pango, and Cairo. Check them with `pkg-config --modversion sdl3 pangocairo`. Opening a window requires a graphical session and fonts for the languages you display. The tested platform is Linux x86-64.
- **SQLite.** The default build and the launcher’s headless tests use the system SQLite library. Install its development files and check `pkg-config --modversion sqlite3`. The [typed collection store](src/sqlite.rs) uses strict tables. The tested Linux system has SQLite 3.54.1.
- **TSX.** Install Node.js and run `npm ci` once. Native `.rsh` files and compiled `.rshb` bundles work without npm packages.

After setting up the toolchain, run the library demo with temporary data.

```sh
npm ci
./rattle-native demo-paging --fts
```

Use `./rtn` as a shortcut for `./rattle-native` in any launcher command. For example, try `./rtn inspect examples/board.rsh @toggle @toggle` without opening a window. Cargo also builds a native `rtn` binary with the same runtime commands as `rattle-native`. Use the repository launcher to compile source files.

The TSX compiler resolves `@rattlenative/core` and `@rattlenative/ui` from this checkout. These imports do not require separate npm packages. Existing apps can keep using `./rsh`, `rsh`, and `rsh/ui`. The [Cargo package and Bazel module](#cargo-and-bazel-dependencies) are now named `rattle_native`. Source files, bundles, and storage paths keep their existing formats and names.

### Environment settings

Each `RTN_*` setting takes precedence over its `RSH_*` equivalent. For example, `RSH_RENDERER` applies only when `RTN_RENDERER` is unset. An empty value still counts as set.

| Setting | Default | Other values |
| --- | --- | --- |
| `RTN_TS_ENGINE` | `tsgo` | `tsrs` |
| `RTN_RENDERER` | `cairo` | `vello` |
| `RTN_RENDER_STATS` | Unset | Any value enables tracing |
| `RTN_LIST_LIMIT` | `128` | Integers from 1 through 10,000 |
| `RTN_SAVE_MODE` | `sync` | `background` for plain lists |
| `RTN_TABLE_WRITES` | `sync` | Experimental `queued` for paged SQLite tables with `run` |

Scripts that parse trace output should match the `rattle-native render`, `rattle-native write`, and `rattle-native vello` prefixes. The metric names are unchanged.

### More examples

| [Design board](examples/board.rsh) | After clicking **Finish** |
| --- | --- |
| ![App icons in the In progress column](docs/board.png) | ![The same card in the Completed column](docs/completed.png) |

```sh
./rattle-native run examples/board.rsh
./rattle-native inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/todo.rsh
./rattle-native run examples/planner.tsx            # Projects, tags, and tasks in one database
./rattle-native run examples/charts.tsx             # Daily study time and a weekly goal
./rattle-native run examples/ui.tsx                 # Styled native controls from @rattlenative/ui
./rattle-native run examples/overlays.tsx           # Select, popover, tooltip, and dialog
./rattle-native run examples/menus.tsx              # Select a duration and manage sessions
./rattle-native run examples/dialog.tsx             # Workspace preferences with an editable form
./rattle-native run examples/table.tsx              # Sort, scroll, and select SQLite rows
./rattle-native run examples/picker.tsx             # Search SQLite books and toggle favorites
./rattle-native run examples/search.tsx             # Search projects and open the command palette with Ctrl+K
./rattle-native run examples/layers.tsx             # Select and action menu inside a dialog
./rattle-native demo-scroll                         # Temporary list of 10,000 tasks
./rattle-native demo-paging                         # Temporary SQLite catalog of 100,000 books
./rattle-native run examples/mirror.rsh
./rattle-native run examples/focus.rsh
./rattle-native inspect examples/focus.rsh @log @log @log @reset
./rattle-native run examples/flow.rsh               # Switch between screens of different lengths
./rattle-native run                                 # Default counter
./rattle-native inspect examples/counter.rsh 2 2 3 4  # Headless, prints 0, 1, 2, 1, 0
./rattle-native build examples/counter.rsh          # Writes out/counter.rshb
./rattle-native run out/counter.rshb
./rattle-native test
./rattle-native bench                               # Requires Python 3
```

To distribute a compiled app on a compatible desktop, run `cargo build --locked` and copy `target/debug/rattle-native` and the bundle. Start it with `./target/debug/rattle-native run FILE.rshb`. For a CLI-only build, use `cargo build --locked --no-default-features` and `./target/debug/rattle-native inspect FILE.rshb`. Add `--features sqlite` to the CLI build to persist typed collections.

## Native desktop runtime

Rattle Native owns its widgets, text editing, keyboard focus, event dispatch, and paint order. There is no GPUI or GPUI Kit dependency. Use `cargo tree --locked --depth 1` to inspect direct dependencies. The core and CLI have no third-party Rust dependencies when built without default features.

| Layer | Responsibility |
| --- | --- |
| [Runtime](src/lib.rs) | Validate the bundle, apply transitions, and retain signals and lists |
| [Rust commands](src/host.rs) | Run typed handlers and apply signal, collection, and row updates |
| [SQLite store](src/sqlite.rs) | Restore typed records and commit changes before publishing UI updates |
| [Window host](src/desktop.rs) | Route SDL3 keyboard, pointer, clipboard, and IME events to keys and slots, then present frames |
| [Layout](src/desktop/layout.rs) | Measure text with Pango, select visible rows, and compute flex layouts with Taffy |
| [Frame updates](src/desktop/render.rs) | Compare frames, compute damage, and decide which nodes to record again |
| [Painting](src/desktop/paint.rs) | Record widgets, text, focus indicators, and messages, and update hit regions |
| [Display list](src/desktop/display.rs) | Retain ordered layers and replay commands through `Backend<T>` |
| [Cairo](src/desktop/cairo_backend.rs) | Rasterize on the CPU and preserve unchanged pixels |
| [Vello](src/desktop/vello_backend.rs) | Optionally rasterize and present GPU textures through wgpu and Vulkan |
| [Editor](src/desktop/edit.rs) | Move and delete by Unicode grapheme cluster, select text, use the clipboard, undo, and redo |

If any screen contains a text input, the desktop keeps the panel aligned to the top across screens so shared controls stay in place. Use Tab and Shift+Tab to move focus, Enter to activate a button or submit a field, and the mouse wheel to scroll. The editor supports Ctrl+A/C/X/V/Z/Y. The default backend is Cairo. SDL waits for input while idle and checks for outstanding host replies and background saves until they finish.

Chinese paste and grapheme deletion have been tested on Linux Wayland. IME candidate windows and other platforms still need testing. The runtime does not yet expose an OS accessibility tree.

### Offscreen drawing from Rust

The optional `software-drawing` feature provides the same retained canvas API for hosts that supply their own window. Disable default features to select it. When both features are enabled, `desktop` still selects Cairo.

```toml
rattle_native = { path = "../rattle-native", default-features = false, features = ["software-drawing"] }
```

This experimental renderer uses cosmic-text and Swash for system fonts and tiny-skia for shapes. It does not link SDL, Pango, or Cairo. It keeps an RGBA scratch surface, a clip mask and a separate native-endian ARGB buffer. Each replay clears the bounding rectangle of the damage on the scratch surface, draws visible layers and publishes only the damaged spans. Fractional clips round out to device pixels. Typography, fallback, bidirectional text and anti-aliasing can differ from Pango. Use system fonts that cover the required scripts.

Run `cargo test --locked --no-default-features --features software-drawing` to check the drawing API. See the [software drawing notes](docs/software-drawing.md) for benchmarks and integration checks.

#### Cairo backend

Use [`rattle_native::desktop::drawing`](src/desktop/drawing.rs) to keep your own window and event loop. Enable only `desktop` in the consumer's Cargo.toml.

```toml
[dependencies]
rattle_native = { path = "../rattle-native", default-features = false, features = ["desktop"] }
```

The existing desktop feature needs the SDL3 and Pango/Cairo development libraries. CPU drawing runs without opening a window, initializing SDL, compiling TSX, or loading SQLite or a GPU backend.

#### Drawing with either backend

- Create a `Canvas` with a logical size and a device pixel size. Record a background, numbered content layers and an overlay. Each layer clips to its logical bounds. Content indices start at zero. Append in order, then replace any index independently.
- Shape unwrapped text with `canvas.text_context().layout(text, font)`. Cache the immutable runs across frames. Place each run at an explicit cell origin. Paragraphs use a left-to-right base direction with embedded bidirectional spans. Cursor indices are UTF-8 byte offsets and measurements use logical units. After `resize` returns `Ok(true)`, refresh the context and runs, record all layers again and call `replay_full()`.
- For incremental changes, collect the device rectangles returned by `set_layer` and call `replay` once. Read `canvas.pixels()?` using its byte stride. The native-endian premultiplied ARGB32 format uses BGRA byte order on little-endian systems. Drop the buffer before drawing again.

Run `tests/drawing-consumer.sh` to build the [two-row example](examples/drawing.rs) separately for Cairo and software rendering in a temporary Cargo project. Pass `desktop` or `software-drawing` to select just one backend. It compares incremental updates against fresh full renders at 1×, 1.25× and 2×. Run `cargo test --locked --no-default-features --features desktop` for the desktop suite.

### Offscreen drawing driven by Rattle

On x86-64 Linux, the optional [Rattle adapter](runtime/rattle/src/software.rt) loads the bundle, lays out the screen, hit-tests clicks, applies patches and calculates damage. A separate [Rust drawing example](runtime/rattle/platform/software.rs) receives paint commands and the active field’s editing state. It shapes text, rasterizes to a retained software canvas and writes the last frame as a binary PPM. The default CLI and bundle format are unchanged.

With the [toolchain](#quick-start) installed, run these commands from the repository root. The click at `300,220` increments the counter once.

```sh
cargo build --locked --no-default-features --features software-drawing --example rattle-frame
./tests/conformance/run.sh --software
bazel-bin/compiler/rtnc < examples/counter.rsh | bazel-bin/runtime/rattle/software 300,220 | target/debug/examples/rattle-frame --check > out/one.ppm
```

The test run prints its own evidence directory with `.draw` commands and `.ppm` images. Pass up to 64 logical `x,y` clicks. This prototype supports a 600 × 420 viewport, RSH2 and RSH6 text, values, buttons, rows and columns, and normal or bold text. It clips labels to their rectangles. Use the interactive example below for scrolling, virtual lists and live input. Use system fonts with the required glyphs.

The drawing stream is private to this experiment. Each frame sends the full command list and the damaged rectangles. `--check` compares each partial replay with a full repaint. The Rattle build checks its own verdict. The Rust renderer, process boundary and pixel comparisons are outside that proof.

### Interactive software window

On x86-64 Linux, install the SDL3 development files and pkg-config in addition to the [toolchain](#quick-start). From the repository root, build the two programs and open the counter.

```sh
../rattle/rattle/build/bazel build --jobs=2 //compiler:rtnc //runtime/rattle:software
cargo build --locked --no-default-features --features software-window --example rattle-window
bazel-bin/compiler/rtnc < examples/counter.rsh | target/debug/examples/rattle-window bazel-bin/runtime/rattle/software
```

The [SDL3 presenter](runtime/rattle/platform/window.rs) starts one Rattle process and sends it the bundle, mouse gestures, keyboard actions and logical window sizes. Rattle owns the mounted tree, focus, hit testing and layout. The Rust host handles SDL events, text and pixels. Closing the window ends the input stream and waits for Rattle to exit.

| Input | Result |
| --- | --- |
| F6 | Switch between light and dark themes. |
| Tab / Shift+Tab | Move the two-tone focus ring forward or backward, wrapping at either end. |
| Enter / Space | Activate the focused button once per press. Focus follows its key when it moves between columns. |
| Escape or window focus loss | Escape cancels active composition first. Otherwise, Escape or loss of window focus clears focus. |
| Left click | Activate when both press and release hit the same control. The next Tab continues from that control. |
| Wheel, Page Up / Down | Scroll the content below the fixed title. |
| Home / End | Move to the start or end of a focused field. Elsewhere, jump to the top or bottom of the page. |

The window opens at 600 × 420. Rattle recomputes row widths and positions on resize, keeping text sizes and button heights fixed. The layout ranges from 320 × 420 to 4096 × 4096 logical units. Nested rows that cannot fit a narrow window use the original width. SDL scales the canvas when its dimensions differ from the surface. Resizing or exposing the window requires a full copy. At native size, other updates copy only damaged rectangles.

Run `./tests/conformance/run.sh --software-window` with `wtype`, `wl-clipboard` and the [private Wayland test dependencies](poc/pure-rattle/README.md). The test checks real Sway captures against offscreen replay, including focus after a board move, resized hit targets and clean shutdown. Headless CI checks the Rattle event stream, layout and incremental pixels without opening SDL windows.

#### Light and dark themes

The software window starts in light mode (`--theme=light`). To try dark mode, build the interactive example above, run `npm ci`, then open the checklist with 10,000 sample tasks.

```sh
node tsx/cli.mjs tests/conformance/tasks.tsx bazel-bin/compiler/rtnc |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme=dark --demo-rows=10000
```

Press **F6** while editing or scrolling. The window repaints once and keeps focus, selection, IME composition, undo history and scroll position. The choice lasts for this window only. The example does not read the system theme.

Rattle and the Rust presenter share [design tokens](runtime/rattle/src/tokens.rt) for colors, spacing, control sizes, corner radii and interaction states. Switching palettes keeps the same hit targets. Explicit bundle colors take precedence, including Tailwind colors resolved at compile time from [theme.css](tsx/theme.css).

For an offscreen capture, build `rattle-frame` as shown [above](#offscreen-drawing-driven-by-rattle) and pass the theme before the click coordinates.

```sh
bazel-bin/compiler/rtnc < examples/counter.rsh |
  bazel-bin/runtime/rattle/software --theme=dark 300,220 |
  target/debug/examples/rattle-frame --check > out/dark.ppm
```

#### Semantic Tailwind colors

After building the [interactive software window](#interactive-software-window) and running `npm ci`, try the [profile example](examples/semantic.tsx).

```sh
node tsx/cli.mjs examples/semantic.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

Type a name and press **F6**. In light mode, **Clear name** and the fixed swatch share the same teal. In dark mode, `bg-primary` changes to mint and `bg-[#0f766e]` stays teal. Hover over the button to see `hover:bg-primary-hover`. The field uses `border-input` when idle and the focus color while editing. Add `--theme=dark` to the window command to start in dark mode.

Define a light variable such as `--primary` and its `--dark-primary` override in [theme.css](tsx/theme.css). The TSX frontend resolves semantic variables for each palette. Colors without a dark override keep their original values. The software example supports a panel background on `App`, button hover backgrounds and input backgrounds, text and borders. Other controls and layout properties still depend on the software renderer's supported subset.

Use `--theme-pair` on both sides of the pipe. The frontend checks one TSX snapshot and runs the compiler twice. The stream contains two standard RSH6 bundles, light first, with a combined 4 MiB limit. Rattle validates both before painting, rejects differences outside style colors and keeps one live UI with two style sheets. Switching does not invoke Node or the compiler. The stream is private to the software examples. Normal builds and saved bundles still use a single palette.

#### Styled controls in the software window

The [Studio notes example](examples/controls.tsx) imports Button, Input, Card, CardTitle, CardDescription and Badge directly from [@rattlenative/ui](tsx/ui.tsx). After the [window build](#interactive-software-window) and `npm ci`, run both commands in this pipeline from the repository root.

```sh
node tsx/cli.mjs examples/controls.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair --disabled=clear
```

Type a title, open **Preview**, then choose **Edit title**. Try **Title tips** and press F6 to see the same variants in the other palette. Paste multiple lines into the input to see its validation border. A valid edit clears the error.

The optional `--disabled=clear` flag previews one named button on the initial RSH6 screen. It stays in the Tab order and ignores activation by keyboard and pointer, even after leaving the screen and returning. Omit the flag to enable **Clear**. This setting belongs to the software preview only.

The stock button recipes produce heights of 34 (`sm`), 40 (`default`) and 46 (`lg`) logical pixels. Font size and padding determine the hit area. Cards pass their text color to plain labels. A label's own color takes priority. The software font API renders `semibold` as bold. This example covers the four button variants and a subset of the component library. Rows share width equally unless a child sets a width constraint.

#### Responsive rows and measured labels

The [layout example](examples/layout.tsx) keeps **Clear** at 80 logical pixels and lets the input take the remaining space. At 600 pixels wide, the field is 384 pixels wide. At 320, it shrinks to 146. **Preview note** and the **Draft** badge fit their labels.

After building the [interactive software window](#interactive-software-window) and running `npm ci`, build the drawing host and pass its path to the TSX frontend.

```sh
cargo build --locked --no-default-features --features software-drawing --example rattle-frame
node tsx/cli.mjs examples/layout.tsx bazel-bin/compiler/rtnc --theme-pair --measure=target/debug/examples/rattle-frame |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

Try resizing while editing, press F6, then click **Preview note** and **Edit**. The same rectangles place the controls, handle pointer input and determine what to repaint.

| Tailwind classes | Software layout |
| --- | --- |
| `w-20`, `w-[96px]` | Reserve a fixed width. Siblings without a fixed width share the remaining space. |
| `min-w-20`, `max-w-64` | Bound the share. When a sibling reaches its limit, the others share the rest. |
| `w-fit` | Measure literal Text and Button labels, including Badge. Include padding and apply width limits. |
| `items-start`, `items-center`, `items-end` | Align children vertically in a Row or horizontally in a Column. |
| `justify-start`, `justify-center`, `justify-end`, `justify-between` | Distribute spare space along the container's main axis. Use `min-h-64` to reserve vertical space in a Column. |
| `text-left`, `text-center`, `text-right` | Align text within the label's rectangle. |

The optional `--measure` argument uses the same text shaper as the software window at build time. Both themes reuse the measurements. The bundle stores numeric widths, so rebuild on the target system when its fonts change. Leave dynamic labels flexible. Using `w-fit` on a binding or without a measurement tool fails the build. If a narrow window cannot accommodate the minimum widths, the software window retries at its original logical width. An impossible layout reports an error.

#### Wrapping rows and long labels

The [Field notes example](examples/wrap.tsx) uses a 192-pixel minimum input width and two fixed buttons. At 600 pixels wide all three fit on one line. At 320 the buttons move together to a second line. Press Tab, enter a long note, then press Shift+Tab to focus **Preview**. Resize the window and press Enter. **Edit** restores the complete draft.

```sh
node tsx/cli.mjs examples/wrap.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

- Add `flex-wrap` to a Row to break before the next child's minimum width and gap would exceed the available space. In the software window, each line shares its remaining width and applies `items-*` and `justify-*` independently. `gap-*` sets both gaps. The default is `flex-nowrap`.
- Use `truncate` on Text for one line or `line-clamp-1` through `line-clamp-6` for a bounded paragraph. The last visible line ends in an ellipsis when necessary. Both literal and bound labels retain their full values.
- By default the software window reserves the requested line count even for short labels, keeping nearby controls in place as you type. The Rust desktop uses the actual Pango line height up to the same limit. Inputs remain single-line.

These utilities use the existing style records. Rebuild the compiler and runtime together before using them. Older readers reject the new properties.

#### Flexible widths and automatic text height

Try the [travel journal](examples/flex.tsx) after building the [interactive software window](#interactive-software-window). Paste a paragraph, narrow the window, then undo and redo the edit. The excerpt grows up to four lines. **Preview** shows the entire entry.

```sh
node tsx/cli.mjs examples/flex.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

| Utility | Behavior |
| --- | --- |
| `flex-1` | Start with zero content width, keep padding and share the remaining width. |
| `grow` | Start with the declared width and share extra space. Without a width the child starts with zero content width. |
| `shrink-0` | Keep a declared width when the row runs short of space. Use it for a fixed button or badge. |
| `h-auto` | Measure a Text label at its actual width. Combine with `line-clamp-4` to show one to four lines. |

The first three utilities opt a Row into flexible sizing when applied to its direct children. Other declared widths in that row can shrink in proportion to their starting widths. Unspecified widths share the available space. Minimum and maximum widths still apply. With `flex-wrap`, line breaks use the starting widths before shrinking. Rows without these utilities keep the existing fixed widths. Choose either `grow` or `flex-1` for each child.

The software window batches height requests for new or changed labels and uses the same font engine for measurement and drawing. Focus and theme changes reuse the previous heights. The live host handles this exchange automatically. A standalone one-way drawing stream cannot resolve `h-auto`. Text input stays single-line, and only the displayed labels wrap.

#### Responsive grids

Open the [sprint overview](examples/grid.tsx), type a note, and press Tab to focus **Clear note**. Resize the window across 640 and 768 logical pixels. The cards move into two and then three columns. The note and focus stay in place as the controls move.

```sh
node tsx/cli.mjs examples/grid.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

Use `grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3` on a Row or Column. Both the Rust desktop and the software window apply the base rules first, then `sm:` at 640 and `md:` at 768, regardless of class order. Nested layouts use the logical window width too.

- `grid` defaults to one column. `grid-cols-1` through `grid-cols-12` also enable a grid on their own. Each row uses equal-width tracks and a shared gap.
- Use `col-span-2` to cover two tracks and the gap between them. Numeric spans from 1 to 12 are capped at the active column count. `col-span-full` takes a whole row. Children that do not fit start a new row in source order.
- The two prefixes also support numeric widths and width bounds, container padding, gaps, alignment, justification, and Row wrapping. Keep `w-fit` unprefixed. Other breakpoints, responsive colors, and stacked variants are unsupported.

Rebuild the compiler and runtime together. The new layout properties use existing style records. Older readers reject them.

#### Responsive app shell

Run the [team workspace](examples/shell.tsx) in the [interactive software window](#interactive-software-window). Type an update, widen the window to 768 logical pixels, and choose **Preview** in the sidebar. Narrow the window and choose **Draft** in the toolbar to resume editing.

```sh
node tsx/cli.mjs examples/shell.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair
```

| Element | Classes | Result |
| --- | --- | --- |
| Toolbar | `md:hidden` | Two buttons share a row below 768. |
| Sidebar | `hidden md:flex` | A Column stacks the same actions in the first grid track at 768 and above. |
| Main card | `md:col-span-2` | A single editor fills the narrow view and spans two of three tracks in the wide view. |
| Badge | `hidden sm:block` | The label appears at 640 without reserving space in the narrow header. |

`hidden` removes a subtree from layout, text measurement, painting, pointer hits, and Tab order. To show it again, set an explicit display utility at a breakpoint. Use `flex` for the natural direction of a Row or Column, `grid` for a grid, and `block` to restore the native layout of a control. A child cannot override a hidden ancestor.

Committed text and undo history survive a visibility change. A focused field that stays visible keeps focus. Hiding it ends composition and releases focus. Tab then starts at the first visible control, and Shift+Tab starts at the last. On the Rust desktop, Enter considers only visible submit actions. The software window also skips disabled submit actions.

#### Styled task inbox

The [project inbox](examples/inbox.tsx) combines a responsive toolbar and sidebar, search, a task form, and a virtual list in the [interactive software window](#interactive-software-window).

```sh
node tsx/cli.mjs examples/inbox.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair --demo-rows=10000
```

Search for `10000`, remove the matching task, then type `Review 10000` in **New task** and press Enter. At the 10,000-task limit, a failed submission keeps your draft. **Reset** clears the search. **Summary** counts all tasks, including those outside the filter. Press F6 to switch themes. Omit `--demo-rows=10000` to start empty. Closing the window discards edits.

The list uses `gap-3` for 12 logical pixels between rows. The `item` theme rule sets the row background, padding, and corner radius. Below 480 logical pixels of inner width, actions move below the checkbox. Resize while scrolling to see the list keep its place as the sidebar appears and the actions wrap.

#### Keep the task form in view

Use `--scroll-area=queue` on the software window to scroll the list independently. The name matches `<List key="queue">` in the [project inbox](examples/inbox.tsx). The same bundle scrolls the entire page when you omit the option.

```sh
node tsx/cli.mjs examples/inbox.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software \
    --theme-pair --demo-rows=10000 --scroll-area=queue
```

Press End before focusing a field. The last task appears while navigation, search, the draft, and counts stay in view. Roll the wheel over the list to move it. Rolling over the sidebar or form leaves the list in place. Home, End, Page Up, and Page Down use the list viewport when a text field is not handling the key. Tab and Shift+Tab reveal the focused task.

Use this option for an existing single-list app. For new TSX apps, declare each scroll area in the component tree.

#### Independent lists with ScrollArea

[Task explorer](examples/streams.tsx) shows the same tasks in two panes. Try scrolling the left pane, then move the pointer over the right pane and scroll there. Click **Summary**, resize the window, and choose **Back to lists**. Each pane restores its own position. Filtering on the right leaves the left pane in place. Checking a task updates both views.

```sh
node tsx/cli.mjs examples/streams.tsx bazel-bin/compiler/rtnc --theme-pair |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --theme-pair --demo-rows=10000
```

Import `ScrollArea` from `@rattlenative/core`. Wrap a single task `List` and put the key on either element. Keep the key stable to restore the same viewport when returning to a screen. The compiler supplies a key if you omit it.

```tsx
<ScrollArea key="results" className="flex-1">
  <List items={tasks} filter={query} className="gap-2">
    {task => <Checkbox>{task.text}</Checkbox>}
  </List>
</ScrollArea>
```

- Use `flex-1` or omit the class to fill the rest of a column. Use a fixed height such as `h-32` for an earlier pane in a vertical stack. Leave room for a complete row at the narrowest window size.
- The wheel targets the pane under the pointer. Page Up, Page Down, Home, and End target a focused list, then the last active pane, then the first visible pane. Text fields keep their editing shortcuts.
- Use a scroll area for every visible list on the screen. Each reserves an 8-pixel scrollbar gutter. Positions live in memory until the window closes.

Independent scrolling runs in the optional Rattle software window. The default Rust desktop keeps its existing page scrolling. Omit `--demo-rows=10000` to start empty and add your own tasks.

#### Paged books with ScrollArea

[Library explorer](examples/book-grid.tsx) wraps one SQLite `DataTable` in a `ScrollArea`. Its optional Linux software window shows eight rows from a synthetic catalog of 100,000 books. The header and search box stay in place while you scroll. Use `visibleRows` to set the page size. Put the stable key on the wrapper or the table.

After building the [interactive software window](#interactive-software-window), install SQLite with FTS5 and run the following commands from the repository root. Use the directory printed after `Evidence` for `run`.

```sh
npm ci --ignore-scripts
cargo build --locked --lib --no-default-features --features sqlite,software-drawing
./tests/conformance/paged.sh --software
run=out/paged.XXXXXX
target/debug/examples/rattle-window "$run/book-demo" < "$run/book-grid.rshb"
```

Press End to visit the last page, then search for `Book 000001`. Click its title, type a new name and press Enter. The row leaves the filtered view. Click **Undo** to bring it back. Esc cancels a draft. Each launch edits a fresh copy under `run`. See the [test procedure and limits](format/README.md#software-book-table).

#### Keyboard navigation in a paged table

The same build also creates [Study log](examples/session-grid.tsx). Launch it from the repository root with the same `run` directory.

```sh
target/debug/examples/rattle-window "$run/session-demo" < "$run/session-grid.rshb"
```

Press Down to focus the first subject. Move right to **Minutes**, press Enter, type `45`, then press Enter again. Press Ctrl+Z to undo or Ctrl+Y to redo. Move right once more to visit the read-only **Session ID**. Tab switches between the table and search when no cell is being edited. Search for `Day 07` to find a session by a field omitted from the displayed columns.

Both examples use the same Rattle executable. The `columns` array controls order, labels, widths, editability and validation. The [schema and test notes](format/README.md#software-book-table) describe which RSH24 layouts the experiment accepts.

#### Sorting and pasting a range

In **Study log**, click **Session ID** to sort the full result set. Click again for descending order and a third time to restore source order. Drag the divider between **Subject** and **Minutes** to resize those columns. On wide tables, dragging a divider sets widths for the visible positions. Changing the number of positions resets those widths.

Click **−** on a header or press Ctrl+H in a focused cell to hide the column. Narrow headers only support the shortcut. **Show all** or Ctrl+Shift+H restores the hidden columns and resets the widths. At least one column stays visible. Hiding a column also removes its sort key and filter.

To copy seven rows from a six-row viewport, focus the first subject and press Shift+Right, Shift+Page Down, then Ctrl+C. The clipboard contains two tab-separated fields per row in display order. Shift+Page Up, Shift+Home and Shift+End also extend the selection. Ctrl+A selects all matching rows and displayed columns.

Copy includes read-only values and omits hidden columns. A selection larger than 1,024 rows or 1 MiB leaves the clipboard unchanged. To paste a copy back into the same range, select only editable columns before copying.

Drag from the first subject to the second row's minutes, or focus the first subject and press Shift+Right and Shift+Down. Copy these two tab-separated rows and press Ctrl+V with the range selected.

```text
Map reading	52
Circuit lab	47
```

Ctrl+Z restores all four cells together. Ctrl+Y reapplies them. Try replacing `47` with `0` and pasting again. The status bar identifies the invalid row and column. No cells change.

An explicit selection can span up to 32 rows for pasting. Supply one value per visible editable column in the selection on every line. From a single focused cell, a paste must fit the current page. In a text field, clipboard shortcuts apply to the text.

#### Reordering and pinning columns

The same test build includes **Project tracker**, a nine-column table with synthetic data. Use the directory from [Paged books with ScrollArea](#paged-books-with-scrollarea).

```sh
target/debug/examples/rattle-window "$run/portfolio-demo" < "$run/portfolio-grid.rshb"
```

Press Down to focus **Project**, then Ctrl+P or **Pin**. Drag the bottom scrollbar to the right. The project names stay on the left while **Region**, **Team**, **Days** and **ID** come into view. Shift+wheel and horizontal wheel events also scroll one or more whole columns. The arrow keys reveal the focused cell automatically.

- Drag a header onto another header to move it. A click sorts rows. Ctrl+Left and Ctrl+Right move the focused column one position.
- Pin up to three columns. The green headers mark the pinned group. Reorder columns within either group. To switch groups, press Ctrl+P or click **Pin** or **Unpin**. Hiding a pinned column unpins it.
- Hold Shift and press Right to extend a selection past the edge. Ctrl+C includes selected fields that scrolled out of view. Explicitly hidden columns stay out of the clipboard.
- Finish or cancel a cell edit before scrolling sideways or moving columns.

#### Saving a layout and combining filters

The three demo launchers save column order, hidden fields, pins and divider positions in a separate `*.rtn-layout` file beside the launcher. Reopen the same demo to restore that layout. Dragged widths apply when the same number of columns fits. Press Ctrl+Shift+R outside a text field to restore the original layout. Each launch still edits a fresh copy. Sort keys, search terms and column filters are session only.

The demos run searches, sorts and column filters in the background. While **Loading…** appears, the rows and count still show the last completed query. Keep typing or change the sort to replace a pending request. Press Esc to cancel it. If a filter draft or input method is active, Esc dismisses that first. Wait for a new search or sort to finish before navigating the results.

Global search waits for a 120 ms pause in typing. Press Enter to skip the remaining wait. During IME composition, confirm the text first.

Try Page Down several times in **Library explorer**, then press End and Home. The table prefetches rows in the direction of travel. If a page is still loading, keep scrolling or using the arrow and paging keys to change the destination. Esc cancels the jump. Wait for the new rows before editing, pasting or using table undo and redo.

The software table uses keyset pagination where adjacent blocks overlap. For a filtered jump to the end, it can reuse the last matching ID found during counting. To compare page latency, prefetch readiness and cancellation on the synthetic Book fixture, follow [Measuring table paging](format/README.md#measuring-table-paging).

For sorted, filtered pages, the worker can limit the sort using the largest gap between matches observed during counting. The [SQLite page profiler](format/README.md#profiling-sorted-sqlite-pages) measures first-row latency and the work needed to fill each page.

The read-only table worker validates each snapshot once before it passes numeric filters to SQLite. Rattle still handles literal Unicode text matches. The [numeric filter benchmark](format/README.md#measuring-numeric-filters) measures the first filter and subsequent threshold changes separately.

In source order, the worker can reuse matches found while counting to fill the first page. The [first-page benchmark](format/README.md#measuring-the-first-search-page) measures how often SQLite runs the full-text query for different match distributions.

For one- and two-character searches in source order, the worker checks every row but builds display records only for the first block of matches. The [short-search benchmark](format/README.md#measuring-short-searches) compares latency and private memory with the optional text cache switched off and on. The cache is off by default.

The [policy comparison](format/README.md#comparing-cache-policies) tests building on the first or second search and using `auto` to decide based on row count, lowercase text size and the cache budget.

The [short-search stress test](format/README.md#stress-testing-short-searches) checks long text, hidden columns, repeated edits and fallback at the cache limit.

With `RTN_TABLE_TEXT_CACHE=incremental`, the [experimental cache](format/README.md#incremental-updates-after-a-save) can refresh a single row after a save, undo or redo.

The [batch benchmark](format/README.md#chunked-updates-after-a-paste) compares `RTN_TABLE_TEXT_CACHE=chunked` with the other update strategies on 100,000 rows, including 32-row pastes, undo and redo. In `chunked` mode, the cache stores row IDs and offsets in one array. Each block of up to 256 rows keeps its own text buffer.

The [cache comparison](format/README.md#comparing-batch-cache-policies) checks long text, mixed fields and the 8 MiB boundary. Some tables fit only one of the two cache layouts.

Set `RTN_TABLE_TEXT_CACHE=adaptive` to try the experimental policy. It prefers blocks, falls back to a flat buffer if only that fits, and scans without caching when both exceed the budget. The default is unchanged. During a block build, the worker reuses one temporary buffer of up to 128 KiB and releases it at the end of the scan.

The [row length experiment](format/README.md#row-length-distributions) compares flat and block storage when the same average length hides different distributions.

The [search and edit experiment](format/README.md#search-and-edit-histories) measures what it costs to switch from flat storage to blocks on the first batch edit. Only the test build makes this switch.

With `adaptive`, the worker [combines changes across commits](format/README.md#combining-committed-row-ids) for up to 32 distinct rows, including undo and redo. A rollback preserves pending changes. A 33rd row forces a reload.

The [cache soak test](format/README.md#long-running-cache-sessions) tracks memory across repeated edits, undo, redo and reader replacement in one long-lived table session. Use `--baseline` to compare two `adaptive` builds in both orders and check that each search makes the same cache decision and reserves the same number of bytes.

The [reader memory check](format/README.md#measuring-sqlite-reader-memory) verifies that the previous SQLite reader closes before its replacement opens.

On Linux, the software window wakes when the table worker publishes a result. The [input latency test](format/README.md#measuring-input-to-presentation) compares notifications with 16 ms polling, from SDL keyboard or wheel input to presentation on a private Wayland output.

The [window cache comparison](format/README.md#comparing-cache-policies-in-a-window) measures presentation latency and private memory with the default settings and `adaptive`. It covers first and repeated searches, rapid typing, and searches after a 32-row paste, undo and redo.

The [search frequency test](format/README.md#comparing-search-frequency) compares the default, `second` and `adaptive` in fresh windows with one, two or three short searches, plus a separate FTS5-only workload.

The [multi-window test](format/README.md#measuring-memory-across-open-windows) compares memory and search latency with 1, 4, 8 and 16 open windows. In groups of two or more, it closes half the windows, repeats a search in the remaining windows and checks that all processes exit.

The [8 MiB cache limit test](format/README.md#testing-the-8-mib-cache-limit) uses multilingual text to check block and flat storage, fallback to scanning and memory after windows close. One extra byte after lowercasing pushes the block allocation over the limit.

The [allocator test](format/README.md#measuring-retained-allocator-pages) checks whether a failed cache build frees every block. It measures live Rattle allocations, SQLite memory use and private pages that each allocator can release.

The [release experiment](format/README.md#timing-a-single-release-on-cache-overflow) measures latency and memory use for the first and subsequent searches when the worker returns unused memory once after a cache overflow.

The [build comparison](format/README.md#comparing-builds-and-deferred-flat-cache-recovery) isolates the cost of releasing memory and checks that a failed block build can recover on the next search with a flat cache.

The [worker experiment](format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build) tests releasing unused memory once when a failed cache build leaves the reader scanning for the rest of the snapshot. It keeps memory available for a flat retry.

The [concurrent window test](format/README.md#concurrent-window-searches-under-memory-pressure) starts searches together in four or eight windows and measures memory use and time to presentation under normal conditions and memory pressure.

The [memory pressure sweep](format/README.md#repeated-searches-at-different-memory-limits) reuses the same eight-window setup for nine searches per window. It compares three memory allowances with a run that has no soft limit.

The [fixed-allowance test](format/README.md#scaling-searches-at-a-fixed-memory-allowance) compares two, four and eight windows across two data sizes. It checks whether the reader skips a cache build or starts one and reaches the limit.

The [first-search diagnostic](format/README.md#diagnosing-the-first-search) repeats the same binary to measure timing variation, then times SQLite reads, cache construction and memory release in separate instrumented runs.

The [SQLite scan comparison](format/README.md#comparing-sqlite-scan-plans) checks result order, field validation and cancellation, then measures the cost of sorting after a table scan.

The [match-only sort experiment](format/README.md#sorting-only-matching-rows) compares three readers and checks how dense results and cache reuse affect the scan.

The [position bitmap experiment](format/README.md#dense-searches-with-a-position-bitmap) tests dense searches, first-page ordering and memory use at 100,000 rows.

The [three-sample experiment](format/README.md#selecting-a-scan-with-three-samples) checks when a first search can build the cache in one scan and how the reader handles a wrong estimate.

Try this in **Project tracker** with the original layout.

1. Click **Phase**, then Shift+click **Priority**. The arrows show direction and the numbers show precedence. Shift+click the same header to switch to descending order and again to remove it. A plain click starts a new single-column sort. Ctrl+Shift+S cycles the focused column within the current sort.
2. Ctrl+click **Lead**, enter `mina` and press Enter. Only Mina's projects remain. A gold line marks each filtered header. You can also focus a cell and press Ctrl+F.
3. Scroll right and Ctrl+click **Days**. Enter `>=14` to keep Ember and Indigo. Numeric filters accept integers and `=`, `!=`, `<`, `<=`, `>` or `>=`. Text filters match a literal substring without regard to case. Each row must satisfy every column filter and the global search.
4. Submit an empty value to remove one filter. Esc cancels the draft. **Clear** or Ctrl+Shift+F clears all column filters while keeping the global search.

#### Text input and live search

After building the interactive example and running `npm ci`, try the two fields in [Mirror](examples/mirror.rsh) or search the [TSX checklist](tests/conformance/tasks.tsx). Close the first window to start the second.

```sh
bazel-bin/compiler/rtnc < examples/mirror.rsh |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software
node tsx/cli.mjs tests/conformance/tasks.tsx bazel-bin/compiler/rtnc |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --demo-rows=10000
```

In Mirror, start composing text in the first field. Only that field shows the underlined composition. Confirm it to update both fields and the result. In **Search tasks**, type `10000` to isolate the last row. **Clear search** restores the list. Omit `--demo-rows` to start empty and try **Add task**.

Click to place the caret or drag to select. Shift extends a selection with a click, Left, Right, Home or End. Use Backspace or Delete to remove text and Ctrl+A/C/X/V to select all, copy, cut or paste. A field accepts up to 512 UTF-8 bytes on one line. Pasting control characters or exceeding the limit leaves the value unchanged. Tab switches fields and discards uncommitted composition.

With an empty checklist, focus **New task** and press Enter. The message above the field explains why the draft was rejected. Type a task, then press Enter or keypad Enter to add it and keep typing in the same field. Enter works only when exactly one visible, enabled `push` button reads that field. It leaves search fields and active IME composition alone. Blank drafts and full lists preserve the draft and its selection.

Use Ctrl+Z to undo a text edit and Ctrl+Y or Ctrl+Shift+Z to redo it. Mirror's two fields share one history. The draft and search fields have separate histories. Each binding keeps up to 100 edits in memory, including the selection. A new edit drops the redo branch. Rejected edits and unconfirmed composition leave it intact. A successful submission or an explicit Clear action resets that binding's history. These shortcuts affect field text only. Submitted tasks stay in the list.

The [Rattle editor](runtime/rattle/src/input.rt) owns the selection and composition. The [SDL adapter](runtime/rattle/platform/editing.rs) maps shaped glyph positions and grapheme boundaries to UTF-8 offsets. The private Wayland test drives composition, cancellation and commit with a [test input method](tests/conformance/ime.c). Candidate selection in a specific desktop IME remains untested.

#### Virtual list demo

After building the interactive example above and running `npm ci`, open the [TSX checklist](examples/virtual-list.tsx) with 10,000 synthetic tasks.

```sh
node tsx/cli.mjs examples/virtual-list.tsx bazel-bin/compiler/rtnc |
  target/debug/examples/rattle-window bazel-bin/runtime/rattle/software --demo-rows=10000
```

The optional `--demo-rows=N` argument seeds one list with 1 to 10,000 rows in memory. Closing the example discards edits. This path supports plain RSH5 and styled RSH6 row templates with single-line inputs. It keeps the full data set in memory and lays out only visible cells, including partially visible rows. The scroll indicator shows the current position. Scrolling redraws the content below the title. Toggling a task updates its checkbox and any visible count label.

Press Shift+Tab to focus the last row's Remove button. Scroll back with Page Up. Focus stays on that task even when it leaves the viewport. Tab or Shift+Tab reveals the next focus target. Enter or Space acts on the focused task by ID. Escape clears focus. Removing a task clears its focus so a second activation cannot delete the next row.

#### Responsive rows and control states

Resize the software window to 320 × 420. When a list has less than 480 logical pixels of content width, its action buttons move below each task. In this example, **Remove** gets 86 pixels at the minimum width. The taller rows leave fewer tasks visible. Scroll halfway through the list and widen the window. The layout keeps the first visible task in view, or reveals the keyboard focus when navigating by keyboard.

- Hover over a button or task checkbox, then hold the left mouse button to see the pressed state. Dragging away cancels the pressed appearance. Releasing over another control activates neither. Leaving the window, resizing, scrolling or using the keyboard cancels the press.
- The first filtered task cannot move up and the last cannot move down. These dimmed buttons remain in the Tab order so the keyboard focus can follow a task to either end. Activating one leaves the list unchanged.
- A rejected field shows a red outline and a message above the form. Correct the value to restore the focus outline.

The `--software` suite checks 65 frames against an independent scan of 10,000 rows and compares partial and full repaints. The `--software-window` suite also compares private Wayland captures after scrolling, reordering, deletion and resizing.

### Display lists and backends

Each window retains a `DisplayList<TextRun>` with a background, ordered node layers, and an overlay for scrollbars and diagnostics. Commands cover clearing, fills, strokes, polylines, text, and clipping. Geometry uses logical coordinates. Damage uses physical pixels.

- Call `display.replay(backend, damage)` to update an existing target. Replay each intersecting layer once in order, restrict writes to the union of damaged rectangles, and preserve every other pixel. Empty damage skips the backend.
- For a new target of the same pixel size, or a target that lost its contents, replay with `[display.viewport.full()]`. This requires no layout pass or UI execution.
- The type parameter `T` represents a text resource. Pango shapes text and `TextRun` captures its wrapping width so an earlier frame survives resizing. This cache lives in the process. Bundles contain no display lists. The test backend `Probe` checks command order, clipping, and partial replay.

### Experimental GPU backend

```sh
RTN_RENDERER=vello ./rattle-native run examples/tailwind.tsx
RTN_RENDERER=vello ./rattle-native dev examples/tailwind.tsx
RTN_RENDERER=cairo ./rattle-native run examples/board.rsh
./rattle-native bench-render
./rattle-native bench-render examples/board.rsh toggle
cargo test --locked --features gpu --lib -- --include-ignored
```

The launcher enables the Cargo `gpu` feature when you select Vello. With Cargo, build with `--features gpu` and set `RTN_RENDERER=vello` at runtime. The current GPU backend requires a hardware Vulkan driver and a compatible window surface. It reports an error if no suitable device is available. Offscreen benchmarks and GPU tests can run without a window server.

Both backends use Pango. Vello extracts outlines with Cairo and rasterizes them on the GPU. Glyph edges and translucent shadows can differ. Color or bitmap glyphs may be missing. For partial updates, Vello renders the bounding box of the damage into a scratch texture and copies only the damaged rectangles to the retained frame. Presentation uses the full texture and requires no CPU readback.

The [release benchmark](src/desktop/measure.rs) starts a separate process per backend and scale. The default action is `violet.add`. A custom button must change the screen on each of 70 consecutive clicks. First-frame time includes backend initialization, layout, and drawing. It excludes compilation, file loading, and window creation. After 10 warmups, the benchmark times partial and full replay for 60 updates. GPU timings wait for queue completion. Replay excludes state changes, layout, presentation, and readback. Peak RSS uses Linux `VmHWM` and does not measure total GPU memory.

A separate pass compares four frames each at 560 × 610, 700 × 763, and 1120 × 1220. It reports mean absolute RGB error and the percentage of pixels where any channel differs by more than 8 levels between Cairo and Vello. Undamaged GPU bytes must stay identical. Repeated full replays can differ by one level at glyph edges, so the partial vs. full GPU check fails above one level per channel.

The following Tailwind scoreboard baseline predates the outline cache. The host was a Ryzen AI Max+ 395 with Radeon 8060S graphics (RADV) on Linux x86-64. Each column shows the median of five runs with alternating backend order. The [individual measurements](bench/render-samples.csv) also cover the board example.

| Backend and scale | First frame (ms) | Partial p50 / p95 (ms) | Full p50 / p95 (ms) | Peak RSS (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Cairo 1× | 19.91 | 0.138 / 0.155 | 0.861 / 0.940 | 20.2 |
| Vello 1× | 118.62 | 1.130 / 2.445 | 1.337 / 2.468 | 60.5 |
| Cairo 2× | 22.11 | 0.477 / 0.554 | 3.023 / 3.864 | 24.2 |
| Vello 2× | 125.28 | 1.615 / 2.477 | 2.068 / 3.091 | 60.6 |

Cairo had lower first-frame latency, partial replay time, and RSS on both small examples. Vello was faster for full replay at 2×. See [scrolling benchmarks](#scrolling-benchmarks) for larger lists.

### Incremental layout and repainting

```sh
RTN_RENDER_STATS=1 ./rattle-native run examples/tailwind.tsx
RTN_RENDER_STATS=1 ./rattle-native run examples/board.rsh
```

Move the pointer from empty space onto the left team's button and click it. The following measurements used a 560 × 610 Wayland window. Fonts and window dimensions affect the results.

| Action | New layout nodes | Text nodes measured | Nodes recorded | Nodes replayed / total | Commands | Damage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hover over the button | 0 | 0 | 1 | 4 / 14 | 21 | 2.7% |
| Add a point | 0 | 2 | 2 | 5 / 14 | 24 | 10.6% |
| Click **Finish** on the board | 2 | 3 | 7 | 10 / 14 | 35 | 20.1% |

- `reconciled` indicates a comparison of widget descriptions. After applying a checked transition, Rattle Native reuses Taffy nodes by key. List rows use the list key and item ID. Removed layout nodes are released. A single label update can use `Runtime::changed_labels_since`. Skipped revisions require a fresh comparison.
- `layout` indicates a Taffy pass. `shaped` counts new text layouts. `measured` counts distinct text nodes measured per pass. Color and focus changes can reuse layout. A change in pixel scale rebuilds text metrics.
- `recorded` counts visible nodes whose commands changed. `painted` counts intersecting nodes, including containers. `commands` includes the background and overlay. A score update records the score and total, then replays other intersecting layers from the cache.
- `rects` and `damage` report merged rectangle count and area as a percentage of the window. They measure neither elapsed time nor compositor traffic.

Each update scans mounted layout positions and hit regions. Moving a widget damages both positions. First display, resizing, scrolling, canvas color changes, diagnostic changes, and more than 32 disjoint rectangles trigger a full repaint. Exposing a window can reuse its retained pixels. [Desktop tests](src/desktop/tests.rs) compare partial and cold frames for moves, lists, text input, and pixel scales.

## TSX and Tailwind

TSX compiles to the native DSL at build time. The guides cover type checking, Tailwind, native components, and SQLite. An [extended TSX reference in Traditional Chinese](docs/tsx.md) includes additional examples and measurements.

[English (US)](docs/en-us/tsx.md) · [Español](docs/es/tsx.md) · [日本語](docs/ja/tsx.md) · [한국어](docs/ko/tsx.md) · [简体中文](docs/zh-cn/tsx.md) · [繁體中文](docs/zh-tw/tsx.md)

```sh
npm ci
./rattle-native dev examples/tailwind.tsx
./rattle-native run examples/tailwind.tsx
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native inspect examples/tailwind.tsx @violet.add @mint.add
```

### Styled controls with @rattlenative/ui

Run the [release review example](examples/ui.tsx). Tab to **Review the release notes** and press Space. The badge and progress bar update together. Click **Record review** to increment the local review counter. This demo keeps its state in memory.

```sh
./rattle-native dev examples/ui.tsx
./rattle-native inspect examples/ui.tsx @notes @approve @name=Beta @reset
```

![Release details and preflight checks with one of two steps complete](docs/ui.png)

Import the primitives from `@rattlenative/core` and the styled controls from `@rattlenative/ui`. This project maps the latter to [tsx/ui.tsx](tsx/ui.tsx) through [tsconfig.json](tsconfig.json). Both TypeScript frontends read the style declarations and emit native nodes. The resulting bundle runs without a JavaScript runtime or a web view.

```tsx
import { App, signal } from "@rattlenative/core";
import { Badge, Button, Card, CardTitle, Checkbox, Progress } from "@rattlenative/ui";

const reviewed = signal(0);

export default (
  <App title="Review">
    <Card>
      <CardTitle>Release notes</CardTitle>
      <Badge variant="secondary">{reviewed.value} of 1</Badge>
      <Progress value={reviewed.value} max={1} />
      <Checkbox key="review" bind={reviewed}>Reviewed</Checkbox>
      <Button key="reset" variant="outline" size="sm" onClick={() => reviewed.set(0)}>Reset</Button>
    </Card>
  </App>
);
```

| Export | Native behavior |
| --- | --- |
| `Card`, `CardTitle`, `CardDescription` | A column and two text styles. Children use the usual native layout and signal bindings. |
| `Badge` | A text label with a `default`, `secondary`, `outline`, or `destructive` variant. |
| `Button` | The same variants plus `sm`, `default`, and `lg` sizes. Use the existing `onClick` actions. |
| `Input` | Bind a `StringSignal` and optionally supply a placeholder. |
| `Checkbox` | Bind a writable `NumberSignal` and supply a static label. Zero is unchecked. Clicking or pressing Space or Enter toggles between 0 and 1. |
| `Progress` | Bind a numeric value and optional maximum. See [native progress and charts](#native-progress-and-charts). |

Edit the semantic colors in [theme.css](tsx/theme.css) or adjust the component declarations in [ui.tsx](tsx/ui.tsx). The compiler merges properties in order from `base` through `variant`, `size`, and the instance's `className`. Later layers override earlier ones. Conflicting utilities within a single layer are errors. Choices and classes must be string literals. You can also export your own styles from a relative TSX module.

```tsx
import { styled } from "@rattlenative/core";

export const Status = styled("Text", {
  base: "text-xs font-semibold rounded-lg p-1",
  variant: { default: "bg-muted text-foreground", ready: "bg-primary text-primary-foreground" },
});
```

Use `<Status variant="ready">Ready</Status>` after importing it. The supported primitives are `Text`, `Row`, `Column`, `Button`, `Input`, `Checkbox`, `Progress`, `Dialog`, the [dialog parts](#compound-dialogs), `Popover`, `Select`, `DropdownMenu`, `Combobox`, `Command`, and `Tooltip`. The compiler derives the allowed choices from the declaration. Each choice group needs a `default`. The dev server tracks edits to these modules. List templates still use the unstyled controls from `@rattlenative/core` and the list item's completion state.

The standalone checkbox adds the RSH16 record `N X SIGNAL LABEL`, written as `checkbox SIGNAL LABEL` in the DSL. The loader verifies that the signal is writable. The runtime submits a toggle through the same transaction path as a signal write. A failed calculation preserves the previous value across all bindings. The remaining styles compile to existing bundle records. Native screen reader integration is still pending.

### Native overlays

Run [Build queue](examples/overlays.tsx) and open **Beta**. Move down to **Stable**. The check mark stays on Beta until you press Enter. Open **Clear queue** and press Escape to leave the counter unchanged. The example only changes in-memory signals.

| Staged selection | Confirmation with initial focus on Cancel |
| --- | --- |
| ![Beta checked while Stable has focus](docs/overlay-select.png) | ![Clear queue dialog with Cancel focused](docs/overlay-dialog.png) |

```sh
./rattle-native dev examples/overlays.tsx
./rattle-native inspect examples/overlays.tsx @channel focus:2 accept @info dismiss @add @reset focus:1 accept
```

```tsx
import { App, signal } from "@rattlenative/core";
import { Dialog, Popover, Select, Tooltip } from "@rattlenative/ui";

const channel = signal(1);
const builds = signal(3);

export default (
  <App title="Build queue">
    <Select key="channel" bind={channel} options={["Nightly", "Beta", "Stable"]} />
    <Popover key="info" trigger="Guide" title="Channels" description="Beta is for testers." />
    <Tooltip key="add" trigger="Add" content="Queue one build" onClick={() => builds.add(1)} />
    <Dialog key="reset" trigger="Clear" title="Clear queue?" description="Remove all builds."
      cancel="Cancel" confirm="Clear" onConfirm={() => builds.set(0)} />
  </App>
);
```

| Control | Interaction |
| --- | --- |
| `Dialog` | Tab and Shift+Tab cycle between Cancel and Confirm. Only Confirm dispatches `onConfirm`. Both action labels are customizable. The styled trigger also accepts `variant="destructive"`. |
| `Select` | Bind a writable `NumberSignal` to a zero-based index. Use the arrow keys, Home, End, or the wheel to move focus. Enter, Space, or clicking an option commits it. An out-of-range value displays “Choose…” until a valid selection is made. |
| `Popover` | Open a short explanation anchored to its trigger. Close dismisses it. Tab and Shift+Tab leave a popover or select and move to the next or previous control. |
| `Tooltip` | Hover or focus the button to reveal a hint. Escape hides it. Activating the button runs `onClick`. |

Escape and outside clicks dismiss the active popup without activating the control behind it. The trigger keeps its place in the focus chain. One popup can be active over the page or a [compound dialog](#menus-inside-a-dialog). Successful hot reload closes all layers. A rejected reload preserves them. `inspect` accepts `focus:INDEX`, `accept`, and `dismiss` while a popup is open. Dialog indices 0 and 1 mean Cancel and Confirm.

The trigger takes button styles. Use `theme` with `popup` for the surface, `option` for the focused choice, and `tooltip` for hints. Each accepts `bg` and `color`. The popup surface also accepts `border`. Text and options are static literals. Keep them short because the surface may truncate long text. The [RSH17 format](compiler/src/overlay.rt) reserves `|` as a field separator and allows 1–32 choices. For editable content, use a [compound dialog](#compound-dialogs). Native screen reader semantics are still open work.

Rattle and the Rust loader share the record parser. Dialog and tooltip actions use the existing checked edges. [Overlay state](src/overlay_manager.rs) is separate from data revisions. The [desktop host](src/desktop/floating.rs) routes input to the active layer and [records it](src/desktop/popup_paint.rs) for Cairo and Vello. Tests cover interaction and repainting. The tree proof covers the underlying transitions.

### Compound selects and action menus

Run [Focus planner](examples/menus.tsx). Choose **45 minutes**, then open **Manage sessions** and choose **Add two sessions**. The plan goes from 2 sessions and 50 minutes to 4 sessions and 180 minutes. The example uses in-memory signals.

```sh
./rattle-native dev examples/menus.tsx
./rattle-native inspect examples/menus.tsx @duration focus:2 accept @actions focus:1 accept
```

| The check mark tracks the saved value | Only accepting the highlighted item runs its action |
| --- | --- |
| ![25 minutes selected and 45 minutes highlighted](docs/menus-select.png) | ![Add two sessions highlighted above a separator](docs/menus-actions.png) |

Import the parts from `@rattlenative/ui`. Each control takes one trigger followed by one content element. The trigger accepts a Tailwind `className`. Put the key on the outer control or its trigger.

```tsx
<Select key="duration" bind={minutes}>
  <SelectTrigger><SelectValue placeholder="Choose a duration" /></SelectTrigger>
  <SelectContent>
    <SelectItem value={15}>15 minutes</SelectItem>
    <SelectItem value={25}>25 minutes</SelectItem>
    <SelectItem value={45}>45 minutes</SelectItem>
  </SelectContent>
</Select>

<DropdownMenu key="actions">
  <DropdownMenuTrigger>Manage sessions</DropdownMenuTrigger>
  <DropdownMenuContent>
    <DropdownMenuItem onSelect={() => sessions.add(1)}>Add one session</DropdownMenuItem>
    <DropdownMenuSeparator />
    <DropdownMenuItem className="text-destructive" onSelect={() => sessions.set(0)}>
      Clear schedule
    </DropdownMenuItem>
  </DropdownMenuContent>
</DropdownMenu>
```

- **Select** writes the item's unique integer `value` to a writable `NumberSignal`. Reordering the items preserves the selection. An unmatched value displays the placeholder and stays unchanged until you accept a choice. The compact `options` form continues to store zero-based indices.
- **DropdownMenu** dispatches one checked action per item. Use `onSelect` or `onClick`. Place separators between actions. They do not receive focus. Menu items support text color via `className` or `theme.menuitem`.
- Use arrow keys, Home, End, or the wheel to move focus. Enter, Space, or a click accepts. Escape and outside clicks dismiss. Tab and Shift+Tab dismiss and move to the next or previous control. CLI `focus:N` always uses a zero-based row index.
- Both controls accept 1–32 static items. Select labels and placeholders cannot contain `|`. Each DSL line must fit in 512 bytes. The select occupies one screen node. A menu uses one trigger plus one node per action. Both controls work [inside a dialog](#menus-inside-a-dialog). Submenus are unsupported.

RSH19 adds `N O choices` for explicit values, `N Y` for a menu trigger, `N A` for a menu action, and `N F` for an action with a preceding separator. The [compiler and loader](compiler/src/modal.rt) check menu structure. [Popup dispatch](src/popup.rs) resolves the highlighted child in the current screen. Hidden menu actions are excluded from keyboard traversal and form submission.

### Compound dialogs

Open **Preferences** in the [workspace example](examples/dialog.tsx). Type a name, toggle the checkbox, and choose **Preview**. The badge counts previews in memory. The example sends no email and saves no settings to disk.

```sh
./rattle-native dev examples/dialog.tsx
./rattle-native inspect examples/dialog.tsx @settings @name=Studio @notify @preview
```

![Workspace preferences with focus in the name field](docs/dialog.png)

```tsx
import { App, signal } from "@rattlenative/core";
import { Dialog, DialogTrigger, DialogContent, DialogTitle,
  DialogDescription, Input, DialogClose } from "@rattlenative/ui";

const name = signal("Design studio");

export default (
  <App title="Workspace">
    <Dialog key="settings">
      <DialogTrigger>Preferences</DialogTrigger>
      <DialogContent>
        <DialogTitle>Workspace preferences</DialogTitle>
        <DialogDescription>Changes apply immediately.</DialogDescription>
        <Input key="name" bind={name} />
        <DialogClose key="done" variant="primary">Done</DialogClose>
      </DialogContent>
    </Dialog>
  </App>
);
```

Place one `DialogTrigger` before one `DialogContent`. Give the trigger a static label. Put its key on either the dialog or the trigger. Trigger styles override the dialog's button styles. The content is a native column that accepts rows, text, inputs, checkboxes, buttons, and component instances. It can also host `Select`, `DropdownMenu`, `Combobox`, and `Command`. Lists, nested dialogs, popovers, and tooltips are unsupported inside it.

- Focus moves to the first control. Tab and Shift+Tab wrap inside the dialog. Tall content scrolls independently. Closing restores focus to the trigger if it remains mounted.
- **Bindings are live.** Escape, an outside click, `dismiss` in the CLI, and a plain `DialogClose` preserve edits. Use a separate draft signal if you need to discard edits.
- A regular `Button` keeps the form open for in-place actions such as Clear. A `DialogClose` with `onClick` closes after successful dispatch. A failed dispatch leaves the form open. Asynchronous host commands close it when the runtime accepts the request, before the reply arrives. Screen navigation also closes it.

The TSX frontend emits `modal LABEL`, a single content column, and `end`. Rattle encodes the trigger as `N M` in RSH18 bundles. The DSL forms `close LABEL` and `commit ACTION LABEL` produce `N K` and `N W` records, respectively. The [shared validator](compiler/src/modal.rt) checks the expanded tree at compile time and again on load. Hidden content still counts toward the 64-node screen limit. `Runtime::dialog()` reports the active trigger slot and `dialog_owner(slot)` identifies the scope of a control. Opening and dismissing a dialog leave the data revision unchanged. The [desktop host](src/desktop/dialog.rs) handles focus and painting separately from the verified tree transitions.

### Menus inside a dialog

In [Focus planner](examples/layers.tsx), open **Edit schedule**, choose **45 minutes**, then choose **Sessions → Add two sessions**. The dialog stays open and shows 180 minutes. Choose **Done** to return to the page.

```sh
./rattle-native dev examples/layers.tsx
./rattle-native inspect examples/layers.tsx @plan @duration focus:2 accept @actions focus:1 accept @done
./rattle-native inspect examples/layers.tsx @plan @duration focus:2 dismiss dismiss
```

| Selecting a duration | Adding sessions |
| --- | --- |
| ![Duration options over the settings dialog](docs/layers-select.png) | ![Session actions over the same dialog](docs/layers-actions.png) |

- Put a compact or compound `Select` or a `DropdownMenu` anywhere in the dialog's rows and columns. The open menu receives input first. Moving focus leaves the current value unchanged.
- Escape or an outside click closes only the menu. The same click cannot activate a control underneath it. Press Escape again to close the dialog. Tab or Shift+Tab closes the menu and moves focus within the dialog.
- Accepting a choice or a signal action returns focus to the menu trigger. Navigation clears both layers. On a failed dispatch, the desktop closes the menu and displays the error in the dialog. A Rust host can keep the menu open for another attempt.

The [overlay manager](src/overlay_manager.rs) tracks the active dialog and its popup outside the data revision. `Runtime::dismiss_overlay()` and CLI `dismiss` remove one layer. `dismiss_dialog()` also closes any popup the dialog owns. The renderer reuses the covered dialog while menu focus changes. A resize or data update refreshes the dialog and its menu anchor.

RSH20 uses the existing node records. The [shared validator](compiler/src/modal.rt) checks the expanded hierarchy on every screen. A select or action menu inside a dialog requires at least RSH20. Earlier bundle versions keep their original nesting rules.

### Command palette and searchable combobox

In [Project desk](examples/search.tsx), open **Design system**, type `design`, press Down, and press Enter to select **Mobile design**. Then press **Ctrl+K**, type `two add`, and press Enter. The queue grows from three tasks to five.

```sh
./rattle-native dev examples/search.tsx
./rattle-native inspect examples/search.tsx @project search:design focus:1 accept @palette 'search:two add' accept
```

| Filter projects and keep the current selection | Search actions with Ctrl+K |
| --- | --- |
| ![Mobile design highlighted with Design system still checked](docs/search-combo.png) | ![Command palette with Add two tasks highlighted](docs/search-command.png) |

Import these parts from `@rattlenative/ui`. The example uses a writable numeric signal for each control.

```tsx
<Combobox key="project" bind={project}>
  <ComboboxTrigger placeholder="Choose a project" />
  <ComboboxContent>
    <ComboboxInput placeholder="Search projects…" />
    <ComboboxEmpty>No matching projects</ComboboxEmpty>
    <ComboboxItem value={20}>Design system</ComboboxItem>
    <ComboboxItem value={40}>Mobile design</ComboboxItem>
  </ComboboxContent>
</Combobox>

<Command key="palette">
  <CommandTrigger>Quick actions</CommandTrigger>
  <CommandContent>
    <CommandInput placeholder="Search actions…" />
    <CommandEmpty>No matching actions</CommandEmpty>
    <CommandItem onSelect={() => tasks.add(1)}>Add one task</CommandItem>
    <CommandItem onSelect={() => tasks.add(2)}>Add two tasks</CommandItem>
  </CommandContent>
</Command>
```

- The optional input and empty message come before the items. Search compares lowercase labels and terms. All whitespace-separated terms must match the same label, in any order. Results keep their original order. Only committed text changes the results.
- Up and Down move through results. Enter or a click accepts a match. Space inserts text. Left, Right, Home, and End move the caret. Escape or an outside click discards the query. Enter has no effect when the list is empty.
- A combobox writes the selected item's integer value. Tab leaves it. A command palette runs the selected item's checked action. Tab and Shift+Tab cycle through its results. Ctrl+K opens the first command palette on the active page or dialog and restores the previous focus when it closes, if that control is still present.
- `search:TEXT` replaces the query in `inspect`. `focus:N` indexes the filtered list from zero. Rust hosts can use `search_popup`, `popup_query`, and `popup_source_index` to track results. Searching leaves the data revision unchanged.

RSH21 adds `N O combo` and `N Q` records. Both controls accept 1–32 static items and work inside a compound dialog. The combobox options share a single 512-byte DSL line. Each command action uses a screen node. The query accepts up to 512 bytes of single-line UTF-8 text.

### Collection-backed comboboxes and commands

Run [Reading desk](examples/picker.tsx), click **Load sample library**, then search for `rcli` in **Choose a book**. Press Enter to select **Building a Rust CLI** (ID 105). Press **Ctrl+K**, type `rcli`, and press Enter again. The selected title now shows ★. SQLite keeps the favorites when you reopen the app. The selection signal starts at zero each session. Loading the sample again resets the eight books.

```sh
./rattle-native dev examples/picker.tsx --data-dir out/reading-desk
./rattle-native inspect examples/picker.tsx @load @book search:rcli accept @star search:rcli accept
```

| Choose a book by title | Run a command on a book |
| --- | --- |
| ![Combobox showing fuzzy results for rst](docs/picker-combo.png) | ![Command palette showing the same search in a different sort order](docs/picker-command.png) |

```tsx
<Combobox items={books} labelKey="title" detailKey="star" orderBy="title"
  bind={selected} placeholder="Choose a book" searchPlaceholder="Find a title…" />
<Command items={books} labelKey="title" detailKey="star" orderBy="star"
  trigger="Toggle favorite" empty="No matching books"
  onSelect={book => requestRow("favorite", book.id, status)} />
```

- Pass a typed `collection()` or a named `query()` directly to `items`. The same `filter`, `orderBy`, and `direction` props as `List` apply before popup search. For example, the [planner](examples/planner.tsx) query supports `items={queue} labelKey="projectName" detailKey="title"`.
- Popup search matches `labelKey`. Optional `detailKey` helps distinguish similar rows. Each lowercase term must occur in order within the label, with gaps allowed between characters. Terms can appear in any order. Contiguous matches rank first, followed by prefix and gap preferences. Ties keep query order.
- `Combobox` writes the positive source ID to a writable number signal. A filtered or missing selection shows the placeholder and leaves the signal intact. `Command` accepts one typed `requestRow` expression. The Rust handler receives the original record even when the label is a lookup column.
- Arrow keys, the wheel, and Page Up or Page Down move through results. A refresh follows the highlighted ID or dismisses the popup if that ID disappears. Rust hosts can call `popup_row_id(index)` with a zero-based result position. The CLI prints the focused ID.
- Each RSH22 `N O pick` record occupies one screen node. The desktop shapes and draws up to seven visible results. A nonempty search scans the current in-memory view and ranks matches. The collection limit defaults to 128 rows and supports `RTN_LIST_LIMIT=10000`. Search uses the same 512-byte text limit as static items.

### DataTable

Open the [library catalog](examples/table.tsx), click **Load sample**, and click **Pages**. The shortest book has 96 pages. Select a row and press End to reach the last book, ID 104. The table keeps its header in place while the rows scroll. SQLite restores the books on the next launch. The selection and sort settings start from the TSX declarations.

```sh
./rattle-native dev examples/table.tsx --data-dir out/library-catalog
./rattle-native inspect examples/table.tsx @load @catalog:sort:pages @catalog:select:104
```

![Library catalog sorted by page count with ID 103 selected](docs/table-sorted.png)

Import `DataTable` from `@rattlenative/core` or `@rattlenative/ui`. The `items` prop accepts a typed collection or named query. Columns can reference projected fields such as `projectName` in the [planner](examples/planner.tsx).

```tsx
<DataTable key="catalog" items={books} bind={selected} filter={filter}
  visibleRows={6} orderBy="title" columns={[
    { key: "title", header: "Title", weight: 5 },
    { key: "author", header: "Author", weight: 3 },
    { key: "pages", header: "Pages", weight: 2 },
  ]} />
```

- Declare 1–16 distinct columns inline. Each `weight` sets a relative width from 1 to 100 and defaults to 1. Numeric columns align right and sort numerically. Headers are static strings without `|`.
- Set `orderBy` to a displayed field and optionally set `direction` to `"asc"` or `"desc"`. Clicking a header cycles through ascending, descending, and source order. Ties retain source order. Tables over the same collection have independent sort and scroll state.
- Click a row to write its positive source ID to the `bind` number signal. A filter or deletion can hide the selection without changing that signal. The next visible match for the ID is highlighted automatically.
- Tab visits each header and one body row. Left and Right move between headers. Enter or Space activates the focused header or row. Up, Down, Home, End, Page Up, and Page Down move the selection. The wheel scrolls without selecting a row.
- `visibleRows` defaults to 8 and accepts 1–32. The desktop formats only that window of rows. By default, filtering and sorting operate on the whole in-memory query view. The collection limit defaults to 128 and can reach 10,000 with `RTN_LIST_LIMIT=10000`.
- Each in-memory table uses one RSH23 `N J` node and one DSL line of up to 512 bytes. Place it in the app tree outside dialogs and list templates. The `table` theme supports `accent` and `hover`. The `option` theme sets selection colors.

In `inspect`, use `@catalog:sort:pages`, `@catalog:scroll:2`, and `@catalog:select:104` to sort, scroll by a signed row count, and select a matching ID. Rust hosts can use `Runtime::table`, `sort_table`, `scroll_table`, and `select_table_row`.

### SQLite paging

Run the [library explorer](examples/paged.tsx) with Python 3 installed. Each invocation creates its own temporary database with 100,000 books and deletes it on exit. Press Tab to focus the table, then End to select the last book. The second command runs the same example without opening a window.

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

Add `paging="sqlite"` to a `DataTable` backed by `persist` or `model`. This emits a `pagedTable` instruction and an RSH24 `N G` node. SQLite handles lookup joins, literal substring filtering, stable sorting, and row counts. Each table loads at most `visibleRows` records, independent of `RTN_LIST_LIMIT`. Substring searches, counts, sorting without an index, and deep offsets can still scan many rows. Desktop filter inputs can search in the background.

- Use `persist` or `model`. Paged collections support paged tables and `count`. Use the default in-memory mode for lists, charts, or other aggregates. Reopen the viewer after an external write.
- For a shared sample store, run `./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load` in a fresh demo directory, then `./rattle-native run examples/paged.tsx --data-dir out/library-catalog`. Use `--data-dir` with `inspect` to read persisted data.
- Rust hosts can open the store with `Runtime::load_in`. `ListView::len()` gives the full match count. `resident_range()` gives the zero-based, half-open range available for row access. Use `Runtime::table_id_at` to resolve a result index outside that range. The first scroll above prints `page 99992..100000 of 100000 (8 resident)`.

#### Edit a cell

Columns are read-only by default. Set `editable: true` on individual source fields. IDs and lookup fields stay read-only. Text must fit on one line in 512 UTF-8 bytes. Numbers must be signed 64-bit integers.

In `./rattle-native demo-paging`, double-click a title or page count. You can also focus a row and press F2. Enter or a click outside the cell saves. Tab saves and advances to the next editable field in that row. Esc discards the current draft. If validation fails, correct the highlighted value or press Esc.

The following command edits book #1 in a temporary store and searches for its new title. The result should show one match with 543 pages.

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![The editor keeps an invalid page count for correction](docs/paged-edit.png)

Rust hosts can call `Runtime::edit_table_cell(slot, id, field, text)` for a loaded row. A save selects that ID and refreshes the affected sort order, filters, and counts. The row, its FTS5 postings, and the new windows must all succeed before the runtime publishes the change. Saving is synchronous by default. If an index repair is running, try saving again after it finishes. An explicit `@catalog:edit:ID:FIELD=VALUE` in `inspect` writes to the specified store.

#### Paste and undo a batch

The library example uses `required: true` to reject blank titles and `maxLength: 120` to limit titles to 120 Unicode code points. The 512-byte limit still applies. For page counts, `min: 1` and `max: 5000` include both endpoints.

Focus a row and press Ctrl+V to paste tab-separated values. Each line fills editable columns from left to right, skipping ID and Author. All lines must have the same number of fields and fit in the loaded rows. A validation or database error cancels the whole batch.

Outside text editors, Ctrl+Z undoes a saved batch and Ctrl+Y or Ctrl+Shift+Z redoes it. The runtime keeps the last 32 saves until reload or exit. A new change clears redo history. This Bash example pastes three rows, undoes the batch, and reapplies it.

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![An invalid page count in row 2 leaves the previously saved rows unchanged](docs/paged-batch.png)

Rust hosts can pass `(id, field, text)` tuples to `Runtime::edit_table_cells(slot, &edits)` or paste a rectangle with `Runtime::paste_table_cells(slot, id, text)`. Both report validation failures through `TableEditError`. Use `undo_table_edit()` and `redo_table_edit()` to replay saved changes by ID, even after filtering or sorting. A failed write leaves the history position unchanged.

Run `./rattle-native bench-paging --edits` to compare paste, undo, and redo on 100,000 books with and without FTS5. Each case uses a private database under `out/`. The CSV reports median and p95 runtime latency in milliseconds for 40 samples after four warmups. It excludes setup and drawing. On Linux, RSS in KiB measures the entire process, sampled between batches. The run queue percentage estimates time waiting for CPU scheduling.

**Experimental desktop write queue.** Try `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` with temporary data. Saving stays synchronous by default. The queue works with `run` on paged SQLite tables. It accepts up to eight commands including the active one and reports overflow. Edits, pastes, undo, and redo run in order. The table updates only after each commit. Other input may wait for the queue to drain.

Closing waits for accepted writes. A failure keeps the window open and cancels later queued commands. Press Ctrl+S to retry only the failed command or Esc to acknowledge the error and return to the draft. Close again when ready.

#### Search while typing

In `./rattle-native demo-paging`, type `Rust`. An amber underline marks the draft. After 120 ms without edits, a read-only worker searches SQLite. Press Enter to skip the remaining wait. Another edit cancels the previous search. The table and count update together. If the query fails, the previous filter and results stay in place.

| Pending · 100,000 books | Applied · 20,000 matches |
| --- | --- |
| ![Pending · 100,000 books](docs/filter-pending.png) | ![Applied · 20,000 matches](docs/filter-applied.png) |

Inputs used by host commands or list submissions stay synchronous, as do `inspect`, sorting, and scrolling. In the benchmark, `deferred_edit` measures queuing an edit and `longest_poll_per_search` measures the longest call to `poll_filters` for each search. Neither measures time until results appear.

Custom Rust event loops can call `Runtime::edit_deferred(slot, text)` and display `input_text(name)` immediately. While `filters_pending()` is true, call `poll_filters()` regularly and redraw on a change or error. `text(name)` returns the last committed filter. New edits interrupt obsolete SQLite statements. If the view changes during a search, the worker retries with the latest sort and selection. Successful reloads discard drafts. `edit` and `set_text` remain synchronous.

#### Navigate by result position

The first command filters the sample catalog to 20,000 books, sorts by page count, then selects the last and first results. `@catalog:index:0` always selects the first match in the current order. Use `@catalog:select:104` to select a specific book by ID when it matches.

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

The second command measures search, scrolling between adjacent pages, and alternating Home and End. It reports median and 95th percentile runtime latency in microseconds, excluding setup and drawing. Neighboring pages use the current row as a cursor. Large jumps can still scan many rows.

Rust hosts can call `Runtime::select_table_index(slot, index)` to select a zero-based result and get its stable ID in one operation. An out-of-range index returns an error without changing the selection. The [benchmark](bench/paging.rs) uses an indexed temporary database and a release build. Each measurement includes 20 samples after two warmups.

#### Index a SQLite catalog with FTS5

Use a build of SQLite with the FTS5 trigram tokenizer. Close the viewer before indexing the eight-book catalog created above. Run the last two commands independently to try a temporary multilingual collection or compare the same 100,000 books before and after indexing.

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

Look for `search FTS5 trigram` in the output. The index matches literal substrings of at least three Unicode characters after lowercasing. Quotation marks, `*`, and `OR` are ordinary text. Shorter terms and queries with lookup fields use a scan.

Run `index` once to enable indexing. When Rattle Native inserts, edits, or deletes a row, it updates the index in the same transaction. Replacing the entire collection still processes every row.

An external write invalidates the affected collection’s index. Reopen the paged desktop viewer to rebuild only stale indexes in the background. You can keep searching by scanning rows during a rebuild or after a failed attempt. `inspect` skips repairs, and `index` rebuilds all indexes manually.

Try an external edit in a temporary catalog of 100,000 books. Type `Repaired` in the window. Only book #502 should appear.

```sh
./rattle-native demo-paging --repair
```

The optional index lives in the same database and uses additional disk space. It stores trigrams and their positions. The index can retain information about removed text until rebuilt. The manual `index` command covers all collections with text fields in a single transaction. Background repair holds the SQLite writer lock and can temporarily use extra memory to keep modified pages in RAM. The paged runtime uses the index for counts and selective searches. For large result sets, it can still seek directly from a neighboring row. This preserves the selected sort order. Search does not segment words, convert between writing systems, or strip accents.

Rust hosts can call `Runtime::rebuild_search_indexes(bundle, root)` with the compiled bundle text and data directory, then use `ListView::uses_fts5()` to check the current result. No TSX changes are required.

For a custom event loop, call `Runtime::start_search_rebuild()` after opening the store. While `search_rebuild_pending()` is true, call `poll_search_rebuild()` on each tick. A result of `Ok(Some(rows))` reports the number of rows rebuilt. Subsequent queries can use the repaired indexes.

### A persistent checklist in TSX

The [release checklist](examples/checklist.tsx) passes the draft, search term, list, and submit action to two components using `StringSignal`, `ListSignal`, and `Action` props. Run it with a separate data directory, type a task in the first field, and press Enter. Close the window and run the same command again to see the saved list.

```sh
RTN_SAVE_MODE=background ./rattle-native dev examples/checklist.tsx --data-dir out/tsx-demo
```

![Release checklist with three open tasks and one completed task](docs/checklist.png)

The [Todo example](examples/todo.tsx) shows the same controls in a single screen. Declare the list with `const tasks = signal([])`, bind a text input to `draft`, and use `onClick={() => tasks.push(draft)}` to add a task. Pass the signal itself so the runtime can clear the input after a successful insert.

```tsx
<List key="tasks" items={tasks} filter={query} className="gap-2">
  {task => (
    <Row>
      <Checkbox>{task.text}</Checkbox>
      <Button onClick={task.up}>↑</Button>
      <Button onClick={task.down}>↓</Button>
      <Button onClick={task.remove}>×</Button>
    </Row>
  )}
</List>
```

The compiler turns the arrow function into a [row template](#row-templates). Rust supplies stable IDs, filters the list, and lays out visible rows. A checkbox toggles its item. Use `task.id`, `task.text`, and `task.done` in row labels. Outside the template, `tasks.open` and `tasks.done` count the entire list. Style the list with `className` and the cards with `theme({ item: { radius: 12 } })`. Template children accept neither `key` nor `className`.

The checklist uses `persist(tasks, "release-checklist")`. Both [Todo in TSX](examples/todo.tsx) and [Todo in the native DSL](examples/todo.rsh) use the same `todo` namespace and signal name. They share saved tasks in the same [data directory](#local-storage). The [reading queue](examples/queue.tsx) keeps books in memory.

```sh
./rattle-native inspect examples/todo.tsx '@draft=Read Rust' @add @tasks:toggle:1
RTN_LIST_LIMIT=10000 ./rattle-native run examples/checklist.tsx --data-dir out/tsx-large
```

### Split TSX into component files

Start with [checklist.tsx](examples/checklist.tsx). It owns the signals, storage, theme, and default `<App>` export. It imports [Entry](examples/checklist/Entry.tsx) and [Checklist](examples/checklist/Checklist.tsx). In turn, `Checklist` imports [TaskRows](examples/checklist/TaskRows.tsx).

```tsx
import { Column, type ListSignal, type StringSignal } from "@rattlenative/core";
import { TaskRows } from "./TaskRows";

export function Checklist({ items, filter }: { items: ListSignal; filter: StringSignal }) {
  return (
    <Column>
      <TaskRows key="rows" items={items} filter={filter} />
    </Column>
  );
}
```

Use named function exports and relative imports such as `./TaskRows` or `./TaskRows.tsx`. You can rename a component locally with `import { TaskRows as Rows } from "./TaskRows"`. Declare private helpers before use. The compiler checks each reachable file, emits shared components once, and compiles the app into one native bundle. The instance keys determine paths such as `@tasks.rows`, so moving a component to another file preserves its key.

Component files accept imports, function components, and exported `styled` constants. Keep other declarations in the entry file. Each app supports up to 64 TSX files of up to 64 KiB each, including the entry. Cycles, directory imports, re-exports, default component imports, and third-party JSX packages are unsupported.

### Named screens and navigation

[Release desk](examples/release.tsx) shares a [sidebar](examples/release/Sidebar.tsx) across three screens. Edit the release name in **Settings**, select **Done**, and open the checklist. The new name appears on both screens. Add and check off a task, then return to **Overview** to see the updated counts.

| Overview | Checklist | Settings |
| --- | --- | --- |
| ![Release details with two open tasks and one completed](docs/release-overview.png) | ![Searchable list of release tasks](docs/release-tasks.png) | ![Fields for the release name, owner, and target platform](docs/release-settings.png) |

```sh
./rattle-native dev examples/release.tsx --data-dir out/release-demo
./rattle-native inspect examples/release.tsx @nav.settings '@version=Rattle Native 0.2.0' @done \
  @open '@draft=Run smoke tests' @add @rows:toggle:1 @back
```

The first command saves the checklist in the `release-desk` namespace. Release settings, drafts, and filters stay in memory. The second command uses a fresh in-memory list and ends on the overview with one completed task.

```tsx
import { App, Button, Screen, Text, navigate } from "@rattlenative/core";

export default (
  <App title="Review">
    <Screen name="draft">
      <Text>Draft ready</Text>
      <Button onClick={() => navigate("review")}>Review</Button>
    </Screen>
    <Screen name="review">
      <Text>Review changes</Text>
      <Button onClick={() => navigate("draft")}>Edit</Button>
    </Screen>
  </App>
);
```

- Place `Screen` under `App` or a shared `Row` or `Column` in the entry file. Widgets outside a screen appear on every screen. Put keys and styles on the widgets. The group itself adds no layout node.
- The first distinct name starts at 0. First appearance determines the order of up to 128 screens. Repeat a name to show multiple regions together, as in the [design board](examples/board.tsx). Names accept ASCII letters, digits, underscores, and hyphens.
- Use `onClick={() => navigate("review")}` for a literal destination. The TSX compiler checks names and resolves forward references. Use `onClick={nextScreen}` or `onClick={previousScreen}` to move one position in declaration order. Both stop at the ends. Pass navigation handlers into components as `Action` props.
- A key can follow a widget across screens and parents. Its widget type and style are shared. Signals keep their values across navigation. Hot reload retains the screen **number**, so reordering screen declarations can change which page you see.

Use `./rattle-native transpile examples/flow.tsx` to see how [Print studio](examples/flow.tsx) compiles to [native screen declarations](#writing-a-screen). Rattle builds the same tree patches as it does for handwritten screens. Rust checks those patches when loading the bundle.

## Cargo and Bazel dependencies

The root Cargo package and library are named `rattle_native`. For a sibling checkout, add this dependency and import `rattle_native::Runtime` in Rust.

```toml
[dependencies]
rattle_native = { path = "../rattle-native" }
```

To keep existing `use rsh::Runtime` and `rsh::bridge_record!` calls, keep the dependency key `rsh` and add `package = "rattle_native"` to its existing entry. Preserve your path and feature options. For example, a headless app can use this entry.

```toml
[dependencies]
rsh = { package = "rattle_native", path = "../rattle-native", default-features = false }
```

Refresh the consuming project's lockfile with `cargo check` before using `--locked`. For direct `rustc` builds, the library file is now `librattle_native.rlib`. The default CLI remains `rattle-native`. The `rtn` and `rsh` binaries are also available.

For a local Bazel dependency, use `bazel_dep(name = "rattle_native")`. Projects with existing `@rsh//...` labels can keep those labels by setting `repo_name` as shown below. Use the new module name in overrides. The consuming root supplies the Rattle toolchain override.

```starlark
bazel_dep(name = "rattle_native", repo_name = "rsh")
local_path_override(module_name = "rattle_native", path = "../rattle-native")
local_path_override(module_name = "rattle", path = "../rattle/rattle")
```

### Compiler entry points

The launcher uses `//compiler:rtnc` for builds and hot reload. To compile a native source file directly, run these commands from the repository root.

```sh
bazel build //compiler:rtnc
bazel-bin/compiler/rtnc < examples/counter.rsh > counter.rshb
```

For existing scripts, `bazel build //compiler:rshc` produces `bazel-bin/compiler/rshc` from the same verified executable. The launcher builds both paths. Both commands use the same stdin, stdout, exit codes, and bundle format. Invalid UTF-8 and inputs over 64 KiB now report the name `rtnc` on both paths.

When running the Rust compiler integration tests directly, set `RTNC` to the executable path. The tests also accept `RSHC` when `RTNC` is unset. `./rtn test` sets `RTNC` automatically.

## Rust host commands

[Slug studio](examples/slug.tsx) passes a page title to a Rust function. Press Enter in the title field or click **Generate slug**. Edit the generated slug directly to update the URL preview. The CLI registers the local [`slugify` handler](src/commands.rs) for `run`, `dev`, and `inspect`.

```sh
./rattle-native dev examples/slug.tsx
./rattle-native inspect examples/slug.tsx '@title=My first post!' @actions.generate
```

![Slug studio showing the title, editable slug, and article path](docs/slug.png)

The second command prints `/articles/my-first-post`. The TSX entry passes the following action through an `Action` prop to a reusable button. You can also bind it directly.

```tsx
const title = signal("");
const slug = signal("");
const status = signal("Idle");

<Button onClick={() => invoke("slugify", title, slug, status)}>Generate</Button>
```

Use three distinct string signals. A click copies the input, sets the status to `Working…`, and runs the registered handler on a worker thread. The UI thread applies the reply.

| Event | Result |
| --- | --- |
| Success | The output and the `Ready` status update in one commit. |
| Handler error, panic, or invalid result | The previous output stays intact. The status starts with `Error:`. |
| Input, output, or status changes during the call | The reply is discarded, even if an edit is undone. A status still showing `Working…` becomes `Discarded`. |
| Navigate or edit an unrelated signal | The call continues. The result can update an unmounted screen. |
| Hot reload | Registrations survive. A pending result is accepted only if the same command and signal bindings remain compatible. |

### Embed the desktop in a Rust app

The [standalone example](examples/host.rs) loads the same bundle, registers its own handler, and calls `rattle_native::desktop::show(ui, None)`. It simulates a two-second lookup and rejects the reserved names `admin`, `edit`, and `new`. Try editing the title while the lookup is running.

```sh
./rattle-native build examples/slug.tsx
cargo run --locked --example host
```

A fresh `Runtime` has no registered commands. Call `ui.register_host("name", handler)?` before opening the window. The handler must implement `Fn(&str) -> Result<String, String> + Send + Sync + 'static`. Use `ui.text(name)` and `ui.set_text(name, value)` to read or change string signals from Rust. With a custom event loop, check `ui.host_pending()` and call `ui.poll_host()?` to process a finished job. For synchronous inspection, `ui.wait_host()?` waits for completion. The CLI does this after each `inspect` action.

Each runtime accepts one outstanding command. An unknown name or a second request returns an error without starting work. Text must fit in 512 UTF-8 bytes on a single line. Discarding a reply does not cancel the handler or undo its side effects. Dropping the runtime detaches a running worker. Use trusted bundles and register only the commands the UI should be able to call.

### RSH7 bundles

The native DSL equivalent is `button invoke slugify title slug status Generate`. An app using only `invoke` for host calls and no typed collections emits `RSH7`, which extends RSH6 with records such as `H 0 3 slugify title slug status`. The first two numbers select the screen and button slot. A command name is a 1–64 character ASCII identifier starting with a letter or underscore. Rattle and Rust check the identifier, distinct string bindings, and button wiring. The host controls registration and execution. The existing tree and schedule proofs do not cover handler behavior or asynchronous replies.

## Typed Rust commands

[Reading room](examples/catalog.tsx) searches eight local book titles on a Rust worker thread. Press Enter or click **Search**. The default search finds five titles containing “Rust” and displays the first three. Searching for “Native” replaces those rows with a single match.

```sh
./rattle-native bindings
./rattle-native dev examples/catalog.tsx
./rattle-native inspect examples/catalog.tsx @search '@query=Native' @search
```

![Reading room showing three Rust books out of five matches](docs/catalog.png)

### Define the command in Rust

The [catalog registry](src/catalog.rs) uses `bridge_record!` to declare ordinary structs with public fields. The macro also implements the [record conversion and schema](src/bridge.rs). The handler signature determines the input and output types.

```rust
rattle_native::bridge_record! {
    struct SearchInput { query: String, limit: i64 }
}
rattle_native::bridge_record! {
    struct SearchResult { matches: i64, summary: String, titles: Vec<String> }
}

// search implements Fn(SearchInput) -> Result<SearchResult, String>.
let mut bridge = rattle_native::Bridge::default();
bridge.register("search", search)?;
let declarations = bridge.typescript()?;
ui.install_bridge(bridge)?;
```

The CLI uses the same registry for generation and execution. After changing a record or command signature, run `./rattle-native bindings` to regenerate [commands.d.ts](tsx/commands.d.ts). Restart `./rattle-native dev` to rebuild the Rust handlers. The TSX watcher picks up declaration edits automatically. For an embedded app, write the string from `bridge.typescript()?` to the declaration file at build time and install the registry before opening the window. Handlers must be `Send + Sync + 'static`.

### Bind signals in TSX

Import `request` and `signal` from `"@rattlenative/core"`. The generated overload checks the two object literals against `Inputs<Records.SearchInput>` and `Outputs<Records.SearchResult>`. Use shorthand when a field and its signal have the same name. For example, `summary` binds to itself and `titles: results` sends the returned titles to the `results` list.

```tsx
const query = signal("Rust");
const limit = signal(3);
const total = signal(0);
const summary = signal("");
const results = signal([]);
const status = signal("Idle");

<Button onClick={() => request("search", { query, limit },
  { matches: total, summary, titles: results }, status)}>Search</Button>
```

| Rust field | Generated TypeScript | Input | Output |
| --- | --- | --- | --- |
| `String` | `string` | `StringSignal` | `StringSignal` |
| `i64` | `number` | `Signal<number>`, including computed values | Writable `NumberSignal` |
| `Vec<String>` | `readonly string[]` | `ListSignal` | `ListSignal` |
| `Vec<Book>` | `readonly Book[]` | `CollectionSignal<Records.Book>` | `CollectionSignal<Records.Book>` |

Each record has 1–16 named fields. Use a different signal for each input, output, and status. An [application model](#application-models) lets a collection appear once on each side of a request. The command name must be a string literal. The runtime keeps integer values as signed 64-bit numbers.

- `Vec<String>` inputs contain every row's text in source order, including hidden rows. IDs and completion flags stay in the UI.
- A `Vec<String>` output replaces all rows. Each new row starts unchecked with a fresh ID. Each string must fit in 512 UTF-8 bytes and contain no control characters. Rows must also be nonempty with no leading or trailing whitespace. The default capacity is 128 rows. Set `RTN_LIST_LIMIT` up to 10,000.
- All outputs, dependent values, and the `Ready` status update together. A failed handler, invalid row, arithmetic overflow, or synchronous save failure preserves previous outputs and the next available ID. The status reports the error. [Background saves](#local-storage) report disk failures separately.
- `request` and `invoke` share one pending job per runtime and the same [stale reply rules](#rust-host-commands). Editing any bound input, output, or status while the job runs invalidates the reply.

### RSH8 bundles

A program using `request` without typed collections emits `RSH8`. It supports both the existing `H` records and typed `T` records. The catalog button on screen 0 at slot 2 compiles to the following record.

```text
T 0 2 search query:query,limit:limit matches:total,summary:summary,titles:results status
```

Rattle and the Rust loader check binding syntax, signal references, distinctness, and writable outputs. During installation and hot reload, Rust checks the command name, field names, and types against the registry before accepting the change. These checks and the [bridge tests](tests/bridge.rs) cover the command interface. The tree proof covers UI patches.

## Typed collections

[Reading shelf](examples/library.tsx) loads eight fictional books from a [local Rust catalog](src/catalog.rs). Click **Title A–Z**, check the first book, then click **Shortest first**. *Async Rust in practice* moves to the bottom and stays checked. Type `Nora` to show just the two books by Nora Lin. The read and unread counts cover the entire shelf.

```sh
./rattle-native dev examples/library.tsx
./rattle-native inspect examples/library.tsx @title @shelf:toggle:104 @pages '@filter=Nora'
```

![Reading shelf sorted by page count with the 312-page book still checked](docs/library.png)

Declare the row type and the command result with the same macro. The `browse` handler returns `Result<Shelf, String>`. Running `./rattle-native bindings` generates the `Book` interface, the `collection("Book")` overload, and the command signature.

```rust
rattle_native::bridge_record! {
    struct Book { id: i64, title: String, author: String, pages: i64 }
}
rattle_native::bridge_record! {
    struct Shelf { books: Vec<Book>, summary: String }
}
```

In TSX, import `collection` from `"@rattlenative/core"` and declare the empty collection at the top level. The list infers the row type from `items`. This excerpt uses the sort order, summary, status, and filter signals from the example.

```tsx
const books = collection("Book");

<Button onClick={() => request("browse", { order: byTitle }, { books, summary }, status)}>
  Title A–Z
</Button>
<List items={books} filter={filter}>
  {book => (
    <Column>
      <Checkbox>{book.title}</Checkbox>
      <Text>{book.author}   •   {book.pages} pages</Text>
    </Column>
  )}
</List>
```

### Row identity and updates

- Each row needs a positive `id: i64` unique within its collection. A row can have up to 16 fields including the ID. Columns support `String` and `i64`. The UI reserves `done`, `toggle`, `remove`, `up`, and `down`. Each string is limited to 512 UTF-8 bytes with no control characters.
- A reply supplies the entire collection in the desired order. The runtime matches rows by ID and keeps each matching row's checked state. It reuses cached cells for unchanged rows, including rows that moved. A changed field invalidates that row's cells. Missing rows leave the collection. A returning ID starts unchecked after removal.
- Validation runs before publication. A duplicate or invalid ID, malformed field, or capacity error preserves all prior outputs and sets the error status. The usual `RTN_LIST_LIMIT` applies.
- Filtering searches the string columns. Passing a collection into a command sends the declared fields for all rows in source order, including hidden rows. Local check marks stay in the UI. Rust hosts can use `ui.list_view(slot)?.record(index)` to inspect a visible row's fields.
- Use `request` to load a full collection, `requestInsert` to append a record, and [`persist` to save it in SQLite](#sqlite-backed-collections). The `push` operation and `ListSignal` component prop support `signal([])` lists only.

### RSH9 bundles

An in-memory typed collection without row commands or inserts selects `RSH9`. Its `V` record describes the row schema, and the existing list template instructions can reference its columns.

```text
V books Book id:number,title:string,author:string,pages:number
```

The TSX frontend reads the generated interface through the TypeScript AST. Rattle and Rust both check the column names in templates. The Rust registry checks the record name and column types when installing or reloading commands. [Collection tests](tests/collections.rs) cover row reuse, ordering, filtering, invalid replies, and hot reload. The existing tree proof applies to the compiled UI tree. The runtime reconciles collection rows separately.

## Typed row actions

[Reading list](examples/reading-list.tsx) lets you star, rename, and delete individual books. Click **Load sample**, type a title in the second input, and click **Rename** on the book you want to edit. A blank title leaves the book intact and shows an error. The example uses three fictional books in memory. Loading the sample again restores the original records. Matching IDs keep their local read check marks.

```sh
./rattle-native dev examples/reading-list.tsx
./rattle-native inspect examples/reading-list.tsx @load @shelf:favorite:101 \
  '@draft=Native Rust interfaces' @shelf:rename:101 @shelf:deleteBook:102
```

![Reading list with a starred, renamed book and a second book marked as read](docs/reading-list.png)

The [Rust registry](src/catalog.rs) defines the commands. Use `register_row` for an action that only needs the selected record. Use `register_row_with` to pass extra signals as a typed input record.

```rust
use rattle_native::RowChange;

rattle_native::bridge_record! {
    struct Reading { id: i64, title: String, author: String, star: String }
}
rattle_native::bridge_record! {
    struct Rename { title: String }
}

bridge.register_row_with("rename", |mut book: Reading, input: Rename| {
    let title = input.title.trim();
    if title.is_empty() {
        return Err("Enter a new title first".into());
    }
    book.title = title.into();
    Ok(RowChange::Update(book))
})?;
bridge.register_row("deleteBook", |_: Reading| Ok(RowChange::Remove))?;
```

Run `./rattle-native bindings` to generate the `requestRow` overloads. The example imports `requestRow` from `"@rattlenative/core"` and uses the current row's `book.id`. Both TypeScript engines check the row ID type, command name, extra input fields, and status signal. The frontend requires a direct reference to the row parameter's ID.

```tsx
<List items={entries}>
  {book => (
    <Row>
      <Text>{book.title}</Text>
      <Button onClick={() => requestRow("favorite", book.id, status)}>Toggle star</Button>
      <Button onClick={() => requestRow("rename", book.id, { title: draft }, status)}>Rename</Button>
      <Button onClick={() => requestRow("deleteBook", book.id, status)}>Delete</Button>
    </Row>
  )}
</List>
```

### Dispatch and replies

- A click resolves the visible ID against the list and sends a snapshot of that record to a Rust worker. Embedded hosts can call `ui.request_row(slot, id, "rename")?` and process replies with `poll_host` or `wait_host`. The CLI accepts `@LIST_KEY:COMMAND:ID`.
- Each command name can appear once per list template. The names `toggle`, `up`, `down`, and `remove` are reserved. Extra inputs, the source collection, and the string status must use distinct signals. All host calls share the runtime's single pending job.
- A successful update must retain the ID. It copies the page table and the affected 64-row page, refreshes the row in every view, and updates search indexes when text changes. Removal can shift later rows. Each success publishes the change and `Ready` together.
- Moving, filtering, or checking a row during a call preserves the target and its current check mark. Removing the target, changing bound inputs or status, or reloading without a compatible action invalidates the reply. Discarding a reply leaves any external side effects of the handler in place.
- An invalid ID change, malformed record, handler error, or panic leaves the collection intact and reports an error. [Runtime tests](tests/collections.rs) cover these cases. [Desktop tests](src/desktop/tests.rs) check hit testing and keyboard focus across moves and removal.

### RSH10 bundles

A program using `requestRow` without inserts or collection persistence selects `RSH10`. Each `W A` template instruction holds the command, input bindings, status signal, and label. A dash means there are no extra inputs. The selected row supplies its ID at dispatch.

```text
W A favorite - status Toggle star
W A rename title:draft status Rename
W A deleteBook - status Delete
```

## SQLite-backed collections

[My bookshelf](examples/books.tsx) starts with an empty shelf and automatically restores saved books when reopened. Enter a title and author, then press Enter or click **Add**. To edit an existing book, fill in the fields you want to change and click **Update** on that row. Empty fields keep their previous values. Use the check mark, star, and arrows to track progress and reading order. **Delete** removes the selected book from the database.

```sh
./rattle-native run examples/books.tsx
./rattle-native dev examples/books.tsx --data-dir out/my-books
```

![My bookshelf after reopening a database with three books, one starred and one read](docs/books.png)

The first command uses `$XDG_DATA_HOME/rsh/books/books.sqlite3`, falling back to `~/.local/share/rsh/books/books.sqlite3`. The second uses `out/my-books/books/books.sqlite3`. Use the same `--data-dir` to share a database across `run`, `dev`, and `inspect`. With no directory, `dev` and `inspect` keep data in memory.

To try the full workflow in a fresh directory, run the following commands. Each invocation opens a new process. The final inspection shows the remaining book with its edited title, star, and read state.

```sh
data=$(mktemp -d)
./rattle-native inspect examples/books.tsx --data-dir "$data" '@title=Rust' '@author=Nora Lin' @add
./rattle-native inspect examples/books.tsx --data-dir "$data" '@title=Layout' '@author=Ari Chan' @add
./rattle-native inspect examples/books.tsx --data-dir "$data" '@title=Rust UI' @shelf:editBook:1 @shelf:favorite:1 @shelf:toggle:1
./rattle-native inspect examples/books.tsx --data-dir "$data" @shelf:deleteBook:2
./rattle-native inspect examples/books.tsx --data-dir "$data"
```

### Insert a typed record

The [Rust example](src/catalog.rs) registers `bridge.register_insert("addBook", add_book)?`. The handler takes a proposed `i64` ID and a typed `BookForm`, validates the fields, and returns `Result<Reading, String>`. Run `./rattle-native bindings` after adding a handler. The generated signature checks the command name, input fields, target collection, and status.

```tsx
const books = collection("Reading");
const title = signal("");
const author = signal("");
const status = signal("Ready");
persist(books, "books");

<Button onClick={() => requestInsert("addBook", { title, author }, books, status)}>
  Add
</Button>
```

A successful insert appends one unchecked row, clears the bound text inputs, and sets the status to `Ready` in one update. Other input types keep their values. Validation failures, stale replies, and failed transactions leave the form available for correction. The runtime only consumes a proposed ID on success. Deleting the highest ID and restarting keeps the next ID above it. A full collection reply also advances the saved maximum when it introduces larger IDs.

### Storage and transaction boundaries

- Use one `persist` declaration for a single list or one [application model](#application-models) for related collections. A typed collection uses `DIR/NAMESPACE/SIGNAL.sqlite3`. Plain text lists retain the [existing snapshot format](#local-storage). The SQLite store saves the declared fields, row order, check marks, schema, and highest issued ID. Drafts, filters, and status messages stay in memory.
- Rust handlers run on a worker. The UI thread validates the reply and synchronously commits the SQLite transaction before publishing changes. `RTN_SAVE_MODE=background` applies to plain lists only. SQLite transactions cover the managed collection. External effects inside custom handlers remain the handler's responsibility.
- Inserts, edits, check marks, and swaps update the affected records. Deletion also shifts later positions. A full `request` reply replaces the collection in one transaction. The default capacity is 128 rows. Set `RTN_LIST_LIMIT` up to 10,000 to open a larger shelf.
- One Rattle Native process holds the list lock. A write from another SQLite connection causes subsequent saves to fail until you reopen the app. Incompatible schemas and invalid records fail to load. There is no automatic schema migration. Use a new namespace for a different record layout.
- [Storage tests](tests/insert.rs) exercise rollback after the row write, ID allocation, concurrent opens, external changes, and restoration across restarts. The tree proof covers compiled UI patches. Runtime validation and tests cover persistence.

### RSH11 bundles

In a program without a model, a typed `persist` declaration or `requestInsert` action selects `RSH11`. The `P` record names the collection and namespace. The `C` record binds a screen and button slot to an insert command, its inputs, the target collection, and its status signal.

```text
P books books
C 0 3 addBook title:title,author:author books status
```

## Application models

[Project planner](examples/planner.tsx) saves projects, tags, and tasks in one SQLite database. Enter a project, a tag, and a task title, then press Enter or click **Add task**. The [Rust handler](src/planner.rs) trims names and reuses exact matches. New names create records in the same transaction as the task. To rename a task, enter a title and click **Rename** on that row. Use the arrows in **Manual order** to change the saved order. [Search and sort](#reactive-list-queries) work across related records.

![Project planner with two projects, two tags, and three tasks](docs/planner.png)

```sh
./rattle-native run examples/planner.tsx
./rattle-native dev examples/planner.tsx --data-dir out/planner-data
```

To try a restart without touching your desktop data, use a temporary directory.

```sh
data=$(mktemp -d)
./rattle-native inspect examples/planner.tsx --data-dir "$data" @project=Launch @tag=Design '@title=Review icons' @add
./rattle-native inspect examples/planner.tsx --data-dir "$data" @project=Launch @tag=Writing '@title=Draft notes' @add @tasks:toggle:1
./rattle-native inspect examples/planner.tsx --data-dir "$data"
```

The last command shows one project, two tags, and two tasks. The first task stays checked. In the TSX entry, declare the model after its collections and before the view.

```tsx
const projects = collection("Project");
const tags = collection("Tag");
const tasks = collection("WorkItem");

model("planner", [projects, tags, tasks],
  relation(tasks, "project_id", projects),
  relation(tasks, "tag_id", tags),
);

<Button onClick={() => request("planTask",
  { project, tag, title, projects, tags, tasks },
  { projects, tags, tasks }, status,
)}>Add task</Button>
```

- A model contains 1–16 distinct typed collections. Each relation links a numeric field other than `id` to the target collection’s positive `id`. Both collections must belong to the model. A field can have one target. Deleting a referenced row requires removing or redirecting its references first or in the same request.
- A model collection can appear once as an input and once as an output of a `request`. Rust reads a snapshot and returns complete collections with stable IDs. Changes to bound signals while the worker runs invalidate the reply. The planner keeps its text inputs after submission. **Clear** empties the title.
- Rust checks references against the proposed result as a whole, including in memory. With storage enabled, one SQLite transaction writes all changed members and their ID counters. Deferred foreign keys allow the handler to supply parents and children together in any order. Validation or write failure preserves prior data and reports an error. The [model tests](tests/model.rs) include a failure while writing the second table.
- Each namespace uses one `DIR/NAMESPACE/app.model.sqlite3` file and one lock. Member and relation order can change during hot reload. Changing the member names, schemas, or relationships requires a new namespace or manual migration. The existing `persist` files remain separate. `dev` and `inspect` use memory unless you supply `--data-dir`.

### RSH12 bundles

A model without list queries or aggregates uses RSH12. The native DSL uses `model planner projects,tags,tasks tasks.project_id=projects tasks.tag_id=tags`. The compiler emits an `M` record after the signal definitions. The existing 512-byte instruction limit applies.

```text
M planner projects,tags,tasks tasks.project_id=projects tasks.tag_id=tags
```

## Reactive list queries

[Project planner](examples/planner.tsx) displays each task’s project and tag by name. Choose **Project Z–A** and type `design` to find tasks whose titles, project names, or tags contain that text. **Manual order** restores the saved sequence. The [dashboard](#reactive-aggregates) uses the same search field for its counts and groups.

![Project planner showing two Design tasks in descending project order](docs/planner-filtered.png)

Import `query` and `lookup` from `"@rattlenative/core"`. Declare the query after the [model](#application-models). Each lookup follows a declared foreign key to a single column on the referenced row.

```tsx
const search = signal("");
const order = signal(0);
const queue = query(tasks, {
  projectName: lookup("project_id", projects, "name"),
  tagLabel: lookup("tag_id", tags, "label"),
});

<List items={queue} filter={search} orderBy="projectName" direction={order}>
  {task => (
    <Column>
      <Checkbox>{task.title}</Checkbox>
      <Text>{task.projectName} • #{task.tagLabel}</Text>
    </Column>
  )}
</List>
```

- A query adds 1–16 read-only fields to a list template. Aliases must be unique and cannot shadow source fields or row controls. Only direct references are supported. SQLite stores the original records. Use those collections for Rust command bindings.
- The filter checks source and projected string fields with case-insensitive substring matching. Numeric fields are available for display and sorting. When a related record changes, the runtime updates the matching labels, search index, and ordering. It reuses unchanged rendered rows.
- `orderBy` accepts a single source or projected field. A typed collection also supports sorting without a query, as in `<List items={books} orderBy="pages" direction="desc">`. Numeric keys use signed integer order. Text uses case-sensitive UTF-8 byte order. Equal keys keep their source order in both directions.
- The default direction is `"asc"`. Use `"desc"` or a numeric signal to control direction. Positive values sort ascending, negative values sort descending, and zero selects source order. Manual moves are disabled while sorted. Filtering and sorting leave the persisted order intact.
- Rust hosts can use `list.field(index, "projectName")` to read a projected value. `list.record(index)` and row commands receive the original record. Both indices refer to the current visible order. The [query tests](tests/query.rs) cover parent edits, moving a reference, stable ID actions, hot reload, and 10,000 rows.

### RSH13 bundles

Programs with list queries and no aggregates use RSH13. Rattle inlines the query into the list header. After the source and filter, the three fields specify comma-separated lookups, the sort key, and the direction. Each lookup has the form `alias:foreign_key:target:column`. Use `-` for an omitted filter or lookup list and `- -` to omit sorting. The 512-byte instruction limit still applies.

```text
N U tasks search projectName:project_id:projects:name,tagLabel:tag_id:tags:label projectName @order
```

The [Rust runtime](src/query.rs) evaluates queries in memory against committed snapshots. It builds ID indexes for referenced records and caches the sorted sequence across search edits. A change to a referenced collection can require scanning all source rows. The tree proof covers the list node. Runtime checks and tests cover query results.

## Reactive aggregates

[Project planner](examples/planner.tsx) shows total, open, and completed tasks. Its project breakdown includes the completion percentage for each project. Search for a tag to see just the matching tasks in the cards, breakdowns, and task list. All three use the same `search` signal.

[Reading progress](examples/reading-stats.tsx) demonstrates numeric summaries. Click **Load sample**, type `Nora`, and check *Rust for desktop apps*. The two matching books have 344 pages in total. The remaining page count drops to 96.

```sh
./rattle-native run examples/reading-stats.tsx
./rattle-native inspect examples/reading-stats.tsx @load @filter=Nora @shelf:toggle:101
```

![Reading dashboard with 96 pages remaining and one of two matching titles read](docs/reading-stats.png)

Import `count`, `sum`, and `groupBy` from `"@rattlenative/core"`. Declare the source and any filter first.

```tsx
const books = collection("Book");
const filter = signal("");
const titles = count(books, { filter });
const pages = sum(books, "pages", { filter });
const unread = sum(books, "pages", { filter, status: "open" });
const authors = groupBy(books, "author", { filter, sum: "pages" });

<List items={authors}>
  {author => (
    <Text>{author.key} • {author.completed}/{author.count} read • {author.sum} pages</Text>
  )}
</List>
```

| Function | Result | Supported sources |
| --- | --- | --- |
| `count(source, options?)` | A read-only numeric signal | Plain lists, typed collections, and queries |
| `sum(source, field, options?)` | A read-only numeric signal for a numeric field | Typed collections and queries |
| `groupBy(source, key, options?)` | A read-only list with one row per distinct key | Typed collections and queries |

- Pass the same `filter` signal to an aggregate and its source list to summarize the matching rows. Omitting it includes all rows. The existing `.open` and `.done` properties always describe the full source list. A query includes projected strings in its search.
- `count` and `sum` accept `status` values of `"all"` (default), `"open"`, and `"done"`. Read the result through `.value`, use it in `computed`, or subscribe with `effect`. Empty selections return zero.
- `groupBy` takes one text or numeric key. Each row exposes `key`, `count`, `open`, `completed`, and `percent` (the whole percentage rounded down). The optional `sum` field adds a per-group total. Keys sort in ascending numeric or case-sensitive UTF-8 byte order. Empty groups disappear. Apply filters in `groupBy` and render its rows with text and layout elements.
- Aggregates run in memory. Each transaction shares matching positions and lookup indexes across aggregates with the same source, filter, and projections. An input change may scan the entire source and rebuild groups. SQLite stores only the source records and their local state.

### RSH14 bundles

The native DSL declaration `aggregate unread = sum books filter - pages open` emits the following record. The dash marks an empty lookup list.

```text
B unread sum books filter - pages open
```

RSH14 places writable definitions and the optional storage record before derived values and effects. For each aggregate, Rattle submits the latest source or lookup dependency and the optional filter dependency to the [schedule checker](schedule/src/lib.rt). The [Rust evaluator](src/aggregate.rs) checks the proposed model before resolving lookups. It accumulates sums in 128 bits and rejects a final result outside the signed 64-bit range before saving or publishing. The [aggregate tests](tests/aggregate.rs) cover rollback, reload, effects, and read-only group rows. The schedule proof covers dependency order.

## Native progress and charts

In [Study time](examples/charts.tsx), click **Full week** to load seven local sample sessions totaling 420 minutes. Click **Weekdays** to switch to five sessions totaling 300 minutes. Both charts and the weekly goal update together.

```sh
./rattle-native run examples/charts.tsx
./rattle-native inspect examples/charts.tsx @week @weekdays
```

![Study time showing 420 of 480 minutes, daily minutes, and totals by subject](docs/charts.png)

```tsx
const sessions = collection("Session");
const minutes = sum(sessions, "minutes");
const subjects = groupBy(sessions, "subject", { sum: "minutes" });

<Column>
  <Text>{minutes.value} of 480 minutes</Text>
  <Progress value={minutes.value} max={480} className="bg-secondary text-primary" />
  <LineChart data={sessions} xKey="day" dataKey="minutes" className="text-chart-1" />
  <BarChart data={subjects} xKey="key" dataKey="sum" className="text-chart-2" />
</Column>
```

- `Progress` takes integers, numeric signal values, or numeric component props. The default maximum is 100. The fill stays within the track and is empty when the maximum is zero or negative. The original signal values stay intact.
- Charts accept a typed collection or a `groupBy` result in the app tree. Categories are equally spaced in source order. Grouped rows use ascending key order. `xKey` selects a label. `dataKey` selects a numeric field or a group measure such as `percent` or `sum`. Declare a sum in `groupBy` before using that measure.
- Each chart draws one series with a zero baseline. A single line sample appears as a dot. Narrow plots hide labels, and long categories may be truncated. These are read-only visuals. Include a text summary or a list for exact values. Tooltips, keyboard exploration, and native screen reader roles are still open work.

### Styling and implementation

The example keeps the editable `WeeklyGoal` component in TSX. [Tailwind theme variables](tsx/theme.css) follow the semantic naming used by [shadcn/ui](https://ui.shadcn.com/docs/theming). Change `--primary`, `--secondary`, `--chart-1`, or `--chart-2` in the project's `@theme` block to customize the palette. The compiler resolves supported opaque colors at build time. Full shadcn CSS files and React components require adaptation.

The Rust [chart bindings](src/chart.rs) share immutable row snapshots with the runtime. Both charts use the same [plot renderer](src/desktop/plot.rs) and display commands for Cairo and Vello. Rattle emits RSH15 for programs with these widgets. It retains the RSH14 definition order and adds `N P VALUE MAX` for progress and `N Z KIND SOURCE LABEL MEASURE` for charts, where `KIND` is `bar` or `line`. Rust validates the bindings again at load time. Rendering is covered by regression tests and sits outside the diff and schedule proofs.

## Hot reload

`./rattle-native dev` opens the [Tailwind scoreboard](examples/tailwind.tsx) by default. Score a few points, change `className` or `tsx/theme.css`, and save. The window updates while retaining the score.

```sh
./rattle-native dev examples/mirror.tsx
RTN_TS_ENGINE=tsrs ./rattle-native dev examples/tailwind.tsx
./rattle-native dev examples/flow.rsh
./rattle-native dev examples/todo.rsh --data-dir out/dev-data
```

For a multi-file example, run `./rattle-native dev examples/checklist.tsx`, add a task, and edit the checkbox label in [TaskRows.tsx](examples/checklist/TaskRows.tsx) to read `#{task.id} {task.text}`. Save just that file. The new label should include the task ID and retain the text you entered.

`dev` watches the entry, direct and indirect component imports, `tsx/theme.css`, `tsx/rsh.d.ts`, `tsx/commands.d.ts`, and `tsconfig.json`. If an imported file is missing, creating it triggers a retry. Removing the last import stops the watcher from tracking that file.

After each background build, Rust validates the replacement and transfers compatible state. If compilation, loading, or recomputation fails, the previous UI stays interactive. The window shows a summary and the terminal prints the full error. Save again to retry.

| Change | Behavior |
| --- | --- |
| Reorder declarations, change defaults, or edit layout | Writable signals keep their values by name and type. New names or types use new defaults. Restart `dev` to reset everything. |
| Edit formulas or actions | Computed values use the new formulas. Buttons use the new actions. Unchanged subscriptions do not fire again. |
| Move a text input | Keep its key and binding stable to retain focus and the caret. |
| Edit a list or a multiscreen app | Preserve IDs, order, and completion flags. Keep the screen number if it still exists, otherwise return to screen 0. |

`dev` keeps data in memory unless you pass `--data-dir`, even when the source declares `persist`. Reloading the same list and namespace keeps the file lock and pending writes. Changing storage flushes the old list before opening the new one.

## Themes and layout

| [Default scoreboard](examples/score.rsh) | [Custom theme](examples/score-theme.rsh) |
| --- | --- |
| ![A dark scoreboard showing a 3–2 lead](docs/score.png) | ![A light scoreboard with coral and blue teams](docs/score-theme.png) |

Run `./rattle-native run examples/score-theme.rsh` or use `./rattle-native inspect examples/score-theme.rsh @home.actions.add` to see resolved styles and the updated score.

Save this example as a `.rsh` file. The buttons share a corner radius, font size, and padding. Only the increment button gets a blue background.

```text
title Score
signal score = 0
token blue #405ADC
token space 12
style canvas bg=#E8E9F1
style panel bg=#FFFEF9 color=#20243A padding=24 gap=$space max-w=440
style title border=#DADBE4
style marker bg=$blue
style number color=$blue size=64 weight=bold text-align=center
style row gap=$space
style button bg=#E5EBFF color=#20243A radius=10 padding=$space size=16
style @add bg=$blue color=#FFFFFF hover=#3246AE

value score
row
  key add button add score 1 + 1
  key reset button set score 0 Reset
end
```

### Style precedence

1. Declare `token NAME VALUE` and `style SELECTOR PROPERTY=VALUE ...` before the first node. Declare a token before referencing it as `$NAME`. Values can be `#RRGGBB` colors or integers from 0 to 4096. The compiler checks type and range at the point of use.
2. Role styles apply to all matching nodes. Window roles are `canvas`, `panel`, `title`, and `marker`. Widget roles are `row`, `column`, `text` (including `bind`), `number` (such as `value score`), `value` (state progress), `progress`, `chart`, `checkbox`, `button`, `input`, and `list`. Use `item` for row cards. Controls inside row templates keep their built-in styles.
3. Keyed rules override individual role properties regardless of declaration order. Use a full path such as `style @home.actions.add bg=$coral`. Styles follow the key across screens. Unspecified properties keep their defaults.

A document can declare up to 128 tokens and 256 rules. Each selector must be unique and each rule can set a property only once. The compiler rejects unknown keys and contradictory dimensions after merging.

| Property | Values and behavior |
| --- | --- |
| `bg`, `color`, `border` | Six-digit hex colors for the background, text, and 1 px border. The title gets a bottom rule. The canvas and marker accept only `bg`. |
| `hover` | Button background on hover |
| `accent` | Standalone checkbox color. The check mark switches between black and white based on contrast. |
| `padding`, `radius`, `gap` | Insets, corner radius, and space between children, 0–256 px |
| `size`, `weight` | 8–160 px and `normal`, `medium`, `semibold`, or `bold` |
| `font` | Installed family with underscores for spaces, such as `Noto_Sans`. Availability depends on the host. |
| `width`, `height` | Fixed size, 1–4096 px. A fixed main-axis size opts the node out of equal sharing. |
| `min-w`, `max-w`, `min-h`, `max-h` | Minimum and maximum dimensions, 1–4096 px |
| `align`, `justify` | Cross-axis and main-axis alignment. Both accept `start`, `center`, and `end`. `justify` also accepts `between`. |
| `text-align` | `start`, `center`, or `end` |

Write integers without units. Fixed and minimum widths can overflow small windows. For flexible layouts, keep equal sharing and apply `max-w` to an outer container.

### RSH6 bundles

Styled programs without host commands or typed collections use `RSH6`. Rattle resolves tokens at compile time and emits `Y` records after the optional `P` record and before `K` records. Removing styles leaves transition instructions unchanged for the same tree. Rust exposes roles through `Runtime::style("panel")` and merged node styles through `Item::style`. Rattle and Rust [share the validator](compiler/src/style.rt). Tests and visual checks cover style merging and layout.

## Components, props, and events

The [scoreboard](examples/score.rsh) uses the same `Team` component twice. Each team contains a `Controls` instance with independent increment and reset actions. The total comes from both scores.

```sh
./rattle-native run examples/score.rsh
./rattle-native inspect examples/score.rsh @home.actions.add @home.actions.add @away.actions.add @away.actions.reset
```

The simulated clicks leave the home team at 2, the away team at 0, and the total at 2. Try this shorter standalone version.

```text
title Match score
signal home = 0
signal away = 0

component Team name:text score:number point:event
  column
    text $name
    value $score
    key add button $point + 1
  end
end

row
  key home use Team name="Green team" score=home point="add home 1"
  key away use Team name="Blue team" score=away point="add away 1"
end
```

The first `end` closes the column and the next closes the component. Each `use` supplies all named arguments in any order. Quote arguments that contain spaces. The single root inherits the instance key. The short example uses `@home.add` and `@away.add`. The full example nests `key actions use Controls`, producing `@home.actions.add`.

| Prop type | Argument | Inside the component |
| --- | --- | --- |
| `text` | Literal such as `name="Green team"` | `text $name` or an entire button label or input hint |
| `number` | Numeric signal or computed name | `value $score` or `bind Score {$score}` |
| `string` | String signal name | `input $draft New task` or `bind Draft {$draft}` |
| `list` | List signal name | `list $items $query` or `bind {$items.open} open` |
| `event` | Button action such as `point="add home 1"` or `back=prev` | `button $point + 1` or forward it as `point=$point` |

Declare components before use. Pass data and actions through props. Events support `next`, `prev`, a state number, `add`, `set`, `push`, `clear`, `invoke`, `request`, and `requestInsert`. List templates use item fields and row actions. Keep state and storage declarations at the top level. Use `at 0 key home use Team ...` to limit an instance to screen 0.

The [component compiler](compiler/src/component.rt) checks types and expands instances before generating tree patches. Nesting is limited to 16 levels and each expanded screen to 64 nodes. Explicit child keys get an instance prefix. Source keys cannot contain periods. Implicit keys follow the normal declaration rules. Unstyled components without host commands or typed collections use RSH2 through RSH5. Dotted keys require a loader with scoped-key support. The tree proof applies to expanded records. Tests cover expansion, props, and event binding.

## Text input and two-way binding

Run `./rattle-native run examples/mirror.rsh`. Typing in either field updates the other field and the preview. **Clear** resets all three.

```text
title Mirror
signal word = ""
key first input word First
key second input word Second
bind Result • {word}
key clear button clear word Clear
```

- Quoted initial strings preserve surrounding spaces. Source literals have no escape syntax and cannot contain double quotes. Runtime input can include quotes, equals signs, and braces. The text displays literally.
- `input word First` binds a single-line field with an optional hint. Fields keep independent selections and carets. Each string can contain up to 512 UTF-8 bytes and no control characters.
- Read a value with `ui.text("word")`, update it with `ui.set_text("word", "Hello")`, or simulate editing a mounted input with `ui.edit(slot, text)`.
- `effect word` subscribes to changes. The host drains `Effect<String>` values with `ui.take_text_effects()`. The desktop prints subscribed strings to the terminal. Avoid subscribing to sensitive input.

## Todo

| [My tasks](examples/todo.rsh) | Filtered by "Rust" |
| --- | --- |
| ![Four tasks with one completed](docs/todo.png) | ![Tasks containing Rust](docs/todo-filtered.png) |

```sh
./rattle-native run examples/todo.rsh
./rattle-native inspect examples/todo.rsh '@draft=Buy milk' @add '@draft=Read Rust' @add \
  @search=RUST @tasks:toggle:2 @clear @tasks:remove:1
```

The last command leaves one completed task, **Read Rust**. Use `@KEY=TEXT` to replace a whole field and `@KEY=` to clear it. Single-quote the entire argument when it includes spaces or shell metacharacters.

| Declaration | Behavior |
| --- | --- |
| `signal tasks = []` | Create an empty list. The default limit is 128. Add `persist tasks todo` to save it across runs. |
| `button push tasks draft Add task` | Trim the draft, append a task, and clear the draft. Empty input or a full list leaves the draft intact. |
| `list tasks query` | Match a case-insensitive substring. Click the checkbox to toggle completion and × to remove the item. |
| `bind {tasks.open} open • {tasks.done} completed` | Show counts for the entire list, independent of the filter. |

Enter submits an input if exactly one mounted `push`, `invoke`, `request`, or `requestInsert` button reads its signal as input. Each task has a stable ID. All plain lists in the same runtime share one ID counter. [Typed collections](#typed-collections) use IDs supplied by Rust. Use the ID shown by `inspect`, even after filtering or reordering. Use `@tasks:toggle:ID` or `@tasks:remove:ID` on visible items. Rust exposes `ui.tasks(slot)`, `ui.toggle_task(slot, id)`, and `ui.remove_task(slot, id)`.

### Row templates

[Todo](examples/todo.rsh) uses one template per list. Omit `query` to show all items.

```text
key tasks list tasks query
  row
    checkbox {item.text}
    button up ↑
    button down ↓
    button remove ×
  end
end
```

The [reading queue](examples/queue.rsh) uses a nested column for the title and book number and omits the checkbox. Run `./rattle-native run examples/queue.rsh`. Its data lasts for the current session.

![Reading queue with permanent book numbers](docs/queue.png)

Templates support up to 32 nodes and eight container levels. Combine `row`, `column`, `text`, `bind`, `checkbox`, and `button`. Bindings and checkboxes can reference `{item.text}`, `{item.id}`, and `{item.done}`. Built-in actions are `toggle`, `up`, `down`, and `remove`. Typed collections can also expose [Rust row commands](#typed-row-actions). The legacy `checklist tasks query` form supplies a checkbox and a remove button.

`@tasks:up:3` swaps ID 3 with its previous visible neighbor. Hidden items stay in place. A template must expose an action before the host can invoke it. A checkbox exposes `toggle`. The desktop identifies controls by list key, task ID, and action.

### Large lists and scrolling

```sh
./rattle-native demo-scroll                         # Press Shift+Tab to jump to the last row
RTN_RENDERER=vello ./rattle-native demo-scroll
./rattle-native bench-scroll                        # Cairo, Vello without caching, Vello with caching
./rattle-native bench-scroll cairo                  # CPU measurements only, no Vulkan adapter required
```

These commands use Python 3 to create isolated temporary snapshots for the Todo example. Closing the demo discards its edits. For persistent data, use `RTN_LIST_LIMIT=10000 ./rattle-native run examples/todo.rsh --data-dir out/my-tasks` and reuse those settings when reopening the list. The limit accepts 1–10,000 and applies to loading, hot reload, and insertion. A snapshot above the limit stays untouched. Rust hosts can use `Runtime::load_with_list_limit(bundle, Some(dir), 10_000)` or pass `None` for in-memory storage.

For more than 64 matching rows, [desktop layout](src/desktop/layout.rs) measures the first card and uses its height plus the configured gap as a fixed stride. It mounts visible rows, three extra rows on either side, the first and last rows, and keyboard focus with its neighbors. Spacers preserve the scroll extent. This works best for single-line cells and fixed nested templates. Variable row heights are unsupported in this mode.

`list.row(index)` expands a row on demand. Unchanged rows retain their `Arc<ListRow>` across reordering and filtering. `list.rows()` expands all matching rows. Data and cached row memory can grow with list size. Vello caches whole shaped outlines by text, font, layout context, dimensions, alignment, and ellipsis settings. The cache holds up to 256 runs and 65,536 path elements. Scrolling and color changes can reuse paths. A scale change clears the cache.

#### Scrolling benchmarks

The [benchmark](bench/scroll.py) uses a 560 × 610 offscreen target. It checks the beginning, end, and middle, warms up for 10 frames, and measures 120 frames moving down 42 logical pixels each. Timing includes synchronization, layout, recording, and drawing. GPU timing waits for queue completion. It excludes loading, initialization, presentation, filtering, and saving.

The following [baseline](bench/scroll-samples.csv) used the same Linux host as the replay measurements. Each column reports the median of five independent processes per configuration with rotating backend order.

| Backend | 1,000 rows p50 / p95 (ms) | 10,000 rows p50 / p95 (ms) | 10,000 rows peak RSS (MiB) |
| --- | ---: | ---: | ---: |
| Cairo | 1.695 / 2.889 | 1.619 / 2.069 | 23.1 |
| Vello without outline caching | 2.335 / 3.725 | 2.544 / 4.114 | 60.6 |
| Vello with outline caching | 2.140 / 3.523 | 2.116 / 3.588 | 63.9 |

Both sizes peaked at 128 layout nodes. Each steady scrolling frame created at most four text layouts. Outline lookups hit the cache 4,976 times out of 5,057. Results depend on template, fonts, and viewport.

![Vello showing keyboard focus on the last control of task 10,000](docs/scroll-10000.png)

### Incremental updates and search

[Task snapshots](src/tasks.rs) share immutable pages of 64 rows. A toggle or append copies the page table and the affected page. A swap touches at most two pages. Removing an item can shift all subsequent rows. The runtime maintains completion counts and updates each [list view](src/list.rs) by source position and stable ID. Only changed row content needs a new template expansion.

Filtered views index lowercase UTF-8 text by overlapping three-byte sequences. A selective search starts with the smallest posting list, verifies each candidate with substring matching, and restores source order. Short or common queries scan cached lowercase text. Clearing a filter restores every row in the current display order. Index construction adds load time and memory per filtered view. The index lives in memory.

### Local storage

Declare `persist tasks todo` after the list declaration and before the first screen node. Use one `persist` declaration for a single list or one [application model](#application-models) for related collections. For typed records, see [SQLite-backed collections](#sqlite-backed-collections). The second argument names a storage namespace of 1–64 ASCII letters, digits, underscores, or hyphens. Programs using the same namespace and signal name share the same data.

- `./rattle-native run examples/todo.rsh` uses `$XDG_DATA_HOME/rsh/todo/tasks.rshdata`, falling back to `~/.local/share/rsh/todo/tasks.rshdata` if the environment variable is missing or relative.
- The plaintext snapshot stores IDs, text, order, completion flags, and the highest ID issued. Drafts and search terms stay in memory. Only one process can hold the list lock at a time.
- The loader checks the format, length, count, and IDs. Invalid files stay untouched. The [writer](src/storage.rs) writes a complete temporary snapshot in the same directory, flushes it, syncs its contents, and renames it over the destination.
- `inspect` and `Runtime::load` default to memory. Use `--data-dir DIR` or `Runtime::load_in(bundle, dir)` to enable storage for a program with `persist`.

```sh
data=$(mktemp -d)
./rattle-native inspect examples/todo.rsh --data-dir "$data" '@draft=Buy milk' @add @tasks:toggle:1
./rattle-native inspect examples/todo.rsh --data-dir "$data"
```

**Synchronous saving is the default.** A failed write cancels the edit and preserves the previous draft, rows, and pending notifications. For plain lists, enable background saving to publish changes before disk I/O finishes.

```sh
RTN_SAVE_MODE=background RTN_LIST_LIMIT=10000 ./rattle-native run examples/todo.rsh --data-dir out/my-tasks
RTN_SAVE_MODE=background ./rattle-native dev examples/todo.rsh --data-dir out/dev-data
```

A single writer keeps one snapshot in progress and at most one pending snapshot. A newer pending snapshot includes all earlier edits and replaces the older pending one. On failure, the window shows **Unsaved changes**. Fix the storage problem and press Ctrl+S to retry. A later list edit also queues the latest state. Closing the window waits for the writer and keeps the window open on failure. A crash or forced exit can lose unflushed edits. `inspect` always saves synchronously.

Rust hosts can call `Runtime::load_with_options(bundle, Some(dir), limit, SaveMode::Background)`. Check `ui.save_status()` for `Saved`, `Pending`, or `Failed`. Call `ui.flush_saves()?` before releasing the runtime to handle errors and retry an earlier failure. Dropping the runtime joins the worker but cannot return a write error.

### List operation benchmarks

Run `./rattle-native bench-data` with Python 3. The [driver](bench/data.py) creates isolated 1,000- and 10,000-row snapshots. The [Rust benchmark](bench/data.rs) runs five warmups and 50 measured cycles. Each cycle toggles a middle item, searches for `ITEM 00042`, clears the filter, removes the last item, and adds a replacement. Removal and draft entry are outside the reported timings. The benchmark flushes and reopens persistent lists to check the last ID.

The table shows median runtime call latency in **microseconds** for 10,000 rows on the Linux host above. These are individual local runs with variable system load. [Before](bench/data-before.csv) and [after](bench/data-after.csv) include p95 and the smaller dataset.

| Mode | Toggle | Add | Selective search | Clear filter |
| --- | ---: | ---: | ---: | ---: |
| In memory, before | 1,413.219 | 1,568.050 | 1,161.344 | 575.021 |
| In memory, after | 2.785 | 2.495 | 2.775 | 0.130 |
| Synchronous, before | 2,816.768 | 3,087.978 | 1,458.283 | 721.397 |
| Synchronous, after | 327.094 | 326.002 | 4.669 | 0.141 |
| Background, after | 4.409 | 3.216 | 4.488 | 0.190 |

These timings exclude rendering, startup, and index construction. Synchronous mutations include a disk write. Background mutations measure publication and queuing. The final flush waited another 522 µs in the 10,000-row run. Actual write times depend on the filesystem and how many snapshots the worker combines.

### RSH5 and RSH4 bundles

Unstyled programs that use `list` or `persist` without host commands or typed collections emit `RSH5`. The optional `P tasks todo` record identifies the persisted list. Each `N U tasks query` record is followed by `W` template records. Use `-` for no filter. Rust hosts can call `ui.list_view(slot)?.rows()` and `ui.list_action(slot, id, action)`.

Programs using only strings or legacy checklists on top of numeric features emit `RSH4`. It extends RSH3 with `Q name "initial value"`, `J name`, `N I` input fields, `N H` checklists, and the `clear` and `push` actions. Q and J occupy schedule rows. The compiler and loader reject references to these types in arithmetic.

Each `list` or `checklist` is one leaf in the compiled tree. The tree proof covers the leaf's position and content ID. Rust handles list internals, search, and interaction, which are covered by tests.

## Signals, computed values, and effects

Click **+ 25 min** three times in [Focus log](examples/focus.rsh) to reach 75 minutes. Each update reuses the existing nodes and keys.

![Focus log showing 75 minutes](docs/focus.png)

```text
title Focus log
signal sessions = 0
computed minutes = sessions * 25
computed hours = minutes / 60
computed rest = minutes % 60
effect hours

text Focus minutes
value minutes
bind {hours} h {rest} min  •  Sessions logged  {sessions}
row
  key log button add sessions 1 + 25 min
  key reset button set sessions 0 Reset
end
```

- `signal sessions = 0` declares a writable signed 64-bit integer. Use `add` for a relative change and `set` to replace the value.
- `computed minutes = sessions * 25` declares a read-only value. Write two operands and one operator separated by spaces. Operands can be integers, numeric signals, or computed values. The operators are `+`, `-`, `*`, `/`, and `%`. Integer division truncates toward zero. Split longer expressions into multiple declarations. Forward references are allowed.
- `value minutes` displays a large number. `bind` substitutes one or more `{name}` references with live numbers or strings. `text` displays its contents literally.
- `effect hours` emits the initial value and subsequent changes after each batch. Logging 25, 50, and 75 minutes and resetting prints `effect hours = 0`, `effect hours = 1`, then `effect hours = 0`. The host handles notifications without executing scripts.

Place declarations before screen nodes. Add `states N` after the title to share signals across screens. Starting with reactive declarations after the title implies a single screen. A program can have 128 signals and computed values combined. Names start with an ASCII letter or underscore, continue with letters, digits, or underscores, and have a 64-character limit. Each value can be subscribed to once.

### Updates and errors

The [Rattle compiler](compiler/src/reactive.rt) schedules dependencies, evaluates initial values, and rejects cycles, unknown references, and writes to computed values. The [Rust engine](src/reactive.rs) scans in dependency order and evaluates each affected expression at most once per batch. It refreshes bindings whose dependencies changed. The desktop then determines [layout and paint work](#incremental-layout-and-repainting).

Read numbers with `Runtime::value(name)`. Write multiple numeric signals with `ui.set_many(&[("sessions", 4)])`. The last assignment wins. Invalid writes, overflow, or division by zero cancel the batch and preserve values, the screen, and queued notifications. The desktop displays the error. `inspect` exits with a nonzero status.

Drain numeric and string subscriptions with `ui.take_effects()` and `ui.take_text_effects()` after loading and each update. Each record contains `name`, `previous`, and `value`. The initial `previous` is `None`. Notifications within each type follow declaration order.

### RSH3 bundles

Numeric reactive programs use RSH3, which adds records to the RSH2 screens and transitions.

| Record | Meaning |
| --- | --- |
| `G sessions 0` | Writable value and initial value |
| `D minutes @1 * 25` | Multiply row 1 by 25 and store the result in a new row. G and D rows start at 1. |
| `F hours` | Subscribe to changes in hours |
| `N D minutes`, `N L {hours} h` | Numeric and text bindings with stable content IDs |
| `A 0 4 add sessions 1` | Slot 4 on screen 0 triggers a write. Each button has exactly one A or E record. |

The [schedule checker](schedule/src/lib.rt), [AnTT specification](schedule/specs/Lib.antt), and [loop invariants](schedule/proofs/Invariants.antt) establish that both operand references in an accepted schedule point to earlier definitions. Zero denotes a constant in the checker. Rust validates references again. Tests cover name resolution, serialization, evaluation, notifications, and repainting.

## Writing a screen

```text
title Studio tally
states 9
text Sketches finished
value
button next + Add sketch
button prev − Undo sketch
button 0 Reset
at 8 text Daily goal reached!
```

- The first two lines give the title and number of states. States start at 0. Empty lines and lines starting with `#` are ignored.
- `text LABEL` displays a label. A bare `value` shows the current state number and progress.
- `button TARGET LABEL` moves to another state. `next` and `prev` stop at the boundaries. A number names a specific state.
- `row` and `column` open horizontal and vertical containers. `end` closes the nearest container. These declarations determine nesting independently of indentation.
- `at N` selects state N. Children inherit their parent's scope and cannot select a state in which the parent is absent.
- `key NAME` assigns an identity. Use ASCII letters, digits, underscores, and hyphens. Keys must be unique across the tree in a state. A key can change position, parent, label, or button action across states while keeping its widget type. Each unkeyed declaration gets an implicit key.
- Write prefixes in the order `at N key NAME`. For example, `at 0 key save button 1 Save` and `at 1 key save button 0 Undo` change the label and action of the same button. `inspect` accepts `@save` or a zero-based preorder slot. Containers and labels each occupy a slot.

Native source files use UTF-8, up to 64 KiB per file and 512 bytes per trimmed line. Programs support 1–128 states, 1–64 nodes per screen, and 16 levels of container nesting. Bundles are limited to 4 MiB. Multiline input and arbitrary signal-driven widget insertion are unsupported. The TSX frontend supports [named screens](#named-screens-and-navigation) with static destinations.

## RSH2 tree updates

The [rtnc compiler](compiler/src/main.rt) reads stdin and writes a complete bundle to stdout on success. Programs without reactive or style declarations start with `RSH2 STATE_COUNT TITLE`. Rust can also read the older flat PSH1 and RSH1 formats, including `./rattle-native run out/counter.pshb`.

| Record | Meaning |
| --- | --- |
| `K 4 card` | Name numeric key 4 `card`. Numeric keys are local to a bundle. |
| `N R`, `N C`, `N T LABEL`, `N V NUMBER`, `N B LABEL` | Shared immutable content pool with zero-based IDs |
| `S 1:0:0 2:1:1` | Preorder screen snapshot. Each entry is `key:parent:content`. Parent 0 is the implicit root. |
| `E 0 5 1 ...` | Slot 5 on screen 0 transitions to screen 1 using the following patch. |

The [tree diff](diff/src/lib.rt) emits one instruction for each position in target preorder. All instructions read the same old tree, so nodes can trade places. Keys missing from the target disappear.

| Instruction | Replay |
| --- | --- |
| `.` | Reuse the node at this position with the same key, parent, and content |
| `M4:8` | Find key 4 in the old tree, retain its content, and move it under parent 8 at the current position |
| `P6:4:8` | Insert or update key 6 under parent 4 with content ID 8 |

In the [board example](examples/board.rsh), **Finish** moves `card` from `work` to `done`. The `task` stays inside `card`. The `toggle` button moves from slot 5 to 8 and changes its label to **Reopen**. The desktop identifies it by key. Moving a subtree can take multiple instructions.

## Verification boundaries

The [AnTT specification](diff/specs/Lib.antt), [inductive proof](diff/proofs/Lib.antt), and [loop invariants](diff/proofs/Invariants.antt) constrain Rattle's `tree` function. For any two preorder record sequences, the instructions must equal the specification's `treePlan`. Replaying the full patch must recover the target, including the ordered keys and content IDs of each parent's immediate children.

```text
ops = tree(old, new)
replay(old, 0, ops) = new
∀ p, children(p, replay(old, 0, ops)) = children(p, new)
```

Here `replay` and `children` are mathematical models. The proof covers records and ordered parent-child relationships. Runtime checks and tests cover tree validity, parsing, serialization, Rust implementation details, events, and drawing. Rattle's `#[total]` depends on its [machine model and resource assumptions](https://github.com/relationalproof/rattle/blob/5584ef617bb750a2ec46247d2822e75f1314264c/rattle/docs/THREAT_MODEL.md). Use trusted local inputs. This prototype has no sandbox.

The [Rust loader](src/lib.rs) checks keys, widget types, parents, and depth. It rejects cycles, leaf parents, and reentry into closed subtrees. It checks for a single action per button, independently replays every patch, and checks the result against the target snapshot and update rules. Only validated programs open windows. The runtime discards snapshots for other states. Since the snapshots and instructions share a source, these checks cannot authenticate the bundle.

Tree key lookup uses a linear scan. Given M old nodes and N target nodes, generation and replay each take O(M × N) time in the worst case. Instructions occupy O(N) space. This motivates the 64-node limit per compiled screen.

## Tests and performance

Run `nice -n 15 ./tests/conformance/run.sh --regression` on x86-64 Linux for the [headless Rust and Rattle regression suite](format/README.md#reproduce). It compares bundle replay, paging, edits, WAL recovery and receipt cleanup on synthetic data without running benchmarks. The first output directory contains `results.txt` with the paths to the individual runs.

[GitHub Actions](.github/workflows/headless.yml) runs source checks and the full headless suite on pushes and pull requests. The regression job verifies the [Linux CI preview toolchain](https://github.com/RattleNative/rattle-native/releases/tag/ci-rattle-3237c1496bb7-1) by SHA-256 before extraction and also runs the compiler-dependent Rust and TSX tests. Local builds keep using your own Rattle checkout.

```sh
cargo test --locked --no-default-features
./rattle-native test
npm test
cargo test --locked --lib
cargo test --locked --features gpu --lib -- --include-ignored
./rattle-native bench-data
./rattle-native bench-scroll
./rattle-native bench-render
./rattle-native bench
```

`./rattle-native test` builds the Rattle compiler through Bazel and runs the Rust integration tests marked ignored. Coverage includes screen transitions, reparenting, identical labels, malformed inputs, backward compatibility, 32 tree permutations, and 128 generated states. Reactive tests cover 1,000 consecutive updates, long chains, diamonds, batches, cross-screen bindings, notification order, and rollback.

`npm test` type-checks the TSX examples and compares the bundles that tsgo and tsrs produce for seven examples against their handwritten DSL equivalents. It compares the generated declaration file with the Rust registry and checks typed commands with both engines. It also tests nested imports, cross-file diagnostics, Tailwind styles, row actions, persistence, and recovery after invalid edits.

[Host tests](tests/host.rs) cover command registration, invalid bundles, concurrent edits, navigation, hot reload, and handler failures. Text and list tests cover UTF-8 limits, field synchronization, Enter submission, stable IDs, capacity, row reuse, filtered moves, indexed Unicode queries, page boundaries, reopening snapshots, background failure recovery, and CLI actions. Desktop tests check focus, hit testing, scaling, clipping, virtual rows, and pixel comparisons. Hardware GPU tests require a Vulkan adapter.

### Flat diff benchmark

`./rattle-native bench` writes `out/measurements.csv`. The [benchmark](bench/measure.rs) calls the original flat `diff` directly using identical inputs and acceptance criteria in Rust and Rattle. It bypasses the UI limit and tests 1,000, 10,000, and 100,000 IDs. Each result is the median of 20 batch averages. Timing includes output allocation and release. Bytes refer to output vector capacity times element size. This benchmark excludes RSH2 tree updates, peak process memory, rendering, and interaction latency.

The [480 batch results](bench/samples.csv) were collected on an AMD Ryzen AI Max+ 395 running Linux x86-64 with Rattle `3237c1496` at O3 and rustc 1.99.1 at `-O`. Other workloads were active and CPU affinity was unrestricted.

| Operation on 100,000 IDs | Positions written | Rust | Rattle |
| --- | ---: | ---: | ---: |
| Replace one | 1 | 89.2 µs | 142.8 µs |
| Insert in the middle | 50,001 | 87.9 µs | 129.6 µs |
| Delete in the middle | 49,999 | 101.3 µs | 125.7 µs |
| Reverse | 100,000 | 88.9 µs | 111.7 µs |

Both output vectors had a capacity of 1 MiB in every case. Even one change produces an instruction per position. Rattle took longer in all four cases. The compiler pays this cost at build time. A possible optimization is to encode consecutive unchanged positions as ranges while preserving the replay theorem.

## License

Rattle Native is licensed under the [Apache License, Version 2.0](LICENSE).
