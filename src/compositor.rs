//! Compositor: back buffer, damage tracking, wallpaper (+ pre-blurred copy),
//! presenting dirty rects to virtio-gpu with brightness, frame statistics.
use crate::gfx::{self, Canvas, IRect};
use crate::global::Global;
use crate::virtio::Gpu;
use crate::{arch, wallpaper};
use alloc::vec;
use alloc::vec::Vec;

pub const W: usize = 2560;
pub const H: usize = 1600;
pub const FULL: IRect = IRect { x0: 0, y0: 0, x1: W as i32, y1: H as i32 };

pub struct Wall {
    pub sharp: Vec<u32>,
    pub blur: Vec<u32>,
    pub kind: usize,
    pub dark: bool,
}
pub static WALL: Global<Wall> = Global::new(Wall { sharp: Vec::new(), blur: Vec::new(), kind: usize::MAX, dark: true });

pub fn set_wallpaper(kind: usize, dark: bool) {
    let w = WALL.get();
    if w.kind == kind && w.dark == dark && !w.sharp.is_empty() {
        return;
    }
    let t0 = arch::uptime_us();
    w.sharp = wallpaper::generate(kind, dark, W, H);
    let t1 = arch::uptime_us();
    let small = gfx::glass_backdrop(&w.sharp, W, FULL);
    w.blur = gfx::upsample4(&small, W, H);
    w.kind = kind;
    w.dark = dark;
    log!("wallpaper: '{}' {} generated {} ms, glass backdrop baked {} ms", wallpaper::NAMES[kind], if dark { "dark" } else { "light" }, (t1 - t0) / 1000, (arch::uptime_us() - t1) / 1000);
    damage(FULL);
}

static DAMAGE: Global<IRect> = Global::new(IRect::EMPTY);
pub fn damage(r: IRect) {
    let d = DAMAGE.get();
    *d = d.union(&r.intersect(&FULL));
}
pub fn damage_all() {
    damage(FULL);
}

pub struct Stats {
    pub fps: f32,
    pub frame_ms: f32,
    pub frames: u64,
    pub last_area: i64,
    pub draw_us: u64,
    pub present_us: u64,
}

pub struct Compositor {
    pub gpu: Gpu,
    pub back: Vec<u32>,
    pub canvas: Canvas,
    prev_live: Vec<IRect>,
    pub brightness: f32,
    pub stats: Stats,
    win_t: f64,
    win_frames: u32,
    win_ms: f32,
}

impl Compositor {
    pub fn new(gpu: Gpu) -> Compositor {
        let mut back = vec![0u32; W * H];
        let canvas = Canvas::new(back.as_mut_ptr(), W, H);
        Compositor { gpu, back, canvas, prev_live: Vec::new(), brightness: 1.0, stats: Stats { fps: 0.0, frame_ms: 0.0, frames: 0, last_area: 0, draw_us: 0, present_us: 0 }, win_t: arch::now_s(), win_frames: 0, win_ms: 0.0 }
    }

    pub fn pending(&self) -> bool {
        !DAMAGE.get().is_empty()
    }

    /// Render the damaged region with `draw`, then present it.
    pub fn frame(&mut self, draw: impl FnOnce(&mut Canvas)) {
        let mut d = core::mem::replace(DAMAGE.get(), IRect::EMPTY);
        if d.is_empty() {
            return;
        }
        // Live glass samples pixels around itself: if any of last frame's live
        // glass overlaps the damage, redraw all of it.
        for _ in 0..2 {
            for r in &self.prev_live {
                if !r.intersect(&d).is_empty() {
                    d = d.union(r);
                }
            }
        }
        d = d.intersect(&FULL);
        let t0 = arch::uptime_us();
        self.canvas.set_clip(d);
        self.canvas.live.clear();
        self.canvas.copy_from(&WALL.get().sharp, d);
        draw(&mut self.canvas);
        self.prev_live = core::mem::take(&mut self.canvas.live);
        let t1 = arch::uptime_us();
        self.present(d);
        self.stats.draw_us += t1 - t0;
        self.stats.present_us += arch::uptime_us() - t1;
        let ms = (arch::uptime_us() - t0) as f32 / 1000.0;
        self.stats.frames += 1;
        self.stats.last_area = d.area();
        self.win_frames += 1;
        self.win_ms += ms;
    }

    /// Update fps statistics; returns true twice a second.
    pub fn tick_stats(&mut self) -> bool {
        let now = arch::now_s();
        if now - self.win_t >= 0.5 {
            let dt = (now - self.win_t) as f32;
            self.stats.fps = self.win_frames as f32 / dt;
            self.stats.frame_ms = if self.win_frames > 0 { self.win_ms / self.win_frames as f32 } else { 0.0 };
            self.win_t = now;
            self.win_frames = 0;
            self.win_ms = 0.0;
            return true;
        }
        false
    }

    fn present(&mut self, d: IRect) {
        let b = (self.brightness.clamp(0.1, 1.0) * 255.0) as u32;
        for y in d.y0..d.y1 {
            let o = y as usize * W;
            let src = &self.back[o + d.x0 as usize..o + d.x1 as usize];
            let dst = unsafe { core::slice::from_raw_parts_mut(self.gpu.fb.add(o + d.x0 as usize), src.len()) };
            if b >= 255 {
                dst.copy_from_slice(src);
            } else {
                for (p, &s) in dst.iter_mut().zip(src) {
                    *p = gfx::scale(s, b) | 0xff00_0000;
                }
            }
        }
        self.gpu.flush(d.x0 as usize, d.y0 as usize, d.w() as usize, d.h() as usize);
    }
}
