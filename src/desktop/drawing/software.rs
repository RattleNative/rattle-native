//! Software-only drawing for hosts supplying their own window system.
//! Shape in logical coordinates. Rasterize at the target scale during replay.
use super::{Bounds, Command, Error, Font, Ink, Pixels, TextAlign, Viewport, display::Backend};
use cosmic_text::{
    Align, Attrs, Buffer, Color, Cursor, Ellipsize, EllipsizeHeightLimit, Family, FontSystem,
    LayoutGlyph, Metrics, PhysicalGlyph, Shaping, Style, SwashCache, SwashContent, SwashImage,
    Weight, Wrap,
};
use std::{cell::RefCell, collections::HashSet, rc::Rc};
use tiny_skia::{FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, Transform};

// Avoid rescanning system fonts on window resize. Contexts and runs never
// leave the UI thread. A canvas still has its own identity and glyph cache.
struct Fonts {
    system: FontSystem,
    names: HashSet<String>,
}

fn resolve_family<'a>(list: &'a str, names: &HashSet<String>) -> Family<'a> {
    const GENERICS: [(&str, Family<'static>); 6] = [
        ("sans", Family::SansSerif),
        ("sans-serif", Family::SansSerif),
        ("serif", Family::Serif),
        ("monospace", Family::Monospace),
        ("cursive", Family::Cursive),
        ("fantasy", Family::Fantasy),
    ];
    for name in list.split(',').map(str::trim) {
        if let Some((_, family)) = GENERICS
            .iter()
            .find(|(key, _)| name.eq_ignore_ascii_case(key))
        {
            return *family;
        }
        if names.contains(name) {
            return Family::Name(name);
        }
    }
    Family::Monospace
}

thread_local! {
    static FONTS: RefCell<Fonts> = {
        let system = FontSystem::new();
        let names = system.db().faces().flat_map(|f| f.families.iter().map(|(n,_)| n.clone())).collect();
        RefCell::new(Fonts {system, names})
    };
}

#[derive(Clone)]
pub struct TextContext(Rc<()>);

#[derive(Clone, Debug)]
pub struct TextRun {
    context: Rc<()>,
    buffer: Rc<Buffer>,
    ink_index: Option<Rc<RefCell<InkIndex>>>,
    prefix: usize,
    width: f64,
    height: f64,
}

impl TextContext {
    pub(super) fn new() -> Self {
        Self(Rc::new(()))
    }

    /// Shape one unwrapped paragraph with a fixed left-to-right base direction.
    pub fn layout(&self, text: &str, font: Font<'_>) -> Result<TextRun, Error> {
        self.shape(text, font, None)
    }

    pub(super) fn shape(
        &self,
        text: &str,
        font: Font<'_>,
        paragraph: Option<(f32, Option<u8>, TextAlign)>,
    ) -> Result<TextRun, Error> {
        let size = font.size as f32;
        if text.contains('\0')
            || font.family.contains('\0')
            || text.len() > i32::MAX as usize
            || !(0.0 < size && font.size <= 4096.)
        {
            return Err(Error("invalid text or font".into()));
        }
        let metrics = Metrics::new(size, size * 1.35);
        FONTS.with_borrow_mut(|fonts| {
            let attrs = Attrs::new()
                .family(resolve_family(font.family, &fonts.names))
                .weight(if font.bold {
                    Weight::BOLD
                } else {
                    Weight::NORMAL
                })
                .style(if font.italic {
                    Style::Italic
                } else {
                    Style::Normal
                });
            let mut buffer = Buffer::new(&mut fonts.system, metrics);
            let alignment = if let Some((width, lines, align)) = paragraph {
                buffer.set_size(Some(width), None);
                buffer.set_wrap(if lines == Some(1) {
                    Wrap::None
                } else {
                    Wrap::WordOrGlyph
                });
                if let Some(limit) = lines {
                    buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(limit.into())));
                }
                Some(match align {
                    TextAlign::Left => Align::Left,
                    TextAlign::Center => Align::Center,
                    TextAlign::Right => Align::Right,
                })
            } else {
                buffer.set_wrap(Wrap::None);
                None
            };
            // cosmic-text shapes one bidi paragraph per line. Replace all
            // paragraph separators with spaces of the same UTF-8 byte length
            // so the host can keep using offsets into the original string.
            let mut line: String = text
                .chars()
                .map(|c| match c {
                    '\n' | '\r' | '\u{1c}'..='\u{1e}' => ' ',
                    '\u{85}' => '\u{a0}',
                    '\u{2028}' | '\u{2029}' => '\u{2002}',
                    _ => c,
                })
                .collect();
            buffer.set_text(&line, &attrs, Shaping::Advanced, alignment);
            buffer.shape_until_scroll(&mut fonts.system, false);
            // cosmic-text infers the paragraph direction. If it picked RTL,
            // prepend a zero-width LTR mark, preserving bidi order inside spans.
            let mut prefix = 0;
            if buffer.is_rtl(0) == Some(true) {
                let mark = '\u{200e}';
                line.insert(0, mark);
                prefix = mark.len_utf8();
                buffer.set_text(&line, &attrs, Shaping::Advanced, alignment);
                buffer.shape_until_scroll(&mut fonts.system, false);
            }
            let mut width = 0f32;
            let mut height = 0f32;
            let mut count = 0;
            for line in buffer.layout_runs() {
                width = width.max(line.line_w);
                height += line.line_height;
                count += line.glyphs.len();
            }
            Ok(TextRun {
                context: self.0.clone(),
                buffer: Rc::new(buffer),
                // Short labels and terminal cells don't need an index.
                ink_index: (paragraph.is_none() && count >= 64).then(Default::default),
                prefix,
                width: width as f64,
                height: height.max(metrics.line_height) as f64,
            })
        })
    }
}

impl TextRun {
    pub(super) fn capture(&self, context: &TextContext) -> Option<Self> {
        Rc::ptr_eq(&self.context, &context.0).then(|| self.clone())
    }

    pub fn size(&self) -> (f64, f64) {
        (self.width, self.height)
    }

    /// Strong caret in logical units at a UTF-8 byte boundary of the original text.
    pub fn cursor(&self, byte: usize) -> Option<Bounds> {
        if self.buffer.size().0.is_some() {
            return None;
        }
        let line = self.buffer.layout_runs().next()?;
        let text = &line.text[self.prefix..];
        if !text.is_char_boundary(byte) {
            return None;
        }
        let x = if byte == 0 {
            0.
        } else if byte == text.len() {
            self.width
        } else {
            let index = byte + self.prefix;
            // At a transition into RTL the strong caret stays at the
            // trailing edge of the preceding LTR glyph.
            let trailing = line
                .glyphs
                .iter()
                .rev()
                .find(|g| g.end == index && g.level.is_ltr());
            // A single RTL cluster may start with a zero-advance mark.
            // Its leading edge is the right edge of the whole cluster.
            let edge = trailing.or_else(|| {
                line.glyphs
                    .iter()
                    .rev()
                    .find(|g| g.start == index && g.level.is_rtl())
            });
            edge.map_or_else(
                || line.cursor_position(&Cursor::new(0, index)).unwrap_or(0.),
                |g| g.x + g.w,
            ) as f64
        };
        Some(Bounds::new(x, 0., 0., self.height))
    }
}

pub(super) struct Renderer {
    // Draw the affected layers once into RGBA scratch space. Only copy
    // damaged spans into the caller-visible native-endian ARGB surface.
    image: Pixmap,
    mask: Mask,
    retained: Vec<u8>,
    cache: SwashCache,
}

fn outline(b: Bounds, radius: f64) -> Option<Path> {
    let (x, y, w, h) = (b.x as f32, b.y as f32, b.w as f32, b.h as f32);
    let rect = Rect::from_xywh(x, y, w, h)?;
    let r = (radius as f32).max(0.).min(w.min(h) * 0.5);
    if r == 0. {
        return Some(PathBuilder::from_rect(rect));
    }
    // Quarter-circle cubic control points, measured from the tangents.
    let k = r * (4. / 3.) * (std::f32::consts::SQRT_2 - 1.);
    let d = r - k;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - d, y, x + w, y + d, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - d, x + w - d, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + d, y + h, x, y + h - d, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + d, x + d, y, x + r, y);
    p.close();
    p.finish()
}

fn intersect(a: Pixels, b: Pixels) -> Pixels {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Pixels {
        x,
        y,
        w: (a.x + a.w).min(b.x + b.w).saturating_sub(x),
        h: (a.y + a.h).min(b.y + b.h).saturating_sub(y),
    }
}

fn mask_region(mask: &mut Mask, area: Pixels, value: u8) {
    let stride = mask.width() as usize;
    for y in area.y..area.y + area.h {
        let start = y as usize * stride + area.x as usize;
        mask.data_mut()[start..start + area.w as usize].fill(value);
    }
}

// Opaque backgrounds and terminal cells usually have integer device edges.
// Leave fractional edges, transparency and rounded corners to the AA rasterizer.
fn aligned(b: Bounds, sx: f64, sy: f64) -> bool {
    [b.x * sx, b.y * sy, (b.x + b.w) * sx, (b.y + b.h) * sy]
        .iter()
        .all(|edge| edge.fract() == 0.)
}

fn fill_opaque(image: &mut Pixmap, area: Pixels, rgb: u32) {
    let stride = image.width() as usize;
    let color = tiny_skia::Color::from_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
        .premultiply()
        .to_color_u8();
    let pixels = image.pixels_mut();
    for y in area.y..area.y + area.h {
        let start = y as usize * stride + area.x as usize;
        pixels[start..start + area.w as usize].fill(color);
    }
}

// At fractional scales terminal rows often have integer left and right
// edges. Write their fully covered scanlines directly, keeping the original
// masked AA pipeline for the fractional top and bottom edges.
fn fill_rows(image: &mut Pixmap, path: Path, clip: Pixels, rgb: u32) -> Option<Path> {
    let rect = path.bounds();
    let (left, right) = (rect.left(), rect.right());
    let (top, bottom) = (rect.top().ceil(), rect.bottom().floor());
    if left.fract() != 0.
        || right.fract() != 0.
        || top >= bottom
        || left < 0.
        || rect.top() < 0.
        || right > image.width() as f32
        || rect.bottom() > image.height() as f32
    {
        return Some(path);
    }
    let interior = Pixels {
        x: left as u32,
        y: top as u32,
        w: (right - left) as u32,
        h: (bottom - top) as u32,
    };
    fill_opaque(image, intersect(clip, interior), rgb);
    let mut edges = PathBuilder::new();
    for (y0, y1) in [(rect.top(), top), (bottom, rect.bottom())] {
        if y0 < y1 && y0 < (clip.y + clip.h) as f32 && y1 > clip.y as f32 {
            edges.push_rect(Rect::from_ltrb(left, y0, right, y1)?);
        }
    }
    edges.finish()
}

// The canvas always has an opaque base. Keep alpha at 255 while blending
// straight glyph colors with the same rounding for masks and color glyphs.
#[inline]
fn blend(dst: &mut [u8], rgba: [u8; 4], alpha: u32) {
    if alpha == 255 {
        dst[..3].copy_from_slice(&rgba[..3]);
    } else if alpha != 0 {
        for (dst, src) in dst[..3].iter_mut().zip(rgba) {
            *dst = ((u32::from(src) * alpha + u32::from(*dst) * (255 - alpha) + 127) / 255) as u8;
        }
    }
}

// Clip before converting to slice offsets. Glyph bearings and origins can
// both be negative, including when the host scrolls a long search string.
fn draw_mask(
    target: &mut Pixmap,
    image: &SwashImage,
    origin: (i32, i32),
    clip: Pixels,
    rgba: [u8; 4],
    opacity: u32,
) {
    let p = image.placement;
    let x = i64::from(origin.0) + i64::from(p.left);
    let y = i64::from(origin.1) - i64::from(p.top);
    let left = x.max(clip.x.into());
    let top = y.max(clip.y.into());
    let right = (x + i64::from(p.width)).min((clip.x + clip.w).into());
    let bottom = (y + i64::from(p.height)).min((clip.y + clip.h).into());
    if right <= left || bottom <= top {
        return;
    }
    let width = (right - left) as usize;
    let stride = target.width() as usize * 4;
    let data = target.data_mut();
    for row in top..bottom {
        let src = (row - y) as usize * p.width as usize + (left - x) as usize;
        let dst = row as usize * stride + left as usize * 4;
        for (pixel, &a) in data[dst..dst + width * 4]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&image.data[src..src + width])
        {
            blend(pixel, rgba, (u32::from(a) * opacity + 127) / 255);
        }
    }
}

fn position_glyph(glyph: &LayoutGlyph, origin: (f32, f32), sx: f32, sy: f32) -> PhysicalGlyph {
    // physical() applies sy to both coordinates and shaping offsets.
    let x = glyph.x + glyph.font_size * glyph.x_offset;
    glyph.physical((origin.0 * sx + x * (sx - sy), origin.1 * sy), sy)
}

fn resampled_edge(x: i32, offset: i32, sx: f32, sy: f32) -> u32 {
    (x as f32 + (offset as f32 * sx / sy)).round() as u32
}

// Bounds in draw order, not text order. A later glyph can reach back across
// several earlier ones (negative bearings, marks, or bidirectional shaping).
#[derive(Debug, Default)]
struct InkIndex {
    placement: ((f32, f32), f32, f32),
    spans: Vec<(u32, u32)>,
}

impl InkIndex {
    fn record(&mut self, x: i32, image: Option<&SwashImage>, sx: f32, sy: f32) {
        let mut span = (u32::MAX, 0);
        if let Some(image) = image.filter(|i| i.placement.width > 0 && i.placement.height > 0) {
            let p = image.placement;
            let edge = |offset| {
                if sx == sy {
                    x.saturating_add(offset).max(0) as u32
                } else {
                    resampled_edge(x, offset, sx, sy)
                }
            };
            span = (edge(p.left), edge(p.left.saturating_add_unsigned(p.width)));
        }
        self.spans.push(span);
    }

    fn finish(&mut self) {
        // Prefix maxima and suffix minima make both searches monotonic without
        // sorting, dropping overlapping glyphs, or changing their blend order.
        let mut right = 0;
        for (_, end) in &mut self.spans {
            right = right.max(*end);
            *end = right;
        }
        let mut left = u32::MAX;
        for (start, _) in self.spans.iter_mut().rev() {
            left = left.min(*start);
            *start = left;
        }
    }

    fn visible(&self, clip: Pixels) -> std::ops::Range<usize> {
        let start = self.spans.partition_point(|&(_, right)| right <= clip.x);
        let end = self
            .spans
            .partition_point(|&(left, _)| left < clip.x + clip.w);
        start..end.max(start)
    }
}

impl Renderer {
    pub(super) fn new((w, h): (u32, u32)) -> Result<Self, Error> {
        let invalid = || Error("canvas too large".into());
        if u64::from(w) * u64::from(h) > 64 * 1024 * 1024 {
            return Err(invalid());
        }
        let image = Pixmap::new(w, h).ok_or_else(invalid)?;
        Ok(Self {
            retained: vec![0; image.data().len()],
            image,
            mask: Mask::new(w, h).ok_or_else(invalid)?,
            cache: SwashCache::new(),
        })
    }

    pub(super) fn pixels(&mut self) -> &mut [u8] {
        &mut self.retained
    }

    fn text(
        &mut self,
        run: &TextRun,
        origin: (f64, f64),
        ink: Ink,
        clip: Pixels,
        scale: (f64, f64),
    ) {
        let (sx, sy) = (scale.0 as f32, scale.1 as f32);
        let opacity = (ink.alpha.clamp(0., 1.) * 255.).round() as u32;
        if self.cache.image_cache.len() >= 4096 {
            self.cache.image_cache.clear();
        }
        FONTS.with_borrow_mut(|fonts| {
            for line in run.buffer.layout_runs() {
                let baseline = (origin.0 as f32, origin.1 as f32 + line.line_y);
                let mut index = run.ink_index.as_ref().map(|index| index.borrow_mut());
                let placement = (baseline, sx, sy);
                let mut recording = None;
                let glyphs = match index.as_deref_mut() {
                    Some(index) if index.placement == placement => {
                        &line.glyphs[index.visible(clip)]
                    }
                    Some(index) => {
                        index.spans.clear();
                        index.spans.reserve(line.glyphs.len());
                        recording = Some(index);
                        line.glyphs
                    }
                    None => line.glyphs,
                };
                for glyph in glyphs {
                    let g = position_glyph(glyph, baseline, sx, sy);
                    // The common case needs neither resampling nor per-pixel
                    // clipping. Clip each monochrome glyph in source space.
                    if sx == sy || recording.is_some() {
                        let image = self
                            .cache
                            .get_image(&mut fonts.system, g.cache_key)
                            .as_ref();
                        if let Some(index) = recording.as_deref_mut() {
                            index.record(g.x, image, sx, sy);
                        }
                        let Some(image) = image else { continue };
                        if sx == sy && image.content == SwashContent::Mask {
                            draw_mask(
                                &mut self.image,
                                image,
                                (g.x, g.y),
                                clip,
                                Color(ink.rgb).as_rgba(),
                                opacity,
                            );
                            continue;
                        }
                    }
                    let stride = self.image.width() as usize * 4;
                    let data = self.image.data_mut();
                    self.cache.with_pixels(
                        &mut fonts.system,
                        g.cache_key,
                        Color(ink.rgb),
                        |x, y, color| {
                            let y = g.y.saturating_add(y) as u32;
                            if y < clip.y || y >= clip.y + clip.h || color.a() == 0 {
                                return;
                            }
                            // Usual 1x and HiDPI windows have square pixels.
                            // Only resample horizontally for unequal device scales.
                            let (left, right) = if sx == sy {
                                let col = g.x.saturating_add(x) as u32;
                                if col < clip.x || col >= clip.x + clip.w {
                                    return;
                                }
                                (col, col + 1)
                            } else {
                                let edge = |v| resampled_edge(g.x, v, sx, sy);
                                (edge(x).max(clip.x), edge(x + 1).min(clip.x + clip.w))
                            };
                            let alpha = (u32::from(color.a()) * opacity + 127) / 255;
                            let rgba = color.as_rgba();
                            for col in left..right {
                                let at = y as usize * stride + col as usize * 4;
                                blend(&mut data[at..at + 4], rgba, alpha);
                            }
                        },
                    );
                }
                if let Some(index) = recording {
                    index.finish();
                    index.placement = placement;
                }
            }
        });
    }
}

impl Backend<TextRun> for Renderer {
    type Error = Error;
    fn draw<'a>(
        &mut self,
        viewport: Viewport,
        damage: &[Pixels],
        commands: impl Iterator<Item = &'a Command<TextRun>>,
    ) -> Result<(), Error> {
        let (sx, sy) = viewport.scale();
        let scale = Transform::from_scale(sx as f32, sy as f32);
        let mut stack = vec![];
        // The list supplies non-empty, viewport-clipped damage. Scratch
        // pixels in holes are never copied to the retained surface.
        let mut clip = damage.iter().copied().reduce(Pixels::union).unwrap();
        let empty = Pixels {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        };
        let mut masked = empty;
        for command in commands {
            let mut transform = scale;
            let (path, width, ink) = match *command {
                Command::Clear(rgb) => {
                    fill_opaque(&mut self.image, clip, rgb);
                    continue;
                }
                Command::PushClip(bounds) => {
                    stack.push(clip);
                    clip = intersect(clip, viewport.rect(bounds, 0.).unwrap_or(empty));
                    continue;
                }
                Command::PopClip => {
                    clip = stack.pop().expect("balanced clip commands");
                    continue;
                }
                _ if clip.w == 0 || clip.h == 0 => continue,
                // tiny-skia interprets zero as a device-pixel hairline.
                Command::Stroke { width, .. } | Command::Polyline { width, .. }
                    if width as f32 <= 0. =>
                {
                    continue;
                }
                Command::Text {
                    ref run,
                    origin,
                    ink,
                } => {
                    self.text(run, origin, ink, clip, (sx, sy));
                    continue;
                }
                Command::Fill {
                    bounds,
                    radius,
                    ink,
                } => {
                    let opaque_rect = radius == 0. && ink.alpha == 1.;
                    if opaque_rect && aligned(bounds, sx, sy) {
                        if let Some(area) = viewport.rect(bounds, 0.) {
                            fill_opaque(&mut self.image, intersect(clip, area), ink.rgb);
                        }
                        continue;
                    }
                    let mut path = outline(bounds, radius);
                    if opaque_rect {
                        path = path
                            .and_then(|p| p.transform(scale))
                            .and_then(|p| fill_rows(&mut self.image, p, clip, ink.rgb));
                        transform = Transform::identity();
                    }
                    (path, None, ink)
                }
                Command::Stroke {
                    bounds,
                    radius,
                    width,
                    ink,
                } => (outline(bounds, radius), Some(width), ink),
                Command::Polyline {
                    ref points,
                    width,
                    ink,
                } => {
                    let Some((&(x, y), rest)) = points.split_first() else {
                        continue;
                    };
                    let mut p = PathBuilder::new();
                    p.move_to(x as f32, y as f32);
                    for &(x, y) in rest {
                        p.line_to(x as f32, y as f32);
                    }
                    (p.finish(), Some(width), ink)
                }
            };
            let Some(path) = path else { continue };
            if clip != masked {
                mask_region(&mut self.mask, masked, 0);
                mask_region(&mut self.mask, clip, 255);
                masked = clip;
            }
            let mut paint = Paint::default();
            paint.set_color_rgba8(
                (ink.rgb >> 16) as u8,
                (ink.rgb >> 8) as u8,
                ink.rgb as u8,
                (ink.alpha * 255.).round() as u8,
            );
            if let Some(width) = width {
                let stroke = Stroke {
                    width: width as f32,
                    ..Default::default()
                };
                self.image
                    .stroke_path(&path, &paint, &stroke, scale, Some(&self.mask));
            } else {
                self.image.fill_path(
                    &path,
                    &paint,
                    FillRule::Winding,
                    transform,
                    Some(&self.mask),
                );
            }
        }
        mask_region(&mut self.mask, masked, 0);
        for area in damage {
            for y in area.y..area.y + area.h {
                let i = y as usize * self.image.width() as usize + area.x as usize;
                let pixels = i..i + area.w as usize;
                for (pixel, dst) in self.image.pixels()[pixels]
                    .iter()
                    .zip(self.retained[i * 4..].as_chunks_mut::<4>().0)
                {
                    let argb = u32::from_be_bytes([
                        pixel.alpha(),
                        pixel.red(),
                        pixel.green(),
                        pixel.blue(),
                    ]);
                    dst.copy_from_slice(&argb.to_ne_bytes());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_overflowing_line_gets_an_ellipsis() {
        let ctx = TextContext::new();
        let font = Font::new("Sans", 16.);
        for lines in 1..=6 {
            let label = "Review task notes 收集筆記 ".repeat(12);
            let run = ctx
                .layout_clamped(&label, font, 110., lines, TextAlign::Left)
                .unwrap();
            let rows: Vec<_> = run.buffer.layout_runs().collect();
            assert_eq!(rows.len(), usize::from(lines));
            for (i, row) in rows.iter().enumerate() {
                // The ellipsis glyph marks the zero-length elision boundary.
                assert_eq!(
                    row.glyphs.iter().any(|g| g.start == g.end),
                    i + 1 == rows.len()
                );
            }
        }
        let short = ctx
            .layout_clamped("Done", font, 110., 2, TextAlign::Right)
            .unwrap();
        let row = short.buffer.layout_runs().next().unwrap();
        assert!(row.glyphs[0].x > 50. && row.glyphs.iter().all(|g| g.start < g.end));
    }

    #[test]
    fn generic_and_installed_fonts_use_list_order() {
        let names = HashSet::from(["Example".to_owned()]);
        assert_eq!(
            resolve_family("missing, Sans, Example", &names),
            Family::SansSerif
        );
        assert_eq!(resolve_family("SERIF", &names), Family::Serif);
        assert_eq!(
            resolve_family("Example, serif", &names),
            Family::Name("Example")
        );
    }

    #[test]
    fn tab_stops_and_nonuniform_glyph_offsets() {
        let context = TextContext::new();
        let font = Font::new("monospace", 16.);
        let run = context.layout("a\tb", font).unwrap();
        let longer = context.layout("aa\tb", font).unwrap();
        assert!((run.cursor(2).unwrap().x - longer.cursor(3).unwrap().x).abs() < 0.01);

        let mut glyph = run.buffer.layout_runs().next().unwrap().glyphs[0].clone();
        glyph.x = 3.;
        glyph.x_offset = 5. / glyph.font_size;
        assert_eq!(position_glyph(&glyph, (1., 0.), 2., 1.).x, 18);
    }

    #[test]
    fn ink_index_keeps_overhangs_and_marks_in_draw_order() {
        let mut index = InkIndex::default();
        let mut image = SwashImage::new();
        image.placement.height = 1;
        // A base extends past the next glyph. A later mark with a negative
        // bearing reaches back over both. The empty glyph has no image.
        for (x, left, width) in [(0, 0, 3), (5, 0, 12), (12, 0, 3), (17, -10, 2)] {
            image.placement.left = left;
            image.placement.width = width;
            index.record(x, Some(&image), 1., 1.);
        }
        index.record(18, None, 1., 1.);
        index.finish();
        let strip = |x| Pixels {
            x,
            y: 0,
            w: 1,
            h: 1,
        };
        assert_eq!(index.visible(strip(7)), 1..4);
        assert!(index.visible(strip(16)).contains(&1));
        assert!(index.visible(strip(3)).is_empty());
        assert!(index.visible(strip(17)).is_empty());
    }

    #[test]
    fn narrow_replay_of_scrolled_text_fetches_only_visible_glyphs() {
        let context = TextContext::new();
        let text = "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ 0123456789 a\u{301} אבג "
            .repeat(12);
        let run = context.layout(&text, Font::new("monospace", 16.)).unwrap();
        let mut unindexed = run.clone();
        unindexed.ink_index = None;
        let mut renderer = Renderer::new((96, 32)).unwrap();
        let full = Pixels {
            x: 0,
            y: 0,
            w: 96,
            h: 32,
        };
        let strip = Pixels {
            x: 27,
            w: 18,
            ..full
        };
        for (scroll, scale) in [
            (-300., (1., 1.)),
            (-617.5, (1., 1.)),
            (-617.5, (1.5, 1.)),
            (-617.5, (1., 1.5)),
        ] {
            let origin = (scroll, 0.);
            let ink = Ink::from(0xffffff);
            renderer.image.fill(tiny_skia::Color::BLACK);
            renderer.text(&unindexed, origin, ink, full, scale);
            let reference = renderer.image.clone();
            renderer.image.fill(tiny_skia::Color::BLACK);
            renderer.text(&run, origin, ink, full, scale);
            assert_eq!(renderer.image.data(), reference.data());
            // An empty image cache makes even ordinary lookups observable.
            renderer.cache.image_cache.clear();
            renderer.image.fill(tiny_skia::Color::BLACK);
            renderer.text(&run, origin, ink, strip, scale);
            let lookups = renderer.cache.image_cache.len();
            assert!(
                (1..=8).contains(&lookups),
                "fetched {lookups} distinct glyphs"
            );
            for y in 0..full.h {
                for x in 0..full.w {
                    let expected = if (strip.x..strip.x + strip.w).contains(&x) {
                        reference.pixel(x, y).unwrap().red()
                    } else {
                        0
                    };
                    assert_eq!(renderer.image.pixel(x, y).unwrap().red(), expected);
                }
            }
        }
    }

    #[test]
    fn nonuniform_glyph_replay_clips_resampled_columns_and_preserves_neighbors() {
        let vp = Viewport {
            size: (6, 3),
            pixels: (9, 3),
        };
        let mut renderer = Renderer::new(vp.pixels).unwrap();
        let run = TextContext::new()
            .layout("M", Font::new("monospace", 12.))
            .unwrap();
        let line = run.buffer.layout_runs().next().unwrap();
        let glyph = position_glyph(&line.glyphs[0], (-2., line.line_y), 1.5, 1.);
        assert_eq!(glyph.x, -3);
        // Supply known coverage instead of depending on the system font's bitmap.
        let mut mask = SwashImage::new();
        mask.placement.top = glyph.y - 1;
        mask.placement.width = 7;
        mask.placement.height = 1;
        mask.data = vec![7, 9, 40, 80, 120, 160, 200];
        renderer
            .cache
            .image_cache
            .insert(glyph.cache_key, Some(mask));
        let commands = [
            Command::Clear(0),
            Command::PushClip(Bounds::new(1., 0., 2., 3.)),
            Command::Text {
                run,
                origin: (-2., 0.),
                ink: 0xff0000.into(),
            },
            Command::PopClip,
        ];
        renderer.draw(vp, &[vp.full()], commands.iter()).unwrap();
        let full = renderer.retained.clone();
        // Before the logical clip, row 1 is [40,40,80,120,120,160,200,200,0].
        let mut expected = [0u8; 27];
        expected[9..18].copy_from_slice(&[0, 40, 80, 120, 120, 0, 0, 0, 0]);
        let pixels = full.as_chunks::<4>().0;
        for (i, &pixel) in pixels.iter().enumerate() {
            let argb = 0xff000000 | (u32::from(expected[i]) << 16);
            assert_eq!(u32::from_ne_bytes(pixel), argb, "pixel {i}");
        }

        renderer.retained.fill(0xa5);
        let strip = |x, w| Pixels { x, y: 0, w, h: 3 };
        renderer.draw(vp, &[strip(2, 2)], commands.iter()).unwrap();
        for (i, &pixel) in renderer.retained.as_chunks::<4>().0.iter().enumerate() {
            if (2..4).contains(&(i % 9)) {
                assert_eq!(pixel, pixels[i]);
            } else {
                assert_eq!(pixel, [0xa5; 4]);
            }
        }
        renderer
            .draw(vp, &[strip(0, 2), strip(4, 5)], commands.iter())
            .unwrap();
        assert_eq!(renderer.retained, full);
    }

    #[test]
    fn rounded_corners_follow_circle_and_zero_width_is_invisible() {
        let vp = Viewport {
            size: (200, 200),
            pixels: (200, 200),
        };
        let mut renderer = Renderer::new(vp.pixels).unwrap();
        let bounds = Bounds::new(0., 0., 200., 200.);
        let commands = [
            Command::Clear(0),
            Command::Fill {
                bounds,
                radius: 100.,
                ink: 0xffffff.into(),
            },
        ];
        renderer.draw(vp, &[vp.full()], commands.iter()).unwrap();
        for y in [26, 173] {
            for x in [26, 173] {
                assert_eq!(renderer.image.pixel(x, y).unwrap().red(), 0);
            }
        }
        assert_eq!(renderer.image.pixel(31, 31).unwrap().red(), 255);
        let before = renderer.image.clone();
        for width in [0., f64::MIN_POSITIVE] {
            let strokes = [
                Command::Stroke {
                    bounds: Bounds::new(80., 80., 40., 40.),
                    radius: 0.,
                    width,
                    ink: 0.into(),
                },
                Command::Polyline {
                    points: Box::new([(50., 100.), (150., 100.)]),
                    width,
                    ink: 0.into(),
                },
            ];
            renderer.draw(vp, &[vp.full()], strokes.iter()).unwrap();
            assert!(renderer.image.data() == before.data());
        }
    }

    #[test]
    fn glyph_mask_clips_bearings_and_blends_each_sample_once() {
        let mut glyph = SwashImage::new();
        glyph.placement.left = -2;
        glyph.placement.top = 1;
        glyph.placement.width = 4;
        glyph.placement.height = 3;
        glyph.data = vec![0, 1, 128, 255, 254, 191, 80, 0, 255, 0, 1, 170];
        let clip = Pixels {
            x: 1,
            y: 1,
            w: 4,
            h: 3,
        };
        for x in -2..9 {
            for y in -2..7 {
                for opacity in [0, 127, 255] {
                    let mut target = Pixmap::new(6, 5).unwrap();
                    target.fill(tiny_skia::Color::BLACK);
                    draw_mask(
                        &mut target,
                        &glyph,
                        (x, y),
                        clip,
                        [255, 0, 255, 255],
                        opacity,
                    );

                    // Independent forward mapping over all source samples.
                    let mut expected = vec![0u8; 6 * 5 * 4];
                    for pixel in expected.as_chunks_mut::<4>().0.iter_mut() {
                        pixel[3] = 255;
                    }
                    for (i, &a) in glyph.data.iter().enumerate() {
                        let col = x - 2 + (i % 4) as i32;
                        let row = y - 1 + (i / 4) as i32;
                        if (1..5).contains(&col) && (1..4).contains(&row) {
                            let at = (row * 6 + col) as usize * 4;
                            let value = ((u32::from(a) * opacity + 127) / 255) as u8;
                            expected[at..at + 4].copy_from_slice(&[value, 0, value, 255]);
                        }
                    }
                    assert_eq!(
                        target.data(),
                        expected,
                        "origin ({x}, {y}), opacity {opacity}"
                    );
                }
            }
        }
    }

    #[test]
    fn fractional_rows_match_masked_tiny_skia_paths() {
        let viewport = Viewport {
            size: (32, 16),
            pixels: (40, 20),
        };
        let mut renderer = Renderer::new(viewport.pixels).unwrap();
        let mut reference = Pixmap::new(40, 20).unwrap();
        let mut mask = Mask::new(40, 20).unwrap();
        let mut paint = Paint::default();
        paint.set_color_rgba8(0xe3, 0x49, 0x7a, 255);
        for clip in [
            viewport.full(),
            Pixels {
                x: 3,
                y: 5,
                w: 35,
                h: 7,
            },
            Pixels {
                x: 4,
                y: 2,
                w: 7,
                h: 1,
            },
            Pixels {
                x: 0,
                y: 14,
                w: 25,
                h: 1,
            },
        ] {
            mask_region(&mut mask, clip, 255);
            for (x, w) in [(0., 32.), (4., 24.), (0.1, 30.3)] {
                for top in [0., 0.01, 0.125, 0.25, 0.5, 0.75, 0.99] {
                    for bottom in [0., 0.01, 0.25, 0.5, 0.75, 0.875, 0.99] {
                        let bounds =
                            Bounds::new(x, (2. + top) / 1.25, w, (12. + bottom - top) / 1.25);
                        let commands = [
                            Command::Clear(0x12ab34),
                            Command::Fill {
                                bounds,
                                radius: 0.,
                                ink: 0xe3497a.into(),
                            },
                        ];
                        renderer.draw(viewport, &[clip], commands.iter()).unwrap();
                        fill_opaque(&mut reference, clip, 0x12ab34);
                        reference.fill_path(
                            &outline(bounds, 0.).unwrap(),
                            &paint,
                            FillRule::Winding,
                            Transform::from_scale(1.25, 1.25),
                            Some(&mask),
                        );
                        assert!(
                            renderer.image.data() == reference.data(),
                            "{clip:?} {bounds:?}"
                        );
                    }
                }
            }
            mask_region(&mut mask, clip, 0);
        }
    }
}
