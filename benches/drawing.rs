//! Measure warmed up, cached terminal layers without a window or presentation.
use rattle_native::desktop::drawing::{Bounds, Canvas, Font, Pixels, Slot, Viewport};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

fn measure(canvas: &mut Canvas, damage: &[Pixels], iterations: u32) -> u64 {
    canvas.replay(damage).unwrap();
    let mut times = [0.; 9];
    for time in &mut times {
        let start = Instant::now();
        for _ in 0..iterations {
            canvas.replay(black_box(damage)).unwrap();
            black_box(canvas.pixels().unwrap());
        }
        *time = start.elapsed().as_secs_f64() * 1e6 / f64::from(iterations);
    }
    times.sort_by(f64::total_cmp);
    let mut hash = DefaultHasher::new();
    canvas.pixels().unwrap().bytes().hash(&mut hash);
    println!(
        "pixels={:?} rows={} median={:.1} us checksum={:016x}",
        canvas.viewport().pixels,
        damage.len(),
        times[4],
        hash.finish()
    );
    hash.finish()
}

fn main() {
    if cfg!(feature = "desktop") {
        eprintln!(
            "desktop selects Cairo. Run with --no-default-features --features software-drawing to benchmark software replay."
        );
        return;
    }
    for pixels in [(864, 584), (1080, 730), (1728, 1168)] {
        let mut canvas = Canvas::new(Viewport {
            size: (864, 584),
            pixels,
        })
        .unwrap();
        let ctx = canvas.text_context();
        let runs: Vec<_> = "deadbeef 0123456789"
            .chars()
            .map(|ch| {
                ctx.layout(&ch.to_string(), Font::new("monospace", 14.))
                    .unwrap()
            })
            .collect();
        let mut rows = Vec::new();
        for i in 0..26 {
            let y = 38. + 21. * i as f64;
            let b = Bounds::new(0., y, 864., 21.);
            let area = canvas
                .set_layer(Slot::Content(i), b, |layer| {
                    layer.fill(b, 0., 0x223344);
                    for j in 0..96 {
                        layer.text((9. * j as f64, y), &runs[(i + j) % runs.len()], 0xedd0ae);
                    }
                })
                .unwrap()
                .unwrap();
            rows.push(area);
        }
        let all = measure(&mut canvas, &rows, 10);
        let single = measure(&mut canvas, &rows[12..13], 25);
        assert_eq!(
            all, single,
            "replaying one unchanged row altered pixels at {pixels:?}"
        );
    }

    // Keep the visible work constant while increasing the offscreen text.
    let viewport = Viewport {
        size: (128, 32),
        pixels: (128, 32),
    };
    let mut canvas = Canvas::new(viewport).unwrap();
    let strip = Pixels {
        x: 55,
        y: 0,
        w: 18,
        h: 32,
    };
    for len in [64, 1024, 8192] {
        let text = "0123456789abcdef".repeat(len / 16);
        let run = canvas
            .text_context()
            .layout(&text, Font::new("monospace", 16.))
            .unwrap();
        let origin = (64. - run.size().0 * 0.5, 0.);
        canvas
            .set_layer(Slot::Content(0), Bounds::new(0., 0., 128., 32.), |layer| {
                layer.text(origin, &run, 0xffffff);
            })
            .unwrap();
        canvas.replay_full().unwrap();
        let full = canvas.pixels().unwrap().bytes().to_vec();
        print!("scrolled chars={len} strip=18 ");
        measure(&mut canvas, &[strip], 100);
        assert_eq!(canvas.pixels().unwrap().bytes(), full);
    }
}
