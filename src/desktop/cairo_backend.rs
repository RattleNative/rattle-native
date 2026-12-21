//! Cairo is the reference CPU rasterizer. The window host owns presentation.
use super::display::{Backend, Bounds, Command, Ink, Pixels, Viewport};
use super::layout::TextRun;
use pangocairo::{
    cairo::{Context, Error, Format, ImageSurface},
    functions,
};
use std::f64::consts::{FRAC_PI_2, PI};

pub(super) struct CairoBackend {
    pub surface: ImageSurface,
}

impl CairoBackend {
    pub fn new((width, height): (u32, u32)) -> Result<Self, Error> {
        Ok(Self {
            surface: ImageSurface::create(Format::ARgb32, width as i32, height as i32)?,
        })
    }
}

fn path(c: &Context, Bounds { x, y, w, h }: Bounds, radius: f64) {
    let r = radius.min(w * 0.5).min(h * 0.5).max(0.);
    if r == 0. {
        c.rectangle(x, y, w, h);
        return;
    }
    c.new_sub_path();
    c.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.);
    c.arc(x + w - r, y + h - r, r, 0., FRAC_PI_2);
    c.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    c.arc(x + r, y + r, r, PI, PI + FRAC_PI_2);
    c.close_path();
}

fn source(c: &Context, Ink { rgb, alpha }: Ink) {
    c.set_source_rgba(
        (rgb >> 16) as f64 / 255.,
        ((rgb >> 8) & 255) as f64 / 255.,
        (rgb & 255) as f64 / 255.,
        alpha,
    );
}

impl Backend<TextRun> for CairoBackend {
    type Error = Error;
    fn draw<'a>(
        &mut self,
        viewport: Viewport,
        damage: &[Pixels],
        commands: impl Iterator<Item = &'a Command<TextRun>>,
    ) -> Result<(), Error> {
        if viewport.pixels != (self.surface.width() as u32, self.surface.height() as u32) {
            return Err(Error::InvalidSize);
        }
        let c = Context::new(&self.surface)?;
        for r in damage {
            c.rectangle(r.x.into(), r.y.into(), r.w.into(), r.h.into());
        }
        c.clip();
        let (sx, sy) = viewport.scale();
        c.scale(sx, sy);
        for cmd in commands {
            match *cmd {
                Command::Clear(rgb) => {
                    source(&c, rgb.into());
                    c.paint()?;
                }
                Command::Fill {
                    bounds,
                    radius,
                    ink,
                } => {
                    path(&c, bounds, radius);
                    source(&c, ink);
                    c.fill()?;
                }
                Command::Stroke {
                    bounds,
                    radius,
                    width,
                    ink,
                } => {
                    path(&c, bounds, radius);
                    source(&c, ink);
                    c.set_line_width(width);
                    c.stroke()?;
                }
                Command::Polyline {
                    ref points,
                    width,
                    ink,
                } => {
                    if let Some((&(x, y), rest)) = points.split_first() {
                        c.move_to(x, y);
                        for &(x, y) in rest {
                            c.line_to(x, y);
                        }
                        source(&c, ink);
                        c.set_line_width(width);
                        c.stroke()?;
                    }
                }
                Command::Text {
                    origin: (x, y),
                    ref run,
                    ink,
                } => {
                    c.move_to(x, y);
                    source(&c, ink);
                    functions::show_layout(&c, &run.layout());
                }
                Command::PushClip(bounds) => {
                    c.save()?;
                    path(&c, bounds, 0.);
                    c.clip();
                }
                Command::PopClip => c.restore()?,
            }
        }
        c.status()
    }
}
