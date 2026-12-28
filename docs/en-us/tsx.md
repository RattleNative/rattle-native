# Rattle Native · TSX, components, and data

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[Getting started](README.md)

## Share state between inputs

Both inputs in [Mirror](../../examples/mirror.tsx) bind to one string signal. Editing either updates the other and the label. A stable `key` lets the CLI address each control.

```tsx
import { App, Button, Input, Text, signal } from "@rattlenative/core";

const word = signal("");

export default (
  <App title="Mirror">
    <Input key="first" bind={word} placeholder="First" />
    <Input key="second" bind={word} placeholder="Second" />
    <Text>Result • {word.value}</Text>
    <Button key="clear" onClick={() => word.clear()}>Clear</Button>
  </App>
);
```

```sh
./rattle-native inspect examples/mirror.tsx "@first=Hello" @clear
```

Look for `Result • Hello` and then an empty value. Use `computed` for derived values, such as the sum of two scores. Keep signal declarations at module scope.

## Compile TSX and Tailwind

The default checker is `tsgo`. Set `RTN_TS_ENGINE=tsrs` to try the Rust port. Both use Node.js at build time. Inspect the generated DSL, build a bundle, then open it directly.

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

Use static `className` strings and define colors in [theme.css](../../tsx/theme.css). Supported Tailwind utilities become native styles. Unsupported classes fail the build. The runtime draws the UI without a browser, JavaScript, or GPUI.

Try [semantic Tailwind colors](../../README.md#semantic-tailwind-colors) in the software window. Pass `--theme-pair` to both commands and press F6. The background, text, button and input border switch palettes. A literal color such as `bg-[#0f766e]` stays fixed.

Open [Studio notes](../../README.md#styled-controls-in-the-software-window) to try Button, Input, Card and Badge from `@rattlenative/ui`. Use `--disabled=clear` to preview a disabled button. Paste multiple lines into the title field to see the validation border.

Resize the [layout example](../../README.md#responsive-rows-and-measured-labels). The input takes the remaining width beside a fixed button. Use `items-center` for vertical alignment in a row and `justify-end` to move controls to the right. With `--measure`, `w-fit` sizes literal labels at build time. Leave dynamic text flexible.

In [Field notes](../../examples/wrap.tsx), `flex-wrap` moves buttons to the next line when the row runs out of space. Try Shift+Tab before resizing to follow the focused button. On Text, use `truncate` for a single line or `line-clamp-1` through `line-clamp-6` to limit the number of lines. The software window reserves those lines and keeps the full value.

In the [travel journal](../../examples/flex.tsx), use `flex-1` to share space from a zero content width, `grow` to expand from a declared width, and `shrink-0` to protect a badge. The live window measures `h-auto` Text at the available width. Combine it with `line-clamp-4` to let the excerpt grow from one to four lines.

In the [sprint overview](../../examples/grid.tsx), `grid-cols-1 sm:grid-cols-2 md:grid-cols-3` changes the layout at window widths of 640 and 768 logical pixels. At 640, `sm:col-span-full` gives the last card its own row. At 768, `md:col-span-1` puts it beside the other two. Type a note and resize the window to check that the draft and focus stay with the controls.

In the [team workspace](../../examples/shell.tsx), type an update and widen the window to 768 logical pixels. The toolbar (`md:hidden`) gives way to the sidebar (`hidden md:flex`). Choose **Preview**, narrow the window, and choose **Draft**. The same editor keeps your text. The badge uses `hidden sm:block` to appear at 640. Hidden controls take no space and are skipped by Tab.

Run the [project inbox](../../examples/inbox.tsx) in the [software window](../../README.md#styled-task-inbox) with `--demo-rows=10000`. Search for `10000`, remove the matching task, then enter `Review 10000` in **New task** and press Enter. Press F6 to switch themes. The list uses `gap-3` between rows and `item` for padding and rounded corners. Closing the window discards changes.

Add `--scroll-area=queue` to the `rattle-window` command to keep the form visible. Press End before focusing a field. The list shows task 10,000 and you can search without scrolling back to the top.

In [Task explorer](../../examples/streams.tsx), wrap each task list in [ScrollArea](../../README.md#independent-lists-with-scrollarea) from `@rattlenative/core`. Use `flex-1` to fill a column or `h-32` for a fixed height. Scroll each pane, open **Summary**, then choose **Back to lists**. Stable keys restore each position. The right filter affects only its pane. Both panes share checkbox changes.

In [Library explorer](../../examples/book-grid.tsx), a `ScrollArea` wraps one `DataTable` with `paging="sqlite"`. Set `visibleRows` to keep eight rows below the fixed header. Try the [software window](../../README.md#paged-books-with-scrollarea) on a separate copy of 100,000 sample books. Click a title or page count, press Enter to save or Esc to cancel, then use **Undo** and **Redo** to revisit saved edits.

In [Study log](../../examples/session-grid.tsx), use the [arrow keys](../../README.md#keyboard-navigation-in-a-paged-table) to move between cells. Press Enter to edit **Minutes** and Enter again to save. **Session ID** is read-only. Press Tab and search for `Day 07` to find a session by its hidden day field.

Click a header to sort, or drag its divider to resize the neighboring columns. To [paste a range](../../README.md#sorting-and-pasting-a-range), drag between cells or use Shift+Arrow, then press Ctrl+V. Each row needs one tab-separated value per editable column in the selection. Ctrl+Z undoes the whole batch.

With a cell focused, hold Shift and press Page Up, Page Down, Home or End to extend the selection across pages. Ctrl+A selects every matching row. Ctrl+C copies displayed values as TSV, including read-only cells. The clipboard stays unchanged above 1,024 rows or 1 MiB. Paste up to 32 selected rows at once.

Click **−** on a header or press Ctrl+H to hide a column. **Show all** or Ctrl+Shift+H restores all columns. Hidden columns are skipped when copying and pasting. Hiding a column removes its sort key and filter.

Try [Project tracker](../../README.md#reordering-and-pinning-columns) with nine columns. Drag a header or press Ctrl+Left or Ctrl+Right to move a column within its group. Ctrl+P pins or unpins the focused column. Up to three columns can stay on the left. Use Shift+wheel or drag the bottom scrollbar to scroll by whole columns. A selection can include columns that have scrolled out of view.

Demo windows [remember the layout and support multiple filters](../../README.md#saving-a-layout-and-combining-filters). Reopen the same demo to restore column order, hidden fields, pins and widths. Ctrl+Shift+R resets the layout. Search terms, sort keys and filter values stay in the current session.

The demos run searches, sorts and filters in the background. While **Loading…** appears, the rows and count show the last completed query. Keep typing to replace the pending search or press Esc to cancel it. Wait for the results before editing rows.

Global search waits for a 120 ms pause in typing. Press Enter to skip the remaining wait. During IME composition, confirm the text first.

Press Page Down several times to try directional prefetch. While a page loads, the wheel and navigation keys still change the destination. Esc cancels the jump.

Press End, then Page Up to browse the filtered results from the bottom. The [paging benchmark](../../format/README.md#measuring-table-paging) measures how often the next page is ready and how long a refill takes.

The [SQLite page profiler](../../format/README.md#profiling-sorted-sqlite-pages) shows how long sorted queries take to return the first row and how many candidates the table reads to fill the page.

The [numeric filter benchmark](../../format/README.md#measuring-numeric-filters) measures the first filter on a fresh reader separately from later threshold changes and checks the results against independent SQL queries.

The [first-page benchmark](../../format/README.md#measuring-the-first-search-page) checks when a global search can reuse matches from counting to fill the first page.

For one- and two-character searches in source order, the worker checks every row but builds display records only for the first block of matches. The [short-search benchmark](../../format/README.md#measuring-short-searches) compares latency and private memory with the optional text cache switched off and on. The cache is off by default.

The [policy comparison](../../format/README.md#comparing-cache-policies) tests building on the first or second search and using `auto` to decide based on row count, lowercase text size and the cache budget.

The [short-search stress test](../../format/README.md#stress-testing-short-searches) checks long text, hidden columns, repeated edits and fallback at the cache limit.

With `RTN_TABLE_TEXT_CACHE=incremental`, the [experimental cache](../../format/README.md#incremental-updates-after-a-save) can refresh a single row after a save, undo or redo.

The [batch benchmark](../../format/README.md#chunked-updates-after-a-paste) compares `RTN_TABLE_TEXT_CACHE=chunked` with the other update strategies on 100,000 rows, including 32-row pastes, undo and redo. In `chunked` mode, the cache stores row IDs and offsets in one array. Each block of up to 256 rows keeps its own text buffer.

The [cache comparison](../../format/README.md#comparing-batch-cache-policies) checks long text, mixed fields and the 8 MiB boundary. Some tables fit only one of the two cache layouts.

Set `RTN_TABLE_TEXT_CACHE=adaptive` to try the experimental policy. It prefers blocks, falls back to a flat buffer if only that fits, and scans without caching when both exceed the budget. The default is unchanged. During a block build, the worker reuses one temporary buffer of up to 128 KiB and releases it at the end of the scan.

The [row length experiment](../../format/README.md#row-length-distributions) compares flat and block storage when the same average length hides different distributions.

The [search and edit experiment](../../format/README.md#search-and-edit-histories) measures what it costs to switch from flat storage to blocks on the first batch edit. Only the test build makes this switch.

With `adaptive`, the worker [combines changes across commits](../../format/README.md#combining-committed-row-ids) for up to 32 distinct rows, including undo and redo. A rollback preserves pending changes. A 33rd row forces a reload.

The [cache soak test](../../format/README.md#long-running-cache-sessions) tracks memory across repeated edits, undo, redo and reader replacement in one long-lived table session. Use `--baseline` to compare two `adaptive` builds in both orders and check that each search makes the same cache decision and reserves the same number of bytes.

The [reader memory check](../../format/README.md#measuring-sqlite-reader-memory) verifies that the previous SQLite reader closes before its replacement opens.

On Linux, the window can wake as soon as a page is ready. The [input latency test](../../format/README.md#measuring-input-to-presentation) compares this with 16 ms polling and measures when the compositor presents the page after a key press or mouse wheel event.

The [window cache comparison](../../format/README.md#comparing-cache-policies-in-a-window) measures presentation latency and private memory with the default settings and `adaptive`. It covers first and repeated searches, rapid typing, and searches after a 32-row paste, undo and redo.

The [search frequency test](../../format/README.md#comparing-search-frequency) compares the default, `second` and `adaptive` in fresh windows with one, two or three short searches, plus a separate FTS5-only workload.

The [multi-window test](../../format/README.md#measuring-memory-across-open-windows) compares memory and search latency with 1, 4, 8 and 16 open windows. In groups of two or more, it closes half the windows, repeats a search in the remaining windows and checks that all processes exit.

The [8 MiB cache limit test](../../format/README.md#testing-the-8-mib-cache-limit) uses multilingual text to check block and flat storage, fallback to scanning and memory after windows close. One extra byte after lowercasing pushes the block allocation over the limit.

The [allocator test](../../format/README.md#measuring-retained-allocator-pages) checks whether a failed cache build frees every block. It measures live Rattle allocations, SQLite memory use and private pages that each allocator can release.

The [release experiment](../../format/README.md#timing-a-single-release-on-cache-overflow) measures latency and memory use for the first and subsequent searches when the worker returns unused memory once after a cache overflow.

The [build comparison](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery) isolates the cost of releasing memory and checks that a failed block build can recover on the next search with a flat cache.

The [worker experiment](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build) tests releasing unused memory once when a failed cache build leaves the reader scanning for the rest of the snapshot. It keeps memory available for a flat retry.

The [concurrent window test](../../format/README.md#concurrent-window-searches-under-memory-pressure) starts searches together in four or eight windows and measures memory use and time to presentation under normal conditions and memory pressure.

The [memory pressure sweep](../../format/README.md#repeated-searches-at-different-memory-limits) reuses the same eight-window setup for nine searches per window. It compares three memory allowances with a run that has no soft limit.

The [fixed-allowance test](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance) compares two, four and eight windows across two data sizes. It checks whether the reader skips a cache build or starts one and reaches the limit.

The [first-search diagnostic](../../format/README.md#diagnosing-the-first-search) repeats the same binary to measure timing variation, then times SQLite reads, cache construction and memory release in separate instrumented runs.

The [SQLite scan comparison](../../format/README.md#comparing-sqlite-scan-plans) checks result order, field validation and cancellation, then measures the cost of sorting after a table scan.

The [match-only sort experiment](../../format/README.md#sorting-only-matching-rows) compares three readers and checks how dense results and cache reuse affect the scan.

The [position bitmap experiment](../../format/README.md#dense-searches-with-a-position-bitmap) tests dense searches, first-page ordering and memory use at 100,000 rows.

The [three-sample experiment](../../format/README.md#selecting-a-scan-with-three-samples) checks when a first search can build the cache in one scan and how the reader handles a wrong estimate.

Shift+click a header or press Ctrl+Shift+S to add a sort key, reverse it or remove it. The numbers show priority. Ctrl+click a header or press Ctrl+F in a cell to filter that field. Enter applies a substring or integer comparison such as `>=14`. All filters must match. Submit a blank to remove one condition or press Ctrl+Shift+F outside the editor to clear them all.

## Navigate with the keyboard

Use [layers](../../examples/layers.tsx) to try a menu inside a dialog and [search](../../examples/search.tsx) to open a command palette with Ctrl+K. The styled controls come from `@rattlenative/ui`.

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab and Shift+Tab move focus. Use the arrow keys to highlight an option and Enter to accept. Escape closes the top layer. Changes to bound fields survive dismissal. For a Cancel button that discards changes, edit a separate draft signal.

## Connect Rust and SQLite

The [planner](../../examples/planner.tsx) uses `model` and `relation` to associate tasks with projects and tags. A `query` uses `lookup` to display the project name while each task keeps its ID.

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

Use `request` for typed Rust commands and `requestRow` for a specific record. After changing the Rust schema, run `./rattle-native bindings` to regenerate the TSX types. Reopen the same data directory to see saved records.

## Page through a DataTable

Use a fresh demo directory. The [editable example](../../examples/table.tsx) loads eight books. The [paged reader](../../examples/paged.tsx) opens the same store. To try the two-column layout below, replace only the table in the reader.

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

Click a header to cycle through ascending, descending, and source order. Ties keep their original order. Page Up and Page Down move the selection. The wheel scrolls without changing the ID in `bind`.

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

With `paging="sqlite"`, SQLite filters and sorts all matches. `count` reports the full result size. The runtime keeps only `visibleRows` records per table (1–32, default 8). Substring searches and large offsets can still scan many records.

Use `persist` or `model`. Paged collections support paged tables and `count`. Use the default in-memory mode for lists, charts, or other aggregates. Reopen the viewer after an external write.

### Edit a cell

Columns are read-only by default. Set `editable: true` on individual source fields. IDs and lookup fields stay read-only. Text must fit on one line in 512 UTF-8 bytes. Numbers must be signed 64-bit integers.

In `./rattle-native demo-paging`, double-click a title or page count. You can also focus a row and press F2. Enter or a click outside the cell saves. Tab saves and advances to the next editable field in that row. Esc discards the current draft. If validation fails, correct the highlighted value or press Esc.

The following command edits book #1 in a temporary store and searches for its new title. The result should show one match with 543 pages.

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![The editor keeps an invalid page count for correction](../paged-edit.png)

### Paste and undo a batch

The library example uses `required: true` to reject blank titles and `maxLength: 120` to limit titles to 120 Unicode code points. The 512-byte limit still applies. For page counts, `min: 1` and `max: 5000` include both endpoints.

Focus a row and press Ctrl+V to paste tab-separated values. Each line fills editable columns from left to right, skipping ID and Author. All lines must have the same number of fields and fit in the loaded rows. A validation or database error cancels the whole batch.

Outside text editors, Ctrl+Z undoes a saved batch and Ctrl+Y or Ctrl+Shift+Z redoes it. The runtime keeps the last 32 saves until reload or exit. A new change clears redo history. This Bash example pastes three rows, undoes the batch, and reapplies it.

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![An invalid page count in row 2 leaves the previously saved rows unchanged](../paged-batch.png)

Run `./rattle-native bench-paging --edits` to compare paste, undo, and redo on 100,000 books with and without FTS5. Each case uses a private database under `out/`. The CSV reports median and p95 runtime latency in milliseconds for 40 samples after four warmups. It excludes setup and drawing. On Linux, RSS in KiB measures the entire process, sampled between batches. The run queue percentage estimates time waiting for CPU scheduling.

**Experimental desktop write queue.** Try `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` with temporary data. Saving stays synchronous by default. The queue works with `run` on paged SQLite tables. It accepts up to eight commands including the active one and reports overflow. Edits, pastes, undo, and redo run in order. The table updates only after each commit. Other input may wait for the queue to drain.

Closing waits for accepted writes. A failure keeps the window open and cancels later queued commands. Press Ctrl+S to retry only the failed command or Esc to acknowledge the error and return to the draft. Close again when ready.

### Search while typing

In `./rattle-native demo-paging`, type `Rust`. An amber underline marks the draft. After 120 ms without edits, a read-only worker searches SQLite. Press Enter to skip the remaining wait. Another edit cancels the previous search. The table and count update together. If the query fails, the previous filter and results stay in place.

| Pending · 100,000 books | Applied · 20,000 matches |
| --- | --- |
| ![Pending · 100,000 books](../filter-pending.png) | ![Applied · 20,000 matches](../filter-applied.png) |

Inputs used by host commands or list submissions stay synchronous, as do `inspect`, sorting, and scrolling. In the benchmark, `deferred_edit` measures queuing an edit and `longest_poll_per_search` measures the longest call to `poll_filters` for each search. Neither measures time until results appear.

### Navigate by result position

The first command filters the sample catalog to 20,000 books, sorts by page count, then selects the last and first results. `@catalog:index:0` always selects the first match in the current order. Use `@catalog:select:104` to select a specific book by ID when it matches.

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

The second command measures search, scrolling between adjacent pages, and alternating Home and End. It reports median and 95th percentile runtime latency in microseconds, excluding setup and drawing. Neighboring pages use the current row as a cursor. Large jumps can still scan many rows.

### Index a SQLite catalog with FTS5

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

## Package a screen

Run `cargo build --locked`. Copy `target/debug/rattle-native` and the compiled bundle to a compatible desktop with the native libraries installed. Run `./rattle-native run tailwind.tsx.rshb` from the directory containing both files.

[Getting started](README.md)
