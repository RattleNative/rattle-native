//! The same bounds drive pointer targeting and drawing on both backends.
use super::{
    display::{Bounds, Ink, Layer},
    floating::{Floating, LayerState},
    layout::{Font, TextRun},
};
use crate::Overlay;
use pangocairo::pango::{self, Alignment, Weight};

struct Painter<'a> {
    out: &'a mut Layer<TextRun>,
    metrics: &'a pango::Context,
    screen: Bounds,
    anchor: Bounds,
    state: &'a LayerState,
}

impl Painter<'_> {
    fn text(&mut self, text: &str, rect: Bounds, size: f32, ink: u32, centered: bool) {
        if rect.w < 1. || rect.h < 1. {
            return;
        }
        let font = Font {
            size,
            weight: if centered || size > 15. {
                Weight::Semibold
            } else {
                Weight::Normal
            },
            align: if centered {
                Alignment::Center
            } else {
                Alignment::Left
            },
            ..Font::default()
        };
        let layout = font.layout(self.metrics, text);
        layout.set_width(rect.w as i32 * pango::SCALE);
        layout.set_height(if centered {
            -1
        } else {
            rect.h as i32 * pango::SCALE
        });
        layout.set_ellipsize(pango::EllipsizeMode::End);
        let y = rect.y
            + ((rect.h - layout.pixel_size().1 as f64) / 2.)
                .max(0.)
                .round();
        self.out.clipped(rect, |out| {
            out.text((rect.x, y), TextRun::capture(&layout), ink)
        });
    }

    fn panel(&mut self, width: f64, height: f64, modal: bool, tip: bool) -> Bounds {
        let s = self.screen;
        let a = self.anchor;
        let w = width.min((s.w - 20.).max(1.));
        let h = height.min((s.h - 20.).max(1.));
        let (x, y) = if modal {
            self.out.fill(s, 0., Ink::new(0x0f172a, 0.4));
            // Keep the command input stationary as the list gets shorter.
            let extent = if let Some(query) = &self.state.search {
                (query.total.clamp(1, 7) as f64 * 36. + 60.).min((s.h - 20.).max(1.))
            } else {
                h
            };
            ((s.w - w) / 2., (s.h - extent) / 2.)
        } else {
            let below = a.y + a.h + 6.;
            let above = a.y - h - 6.;
            let y = if below + h <= s.h - 10. || a.y < s.h - a.y - a.h {
                below
            } else {
                above
            };
            (a.x + (a.w - w) / 2., y)
        };
        let x = x.round().clamp(10., (s.w - w - 10.).max(10.));
        let y = y.round().clamp(10., (s.h - h - 10.).max(10.));
        let panel = Bounds::new(x, y, w, h);
        for n in 1..=8 {
            let d = n as f64;
            self.out.fill(
                Bounds::new(x - d, y - d + 3., w + 2. * d, h + 2. * d),
                12. + d,
                Ink::new(0x0f172a, 0.018),
            );
        }
        self.out.fill(panel, 12., self.state.bg);
        if !tip {
            self.out.stroke(panel, 12., 1., self.state.border);
        }
        panel
    }
}

impl Floating {
    pub fn record(
        &mut self,
        out: &mut Layer<TextRun>,
        metrics: &pango::Context,
        width: f64,
        height: f64,
        state: Option<&LayerState>,
    ) {
        self.hits.clear();
        self.panel = None;
        self.search.field = None;
        self.search.escape = None;
        let Some(state) = state else {
            return;
        };
        let mut p = Painter {
            out,
            metrics,
            screen: Bounds::new(0., 0., width, height),
            anchor: state.anchor,
            state,
        };
        let focus = state.popup.map(|v| v.focus).unwrap_or(0);
        match &state.content {
            Overlay::Tooltip { content, .. } => {
                let layout = Font {
                    size: 13.,
                    weight: Weight::Semibold,
                    ..Font::default()
                }
                .layout(metrics, content);
                let w = (layout.pixel_size().0 as f64 + 28.).min(320.);
                let b = p.panel(w, 36., false, true);
                self.panel = Some(b);
                p.text(
                    content,
                    Bounds::new(b.x + 10., b.y, b.w - 20., b.h),
                    13.,
                    state.ink,
                    true,
                );
            }
            Overlay::Select { .. } | Overlay::Menu { .. } | Overlay::Picker(_) => {
                let popup = state.popup.unwrap();
                let count = popup.count;
                let header = if state.search.is_some() { 48. } else { 0. };
                let window = super::floating::window(popup, height, state.search.is_some());
                let first = window.start;
                let visible = window.len();
                let b = p.panel(
                    if popup.modal {
                        416.
                    } else {
                        state.anchor.w.max(180.)
                    },
                    visible.max(1) as f64 * 36. + 12. + header,
                    popup.modal,
                    false,
                );
                self.panel = Some(b);
                let header = header.min((b.h - 12.).max(0.) * 0.65);
                let row_height = ((b.h - 12. - header) / visible.max(1) as f64).max(1.);
                if let Some(query) = &state.search {
                    let spec = state.content.search().unwrap();
                    let field =
                        Bounds::new(b.x + 16., b.y + 3., (b.w - 66.).max(1.), header.max(1.));
                    self.search.field = Some(query.editor.paint(
                        p.out,
                        metrics,
                        field,
                        &spec.placeholder,
                        state.ink,
                    ));
                    if b.w > 100. && header >= 28. {
                        let badge =
                            Bounds::new(b.x + b.w - 44., b.y + (header - 16.) / 2., 32., 22.);
                        self.search.escape = Some(badge);
                        p.out.stroke(badge, 5., 1., state.border);
                        p.text("Esc", badge, 11., state.ink, true);
                    }
                    p.out.fill(
                        Bounds::new(b.x + 6., b.y + header, (b.w - 12.).max(1.), 1.),
                        0.,
                        state.border,
                    );
                    if count == 0 {
                        p.text(
                            &spec.empty,
                            Bounds::new(b.x + 8., b.y + header + 6., b.w - 16., row_height),
                            14.,
                            state.ink,
                            true,
                        );
                    }
                }
                for i in window {
                    let source = state
                        .search
                        .as_ref()
                        .map_or(i, |query| query.rows[i - first]);
                    let row = Bounds::new(
                        b.x + 6.,
                        b.y + header + 6. + (i - first) as f64 * row_height,
                        (b.w - 12.).max(1.),
                        row_height,
                    );
                    self.hits.push((i, row));
                    if i == focus || state.hover == Some(i) {
                        p.out.fill(
                            row,
                            7.,
                            if i == focus {
                                state.option_bg.into()
                            } else {
                                Ink::new(state.ink, 0.06)
                            },
                        );
                    }
                    let ink = if i == focus {
                        state.option_ink
                    } else {
                        state.ink
                    };
                    match &state.content {
                        Overlay::Select {
                            options, selected, ..
                        } => {
                            if *selected == Some(source) {
                                p.text("✓", Bounds::new(row.x, row.y, 28., row.h), 15., ink, true);
                            }
                            p.text(
                                &options[source],
                                Bounds::new(row.x + 29., row.y, row.w - 40., row.h),
                                14.,
                                ink,
                                false,
                            );
                        }
                        Overlay::Picker(picker) => {
                            let inset = if popup.modal { 10. } else { 29. };
                            if picker
                                .selected
                                .as_ref()
                                .is_some_and(|(pos, _)| *pos == source)
                            {
                                p.text("✓", Bounds::new(row.x, row.y, 28., row.h), 15., ink, true);
                            }
                            p.text(
                                &state.search.as_ref().unwrap().labels[i - first],
                                Bounds::new(row.x + inset, row.y, row.w - inset - 11., row.h),
                                14.,
                                ink,
                                false,
                            );
                        }
                        Overlay::Menu { .. } => {
                            let item = &state.menu[source];
                            if item.separator && i > first {
                                p.out.fill(
                                    Bounds::new(row.x + 5., row.y, (row.w - 10.).max(1.), 1.),
                                    0.,
                                    state.border,
                                );
                            }
                            p.text(
                                &item.label,
                                Bounds::new(row.x + 10., row.y, row.w - 20., row.h),
                                14.,
                                item.color.unwrap_or(ink),
                                false,
                            );
                        }
                        _ => unreachable!(),
                    }
                }
                if visible < count && b.h > 12. + header {
                    let track = b.h - 12. - header;
                    let thumb = (track * visible as f64 / count as f64).max(6.).min(track);
                    let unit = (track - thumb) / (count - visible) as f64;
                    p.out.fill(
                        Bounds::new(
                            b.x + b.w - 5.,
                            b.y + header + 6. + first as f64 * unit,
                            3.,
                            thumb,
                        ),
                        1.5,
                        0x94a3b8,
                    );
                }
            }
            Overlay::Dialog {
                title, description, ..
            }
            | Overlay::Popover {
                title, description, ..
            } => {
                let modal = matches!(state.content, Overlay::Dialog { .. });
                let b = p.panel(
                    if modal { 386. } else { 302. },
                    if modal { 192. } else { 184. },
                    modal,
                    false,
                );
                self.panel = Some(b);
                let inset = 18_f64.min(b.w / 8.).min(b.h / 8.);
                let x = b.x + inset;
                let w = b.w - 2. * inset;
                let h = 36_f64.min(b.h / 3.);
                let bottom = b.y + b.h - inset - h;
                let heading = 30_f64.min(b.h / 4.);
                p.text(
                    title,
                    Bounds::new(x, b.y + inset, w, heading),
                    18.,
                    state.ink,
                    false,
                );
                let top = b.y + inset + heading + 4.;
                p.text(
                    description,
                    Bounds::new(x, top, w, bottom - top - 10.),
                    14.,
                    state.ink,
                    false,
                );
                let labels = match &state.content {
                    Overlay::Dialog {
                        cancel, confirm, ..
                    } => vec![cancel.as_str(), confirm.as_str()],
                    _ => vec!["Close"],
                };
                let gap = if modal { 10_f64.min(w / 6.) } else { 0. };
                let bw = (w - gap) / labels.len() as f64;
                for (i, label) in labels.iter().enumerate() {
                    let rect = Bounds::new(x + i as f64 * (bw + gap), bottom, bw, h);
                    self.hits.push((i, rect));
                    let bg = if i == 1 {
                        state.accent
                    } else if state.hover == Some(i) {
                        0xe2e8f0
                    } else {
                        0xf1f5f9
                    };
                    p.out.fill(rect, 8., bg);
                    if focus == i {
                        p.out.stroke(
                            Bounds::new(rect.x - 2., rect.y - 2., bw + 4., h + 4.),
                            10.,
                            2.,
                            0x2563eb,
                        );
                    }
                    let ink = if i == 1 {
                        super::paint::check_ink(bg)
                    } else {
                        0x0f172a
                    };
                    p.text(
                        label,
                        Bounds::new(rect.x + 5., bottom, bw - 10., h),
                        14.,
                        ink,
                        true,
                    );
                }
            }
        }
    }
}
