//! Run with `tests/drawing-consumer.sh` to exercise the public API outside the workspace.
use rattle_native::desktop::drawing::{
    Bounds, Canvas, Error, Font, Ink, PixelFormat, Pixels, Slot, Viewport,
};

const SIZE: (u32, u32) = (864, 584); // 96 × 26 cells of 9 × 21, plus a 38-unit header.
const FONT: Font<'_> = Font::new("Monospace", 15.);

#[derive(Default)]
struct Scene {
    edited: bool,
    cursor: usize,
    preedit: bool,
    count: u32,
}

impl Scene {
    fn row(&self, canvas: &mut Canvas, i: usize) -> Result<Option<Pixels>, Error> {
        let text = canvas.text_context();
        let y = 38. + i as f64 * 21.;
        let bounds = Bounds::new(0., y, canvas.viewport().size.0 as f64, 21.);
        let label = if i == 0 {
            "中文"
        } else if self.edited {
            "e\u{301} 👩‍💻"
        } else {
            "hello"
        };
        let run = text.layout(
            label,
            Font {
                bold: i == 0,
                italic: i == 1,
                ..FONT
            },
        )?;
        let composition = text.layout("輸入", FONT)?;
        canvas.set_layer(Slot::Content(i), bounds, |l| {
            l.fill(bounds, 0., 0x151822);
            l.text((9., y), &run, 0xe4e9f7);
            if self.cursor == i {
                let x = 10. * 9.;
                if self.preedit {
                    l.fill(Bounds::new(x, y, 36., 21.), 0., Ink::new(0x7788ff, 0.5));
                    l.text((x, y), &composition, 0xffffff);
                    l.polyline(
                        &[(x, y + 18.), (x + 9., y + 19.), (x + 18., y + 18.)],
                        1.,
                        0xffffff,
                    );
                }
                l.fill(Bounds::new(x, y, 2., 20.), 0., 0xafa4ff);
            }
        })
    }

    fn header(&self, canvas: &mut Canvas) -> Result<Option<Pixels>, Error> {
        let text = canvas.text_context();
        let label = format!("Find    {}/10", self.count);
        let run = text.layout(&label, FONT)?;
        let shift = (run.cursor(label.len()).unwrap().x - 80.).max(0.);
        let header = Bounds::new(0., 0., canvas.viewport().size.0 as f64, 38.);
        canvas.set_layer(Slot::Overlay, header, |l| {
            l.fill(header, 0., 0x1c2030);
            l.clipped(Bounds::new(9., 4., 81., 30.), |l| {
                l.text((9. - shift, 8.), &run, 0xffffff);
            });
        })
    }

    fn full(&self, canvas: &mut Canvas) -> Result<(), Error> {
        canvas.set_background(0x33394e);
        self.row(canvas, 0)?;
        self.row(canvas, 1)?;
        self.header(canvas)?;
        canvas.replay_full()
    }
}

// Simulate a presenter with padded rows. Copy only the requested rectangles,
// reading the source with its own stride. The padding stays at the sentinel.
fn present(canvas: &mut Canvas, damage: &[Pixels], dest: &mut [u8]) -> Result<(), Error> {
    let pitch = canvas.viewport().pixels.0 as usize * 4 + 16;
    let src = canvas.pixels()?;
    assert_eq!(src.format, PixelFormat::Argb32Premultiplied);
    for r in damage {
        let x = r.x as usize * 4;
        let len = r.w as usize * 4;
        for y in r.y..r.y + r.h {
            let a = y as usize * src.stride + x;
            let b = y as usize * pitch + x;
            dest[b..b + len].copy_from_slice(&src.bytes()[a..a + len]);
        }
    }
    Ok(())
}

fn snapshot(canvas: &mut Canvas) -> Result<Vec<u8>, Error> {
    let vp = canvas.viewport();
    let (w, h) = vp.pixels;
    let mut dest = vec![0xa5; (w as usize * 4 + 16) * h as usize];
    present(canvas, &[vp.full()], &mut dest)?;
    let row_bytes = w as usize * 4;
    assert!(
        dest.chunks_exact(row_bytes + 16)
            .all(|row| row[row_bytes..] == [0xa5; 16])
    );
    Ok(dest)
}

fn compare(canvas: &mut Canvas, scene: &Scene, damage: &[Pixels]) -> Result<(), Error> {
    let mut presented = snapshot(canvas)?;
    canvas.replay(damage)?;
    present(canvas, damage, &mut presented)?;
    let actual = snapshot(canvas)?;
    assert!(presented == actual, "pixels outside damage changed");

    let mut reference = Canvas::new(canvas.viewport())?;
    scene.full(&mut reference)?;
    let expected = snapshot(&mut reference)?;
    let diff = actual.iter().zip(expected).position(|(a, b)| *a != b);
    assert_eq!(
        diff,
        None,
        "first differing byte at {:?}, damage {damage:?}",
        canvas.viewport()
    );
    Ok(())
}

fn check(pixels: (u32, u32)) -> Result<(), Error> {
    let vp = Viewport { size: SIZE, pixels };
    let mut canvas = Canvas::new(vp)?;
    let mut scene = Scene::default();
    scene.full(&mut canvas)?;
    let initial = snapshot(&mut canvas)?;

    scene.edited = true;
    let second = scene.row(&mut canvas, 1)?.unwrap();
    compare(&mut canvas, &scene, &[second])?;
    assert!(
        snapshot(&mut canvas)? != initial,
        "the text edit was invisible"
    );

    scene.cursor = 1;
    let first = scene.row(&mut canvas, 0)?.unwrap();
    scene.row(&mut canvas, 1)?;
    compare(&mut canvas, &scene, &[first, second])?;
    scene.count = 3;
    let header = scene.header(&mut canvas)?.unwrap();
    compare(&mut canvas, &scene, &[header])?;

    let before = snapshot(&mut canvas)?;
    scene.preedit = true;
    scene.row(&mut canvas, 1)?;
    let overlap = Pixels {
        x: 50,
        w: 300,
        ..second
    };
    compare(&mut canvas, &scene, &[second, overlap])?;
    assert!(snapshot(&mut canvas)? != before);
    scene.preedit = false;
    scene.row(&mut canvas, 1)?;
    compare(&mut canvas, &scene, &[second])?;
    assert!(snapshot(&mut canvas)? == before);
    compare(&mut canvas, &scene, &[])?;
    canvas.replay(&[Pixels {
        x: pixels.0,
        w: u32::MAX,
        ..second
    }])?;
    assert!(snapshot(&mut canvas)? == before);

    for next in [
        Viewport {
            size: (432, 290),
            pixels: (432, 290),
        },
        Viewport {
            size: (144 * 9, 38 + 60 * 21),
            pixels: (1296, 1298),
        },
        vp,
    ] {
        assert!(canvas.resize(next)?);
        scene.full(&mut canvas)?;
        compare(&mut canvas, &scene, &[next.full()])?;
    }
    assert!(snapshot(&mut canvas)? == before);
    println!("PASS {pixels:?}");
    Ok(())
}

fn main() -> Result<(), Error> {
    for pixels in [SIZE, (1080, 730), (1728, 1168)] {
        check(pixels)?;
    }
    Ok(())
}

#[test]
fn scaled_partial_replay_matches_full_redraw() -> Result<(), Error> {
    main()
}
