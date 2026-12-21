//! Record a categorical series using the common CPU/GPU display list.
use super::{
    display::{Bounds, Command, Ink, Layer},
    layout::{Font, TextRun},
};
use crate::{Chart, ChartKind};
use pangocairo::pango;

struct Labels<'a> {
    font: &'a Font,
    metrics: &'a pango::Context,
    width: f64,
}

impl Labels<'_> {
    fn center(&self, out: &mut Layer<TextRun>, text: &str, x: f64, y: f64) {
        let label = self.font.layout(self.metrics, text);
        label.set_alignment(pango::Alignment::Center);
        label.set_width(self.width as i32 * pango::SCALE);
        label.set_height(-1);
        label.set_ellipsize(pango::EllipsizeMode::End);
        let height = label.pixel_size().1 as f64;
        out.text(
            ((x - self.width / 2.).round(), (y - height / 2.).round()),
            TextRun::capture(&label),
            self.font.ink,
        );
    }
}

// Include zero for both marks. Convert before subtracting so even a series
// spanning i64::MIN through i64::MAX has a finite range.
fn scale(values: impl Iterator<Item = i64>, top: f64, height: f64) -> impl Fn(i64) -> f64 {
    let (min, max) = values.fold((0, 0), |(lo, hi), n| (lo.min(n), hi.max(n)));
    let span = (max as f64 - min as f64).max(1.);
    move |n| top + height * (1. - (n as f64 - min as f64) / span)
}

pub(super) fn record(
    out: &mut Layer<TextRun>,
    metrics: &pango::Context,
    font: &Font,
    bounds: Bounds,
    chart: &Chart,
) {
    let Bounds { x, y, w, h } = bounds;
    let count = chart.values().len();
    if count == 0 {
        Labels {
            font,
            metrics,
            width: w,
        }
        .center(out, "No data", x + w / 2., y + h / 2.);
        return;
    }
    let ink = font.ink;
    let step = w / count as f64;
    let cx = |i: usize| x + (i as f64 + 0.5) * step;
    let band = (font.size as f64 * 1.5).ceil() + 6.;
    // Negative values need their own strip above the category labels.
    let negative = chart.values().any(|v| v < 0);
    let bands = if negative { 4. } else { 3. };
    let show_labels = h > bands * band && step >= 2.5 * font.size as f64;
    let pad = if show_labels { band } else { 4_f64.min(h / 4.) };
    let top = y + pad;
    let bottom = y + h - pad - if show_labels && negative { band } else { 0. };
    let cy = scale(chart.values(), top, bottom - top);
    let zero = cy(0);
    for i in 0..=4 {
        let level = top + (bottom - top) * i as f64 / 4.;
        if (level - zero).abs() > 2. {
            out.fill(
                Bounds::new(x, level.round(), w, 1.),
                0.,
                Ink::new(ink, 0.11),
            );
        }
    }
    out.fill(Bounds::new(x, zero.round(), w, 1.), 0., Ink::new(ink, 0.32));

    match chart.kind() {
        ChartKind::Bar => {
            let width = (step * 0.6).min(72.);
            for (i, n) in chart.values().enumerate() {
                let end = cy(n);
                if n != 0 {
                    out.fill(
                        Bounds::new(cx(i) - width / 2., zero.min(end), width, (end - zero).abs()),
                        4.,
                        ink,
                    );
                }
            }
        }
        ChartKind::Line => {
            let points: Box<[_]> = chart
                .values()
                .enumerate()
                .map(|(i, n)| (cx(i), cy(n)))
                .collect();
            if step >= 10. || count == 1 {
                for &(x, y) in &points {
                    out.fill(Bounds::new(x - 4., y - 4., 8., 8.), 4., ink);
                }
            }
            if count > 1 {
                out.commands.push(Command::Polyline {
                    points,
                    width: 2.5,
                    ink: ink.into(),
                });
            }
        }
    }

    if show_labels {
        let labels = Labels {
            font,
            metrics,
            width: (step - 4.).floor(),
        };
        for (i, n) in chart.values().enumerate() {
            let offset = if n < 0 { band / 2. } else { -band / 2. };
            let value = n.to_string();
            if font.layout(metrics, &value).pixel_size().0 as f64 <= labels.width {
                labels.center(out, &value, cx(i), cy(n) + offset);
            }
            labels.center(out, &chart.label(i).unwrap(), cx(i), y + h - band / 2.);
        }
    }
}
