#![cfg(feature = "desktop")]

use rattle_native::desktop::drawing::{
    Bounds, Canvas, Font, Ink, PixelFormat, Pixels, Slot, Viewport,
};

const VP: Viewport = Viewport {
    size: (8, 4),
    pixels: (10, 8),
};

fn pixel(canvas: &mut Canvas, x: usize, y: usize) -> u32 {
    let buf = canvas.pixels().unwrap();
    assert_eq!(buf.format, PixelFormat::Argb32Premultiplied);
    let offset = y * buf.stride + x * 4;
    u32::from_ne_bytes(buf.bytes()[offset..offset + 4].try_into().unwrap())
}

#[test]
fn logical_damage_rounds_out_and_clips() {
    assert_eq!(VP.scale(), (1.25, 2.));
    assert_eq!(
        VP.rect(Bounds::new(1., -1., 2., 3.), 0.),
        Some(Pixels {
            x: 1,
            y: 0,
            w: 3,
            h: 4
        })
    );
    assert_eq!(
        VP.rect(Bounds::new(7., 3., 2., 2.), 1.),
        Some(Pixels {
            x: 7,
            y: 4,
            w: 3,
            h: 4
        })
    );
    for b in [
        Bounds::new(-4., 0., 4., 1.),
        Bounds::new(1., 1., 0., 1.),
        Bounds::new(8., 0., 4., 1.),
    ] {
        assert_eq!(VP.rect(b, 0.), None);
    }
}

#[test]
fn replay_only_touches_clipped_device_pixels() {
    let mut canvas = Canvas::new(VP).unwrap();
    canvas.set_background(0x123456);
    canvas.replay_full().unwrap();
    canvas.set_background(0xabcdef);
    canvas.replay(&[]).unwrap();
    canvas
        .replay(&[
            Pixels {
                x: u32::MAX,
                y: 0,
                w: 2,
                h: 8,
            },
            Pixels {
                x: 0,
                y: 1,
                w: 0,
                h: 5,
            },
            Pixels {
                x: 9,
                y: 7,
                w: u32::MAX,
                h: u32::MAX,
            },
        ])
        .unwrap();
    for y in 0..8 {
        for x in 0..10 {
            assert_eq!(
                pixel(&mut canvas, x, y),
                if (x, y) == (9, 7) {
                    0xffabcdef
                } else {
                    0xff123456
                }
            );
        }
    }
}

#[test]
fn resize_is_atomic_and_checks_both_sizes() {
    let mut canvas = Canvas::new(VP).unwrap();
    canvas.set_background(0xabcdef);
    canvas.replay_full().unwrap();
    assert!(!canvas.resize(VP).unwrap());
    for vp in [
        Viewport { size: (0, 1), ..VP },
        Viewport {
            pixels: (1, 0),
            ..VP
        },
        Viewport {
            pixels: (u32::MAX, 1),
            ..VP
        },
    ] {
        assert!(canvas.resize(vp).is_err());
        assert_eq!(canvas.viewport(), VP);
        assert_eq!(pixel(&mut canvas, 0, 0), 0xffabcdef);
    }
    assert!(
        canvas
            .resize(Viewport {
                size: (16, 8),
                ..VP
            })
            .unwrap()
    );
    canvas.replay_full().unwrap();
    assert_eq!(pixel(&mut canvas, 0, 0), 0xff000000);
    assert!(
        canvas
            .resize(Viewport {
                size: (16, 8),
                pixels: (20, 16)
            })
            .unwrap()
    );
}

#[test]
fn ordered_layers_restore_clips_and_erase_moved_content() {
    let mut canvas = Canvas::new(Viewport {
        size: (10, 8),
        pixels: (10, 8),
    })
    .unwrap();
    let all = Bounds::new(0., 0., 10., 8.);
    let left = Bounds::new(0., 0., 5., 8.);
    let right = Bounds::new(5., 0., 5., 8.);
    canvas
        .set_layer(Slot::Background, all, |l| l.fill(all, 0., 0xff0000))
        .unwrap();
    assert!(canvas.set_layer(Slot::Content(1), all, |_| {}).is_err());
    canvas
        .set_layer(Slot::Content(0), left, |l| l.fill(all, 0., 0x00ff00))
        .unwrap();
    canvas
        .set_layer(Slot::Content(1), all, |l| {
            l.clipped(left, |l| {
                l.clipped(Bounds::new(0., 0., 1., 1.), |l| l.fill(all, 0., 0x0000ff));
                l.fill(Bounds::new(0., 1., 10., 1.), 0., 0xffffff);
            });
            l.stroke(Bounds::new(1., 3., 8., 4.), 1., 2., 0x112233);
        })
        .unwrap();
    canvas
        .set_layer(Slot::Overlay, all, |l| {
            l.polyline(&[(0., 4.5), (10., 4.5)], 1., 0xabcdef)
        })
        .unwrap();
    canvas.replay_full().unwrap();
    assert_eq!(pixel(&mut canvas, 0, 0), 0xff0000ff);
    assert_eq!(pixel(&mut canvas, 3, 1), 0xffffffff);
    assert_eq!(pixel(&mut canvas, 6, 1), 0xffff0000);
    assert_eq!(pixel(&mut canvas, 3, 0), 0xff00ff00);
    assert_eq!(pixel(&mut canvas, 6, 3), 0xff112233);
    assert_eq!(pixel(&mut canvas, 6, 4), 0xffabcdef);
    let moved = canvas
        .set_layer(Slot::Content(0), right, |l| l.fill(all, 0., 0x00ff00))
        .unwrap()
        .unwrap();
    assert_eq!(moved, canvas.viewport().full());
    canvas.replay(&[moved]).unwrap();
    assert_eq!(pixel(&mut canvas, 3, 0), 0xffff0000);
    assert_eq!(pixel(&mut canvas, 6, 0), 0xff00ff00);
    assert_eq!(pixel(&mut canvas, 0, 0), 0xff0000ff);
    canvas.clear_content();
    canvas.replay_full().unwrap();
    assert_eq!(pixel(&mut canvas, 0, 0), 0xffff0000);
    assert_eq!(pixel(&mut canvas, 6, 4), 0xffabcdef);
}

#[test]
fn overlapping_damage_blends_once_and_preserves_the_gap() {
    let mut canvas = Canvas::new(VP).unwrap();
    canvas.replay_full().unwrap();
    let all = Bounds::new(0., 0., 8., 4.);
    canvas
        .set_layer(Slot::Content(0), all, |l| {
            l.fill(all, 0., Ink::new(0xff0000, 0.5))
        })
        .unwrap();
    canvas
        .replay(&[
            Pixels {
                x: 0,
                y: 0,
                w: 6,
                h: 3,
            },
            Pixels {
                x: 4,
                y: 1,
                w: 6,
                h: 7,
            },
        ])
        .unwrap();
    assert_eq!(pixel(&mut canvas, 0, 0), 0xff800000);
    assert_eq!(pixel(&mut canvas, 4, 1), 0xff800000);
    assert_eq!(pixel(&mut canvas, 9, 7), 0xff800000);
    assert_eq!(pixel(&mut canvas, 2, 5), 0xff000000);
    let erased = canvas
        .set_layer(Slot::Content(0), Bounds::new(-3., 0., 2., 1.), |_| {})
        .unwrap();
    assert_eq!(erased, Some(VP.full()));
    canvas.replay_full().unwrap();
    assert_eq!(pixel(&mut canvas, 4, 1), 0xff000000);
}

#[test]
fn layout_is_immutable_and_cursors_use_utf8_offsets() {
    let canvas = Canvas::new(VP).unwrap();
    let context = canvas.text_context();
    let font = Font::new("Monospace", 15.);
    let text = "中文e\u{301}👩‍💻";
    let run = context.layout(text, font).unwrap();
    let size = run.size();
    assert!(size.0 > 0. && size.1 > 0.);
    for i in 0..=text.len() {
        assert_eq!(run.cursor(i).is_some(), text.is_char_boundary(i));
    }
    assert!(run.cursor(usize::MAX).is_none());
    assert!(run.cursor(text.len()).unwrap().x > 0.);
    assert!(run.cursor(0).unwrap().h > 0.);
    let bold = Font {
        bold: true,
        italic: true,
        ..font
    };
    let long = context.layout(&"a\nb".repeat(100), bold).unwrap();
    assert!(long.size().0 > 100.);
    assert_eq!(long.cursor(0).unwrap().y, long.cursor(300).unwrap().y);
    assert_eq!(run.clone().size(), size);
    assert!(context.layout("a\0b", font).is_err());
    assert!(context.layout("x", Font::new("Mono", f64::NAN)).is_err());
}

#[test]
fn stale_runs_cannot_replace_or_append_layers() {
    let mut canvas = Canvas::new(VP).unwrap();
    let old = canvas
        .text_context()
        .layout("x", Font::new("Sans", 8.))
        .unwrap();
    let size = old.size();
    let all = Bounds::new(0., 0., 8., 4.);
    canvas
        .set_layer(Slot::Content(0), all, |l| l.text((0., 0.), &old, 0xffffff))
        .unwrap();
    canvas
        .resize(Viewport {
            size: (16, 8),
            pixels: (20, 16),
        })
        .unwrap();
    let stale = |l: &mut rattle_native::desktop::drawing::Layer<'_>| {
        l.clipped(all, |l| l.text((0., 0.), &old, 0xffffff));
    };
    assert!(canvas.set_layer(Slot::Content(0), all, stale).is_err());
    assert!(canvas.set_layer(Slot::Content(1), all, |_| {}).is_err());
    canvas
        .set_layer(Slot::Content(0), all, |l| l.fill(all, 0., 0xff0000))
        .unwrap();
    assert!(canvas.set_layer(Slot::Content(0), all, stale).is_err());
    canvas.replay_full().unwrap();
    assert_eq!(pixel(&mut canvas, 2, 2), 0xffff0000);
    assert_eq!(old.size(), size);
}
