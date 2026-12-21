//! Offscreen replay benchmark. Each timing run uses its own process. The
//! separate comparison run replays exactly the same list on both backends.
use super::{
    CairoBackend, Pixels, Runtime, View, Viewport, render::Renderer, vello_backend::VelloBackend,
};
use std::time::{Duration, Instant};

type Error = Box<dyn std::error::Error>;
const VP: Viewport = Viewport {
    size: (560, 610),
    pixels: (560, 610),
};

fn peak_rss() -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map_or_else(|| "n/a".into(), |kb| format!("{:.1} MiB", kb / 1024.))
}

pub fn run(ui: Runtime, mode: &str, key: &str, scale: u32) -> Result<(), Error> {
    let mut view = View::new(ui);
    if mode == "compare" {
        return compare(&mut view, key);
    }
    if !(1..=2).contains(&scale) {
        return Err("benchmark scale must be 1 or 2".into());
    }
    let vp = Viewport {
        size: VP.size,
        pixels: (VP.size.0 * scale, VP.size.1 * scale),
    };
    let start = Instant::now();
    let mut cpu = (mode == "cairo")
        .then(|| CairoBackend::new(vp.pixels))
        .transpose()?;
    let mut gpu = (mode == "vello")
        .then(|| VelloBackend::new(None))
        .transpose()?;
    let mut replay = |r: &Renderer, full: bool| -> Result<(), Error> {
        let all = [vp.full()];
        let damage = if full { &all[..] } else { &r.damage };
        if let Some(cpu) = &mut cpu {
            r.display.replay(cpu, damage)?;
            cpu.surface.flush();
        } else if let Some(gpu) = &mut gpu {
            r.display.replay(gpu, damage)?;
            gpu.wait()?;
        } else {
            return Err("expected cairo, vello or compare".into());
        }
        Ok(())
    };
    view.sync();
    view.record_frame(vp)?;
    replay(view.renderer.as_ref().unwrap(), true)?;
    let first = start.elapsed();
    let mut partial = Vec::new();
    let mut full = Vec::new();
    // Alternate order to reduce bias from replaying the same list twice.
    for i in 0..70 {
        view.ui.click_named(key)?;
        view.sync();
        view.record_frame(vp)?;
        let r = view.renderer.as_ref().unwrap();
        if r.damage.is_empty() {
            return Err("benchmark action produced no damage".into());
        }
        for complete in [i % 2 == 0, i % 2 != 0] {
            let start = Instant::now();
            replay(r, complete)?;
            let elapsed = start.elapsed();
            if i >= 10 {
                if complete { &mut full } else { &mut partial }.push(elapsed);
            }
        }
    }
    println!(
        "{mode} {scale}x: first={:.2} ms, replay p50/p95 (ms) damage={} full={}, peak RSS={}",
        first.as_secs_f64() * 1e3,
        summary(&mut partial),
        summary(&mut full),
        peak_rss()
    );
    Ok(())
}

fn compare(view: &mut View, key: &str) -> Result<(), Error> {
    let mut gpu = VelloBackend::new(None)?;
    for pixels in [VP.pixels, (700, 763), (1120, 1220)] {
        let mut previous = None;
        let mut worst = 0;
        let mut sum = 0u64;
        let mut changed = 0u64;
        let mut count = 0u64;
        for i in 0..4 {
            if i != 0 {
                view.ui.click_named(key)?;
            }
            view.sync();
            view.draw(VP.size, pixels)?;
            let r = view.renderer.as_ref().unwrap();
            r.display.replay(&mut gpu, &r.damage)?;
            let patch = gpu.rgba()?;
            r.display.replay(&mut gpu, &[r.display.viewport.full()])?;
            let full = gpu.rgba()?;
            let delta = verify_patch(previous.as_deref(), &patch, &full, pixels.0, &r.damage)?;
            worst = worst.max(delta);
            let cpu = view.backend.as_mut().unwrap().surface.data()?;
            if cpu.len() != full.len() {
                return Err("unexpected image stride".into());
            }
            for (a, b) in cpu
                .as_chunks::<4>()
                .0
                .iter()
                .zip(full.as_chunks::<4>().0.iter())
            {
                let [_, red, green, blue] = u32::from_ne_bytes(*a).to_be_bytes();
                let diff = [
                    red.abs_diff(b[0]),
                    green.abs_diff(b[1]),
                    blue.abs_diff(b[2]),
                ];
                sum += diff.iter().map(|&x| u64::from(x)).sum::<u64>();
                changed += u64::from(diff.iter().any(|&x| x > 8));
                count += 1;
            }
            previous = Some(full);
        }
        println!(
            "{}x{}: 4 frames, GPU damage vs full max={worst}/255, Cairo vs Vello RGB MAE={:.3}/255, pixels over 8={:.3}%",
            pixels.0,
            pixels.1,
            sum as f64 / (count * 3) as f64,
            100. * changed as f64 / count as f64
        );
    }
    Ok(())
}

pub(super) fn verify_patch(
    previous: Option<&[u8]>,
    patch: &[u8],
    full: &[u8],
    width: u32,
    damage: &[Pixels],
) -> Result<u8, Error> {
    if patch.len() != full.len() || previous.is_some_and(|p| p.len() != patch.len()) {
        return Err("incompatible GPU frame sizes".into());
    }
    if let Some(previous) = previous {
        for (i, (a, b)) in previous
            .as_chunks::<4>()
            .0
            .iter()
            .zip(patch.as_chunks::<4>().0.iter())
            .enumerate()
        {
            if a == b {
                continue;
            }
            let x = i as u32 % width;
            let y = i as u32 / width;
            if !damage
                .iter()
                .any(|r| r.intersects(Pixels { x, y, w: 1, h: 1 }))
            {
                return Err(format!("GPU wrote outside damage at ({x},{y})").into());
            }
        }
    }
    // Repeated full area-AA replays can round glyph edges one level apart.
    let max = patch
        .iter()
        .zip(full)
        .map(|(&a, &b)| a.abs_diff(b))
        .max()
        .unwrap_or(0);
    if max > 1 {
        return Err(format!("GPU damage vs full max channel difference {max}/255").into());
    }
    Ok(max)
}

fn summary(times: &mut [Duration]) -> String {
    times.sort_unstable();
    format!(
        "{:.3}/{:.3}",
        times[times.len().div_ceil(2) - 1].as_secs_f64() * 1e3,
        times[(times.len() * 95).div_ceil(100) - 1].as_secs_f64() * 1e3
    )
}

/// Exercise the same sync, layout, recording and drawing paths as a wheel
/// event, waiting for completion without paying for presentation or readback.
pub fn scroll(ui: Runtime, mode: &str) -> Result<(), Error> {
    let count = ui.list_view(ui.slot("tasks")?)?.len();
    let mut view = View::new(ui);
    let mut gpu = match mode {
        "cairo" => None,
        "vello" | "uncached" => {
            let mut backend = VelloBackend::new(None)?;
            backend.set_cache_text(mode == "vello");
            Some(backend)
        }
        _ => return Err("expected cairo, uncached or vello".into()),
    };
    let mut times = Vec::new();
    let mut max_nodes = 0;
    let mut max_shaped = 0;
    let mut outlines = (0, 0, 0);
    let mut baseline = (0, 0, 0);
    // Start with long jumps to exercise the full extent before sampling a
    // steady wheel sequence through the middle of the list.
    for i in 0..133 {
        let start = Instant::now();
        view.scroll = match i {
            0 => 0.,
            1 => view.max_scroll,
            2 => view.max_scroll * 0.5,
            _ => view.scroll + 42.,
        };
        view.sync();
        if let Some(gpu) = &mut gpu {
            view.record_frame(VP)?;
            let r = view.renderer.as_ref().unwrap();
            r.display.replay(gpu, &r.damage)?;
            gpu.wait()?;
            outlines = gpu.outline_stats();
        } else {
            view.draw(VP.size, VP.pixels)?;
            view.backend.as_ref().unwrap().surface.flush();
        }
        let elapsed = start.elapsed();
        let r = view.renderer.as_ref().unwrap();
        max_nodes = max_nodes.max(r.scene.order.len());
        if i == 12 {
            baseline = outlines;
        }
        if i >= 13 {
            max_shaped = max_shaped.max(r.work.shaped);
            times.push(elapsed);
        }
        let visible = view
            .hits
            .iter()
            .filter_map(|h| match h.target {
                super::Target::Task(_, id, _) if VP.rect(h.bounds, 0.).is_some() => Some(id),
                _ => None,
            })
            .max();
        if visible.is_none() || (i == 1 && visible != Some(count as u64)) || r.damage.is_empty() {
            return Err(format!("invalid scroll frame {i}, last visible ID {visible:?}").into());
        }
    }
    let hits = outlines.0 - baseline.0;
    let misses = outlines.1 - baseline.1;
    println!(
        "{mode} rows={count} nodes_max={max_nodes} shaped_max={max_shaped} frame_ms_p50/p95={} outlines_hit/total={hits}/{} entries={} peak_RSS={}",
        summary(&mut times),
        hits + misses,
        outlines.2,
        peak_rss()
    );
    Ok(())
}
