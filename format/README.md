# Bundle contracts and optional Rattle window

[English (US)](README.md) · [Español](es.md) · [日本語](ja.md) · [한국어](ko.md) · [简体中文](zh-cn.md) · [繁體中文](zh-tw.md)

R3 supports resizable Linux windows, keyboard focus, resolved styles, single-line forms and in-memory task lists. Rust remains the default. The [Rattle loader](../runtime/rattle/src/bundle.rt) accepts a bundle on standard input. The [state machine](../runtime/rattle/src/state.rt) starts in state 0 and accepts zero-based button slots.

## Records in file order

UTF-8 input is limited to 4 MiB. The compiler emits one record per line, with one ASCII space between fields. Titles and labels occupy the remainder of the line, preserve internal spaces, and must have nonblank content and at most 512 UTF-8 bytes. Numbers are unsigned decimal integers fitting in u32.

| Record | Meaning |
| --- | --- |
| `version count title` | RSH2, RSH4, RSH5, RSH6 or RSH16. Each version supports only the records listed here. The state count is 1–128. |
| `Q name "text"`, `G name 0` or `G name 1` | RSH4, RSH5, RSH6 and RSH16. Up to 128 unique signals, before names and styles. A definition occupies at most 512 bytes. |
| `J name` | RSH5 or RSH6 (software adapter only for RSH6) empty task list. Shares the signal namespace and the 128-signal limit. |
| `Y selector property=value …` | RSH6 and RSH16, before names and nodes. The shared [style validator](../compiler/src/style.rt) checks the rule and resolves named overrides. |
| `K key name` | Optional names before the node pool. Each key must appear in a snapshot. Both names and named keys are unique. Names are up to 512 bytes, with nonempty dot-separated ASCII segments containing letters, digits, underscores or hyphens. |
| `N R`, `N C`, `N T text`, `N V number`, `N B label` | Row, column, text, state value or button. Pool indices start at 0 in declaration order. At most 64 × count nodes. |
| `N I name placeholder`, `N L template` | Single-line input bound to a text signal and a label containing one or more `{name}` references. Available from RSH4 within the supported versions. |
| `N X name label` | RSH16 checkbox bound to a numeric flag. Toggling changes 0 to 1 or 1 to 0. |
| `N U name filter` | RSH5 or RSH6 (software adapter only for RSH6) view of a list. The filter is a text signal or a dash for no filter. |
| `W …` | Row template immediately after its list node. R opens the row, C opens a label column, and E closes a group. T is literal text, L is a binding, X is a checkbox, and B declares a row button. |
| `S key:parent:index …` | Exactly one snapshot per state in order, each with 1–64 nodes in preorder. Parent 0 is the root. Other parents must be open containers, with at most 16 nested containers. Keys are nonzero, unique in a snapshot and stable in kind across states. Every index must exist. Each visible V must equal the state number. |
| `E from slot to op …` | Every visible button has exactly one navigation edge or action (clear or push) per state. Both states must exist. No other slot may have an edge. Edge order is immaterial. |
| `A from slot clear name` | A button clears the text signal and updates all its bindings. Checkboxes toggle directly without an edge. |
| `A from slot push name draft` | RSH5 or RSH6 (software adapter only for RSH6) button that appends the trimmed draft to the named list. |

A patch contains one operation per destination slot. A dot keeps the original row at that slot. `Pkey:parent:index` writes a row. `Mkey:parent` moves the original keyed row and preserves its payload. Every move reads the same old tree. An unchanged row at the same slot requires a dot. The new length equals the operation count, so a shorter patch drops the old suffix. Replay must match the destination snapshot exactly, including keys and pool indices. A Put cannot replace a Keep or a Move that would reuse the same key and payload. All edges are checked before the initial frame. Each subsequent click replays the validated patch against the mounted rows.

## Coverage and failure behavior

| Capability | Rust | Rattle R3 subset |
| --- | --- | --- |
| Flat navigation, named keys, containers, Keep, Put and Move | Default runtime | Headless replay and optional window |
| Desktop | Production layout and rendering paths | Resizable, pointer clicks, keyboard focus and vertical scrolling |
| Forms | Existing controls | Text, composition, checkboxes, labels and clear actions |
| Plain lists | Existing task API | RSH5 push, filter, toggle, move, remove, counts, stable IDs and virtualized layout |
| Styled lists | Existing task API | RSH6 in the software adapter only. Headless replay and the Cairo window still require RSH5 for lists. |
| RSH24 Book table | SQLite paging and editing | Separate [headless test](#read-only-sqlite-paging-experiment), [native viewer](#optional-native-book-table), [software viewer](#software-book-table), and [editing](#single-cell-edits-on-a-test-copy) with [batch history](#paste-undo-and-redo) |
| Other versions, derived expressions, typed collections, host commands and storage | Existing application paths | Unsupported |

The adapter exits with code 2 and emits no initial frame on load failure. The diagnostic starts with `invalid:` for malformed supported records or `unsupported:` for features outside the subset. An unsupported diagnostic makes no claim about the rest of the input. An invalid click stops replay before the next frame. There is no fallback to Rust.

## Style and input support

The compiler resolves tokens before writing the bundle. A named rule such as `@add` overrides individual properties on top of the base rule. Unsupported properties stop loading.

| Selector | Supported properties |
| --- | --- |
| canvas, marker | bg |
| title | color, weight, size |
| text, value, button | bg, color, weight, size, radius |
| row | gap |
| column | padding, gap, bg, radius |

Tab and Shift+Tab cycle through mounted controls in snapshot order. Enter, keypad Enter and Space activate the focused key. Escape cancels pending composition or clears focus. Focus follows a button across moves and clears if it disappears. Resizing rebuilds the backing surface and hit rectangles. The window starts at 600 × 420, requests at least 380 × 420, and limits its backing store to 16,777,216 pixels. Tests cover 400 × 420, 600 × 420 and 800 × 520 at scale one.

### Single-line editing

[Mirror](../examples/mirror.rsh) shares one signal between two inputs. The [reading log](../tests/conformance/form.rsh) adds a checkbox and a scrollable form. Tab places the caret at the end of a field. Left, Right, Home, End, Backspace and Delete use UTF-8 byte offsets with Pango cursor boundaries. Committed values are limited to 512 UTF-8 bytes and cannot contain control characters. An invalid edit preserves the previous value. Preedit is underlined only in the active input. The host reports a caret rectangle to SDL and leaves candidate UI to the input method. Multiline editing and persistence remain outside this subset.

Click to place the caret or drag to select. Hold Shift while clicking or using Left, Right, Home or End to extend the selection. Ctrl+A selects all. Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste through the SDL clipboard. A cut deletes text only after a successful copy. Empty, multiline or oversized pastes preserve the selection and its contents. During composition the editor ignores clipboard shortcuts and previews the replacement until confirmation. Canceling restores the selection.

Wheel and Page Up/Down scroll the content under a fixed title. Tab brings off-screen controls into view. The window omits field contents from its log unless `--trace-fields` is explicitly supplied. Use that flag only for test data.

## In-memory lists

The [Studio checklist](../tests/conformance/tasks.tsx) uses a text filter. The [reading queue](../examples/queue.rsh) uses a label column and no filter. The default limit is 128 tasks per list. A successful push trims and clears the draft, assigns a new ID and appends an open task. A blank draft or a full list leaves the draft and rows intact. IDs increase across lists and survive filtering and reordering. Removing a task never frees its ID for reuse.

Filter text is trimmed and matched as a lowercase Unicode substring. Moving a row swaps it with the adjacent visible row, leaving hidden records in place. Open and completed counts always include hidden rows. Checkbox edits change completion. Text renaming, persistence and host commands are outside this subset. The window cancels a click if a different task takes its place before release.

The template is one row with a leading label, checkbox or column of up to four labels, followed by at most three buttons. Bindings may reference `item.text`, `item.id` and `item.done`. The headless adapters accept `slot:id:action` and emit D records for visible tasks and W records for rendered cells. The tests check row IDs against independent expectations and compare field values and rendered cell contents with Rust.

Row buttons accept `up`, `down`, `toggle`, `remove`. An action must appear in the template. Static labels can reference `{name.open}` and `{name.done}`. Use the evidence directory from the reproduction steps below as `run`.

```sh
"$run/replay" draft=Map 2 draft=日記 2 query=map 7:1:toggle 5 < "$run/tasks.rshb"
```

## Virtual lists

The optional Rattle adapters accept `--list-limit=N` from 1 to 10,000 and repeated `--prime=ACTION` arguments before the first frame. Use synthetic data only. Command arguments can be visible to other processes. The [demo](../tests/conformance/virtual.py) replays 10,000 ordinary drafts and pushes against the existing tasks bundle. Set `run` to the conformance directory printed by `run.sh`.

Each fixed-height list reserves its full scroll extent. Layout builds only rows intersecting the content viewport below the title, including partially visible rows. Tab resolves the logical position of a control even when its row is off screen. All task text, lowercase search strings and ID positions remain in memory. A changed query scans the list once and caches matching positions. Scrolling reuses that result. Removal can still update a suffix of the source.

`--trace-viewport` prints the list slot, match count, scroll offset, maximum scroll, number of constructed cells and visible `id:y` pairs. `--full` constructs every matching row and repaints the entire window. The tests check the IDs and coordinates against an independent scan and compare each capture with the full run. Evidence includes `virtual.json` and per-window `viewport.json` files. Counts describe layout work only. They do not measure elapsed time or resident memory.

```sh
./runtime/rattle/build.sh
python3 -I tests/conformance/virtual.py "$run" --demo
```

## Read-only SQLite paging experiment

Run `nice -n 15 ./tests/conformance/paged.sh` on x86-64 Linux with the tools below, SQLite development files, FTS5 trigram support and the offline Cargo dependencies for the `sqlite` feature. The script creates an isolated `out/paged.*` directory and compiles [one TSX fixture](../tests/conformance/paged.tsx) once. Rust creates the schema and builds the index. Python inserts 100,000 synthetic rows with IDs in a different order from source positions. Both readers use the same bundle and database. The [driver](../tests/conformance/paged.py) independently checks counts, scroll offsets, index use, IDs, titles and authors. Inspect `results.txt`, `*.expected`, `*.rust`, `*.rattle`, `*.cache` and `versions.txt`.

The [Rattle cache](../runtime/rattle/paging/src/cache.rt) retains up to three viewports and stages one replacement block before swapping. Eight visible rows allow 24 committed rows. This limit excludes temporary rows, SQLite buffers and process memory. Changing the filter resets the offset in the headless test, which has no selected row. A failed refill or a changed database version stops replay before the next frame. The [SQLite reader](../runtime/rattle/paging/sqlite.rt) uses a read-only C connection. It seeks by position for unfiltered pages and binds a quoted phrase for eligible indexed queries. Short terms and missing, incompatible or invalidated indexes use a synchronous Unicode scan. The test supplies the writer's index format. It does not establish Unicode equivalence across toolchains.

By default, the headless adapter accepts the fixture's read-only RSH24 Book table with 1–32 visible rows. The regular loader, window and defaults are unchanged. The pure cache test runs under Bazel. The standalone SQLite image uses `--unproved`.

## Software Book table

Follow [Paged books with ScrollArea](../README.md#paged-books-with-scrollarea) to build and launch this optional Linux experiment. The wrapper in [Library explorer](../examples/book-grid.tsx) accepts `flex-1` or no class. It passes the key through to the existing paged table. The test compares the entire RSH24 bundle with [the unwrapped fixture](../tests/conformance/editable.tsx). Fixed heights and duplicate keys are rejected.

[Study log](../examples/session-grid.tsx) runs in the [same software window](../README.md#keyboard-navigation-in-a-paged-table). Both TSX examples use generated collection types from [the bindings](../tsx/commands.d.ts). The [Rattle loader](../runtime/rattle/paging/model.rt) reads the row schema directly from RSH24. The [model tests](../tests/conformance/software_model.py) also compile a custom Location record from the DSL without a TypeScript registration.

The accepted layout is one persisted collection, an initially empty search input, an editable paged table with initial selection zero, and a count label ending in the count binding. Use direct fields and at least one editable column. The loader rejects joins, projections, computed sort directions, extra controls and conflicting bindings. Bundles are limited to 4,096 bytes. The collection can have up to 16 string or signed integer fields including a required numeric `id`. The ID is always read-only. The physical column names and types must match the Rust store signature. The table definition supplies the initial display order. Every stored text field contributes to search, including hidden fields.

The [Rattle producer](../runtime/rattle/paging/software.rt) handles both example schemas and the [nine-column Project tracker fixture](../tests/conformance/portfolio.py). It uses the existing SQLite FFI build with `--unproved`. Rattle owns queries, transactions, input and damage tracking. The Rust presenter draws the command stream and handles SDL input. The regular desktop and general software loader keep their existing defaults.

- Each session edits a new SQLite backup. The existing cache holds up to three pages and emits only the visible rows. Search uses the existing trigram index for normalized queries of at least three characters.
- Wheel events over the body scroll rows. Arrow keys move the focused cell. Home and End visit the first and last rows. Page Up and Page Down move by `visibleRows`. The selection follows the row ID across cache refills. Scrolling it out of view clears cell focus.
- Tab and Shift+Tab switch between search and the first visible cell. Enter opens an editable cell. Text fields keep their cursor keys. During an edit, Enter validates and saves synchronously and Esc cancels. Switching workspaces preserves the draft. Closing the window discards any unsaved draft.
- A direct displayed field can supply the initial order, for example `orderBy="minutes" direction="desc"`. Clicking a header cycles ascending, descending and source order. Sorting applies to the whole filtered query. Ties keep ascending source position. A new sort starts at the top and reveals the selected ID if present. A failed refill preserves the previous order and page.
- Drag a header divider to adjust its neighbors. The minimum width is 60 logical pixels. Window resizing scales the boundaries. A new window uses the declared column weights.
- Click **−** in a header at least 100 logical pixels wide or use Ctrl+H on the focused column to hide it. **Show all** and Ctrl+Shift+H bring back hidden columns while preserving the order of visible fields. Visibility changes reset widths and cancel ranges. Hiding a field removes only its own sort key, pin and filter. The last column stays visible.
- [Reorder or pin fields](../README.md#reordering-and-pinning-columns) with a header drag, Ctrl+Left, Ctrl+Right or Ctrl+P. The first three positions can hold pinned fields. Dragging across the pinned boundary cancels the move. Moving a column clears the range and preserves focus by field key. Hiding a pinned field releases its pin. Layout changes stay outside database history.
- The window fits one complete column per 140 logical pixels of table width, with space for at least four. The pinned prefix stays in place. The horizontal scrollbar, Shift+wheel and horizontal wheel events move the remaining columns. A manual horizontal scroll clears focus if the focused cell leaves the viewport. Arrow navigation and resize reveal the focused column. On wide tables, dragged widths follow viewport positions until a layout change resets them.
- Each table frame declares `table fit` or `table scroll` before the first drawing command. Only the latter opts into horizontal wheel routing. The presenter budgets for up to 32 rows of 16 fields, their backgrounds, headers and controls. The bundle and SQLite formats are unchanged.
- Drag between visible cells or hold Shift with arrows, Page Up, Page Down, Home or End to select across pages. Ctrl+A selects all matching rows and displayed columns. Vertical wheel scrolling that displaces either endpoint clears focus. The grid keeps the anchor ID and position in the filtered order. It checks the database version and both endpoint IDs when reading a separate snapshot for copy or cross-page paste.
- In a focused grid, Ctrl+C requests a UTF-8 TSV copy with tabs between displayed values and LF after each row. Read-only fields are included. Hidden columns are omitted. The producer sends a single `clipboard N` line, exactly N payload bytes and a framing LF before the next frame. Only a user copy request allows the host to consume this reply. A rejected copy sends zero bytes and preserves the clipboard. Temporary reads are bounded to 1,024 rows and the payload to 1 MiB.
- Ctrl+V reads tab-separated fields and rows separated by LF or CRLF. An explicit selection requires an exact match for its row count (up to 32) and visible editable column count. From a single focused cell the rectangle may extend right and down within the page. Both modes skip read-only and hidden columns. The first invalid cell is marked in red when visible. The status bar identifies it even when offscreen.
- The [demo launchers](../tests/conformance/book-demo.sh) opt into [saved layouts](../README.md#saving-a-layout-and-combining-filters) with `--layout-dir`. The producer alone has no preference path by default. Each collection uses one versioned file, bounded to 4,096 bytes. The loader checks the original field keys and types, uniqueness, pin count and divider bounds before applying anything. An incompatible file stays untouched until Ctrl+Shift+R. Successful changes sync a temporary file in the fresh session directory and rename it over the saved file. Concurrent windows use the last successful write. Set `RTN_TABLE_LAYOUT_DIR` to an existing directory on the same filesystem to isolate test windows.
- Shift+click or Ctrl+Shift+S cycles secondary keys. Only validated column identifiers and directions enter SQL. Source position breaks ties. Ctrl+click or Ctrl+F opens a separate filter draft in the search field. Enter applies the condition. Ctrl+Shift+F clears column filters outside text editors. Empty results can still be filtered from the headers.
- Column conditions use AND. Before applying the first numeric filter on a read-only connection, the reader checks IDs and field values across the snapshot. This prevents a numeric condition from hiding malformed data. A failed field check keeps the original streaming checks. A canceled scan cannot certify an incomplete snapshot. Writable sessions keep streaming comparisons for edits and history replay.
- On a validated snapshot, SQLite compares signed 64-bit values using bound parameters for counts, selection ranks and page reads. Eligible global queries still use FTS5. Rattle checks literal Unicode substrings on the remaining candidates. When only column text checks remain, counts and ranks read just IDs and the text fields they need. A changed filter or sort rebuilds the cache before publishing it. A count can still scan every candidate.
- The demo launchers pass `--async-queries` before `--live`. The [query controller](../runtime/rattle/paging/queries.rt) sends one replaceable request to the [search worker](../runtime/rattle/paging/filter.rt) on a read-only connection to the session copy. Global text edits wait for 120 ms of quiet. Enter clears the remaining delay on the current queued search. It leaves an active scan or an unread result intact. Finish IME composition before submitting. Sort and filter changes run immediately. SQLite checks for superseded work every 256 virtual machine instructions. Only the current generation can install a complete page after the UI checks its own snapshot. Hiding a sorted or filtered column also waits for the new page before saving the layout.
- For a nonempty global search in source order with no selection or column filters, the worker can reuse the count to fill the first block. A literal scan keeps its first matches and still validates every candidate. With FTS5, the worker merges the ascending matching IDs with the IDs in the first two blocks of source positions. It also retains up to one block of matching IDs from anywhere. If the entire result fits or the prefix supplies a full block, the reader loads those IDs in position order. Otherwise an ordered join takes a second pass through FTS5. The temporary ID lists are bounded by the viewport size. All paths check the snapshot and validate the complete block before publication.
- During a query the producer emits `query-pending` after the table layout and omits `paste-target`. Only a pending frame allows the host to send `poll`. A `waiting` reply leaves the existing surface untouched. Esc cancels pending work outside a filter draft or composition. On failure the old page stays visible and the search field returns to its committed text. Closing the input pipe cancels work and joins the reader. The first page, writes and history replay remain synchronous. Omit the flag for synchronous replay.
- On Linux the [software window](../runtime/rattle/platform/wake.rs) passes a private socket to its child. An async table writes `!` before the initial frame and `+` after publishing a reply. A relay wakes SDL so the host can poll immediately. The socket carries no rows or frame data. Duplicate and late hints cannot bypass generation checks or install a speculative page. A 100 ms watchdog polls while a request is pending in case a hint is lost. Without the handshake, or with `RTN_TABLE_POLL=1`, the host uses its original 16 ms timer. Shutdown stops and joins the relay before SDL teardown.
- The [viewport controller](../runtime/rattle/paging/viewport.rt) shares the query worker. A cache hit checks the snapshot and moves immediately. When at most one viewport of travel remains in the current block, the worker can stage one adjacent block in that direction. Each block holds at most three viewports. A speculative read alone never requests host polling or disables editing. A writer cancels outstanding reads and waits for the worker to release the SQLite read lock before saving.
- A cache miss reuses the committed count and sort order. A matching prefetch can supply the requested rows. Otherwise the worker reads a new block. Repeated keys and wheel events update the requested offset. The worker can finish the same read if the new viewport fits inside the block. A direction change, new query or Esc can invalidate work. The host keeps the old page visible until the result passes generation and snapshot checks.
- The [SQLite reader](../runtime/rattle/paging/sqlite.rt) keeps direct position seeks for unsorted, unfiltered rows. Overlapping blocks can use keyset pagination. The reader binds a cached boundary ID, compares sort keys in order and includes the boundary row exactly once. Reverse reads invert every direction, including the position tie breaker, and restore display order before publishing. A streaming count retains the final matching ID for the same snapshot. A distant jump can skip matches from the nearer end. Sorting without a matching index or jumping into the middle can still scan many rows.
- When a sorted query needs filtering in Rattle, its count also records the largest number of SQL candidates consumed for one match, including any rejected prefix. The reverse scan starts on a known match, so trailing rejects are irrelevant. With `n` rows to skip and `k` to return, at most `(n + k) × max_stride` candidates suffice in either direction. The worker adds a SQL `LIMIT` only if this bound fits within eight blocks. Unknown, overflowing and larger bounds retain the full sort. Skips still count accepted rows in Rattle. When FTS5 is active, these refills join matching rowids directly to the records table. The limit bounds the sort result, not the number of candidates SQLite examines.
- The [query tests](../tests/conformance/software_async.py) compare results with independent SQL on 100,000 synthetic rows. A separate [test callback](../tests/conformance/query_probe.c) pauses the same Rattle object during a scan or before handing off a reply. The suite also checks bidirectional prefetch, accumulated offsets, cross-page selection, editing during an active scan, stale snapshots, retry after a lock and shutdown.
- The [grid checks](../tests/conformance/software_grid.py) compare sorted results with Rust, inject failures on the fourth write and the final offscreen row, and verify that rows, FTS5 postings, readiness and history stay consistent. A successful paste uses one synchronous transaction and one history entry. The first edited row is revealed if it still matches.
- The buttons undo and redo saved edits. Ctrl+Z and Ctrl+Y apply to text while editing and to transactions when no field has focus. The table uses the existing 32-entry transaction history.
- The [offscreen checks](../tests/conformance/software_table.py) run under `paged.sh --software` and the headless regression suite. They compare incremental draws to full draws, inject a failed index update and inspect the stored rows and FTS5 postings.
- With the [private Wayland dependencies](../poc/pure-rattle/README.md), `wtype`, and `wl-clipboard`, run `./tests/conformance/table-window.sh "$run"` to compare Book, Session and Project tracker window captures with an independent replay and check that the producer exits on close. The Project tracker test also reopens the saved layout and resets it.

### Measuring table paging

Use the synthetic `run` directory from [Paged books with ScrollArea](../README.md#paged-books-with-scrollarea) on a quiet Linux host. The [timing driver](../tests/conformance/table_paging.py) runs separately from the regression suite. It creates fresh session copies, checks every destination against independent SQL and verifies the source digest.

```sh
nice -n 19 python3 -BI tests/conformance/table_paging.py "$run" --rounds 10 --gap-ms 33
nice -n 19 python3 -BI tests/conformance/table_paging.py "$run" --rounds 5 --gap-ms 0
```

Add `--baseline /path/to/older/book-software` to alternate execution order each round. Both binaries must support the same async table protocol and trace messages. Each round warms the reader with End and Home, jumps to the last page, sends twelve Page Up commands, returns home and cancels an additional jump. The gap starts after each settled page. A zero gap still waits for the preceding page. Cases cover source order, a two-key sort, and that sort with FTS5 and two column filters selecting 90,000 or 5,000 books.

The printed directory contains `events.csv`, per-session logs and `summary.json`. Timings run from the request to the first or settled frame on the producer pipe. They include the 16 ms polling interval and exclude SDL presentation. The ready fraction counts completed prefetches divided by Page Up refills, excluding resident hits. In-flight reads still require a poll. Cancellation starts about 2 ms after observing the worker start. The driver times the restored frame separately from observing the worker discard an interrupted read. Already completed reads are excluded from interruption timings. Check sample counts and host CPU utilization before comparing runs.

### Measuring numeric filters

Use the synthetic `run` directory from [Paged books with ScrollArea](../README.md#paged-books-with-scrollarea) on a quiet Linux host. Build the [timing observer](../tests/conformance/table_filter.c) separately and compare the Rattle objects.

```sh
runtime/rattle/paging/build.sh "$run/plain" --software
runtime/rattle/paging/build.sh "$run/filter-timing" --software "$PWD/tests/conformance/table_filter.c"
cmp "$run/plain/desktop.object" "$run/filter-timing/desktop.object"
nice -n 19 python3 -BI tests/conformance/table_filter.py "$run" "$run/filter-timing/desktop" --rounds 6
```

To compare revisions, build the earlier producer with the same observer in `tests/conformance/` and add `--baseline /path/to/older/filter-timing/desktop`. The [driver](../tests/conformance/table_filter.py) alternates build order each round. Each fresh session searches for `Book 0`, applies its first numeric filter, changes the threshold, sorts, combines text and numeric conditions, and ends with an empty result. The driver checks the count and up to eight visible rows against independent SQL and verifies the source digest.

The printed directory contains `events.csv`, session logs and `summary.json`. Compare `first-number` with subsequent threshold changes to see the cost of validating the snapshot. `frame_ms` runs from the final input command through receipt of the settled producer frame. It includes the 120 ms quiet period for global search and excludes window presentation. `cpu_ms` measures reader thread CPU time while the SQLite progress handler is installed. Check sample sizes and host CPU utilization before comparing results.

Add `--search-only` to compare idle search with immediate Enter on the same `Book 0` input. Each case starts a fresh reader and measures from the final edit through the settled frame. The driver reverses case order each round and checks that exactly one query starts per session. Use the [window test](#measuring-input-to-presentation) for key-down to presentation timing.

### Measuring the first search page

Build the [filter observer](#measuring-numeric-filters) above, then run the following on a quiet Linux host.

```sh
nice -n 19 python3 -BI tests/conformance/table_filter.py "$run" "$run/filter-timing/desktop" --first-page --rounds 6
```

This mode adds statement tracing for six immediate Enter searches. It covers a dense result, one match at the end, a cluster outside the prefix, a quoted Unicode phrase, a two-character literal and an empty result. Each fresh session checks the count, index use, resident block size and visible rows against an independent scan of the synthetic titles and authors. Supply `--baseline` with the older producer built with the same observer to alternate build order.

The headless regression runs one round. For the current reader, it requires one full-text statement for the dense, single-match and empty cases, and one non-FTS scan for the two-character case. These checks allow a second match pass for sparse results outside the prefix. There is no timing threshold.

In `events.csv`, `fts_statements` counts SQL statements containing `MATCH`. `vm_steps` sums SQLite virtual machine steps for the observed top-level SELECT statements. These counts exclude nested FTS5 reads and snapshot checks. Each session log includes `statement` lines with the operation, a MATCH flag, reader CPU nanoseconds and VM steps. Statement time overlaps `cpu_ms`. Use `--search-only` for timing without statement tracing.

### Measuring short searches

By default, the asynchronous table worker scans the searchable text for one- and two-character queries without keeping a text cache. It checks every row, including numeric field types and hidden text, but builds full display records only for the first block of matches. This bounds the number of display records even for a common term. The scan still visits every row to compute the exact count.

This optimization applies to the first block of a global search in source order, with no column filters or selection to restore. The worker counts Unicode scalar values after trimming and lowercasing. Sorting, paging and longer queries keep their usual paths, including FTS5 when available.

Build the [filter observer](#measuring-numeric-filters) above. Use a quiet Linux host with access to the child process's `/proc/<pid>/smaps_rollup`.

```sh
nice -n 19 python3 -BI tests/conformance/table_filter.py "$run" "$run/filter-timing/desktop" --short-scan --rounds 6
```

Each term (`ÉT`, `地`, `地圖`, `a` and `書架`) starts a fresh process with the cache disabled. The driver checks the count, first block size and visible rows. Add `--baseline /path/to/older/filter-timing/desktop` to alternate revisions each round. Reader startup is included in every measurement. The operating system may still cache database pages.

#### Optional text cache

For repeated short searches, the worker can keep lowercase text in memory. This experiment is off by default. To try it with the [synthetic books](../README.md#paged-books-with-scrollarea), set the variable for one window.

```sh
RTN_TABLE_TEXT_CACHE=1 target/debug/examples/rattle-window "$run/book-demo" < "$run/book-grid.rshb"
```

Choose one of the following experimental cache settings for the process that launches the asynchronous software table.

| `RTN_TABLE_TEXT_CACHE` | Behavior for each reader snapshot |
| --- | --- |
| Unset or unrecognized | Scan every time without retaining text. |
| `1` | Build during the first eligible search. Reuse from the second search onward. |
| `second` | Complete one eligible scan without retaining text. Build during the next one and reuse from the third onward. |
| `auto` | Build on the first eligible search when the estimated size qualifies and fits the budget. |
| `incremental` | Use the `auto` thresholds and try to update an existing cache after one committed cell change. |
| `chunked` | Store text in blocks of 256 source rows. Try to patch one committed transaction affecting up to 32 rows. |
| `adaptive` | Prefer blocks and combine changes to up to 32 distinct rows across commits. Fall back to flat storage or a scan if needed. |

Only eligible short searches count. An interrupted or failed scan cannot advance `second`. Under `auto`, a table qualifies at 16,384 rows or 1 MiB of lowercase UTF-8 text, whichever comes first. Both thresholds are experimental. On a fresh reader the worker counts the source rows and samples up to 64 in source order. It estimates the text size after lowercasing and budgets for ID and offset pairs in groups of 4,096 rows plus up to 65,535 spare text bytes.

If the estimate qualifies and fits, the first search builds the cache. Otherwise the worker measures the full size during the requested scan. If the measured data qualifies and fits, the next eligible search builds the cache. A misleading sample can delay a useful build or cause one bounded attempt.

With the private Wayland test dependencies installed, run `tests/conformance/table-window.sh "$run"` to type `地` and then `圖`. The test compares both screenshots with independent synchronous replays. Set `RTN_TABLE_TEXT_CACHE` to test an enabled policy. The `second` case also presses Backspace to check reuse on a third search.

A cache build validates every row and stores the lowercase text of all string fields, including hidden ones, with row IDs and byte offsets. Each later search scans those strings within row boundaries and fetches only the first block of matching rows from SQLite. The cache belongs to one reader snapshot. A committed edit, undo or redo discards that snapshot. A rollback leaves it usable. Canceled builds never publish partial data.

`auto`, `incremental`, `chunked` and `adaptive` remember a budget miss across snapshots in the same worker. After a miss, the next reader measures during its first scan before allocating. Once a full scan confirms the data fits, subsequent readers resume sampling, even if an edit precedes the deferred build. A single search between edits no longer delays the next build.

The cache buffers share an 8 MiB limit per reader, including unused capacity and the block directory in `chunked` mode. If they exceed the budget, the worker drops the partial cache, finishes the search and streams later queries for that snapshot. The limit excludes other process memory and temporary allocations. The experiment adds no on-disk index.

#### Incremental updates after a save

Set `RTN_TABLE_TEXT_CACHE=incremental` on the asynchronous software table to try this experiment. The default remains off. A successful cell edit or single-change undo or redo passes only the changed row ID to the query worker. The worker opens a fresh SQLite reader on the next request and reads that row back with all its hidden fields. It replaces the normalized text in the existing buffer. If the UTF-8 length changes, it also moves the remaining bytes and updates later offsets. Finding the ID and moving the suffix can take linear time. Opening and validating the new reader still costs time.

A paste, a multi-change replay or multiple commits before the next request discard the old cache. The worker also discards it if index readiness changes, the standard fixture triggers do not match exactly, or the row cannot be patched within budget. The usual admission checks then apply. No-op saves and rolled-back transactions leave the reader intact. The UI checks its own SQLite data version before installing a reply. Existing FTS5 transactions and on-disk formats are unchanged.

Use the same observer to compare repeated searches with caching off and on.

```sh
nice -n 19 python3 -BI tests/conformance/table_filter.py "$run" "$run/filter-timing/desktop" --short-cache --rounds 6
```

Each round starts two fresh sessions with the same executable, alternating which setting runs first. Immediate Enter searches cover `ÉT` on a cold reader, `地`, `地圖`, a frequent letter, a miss, an FTS5 query and a repeat of `ét`. The driver checks the count and visible rows against an independent scan, verifies the cache and index paths, and checks the source digest.

For both short-search benchmarks, `reserved` in `events.csv` is buffer capacity in bytes. `private_kib` sums private clean and dirty pages after each result. `growth_kib` measures the change since that session's initial frame. Compare growth across settings to estimate the extra process memory. `frame_ms` includes opening the reader on the first search and excludes window presentation. `cpu_ms` measures worker CPU while the progress handler is installed. Check `busy_pct` before comparing medians in `summary.json`.

#### Chunked updates after a paste

With `RTN_TABLE_TEXT_CACHE=chunked`, the asynchronous software table uses the same admission thresholds as `auto`. Each block holds up to 256 consecutive source rows. The worker uses the row count from the admission query or a completed scan to reserve one contiguous array of full-width ID and offset pairs. Each offset is relative to its own block. The last block needs entries only for the remaining rows. The directory holds one string per block. Admission allows up to 1,023 spare text bytes per block, and the worker checks actual capacity against the 8 MiB limit during builds and edits.

After a save, paste, undo or redo, the worker receives the distinct IDs of the rows that actually changed. It reads those rows in source order and checks each ID against the cached position. A length change moves text and offsets only within that block. The worker publishes the cache only after every replacement succeeds and the snapshot passes validation. A second commit before the next request, an unexpected trigger, changed index readiness, a mismatch or a failed replacement discards the candidate. A rollback leaves the original snapshot usable. The 8 MiB limit applies across all blocks, including spare capacity.

Use the [batch driver](../tests/conformance/cache_batch.py) with the synthetic 100,000-row Book fixture. It rotates `auto`, `incremental` and `chunked` through the same execution slots. Each session performs a single edit or a two-column paste into 32 rows, followed by undo and redo. The dense paste touches one block. The filtered paste touches 32 different blocks. Each write is followed by a short search and an FTS5 check. The last short search includes the partially filled final block.

```sh
nice -n 19 python3 -BI tests/conformance/cache_batch.py "$run" "$run/filter-timing/desktop" --rounds 6
```

Use `--check` in place of `--rounds` for one pass with `chunked` and no timing thresholds. In `summary.json`, `writes_ms` totals the three submissions and `searches_ms` totals their first short searches. `combined_ms` includes both, excluding the cold build, selection, FTS5 checks and window presentation. `reserved` reports peak observed cache capacity at query completion. `growth_kib` measures private process memory growth after the redo search. Check host load in `events.csv` before interpreting timing differences.

#### Measuring SQLite reader memory

When `incremental`, `chunked` or `adaptive` patches an existing cache, the worker takes the text buffers and index readiness flag out of the previous reader. It closes that connection before opening its replacement. The UI writer stays open. The new reader still checks the schema, triggers, affected rows and snapshot before using the patched cache.

The headless regression builds a separate SQLite observer with the same Rattle object. Use the paged evidence directory from `tests/conformance/run.sh --regression` to rerun the connection check.

```sh
python3 -BI tests/conformance/cache_batch.py "$run" "$run/reader-test/desktop" --check-readers
```

The check runs all three patch policies and requires five read-only connections to open and close in sequence per session. One copies the fixture. The worker uses one for the cold query and one after each of the three writes. The logs record the event, live readers on the calling thread, their combined SQLite page cache bytes, current SQLite heap bytes and process-wide SQLite heap high-water mark. In `summary.json`, `cache_sample_max` covers only the open and close checkpoints. `sqlite_peak` includes the writer and the initial fixture copy.

For timings, use the regular timing observer. Supply `--baseline /path/to/previous/desktop --rounds 8` to add the earlier `chunked` executable as `previous` and rotate four settings through all four slots twice. The summary records both executable digests. `cold_growth_kib` and `growth_kib` measure private memory growth from the first frame through the cold search and redo search respectively. `after_cold_kib` measures the difference within each session. `huge_delta_kib` in `events.csv` tracks the change in Linux `AnonHugePages` since the first frame when available. Compare `cold_growth_kib` with `huge_delta_kib` on the `cold` rows when evaluating allocation changes. Linux can back a partially filled heap segment with an entire huge page. These figures overlap and should not be added together. The 8 MiB limit covers only the text cache buffers and directory.

#### Comparing cache policies

Use the same observer with the [policy driver](../tests/conformance/table_cache.py). Run on a quiet Linux host. Each block of four rounds places each policy in every execution slot once.

```sh
nice -n 19 python3 -BI tests/conformance/table_cache.py "$run" "$run/filter-timing/desktop" --rounds 8
```

The driver creates private copies of the synthetic books at 1,000, 10,000, 16,383, 16,384, 50,000 and 100,000 rows. Each session searches for `地`, `地圖` and `a`, edits the first title to `新書`, then searches for `新`, `新書` and `書`. A final FTS5 search checks the updated title and author together. The headless regression runs one round to check cache decisions, counts, resident block sizes, visible rows and source digests. No timing threshold applies.

In `events.csv`, `action` identifies a scan, build, hit or FTS5 request. `frame_ms` starts at the final text input and ends at the settled producer frame. The first search and the first search after the edit include opening a reader. The edit itself and window presentation are excluded. Compare the sum of the first two or three searches within each session for repeated use. Compare `growth_kib` across policies for process memory and `reserved` for the current cache capacity in bytes. The allocator may retain freed memory after an edit.

#### Stress testing short searches

Use the [stress driver](../tests/conformance/cache_stress.py) with the same synthetic books and timing observer. It changes only disposable copies of the bundle and database. The default four rounds rotate the order of all four policies. Run on a quiet Linux host.

```sh
nice -n 19 python3 -BI tests/conformance/cache_stress.py "$run" "$run/filter-timing/desktop" --rounds 4
```

To isolate the cost of deferring a build after a single lookup, use a timing observer from `d5a52f6`. Each block of three rounds rotates the current observer with caching off, the earlier observer with `auto` (labeled `deferred`), and the current observer with `auto`. The summary includes both observer SHA-256 digests.

```sh
nice -n 19 python3 -BI tests/conformance/cache_stress.py "$run" "$run/filter-timing/desktop" --deferred-baseline /path/to/d5a52f6/desktop --rounds 6
```

For the earlier row-count policy from `622fe7b`, use `--baseline /path/to/622fe7b/desktop` in place of `--deferred-baseline`. That observer appears as `previous` in the results.

Each fixture keeps the four visible columns. The hidden byte counts below include the spaces between hidden fields. The `long` and `split` fixtures have identical searchable text.

| Fixture | Rows | Hidden text fields | Hidden UTF-8 bytes per row | Expected `auto` behavior |
| --- | ---: | ---: | ---: | --- |
| `compact` | 16,384 | 1 | 6 | Build and reuse |
| `small` | 8,192 | 1 | 383 | Build and reuse based on text size |
| `long` | 16,384 | 1 | 383 | Build and reuse |
| `split` | 16,384 | 12 | 383 | Build and reuse |
| `overflow` | 16,384 | 1 | 512 | Scan without allocating cache buffers |
| `expanded` | 16,384 | 1 | 383 before lowercasing, 533 after | Scan without allocating cache buffers |

The `expanded` fixture uses 150 occurrences of U+0130. Lowercasing each one adds a UTF-8 byte. Cache capacity includes the normalized text of all string fields, IDs, offsets and spare space. In `events.csv`, `budget` records a scan that rules out a build for this snapshot, `defer` postpones a build until the next eligible search, and `limit` records an actual partial build that reached the cap. The `overflow` and `expanded` fixtures should each produce five `budget` events and zero `limit` events under `auto`.

Each session searches hidden text three times, then changes the first title four times with one immediate lookup after each save. Two more searches check reuse. FTS5 checks the previous and current titles and a phrase spanning the current title and a hidden field. Use `--check` instead of `--rounds` to repeat the headless regression's single pass with `auto`, `incremental` and `chunked`. It checks results and cache decisions without a timing threshold.

Use `--incremental` to rotate caching off, `auto` and `incremental` with the same observer. Compare `rechecks_ms` after the four saves and `short_ms` across all nine short searches. On the four layouts that fit, expect five builds with `auto` and one build plus four patches with `incremental`. A `patch` event requires a cache hit on the same request. Use `frame_ms` for this comparison because the worker CPU timer starts after the reader opens and the patch is applied.

```sh
nice -n 19 python3 -BI tests/conformance/cache_stress.py "$run" "$run/filter-timing/desktop" --incremental --rounds 6
```

In `summary.json`, `workloads` reports totals within each session before summarizing across rounds. Use `builds`, `patches`, `deferred`, `skips` and `limits` to compare successful builds, single-row updates, delayed builds, budget decisions and partial builds that reached the cap. Compare `reads_ms` for the first three searches, `rechecks_ms` for the four lookups following saves, and `resume_ms` for the last two short searches. `short_ms` totals all nine short searches within each session. It excludes FTS5 and the four saves, which `edits_ms` measures separately. A policy that builds on every qualifying snapshot can spend more time on the four rechecks to make both subsequent searches cache hits. All timings end at the settled producer frame. In `events.csv`, `reserved` records retained cache capacity in bytes. A zero value after a failed build does not imply that the allocator returned the memory to the OS. Check `growth_kib` for the change in process private memory since the initial frame.

#### Experimental adaptive text cache

Set `RTN_TABLE_TEXT_CACHE=adaptive` on the asynchronous software table to try automatic layout selection. The default and `auto` keep their existing behavior. The worker uses the same minimum row and text thresholds as `auto`. It checks the 256-row block estimate first, then the flat estimate against the same 8 MiB budget. A successful build logs `text adaptive chunked` or `text adaptive flat`.

During a block build, the worker reuses one temporary string of up to 128 KiB. It tracks the capacity that `chunked` would request as rows arrive. When a block fills or the last row arrives, the worker reserves that capacity once and copies the text into its destination. If the planned capacity exceeds 128 KiB, it copies the pending text and appends further rows of that block directly. The next block can use the temporary string again.

The temporary string is separate from the 8 MiB retained cache budget. Its lifetime ends with the scan, including on interruption or error. The worker checks the snapshot and cancellation status before publishing the completed cache. The headless tests cancel a build at this point on 100,000 books and require a fresh build followed by a cache hit.

If neither estimate fits, the worker measures the full snapshot while answering the search. A qualifying layout can then be built on the next eligible search. If an underestimated block build runs out of space, the worker drops it and completes the scan. It schedules one flat build on the next eligible search if the measured text fits. The worker never needs both layouts in memory at once.

Block updates follow the same validation and rollback rules as `chunked`. Between reader requests, `adaptive` [combines up to 32 distinct row IDs](#combining-committed-row-ids) across commits. A flat snapshot still requires a fresh choice on the next eligible search after a commit. These rules apply only to the worker's in-memory cache.

#### Comparing batch cache policies

The [comparison driver](../tests/conformance/cache_compare.py) alternates `auto` and `chunked` on separate copies of the same Book data. Use an even number of rounds for balanced ordering. Add `--adaptive` to rotate all three policies and use a multiple of three rounds for balanced ordering. The headless regression uses `--check` to run all three once without timing thresholds.

```sh
nice -n 19 python3 -BI tests/conformance/cache_compare.py "$run" "$run/filter-timing/desktop" --rounds 8
nice -n 19 python3 -BI tests/conformance/cache_compare.py "$run" "$run/filter-timing/desktop" --adaptive --rounds 6
```

The `wide-blocks` fixture fills one block with exactly 128 KiB, exceeds that size in the next block and ends with a single-row block. Searches locate a row beyond the temporary buffer boundary before and after edits and check the final row. When both policies build blocks, the driver requires identical cache actions and reserved bytes until the paired commits. It checks each policy’s response to the pair and requires the subsequent actions to agree. Reusing blocks can leave different spare capacity than rebuilding them. The [reader check](#measuring-sqlite-reader-memory) also compares these values on 100,000 rows for single edits, dense pastes and scattered pastes.

The driver reuses the `long`, `split` and `expanded` fixtures. The `mixed` fixture adds six hidden fields with variable-length text, multiple scripts and a character that expands during lowercasing. Four more fixtures vary the source row count and the normalized UTF-8 length of each row independently. The following outcomes apply to the current 64-bit layout with an 8 MiB cache budget.

| Rows | Bytes per row | `auto` | `chunked` | `adaptive` |
| ---: | ---: | --- | --- | --- |
| 16,384 | 491 | Build | Build | Blocks |
| 16,384 | 492 | Build | Scan | Flat |
| 16,385 | 491 | Scan | Build | Blocks |
| 16,385 | 492 | Scan | Scan | Scan |

For 16,384 rows of 492 bytes, `auto` allows 262,144 bytes for row entries and 65,535 spare text bytes. The total is one byte below the cap. The 64 blocks in `chunked` each need a 24-byte string header and an allowance of 1,023 spare bytes. That estimate exceeds the cap by 1,472 bytes. Adding one row to the 491-byte case reserves another 4,096 entries in `auto`, while `chunked` needs just one more entry and one more block. A scan in this table means the reader declined to build after measuring the snapshot.

Each session filters on hidden text, pastes changes into 32 rows across 16 blocks, undoes and redoes the paste, then issues another undo and redo without an intervening search. Only `adaptive` can reuse cached blocks for the next search. A second paste replaces the first set of titles. Independent SQLite and FTS5 reads check all edited rows, including those outside the viewport. The fixed-width fixtures keep normalized lengths constant through these edits.

In `summary.json`, `cold_ms` and `warm_ms` cover the first two short searches. `combined_ms` sums the time for the first paste, undo, redo and replacement paste, including the first short search after each write. It excludes selection, FTS5 checks, the paired commits and window presentation. `cold_kib` and `final_kib` report private memory growth from the first frame. Check `busy_pct` and `huge_delta_kib` in `events.csv` before interpreting differences.

#### Row length distributions

The [distribution experiment](../tests/conformance/cache_distribution.py) compares two existing policies on synthetic inputs that fit both layouts. Each session uses a fixed policy. `auto` builds a flat buffer and rebuilds it after changes. `adaptive` builds blocks and patches the affected rows across transactions. The length rules below run offline on the initial snapshot. They do not change the runtime or measure the cost of sampling in SQLite.

```sh
nice -n 19 python3 -BI tests/conformance/cache_distribution.py "$run" "$run/filter-timing/desktop" --rounds 8
python3 -BI tests/conformance/cache_distribution.py "$run" "$run/reader-test/desktop" --check
```

Use an even number of timing rounds to alternate which policy goes first. The headless regression runs one pair per workload with the reader probe and checks query results, cache decisions, FTS5 and connection lifetimes. It has no timing thresholds.

The 100,000-row Book sessions cover single edits and dense and scattered pastes. Six additional fixtures use 16,384 rows with a hidden field. Lengths count UTF-8 bytes after lowercasing and include spaces between searchable fields.

| Fixture | Distribution |
| --- | --- |
| `uniform` | Every row occupies 32 bytes. |
| `interleaved` | Every eighth row occupies 88 bytes and the rest occupy 24. |
| `clustered` | The same 88-byte rows occur together at the end. |
| `rare-wide` | Every 32nd row occupies 280 bytes and the rest occupy 24. |
| `late-wide` | The first 64 rows occupy 24 bytes each and the rest occupy 400. |
| `lowercase` | Four occurrences of `İ` increase each row from 30 to 34 bytes. |

The first four distributions all average 32 bytes. In `summary.json`, `samples` compares the first 64 rows, eight adjacent rows from the middle of each eighth of the table, and the full table. The spread sample can overrepresent regularly spaced outliers. The full profile describes the data and does not identify the faster layout.

The trial cutoff of 32 bytes corresponds to 8 KiB for 256 rows of uniform text. `mean_only` selects `auto` at or below the cutoff. `mean_and_p95` also requires the nearest-rank 95th percentile to meet it. Otherwise the rule selects `adaptive`. Compare these choices with the measurements for both policies.

A [separate regression](../tests/conformance/software_async.py) exercises a case where only blocks fit. The first 64 rows have 24 bytes each and the remaining 16,321 rows have 493 bytes each. Both prefix rules would favor flat storage. The extra row beyond 16,384 forces another 4,096 flat entries, and the build reaches the 8 MiB limit. Both policies return the same results. Only `adaptive` serves the next two searches from cache.

`cold_ms` and `warm_ms` cover the first two searches. `edit_search_ms` sums the first short searches after a save or paste, undo, redo and, for the hidden field fixtures, a replacement paste. It excludes the writes, FTS5 queries, paired commits and window presentation. Compare workloads with the same number of edits. `cold_bytes` is reserved cache capacity. `cold_kib` and `final_kib` are private memory growth from the initial frame. Review the median host load in `busy_pct` and the individual runs in `events.csv`.

#### Search and edit histories

The [activity experiment](../tests/conformance/cache_activity.py) asks whether waiting for evidence of batch edits saves memory or search time. Each worker starts with an empty cache. The controls use `incremental` (flat) and `adaptive` (blocks on both fixtures). The [test-only patch](../tests/conformance/cache_activity.patch) changes a copy of the worker in the regression directory. The driver labels this third build `sticky`. It has no public setting.

The prototype starts flat and can patch one row. When the worker first receives multiple distinct changed IDs, it discards the flat buffer and uses `adaptive` for the rest of that session. It sees only the changes available when a request starts. After promotion the worker uses the same bounded merging as `adaptive`. A quiet period never switches the worker back to flat.

Each session runs 16 short searches on a private copy. The compact fixture has 100,000 rows and one hidden field. The mixed fixture has 16,384 rows and six hidden fields. Both fit either layout within 8 MiB. A paste changes 32 rows across 16 blocks.

| Session | Operations between searches | Rebuilds after the initial build (flat / blocks / prototype) |
| --- | --- | --- |
| Read-only | Search hidden text throughout. | 0 / 0 / 0 |
| Occasional | Save one cell, undo and redo with four reads between writes. | 0 / 0 / 0 |
| Dense | Paste two batches and exercise undo and redo for ten transactions in total. | 10 / 0 / 1 |
| Transition | Save one cell, undo, paste, read eight times, then pair undo and redo before the next search. Finish with separate undo and redo searches. | 4 / 0 / 1 |

The headless regression checks the cache trace, visible rows, result counts, SQLite records, FTS5 postings and reader lifetimes. It imposes no timing thresholds. To measure without SQLite lifetime probes, use the paged evidence directory from `tests/conformance/run.sh --regression` and the same Rattle toolchain.

```sh
trial=$(mktemp -d "$run/activity-timing.XXXXXX")
cp -R "$run/activity-reader/src" "$trial/"
runtime/rattle/platform/linux/link.sh "$trial" src/main.rt paging "$PWD/tests/conformance/table_filter.c" --queries
cmp "$trial/desktop.object" "$run/activity-reader/desktop.object"
nice -n 19 python3 -BI tests/conformance/cache_activity.py "$run" "$run/filter-trace/desktop" "$trial/desktop" --rounds 6
```

Each group of six rounds uses all six policy orders. In `summary.json`, `searches_ms` is the median of the 16-search totals. `post_write_ms` sums only the first short search after each write or pair. `first_paste_search_ms` isolates the first opportunity to switch. These times include opening the reader and applying patches. They exclude writes, FTS5 checks and window presentation. Compare private memory growth from the initial frame in `cold_kib` and `final_kib` with reserved cache bytes in `events.csv`. Review `busy_pct` and `huge_delta_kib` for individual sessions before interpreting small differences.

#### Combining committed row IDs

With `RTN_TABLE_TEXT_CACHE=adaptive`, the software table collects up to 32 distinct changed row IDs across successful commits, including undo and redo. A repeated ID takes one slot. A no-op or rollback leaves earlier IDs intact. On the next request the worker closes the previous SQLite reader, opens a new one and patches existing blocks from the latest committed values. This also works when an FTS5 request comes first. Transactions and history entries stay separate.

A 33rd distinct ID forces a reload even if the next transaction undoes that edit. The next eligible search can build a new cache. If patching exceeds the 8 MiB budget, the worker discards every partial change and falls back to normal admission and scanning. Canceling a search after patching discards its reply. A later edit can still update the fully checked cache. The UI rejects a completed reply if its SQLite snapshot has changed.

The [multi-commit driver](../tests/conformance/cache_merge.py) compares `chunked` and `adaptive` on separate copies of the same synthetic 100,000-row Book table. Both policies use blocks on this fixture. The `chunked` control drops the cache after two commits without an intervening request. The default remains off.

| Workload | What the test checks |
| --- | --- |
| Overlap | Two two-row pastes share one row. Between them a unique index rejects the second update of another paste after the first row and its FTS5 postings have changed. Rollback keeps the earlier pending IDs and adds no history entry. Two undos and two redos each touch three distinct rows. |
| Dense | Paste 32 rows in one block. After replay, those titles no longer match the original search. Editing the new first result adds a 33rd ID and forces a rebuild. |
| Scattered | Paste 32 rows across 32 blocks. The author still matches the original search, so the extra edit touches an existing ID and keeps the union at 32. |

The headless regression runs one pair per workload with SQLite reader probes. It also makes 34 saves to two rows without another reader request, then checks that the first ID survives eviction from the 32-entry undo history. An FTS5 query opens the new reader before a short search checks reuse. A term unique to the final version disappears after 32 undos and returns after 32 redos.

Use the paged evidence directory from `tests/conformance/run.sh --regression`. The first command checks reader lifetimes. The second measures the same workload without reader probes. To compare revisions, supply the older observer before the current one. The older executable must implement `adaptive` with a reload after two commits.

```sh
python3 -BI tests/conformance/cache_merge.py "$run" "$run/reader-test/desktop" --check
nice -n 19 python3 -BI tests/conformance/cache_merge.py "$run" "$run/filter-trace/desktop" --rounds 8
```

Each pair alternates which worker runs first. In `summary.json`, `searches_ms` is the median total for three short searches per session, each immediately following multiple commits. This includes reader replacement and cache maintenance. It excludes writes, single-commit searches, verification queries and window presentation. `rebuilds` excludes the initial build. `patches` counts all successful patches, including single commits. Inspect `events.csv` for individual times, reserved bytes, private memory growth and host load. The regression has no speed thresholds.

#### Long-running cache sessions

The [cache soak test](../tests/conformance/cache_soak.py) runs `auto` and `adaptive` in separate processes using the SQLite reader probe. Each process holds one table open across all cycles. Use the paged evidence directory from `tests/conformance/run.sh --regression`.

```sh
nice -n 19 python3 -BI tests/conformance/cache_soak.py "$run" "$run/reader-test/desktop" --cycles 128
```

The mixed layout alternates two sets of titles and numbers in a 32-row paste. It checks the previous and replacement rows with undo, redo, short searches and FTS5. After 32 pastes, further cycles exercise history eviction. The boundary layout starts with 16,384 rows of 492 normalized bytes each. Growing a title forces a scan. Undo restores eligibility for flat storage. Shortening a title in the sampled prefix lets `adaptive` build blocks.

Both layouts commit multiple changes before an FTS5 request replaces the reader. On the mixed layout, the paired undo and redo touch the same 32 rows. The `adaptive` worker patches them during the FTS5 request and the next short search hits the cache. On the boundary layout the worker pastes into 32 other rows, undoes the paste and undoes the earlier title change. These 33 distinct IDs force a reload. The next short search rebuilds flat storage. Each cycle requires four new readers. The test checks their order and the final close. The headless regression runs two cycles per session with `--check`. It has no time or memory trend thresholds.

Compare the same phase across cycles in `events.csv`. At `retire`, the old reader has closed and the replacement has only served FTS5. At `resume`, the replacement has served a short search using the patched cache or a fresh build. The driver tracks cache capacity in bytes from the observed cache events and reader transitions. `sqlite_after_close_bytes` samples SQLite allocations across the process immediately after closing a reader. The writer can still hold pages. `private_kib` includes memory retained by the allocator, and `huge_kib` reports Linux anonymous huge pages when available. These measurements overlap.

In `summary.json`, `first_kib` and `last_kib` compare median private memory at `resume` over the first and last 16 cycles, or half the session for shorter runs. `max_kib` is the largest sample at that phase. A stable retained allocation can be reused. These samples alone cannot prove that every allocation was freed.

To isolate changes in how the worker allocates buffers, pass a second SQLite reader probe with `--baseline`. Both executables must support `adaptive` and report the same cache events. Use the same compiler and SQLite library for both builds. For example, save the original probe as `$baseline` before building the candidate.

```sh
nice -n 19 python3 -BI tests/conformance/cache_soak.py "$run" "$run/reader-test/desktop" --baseline "$baseline" --cycles 48
```

For each layout the driver starts four independent `adaptive` sessions in the order baseline, candidate, candidate, baseline. It checks the sequence of commits, phases, cache decisions, match counts and reserved bytes against the first session, including warmup. Use this comparison only when the cache layout and capacity rules should stay the same. Both executable digests appear in `summary.json`. Use `--check` for a two-cycle smoke test.

Compare `block_kib` and `retired_kib` across builds over the same final window as `last_kib`. The mixed layout samples a block cache hit at `resume`. The boundary layout samples a block build at `shrink` and returns to flat storage at `resume`. The median `block_cpu_ms` covers the sampled worker query. It excludes reader setup, patching and window presentation. Review `busy_pct` and both execution orders before interpreting differences. Memory and CPU observations have no pass thresholds.

### Profiling sorted SQLite pages

Use the same synthetic `run` directory. Build the [test observer](../tests/conformance/table_sql.c) separately from the normal producer. The object comparison checks that instrumentation is confined to the C host. The [driver](../tests/conformance/table_sql.py) runs in private session copies and verifies each destination against an independent SQL result.

```sh
runtime/rattle/paging/build.sh "$run/plain" --software
runtime/rattle/paging/build.sh "$run/traced" --software "$PWD/tests/conformance/table_sql.c"
cmp "$run/plain/desktop.object" "$run/traced/desktop.object"
nice -n 19 python3 -BI tests/conformance/table_sql.py "$run" "$run/traced/desktop" --rounds 6
```

To compare revisions, build another observed producer with the same C file and pass `--baseline /path/to/older/traced/desktop`. Two sessions per build reverse the execution order. Each session warms up once and then repeats End, wheel up, Home and wheel down. The driver checks all eight visible rows after each move. Only applied reads enter `events.csv`. The raw log also records other statements, including speculative work.

- `first_ms` measures SQLite statement execution through its first result row. This includes any index lookup and sort before that row.
- `rest_ms` covers subsequent stepping, decoding, Rattle filtering and block assembly through statement finalization. It includes observer overhead. The corresponding `first_cpu_ms` and `rest_cpu_ms` columns measure CPU time on the reader thread. Neither interval measures the screen.
- `rows`, `sorts`, `vm_steps` and `limited` report candidate rows consumed, SQLite sorts, virtual machine instructions and presence of a SQL limit.
- `plans.json` and `summary.json` include separate controls for FTS5 counts, record lookups, full sorts and top-24 sorts. The controls run independently and their times overlap. Adding them would double-count work.

### Measuring input to presentation

Use the same synthetic directory and the private Wayland test dependencies above, plus `wayland-protocols` with the stable presentation-time XML and a linker with GNU `--wrap` support. On a quiet Linux machine, run an even number of rounds to balance the order of polling and notification trials.

```sh
nice -n 19 tests/conformance/table-latency.sh "$run" 6
```

To compare two query implementations with notifications enabled on both sides, append the older uninstrumented `book-software` path as a third argument. The harness uses the same host, launcher and synthetic inputs and identifies the older producer as `baseline` in the CSV. Both versions must support the notification socket.

The [driver](../tests/conformance/table_latency.py) creates a private headless Sway output using Pixman. Both modes use the same debug host, producer and 100,000 synthetic books. Each session tests source order and a 90,000-row result with text search, two column filters and two sort keys. After one warm-up sequence, it repeats End, a large upward wheel movement, Home and a large downward wheel movement twice. Each action waits for the destination page. The driver checks the final pixels of each case against synchronous replay and verifies the source digest.

A [test-only observer](../tests/conformance/table_latency.c) timestamps SDL key-down and wheel events on the monotonic clock. It requests Wayland presentation feedback for each surface update and matches the settled page to its feedback serial. `submit_ms` ends when SDL returns. `present_ms` ends at the compositor timestamp, which can precede that return. The loading frame is excluded. This measures isolated events on a virtual output. It excludes device latency, physical scanout and continuous input throughput.

The `search` case sends Enter about 20 ms after typing `Book 0` and measures from the final key-down to the first presentation of the resulting 99,999-row page. The driver checks the last queued generation before setting up the sort and filters. Each build contributes one search sample per round. CPU utilization for that sample covers the typing burst and the wait for the page.

The printed directory contains `events.csv`, per-session logs, captures and `summary.json`. Check the sample counts, median, nearest-rank p95, CPU utilization and number of watchdog recoveries. Timing is opt-in and has no pass threshold.

#### Comparing cache policies in a window

Use the directory printed by `tests/conformance/paged.sh --software` as `$run`. The [cache comparison](../tests/conformance/cache_window.py) also needs `wtype`, `wl-copy`, `wl-paste`, `grim` and ImageMagick's `magick`. Use an even number of rounds from 2 through 50.

```sh
nice -n 19 tests/conformance/table-latency.sh "$run" 8 --cache
```

Each round opens two fresh windows in alternating order. One unsets `RTN_TABLE_TEXT_CACHE` and the other sets it to `adaptive`. Both use notifications, the same binaries and independent copies of the 100,000 synthetic books. The clipboard, layout and database writes stay in the private test session.

| Case | Action | Expected result |
| --- | --- | --- |
| `cold` | Search for `地` in a new session | 100 rows, first block build with `adaptive` |
| `warm` | Replace the query with `圖` | 100 rows, cache hit with `adaptive` |
| `burst` | Type `boo` and press Backspace at 35 ms intervals | Only the final draft `bo` runs, matching all 100,000 rows |
| `edited` | Paste titles and page counts into 32 rows, undo, redo, then search for `青` | 32 rows, one patched block with `adaptive` |
| `fts` | Search for `青禾0` | 32 rows via FTS5 in both modes |

Most samples start at Enter, about 20 ms after typing. The burst starts at Backspace and includes the 120 ms quiet period. Each sample ends at presentation of the matching result page. Editing time is excluded. After each paste, undo or redo, the driver waits for the corresponding frame before reading the rows and FTS5 entries. This keeps the test reader from blocking SQLite commits. The driver compares every captured search page with synchronous replay and verifies the original database digest.

In `events.csv`, `producer_kib` and `host_kib` measure private clean and dirty pages after the result. `growth_kib` measures producer growth since the first frame. These are snapshots, so transient peaks can be higher. CPU utilization covers input and the wait for the page. In `summary.json`, a negative `paired_delta_ms` means lower presentation latency with `adaptive` in the median pairwise difference. With eight rounds, p95 is the largest sample per case and mode. The initial query uses a fresh process with no guarantee of a cold OS page cache. Later cases share that session, including the final indexed search.

#### Comparing search frequency

Run the [frequency comparison](../tests/conformance/cache_frequency.py) on a quiet Linux host using the same synthetic fixtures and private compositor. This test does not use the clipboard. Choose a multiple of six rounds from 6 through 48.

```sh
nice -n 19 tests/conformance/table-latency.sh "$run" 12 --frequency
```

Each round opens 12 independent windows. For each workload, three fresh sessions compare the default, `second` and `adaptive`. The driver cycles through all six policy orders and rotates the workload order. Each query replaces the previous text and returns 100 matches. The driver checks the result count, index flag, cache events, final query generation and full page pixels against synchronous replay.

| Workload | Terms in the same window |
| --- | --- |
| `one` | `地` |
| `two` | `地`, `圖` |
| `three` | `地`, `圖`, `地圖` |
| `indexed` | `book 0010`, `book 0020`, `book 0030` via FTS5 |

On this fixture, `second` scans first, builds a flat cache on the second short search and reuses it on the third. The `adaptive` policy builds blocks on the first short search. Both the build timing and storage layout differ. Indexed sessions must complete without building or using a short-search cache.

In `summary.json`, `total_ms` is the median of the per-window sums of Enter-to-presentation times. It excludes window startup, typing between queries and screenshot verification. `step_ms` reports each step's median separately. `final` shows median private memory snapshots after the last result. A negative `paired_delta_ms` indicates less cumulative waiting than the default in the median paired difference. Check `events.csv` for individual timings, CPU utilization and watchdog polls. These controlled sessions do not measure how frequently people repeat a search.

#### Measuring memory across open windows

Use the same Linux setup and synthetic fixtures as the frequency comparison. The [multi-window test](../tests/conformance/cache_windows.py) opens up to 16 independent software windows and producers at once. Leave room for 16 private database copies, window surfaces, captured images and the local build. Run 2, 4, 6 or 8 rounds.

```sh
nice -n 19 tests/conformance/table-latency.sh "$run" 4 --windows
```

Each round compares the default and `adaptive` with 1, 4, 8 and 16 open windows. The next round reverses both orders. Each window has its own workspace on a private Sway output, session database and layout directory. The driver focuses one window at a time, searches all windows for `地` and then all for `圖`, and checks the count, cache events, query generation and pixels for every result. This measures interactive latency with other windows resident. Searches run sequentially.

In `memory.jsonl`, each group records the host and producer PIDs and reads Linux `smaps_rollup` at these stages.

| Stage | Check |
| --- | --- |
| `ready` | All windows have presented their first frame. |
| `warm` | Every window has completed both searches. |
| `remaining` | Half of the windows have closed and both processes for each have exited. The single-window control stays open. |
| `closed` | After the remaining windows search for `地圖`, all hosts and producers have exited and every query worker has joined. |

Private memory includes clean and dirty private pages. Proportional set size (PSS) accounts for shared pages proportionally. These snapshots exclude the compositor, disk usage and transient peaks. Process exit verifies cleanup of the measured processes. It cannot establish how much memory the OS retains in its file cache.

In `summary.json`, `growth_kib` is the sum of warm producer private memory minus the corresponding ready sum. `remaining_growth_kib` uses only the surviving producers and **their own** ready samples. `paired_delta` gives the median of each round's adaptive value minus its default value. Timing fields use the median across windows within each group, then the median across rounds. Check `events.csv` for individual Enter-to-presentation times, host CPU utilization and watchdog polls. The test has no performance threshold and does not force the host into low-memory conditions.

#### Testing the 8 MiB cache limit

On a 64-bit Linux host, use the same synthetic software directory and private Wayland setup as the multi-window test. Each command runs two rounds with the default and `adaptive` policies at 1, 4, 8 and 16 open windows. Run one shape at a time on a quiet machine.

```sh
(
    for shape in exact over flat budget
    do
        nice -n 19 tests/conformance/table-latency.sh "$run" 2 --limit "$shape" || exit 1
    done
)
```

The [fixture generator](../tests/conformance/cache_limit.py) creates a private copy with 16,384 books, adds a hidden multilingual string field and rebuilds the FTS5 postings. It keeps the visible columns and the source fixture intact. Only the last 100 books contain the search terms `地`, `圖` and `地圖`. This checks that a failed cache build still returns matches through the final row.

| Shape | Lowercase UTF-8 bytes | Expected adaptive behavior |
| --- | ---: | --- |
| `exact` | 8,122,880 | Build blocks reserving exactly 8,388,608 bytes and reuse them. |
| `over` | 8,122,881 | Reach the limit during the build, discard the partial cache and continue scanning. |
| `flat` | 8,060,928 | Choose flat storage, reserve 8,376,308 bytes and reuse it. |
| `budget` | 8,077,312 | Decline allocation based on the estimate, confirm the budget miss with a full scan and keep scanning on later requests. |

For `exact`, each of 64 blocks reserves 125,928 bytes for the first 254 normalized bodies plus a final 1,024-byte allocation. The directory uses 24 bytes per block and the ID and offset entries use 16 bytes per row. For `over`, the third-to-last row replaces `xx` with `İ`. Both occupy two input bytes. Lowercasing adds one byte to the replacement, pushing the final allocation one byte over the limit. The `flat` and `budget` rows instead use uniform normalized widths of 492 and 493 bytes.

The driver checks the exact cache decision on the first query and rejects retries, stale hits or rebuilds on subsequent queries. See `summary.json` for fixture metadata and paired results, `events.csv` for each action and `memory.jsonl` for process snapshots. The limit covers retained cache capacity including unused space, the directory and row entries. Private memory also includes SQLite, temporary buffers and allocator overhead. After a failed build, the allocator may retain pages even when subsequent searches use no cache. The close checks verify that each window's host and producer exit.

#### Measuring retained allocator pages

Use the synthetic directory printed by `tests/conformance/paged.sh --software` as `$run`. The [allocator test](../tests/conformance/cache-alloc.sh) runs headlessly on 64-bit Linux with readable `/proc/self/smaps_rollup`, glibc with `mallinfo2`, and SQLite memory accounting enabled. Use matching Rattle compiler and library builds at `$RATTLE_ROOT/build/rattle` and `$RATTLE_ROOT/build/stage5`.

```sh
nice -n 19 tests/conformance/cache-alloc.sh "$run" 4
```

Choose 2, 4, 6 or 8 rounds. The test builds an unmodified software producer and instruments a separate copy. It runs each shape above in fresh processes, reversing the order of the two policies and the four experiments on alternate rounds. Each process settles 33 searches. Only the instrumented worker takes two samples before publishing search 32. Between samples it does nothing, calls Rattle's `release_kept()` or calls glibc's `malloc_trim(0)`. Search 33 checks that the expected hit or scan still works. The production worker never runs these probes.

Read `allocations.csv` and `summary.json` in the printed output directory.

- `live` and `peak` count bytes requested through the Rattle global allocator. `blocks` and `freed` count requests and releases of the fixture's 126,952-byte block size. The overflow case must release all 63 such blocks by the first sample.
- `sqlite` tracks process-wide SQLite use and `reader` measures the worker's page cache. These byte counts can overlap with each other and with the glibc arena and mapping counters. Do not add them.
- `private_kib` measures private clean and dirty pages at the worker sample. `frame_growth_kib` measures the change since the initial frame after a search settles, including for the unmodified control.
- `paired_delta` reports median differences between `adaptive` and the default policy. For `reclaimed_kib`, compute the drop within each process first, then subtract the default drop for the same round. A positive `difference` indicates extra pages recovered under `adaptive`. Resident memory varies by host. This test sets no residency thresholds and does not measure release latency.

#### Timing a single release on cache overflow

Use the same synthetic `$run` and matching Rattle toolchain on a quiet 64-bit Linux host. The [release experiment](../tests/conformance/cache-release.sh) runs without a window. It accepts 6 to 48 overflow rounds in multiples of six.

```sh
nice -n 19 tests/conformance/cache-release.sh "$run" 24
```

Every round runs three fresh `adaptive` processes in sequence. All three use the same worker CPU timer. The control keeps the original cache code. The other two run one staged binary that times either an empty branch (`keep`) or `std::alloc::release_kept()` (`release`). The hook runs after the failed build has been dropped and cancellation checked, before the worker publishes the first result. All six process orders occur once per six rounds.

Each process runs ten searches. The `over` case reaches the hook once and then scans without retrying. The `retry` case also reaches it once, then builds a flat cache on the second search and hits it eight times. All shapes except `over` run six rounds each. Successful builds, hits and estimate-based refusals must never trigger the hook.

Read individual samples in `events.csv` and the paired comparisons in `summary.json`. The summary separates searches 1 and 2 from the per-process median of searches 3 through 10. It subtracts each baseline from `release` within the same round before computing the median and p95.

- `trim_ns` measures the timed branch alone. `cpu_ms` measures reader thread CPU time. `frame_ms` spans the final edit and explicit submission through the settled software frame. It excludes display presentation.
- `growth_kib` measures private memory growth since the initial frame. A negative paired difference means the release process grew less. This differs from measuring the drop around a delayed release within one process.
- `busy_pct` records host CPU utilization during each session. Review it alongside timings. This experiment sets no speed or memory thresholds and leaves the runtime unchanged.

#### Comparing builds and deferred flat cache recovery

The [build comparison](../tests/conformance/cache-layout.sh) uses the same synthetic `$run`, 64-bit Linux host and Rattle toolchain as the release experiment. It also needs GNU `nm` and `objcopy`. Choose 10, 20, 30 or 40 rounds per shape.

```sh
nice -n 19 tests/conformance/cache-layout.sh "$run" 20
```

Run on a quiet machine. Each round starts five fresh adaptive readers in sequence. Over ten rounds each build appears twice in each position and follows every other build equally often. All builds use the same worker CPU timer with no timer around the release call.

| Comparison | What it checks |
| --- | --- |
| `direct` versus `control` | The effect of adding a conditional release to the original overflow handler, including any changes to compiled code. |
| `dormant` versus `control` | The effect of a different build where adaptive readers skip the release. |
| `direct` versus `dormant` | The two builds must have identical symbol addresses. Instructions within a function can still differ. |
| `on` versus `off` | Both builds compare the adaptive flag to a Boolean constant. Their symbol tables must match and the entire `.rattle.text` section must differ by exactly one byte, 1 versus 0. |

The launcher checks the generated code before timing. A different compiler may fail these checks. The results apply to this build and host. Matching symbol addresses alone cannot identify the cause of a timing difference.

The `over` and `budget` cases test continued scanning with and without a failed allocation. The `retry` fixture contains 64 blocks of 256 rows. The first 64 rows predict 7,208,960 normalized bytes for the table. The actual total is 8,060,864 bytes. Each block ends with a 22-byte body requiring a new 1 KiB allocation. The final row would bring the reservation to 8,388,672 bytes, 64 bytes over budget. The completed scan still returns all 100 matches and schedules a flat build. Search 2 must reserve 8,387,498 bytes. Searches 3 through 10 must hit that cache.

Review `events.csv` for individual queries, `summary.json` for within-round differences and host utilization, and `versions.txt` for executable hashes. Compare both the first search and the rebuilt cache. Memory returned after the failed build may be reused during recovery.

#### Releasing memory after the worker confirms a failed build

The [worker experiment](../tests/conformance/cache_worker.py) uses the same synthetic `$run`, Linux host, Rattle compiler and binary utilities as the build comparison. Choose a multiple of four from 4 to 40 rounds.

```sh
nice -n 19 python3 -BI tests/conformance/cache_worker.py "$run" 24
```

In a staged reader, a build that exceeds the limit with no retry available leaves a temporary hint. The worker consumes it after preparing the page and restores the normal hint for the next snapshot, even if the request failed. Only a successful adaptive request that is still current at the check can call `release_kept()`. The call runs before the worker CPU timer stops. The check applies to the current snapshot. Editing the data can allow a later reader to build a new cache.

Each round compares four processes. The `control` uses the original cache code. The earlier `direct` variant releases inside the search function on both kinds of overflow. The worker variants `on` and `off` differ by one byte in `.rattle.text` and must have identical symbol tables. Every four rounds balance execution order. Compare `on_minus_off` for the release cost, `off_minus_control` for the change introduced by the staged worker code, and `on_minus_control` for their combined effect.

The `over`, `retry` and `budget` shapes run the requested number of rounds. The `exact` and `flat` checks run four rounds each. A separate trace build must release once on the first `over` search. It must skip all later scans, deferred flat rebuilds, estimate-only refusals, successful builds and hits. The default and chunked policies must also skip release on the overflow fixture.

The output directory contains `events.csv`, `summary.json`, executable hashes, symbol tables and per-process traces. The trace build runs separately from timing. These checks leave the production runtime and cache policy unchanged.

#### Concurrent window searches under memory pressure

The [pressure experiment](../tests/conformance/cache_pressure.py) uses the synthetic `$run` from `tests/conformance/paged.sh --software`, the private Wayland tools above and the matching worker toolchain. It needs a Linux user systemd session with cgroup v2 memory accounting, pressure counters and permission to set `memory.high` in its own transient scope. Choose 2, 4, 6 or 8 rounds on a quiet host.

```sh
nice -n 19 tests/conformance/table-latency.sh "$run" 4 --pressure
```

Each round compares the staged worker switch in both positions under normal and constrained memory. The first two groups use four or eight visible windows that all encounter a terminal cache overflow. The mixed group alternates four overflow windows with four estimate-only windows. Those four peers always use the same release-disabled executable. The order reverses on alternate rounds.

Every window has its own SDL host, producer and private SQLite backup. The test enters a search in each window, holds the workers at a [barrier](../tests/conformance/cache_pressure.c) and releases them together. It requires a common interval in which all workers are processing the query. Each group repeats this for `地`, `圖` and `地圖`. Frame latency starts at barrier release and ends at the compositor's presentation feedback. It excludes typing and waiting for other windows to queue. The test checks each final image against a synchronous uncached rendering and verifies that all hosts and producers exit.

Each group gets a fresh user scope with a 1 GiB hard limit and no swap. Only the constrained groups lower `memory.high` after the first searches are queued. The soft limit allows the measured anonymous, kernel and shared memory plus 12 MiB per window. This puts pressure on the group's file cache and new allocations. The test requires high-limit events and reclaimed pages during the constrained searches. Hitting the hard limit or triggering an out-of-memory event fails the run. The private compositor remains outside the scope.

Read each group's `group.json` for worker intervals, memory snapshots, reclaim counters, stalls and host utilization. In `summary.json`, `on_minus_off` gives the median of paired within-round differences. Producer memory is the sum of private growth since startup. The `budget` timings describe the estimate-only peers and `all_ms` measures time to the last presentation. Separate producers do not share an allocator. These results describe contention between processes on a virtual output.

#### Repeated searches at different memory limits

Use the **Latency evidence** directory printed by a completed local `--pressure` run as `$pressure`. The [sweep](../tests/conformance/cache_sweep.py) runs executables from that directory, so use only trusted local test output. Keep its synthetic fixtures and symlink targets available. The driver checks the SDL host, both staged readers and the overflow database against their recorded hashes. It reuses those files without rebuilding them.

```sh
nice -n 19 tests/conformance/table-latency.sh "$pressure" 4 --sweep
```

Choose 2, 4, 6 or 8 rounds. Each pair starts after two consecutive two-second samples with at most 12% host CPU utilization. The driver stops if the host stays busy for two minutes. Each round tests 12, 13 and 14 MiB per window above the group's measured anonymous, kernel and shared memory, then runs without a soft limit. The order of both the limits and the release switch reverses every other round. All groups retain the 1 GiB hard cap and swap restriction.

Each group keeps eight overflow windows open for nine simultaneous searches per window. The workers repeat `地`, `圖` and `地圖` three times. The soft limit stays fixed from the first barrier through the ninth presentation. At 12 MiB the test requires both a high-limit event and page reclaim. At 13 or 14 MiB the limit may never trigger. Check `group.json` for the actual ceiling, counters and overlap in each wave. Each final window must match the uncached reference.

In `summary.json`, `wave1_all_ms` through `wave9_all_ms` measure time to the last presentation. The `later_` metrics take the median over waves 4–9 in each group before pairing the two switch settings within each round. The exception is `later_active`, which counts how many of those six waves recorded a high-limit event. Read `on_minus_off` as the median of the paired differences. Each round contributes one pair per allowance, regardless of the number of windows or searches.

#### Scaling searches at a fixed memory allowance

Use the same trusted `$pressure` directory as the sweep. The [scaling test](../tests/conformance/cache_scale.py) also follows the original `over/book-demo` link back to the synthetic software fixture and verifies its database hash. Keep that directory available. The test builds two additional private SQLite databases with fresh FTS5 postings.

```sh
nice -n 19 tests/conformance/table-latency.sh "$pressure" 4 --scale
```

The test runs the same nine searches in two, four and eight windows. Each group shares one soft limit set at the first barrier. It adds 12.5 MiB per window to the measured anonymous, kernel and shared memory. The 1 GiB hard cap and swap restriction still apply. Each pair waits up to ten minutes for two consecutive two-second host CPU samples at or below 12%. Choose 2, 4, 6 or 8 rounds. Each round runs all nine combinations with release on and off. The test reverses both orders on alternate rounds.

| Fixture | Rows | First 64 hidden fields | Required first search behavior |
| --- | ---: | --- | --- |
| `over` | 16,384 | Original | Start a build and hit the cache limit |
| `short` | 18,432 | Shorter | Start a build and hit the cache limit |
| `regular` | 18,432 | Regular length | Skip the build after estimating its size |

Both larger fixtures contain the same hidden strings and 9,131,457 normalized UTF-8 bytes. Moving the 64 shorter fields from positions 0–63 to 256–319 changes the initial estimate. The last 100 rows match all three terms. Both binaries run on every fixture. In `regular` neither should reach the release call. Use this control to check timing variation when the switch has no work to do.

Read `profiles` in `summary.json` by window count and fixture, for example `four_short`. The sweep's within-round comparison and waves 4–9 summary apply here too. Compare `later_producer_kib` per window by dividing the group value by the window count. The per-window allowance controls this test workload and does not set a runtime default.

#### Diagnosing the first search

Use the **Latency evidence** directory from a completed local `--scale` run as `$scale`. Keep its linked pressure output, staged sources and matching Rattle compiler available. Use trusted local fixtures only. The [diagnostic](../tests/conformance/cache_cold.py) also needs Linux procfs access to the test workers' `wchan` and `schedstat`. Choose 2, 4, 6 or 8 rounds on a quiet host.

```sh
nice -n 19 tests/conformance/table-latency.sh "$scale" 6 --cold
```

Each group opens two or four fresh windows on private copies of the 18,432-row short-prefix fixture. It releases the workers together for one search for `地`, checks all 100 matches by count, compares the final images with the uncached reference and waits for every worker to exit. The host load checks, 1 GiB hard cap and swap restriction follow the scaling test. All conditions except `open` use the same 12.5 MiB allowance per window.

| Condition | Executables | Comparison |
| --- | --- | --- |
| `sameon` | Original release-enabled reader twice | A/A variation |
| `sameoff` | Original release-disabled reader twice | A/A variation |
| `timed` | Instrumented readers with release off and on | Phase timing under the soft limit |
| `open` | Same instrumented readers as `timed` | Phase timing without the soft limit |

Treat `off` and `on` as slot names in A/A directories. Both slots point to the same binary for that condition. The order reverses on alternate rounds. In `summary.json`, A/A differences are second minus first in execution order. Instrumented differences are on minus off within each round. The `last_` metrics follow the window that presented last. Inspect all windows in each instrumented group's `timing.json` for the slowest worker.

The [test clocks](../tests/conformance/cache_cold.c) record elapsed and thread CPU nanoseconds. The phases cover setup and prediction, initial cache allocation, SQLite stepping, reading and normalizing fields, retaining rows including block allocations, discarding the failed build, matching, finishing the page and the release switch. The final SQLite step includes scan teardown. The switch interval is measured even when disabled. Per-row clock calls add overhead, so keep these results separate from A/A runs.

An observer outside the group samples kernel wait locations and cumulative run-queue delay about every 5 ms during instrumented searches. Each `waits` entry records a monotonic timestamp, the kernel wait channel and the run-queue counter in nanoseconds. A zero channel gives no named wait location. Sampling can miss short waits. Elapsed time minus CPU time includes both blocked and runnable time. It cannot identify the cause on its own.

#### Comparing SQLite scan plans

Use the same trusted `$scale` directory, matching compiler and private Linux test environment as the first-search diagnostic. Run the [protocol check](../tests/conformance/cache_scan_check.py) first. Its second argument must name a new directory. The [timing run](../tests/conformance/cache_scan.py) also needs the cgroup v2 `workingset_refault_file` counter.

```sh
check=$(mktemp -d "$PWD/out/scan-check.XXXXXXXX")
nice -n 19 python3 -BI tests/conformance/cache_scan_check.py "$scale" "$check/readers"
nice -n 19 tests/conformance/table-latency.sh "$scale" 4 --scan
```

The two readers timed by `--scan` use the release-enabled staged source. Only the full short-search statement changes. The original walks `records_position` and fetches each row. Adding `NOT INDEXED` scans the table and lets SQLite sort all projected fields in a temporary B-tree for `ORDER BY position`. Both readers still predict cache size from the same 64 rows. The sort can delay the first row and use temporary storage. The timing run checks both query plans and compares every field in order across 18,432 rows. It also checks that the rebuilt index reader matches the original binary.

The protocol check exercises both readers and the match-only variant below. It verifies all 100 hits across pages and injects malformed hidden and visible text into separate database copies. Both failures must leave the original rows visible. A [test probe](../tests/conformance/cache_scan_probe.c) pauses the full scan inside SQLite's progress handler. Replacing the query or closing the reader must interrupt that statement, discard its result and allow the worker to join.

Read `profiles` in `summary.json` by window count, soft limit and instrumentation. For example, `four_limited_raw` uses four windows with a 12.5 MiB allowance each. The `open` groups omit the soft limit. Both keep the 1 GiB group cap and disable swap. Each pair reverses order on alternate rounds. Use `raw` for time to the last presentation (`first_all_ms`) and `trace` for the worker phases. The per-row clocks add overhead. The `sort_minus_index` values are medians of within-round differences. Negative values indicate a decrease with sorting. The `refault_file` delta counts file pages brought back after eviction across the entire group. It cannot distinguish database pages from temporary files or count physical reads.

For limited scan groups only, the harness allows five seconds from the common start for all windows to present. If a window is still waiting, it records the counters in `recovery`, lifts the soft limit and finishes the image and shutdown checks. A late presentation or a recovery marks the round in `missed_rounds` (zero-based). If either arm misses any round, the summary omits timing comparisons for that entire profile. Keep the raw logs for diagnosis. Elapsed times after recovery include work outside the soft limit.

#### Sorting only matching rows

Use the same trusted `$scale` fixture and run the [protocol check](#comparing-sqlite-scan-plans) above. The [three-reader comparison](../tests/conformance/cache_match.py) requires six rounds so each reader runs in every slot twice. It uses the same five-second budget for limited groups and checks host load before each set of three.

```sh
nice -n 19 tests/conformance/table-latency.sh "$scale" 6 --match
```

The [staged Rattle reader](../tests/conformance/cache_match.rt) attempts a table scan during an adaptive cache build. It validates every field and saves only the position and ID of each match. It sorts these pairs by position, reconstructs the largest gap between hits and the final ID for paging, then fetches at most the first block of display rows. Its cache builder runs in rowid order and cannot publish those entries. The reader uses the sorted hits only when the normalized text alone exceeds the 8 MiB cache budget. Otherwise it repeats the original ordered build to preserve cache layout and reuse.

The experiment caps the hit list at 16,384 pairs (256 KiB of pair data on this 64-bit build). The next hit triggers a fresh ordered scan. The cap bounds the additional list, while the speculative cache and SQLite still need their own memory. Dense matches and cacheable data can therefore cost an extra partial or full pass. The [additional checks](../tests/conformance/cache_match_check.py) cover both sides of the cap, late validation errors, Unicode, sparse hits, cache reuse and cancellation after sorting. The probe reports SQLite cache misses and temporary spill bytes. A spill count of `-1` means that the SQLite headers lack the counter.

Read `two_limited`, `four_limited`, `two_open` and `four_open` in `summary.json`. The `index`, `sort` and `match` entries describe the position index, full-row sort and match-only variant. Compare `first_all_ms`, `refault_file` and `peak_kib` across all three. The peak covers the whole group from startup through presentation. The `match_minus_index` and `match_minus_sort` entries are medians of within-round differences. Any missed round suppresses comparisons for the entire profile. These window timings cover the 100-hit overflow case only.

#### Dense searches with a position bitmap

Use the trusted `$scale` directory from the scan comparison. Keep its original synthetic 100,000-row source accessible through `over/book-demo`. The [protocol check](../tests/conformance/cache_bitmap_check.py) verifies the source hash before building a new copy with a hidden text field. It exercises 782 sparse hits and 100,000 dense hits, a final partial byte, cancellation during bitmap traversal, and both sides of the hit vector's 16,384-entry limit.

```sh
check=$(mktemp -d "$PWD/out/bitmap-check.XXXXXXXX")
nice -n 19 python3 -BI tests/conformance/cache_scan_check.py "$scale" "$check/readers" --bitmap
nice -n 19 tests/conformance/table-latency.sh "$scale" 6 --bitmap
```

The [staged reader](../tests/conformance/cache_bitmap.rt) marks one bit per source position and remembers the ID at the greatest matching position. It walks the bits in display order to count matches and compute the largest gap. It keeps at most 24 positions for the first block and fetches those rows through `records_position`. At 100,000 rows the bitmap uses 12,500 bytes regardless of the number of hits. This excludes the first block, SQLite and the speculative text cache. A confirmed text overflow no longer needs a second scan for dense hits. When the text may fit, the reader still rebuilds the cache in position order.

The [window comparison](../tests/conformance/cache_bitmap.py) searches for `a` in the 18,432-row fixture. Every author is Ada. Each group must present all 18,432 matches by count. The six rounds rotate the position index (`index`), bounded hit vector (`match`) and position bitmap (`bitmap`) through every order. Use `bitmap_minus_index` and `bitmap_minus_match` in `summary.json` for paired changes in the four profiles above. The five-second deadline for limited groups still applies. Compare readers within this run because the earlier `--match` workload searches for only 100 hits.

#### Selecting a scan with three samples

The [experimental selector](../tests/conformance/cache_select.rt) chooses a scan for the first short search in an adaptive reader. It runs in a copy of the staged reader from the [scan comparison](#comparing-sqlite-scan-plans). Use that trusted `$scale` directory, including its linked synthetic 100,000-row source. The runtime and its defaults stay unchanged.

```sh
check=$(mktemp -d "$PWD/out/select-check.XXXXXXXX")
nice -n 19 python3 -BI tests/conformance/cache_select_check.py "$scale" "$check/readers"
```

The original 64-row prefix still determines whether to try building the cache. To choose the scan, the reader estimates normalized UTF-8 bytes from 64 rows each at the beginning, middle and end. It uses three range lookups through `records_position`. The estimate includes hidden text. The fit check adds storage overhead against the 8 MiB budget. Tables with fewer than 192 rows keep the original prediction.

When the estimate fits, one scan in position order can build a reusable cache. Otherwise the reader tries the position bitmap. It can keep the bitmap result only after validating every row, counting more than 8 MiB of normalized text and ruling out a pending cache build. In all other cases it repeats the scan in position order. The estimate alone cannot reject a cache or publish rows.

The [protocol check](../tests/conformance/cache_select_check.py) runs nine synthetic cases against the original, bitmap and three-sample readers. On the cacheable fixture the selector reduces two full scans to one compared with the bitmap reader. Three pairs share identical samples but have different cache outcomes. An underestimate can still send an oversized table through the position index. An overestimate can require a second scan before building or deferring the cache. The check also replaces queries and closes readers during sampling and both scan types, and rejects malformed hidden text inside and outside the sample.

Inspect `$check/readers/selection.json` for input hashes, cumulative sample sizes, estimates, range plans, match counts, full scans, SQLite page-cache misses and cache decisions. Each reader's logs include the full-scan SQL. These counters describe work and cannot establish a latency improvement.

## Optional native Book table

Run `nice -n 15 ./tests/conformance/paged.sh --window` with the Linux POC dependencies, SQLite, Sway, wtype, grim and ImageMagick. The [test](../tests/conformance/paged_window.py) runs the [viewer](../runtime/rattle/paging/window.rt) on a private Wayland display using an indexed copy of the synthetic database. The window directory contains partial and full PNG captures, pixel hashes, Rust and Rattle traces, update rectangles, loaded libraries and exit status. To preview on your own desktop, set `run` and `window` to the printed Evidence and Window evidence paths, respectively.

```sh
"$window/desktop" "$run/paged.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")"
```

Click a row or use Up and Down to select it. The wheel, Page Up, Page Down, Home and End scroll without changing the selected ID. Click the search box or press Tab to focus it. Text appends at the end, Backspace removes a grapheme and Esc cancels composition or clears the filter. Only committed text changes the results. A matching selection is brought back into view after filtering. Only use synthetic data because traces include filter text and visible rows. The window defaults to read-only mode in a separate test binary linked with `--unproved`.

The [search worker](../runtime/rattle/paging/filter.rt) uses its own read-only connection. The input shows a draft immediately. The worker searches for the latest draft after 120 ms without another edit. Enter skips the remaining delay while the search field has focus and no composition is active. While `Searching…` is visible, the count and rows still describe the committed filter. Changing the draft or selection invalidates the previous request. The [SQLite progress callback](../runtime/rattle/paging/progress.c) checks for cancellation every 256 virtual machine instructions. The UI checks the request generation and its own database version before installing a complete page. On failure, `Search failed` appears and the input returns to the committed text. Closing cancels outstanding work and joins the worker before tearing down SDL. Startup, ordinary scrolling and the headless adapter remain synchronous.

The [overlap tests](../tests/conformance/filter_window.py) run with `--window`. A separate test image uses the same Rattle object and an instrumented C callback to pause a scan or hold a completed reply. The tests cover rapid edits, late replies, selection changes, cancellation, a real SQLite lock and retry, a write before display and closing during a scan. Inspect the scenario directories under `$window` for screenshots and `events.log`. The lock and write tests use separate copies. The wait during a test is artificial and provides no latency measurement.

## Single-cell edits on a test copy

Run `nice -n 15 ./tests/conformance/paged.sh --edit` with synthetic data only. Set `run` and `window` to the printed `Evidence` and `Window evidence` paths. The [editor](../runtime/rattle/paging/cell.rt) requires the [editable fixture](../tests/conformance/editable.tsx) and a new directory for each run. It opens the source read-only and writes only to the copy labeled `TEST COPY`.

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-1"
```

Double-click Title or Pages, or click once and press Enter. Typing replaces the initial value. Enter saves and Esc cancels. Closing discards the draft. Title requires nonblank, single-line text of up to 120 Unicode code points. Pages accepts integers from 1 through 5000. ID and Author are read-only.

Each [save](../runtime/rattle/paging/sqlite/write.rt) updates SQLite and FTS5 and prepares the filtered page in one synchronous transaction. The view changes only after commit. A row can leave the results while its ID remains selected. If the database is busy, the draft survives rollback. Press Enter to retry once the lock clears. [Rollback tests](../tests/conformance/editable.py) and [window tests](../tests/conformance/cell_window.py) cover both single cells and batches. The window test also requires `wl-copy` and `wl-paste` on its private Wayland display.

### Paste, undo, and redo

Select a visible row with the cell editor closed and press Ctrl+V. Each line supplies a title, optionally followed by a tab and the page count. All lines must have the same width. The rectangle starts at Title, skips Author, and must fit the visible rows. The example shows eight rows. A field error identifies the first rejected row ID and column. A failed batch saves nothing.

Ctrl+Z undoes one batch. Ctrl+Shift+Z or Ctrl+Y redoes it. Single-cell saves and pastes share 32 history entries for the current session. Each replay uses the original IDs and reselects the first one, even when the current filter hides it. Only a new committed change clears the redo branch. Closing the window drops the history and leaves saved values in the copy.

### Optional background writes

The test window saves synchronously by default. Add `--async-writes` after the new copy directory to try the [write queue](../runtime/rattle/paging/queue.rt). It requires a serialized SQLite connection. The window keeps the last committed frame visible while a single worker processes up to eight commands in order, including the active command. An extra command is rejected. Each queued paste keeps the clipboard text and visible IDs captured at submission. If a target leaves the visible page, the paste fails. Navigation may wait for the queue to drain.

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-2" --async-writes
```

With `--async-writes`, the worker publishes the reply before pushing a private SDL event. Only the UI thread consumes the reply. Duplicate events are harmless. A 250 ms safety timeout checks for a missed notification while a write is active. For comparison, replace `--async-writes` with `--poll-writes` to use the earlier 8 ms polling loop.

Closing waits for accepted saves. A failure cancels the remaining commands and the close request. Ctrl+S retries only the failed command. Esc dismisses the message and returns to the cell draft if present. Close again when ready. The [window tests](../tests/conformance/write_window.py) include a separate test image that pauses before COMMIT to verify ordering, rollback, and shutdown. This pause provides no timing data.

### Measuring write latency

Run `nice -n 15 ./tests/conformance/paged.sh --bench` on Linux with the window test dependencies. The [driver](../tests/conformance/write_timing.py) creates fresh copies of 100,000 synthetic books with FTS5 on a private Wayland display. A cycle pastes eight titles and page counts, then undoes, redoes, and undoes the paste. `single` waits for each data frame before the next key. `burst` submits all four keys together. Each mode and pace has four runs with four warmup cycles and 25 measured cycles per run.

The [timing host](../tests/conformance/write_timing.c) uses the same Rattle object as the normal viewer. In `summary.csv`, `dispatch_us` measures the wait in SDL's event queue. `first_us` ends at the first changed frame per input group, which may only show a saving notice. `data_us` ends at the committed row update for each key. `group_us` ends at the last data frame for the group. `transaction_us` spans BEGIN IMMEDIATE through COMMIT, including index and page preparation. Times end at the SDL surface API and exclude physical display latency. RSS covers the whole process in KiB.

Each group compares synchronous writes (`sync`), 8 ms polling (`poll`), and SDL notifications (`queued`). `postcommit_us` measures the time from COMMIT returning to SDL submitting the updated rows. `safety_timeouts` counts safety checks, including warmup.

`trials.csv` records host load for the three runs in each group. The driver repeats the group if any run has less than 50% CPU idle time, over 10% CPU pressure, or over 5% combined scheduler wait for the UI and writer relative to elapsed time. `events.csv` retains all measured events, including repeated groups. Only accepted groups enter the summary.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-journals` to compare the default `DELETE` rollback journal with `TRUNCATE` and `PERSIST` on synthetic copies. All three use SDL notifications and the same SQLite synchronous setting. `trials.csv` records the actual settings and journal size after closing. A persistent journal can retain old values. Only the test host switches modes. The `--edit` test also blocks COMMIT in each mode and checks rollback, FTS5, and retry.

Both benchmarks split each transaction into BEGIN, statement preparation outside the page refresh, row updates, explicit FTS5 operations, page refresh, COMMIT, and remaining work. `commit_us` includes deferred SQLite work. `slowest.csv` contains the 20 slowest accepted transactions for each mode and pace. Compare the phases of those same transactions to explain delays.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-io` to repeat the journal comparison with a [test VFS](../tests/conformance/commit_io.h) on the copy writer only. This requires SQLite's Linux `unix` VFS with version 3 file methods. Within `commit_us`, `db_sync_us` and `journal_sync_us` measure time in `xSync`. The CSV files also record synchronization counts, time and bytes for successful writes, journal deletion or truncation, and the remaining time in `commit_other_us`. These values are part of COMMIT. They exclude earlier writes in the transaction. VFS call times include scheduling delays and cannot establish device latency or power-loss durability.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-wal` to compare DELETE with WAL using automatic checkpoint thresholds of 1,000 and 100 pages. The writer verifies `synchronous=FULL` on each test copy. In WAL mode, the journal metrics describe the WAL file. `checkpoints.csv` groups transactions by whether COMMIT wrote pages back to the main database. It cannot count checkpoint attempts that wrote no pages. `trials.csv` records WAL size before and after close and elapsed time from the close request to process exit.

The [recovery test](../tests/conformance/wal_recovery.py) uses the 1,000-page threshold. It checks a reader holding an older snapshot, a vetoed undo, process exit before and after undo COMMIT, and reopening the same store with Rust and Rattle. This simulates process exit only. An external TRUNCATE checkpoint can change `data_version` and block undo even when the rows are unchanged. The test reports this as `LIMIT` and verifies the original safety check remains active. Keep the WAL and shared-memory files with the database while it is open. The normal runtime retains its existing journal settings.

Run `nice -n 15 ./tests/conformance/paged.sh --wal-check` to run recovery and conflict tests without timing or a window. The tests use Python 3.11+ with `sqlite3.Connection.serialize`. In `guard.csv`, `control` uses the original writer, `pin` holds a read snapshot between writes, and `late` lets a peer finish TRUNCATE before the reader starts. An external commit followed by a second commit that restores the original values can leave an identical database image. The test checks that undo still refuses to overwrite the external work.

Only the [test host](../tests/conformance/wal_probe.c) holds the extra snapshot. It can block TRUNCATE and still miss a checkpoint immediately after COMMIT. Compare `idle-control.csv` and `idle-pin.csv` for WAL growth during 64 external commits with a PASSIVE checkpoint every 16 commits. The test verifies that TRUNCATE succeeds once the editor closes.

The same command produces `managed.csv` and `cycles.csv`. The first compares PASSIVE and RESTART after a checkpoint alone, a rollback, or an external commit. The second records 163 edits per run (one paste and 81 undo/redo pairs), with and without a reader holding an old snapshot. A separate connection requests checkpoints with a zero busy timeout. The editor keeps its original snapshot check and holds no extra reader.

Read `busy`, `frames`, and `copied` together. PASSIVE can return `busy=0` with frames still pending. RESTART can return `busy=1` with all frames copied while another writer holds the lock. These runs attempt TRUNCATE only after the editor exits and retry once after a blocking reader releases its snapshot. An unrelated tool can still truncate the WAL during editing and cause the earlier `LIMIT`.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-passive` to compare queued writes in DELETE, WAL with a 1,000-page automatic checkpoint, and WAL with a [test-only background worker](../tests/conformance/passive_worker.h) (`walbg`). All use FULL. The worker replaces automatic checkpoints on the copy writer. Its hook requests PASSIVE after 1,000 additional WAL frames and resets the count when it observes WAL reuse. Requests can merge. The threshold does not cap file size.

Three untimed window tests force a request on every successful commit. They check close with queued undo/redo, a vetoed paste followed by retry, and an old reader blocking TRUNCATE. Shutdown joins the worker and closes the writer before attempting TRUNCATE. The test driver retries after releasing the reader. The timed runs include worker scheduling delays in the load check. In `trials.csv`, `bg_*` includes warmup. `checkpoint_write` in `events.csv` measures only main database writes inside the writer's COMMIT.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-hybrid` to compare automatic WAL checkpoints (`wal1000`), the background worker (`walbg`), and `walhybrid`. The hybrid test requests a background PASSIVE checkpoint after 50 ms without a commit. At 1,500 WAL frames, the writer also runs PASSIVE after COMMIT, within the measured writer interval. If the WAL keeps growing, it waits for 1,000 more frames before trying again. These experimental settings do not impose a size limit.

`idle/idle.csv` and `stale-reader/idle.csv` show progress after individual shortcuts with and without an old snapshot. Closing skips the pending idle timer and waits for active work. Both hybrid benchmarks use Linux pidfd notifications for `close.csv`. Each median covers four runs, two per input pace. The optional 150 ms pause precedes the close request and is excluded from the duration. Earlier benchmarks poll for process exit, so their close times are not directly comparable.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-async-hybrid` to compare `walbg`, `walhybrid`, and `walasync`. In `walasync`, the same background thread handles both the 1,500-frame and 50 ms idle requests. The writer never waits for the checkpoint to finish. Closing still joins the worker. In `trials.csv`, `high_runs` counts background threshold attempts, `high_blocked` counts busy or incomplete attempts, and `high_overlap` counts attempts where the worker observed a newer commit before recording completion.

The three extra controls in `gaps.csv` repeat 116 edits, pausing input for at least 150 ms every 16 edits to verify rows and FTS5. Each `gaps-*/boundaries.csv` records the WAL frame count at the last commit and the file size after the pause. Reusing frames can leave the file size unchanged. These controls are excluded from latency summaries.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-backpressure` to compare `walasync` (no wait), `walwait4` (4 ms), and `walwait10` (10 ms). Only the next write after a high-water request may wait, before BEGIN IMMEDIATE. The writer resumes when that background attempt returns, even if it was busy or incomplete, or when the monotonic deadline expires. The UI thread never waits on this condition. Shutdown still joins the worker.

The wait is included in `begin_us` and `transaction_us`. In `events.csv`, a positive `ticket` identifies the request. Zero `backpressure_us` on a ticket means the worker had already finished. `timeout` records deadline expiration. Scheduling can delay wakeup beyond the budget. `trials.csv` includes warmup. The two wait modes also pause the worker during close to check that undo times out once and redo proceeds.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-adaptive` to compare no wait, a fixed 10 ms budget, and `waladaptive`. The adaptive writer skips the first 1,500-frame crossing. It may wait up to 10 ms before the next write only if the WAL grows by another 1,000 frames without observed reuse and the previous high-water checkpoint copied all frames. A drop in frame count resets the rule. Pending and incomplete attempts do not trigger a wait.

Each adaptive run records its high-water decisions in `decisions.csv`. The driver replays the frame counts and checks which writes received a wait budget. In the untimed `stalled` control, the first eligible checkpoint stays paused until all 116 edits finish. The driver verifies a single timeout and checks the rows and FTS5 before releasing the worker. This test sets no hard limit on WAL size.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-soak` for 10,000 transactions in one `waladaptive` window on a fresh copy of 100,000 synthetic books. Each of ten rounds runs 600 edits continuously, searches and clears the filter, then runs four groups of 100 edits. Between groups the driver pauses for at least 150 ms. A separate reader checks rows and FTS5 in the same snapshot during writes. Rounds 3 and 8 also hold an older snapshot for 1,000 commits each. The test checks for WAL reuse after release and verifies integrity after shutdown.

`spans.csv` records RSS, private memory, WAL frames, file size and host load at 50 boundaries. A reused WAL can retain its allocated size. The first 16 edits warm up the window. `events.csv` retains all subsequent edits. `summary.csv` groups latency by pace and snapshot status, excluding spans below 50% CPU idle, above 10% CPU pressure or above 5% combined scheduler wait across the UI, writer and checkpoint worker. The run never restarts to replace a busy span.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-reclaim` to compare three WAL policies on fresh synthetic copies. Each policy runs 1,000 edits three times in rotating order. A reader holds an older snapshot across commits 201–600. The driver checks search, undo/redo, FTS5, writer `data_version` and shutdown. All three policies use the same adaptive background checkpoints.

- `retain` keeps the WAL available for reuse until close.
- `idle` attempts TRUNCATE on the window thread using the original writer connection after every 100 edits and at least 150 ms of idle time. A busy reader defers reclamation until another interval. The test uses a private key to trigger each attempt.
- `limit` sets `journal_size_limit` to 32 MiB on the writer. SQLite can shrink the WAL when it reuses the file. Active frames can exceed this experimental threshold.

In `spans.csv`, compare `wal_bytes` before the idle attempt with `idle_bytes` afterward and `allocated_bytes` from filesystem blocks. `ui_checkpoint_us` measures the idle call separately from edit latency. In `events.csv`, `journal_truncate_us` falls inside COMMIT. The summary counts only actual truncations for this metric. Latency comparisons use corresponding intervals that passed the host-load checks for all three policies. These tests leave the normal journal settings unchanged.

Run `nice -n 15 ./tests/conformance/paged.sh --bench-limits` to repeat the 10,000-edit workload on four fresh copies in sequence. The writer uses unrestricted reuse (`retain`), then `journal_size_limit` values of 16, 32 and 64 MiB. Each run holds a read snapshot during edits 2,001–3,000 and 7,001–8,000. The limit applies on reuse. An active WAL may grow beyond it.

Each trial’s `recovery.csv` shows the first observed drop in frame count after each reader release. `truncate_to` records the requested size of a successful SQLite VFS truncation in bytes. `spans.csv` samples file length and allocated bytes separately. `trials.csv` counts all truncations. The latency summary excludes warmup and uses only corresponding intervals that pass load checks in all four runs. Each policy runs once in a fixed order, so small timing differences need further testing.

Run `nice -n 15 ./tests/conformance/paged.sh --recover-limit` on the private Wayland display to test the 32 MiB adaptive policy. The driver holds a read snapshot until the WAL exceeds the limit, releases it, and waits for the background worker to copy every frame. The next operation either pastes eight rows or undoes the paste. Each operation has a normal close control and five process exits. The exits occur before COMMIT, during the first new WAL frame, immediately before and after the file is shortened, and after COMMIT returns but before the UI receives the result.

The test preserves each interrupted database with its WAL and shared-memory files. Rust and Rattle each reopen a separate copy first. The driver checks search results, all 100,000 rows and every FTS5 posting against an independently rebuilt index. `recovery.csv` records the exit point, file sizes, UI completion count and both recovered states. `old` means the original books and `new` means the pasted values. With the tested SQLite build, the change is already recoverable just before truncation. A missing UI acknowledgment alone cannot establish that a retry is safe. This test exercises process exit with the OS still running. It does not simulate power loss or restore in-memory undo history.

Run `nice -n 15 ./tests/conformance/paged.sh --retry-check` for the headless Book retry experiment. Only fresh synthetic copies contain the test tables. The Rattle adapter takes the SQLite write lock and checks an operation ID, the expected sequence and the exact request. A test-only C wrapper turns the editor’s inner BEGIN into a savepoint. The original COMMIT publishes the receipt, rows and FTS5 changes together. A repeated request returns the recorded outcome without moving the history cursor. Reusing an ID for different bytes or submitting a new request against a stale sequence fails.

`recovery.csv` covers a veto and process exits before and after COMMIT for paste, undo and redo. An uncommitted undo or redo cannot resume after history is lost. The experiment keeps full request text indefinitely and assumes every writer uses the same protocol. It does not enable automatic retries. `trials.csv` and `summary.csv` compare four accepted pairs of 416 commands per mode, excluding the first 16 from latency. Receipt storage includes its unique index and requires SQLite `dbstat`. These measurements use WAL, FULL synchronization, a 32 MiB reuse limit and SQLite’s automatic checkpoints. They exclude window rendering and the adaptive worker.

Run `nice -n 15 ./tests/conformance/paged.sh --retention-check` to compare keeping every receipt, keeping the latest 128 and deleting receipts at least 60 simulated seconds old. The test sweeps after each batch of 32 commands and after a final idle interval. Expiration occurs at the sweep. All three use IDs prefixed with the original base sequence. A separate row retains the last committed sequence and the last removed sequence even when no receipts remain. A retry of a removed request returns `expired request` without applying the edit. The original result is no longer available.

`recovery.csv` covers competing writers, vetoes and process exits around cleanup. `sizes.csv` separates the pages allocated to receipt data, its index and sequence state from reusable pages across the database and the database file length. Deletion alone does not guarantee a smaller file or secure erasure. `summary.csv` separates write and sweep times for three accepted groups of 512 commands per policy. These thresholds and the simulated clock apply only to test copies.

Run `nice -n 15 ./tests/conformance/paged.sh --schedule-check` to compare inline and deferred cleanup in one headless Rattle writer. Each sweep keeps only the latest 128 receipts younger than 60 simulated seconds. The inline writer sweeps before acknowledging every 32nd write. The deferred writer acknowledges committed edits first, combines pending work and sweeps after 5 ms without input or after 128 writes since the last sweep. Both drain remaining work on close. The limits apply at cleanup, so more than 128 receipts may exist between sweeps.

The driver alternates the order across four accepted pairs of 512 writes per mode. `events.csv` measures each request through acknowledgment, including any wait for the previous sweep. `sweeps.csv` records what triggered each sweep and the last sequence number removed. `trials.csv` includes peak receipt counts, host load and close times. `recovery.csv` checks cleanup failures on close. The driver supplies the final timer event and four real 25 ms input gaps. These are test settings. The experiment excludes the graphical window.

Run `nice -n 15 ./tests/conformance/paged.sh --segment-check` to compare the deferred writer with 32- and 64-receipt segments. Each segment commits the deletion and its sequence update together. Between segments the writer checks for foreground input. At 160 or 192 outstanding receipts, respectively, it must finish one segment before processing another write. Closing drains all due segments. After an interruption the writer resumes from the last committed sequence and simulated time. A receipt remains available for retries until its segment commits.

The test runs all six orders of the three policies with 512 writes per trial. In `events.csv` and `summary.csv`, `after_limit` identifies the next request after each policy’s forced cleanup. `after_control_limit` compares all policies at the control’s positions and `after_any_limit` uses the union of all such positions. These subsets exclude planned input pauses. `recovery.csv` covers a veto and exits before and after the second segment commits. The thresholds apply only to the headless test copies.

Run `nice -n 15 ./tests/conformance/paged.sh --adaptive-retention-check` to compare three policies with the same ceiling of 192 receipts. `whole192` clears all eligible receipts in one transaction. `segment64` clears at most 64 per transaction. `adaptive192` clears up to 64 at the ceiling, checks for input and clears the remaining eligible receipts after 5 ms without input or on close. All three retain up to 128 receipts younger than 60 simulated seconds after a complete sweep. These settings apply only to test copies.

Each profile runs all six policy orders, with 512 writes per trial and the same simulated clock. `continuous-*.csv` uses no planned pauses. `gapped-*.csv` inserts 8 ms between batches of 32. Compare the same request positions with `after_any_limit` for forced cleanup and `after_pause` for the first response after each planned gap. The timer and close are measured together. To verify the results, set `run` to the local directory printed after `Retry evidence` and run `python3 -I tests/conformance/verify_adaptive.py "$run"`. This checks the cleanup sequence, compares all 100,000 records and runs indexed searches with the two locally built runtimes.

## Reproduce

For a headless regression run, use `nice -n 15 ./tests/conformance/run.sh --regression`. It checks bundle replay and virtual lists, then runs `./tests/conformance/paged.sh --regression-check` for paging, edits, WAL recovery, retries and receipt cleanup on synthetic copies. The second command also works on its own. Both stop on failure. Neither opens a window, waits for host load to drop or runs latency trials.

For offscreen drawing, first run `cargo build --locked --no-default-features --features software-drawing --example rattle-frame` to populate the Cargo cache. Run `./tests/conformance/run.sh --software` for bundle replay and rendering without the paging suites. The full regression includes this check. Rattle handles clicks and damage. A separate Rust process draws the commands and compares partial and full repaints on every frame. The evidence directory contains `.draw` commands and `.ppm` images. See the [scope and example](../README.md#offscreen-drawing-driven-by-rattle).

For the [interactive SDL3 window](../README.md#interactive-software-window), build `rattle-window` as shown in the linked instructions. Run `./tests/conformance/run.sh --software-window` on private Wayland to compare mouse gestures and screenshots with offscreen replay and verify that Rattle exits when the window closes.

Install `wtype` for keyboard input. The test covers Tab and Shift+Tab, Enter and Space, clearing focus with Escape or window focus loss, and layout and click targets after resizing.

The [virtual list demo](../README.md#virtual-list-demo) uses `--demo-rows=10000` to create synthetic tasks in memory. Scroll with the wheel, Page Up, Page Down, Home or End. Only visible cells are laid out. Focus follows the task ID, including offscreen. Closing the window discards changes.

The [styled task inbox](../README.md#styled-task-inbox) uses the same `J`, `N U`, `W` and `push` records in RSH6. The software adapter accepts `gap` on the list and `bg`, `padding` and `radius` on `item`. Row pitch includes both vertical insets and the gap. There is no trailing gap. Padding and gaps are outside the hit targets. Row controls keep their own palette and spacing. The virtual range, keyboard focus and resize anchor use the same row pitch.

The TSX [ScrollArea](../README.md#independent-lists-with-scrollarea) wrapper lowers to `overflow-y=auto` on the existing list style in RSH6. A fixed height adds `height=N`. Otherwise the software adapter fills the remaining height after ancestor padding. A single checkbox or label becomes a one-cell row. The wrapper adds no node or action slot. The [window option](../README.md#keep-the-task-form-in-view) still selects an initial list by name without a style change.

The adapter stores scroll offsets and row geometry per list key across screen changes. On resize it preserves the leading row and intra-row offset or keeps the bottom anchored. A shorter result set clamps the offset. Each list reserves an 8-pixel gutter. Mixed page and local lists, or layouts without space for one row, fail explicitly.

The software drawing stream places static controls first. Each subsequent `clip x y w h` starts a separate group for one thumb and its virtual rows. The reader accepts up to 64 disjoint clips within the viewport. The same half-open bounds govern pointer input and damage. Wheel events carry logical coordinates. Page movement uses the visible list height minus 24 pixels.

In the software window, [responsive rows and control states](../README.md#responsive-rows-and-control-states) are easiest to see at 320 × 420. Below 480 logical pixels of inner list width, actions move under the task. Buttons and checkboxes respond to hovering and pressing. The first filtered task cannot move up and the last cannot move down. These dimmed controls keep their place in the Tab order. A red outline marks an invalid field.

To try [light and dark themes](../README.md#light-and-dark-themes), start the software window with `--theme=dark` or press F6 while editing. Switching keeps the selection, composition, undo history and scroll position. Explicit colors in the bundle take precedence. Each window defaults to light.

Try [text input and live search](../README.md#text-input-and-live-search) in Mirror and the TSX checklist. Each field accepts one line of up to 512 UTF-8 bytes. Drag or hold Shift with the arrow keys to select text. Ctrl+A/C/X/V selects all, copies, cuts or pastes. Only committed text updates other fields or filters tasks. The private Wayland test uses a test input method and `wl-clipboard`.

In **New task**, press Enter to submit a draft when exactly one visible, enabled `push` button uses it. During composition, Enter stays with the IME. A blank draft or a full list triggers a message and preserves the draft. Ctrl+Z undoes text edits. Ctrl+Y or Ctrl+Shift+Z redoes them. Each binding keeps up to 100 edits. A successful submission or a Clear action resets that history. Submitted rows stay in the list.

On pushes and pull requests, [GitHub Actions](../.github/workflows/headless.yml) runs the source checks and the full headless regression in separate jobs. The regression job verifies the SHA-256 of the [preview toolchain](https://github.com/RattleNative/rattle-native/releases/tag/ci-rattle-3237c1496bb7-1) before extraction, then runs the suite above, the compiler-dependent Rust tests and the TSX integration tests. Benchmarks stay manual. Bazel can reuse build outputs from a successful push to `main`. Pull requests only read this cache. All tests run even on a cache hit.

The first directory printed by the full run contains `results.txt` with the paths to the individual runs. The directory printed after `Retry evidence` contains five separate `recovery.csv` files and, on success, `regression.json` covering 30 recovery cases and three controls. For timings, use the individual commands above, such as `./tests/conformance/paged.sh --adaptive-retention-check`, on an idle host.

Use the [repository toolchain](../README.md#quick-start) on x86-64 Linux, Node.js with `npm ci` dependencies, Python 3 and a populated Cargo cache for offline builds. Run from the repository root.

```sh
./tests/conformance/run.sh
```

The script builds both Bazel targets and a [Rust adapter](../tests/conformance/reference.rs) with default features disabled. It invokes the same `rtnc` as the launcher once per source and keeps the bytes in a new `out/conformance.*` directory. The two adapters receive identical bytes. Use the directory printed by the script to replay without recompiling.

```sh
python3 -I tests/conformance/check.py "$run"
"$run/replay" 3 2 2 2 2 2 2 2 2 2 3 4 < "$run/counter.rshb"
```

Set `run` to that directory first. The adapter emits tab-separated H (count and title), S (state), K (key and name), Y (slot, resolved property and value), F (slot, signal and label) and N (slot, key, parent, kind and payload) records. The headless adapters also accept `name=value` arguments to update text signals. These are test observations. The final field can contain tabs. The [checker](../tests/conformance/check.py) compares structured frames, button slots and independent transition tables. It saves input sequences, expected and actual JSON, version and SHA-256 evidence, and the first differing frame on a mismatch.

Tested against framework base `991ee72` and Rattle `5584ef617`. Studio tally covers 9 states and 27 edges. The [alternate](../tests/conformance/alternate.rsh) changes the title, state count, labels, slots, jump destination and hint timing. [Board](../examples/board.tsx) moves the same named card between columns and changes the button slot. Additional cases check sparse keys, invalid inputs, unsupported features and invalid clicks. The Bazel verdict checks the headless Rattle program under its declared contracts. The semantic comparisons are finite tests. They do not prove runtime equivalence or assess rendering or performance.

## Optional Linux window

Install the [POC dependencies](../poc/pure-rattle/README.md) and `wtype` and `wl-clipboard` for the private Wayland keyboard and clipboard. Run the complete suite with `./tests/conformance/run.sh --window`. With `run` set to an existing conformance output directory, these commands reuse its bundles.

```sh
./tests/conformance/window.sh "$run"
./runtime/rattle/build.sh
./out/rattle-window/desktop < "$run/counter.rshb"
./out/rattle-window/desktop < "$run/board.rshb"
./out/rattle-window/desktop < "$run/styled.rshb"
./out/rattle-window/desktop < "$run/mirror.rshb"
./out/rattle-window/desktop < "$run/form.rshb"
./out/rattle-window/desktop < "$run/tasks.rshb"
./out/rattle-window/desktop < "$run/queue.rshb"
```

[Layout](../runtime/rattle/src/layout.rt) stacks the root and columns vertically, divides rows evenly and uses the same rectangles for drawing and pointer hits. It rejects layouts that do not fit. The host rejects embedded NULs, missing glyphs and oversized labels. It repaints changed old and new bounds, then submits the rectangles together. SDL may update a larger region.

The [window test](../tests/conformance/window.py) compares private Sway captures against a separate `--full` run and checks the actual click trace against Rust. The Rust test compares retained pixels with a fresh tree and backing store at the same viewport. The two engines use different font sizes and spacing. Cross-engine comparisons cover node content, keys, parents, slots, and transitions. They do not require identical pixels.

The [test input method](../tests/conformance/ime.c) uses the private compositor’s input-method-v2 protocol to send preedit, cancellation and committed UTF-8 through SDL. [Form checks](../tests/conformance/controls.py) compare the resulting committed values against Rust after each step. The editing suite also checks selection endpoints, replaces selected text through the IME, and exchanges test text with wl-copy and wl-paste on the private Wayland socket. It does not exercise the candidate dictionaries of a specific desktop IME.

### Linux FFI boundary

The [host](../runtime/rattle/platform/linux/main.rt) owns the SDL window and Cairo image. SDL borrows the ARGB32 pixels for an ARGB8888 surface, with Cairo's stride and the current pixel height. The host flushes Cairo before blitting and reacquires SDL's borrowed window surface for each presentation. Rectangle storage remains live through the synchronous call. On resize and exit the host destroys the borrowing surface before the image. On exit it also destroys the window and quits SDL. The [event adapter](../runtime/rattle/platform/linux/events.c) reads the SDL union on the stack and copies up to 512 text bytes before SDL can reuse the event storage. It also translates wheel direction and key events. The grapheme helper reads a bounded UTF-8 slice and uses at most 513 Pango cursor entries.

[Painting](../runtime/rattle/platform/linux/paint.rt) passes NUL-terminated font descriptions and explicit UTF-8 text byte counts. It releases each font description, layout and Cairo context before returning. Host errors go to stderr with exit code 2. The C image links directly to the native libraries. The compiler embeds AnTT built with Rust. The window uses the standalone `--unproved` link and has no proof verdict. Inspect the image map, imports, symbols, dynamic dependencies and loaded libraries in the window evidence directory.
