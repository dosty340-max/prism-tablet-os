//! Inter text rendering through fontdue, with a glyph cache (plain and
//! blurred-for-shadow variants) and kerning.
use crate::gfx::{over, scale, Canvas, Rect, SCALE};
use crate::global::Global;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use fontdue::{Font, FontSettings};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum F {
    Thin = 0,
    Regular = 1,
    Medium = 2,
    Semibold = 3,
    Bold = 4,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub font: F,
    pub size: f32,  // pt
    pub track: f32, // em
}
pub const fn st(font: F, size: f32, track: f32) -> Style {
    Style { font, size, track }
}

struct Glyph {
    w: usize,
    h: usize,
    xmin: i32,
    ymin: i32,
    adv: f32,
    cov: Vec<u8>,
    blur: Option<Vec<u8>>, // padded by BLUR_PAD on each side
}
const BLUR_PAD: usize = 6;

static FONTS: Global<Vec<Font>> = Global::new(Vec::new());
static CACHE: Global<BTreeMap<(u8, char, u32), Glyph>> = Global::new(BTreeMap::new());
static GAMMA: Global<[u8; 256]> = Global::new([0; 256]);

pub fn init() {
    let t0 = crate::arch::uptime_us();
    let data: [&[u8]; 5] = [
        include_bytes!("../assets/fonts/InterDisplay-Thin.ttf"),
        include_bytes!("../assets/fonts/Inter-Regular.ttf"),
        include_bytes!("../assets/fonts/Inter-Medium.ttf"),
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        include_bytes!("../assets/fonts/Inter-Bold.ttf"),
    ];
    let fonts = FONTS.get();
    for d in data {
        fonts.push(Font::from_bytes(d, FontSettings::default()).expect("font"));
    }
    let g = GAMMA.get();
    for i in 0..256 {
        g[i] = (libm::powf(i as f32 / 255.0, 0.85) * 255.0 + 0.5) as u8;
    }
    log!("text: Inter loaded (5 faces) in {} ms", (crate::arch::uptime_us() - t0) / 1000);
}

fn glyph(f: F, ch: char, px: f32) -> &'static mut Glyph {
    let key = (f as u8, ch, (px * 4.0) as u32);
    CACHE.get().entry(key).or_insert_with(|| {
        let font = &FONTS.get()[f as usize];
        let (m, cov) = font.rasterize(ch, px);
        let g = GAMMA.get();
        let cov = cov.iter().map(|&c| g[c as usize]).collect();
        Glyph { w: m.width, h: m.height, xmin: m.xmin, ymin: m.ymin, adv: m.advance_width, cov, blur: None }
    })
}

fn blurred(g: &mut Glyph) -> &[u8] {
    if g.blur.is_none() {
        let (w, h) = (g.w + 2 * BLUR_PAD, g.h + 2 * BLUR_PAD);
        let mut a = vec![0u32; w * h];
        for y in 0..g.h {
            for x in 0..g.w {
                a[(y + BLUR_PAD) * w + x + BLUR_PAD] = g.cov[y * g.w + x] as u32;
            }
        }
        for _ in 0..2 {
            let mut b = a.clone();
            for y in 0..h {
                for x in 0..w {
                    let mut s = 0;
                    for d in -2i32..=2 {
                        s += a[y * w + (x as i32 + d).clamp(0, w as i32 - 1) as usize];
                    }
                    b[y * w + x] = s / 5;
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let mut s = 0;
                    for d in -2i32..=2 {
                        s += b[(y as i32 + d).clamp(0, h as i32 - 1) as usize * w + x];
                    }
                    a[y * w + x] = s / 5;
                }
            }
        }
        g.blur = Some(a.iter().map(|&v| v.min(255) as u8).collect());
    }
    g.blur.as_ref().unwrap()
}

fn kern(f: F, a: char, b: char, px: f32) -> f32 {
    FONTS.get()[f as usize].horizontal_kern(a, b, px).unwrap_or(0.0)
}

/// Width in pt.
pub fn measure(s: &str, sty: Style) -> f32 {
    let px = sty.size * SCALE;
    let mut w = 0.0;
    let mut prev = None;
    let mut n = 0;
    for ch in s.chars() {
        if let Some(p) = prev {
            w += kern(sty.font, p, ch, px);
        }
        w += glyph(sty.font, ch, px).adv + sty.track * px;
        prev = Some(ch);
        n += 1;
    }
    if n > 0 {
        w -= sty.track * px;
    }
    w / SCALE
}

/// Draw text with its baseline at (x, y) pt. Returns the advance in pt.
pub fn draw(c: &mut Canvas, x: f32, y: f32, s: &str, sty: Style, color: u32) -> f32 {
    draw_ex(c, x, y, s, sty, color, None)
}

/// Text with a soft shadow (used on wallpaper).
pub fn draw_shadowed(c: &mut Canvas, x: f32, y: f32, s: &str, sty: Style, color: u32) -> f32 {
    draw_ex(c, x, y, s, sty, color, Some(0x4c00_0000))
}

pub fn draw_ex(c: &mut Canvas, x: f32, y: f32, s: &str, sty: Style, color: u32, shadow: Option<u32>) -> f32 {
    let px = sty.size * SCALE;
    let base = libm::floorf(y * SCALE + 0.5) as i32;
    let mut pen = x * SCALE;
    let x0 = pen;
    let w_est = measure(s, sty) * SCALE;
    // cheap reject against clip
    let top = base - (px * 1.1) as i32;
    let bot = base + (px * 0.4) as i32 + 8;
    if bot < c.clip.y0 || top > c.clip.y1 || (pen + w_est) as i32 + 8 < c.clip.x0 || pen as i32 - 8 > c.clip.x1 {
        return w_est / SCALE;
    }
    let mut prev = None;
    for ch in s.chars() {
        if let Some(p) = prev {
            pen += kern(sty.font, p, ch, px);
        }
        let g = glyph(sty.font, ch, px);
        let gx = libm::floorf(pen + 0.5) as i32 + g.xmin;
        let gy = base - g.h as i32 - g.ymin;
        if let Some(sc) = shadow {
            let (w, h) = (g.w + 2 * BLUR_PAD, g.h + 2 * BLUR_PAD);
            let b = blurred(g);
            blit_cov(c, b, w, h, gx - BLUR_PAD as i32, gy - BLUR_PAD as i32 + SCALE as i32, sc);
        }
        let g = glyph(sty.font, ch, px);
        blit_cov(c, &g.cov, g.w, g.h, gx, gy, color);
        pen += g.adv + sty.track * px;
        prev = Some(ch);
    }
    (pen - x0 - if prev.is_some() { sty.track * px } else { 0.0 }) / SCALE
}

fn blit_cov(c: &mut Canvas, cov: &[u8], w: usize, h: usize, x: i32, y: i32, color: u32) {
    let clip = c.clip;
    let y0 = y.max(clip.y0);
    let y1 = (y + h as i32).min(clip.y1);
    let x0 = x.max(clip.x0);
    let x1 = (x + w as i32).min(clip.x1);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for yy in y0..y1 {
        let src = &cov[(yy - y) as usize * w..];
        let line = c.line(yy);
        for xx in x0..x1 {
            let a = src[(xx - x) as usize] as u32;
            if a != 0 {
                line[xx as usize] = over(line[xx as usize], scale(color, a));
            }
        }
    }
}

pub enum Align {
    Left,
    Center,
    Right,
}

/// Draw text vertically centred in `r` (cap-height centring).
pub fn draw_in(c: &mut Canvas, r: Rect, s: &str, sty: Style, color: u32, align: Align) {
    let w = measure(s, sty);
    let x = match align {
        Align::Left => r.x,
        Align::Center => r.cx() - w / 2.0,
        Align::Right => r.right() - w,
    };
    draw(c, x, r.cy() + sty.size * 0.364, s, sty, color);
}

/// Greedy word wrap into lines no wider than `max_w` pt.
pub fn wrap(s: &str, sty: Style, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let cand = if line.is_empty() { String::from(word) } else { alloc::format!("{} {}", line, word) };
            if measure(&cand, sty) > max_w && !line.is_empty() {
                out.push(core::mem::take(&mut line));
                line = String::from(word);
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}
