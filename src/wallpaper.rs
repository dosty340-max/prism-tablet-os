//! Procedural wallpapers at native resolution: flowing silk ribbons over a
//! deep-blue (or pale, in light mode) base. See DESIGN.md › Wallpaper.
use alloc::vec;
use alloc::vec::Vec;
use libm::{expf, sinf};

pub const NAMES: [&str; 3] = ["Flow", "Aurora", "Ember"];

struct Ribbon {
    y: f32,
    slope: f32,
    a1: f32,
    f1: f32,
    p1: f32,
    a2: f32,
    f2: f32,
    p2: f32,
    thick: f32,
    shift: f32,
    opacity: f32,
}

struct Kind {
    base_top: [f32; 3],
    base_bot: [f32; 3],
    glow: [f32; 3],
    stops: [[f32; 3]; 3],
    ribbons: [Ribbon; 3],
}

fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

fn kind(k: usize) -> Kind {
    let r = |y, slope, a1, f1, p1, a2, f2, p2, thick, shift, opacity| Ribbon { y, slope, a1, f1, p1, a2, f2, p2, thick, shift, opacity };
    match k {
        1 => Kind {
            base_top: hex(0x03122a),
            base_bot: hex(0x0b0726),
            glow: hex(0x1b4d7a),
            stops: [hex(0x2de2c4), hex(0x4f7cff), hex(0xb05cff)],
            ribbons: [
                r(0.30, 0.10, 0.10, 0.8, 0.4, 0.04, 2.1, 1.0, 0.13, 0.0, 0.85),
                r(0.52, 0.05, 0.08, 1.1, 2.0, 0.03, 2.7, 0.3, 0.10, 0.2, 0.75),
                r(0.74, -0.05, 0.07, 0.9, 4.1, 0.03, 3.1, 2.2, 0.09, 0.35, 0.6),
            ],
        },
        2 => Kind {
            base_top: hex(0x1a0612),
            base_bot: hex(0x0c0420),
            glow: hex(0x6a1630),
            stops: [hex(0xff3d6e), hex(0xff7a2e), hex(0xffc94a)],
            ribbons: [
                r(0.82, -0.45, 0.07, 0.9, 1.2, 0.03, 2.4, 0.2, 0.14, 0.0, 0.9),
                r(0.98, -0.50, 0.06, 1.2, 2.8, 0.025, 2.9, 1.7, 0.10, 0.15, 0.8),
                r(0.62, -0.40, 0.05, 1.0, 4.6, 0.02, 3.3, 0.9, 0.07, 0.3, 0.6),
            ],
        },
        _ => Kind {
            base_top: hex(0x070b2e),
            base_bot: hex(0x140a3c),
            glow: hex(0x3a1d8a),
            stops: [hex(0x7b3fe4), hex(0xe0399b), hex(0xff8a3d)],
            ribbons: [
                r(0.80, -0.42, 0.08, 0.85, 0.6, 0.03, 2.2, 1.4, 0.15, 0.0, 0.92),
                r(0.96, -0.40, 0.07, 1.05, 2.4, 0.03, 2.8, 0.5, 0.11, 0.12, 0.85),
                r(0.60, -0.38, 0.06, 0.95, 4.4, 0.025, 3.4, 2.6, 0.075, 0.25, 0.7),
            ],
        },
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn grad(stops: &[[f32; 3]; 3], s: f32) -> [f32; 3] {
    let s = s.clamp(0.0, 1.0) * 2.0;
    if s < 1.0 { lerp3(stops[0], stops[1], s) } else { lerp3(stops[1], stops[2], s - 1.0) }
}

/// Returns premultiplied opaque BGRA pixels.
pub fn generate(k: usize, dark: bool, w: usize, h: usize) -> Vec<u32> {
    let kd = kind(k);
    let mut out = vec![0u32; w * h];
    // exp(-x) lookup for x in [0, 32)
    let lut: Vec<f32> = (0..4096).map(|i| expf(-(i as f32) / 128.0)).collect();
    let ex = |x: f32| -> f32 {
        let i = (x * 128.0) as usize;
        if i >= 4096 { 0.0 } else { lut[i] }
    };
    let (mut base_top, mut base_bot, mut glow) = (kd.base_top, kd.base_bot, kd.glow);
    let mut stops = kd.stops;
    if !dark {
        base_top = lerp3(hex(0x8fa4f5), base_top, 0.15);
        base_bot = lerp3(hex(0xc4b0f7), base_bot, 0.10);
        glow = hex(0xeae4ff);
        for s in stops.iter_mut() {
            *s = lerp3(*s, [1.0, 1.0, 1.0], 0.18);
        }
    }
    let aspect = h as f32 / w as f32;
    // Per-column ribbon geometry.
    let mut cols: Vec<[(f32, f32, [f32; 3]); 3]> = Vec::with_capacity(w);
    for x in 0..w {
        let u = x as f32 / w as f32;
        let tau = core::f32::consts::TAU;
        let mut c = [(0.0, 0.0, [0.0; 3]); 3];
        for (i, r) in kd.ribbons.iter().enumerate() {
            let yc = r.y + r.slope * u + r.a1 * sinf(r.f1 * u * tau + r.p1) + r.a2 * sinf(r.f2 * u * tau + r.p2);
            let th = r.thick * (0.75 + 0.25 * sinf(1.7 * u * tau + r.p2 * 1.3));
            let col = grad(&stops, u * 1.15 - 0.05 + r.shift + 0.12 * sinf(u * tau * 0.7 + r.p1));
            c[i] = (yc, th, col);
        }
        cols.push(c);
    }
    for y in 0..h {
        let v = y as f32 / h as f32;
        let mut seed = (y as u32).wrapping_mul(0x9E3779B1);
        for x in 0..w {
            let u = x as f32 / w as f32;
            let mut c = lerp3(base_top, base_bot, v);
            // soft glow in the upper-left third
            let gx = (u - 0.28) / 0.55;
            let gy = (v - 0.30) / (0.55 / aspect.max(0.1) * 0.62);
            let g = ex((gx * gx + gy * gy) * 1.6) * if dark { 0.55 } else { 0.35 };
            c = lerp3(c, glow, g);
            for (i, r) in kd.ribbons.iter().enumerate() {
                let (yc, th, rc) = cols[x][i];
                let d = (v - yc) / th;
                let d2 = d * d;
                // wide bloom
                let bloom = ex(d2 * 0.22) * 0.22 * r.opacity;
                c = [c[0] + rc[0] * bloom * 0.6, c[1] + rc[1] * bloom * 0.6, c[2] + rc[2] * bloom * 0.6];
                let a = ex(d2 * 1.6) * r.opacity;
                let dd = d + 0.38;
                let lo = if dark { 0.50 } else { 0.86 };
                let shade = lo + (1.05 - lo) * ex(dd * dd * 5.0) + 0.25 * ex(d2 * 30.0);
                let rcol = [rc[0] * shade, rc[1] * shade, rc[2] * shade];
                c = lerp3(c, rcol, a);
            }
            if !dark {
                c = lerp3(c, [1.0, 1.0, 1.0], 0.05);
            }
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed = seed.wrapping_add(x as u32);
            let n = (seed >> 24) as f32 / 255.0 - 0.5;
            let to8 = |f: f32| ((f * 255.0 + n).clamp(0.0, 255.0)) as u32;
            out[y * w + x] = 0xff00_0000 | to8(c[0]) << 16 | to8(c[1]) << 8 | to8(c[2]);
        }
    }
    out
}
