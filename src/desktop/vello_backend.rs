//! Experimental Vulkan rasterizer. Both the retained frame and presentation
//! stay on the device. Only the offscreen comparison reads pixels back.
use super::display::{Backend, Bounds, Command, Ink, Pixels, Viewport};
use super::layout::TextRun;
use pangocairo::{cairo, functions, pango};
use sdl3::video::Window;
use std::{collections::HashMap, rc::Rc};
use vello::{
    AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene,
    kurbo::{Affine, BezPath, Cap, Join, Rect, Stroke},
    peniko::{Color, Fill},
};
use wgpu::{Texture, TextureFormat, TextureUsages as Usage};

type Error = Box<dyn std::error::Error>;

fn color(Ink { rgb, alpha }: Ink) -> Color {
    Color::from_rgba8(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
        (alpha * 255.).round() as u8,
    )
}

fn rect(b: Bounds) -> Rect {
    Rect::new(b.x, b.y, b.x + b.w, b.y + b.h)
}

fn stroke(width: f64) -> Stroke {
    Stroke::new(width)
        .with_caps(Cap::Butt)
        .with_join(Join::Miter)
        .with_miter_limit(10.)
}

// Preserve Pango's shaping, fallback and line breaks. Cairo extracts the
// outlines on a scratch context, Vello rasterizes them with the other paths.
fn outline(c: &cairo::Context, layout: &pango::Layout) -> Result<BezPath, cairo::Error> {
    c.new_path();
    c.move_to(0., 0.);
    functions::layout_path(c, layout);
    let mut path = BezPath::new();
    for segment in c.copy_path()?.iter() {
        use cairo::PathSegment::*;
        match segment {
            MoveTo(p) => path.move_to(p),
            LineTo(p) => path.line_to(p),
            CurveTo(a, b, p) => path.curve_to(a, b, p),
            ClosePath => path.close_path(),
        }
    }
    Ok(path)
}

// Cache entire shaped runs, including Pango fallback and ellipsis. Keep
// placement and color out of the key so scrolling and hover can reuse paths.
#[derive(Hash, PartialEq, Eq)]
struct OutlineKey {
    context: pango::Context,
    font: Option<pango::FontDescription>,
    text: String,
    width: i32,
    height: i32,
    align: pango::Alignment,
    ellipsize: pango::EllipsizeMode,
}

#[derive(Default)]
struct Outlines {
    scale: (f64, f64),
    entries: HashMap<OutlineKey, (usize, Rc<BezPath>)>,
    elements: usize,
    hits: usize,
    misses: usize,
}

impl Outlines {
    fn get(&mut self, c: &cairo::Context, run: &TextRun) -> Result<Rc<BezPath>, cairo::Error> {
        let layout = run.layout();
        let key = OutlineKey {
            context: layout.context(),
            font: layout.font_description(),
            text: layout.text().into(),
            width: layout.width(),
            height: layout.height(),
            align: layout.alignment(),
            ellipsize: layout.ellipsize(),
        };
        let stamp = self.hits + self.misses;
        if let Some((used, path)) = self.entries.get_mut(&key) {
            *used = stamp;
            self.hits += 1;
            return Ok(path.clone());
        }
        self.misses += 1;
        let path = Rc::new(outline(c, &layout)?);
        let len = path.elements().len();
        const MAX_ELEMENTS: usize = 65_536;
        if len <= MAX_ELEMENTS {
            while self.entries.len() >= 256 || self.elements + len > MAX_ELEMENTS {
                let oldest = self.entries.values().map(|(t, _)| *t).min().unwrap();
                self.entries.retain(|_, (t, p)| {
                    if *t == oldest {
                        self.elements -= p.elements().len();
                    }
                    *t != oldest
                });
            }
            self.elements += len;
            self.entries.insert(key, (stamp, path.clone()));
        }
        Ok(path)
    }
}

struct Targets {
    frame: Texture,
    scratch: Texture,
}

impl Targets {
    fn new(device: &wgpu::Device, (width, height): (u32, u32)) -> Result<Self, Error> {
        if width.min(height) == 0 || width.max(height) > device.limits().max_texture_dimension_2d {
            return Err(format!("unsupported GPU target {width}x{height}").into());
        }
        let texture = |label, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: usage | Usage::COPY_SRC | Usage::STORAGE_BINDING,
                view_formats: &[],
            })
        };
        Ok(Self {
            frame: texture(
                "Rattle Native frame",
                Usage::COPY_DST | Usage::TEXTURE_BINDING,
            ),
            scratch: texture("Rattle Native patch", Usage::empty()),
        })
    }
}

struct Presentation<'w> {
    surface: wgpu::Surface<'w>,
    config: wgpu::SurfaceConfiguration,
    blitter: wgpu::util::TextureBlitter,
}

pub(super) struct VelloBackend<'w> {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    scene: Scene,
    paths: cairo::Context,
    cache_text: bool,
    outlines: Outlines,
    targets: Option<Targets>,
    presentation: Option<Presentation<'w>>,
}

impl<'w> VelloBackend<'w> {
    pub fn new(window: Option<&'w Window>) -> Result<Self, Error> {
        let instance = wgpu::Instance::default();
        let surface = if let Some(window) = window {
            // SAFETY: SDL owns both handles. Presentation borrows the window
            // for 'w and is dropped on the SDL thread before the window.
            Some(unsafe {
                instance.create_surface_unsafe(
                    wgpu::SurfaceTargetUnsafe::from_display_and_window(window, window)?,
                )?
            })
        } else {
            None
        };
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: surface.as_ref(),
            ..Default::default()
        }))?;
        let info = adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu {
            return Err("Vello requires a hardware Vulkan adapter".into());
        }
        eprintln!("rattle-native vello: {} ({:?})", info.name, info.backend);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: adapter.features() & wgpu::Features::CLEAR_TEXTURE,
                ..Default::default()
            }))?;
        let presentation = if let Some(surface) = surface {
            let mut config = surface
                .get_default_config(&adapter, 1, 1)
                .ok_or("unsupported surface")?;
            // Display List colors are already sRGB encoded.
            config.format = surface
                .get_capabilities(&adapter)
                .formats
                .into_iter()
                .find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm))
                .ok_or("no unorm surface format")?;
            let blitter = wgpu::util::TextureBlitter::new(&device, config.format);
            Some(Presentation {
                surface,
                config,
                blitter,
            })
        } else {
            None
        };
        let renderer = Renderer::new(
            &device,
            RendererOptions {
                use_cpu: false,
                antialiasing_support: AaSupport::area_only(),
                ..Default::default()
            },
        )?;
        let paths =
            cairo::Context::new(&cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1)?)?;
        Ok(Self {
            device,
            queue,
            renderer,
            scene: Scene::new(),
            paths,
            outlines: Outlines::default(),
            cache_text: true,
            targets: None,
            presentation,
        })
    }

    pub fn present(&mut self) -> Result<(), Error> {
        use wgpu::CurrentSurfaceTexture::*;
        let p = self.presentation.as_mut().ok_or("missing window")?;
        let frame = &self.targets.as_ref().ok_or("missing frame")?.frame;
        let mut current = p.surface.get_current_texture();
        if matches!(current, Outdated | Timeout) {
            p.surface.configure(&self.device, &p.config);
            current = p.surface.get_current_texture();
        }
        let reconfigure = matches!(current, Suboptimal(_));
        let output = match current {
            Success(t) | Suboptimal(t) => t,
            Occluded => return Ok(()),
            other => return Err(format!("Vulkan surface: {other:?}").into()),
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        p.blitter.copy(
            &self.device,
            &mut encoder,
            &frame.create_view(&Default::default()),
            &output.texture.create_view(&Default::default()),
        );
        self.queue.submit([encoder.finish()]);
        self.queue.present(output);
        if reconfigure {
            p.surface.configure(&self.device, &p.config);
        }
        Ok(())
    }
}

impl Backend<TextRun> for VelloBackend<'_> {
    type Error = Error;
    fn draw<'a>(
        &mut self,
        vp: Viewport,
        damage: &[Pixels],
        commands: impl Iterator<Item = &'a Command<TextRun>>,
    ) -> Result<(), Error> {
        let (width, height) = vp.pixels;
        let full = damage.contains(&vp.full());
        if self
            .targets
            .as_ref()
            .is_none_or(|t| (t.frame.width(), t.frame.height()) != vp.pixels)
        {
            if !full {
                return Err("new GPU target requires a complete frame".into());
            }
            self.targets = Some(Targets::new(&self.device, vp.pixels)?);
            if let Some(p) = &mut self.presentation {
                p.config.width = width;
                p.config.height = height;
                p.surface.configure(&self.device, &p.config);
            }
        }
        let targets = self.targets.as_ref().unwrap();
        let (sx, sy) = vp.scale();
        if self.outlines.scale != (sx, sy) {
            self.outlines = Outlines {
                scale: (sx, sy),
                ..Default::default()
            };
        }
        self.paths.identity_matrix();
        self.paths.scale(sx, sy);
        // Retain a viewport-sized scratch allocation across patches. Dispatch
        // Vello only over the bounding box, translated by whole device pixels.
        let area = damage.iter().copied().reduce(Pixels::union).unwrap();
        let scale = Affine::translate((-(area.x as f64), -(area.y as f64)))
            * Affine::scale_non_uniform(sx, sy);
        let scene = &mut self.scene;
        scene.reset();
        let mut base_color = Color::TRANSPARENT;
        for cmd in commands {
            match *cmd {
                Command::Clear(rgb) => {
                    scene.reset();
                    base_color = color(rgb.into());
                }
                Command::Fill {
                    bounds,
                    radius,
                    ink,
                } => scene.fill(
                    Fill::NonZero,
                    scale,
                    color(ink),
                    None,
                    &rect(bounds).to_rounded_rect(radius),
                ),
                Command::Stroke {
                    bounds,
                    radius,
                    width,
                    ink,
                } => scene.stroke(
                    &stroke(width),
                    scale,
                    color(ink),
                    None,
                    &rect(bounds).to_rounded_rect(radius),
                ),
                Command::Polyline {
                    ref points,
                    width,
                    ink,
                } => {
                    if let Some((&start, rest)) = points.split_first() {
                        let mut path = BezPath::new();
                        path.move_to(start);
                        for &point in rest {
                            path.line_to(point);
                        }
                        scene.stroke(&stroke(width), scale, color(ink), None, &path);
                    }
                }
                Command::Text {
                    origin,
                    ref run,
                    ink,
                } => {
                    let path = if self.cache_text {
                        self.outlines.get(&self.paths, run)?
                    } else {
                        Rc::new(outline(&self.paths, &run.layout())?)
                    };
                    scene.fill(
                        Fill::NonZero,
                        scale * Affine::translate(origin),
                        color(ink),
                        None,
                        path.as_ref(),
                    );
                }
                Command::PushClip(bounds) => {
                    scene.push_clip_layer(Fill::NonZero, scale, &rect(bounds))
                }
                Command::PopClip => scene.pop_layer(),
            }
        }
        let target = if full {
            &targets.frame
        } else {
            &targets.scratch
        };
        self.renderer.render_to_texture(
            &self.device,
            &self.queue,
            scene,
            &target.create_view(&Default::default()),
            &RenderParams {
                base_color,
                width: area.w,
                height: area.h,
                antialiasing_method: AaConfig::Area,
            },
        )?;
        if !full {
            // The filtered scene is only valid inside damage. Overlapping
            // rectangles copy identical bytes, never blend a layer twice.
            let mut encoder = self.device.create_command_encoder(&Default::default());
            for &Pixels { x, y, w, h } in damage {
                let origin = wgpu::Origin3d { x, y, z: 0 };
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        origin: wgpu::Origin3d {
                            x: x - area.x,
                            y: y - area.y,
                            z: 0,
                        },
                        ..target.as_image_copy()
                    },
                    wgpu::TexelCopyTextureInfo {
                        origin,
                        ..targets.frame.as_image_copy()
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
            self.queue.submit([encoder.finish()]);
        }
        Ok(())
    }
}

// Offscreen measurement only. Never synchronize or map a buffer in present().
impl VelloBackend<'_> {
    pub fn set_cache_text(&mut self, enabled: bool) {
        self.cache_text = enabled;
    }

    pub fn outline_stats(&self) -> (usize, usize, usize) {
        (
            self.outlines.hits,
            self.outlines.misses,
            self.outlines.entries.len(),
        )
    }

    pub fn wait(&self) -> Result<(), Error> {
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        Ok(())
    }

    pub fn rgba(&self) -> Result<Vec<u8>, Error> {
        let frame = &self.targets.as_ref().ok_or("missing frame")?.frame;
        let row = frame.width() * 4;
        let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Rattle Native readback"),
            size: u64::from(stride) * u64::from(frame.height()),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            frame.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            frame.size(),
        );
        self.queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.wait()?;
        rx.recv()??;
        let data = slice.get_mapped_range()?;
        Ok(data
            .chunks_exact(stride as usize)
            .flat_map(|line| line[..row as usize].iter().copied())
            .collect())
    }
}

#[cfg(test)]
#[test]
fn outlines_are_bounded_and_keep_recent_labels() {
    let vp = Viewport {
        size: (400, 500),
        pixels: (400, 500),
    };
    let metrics = super::layout::text_context(vp).unwrap();
    let font = super::layout::Font::default();
    let c = cairo::Context::new(cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).unwrap())
        .unwrap();
    let mut cache = Outlines::default();
    for i in 0..360 {
        let layout = font.layout(&metrics, &i.to_string());
        cache.get(&c, &TextRun::capture(&layout)).unwrap();
        cache
            .get(&c, &TextRun::capture(&font.layout(&metrics, "↑")))
            .unwrap();
    }
    assert_eq!(cache.hits, 359);
    assert_eq!(cache.misses, 361);
    assert_eq!(cache.entries.len(), 256);
    assert!(cache.elements <= 65536);
    let long = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".repeat(10);
    for i in 0..30 {
        let layout = font.layout(&metrics, &format!("{long}{i}"));
        cache.get(&c, &TextRun::capture(&layout)).unwrap();
        assert!(cache.elements <= 65536);
    }
    assert!(cache.entries.len() < 256);
}
