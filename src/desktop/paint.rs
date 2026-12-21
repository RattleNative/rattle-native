//! Record widget appearance independently of how the resulting list is drawn.
use super::{
    Target, View,
    display::{Bounds, Command, Ink, Layer},
    layout::{Font, Paint, TextRun},
};
use pangocairo::pango;
use taffy::prelude::*;

pub(super) struct Hit {
    pub target: Target,
    pub slot: usize,
    pub bounds: Bounds,
    input: Option<(pango::Layout, f64)>,
}
impl Hit {
    pub fn index(&self, x: f64) -> usize {
        let Some((layout, left)) = &self.input else {
            return 0;
        };
        hit_index(layout, *left, x)
    }
}
pub(super) fn hit_index(layout: &pango::Layout, left: f64, x: f64) -> usize {
    let (_, i, n) = layout.xy_to_index(((x - left) * pango::SCALE as f64) as i32, 0);
    let text = layout.text();
    let i = i.max(0) as usize;
    i + text
        .get(i..)
        .unwrap_or("")
        .chars()
        .take(n as usize)
        .map(char::len_utf8)
        .sum::<usize>()
}

// Choose the higher contrast check mark on a themed fill.
pub(super) fn check_ink(rgb: u32) -> u32 {
    let linear = |shift: u32| {
        let c = ((rgb >> shift) & 255) as f64 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0);
    if luminance > 0.179 { 0 } else { 0xffffff }
}

pub(super) fn caret(text: &pango::Layout, index: usize) -> f64 {
    text.cursor_pos(index as i32).0.x() as f64 / pango::SCALE as f64
}

impl View {
    pub fn hovered(&self, paint: &Paint, bounds: Bounds) -> bool {
        self.ui.popup().is_none()
            && bounds.contains(self.mouse)
            && self.dialog.as_ref().is_none_or(|d| {
                d.bounds.contains(self.mouse)
                    && paint
                        .target
                        .as_ref()
                        .is_some_and(|(_, slot)| self.ui.in_scope(*slot))
            })
    }

    pub fn hit(&self) -> Option<&Hit> {
        if self
            .dialog
            .as_ref()
            .is_some_and(|d| !d.bounds.contains(self.mouse))
        {
            return None;
        }
        self.hits
            .iter()
            .rev()
            .find(|h| h.bounds.contains(self.mouse))
    }
    pub fn background(out: &mut Layer<TextRun>, canvas: u32, panel: Bounds, radius: f32) {
        out.commands.push(Command::Clear(canvas));
        for i in 1..=14 {
            let d = i as f64;
            out.fill(
                Bounds::new(
                    panel.x - d,
                    panel.y - d + 6.,
                    panel.w + 2. * d,
                    panel.h + 2. * d,
                ),
                radius as f64 + d,
                Ink::new(0x182131, 0.012 * (1. - d / 16.)),
            );
        }
    }

    pub fn record_hit(&mut self, p: &Paint, l: &taffy::Layout, bounds: Bounds, focused: bool) {
        let Some((target, slot)) = &p.target else {
            return;
        };
        let input = p.placeholder.as_ref().map(|_| {
            let text = p.text.as_ref().unwrap();
            let left = bounds.x + l.padding.left as f64;
            let width = (bounds.w - l.padding.left as f64 - l.padding.right as f64).max(1.);
            let offset = if focused {
                (caret(text, self.edit.cursor) - width + 2.).max(0.)
            } else {
                0.
            };
            (text.clone(), left - offset)
        });
        self.hits.push(Hit {
            target: target.clone(),
            slot: *slot,
            bounds,
            input,
        });
    }

    pub fn finish_hits(&mut self) {
        if self.focused().is_none() {
            self.focus(None);
        }
        // A dialog changes which controls receive hits. Keep selection and
        // undo history for fields still mounted on the other layer.
        self.inactive.retain(|key, (signal, edit)| {
            self.ui.input_text(signal) == Some(edit.text.as_str())
                && self.ui.items().any(|item| {
                    matches!(item.node, crate::Node::Input { signal: s, .. } if s == signal)
                        && super::layout::item_key(&item) == *key
                })
        });
        if !matches!(self.focus, Some(Target::Input(..))) {
            self.ime = None;
        }
    }

    pub fn overlay(
        &self,
        out: &mut Layer<TextRun>,
        metrics: &pango::Context,
        w: f64,
        h: f64,
        message: Option<&str>,
    ) {
        if self.dialog.is_none() && self.max_scroll > 0. {
            let thumb = (h * h / (h + self.max_scroll)).max(20.);
            out.fill(
                Bounds::new(
                    w - 6.,
                    self.scroll / self.max_scroll * (h - thumb),
                    4.,
                    thumb,
                ),
                2.,
                Ink::new(0x657378, 0.6),
            );
        }
        if let Some(message) = message {
            let font = Font {
                size: 14.,
                ..Font::default()
            };
            let label = font.layout(metrics, message);
            label.set_width((w as i32 - 24).max(1) * pango::SCALE);
            label.set_height(-5);
            label.set_ellipsize(pango::EllipsizeMode::End);
            let top = h - label.pixel_size().1 as f64 - 24.;
            out.fill(Bounds::new(0., top, w, h - top), 0., 0x421d28);
            out.text((12., top + 12.), TextRun::capture(&label), 0xffe6e2);
        }
    }

    pub fn record(
        &mut self,
        out: &mut Layer<TextRun>,
        metrics: &pango::Context,
        tree: &TaffyTree<Paint>,
        id: NodeId,
        bounds: Bounds,
    ) {
        let l = tree.layout(id).unwrap();
        let p = tree.get_node_context(id).unwrap();
        let Bounds { x, y, w, h } = bounds;
        let focused = p
            .target
            .as_ref()
            .is_some_and(|(t, _)| Some(t) == self.focus.as_ref());
        let radius = p.radius as f64;
        if let Some(bg) = p.hover.filter(|_| self.hovered(p, bounds)).or(p.bg) {
            out.fill(bounds, radius, bg);
        }
        if p.progress.is_some() || p.chart.is_some() {
            let inner = Bounds::new(
                x + l.padding.left as f64,
                y + l.padding.top as f64,
                w - l.padding.horizontal_axis_sum() as f64,
                h - l.padding.vertical_axis_sum() as f64,
            );
            if inner.w > 0. && inner.h > 0. {
                if let Some(progress) = p.progress {
                    let width = inner.w * progress.fraction();
                    if width > 0. {
                        out.fill(Bounds { w: width, ..inner }, radius, p.font.ink);
                    }
                }
                if let Some(chart) = &p.chart {
                    out.clipped(inner, |out| {
                        super::plot::record(out, metrics, &p.font, inner, chart)
                    });
                }
            }
        }
        if let Some(border) = p.border {
            out.stroke(bounds, radius, 1., border);
        }
        if self.ui.popup().is_none() && focused && (self.keyboard_focus || p.placeholder.is_some())
        {
            out.stroke(bounds, radius, 2., 0x659cea);
        }
        if p.pending && w > 20. {
            out.fill(Bounds::new(x + 10., y + h - 3., w - 20., 2.), 1., 0xd97706);
        }
        if let Some(color) = p.stripe {
            out.fill(Bounds::new(x, y, 3., h), 0., color);
        }
        if let Some(rule) = p.rule {
            out.fill(Bounds::new(x, y + h - 1., w, 1.), 0., rule);
        }
        if let Some(done) = p.check {
            let cy = y + h / 2.;
            let left = x + l.padding.left as f64 - 32.;
            let box_bounds = Bounds::new(left + 1., cy - 10., 20., 20.);
            if done {
                let accent = p.accent.unwrap_or(0xb7ec7e);
                out.fill(box_bounds, 5., accent);
                out.commands.push(Command::Polyline {
                    points: Box::new([
                        (left + 5., cy),
                        (left + 10., cy + 5.),
                        (left + 17., cy - 5.),
                    ]),
                    width: 2.,
                    ink: if p.accent.is_some() {
                        check_ink(accent)
                    } else {
                        0x1d2825
                    }
                    .into(),
                });
            } else {
                out.stroke(box_bounds, 5., 1., p.accent.unwrap_or(0x83978b));
            }
        }
        if let Some(text) = &p.text {
            let mut left = x + l.padding.left as f64;
            let width = (w - l.padding.left as f64 - l.padding.right as f64).max(1.);
            let mut height = h - l.padding.top as f64 - l.padding.bottom as f64;
            out.clipped(Bounds::new(left, y, width, h), |out| {
                if let Some((n, max)) = p.meter {
                    height -= 24.;
                    let count = max.min(24);
                    for i in 0..count {
                        let stride = (width + 4.) / count as f64;
                        let color = if (i + 1) * max <= n * count {
                            0xb7ec7e
                        } else {
                            0x414a47
                        };
                        out.fill(
                            Bounds::new(
                                left + i as f64 * stride,
                                y + h - 12.,
                                (stride - 4.).max(1.),
                                8.,
                            ),
                            0.,
                            color,
                        );
                    }
                    let max_text = p.auxiliary.as_ref().unwrap();
                    out.text(
                        (
                            left + width - max_text.pixel_size().0 as f64,
                            y + height - 32.,
                        ),
                        TextRun::capture(max_text),
                        0xa8b4ac,
                    );
                }
                if p.placeholder.is_none() {
                    text.set_width(width as i32 * pango::SCALE);
                }
                let mut label = text.clone();
                let mut opacity = 1.;
                let mut show_caret = None;
                if p.placeholder.is_some() {
                    let edit = &self.edit;
                    if focused && !edit.preedit.is_empty() {
                        let mut s = text.text().to_string();
                        s.replace_range(edit.range(), &edit.preedit);
                        label = p.font.layout(metrics, &s);
                    }
                    if focused {
                        let pos = if edit.preedit.is_empty() {
                            edit.cursor
                        } else {
                            edit.range().start + edit.preedit.len()
                        };
                        let cx = caret(&label, pos);
                        left -= (cx - width + 2.).max(0.);
                        show_caret = Some(left + cx);
                        if edit.anchor != edit.cursor || !edit.preedit.is_empty() {
                            let a = left + caret(&label, edit.range().start);
                            let b = left
                                + caret(
                                    &label,
                                    if edit.preedit.is_empty() {
                                        edit.range().end
                                    } else {
                                        pos
                                    },
                                );
                            out.fill(
                                Bounds::new(
                                    a.min(b),
                                    y + l.padding.top as f64,
                                    (b - a).abs(),
                                    height,
                                ),
                                0.,
                                Ink::new(0x5288cd, 0.35),
                            );
                        }
                    }
                    if label.text().is_empty() {
                        label = p.auxiliary.clone().unwrap();
                        opacity = 0.62;
                    }
                }
                let (tw, th) = label.pixel_size();
                let top = y + l.padding.top as f64 + ((height - th as f64) * 0.5).max(0.).round();
                out.text(
                    (left, top),
                    TextRun::capture(&label),
                    Ink::new(p.font.ink, opacity),
                );
                if let Some(cx) = show_caret {
                    out.fill(Bounds::new(cx, top, 1.5, th as f64), 0., p.font.ink);
                    self.ime = Some((cx as i32, top as i32, th as u32));
                }
                if p.check == Some(true) && p.accent.is_none() {
                    out.fill(
                        Bounds::new(left, top + th as f64 * 0.55, tw as f64, 1.),
                        0.,
                        p.font.ink,
                    );
                }
            });
        }
    }
}
