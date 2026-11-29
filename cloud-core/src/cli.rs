//! Manual headless rendering, export, and performance measurements.

use crate::{Camera, PointStyle, Renderer};
use std::time::Instant;

pub fn cli() -> bool {
    let args: Vec<_> = std::env::args().collect();
    if !args.iter().any(|a| a == "--smoke" || a == "--bench") {
        return false;
    }
    let r = Renderer::new();
    if let Some(px) = args
        .iter()
        .position(|a| a == "--point-px")
        .and_then(|i| args.get(i + 1))
        .and_then(|a| a.parse::<f32>().ok())
    {
        r.set_style(PointStyle {
            min_pixels: px,
            ..r.style()
        });
    }
    let mut times = Vec::new();
    let iterations = if args.iter().any(|a| a == "--bench") {
        32
    } else {
        1
    };
    for i in 0..iterations {
        let mut c = Camera::default();
        c.yaw += i as f32 * 0.035;
        let f = r.render(c, 1200, 800);
        if i > 1 {
            times.push(f.milliseconds);
        }
        if i == 0 {
            println!(
                "{} points | {} | first frame {:.2} ms",
                r.points.len(),
                r.adapter_name,
                f.milliseconds
            );
            // Many sparse flag changes measure selection work separately from rendering/readback.
            if args.iter().any(|a| a == "--bench") {
                let now = Instant::now();
                for n in 0..1000 {
                    r.select(Some(n * 7919 % r.points.len() as u32), true);
                }
                println!(
                    "1000 Ctrl-toggle flag updates: {:.2} ms; {} selected",
                    now.elapsed().as_secs_f64() * 1000.,
                    r.selected_count()
                );
                r.select(None, false);
            }
            if let Some(path) = args
                .iter()
                .position(|a| a == "--ppm")
                .and_then(|i| args.get(i + 1))
            {
                use std::io::Write;
                let mut out = std::fs::File::create(path).unwrap();
                write!(out, "P6\n{} {}\n255\n", f.width, f.height).unwrap();
                for p in f.rgba.chunks_exact(4) {
                    out.write_all(&p[..3]).unwrap();
                }
            }
        }
    }
    if !times.is_empty() {
        times.sort_by(f64::total_cmp);
        println!("1200x800 render + color/ID readback: median {:.2} ms, p95 {:.2} ms ({} samples after warmup)",times[times.len()/2],times[(times.len()*95/100).min(times.len()-1)],times.len());
    }
    true
}
