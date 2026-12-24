//! Retained CPU drawing for hosts that manage their own window and event loop.
//! Enable `desktop` for Cairo, or only `software-drawing` for a window-independent Rust backend.
//!
//! ```
//! use rattle_native::desktop::drawing::{Bounds, Canvas, Error, Font, Slot, Viewport};
//! # fn main() -> Result<(), Error> {
//! let mut canvas = Canvas::new(Viewport { size: (180, 42), pixels: (360, 84) })?;
//! canvas.set_background(0x151822);
//! let text = canvas.text_context();
//! let font = Font::new("Monospace", 15.);
//! let row = |i: usize| Bounds::new(0., i as f64 * 21., 180., 21.);
//! for (i, label) in ["first", "second"].iter().enumerate() {
//!     let run = text.layout(label, font)?;
//!     canvas.set_layer(Slot::Content(i), row(i), |l| {
//!         l.text((0., row(i).y), &run, 0xffffff);
//!     })?;
//! }
//! canvas.replay_full()?;
//!
//! let edited = text.layout("updated", font)?;
//! let damage = canvas.set_layer(Slot::Content(1), row(1), |l| {
//!     l.text((0., row(1).y), &edited, 0xffffff);
//! })?;
//! canvas.replay(damage.as_slice())?;
//! let pixels = canvas.pixels()?;
//! assert_eq!(pixels.bytes().len(), pixels.stride * 84);
//! # Ok(())
//! # }
//! ```

use super::display::{self, Command, DisplayList};
pub use super::display::{Bounds, Ink, Pixels, Viewport};
#[cfg(feature = "desktop")]
use super::{cairo_backend::CairoBackend as Renderer, layout};
#[cfg(feature = "desktop")]
use pangocairo::{cairo, pango};

#[cfg(not(feature = "desktop"))]
mod software;
#[cfg(not(feature = "desktop"))]
use software::Renderer;
#[cfg(not(feature = "desktop"))]
pub use software::{TextContext, TextRun};
#[cfg(feature = "desktop")]
type Stored = layout::TextRun;
#[cfg(not(feature = "desktop"))]
type Stored = TextRun;
use std::fmt;

#[derive(Debug)]
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}

fn backend_error(error: impl fmt::Display) -> Error {
    Error(error.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Native-endian 0xAARRGGBB with premultiplied alpha. Byte order is
    /// B, G, R, A on little-endian hosts and A, R, G, B on big-endian hosts.
    Argb32Premultiplied,
}

/// Exclusive borrow of the retained pixels. Drop before replaying or resizing.
pub struct PixelBuffer<'a> {
    #[cfg(feature = "desktop")]
    data: cairo::ImageSurfaceData<'a>,
    #[cfg(not(feature = "desktop"))]
    data: &'a mut [u8],
    /// Distance in bytes between row starts, including any padding.
    pub stride: usize,
    pub format: PixelFormat,
}

impl PixelBuffer<'_> {
    pub fn bytes(&self) -> &[u8] {
        &self.data[..]
    }

    /// For presenters such as SDL that require a mutable slice. Writes change
    /// retained pixels until the next replay covering them.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.data[..]
    }
}

/// A font with an absolute size in logical units.
#[derive(Debug, Clone, Copy)]
pub struct Font<'a> {
    pub family: &'a str,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
}

impl<'a> Font<'a> {
    pub const fn new(family: &'a str, size: f64) -> Self {
        Self {
            family,
            size,
            bold: false,
            italic: false,
        }
    }
}

/// Physical alignment of lines in a bounded label.
#[derive(Clone, Copy, Debug)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl TextContext {
    /// Wrap a display label within a logical width and ellipsize its last
    /// visible line. Use layout() for editable text with caret positions.
    pub fn layout_clamped(
        &self,
        text: &str,
        font: Font<'_>,
        width: f64,
        lines: u8,
        align: TextAlign,
    ) -> Result<TextRun, Error> {
        if !(1..=6).contains(&lines) {
            return Err(Error("invalid label line count".into()));
        }
        self.paragraph(text, font, width, Some(lines), align)
    }

    /// Wrap a display label to its full content height at a logical width.
    pub fn layout_wrapped(
        &self,
        text: &str,
        font: Font<'_>,
        width: f64,
        align: TextAlign,
    ) -> Result<TextRun, Error> {
        self.paragraph(text, font, width, None, align)
    }

    fn paragraph(
        &self,
        text: &str,
        font: Font<'_>,
        width: f64,
        lines: Option<u8>,
        align: TextAlign,
    ) -> Result<TextRun, Error> {
        if !(1.0..=4096.0).contains(&width) {
            return Err(Error("invalid label width".into()));
        }
        #[cfg(not(feature = "desktop"))]
        {
            self.shape(text, font, Some((width as f32, lines, align)))
        }
        #[cfg(feature = "desktop")]
        {
            let run = self.layout(text, font)?;
            run.0.set_width((width * SCALE) as i32);
            run.0.set_wrap(pango::WrapMode::WordChar);
            if let Some(limit) = lines {
                run.0.set_ellipsize(pango::EllipsizeMode::End);
                run.0.set_height(-i32::from(limit));
            }
            run.0.set_alignment(match align {
                TextAlign::Left => pango::Alignment::Left,
                TextAlign::Center => pango::Alignment::Center,
                TextAlign::Right => pango::Alignment::Right,
            });
            Ok(run)
        }
    }
}

/// A cloneable handle to the canvas's current text metrics.
#[cfg(feature = "desktop")]
#[derive(Clone)]
pub struct TextContext(pango::Context);

#[cfg(feature = "desktop")]
const SCALE: f64 = pango::SCALE as f64;

#[cfg(feature = "desktop")]
impl TextContext {
    /// Shape one unwrapped paragraph with automatic direction disabled. Place
    /// separate runs at cell origins to control advances, including wide cells.
    pub fn layout(&self, text: &str, font: Font<'_>) -> Result<TextRun, Error> {
        if text.contains('\0') || text.len() > i32::MAX as usize || font.family.contains('\0') {
            return Err(Error("invalid text or font family".into()));
        }
        if !(0. < font.size && font.size * SCALE <= i32::MAX as f64) {
            return Err(Error("invalid font size".into()));
        }
        let mut desc = pango::FontDescription::new();
        desc.set_family(font.family);
        desc.set_absolute_size(font.size * SCALE);
        if font.bold {
            desc.set_weight(pango::Weight::Bold);
        }
        if font.italic {
            desc.set_style(pango::Style::Italic);
        }
        let layout = pango::Layout::new(&self.0);
        layout.set_font_description(Some(&desc));
        layout.set_auto_dir(false);
        layout.set_single_paragraph_mode(true);
        layout.set_text(text);
        Ok(TextRun(layout))
    }
}

/// Immutable, cheaply cloned and reusable across frames on the same target.
/// Old runs remain measurable after resize but cannot be recorded on the new target.
#[cfg(feature = "desktop")]
#[derive(Clone, Debug)]
pub struct TextRun(pango::Layout);

#[cfg(feature = "desktop")]
impl TextRun {
    /// Logical width and height before clipping.
    pub fn size(&self) -> (f64, f64) {
        let (w, h) = self.0.size();
        (w as f64 / SCALE, h as f64 / SCALE)
    }

    /// Strong caret relative to the run origin, in logical units. The index is
    /// a UTF-8 byte offset. Invalid boundaries and clamped labels return None.
    pub fn cursor(&self, byte: usize) -> Option<Bounds> {
        if self.0.width() >= 0 || !self.0.text().is_char_boundary(byte) {
            return None;
        }
        let r = self.0.cursor_pos(byte as i32).0;
        Some(Bounds::new(
            r.x() as f64 / SCALE,
            r.y() as f64 / SCALE,
            r.width() as f64 / SCALE,
            r.height() as f64 / SCALE,
        ))
    }
}

/// Paint order is background, numbered content layers in ascending order, overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Background,
    Content(usize),
    Overlay,
}

/// A command recorder. Coordinates, radii and line widths are in logical units.
pub struct Layer<'a> {
    inner: &'a mut display::Layer<Stored>,
    context: &'a TextContext,
    stale: &'a mut bool,
}

impl Layer<'_> {
    pub fn fill(&mut self, bounds: Bounds, radius: f64, ink: impl Into<Ink>) {
        self.inner.fill(bounds, radius, ink);
    }

    pub fn stroke(&mut self, bounds: Bounds, radius: f64, width: f64, ink: impl Into<Ink>) {
        self.inner.stroke(bounds, radius, width, ink);
    }

    pub fn polyline(&mut self, points: &[(f64, f64)], width: f64, ink: impl Into<Ink>) {
        self.inner.commands.push(Command::Polyline {
            points: points.into(),
            width,
            ink: ink.into(),
        });
    }

    /// Draw a cached run with its top left at an absolute logical position.
    /// A run from another target causes the entire layer replacement to fail.
    pub fn text(&mut self, origin: (f64, f64), run: &TextRun, ink: impl Into<Ink>) {
        #[cfg(feature = "desktop")]
        let captured =
            (run.0.context() == self.context.0).then(|| layout::TextRun::capture(&run.0));
        #[cfg(not(feature = "desktop"))]
        let captured = run.capture(self.context);
        if let Some(run) = captured {
            self.inner.text(origin, run, ink);
        } else {
            *self.stale = true;
        }
    }

    /// Intersect the current clip for the duration of this closure.
    pub fn clipped(&mut self, bounds: Bounds, record: impl FnOnce(&mut Layer<'_>)) {
        self.inner.clipped(bounds, |inner| {
            record(&mut Layer {
                inner,
                context: self.context,
                stale: self.stale,
            })
        });
    }
}

/// A retained target. Record changes first, then replay the affected rectangles.
pub struct Canvas {
    list: DisplayList<Stored>,
    backend: Renderer,
    context: TextContext,
}

impl Canvas {
    /// All dimensions must be nonzero. The initial background is opaque black.
    pub fn new(viewport: Viewport) -> Result<Self, Error> {
        let (w, h) = viewport.size;
        let (pw, ph) = viewport.pixels;
        if [w, h, pw, ph].contains(&0) || pw > i32::MAX as u32 || ph > i32::MAX as u32 {
            return Err(Error("invalid canvas dimensions".into()));
        }
        let mut list = DisplayList::new(viewport);
        list.background.commands.push(Command::Clear(0));
        Ok(Self {
            list,
            #[cfg(feature = "desktop")]
            context: {
                // A weak default direction can still flip an RTL-leading
                // paragraph even with layout auto-direction disabled.
                let context = layout::text_context(viewport).map_err(backend_error)?;
                context.set_base_dir(pango::Direction::Ltr);
                TextContext(context)
            },
            #[cfg(not(feature = "desktop"))]
            context: TextContext::new(),
            backend: Renderer::new(viewport.pixels).map_err(backend_error)?,
        })
    }

    pub fn viewport(&self) -> Viewport {
        self.list.viewport
    }

    /// Cache this handle and its runs until [Self::resize] returns `Ok(true)`.
    pub fn text_context(&self) -> TextContext {
        self.context.clone()
    }

    /// A change of either size discards all layers, text context and pixels. Record the new
    /// scene and replay it in full. An unchanged or invalid viewport preserves it.
    pub fn resize(&mut self, viewport: Viewport) -> Result<bool, Error> {
        if viewport == self.viewport() {
            return Ok(false);
        }
        *self = Self::new(viewport)?;
        Ok(true)
    }

    /// Set the opaque 0xRRGGBB base used on subsequent replays.
    pub fn set_background(&mut self, rgb: u32) {
        self.list.background.commands[0] = Command::Clear(rgb);
    }

    /// Replace one layer, clipping its commands to `bounds`. The returned device
    /// rectangle covers both the old and new locations. Offscreen layers still
    /// occupy their slot and skip the recording closure. Content indices start
    /// at zero and may append without gaps.
    pub fn set_layer(
        &mut self,
        slot: Slot,
        bounds: Bounds,
        record: impl FnOnce(&mut Layer<'_>),
    ) -> Result<Option<Pixels>, Error> {
        let coverage = self.viewport().rect(bounds, 0.);
        let mut next = display::Layer::empty();
        next.coverage = coverage;
        if let Slot::Content(index) = slot
            && index > self.list.nodes.len()
        {
            return Err(Error("content index would leave a gap".into()));
        }
        if slot == Slot::Background {
            next.commands.push(self.list.background.commands[0].clone());
        }
        if coverage.is_some() {
            let mut stale = false;
            next.clipped(bounds, |inner| {
                record(&mut Layer {
                    inner,
                    context: &self.context,
                    stale: &mut stale,
                })
            });
            if stale {
                return Err(Error(
                    "text run belongs to another canvas or viewport".into(),
                ));
            }
        }
        let previous = match slot {
            Slot::Background => &mut self.list.background,
            Slot::Content(index) if index == self.list.nodes.len() => {
                self.list.nodes.push(next);
                return Ok(coverage);
            }
            Slot::Content(index) => &mut self.list.nodes[index],
            Slot::Overlay => &mut self.list.overlay,
        };
        let damage = match (previous.coverage, coverage) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (old, new) => old.or(new),
        };
        *previous = next;
        Ok(damage)
    }

    /// Drop numbered layers, preserving the background and overlay. Replay the
    /// affected region after rebuilding the content.
    pub fn clear_content(&mut self) {
        self.list.nodes.clear();
    }

    /// Repaint the union once. Empty and out-of-bounds regions have no effect.
    pub fn replay(&mut self, damage: &[Pixels]) -> Result<(), Error> {
        let (w, h) = self.viewport().pixels;
        let clipped: Vec<_> = damage
            .iter()
            .filter_map(|r| {
                let w = r.w.min(w.saturating_sub(r.x));
                let h = r.h.min(h.saturating_sub(r.y));
                (w > 0 && h > 0).then_some(Pixels { w, h, ..*r })
            })
            .collect();
        self.list
            .replay(&mut self.backend, &clipped)
            .map_err(backend_error)
    }

    /// Use for the first frame and full redraws, including window exposure.
    pub fn replay_full(&mut self) -> Result<(), Error> {
        self.replay(&[self.viewport().full()])
    }

    /// Borrow the device buffer for presentation. The canvas cannot be
    /// modified while the buffer is in use.
    ///
    /// ```compile_fail
    /// # use rattle_native::desktop::drawing::Canvas;
    /// # fn present(canvas: &mut Canvas) {
    /// let pixels = canvas.pixels().unwrap();
    /// canvas.replay_full().unwrap();
    /// let _ = pixels.bytes();
    /// # }
    /// ```
    pub fn pixels(&mut self) -> Result<PixelBuffer<'_>, Error> {
        Ok(PixelBuffer {
            #[cfg(not(feature = "desktop"))]
            stride: self.viewport().pixels.0 as usize * 4,
            #[cfg(feature = "desktop")]
            stride: self.backend.surface.stride() as usize,
            format: PixelFormat::Argb32Premultiplied,
            #[cfg(feature = "desktop")]
            data: self.backend.surface.data().map_err(backend_error)?,
            #[cfg(not(feature = "desktop"))]
            data: self.backend.pixels(),
        })
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use super::*;

    #[test]
    fn replay_and_borrow_preserve_source_row_padding() {
        let vp = Viewport {
            size: (3, 2),
            pixels: (3, 2),
        };
        let mut canvas = Canvas::new(vp).unwrap();
        // A normal ARGB32 allocation often has no padding. Force four extra bytes.
        canvas.backend.surface =
            cairo::ImageSurface::create_for_data(vec![0xa5u8; 32], cairo::Format::ARgb32, 3, 2, 16)
                .unwrap();
        canvas.set_background(0x123456);
        canvas.replay_full().unwrap();
        {
            let mut buf = canvas.pixels().unwrap();
            assert_eq!(buf.stride, 16);
            for row in buf.bytes().chunks_exact(buf.stride) {
                assert_eq!(&row[..12], 0xff123456u32.to_ne_bytes().repeat(3));
                assert_eq!(&row[12..], &[0xa5; 4]);
            }
            buf.bytes_mut()[..4].copy_from_slice(&0xff000000u32.to_ne_bytes());
        }
        canvas.set_background(0xabcdef);
        canvas
            .replay(&[Pixels {
                x: 0,
                y: 1,
                w: 3,
                h: 1,
            }])
            .unwrap();
        let buf = canvas.pixels().unwrap();
        assert_eq!(&buf.bytes()[..4], &0xff000000u32.to_ne_bytes());
        assert_eq!(&buf.bytes()[16..28], 0xffabcdefu32.to_ne_bytes().repeat(3));
        assert_eq!(&buf.bytes()[28..], &[0xa5; 4]);
    }
}

#[test]
fn clamped_labels_respect_line_limits_and_leave_editable_runs_unchanged() {
    let canvas = Canvas::new(Viewport {
        size: (180, 120),
        pixels: (180, 120),
    })
    .unwrap();
    let ctx = canvas.text_context();
    let font = Font::new("Sans", 16.);
    let label = "Collect notes 收集筆記 and review a verylongunbrokenword";
    let plain = ctx.layout(label, font).unwrap();
    let shape = |width, lines| ctx.layout_clamped(label, font, width, lines, TextAlign::Left);
    let one = shape(90., 1).unwrap();
    let two = shape(90., 2).unwrap();
    assert!(one.size().0 <= 90. && two.size().0 <= 90.);
    // Fallback fonts can make one line taller than another.
    assert!(two.size().1 > one.size().1);
    #[cfg(feature = "desktop")]
    for (run, count) in [(&one, 1), (&two, 2)] {
        assert_eq!(run.0.line_count(), count);
        assert!(run.0.is_ellipsized());
    }
    let full = ctx
        .layout_wrapped(label, font, 90., TextAlign::Left)
        .unwrap();
    let wide = ctx
        .layout_wrapped(label, font, 900., TextAlign::Left)
        .unwrap();
    assert!(full.size().1 > two.size().1 && wide.size().1 < full.size().1);
    assert!(full.cursor(0).is_none() && two.cursor(0).is_none());
    assert!(plain.cursor(label.len()).is_some() && plain.size().0 > 90.);
    assert!(shape(90., 0).is_err() && shape(90., 7).is_err());
    assert!(shape(f64::NAN, 2).is_err() && shape(0., 2).is_err());
}
