//! Text geometry belongs to the renderer. The selection and committed text
//! arrive from Rattle with each frame, even when the field has scrolled away.
use super::{Bounds, Canvas, Font, Result, Slot, color, tokens};
use rattle_native::desktop::drawing::TextRun;

pub struct Editing {
    pub key: usize,
    pub anchor: usize,
    pub cursor: usize,
    pub value: String,
    pub pending: String,
    composition_cursor: usize,
}

pub fn valid(text: &str) -> bool {
    text.len() <= 512 && !text.chars().any(char::is_control)
}

impl Editing {
    pub fn parse(body: &str) -> Result<Self> {
        let fields: Vec<_> = body.splitn(6, ' ').collect();
        let [key, anchor, cursor, caret, n, text] = fields.as_slice() else {
            return Err("invalid editor".into());
        };
        let (pending, value) = text
            .split_at_checked(n.parse()?)
            .ok_or("invalid composition")?;
        let (anchor, cursor, composition_cursor) =
            (anchor.parse()?, cursor.parse()?, caret.parse()?);
        if !valid(value)
            || !valid(pending)
            || !value.is_char_boundary(anchor)
            || !value.is_char_boundary(cursor)
            || !pending.is_char_boundary(composition_cursor)
        {
            return Err("invalid editor offsets".into());
        }
        Ok(Self {
            key: key.parse()?,
            anchor,
            cursor,
            composition_cursor,
            value: value.to_owned(),
            pending: pending.to_owned(),
        })
    }

    pub fn range(&self) -> (usize, usize) {
        (self.anchor.min(self.cursor), self.anchor.max(self.cursor))
    }
}

pub struct Field {
    pub bounds: Bounds,
    pub origin: f64,
    pub key: usize,
    pub value: String,
    pub run: TextRun,
    pub caret: Option<Bounds>,
}

impl Field {
    pub fn record(
        canvas: &mut Canvas,
        slot: usize,
        b: Bounds,
        clip: Bounds,
        command: &str,
        editing: Option<&Editing>,
        palette: &tokens::Palette,
    ) -> Result<Self> {
        let words: Vec<_> = command.splitn(8, ' ').collect();
        let [kind, _, _, _, _, key, mode, content] = words.as_slice() else {
            return Err("invalid field".into());
        };
        let key = key.parse()?;
        let (size, pad, radius, mode, content) = if *mode == "metrics" {
            let fields: Vec<_> = content.splitn(5, ' ').collect();
            let [size, pad, radius, "colors", colors] = fields.as_slice() else {
                return Err("invalid field metrics".into());
            };
            (
                size.parse::<i32>()?,
                pad.parse::<i32>()?,
                radius.parse::<i32>()?,
                "colors",
                *colors,
            )
        } else {
            (
                tokens::FIELD_SIZE,
                tokens::FIELD_PADDING,
                tokens::FIELD_RADIUS,
                *mode,
                *content,
            )
        };
        if !(8..=160).contains(&size)
            || !(0..=256).contains(&pad)
            || !(0..=256).contains(&radius)
            || b.h != f64::from(tokens::field_height(size, pad))
            || b.w < f64::from(2 * pad + 8)
        {
            return Err("invalid field metrics".into());
        }
        // Keep the final content verbatim, including spaces. Validate every
        // color even when focus or a placeholder temporarily overrides it.
        let (fill, foreground, idle, mode, content) = if mode == "colors" {
            let fields: Vec<_> = content.splitn(5, ' ').collect();
            let [bg, ink, border, mode, value] = fields.as_slice() else {
                return Err("invalid field colors".into());
            };
            (color(bg)?, color(ink)?, color(border)?, *mode, *value)
        } else {
            (
                color(palette.card)?,
                color(palette.foreground)?,
                color(palette.border)?,
                mode,
                content,
            )
        };
        if !matches!(mode, "hint" | "value") || !valid(content) || b.w < 36. {
            return Err("invalid input label".into());
        }
        let value = if mode == "hint" { "" } else { content };
        let active = editing.filter(|e| e.key == key);
        if active.is_some_and(|e| e.value != value) {
            return Err("field value mismatch".into());
        }
        let border = match (*kind, active.is_some()) {
            ("invalid-field", true) => color(palette.invalid)?,
            ("invalid-field", false) => return Err("invalid field without focus".into()),
            (_, true) => color(palette.primary)?,
            (_, false) => idle,
        };
        let composing = active.filter(|e| !e.pending.is_empty());
        let hint = mode == "hint" && composing.is_none();
        let mut display = content.to_string();
        let mut pos = active.map_or(0, |e| e.cursor);
        if let Some(e) = composing {
            let (a, z) = e.range();
            display = format!("{}{}{}", &value[..a], e.pending, &value[z..]);
            pos = a + e.composition_cursor;
        }
        let font = Font::new("Sans", f64::from(size));
        let context = canvas.text_context();
        let run = context.layout(&display, font)?;
        let pad = f64::from(pad.max(tokens::STROKE));
        let radius = f64::from(radius);
        let stroke = f64::from(tokens::STROKE);
        let line_height = f64::from(size + 7).min(b.h - 2. * stroke);
        let line_y = b.y + (b.h - line_height) / 2.;
        let inset = (line_y - b.y - 4.).max(stroke);
        let inner = Bounds::new(b.x + pad, b.y + inset, b.w - 2. * pad, b.h - 2. * inset);
        let ink = if hint {
            color(palette.placeholder)?
        } else {
            foreground
        };
        let selection = color(palette.selection)?;
        let underline = color(palette.primary)?;
        let caret_ink = color(palette.caret)?;
        let edge = |i| run.cursor(i).map_or(0., |r| r.x);
        let caret_x = edge(pos);
        let origin = inner.x - (caret_x + stroke - inner.w).max(0.);
        let caret = active.map(|_| Bounds::new(origin + caret_x, line_y, stroke, line_height));
        canvas.set_layer(Slot::Content(slot), clip, |layer| {
            layer.fill(b, radius, border);
            layer.fill(
                Bounds::new(
                    b.x + stroke,
                    b.y + stroke,
                    b.w - 2. * stroke,
                    b.h - 2. * stroke,
                ),
                (radius - stroke).max(0.),
                fill,
            );
            layer.clipped(inner, |layer| {
                if let Some(e) = active {
                    let (a, z) = e.range();
                    let pending = !e.pending.is_empty();
                    let from = edge(a);
                    let to = edge(if pending { a + e.pending.len() } else { z });
                    let x = origin + from.min(to);
                    let w = (from - to).abs();
                    if pending {
                        layer.fill(
                            Bounds::new(
                                x,
                                (line_y + line_height).min(b.y + b.h - inset - stroke),
                                w.max(1.),
                                stroke,
                            ),
                            0.,
                            underline,
                        );
                    } else if w > 0. {
                        layer.fill(Bounds::new(x, line_y, w, line_height), 0., selection);
                    }
                }
                layer.text((origin, b.y + (b.h - run.size().1) / 2.), &run, ink);
                if let Some(caret) = caret {
                    layer.fill(caret, 0., caret_ink);
                }
            });
        })?;
        // A pointer gesture cancels composition before selecting committed text.
        let hit_run = if composing.is_some() {
            context.layout(value, font)?
        } else {
            run
        };
        Ok(Self {
            key,
            bounds: clip,
            value: value.to_string(),
            run: hit_run,
            origin,
            caret,
        })
    }
}
