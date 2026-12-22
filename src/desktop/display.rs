//! Backend contract. Commands use logical coordinates. Damage and layer
//! coverage are integer device pixels. The host supplies a shaped text resource.
//! No dependency on a window, a layout engine, or a particular rasterizer.
/// A rectangle in logical coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Bounds {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

/// A rectangle in device pixels. The right and bottom edges are exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Pixels {
    pub(super) fn intersects(self, b: Self) -> bool {
        self.x < b.x + b.w && b.x < self.x + self.w && self.y < b.y + b.h && b.y < self.y + self.h
    }
    pub(super) fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(b.x + b.w) - x,
            h: (self.y + self.h).max(b.y + b.h) - y,
        }
    }
}

/// Logical size and device pixel size, each given as (width, height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub size: (u32, u32),
    pub pixels: (u32, u32),
}

impl Viewport {
    pub fn full(self) -> Pixels {
        Pixels {
            x: 0,
            y: 0,
            w: self.pixels.0,
            h: self.pixels.1,
        }
    }
    pub fn scale(self) -> (f64, f64) {
        (
            self.pixels.0 as f64 / self.size.0 as f64,
            self.pixels.1 as f64 / self.size.1 as f64,
        )
    }
    /// Pad in logical units, round outwards and clip to the target.
    pub fn rect(self, b: Bounds, pad: f64) -> Option<Pixels> {
        if b.w <= 0. || b.h <= 0. {
            return None;
        }
        let (sx, sy) = self.scale();
        let x = ((b.x - pad) * sx).floor() as u32;
        let y = ((b.y - pad) * sy).floor() as u32;
        let right = (((b.x + b.w + pad) * sx).ceil() as u32).min(self.pixels.0);
        let bottom = (((b.y + b.h + pad) * sy).ceil() as u32).min(self.pixels.1);
        (x < right && y < bottom).then(|| Pixels {
            x,
            y,
            w: right - x,
            h: bottom - y,
        })
    }
}

/// Straight (unpremultiplied) 0xRRGGBB and opacity in 0..=1. A u32 converts to opaque ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub rgb: u32,
    pub alpha: f64,
}

impl Ink {
    pub fn new(rgb: u32, alpha: f64) -> Self {
        Self { rgb, alpha }
    }
}
impl From<u32> for Ink {
    fn from(rgb: u32) -> Self {
        Self::new(rgb, 1.)
    }
}

#[derive(Clone, Debug)]
pub(super) enum Command<T> {
    Clear(u32),
    Fill {
        bounds: Bounds,
        radius: f64,
        ink: Ink,
    },
    Stroke {
        bounds: Bounds,
        radius: f64,
        width: f64,
        ink: Ink,
    },
    Polyline {
        points: Box<[(f64, f64)]>,
        width: f64,
        ink: Ink,
    },
    Text {
        origin: (f64, f64),
        run: T,
        ink: Ink,
    },
    PushClip(Bounds),
    PopClip,
}

#[derive(Clone)]
pub(super) struct Layer<T> {
    pub coverage: Option<Pixels>,
    pub commands: Vec<Command<T>>,
}

impl<T> Layer<T> {
    pub fn empty() -> Self {
        Self {
            coverage: None,
            commands: Vec::new(),
        }
    }
    pub fn fill(&mut self, bounds: Bounds, radius: f64, ink: impl Into<Ink>) {
        self.commands.push(Command::Fill {
            bounds,
            radius,
            ink: ink.into(),
        });
    }
    pub fn stroke(&mut self, bounds: Bounds, radius: f64, width: f64, ink: impl Into<Ink>) {
        self.commands.push(Command::Stroke {
            bounds,
            radius,
            width,
            ink: ink.into(),
        });
    }
    pub fn text(&mut self, origin: (f64, f64), run: T, ink: impl Into<Ink>) {
        self.commands.push(Command::Text {
            origin,
            run,
            ink: ink.into(),
        });
    }
    pub fn clipped(&mut self, bounds: Bounds, record: impl FnOnce(&mut Self)) {
        self.commands.push(Command::PushClip(bounds));
        record(self);
        self.commands.push(Command::PopClip);
    }
    fn visible(&self, damage: &[Pixels]) -> bool {
        self.coverage
            .is_some_and(|r| damage.iter().any(|d| d.intersects(r)))
    }
}

/// A complete viewport, even when only one layer was re-recorded. Replay
/// against a new target with full damage, or patch the previous target.
#[derive(Clone)]
pub(super) struct DisplayList<T> {
    pub viewport: Viewport,
    pub background: Layer<T>,
    pub nodes: Vec<Layer<T>>,
    pub overlay: Layer<T>,
}

impl<T> DisplayList<T> {
    pub fn new(viewport: Viewport) -> Self {
        Self {
            viewport,
            background: Layer::empty(),
            nodes: vec![],
            overlay: Layer::empty(),
        }
    }
    pub fn replay<B: Backend<T>>(
        &self,
        backend: &mut B,
        damage: &[Pixels],
    ) -> Result<(), B::Error> {
        if damage.is_empty() {
            return Ok(());
        }
        let commands = std::iter::once(&self.background)
            .chain(self.nodes.iter().filter(|node| node.visible(damage)))
            .chain(std::iter::once(&self.overlay))
            .flat_map(|layer| layer.commands.iter());
        backend.draw(self.viewport, damage, commands)
    }
    #[cfg(feature = "desktop")]
    pub fn stats(&self, damage: &[Pixels]) -> (usize, usize) {
        if damage.is_empty() {
            return (0, 0);
        }
        let mut commands = self.background.commands.len() + self.overlay.commands.len();
        let mut painted = 0;
        for node in &self.nodes {
            if node.visible(damage) {
                painted += 1;
                commands += node.commands.len();
            }
        }
        (painted, commands)
    }
}

/// The target must retain undamaged pixels and apply the union of damage
/// once. Never clip by dropping individual commands from a layer.
pub(super) trait Backend<T> {
    type Error;
    fn draw<'a>(
        &mut self,
        viewport: Viewport,
        damage: &[Pixels],
        commands: impl Iterator<Item = &'a Command<T>>,
    ) -> Result<(), Self::Error>
    where
        T: 'a;
}
