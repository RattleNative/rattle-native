# Maintaining the software drawing backend

Rattle Native provides the public `desktop::drawing` interface for retained layers, damage, font layout, rasterization and pixel storage. Host applications supply the window, event loop and input methods. Both backends support the same public drawing interface.

## Build and verify

Use `default-features = false` with `software-drawing`. Check the resolved feature tree if another dependency enables `desktop`, which selects the Cairo implementation even when both are enabled.

```sh
cargo test --locked --no-default-features --features software-drawing
cargo test --locked --no-default-features --features desktop
cargo test --locked --no-default-features --features desktop,software-drawing
tests/drawing-consumer.sh
cargo bench --locked --no-default-features --features software-drawing --bench drawing
```

The [external consumer](../tests/drawing-consumer.sh) runs the same two-row host in separate Cargo invocations. Pass `software-drawing` to test only the Rust backend on a machine without the Cairo and SDL development libraries. The three-scale example also runs under `cargo test` for each backend.

The benchmark uses 96 × 26 cached cells of 9 × 21 logical units and reserves 38 units above the grid. It replays either all 26 rows or one unchanged row and checks that their final pixel checksums match. With `desktop` enabled the software benchmark skips timing to avoid reporting Cairo results. It times nine batches after warmup and reports the median per replay. It excludes shaping, command recording, the window system and uploads. Compare checksums only with the same fonts, toolchain and dependencies.

The final three cases redraw an 18-pixel strip of a horizontally scrolled line with 64, 1,024 or 8,192 characters. Each compares the retained pixels with a full redraw. The scroll position stays fixed during timing.

For runs of at least 64 glyphs, the first replay records the horizontal extent of each rasterized glyph. Prefix maxima of the right edges and suffix minima of the left edges let subsequent replays find a conservative range with two binary searches. This preserves drawing order even when marks and negative bearings overlap earlier glyphs. The index stores two 32-bit edges per glyph. Changing the baseline or either device scale rebuilds it, so the strip timings exclude that work.

## Profiling fractional fills and glyph masks

Use the benchmark to compare full and partial replays at each device scale. Repeated runs help distinguish a change to the renderer from differences in system load. For interactive hosts, measure presentation and input latency separately.

## Invariants and limits

- Clear the bounding rectangle of nonempty clipped damage. Replay each visible layer once. Publish only the requested spans to preserve pixels in gaps. Keep the scratch surface separate from caller-mutable native-endian ARGB pixels.
- Opaque square-corner fills with integral left and right edges can write fully covered scanlines directly. Keep fractional top and bottom edges on the masked tiny-skia path. Removing the mask can change edge rounding. Distant dirty rectangles can still trigger a large clear.
- With equal device scales, clip monochrome glyph masks once before blending rows. Color glyphs and unequal scales use Swash pixel callbacks. The tests compare fractional fills with the masked reference path and exercise negative glyph bearings, clipped rows and partial opacity.
- Both drawing backends use a left-to-right paragraph base with bidirectional spans. The software renderer normalizes paragraph separators without changing UTF-8 byte boundaries and prefixes an internal direction mark only when cosmic-text detects an RTL paragraph. Caret offsets always refer to the caller’s original text. Within a grapheme cluster, caret placement may differ by backend.
- The sparse damage regression test compares exact bytes on the software backend. In the Cairo backend, a clipped antialiased edge differed by one channel level between partial and full redraws on Linux. Keep that difference in mind when adding cross-backend checks.
- Verify fonts, blank cells, wide characters, combining marks, fallback, complex scripts and cursor positions on the target OS. The software backend uses system fonts. Its layout metrics can differ from Pango.
- The renderer retains roughly nine bytes per device pixel before glyph caches and window buffers. Benchmark the full viewer separately before making a default change.

## Integration checks

For a host that draws text controls or a terminal, check composition and selection in mixed-direction text. Use the same logical caret position to place the platform candidate window. When the device scale changes, recreate text runs after the canvas resizes, then compare incremental updates against fresh renders. Test actual input methods and movement between displays on each supported OS.
