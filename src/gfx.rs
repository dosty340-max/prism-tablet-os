//! Software rendering: premultiplied BGRA (`0xAARRGGBB`) canvas with clipping,
//! squircle coverage masks, gradients, sprites, blur, shadows and the Liquid
//! Glass material. Coordinates passed in are logical points (×2 = pixels).
use crate::global::Global;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use libm::{powf, sqrtf};

pub const SCALE: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    pub fn offset(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn lerp(&self, b: &Rect, t: f32) -> Rect {
        Rect::new(self.x + (b.x - self.x) * t, self.y + (b.y - self.y) * t, self.w + (b.w - self.w) * t, self.h + (b.h - self.h) * t)
    }
    pub fn scale_about_center(&self, s: f32) -> Rect {
        Rect::new(self.cx() - self.w * s / 2.0, self.cy() - self.h * s / 2.0, self.w * s, self.h * s)
    }
    pub fn px(&self) -> IRect {
        IRect { x0: rnd(self.x * SCALE), y0: rnd(self.y * SCALE), x1: rnd((self.x + self.w) * SCALE), y1: rnd((self.y + self.h) * SCALE) }
    }
}

fn rnd(v: f32) -> i32 {
    libm::floorf(v + 0.5) as i32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect { x0: 0, y0: 0, x1: 0, y1: 0 };
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn intersect(&self, o: &IRect) -> IRect {
        IRect { x0: self.x0.max(o.x0), y0: self.y0.max(o.y0), x1: self.x1.min(o.x1), y1: self.y1.min(o.y1) }
    }
    pub fn union(&self, o: &IRect) -> IRect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        IRect { x0: self.x0.min(o.x0), y0: self.y0.min(o.y0), x1: self.x1.max(o.x1), y1: self.y1.max(o.y1) }
    }
    pub fn grow(&self, d: i32) -> IRect {
        IRect { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }
    pub fn w(&self) -> i32 {
        self.x1 - self.x0
    }
    pub fn h(&self) -> i32 {
        self.y1 - self.y0
    }
    pub fn area(&self) -> i64 {
        if self.is_empty() { 0 } else { self.w() as i64 * self.h() as i64 }
    }
}

// ------------------------------------------------------------------ colour
pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> u32 {
    let a8 = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let m = |c: u8| (c as u32 * a8 + 127) / 255;
    a8 << 24 | m(r) << 16 | m(g) << 8 | m(b)
}
pub fn hex(c: u32) -> u32 {
    0xff00_0000 | c
}
pub fn hexa(c: u32, a: f32) -> u32 {
    rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}
/// Multiply a premultiplied colour by a/255.
#[inline(always)]
pub fn scale(c: u32, a: u32) -> u32 {
    if a >= 255 {
        return c;
    }
    let rb = (c & 0x00ff00ff) * a + 0x00800080;
    let rb = ((rb + ((rb >> 8) & 0x00ff00ff)) >> 8) & 0x00ff00ff;
    let ag = ((c >> 8) & 0x00ff00ff) * a + 0x00800080;
    let ag = (ag + ((ag >> 8) & 0x00ff00ff)) & 0xff00ff00;
    rb | ag
}
#[inline(always)]
pub fn over(d: u32, s: u32) -> u32 {
    let sa = s >> 24;
    if sa == 255 {
        return s;
    }
    if sa == 0 && s == 0 {
        return d;
    }
    s + scale(d, 255 - sa)
}
/// Linear blend of two premultiplied colours, t in 0..=255.
#[inline(always)]
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    scale(a, 255 - t) + scale(b, t)
}
pub fn lerp_color(a: u32, b: u32, t: f32) -> u32 {
    mix(a, b, (t.clamp(0.0, 1.0) * 255.0) as u32)
}
pub fn with_alpha(c: u32, a: f32) -> u32 {
    scale(c, (a.clamp(0.0, 1.0) * 255.0) as u32)
}
/// Opaque colour → (r, g, b) f32 0..1.
pub fn unpack(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

/// Saturation ×k around Rec.709 luma, opaque input.
#[inline(always)]
pub fn saturate(c: u32, k256: i32) -> u32 {
    let r = ((c >> 16) & 255) as i32;
    let g = ((c >> 8) & 255) as i32;
    let b = (c & 255) as i32;
    let l = (r * 54 + g * 183 + b * 19) >> 8;
    let f = |v: i32| (l + (((v - l) * k256) >> 8)).clamp(0, 255) as u32;
    0xff00_0000 | f(r) << 16 | f(g) << 8 | f(b)
}

// ------------------------------------------------------------------ image
#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}
impl Image {
    pub fn new(w: usize, h: usize) -> Image {
        Image { w, h, px: vec![0; w * h] }
    }
    pub fn from_raw(w: usize, h: usize, bytes: &[u8]) -> Image {
        let px = bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        Image { w, h, px }
    }
}

// ------------------------------------------------------------------ squircle masks
/// Superellipse corner |u|^4 + |v|^4 <= 1 spanning `s` pixels (s = 1.7 × radius).
fn corner_table(s: usize) -> Vec<u8> {
    let mut t = vec![0u8; s * s];
    let ss = if s < 40 { 8 } else { 4 };
    let sf = s as f32;
    for i in 0..s {
        for j in 0..s {
            let mut n = 0;
            for a in 0..ss {
                let dy = (sf - (i as f32 + (a as f32 + 0.5) / ss as f32)) / sf;
                let dy4 = dy * dy * dy * dy;
                for b in 0..ss {
                    let dx = (sf - (j as f32 + (b as f32 + 0.5) / ss as f32)) / sf;
                    if dx * dx * dx * dx + dy4 <= 1.0 {
                        n += 1;
                    }
                }
            }
            t[i * s + j] = ((n * 255 + ss * ss / 2) / (ss * ss)) as u8;
        }
    }
    t
}

static CORNERS: Global<BTreeMap<usize, Vec<u8>>> = Global::new(BTreeMap::new());

pub fn corner_px(radius_pt: f32, r: &IRect) -> usize {
    let s = (radius_pt * 1.7 * SCALE + 0.5) as i32;
    s.min(r.w() / 2).min(r.h() / 2).max(0) as usize
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub r: IRect,
    pub s: usize,
}
impl Shape {
    pub fn new(r: Rect, radius: f32) -> Shape {
        let ir = r.px();
        Shape { r: ir, s: corner_px(radius, &ir) }
    }
    pub fn inset(&self, d: i32) -> Shape {
        Shape { r: self.r.grow(-d), s: self.s.saturating_sub(d as usize) }
    }
    /// Fill `row` with coverage for scanline y over [x0, x1); returns false if empty.
    pub fn row(&self, y: i32, x0: i32, x1: i32, row: &mut [u8]) -> bool {
        let r = &self.r;
        if y < r.y0 || y >= r.y1 || r.is_empty() {
            row.fill(0);
            return false;
        }
        let s = self.s as i32;
        let n = (x1 - x0) as usize;
        let row = &mut row[..n];
        // spans in row coordinates: [0, a) outside, [a, b) inside, [b, n) outside
        let a = (r.x0 - x0).clamp(0, n as i32) as usize;
        let b = (r.x1 - x0).clamp(0, n as i32) as usize;
        row[..a].fill(0);
        row[b..].fill(0);
        row[a..b].fill(255);
        let ci = if y < r.y0 + s { y - r.y0 } else if y >= r.y1 - s { r.y1 - 1 - y } else { return true };
        let t = &*CORNERS.get().entry(self.s).or_insert_with(|| corner_table(self.s));
        let tr = &t[(ci * s) as usize..((ci + 1) * s) as usize];
        // left corner: x in [r.x0, r.x0 + s), right corner mirrored
        for x in r.x0.max(x0)..(r.x0 + s).min(x1) {
            row[(x - x0) as usize] = tr[(x - r.x0) as usize];
        }
        for x in (r.x1 - s).max(x0)..r.x1.min(x1) {
            row[(x - x0) as usize] = tr[(r.x1 - 1 - x) as usize];
        }
        true
    }
}

// ------------------------------------------------------------------ canvas
pub struct Canvas {
    pub buf: *mut u32,
    pub w: usize,
    pub h: usize,
    pub clip: IRect,
    row: Vec<u8>,
    row2: Vec<u8>,
    /// Live-glass rects drawn this frame (compositor expands damage with them).
    pub live: Vec<IRect>,
}

pub enum Paint {
    Solid(u32),
    /// Linear gradient from (x0,y0) to (x1,y1) in logical points.
    Linear(u32, u32, f32, f32, f32, f32),
}

impl Canvas {
    pub fn new(buf: *mut u32, w: usize, h: usize) -> Canvas {
        Canvas { buf, w, h, clip: IRect { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }, row: vec![0; w], row2: vec![0; w], live: Vec::new() }
    }
    pub fn full(&self) -> IRect {
        IRect { x0: 0, y0: 0, x1: self.w as i32, y1: self.h as i32 }
    }
    pub fn set_clip(&mut self, c: IRect) -> IRect {
        let old = self.clip;
        self.clip = c.intersect(&self.full());
        old
    }
    #[inline(always)]
    pub fn line(&mut self, y: i32) -> &mut [u32] {
        unsafe { core::slice::from_raw_parts_mut(self.buf.add(y as usize * self.w), self.w) }
    }
    pub fn pixels(&self) -> &[u32] {
        unsafe { core::slice::from_raw_parts(self.buf, self.w * self.h) }
    }

    pub fn fill_irect(&mut self, r: IRect, c: u32) {
        let r = r.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        for y in r.y0..r.y1 {
            let l = &mut self.line(y)[r.x0 as usize..r.x1 as usize];
            if c >> 24 == 255 {
                l.fill(c);
            } else {
                for p in l {
                    *p = over(*p, c);
                }
            }
        }
    }
    pub fn fill_rect(&mut self, r: Rect, c: u32) {
        self.fill_irect(r.px(), c);
    }
    /// Copy pixels from an identically-sized full-screen buffer within the clip.
    /// Copy the whole canvas out (used to cache a static base layer).
    pub fn snapshot(&self, dst: &mut alloc::vec::Vec<u32>) {
        dst.clear();
        dst.extend_from_slice(unsafe { core::slice::from_raw_parts(self.buf, self.w * self.h) });
    }

    /// copy_from with every pixel darkened by `keep`/255 (one pass instead of copy + dim).
    pub fn copy_from_dimmed(&mut self, src: &[u32], r: IRect, keep: u32) {
        let r = r.intersect(&self.clip);
        for y in r.y0..r.y1 {
            let o = y as usize * self.w;
            let (a, b) = (o + r.x0 as usize, o + r.x1 as usize);
            for (d, &s) in self.line(y)[r.x0 as usize..r.x1 as usize].iter_mut().zip(&src[a..b]) {
                *d = scale(s, keep) | 0xff00_0000;
            }
        }
    }

    pub fn copy_from(&mut self, src: &[u32], r: IRect) {
        let r = r.intersect(&self.clip);
        for y in r.y0..r.y1 {
            let o = y as usize * self.w;
            let (a, b) = (o + r.x0 as usize, o + r.x1 as usize);
            self.line(y)[r.x0 as usize..r.x1 as usize].copy_from_slice(&src[a..b]);
        }
    }

    /// Fill a squircle (radius in pt) with a paint.
    pub fn fill_shape(&mut self, rect: Rect, radius: f32, paint: &Paint) {
        let sh = Shape::new(rect, radius);
        self.fill_shape_px(&sh, paint, 255);
    }
    pub fn fill_shape_px(&mut self, sh: &Shape, paint: &Paint, alpha: u32) {
        let r = sh.r.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let mut row = core::mem::take(&mut self.row);
        let n = r.w() as usize;
        let grad = match *paint {
            Paint::Linear(c0, c1, x0, y0, x1, y1) => {
                let (x0, y0, dx, dy) = (x0 * SCALE, y0 * SCALE, (x1 - x0) * SCALE, (y1 - y0) * SCALE);
                let l2 = (dx * dx + dy * dy).max(1e-3);
                Some((c0, c1, x0, y0, dx / l2, dy / l2))
            }
            _ => None,
        };
        for y in r.y0..r.y1 {
            sh.row(y, r.x0, r.x1, &mut row[..n]);
            let line = &mut self.line(y)[r.x0 as usize..r.x1 as usize];
            match (paint, grad) {
                (Paint::Solid(c), _) => {
                    let c = scale(*c, alpha);
                    for (p, &cv) in line.iter_mut().zip(row[..n].iter()) {
                        if cv != 0 {
                            *p = over(*p, scale(c, cv as u32));
                        }
                    }
                }
                (_, Some((c0, c1, gx, gy, ux, uy))) => {
                    let fy = (y as f32 + 0.5 - gy) * uy;
                    for (k, (p, &cv)) in line.iter_mut().zip(row[..n].iter()).enumerate() {
                        if cv != 0 {
                            let t = ((r.x0 + k as i32) as f32 + 0.5 - gx) * ux + fy;
                            let c = mix(c0, c1, (t.clamp(0.0, 1.0) * 255.0) as u32);
                            *p = over(*p, scale(c, cv as u32 * alpha / 255));
                        }
                    }
                }
                _ => {}
            }
        }
        self.row = row;
    }

    /// 1-px ring along the inside edge of a shape.
    pub fn stroke_shape(&mut self, rect: Rect, radius: f32, c: u32, width_px: i32) {
        let sh = Shape::new(rect, radius);
        let inner = sh.inset(width_px);
        self.ring(&sh, &inner, |_| c);
    }

    fn ring(&mut self, outer: &Shape, inner: &Shape, color_at_y: impl Fn(i32) -> u32) {
        let r = outer.r.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let n = r.w() as usize;
        let mut a = core::mem::take(&mut self.row);
        let mut b = core::mem::take(&mut self.row2);
        for y in r.y0..r.y1 {
            outer.row(y, r.x0, r.x1, &mut a[..n]);
            inner.row(y, r.x0, r.x1, &mut b[..n]);
            let c = color_at_y(y);
            if c == 0 {
                continue;
            }
            let line = &mut self.line(y)[r.x0 as usize..r.x1 as usize];
            for k in 0..n {
                let cv = a[k].saturating_sub(b[k]);
                if cv != 0 {
                    line[k] = over(line[k], scale(c, cv as u32));
                }
            }
        }
        self.row = a;
        self.row2 = b;
    }

    /// Anti-aliased filled circle (centre/radius in pt).
    pub fn fill_circle(&mut self, cx: f32, cy: f32, rad: f32, c: u32) {
        let (cx, cy, rr) = (cx * SCALE, cy * SCALE, rad * SCALE);
        let b = IRect { x0: (cx - rr - 1.0) as i32, y0: (cy - rr - 1.0) as i32, x1: (cx + rr + 2.0) as i32, y1: (cy + rr + 2.0) as i32 };
        let b = b.intersect(&self.clip);
        for y in b.y0..b.y1 {
            let dy = y as f32 + 0.5 - cy;
            let line = self.line(y);
            for x in b.x0..b.x1 {
                let dx = x as f32 + 0.5 - cx;
                let d = rr - sqrtf(dx * dx + dy * dy) + 0.5;
                if d > 0.0 {
                    let cv = (d.min(1.0) * 255.0) as u32;
                    line[x as usize] = over(line[x as usize], scale(c, cv));
                }
            }
        }
    }

    /// Blit a premultiplied sprite at pixel position with global alpha.
    pub fn blit(&mut self, img: &Image, x: i32, y: i32, alpha: u32) {
        let r = IRect { x0: x, y0: y, x1: x + img.w as i32, y1: y + img.h as i32 }.intersect(&self.clip);
        if r.is_empty() || alpha == 0 {
            return;
        }
        for yy in r.y0..r.y1 {
            let src = &img.px[(yy - y) as usize * img.w..][(r.x0 - x) as usize..(r.x1 - x) as usize];
            let dst = &mut self.line(yy)[r.x0 as usize..r.x1 as usize];
            if alpha >= 255 {
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d = over(*d, s);
                }
            } else {
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d = over(*d, scale(s, alpha));
                }
            }
        }
    }

    /// Bilinear scaled blit of a sprite into a pixel rect, optionally masked
    /// by a squircle (radius in px-corner-size `mask_s`).
    pub fn blit_scaled(&mut self, img: &Image, dst: IRect, alpha: u32, mask: Option<Shape>) {
        let r = dst.intersect(&self.clip);
        if r.is_empty() || alpha == 0 || img.w < 2 || img.h < 2 {
            return;
        }
        let sx = ((img.w as i64) << 16) / dst.w().max(1) as i64;
        let sy = ((img.h as i64) << 16) / dst.h().max(1) as i64;
        let n = r.w() as usize;
        let mut row = core::mem::take(&mut self.row);
        let xs: alloc::vec::Vec<(u32, u32)> = (0..n)
            .map(|k| {
                let fx = ((r.x0 + k as i32 - dst.x0) as i64 * sx + sx / 2 - 32768).max(0);
                (((fx >> 16) as usize).min(img.w - 2) as u32, ((fx >> 8) & 255) as u32)
            })
            .collect();
        let (mut h0, mut h1) = (vec![0u32; n], vec![0u32; n]);
        let mut h_y = usize::MAX - 1;
        fn hrow(src: &[u32], xs: &[(u32, u32)], out: &mut [u32]) {
            for (o, &(x0, wx)) in out.iter_mut().zip(xs) {
                *o = mix(src[x0 as usize], src[x0 as usize + 1], wx);
            }
        }
        for y in r.y0..r.y1 {
            // coverage: only rows inside a corner band need the mask table
            let full_row = match &mask {
                Some(m) => {
                    let s = m.s as i32;
                    if y >= m.r.y0 + s && y < m.r.y1 - s && m.r.x0 <= r.x0 && m.r.x1 >= r.x1 {
                        true
                    } else {
                        m.row(y, r.x0, r.x1, &mut row[..n]);
                        false
                    }
                }
                None => true,
            };
            let fy = ((y - dst.y0) as i64 * sy + sy / 2 - 32768).max(0);
            let y0 = ((fy >> 16) as usize).min(img.h - 2);
            let wy = ((fy >> 8) & 255) as u32;
            // horizontally interpolated source rows y0 and y0+1, reused while
            // consecutive destination rows map to the same source rows
            if y0 != h_y {
                if y0 == h_y + 1 {
                    core::mem::swap(&mut h0, &mut h1);
                } else {
                    hrow(&img.px[y0 * img.w..(y0 + 1) * img.w], &xs, &mut h0);
                }
                hrow(&img.px[(y0 + 1) * img.w..(y0 + 2) * img.w], &xs, &mut h1);
                h_y = y0;
            }
            let line = &mut self.line(y)[r.x0 as usize..r.x1 as usize];
            for k in 0..n {
                let cv = if full_row { 255 } else { row[k] as u32 };
                if cv == 0 {
                    continue;
                }
                let c = mix(h0[k], h1[k], wy);
                line[k] = over(line[k], scale(c, cv * alpha / 255));
            }
        }
        self.row = row;
    }

    /// Draw vector content with tiny-skia into a temporary pixmap covering
    /// `bounds` ∩ clip, then composite. The closure gets a transform that maps
    /// logical points to the pixmap.
    pub fn vector(&mut self, bounds: Rect, f: impl FnOnce(&mut tiny_skia::PixmapMut, tiny_skia::Transform)) {
        let r = bounds.px().grow(2).intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let Some(mut pm) = tiny_skia::Pixmap::new(r.w() as u32, r.h() as u32) else { return };
        let ts = tiny_skia::Transform::from_row(SCALE, 0.0, 0.0, SCALE, -r.x0 as f32, -r.y0 as f32);
        f(&mut pm.as_mut(), ts);
        let data = pm.data();
        let w = r.w() as usize;
        for y in r.y0..r.y1 {
            let src = &data[(y - r.y0) as usize * w * 4..][..w * 4];
            let dst = &mut self.line(y)[r.x0 as usize..r.x1 as usize];
            for (d, s) in dst.iter_mut().zip(src.chunks_exact(4)) {
                if s[3] != 0 {
                    *d = over(*d, (s[3] as u32) << 24 | (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32);
                }
            }
        }
    }
}

/// Render vector content into a sprite (pixel size w×h, transform maps pt→px
/// with the given extra scale).
pub fn sprite(w: usize, h: usize, f: impl FnOnce(&mut tiny_skia::PixmapMut)) -> Image {
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    f(&mut pm.as_mut());
    let px = pm.data().chunks_exact(4).map(|s| (s[3] as u32) << 24 | (s[0] as u32) << 16 | (s[1] as u32) << 8 | s[2] as u32).collect();
    Image { w, h, px }
}

/// tiny-skia path of a squircle matching `Shape` (superellipse n=4, span 1.7r).
pub fn squircle_path(r: Rect, radius: f32) -> tiny_skia::Path {
    let s = (radius * 1.7).min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let mut pb = tiny_skia::PathBuilder::new();
    let corners = [(r.right() - s, r.y + s, 1.0, -1.0, 0.0), (r.x + s, r.y + s, -1.0, -1.0, 1.0), (r.x + s, r.bottom() - s, -1.0, 1.0, 2.0), (r.right() - s, r.bottom() - s, 1.0, 1.0, 3.0)];
    let n = 24;
    let mut first = true;
    for (cx, cy, sx, sy, q) in corners {
        for i in 0..=n {
            // walk each quadrant counter-clockwise in screen space
            let t = (i as f32 / n as f32) * core::f32::consts::FRAC_PI_2;
            let (a, b) = if (q as i32) % 2 == 0 { (libm::cosf(t), libm::sinf(t)) } else { (libm::sinf(t), libm::cosf(t)) };
            let px = cx + sx * s * powf(a.abs(), 0.5);
            let py = cy + sy * s * powf(b.abs(), 0.5);
            if first {
                pb.move_to(px, py);
                first = false;
            } else {
                pb.line_to(px, py);
            }
        }
    }
    pb.close();
    pb.finish().unwrap_or_else(|| tiny_skia::PathBuilder::from_rect(tiny_skia::Rect::from_xywh(r.x, r.y, r.w.max(1.0), r.h.max(1.0)).unwrap()))
}

// ------------------------------------------------------------------ blur
/// 3-pass separable box blur on an opaque image, radius in pixels.
pub fn box_blur(img: &mut Image, radius: usize, passes: usize) {
    let (w, h) = (img.w, img.h);
    let mut tmp = vec![0u32; w.max(h)];
    for _ in 0..passes {
        for y in 0..h {
            blur_line(&mut img.px[y * w..(y + 1) * w], 1, w, radius, &mut tmp);
        }
        let mut col = vec![0u32; h];
        for x in 0..w {
            for y in 0..h {
                col[y] = img.px[y * w + x];
            }
            blur_line(&mut col, 1, h, radius, &mut tmp);
            for y in 0..h {
                img.px[y * w + x] = col[y];
            }
        }
    }
}

fn blur_line(line: &mut [u32], _stride: usize, n: usize, r: usize, tmp: &mut [u32]) {
    let get = |i: isize| line[i.clamp(0, n as isize - 1) as usize];
    let (mut sa, mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32, 0u32);
    let r = r as isize;
    for i in -r..=r {
        let c = get(i);
        sa += c >> 24;
        sr += (c >> 16) & 255;
        sg += (c >> 8) & 255;
        sb += c & 255;
    }
    let d = (2 * r + 1) as u32;
    for i in 0..n as isize {
        tmp[i as usize] = (sa / d) << 24 | (sr / d) << 16 | (sg / d) << 8 | (sb / d);
        let a = get(i + r + 1);
        let b = get(i - r);
        sa = sa + (a >> 24) - (b >> 24);
        sr = sr + ((a >> 16) & 255) - ((b >> 16) & 255);
        sg = sg + ((a >> 8) & 255) - ((b >> 8) & 255);
        sb = sb + (a & 255) - (b & 255);
    }
    line[..n].copy_from_slice(&tmp[..n]);
}

/// Average 4×4 blocks of a region of a buffer into a small image.
pub fn downsample4(src: &[u32], sw: usize, r: IRect) -> Image {
    let w = (r.w() as usize).div_ceil(4).max(1);
    let h = (r.h() as usize).div_ceil(4).max(1);
    let mut out = Image::new(w, h);
    for oy in 0..h {
        for ox in 0..w {
            let (mut a, mut rr, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32, 0u32);
            for dy in 0..4 {
                let y = r.y0 as usize + oy * 4 + dy;
                if y >= r.y1 as usize {
                    break;
                }
                let line = &src[y * sw..];
                for dx in 0..4 {
                    let x = r.x0 as usize + ox * 4 + dx;
                    if x >= r.x1 as usize {
                        break;
                    }
                    let c = line[x];
                    a += c >> 24;
                    rr += (c >> 16) & 255;
                    g += (c >> 8) & 255;
                    b += c & 255;
                    n += 1;
                }
            }
            let n = n.max(1);
            out.px[oy * w + ox] = (a / n) << 24 | (rr / n) << 16 | (g / n) << 8 | (b / n);
        }
    }
    out
}

/// Blur + saturate a region to the glass backdrop recipe (¼ resolution).
pub fn glass_backdrop(src: &[u32], sw: usize, r: IRect) -> Image {
    let mut small = downsample4(src, sw, r);
    box_blur(&mut small, 7, 3);
    for p in small.px.iter_mut() {
        *p = saturate(*p, 358); // ×1.4
    }
    small
}

/// Bilinear upsample of a ¼-res image back to full resolution.
pub fn upsample4(small: &Image, w: usize, h: usize) -> Vec<u32> {
    let mut out = vec![0u32; w * h];
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / 4.0 - 0.5).max(0.0);
        let y0 = (fy as usize).min(small.h - 1);
        let y1 = (y0 + 1).min(small.h - 1);
        let wy = ((fy - y0 as f32) * 255.0) as u32;
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / 4.0 - 0.5).max(0.0);
            let x0 = (fx as usize).min(small.w - 1);
            let x1 = (x0 + 1).min(small.w - 1);
            let wx = ((fx - x0 as f32) * 255.0) as u32;
            let t = mix(small.px[y0 * small.w + x0], small.px[y0 * small.w + x1], wx);
            let b = mix(small.px[y1 * small.w + x0], small.px[y1 * small.w + x1], wx);
            out[y * w + x] = mix(t, b, wy);
        }
    }
    out
}

// ------------------------------------------------------------------ shadow
struct ShadowSprite {
    img: Image,
    edge: usize, // size of each corner slice
}
static SHADOWS: Global<BTreeMap<(usize, usize), ShadowSprite>> = Global::new(BTreeMap::new());

fn shadow_sprite(s: usize, sigma: usize) -> ShadowSprite {
    let pad = sigma * 3;
    let edge = s + pad;
    let n = edge * 2 + 1;
    let mut img = Image::new(n, n);
    let sh = Shape { r: IRect { x0: pad as i32, y0: pad as i32, x1: (n - pad) as i32, y1: (n - pad) as i32 }, s };
    let mut row = vec![0u8; n];
    for y in 0..n {
        sh.row(y as i32, 0, n as i32, &mut row);
        for x in 0..n {
            img.px[y * n + x] = (row[x] as u32) << 24;
        }
    }
    // 3 box passes ≈ Gaussian σ: w = sqrt(4σ²+1)
    let r = ((sqrtf((4 * sigma * sigma + 1) as f32) as usize) / 2).max(1);
    box_blur(&mut img, r, 3);
    ShadowSprite { img, edge }
}

impl Canvas {
    /// Soft drop shadow for a squircle (offset/blur in pt, alpha 0..1).
    pub fn shadow(&mut self, rect: Rect, radius: f32, dy: f32, blur: f32, alpha: f32) {
        let sh = Shape::new(rect.offset(0.0, dy), radius);
        let sigma = (blur * SCALE / 2.0) as usize;
        let key = (sh.s, sigma);
        let sprites = SHADOWS.get();
        let sp = sprites.entry(key).or_insert_with(|| shadow_sprite(key.0, key.1));
        let pad = (sigma * 3) as i32;
        let full = sh.r.grow(pad);
        let r = full.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let a = (alpha * 255.0) as u32;
        let e = sp.edge as i32;
        let n = sp.img.w as i32;
        // interior that the (opaque) glass will cover anyway
        let inner = sh.r.grow(-(sh.s as i32)).intersect(&rect.px());
        for y in r.y0..r.y1 {
            let ly = y - full.y0;
            let sy = if ly < e { ly } else if ly >= full.h() - e { n - (full.h() - ly) } else { e };
            let src = &sp.img.px[sy as usize * n as usize..][..n as usize];
            let line = unsafe { core::slice::from_raw_parts_mut(self.buf.add(y as usize * self.w), self.w) };
            for x in r.x0..r.x1 {
                if y >= inner.y0 && y < inner.y1 && x >= inner.x0 && x < inner.x1 {
                    continue;
                }
                let lx = x - full.x0;
                let sx = if lx < e { lx } else if lx >= full.w() - e { n - (full.w() - lx) } else { e };
                let sa = src[sx as usize] >> 24;
                if sa != 0 {
                    line[x as usize] = over(line[x as usize], (sa * a / 255) << 24);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ glass
#[derive(Clone, Copy, PartialEq)]
pub enum GlassKind {
    Regular,
    Thick,
    Clear,
}

pub enum Backdrop<'a> {
    /// Full-resolution pre-blurred buffer (wallpaper).
    Full(&'a [u32]),
    /// ¼-res blurred image whose (0,0) maps to pixel `origin`.
    Small(&'a Image, i32, i32),
}

impl Canvas {
    /// The Liquid Glass material (DESIGN.md order: blur, saturate, tint,
    /// inner highlight, hairline, shadow, sheen). Shadow is drawn first since
    /// it lies underneath.
    pub fn glass(&mut self, rect: Rect, radius: f32, kind: GlassKind, dark: bool, bd: &Backdrop, shadow: bool) {
        if shadow {
            self.shadow(rect, radius, 12.0, 40.0, if dark { 0.32 } else { 0.25 });
        }
        let sh = Shape::new(rect, radius);
        let r = sh.r.intersect(&self.clip);
        if r.is_empty() {
            return;
        }
        let k = match kind {
            GlassKind::Regular => 1.0,
            GlassKind::Thick => 1.6,
            GlassKind::Clear => 0.5,
        };
        // tint as (colour, alpha 0..255)
        let (tc, ta) = if dark { (0u32, (0.28 * k * 255.0) as u32) } else { (0x00ff_ffffu32, (0.16 * k * 255.0) as u32) };
        let tint = scale(0xff00_0000 | tc, ta);
        let keep = 255 - ta;
        let n = r.w() as usize;
        let mut row = core::mem::take(&mut self.row);
        // sheen: radial from top-left
        let sx0 = sh.r.x0 as f32;
        let sy0 = sh.r.y0 as f32;
        let srad = 0.6 * (sh.r.w().min(sh.r.h()) as f32);
        let inv_srad2 = 1.0 / (srad * srad);
        // edge lensing: within BAND px of an edge the backdrop is sampled from
        // further inside (content bends/magnifies toward the rim), plus a
        // directional rim light (key light top-left, weaker bounce bottom-right).
        const BAND: i32 = 30;
        let lens = |d: i32| -> i32 { if d >= BAND { 0 } else { let t = (BAND - d) as i32; t * t * 16 / (BAND * BAND) } };
        let rim = |d: i32| -> u32 { if d >= 18 { 0 } else { let t = (18 - d) as u32; t * t } }; // 0..324
        let (sx_min, sx_max, sy_min, sy_max) = (sh.r.x0.max(0), (sh.r.x1 - 1).min(self.w as i32 - 1), sh.r.y0.max(0), (sh.r.y1 - 1).min(self.h as i32 - 1));
        for y in r.y0..r.y1 {
            sh.row(y, r.x0, r.x1, &mut row[..n]);
            let line = unsafe { core::slice::from_raw_parts_mut(self.buf.add(y as usize * self.w), self.w) };
            let dy = y as f32 - sy0;
            let dy2 = dy * dy;
            let (dt, db) = (y - sh.r.y0, sh.r.y1 - 1 - y);
            let sy = (y + lens(dt) - lens(db)).clamp(sy_min, sy_max);
            let rim_y = rim(dt) * 36 + rim(db) * 14; // /324*255 scaled later
            // Interior fast path (static backdrop only): away from every edge
            // (no lensing, no rim) and outside the sheen disc a pixel is just
            // tinted backdrop.
            let (fk0, fk1) = match bd {
                Backdrop::Full(_) if dt >= BAND && db >= BAND => {
                    let mut lo = sh.r.x0 + BAND;
                    let q = 1.0 - dy2 * inv_srad2;
                    if q > 0.0 {
                        lo = lo.max(sx0 as i32 + (sqrtf(q) * srad) as i32 + 1);
                    }
                    let hi = sh.r.x1 - BAND;
                    ((lo - r.x0).clamp(0, n as i32) as usize, (hi - r.x0).clamp(0, n as i32) as usize)
                }
                _ => (0, 0),
            };
            let src_row = match bd {
                Backdrop::Full(src) => &src[y as usize * self.w..(y as usize + 1) * self.w],
                _ => &[][..],
            };
            for k in 0..n {
                let cv = row[k] as u32;
                if cv == 0 {
                    continue;
                }
                if k >= fk0 && k < fk1 && cv == 255 {
                    let x = (r.x0 + k as i32) as usize;
                    line[x] = scale(src_row[x], keep) + tint;
                    continue;
                }
                let x = r.x0 + k as i32;
                let (dl, dr) = (x - sh.r.x0, sh.r.x1 - 1 - x);
                let sx = (x + lens(dl) - lens(dr)).clamp(sx_min, sx_max);
                let b = match bd {
                    Backdrop::Full(src) => src[sy as usize * self.w + sx as usize],
                    Backdrop::Small(img, ox, oy) => {
                        let fx = (((sx - ox) as f32 + 0.5) / 4.0 - 0.5).clamp(0.0, (img.w - 1) as f32);
                        let fy = (((sy - oy) as f32 + 0.5) / 4.0 - 0.5).clamp(0.0, (img.h - 1) as f32);
                        let (x0, y0) = (fx as usize, fy as usize);
                        let (x1, y1) = ((x0 + 1).min(img.w - 1), (y0 + 1).min(img.h - 1));
                        let (wx, wy) = (((fx - x0 as f32) * 255.0) as u32, ((fy - y0 as f32) * 255.0) as u32);
                        let p = &img.px;
                        mix(mix(p[y0 * img.w + x0], p[y0 * img.w + x1], wx), mix(p[y1 * img.w + x0], p[y1 * img.w + x1], wx), wy) | 0xff00_0000
                    }
                };
                let mut g = scale(b, keep) + tint;
                let dx = x as f32 - sx0;
                let d = (dx * dx + dy2) * inv_srad2;
                let mut light = rim_y + rim(dl) * 26 + rim(dr) * 10;
                if d < 1.0 {
                    light += ((1.0 - d) * (1.0 - d) * 0.10 * 255.0 * 324.0) as u32;
                }
                if light > 0 {
                    let a = (light / 324).min(130);
                    g = over(g, scale(0xffff_ffff, a));
                }
                line[x as usize] = if cv == 255 { g } else { mix(line[x as usize], g, cv) };
            }
        }
        self.row = row;
        // inner highlight (2nd ring, top only, fading down the corner)
        let i1 = sh.inset(1);
        let i2 = sh.inset(2);
        let top = sh.r.y0;
        let fade = (sh.s as i32).max(8) as f32;
        self.ring(&i1, &i2, |y| {
            let t = 1.0 - (y - top) as f32 / fade;
            if t <= 0.0 { 0 } else { scale(0xffff_ffff, (0.45 * t * 255.0) as u32) }
        });
        // outer hairline (1 px = 0.5 pt)
        let hl = if dark { 0.16 } else { 0.38 };
        let hc = scale(0xffff_ffff, (hl * 255.0) as u32);
        self.ring(&sh, &i1, |_| hc);
    }
}

impl Canvas {
    /// Glass over moving content: blur what is already in the buffer under
    /// `rect` (¼-res box blur), then apply the material.
    pub fn glass_live(&mut self, rect: Rect, radius: f32, kind: GlassKind, dark: bool, shadow: bool) {
        let sh = Shape::new(rect, radius);
        let region = sh.r.grow(48).intersect(&self.full());
        if region.intersect(&self.clip).is_empty() {
            return;
        }
        let small = glass_backdrop(self.pixels(), self.w, region);
        self.glass(rect, radius, kind, dark, &Backdrop::Small(&small, region.x0, region.y0), shadow);
        self.live.push(sh.r.grow(if shadow { 140 } else { 4 }));
    }
}
