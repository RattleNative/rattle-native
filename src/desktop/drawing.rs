//! Retained CPU drawing for hosts that manage their own window and event loop.
//! Enable the `desktop` feature. No SDL initialization is needed for drawing.

pub use super::display::{Bounds, Pixels, Viewport};
use super::{
    cairo_backend::CairoBackend,
    display::{Command, DisplayList},
    layout::TextRun,
};
use pangocairo::cairo;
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
    data: cairo::ImageSurfaceData<'a>,
    /// Distance in bytes between row starts, including any padding.
    pub stride: usize,
    pub format: PixelFormat,
}

impl PixelBuffer<'_> {
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// For presenters such as SDL that require a mutable slice. Writes change
    /// retained pixels until the next replay covering them.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

/// A retained target. Record changes first, then replay the affected rectangles.
pub struct Canvas {
    list: DisplayList<TextRun>,
    backend: CairoBackend,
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
            backend: CairoBackend::new(viewport.pixels).map_err(backend_error)?,
        })
    }

    pub fn viewport(&self) -> Viewport {
        self.list.viewport
    }

    /// A change of either size discards all layers and pixels. Record the new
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

    pub fn pixels(&mut self) -> Result<PixelBuffer<'_>, Error> {
        Ok(PixelBuffer {
            stride: self.backend.surface.stride() as usize,
            format: PixelFormat::Argb32Premultiplied,
            data: self.backend.surface.data().map_err(backend_error)?,
        })
    }
}
