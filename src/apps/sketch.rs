//! Sketch: draw with the pointer, 6 colours, 3 brush sizes, undo, clear.
use super::{App, AppId, Req};
use crate::gfx::{hexa, Canvas, GlassKind, Image, Rect};
use crate::input::Ev;
use crate::theme;
use crate::ui;
use alloc::vec::Vec;
use tiny_skia::{LineCap, LineJoin, PathBuilder, PixmapMut, Stroke as SkStroke, Transform};

const COLORS: [u32; 6] = [0x1c1c1e, 0xff3b30, 0xff9500, 0x34c759, 0x0a84ff, 0xaf52de];
const SIZES: [f32; 3] = [3.0, 7.0, 16.0];

struct Stroke {
    col: u32,
    w: f32,
    pts: Vec<(f32, f32)>,
}

pub struct Sketch {
    strokes: Vec<Stroke>,
    cur: Option<Stroke>,
    layer: Image,
    layer_r: Rect,
    color: usize,
    size: usize,
}

impl Sketch {
    pub fn new() -> Sketch {
        Sketch { strokes: Vec::new(), cur: None, layer: Image::new(1, 1), layer_r: Rect::default(), color: 0, size: 1 }
    }
    fn toolbar(r: Rect) -> Rect {
        let w = 560.0f32.min(r.w - 32.0);
        Rect::new(r.cx() - w / 2.0, r.bottom() - 88.0, w, 60.0)
    }
    fn swatch(tb: Rect, i: usize) -> Rect {
        let step = (tb.w - 40.0) / 9.0;
        Rect::new(tb.x + 20.0 + i as f32 * step + (step - 34.0) / 2.0, tb.cy() - 17.0, 34.0, 34.0)
    }
    fn ensure_layer(&mut self, r: Rect) {
        if self.layer_r != r {
            self.layer_r = r;
            self.layer = Image::new((r.w * 2.0) as usize, (r.h * 2.0) as usize);
            self.redraw_all();
        }
    }
    fn redraw_all(&mut self) {
        self.layer.px.fill(0);
        let strokes = core::mem::take(&mut self.strokes);
        for s in &strokes {
            self.paint(s, 0);
        }
        self.strokes = strokes;
    }
    /// Rasterise a stroke (from point index `from`) into the layer. The layer
    /// is BGRA, so the colour goes in with R and B swapped.
    fn paint(&mut self, s: &Stroke, from: usize) {
        let (w, h) = (self.layer.w as u32, self.layer.h as u32);
        let bytes = unsafe { core::slice::from_raw_parts_mut(self.layer.px.as_mut_ptr() as *mut u8, self.layer.px.len() * 4) };
        let Some(mut pm) = PixmapMut::from_bytes(bytes, w, h) else { return };
        let mut p = tiny_skia::Paint::default();
        p.anti_alias = true;
        p.set_color_rgba8(s.col as u8, (s.col >> 8) as u8, (s.col >> 16) as u8, 255);
        let pts = &s.pts[from.saturating_sub(1)..];
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        if pts.len() == 1 {
            pb.line_to(pts[0].0 + 0.01, pts[0].1);
        }
        for q in &pts[1..] {
            pb.line_to(q.0, q.1);
        }
        if let Some(path) = pb.finish() {
            let st = SkStroke { width: s.w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
            pm.stroke_path(&path, &p, &st, Transform::from_scale(2.0, 2.0), None);
        }
    }
}

impl App for Sketch {
    fn id(&self) -> AppId {
        AppId::Sketch
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        self.ensure_layer(r);
        c.fill_rect(r, if theme::t().dark { 0xfff4_f1ea } else { 0xfffd_fcf8 });
        // dot grid paper
        let mut y = r.y + 100.0;
        while y < r.bottom() {
            let mut x = r.x + 20.0;
            while x < r.right() {
                c.fill_rect(Rect::new(x, y, 1.0, 1.0), hexa(0x000000, 0.12));
                x += 24.0;
            }
            y += 24.0;
        }
        c.blit(&self.layer, (r.x * 2.0) as i32, (r.y * 2.0) as i32, 255);
        let tb = Self::toolbar(r);
        c.glass_live(tb, 30.0, GlassKind::Regular, theme::t().dark, true);
        for i in 0..6 {
            let s = Self::swatch(tb, i);
            c.fill_circle(s.cx(), s.cy(), 13.0, 0xff00_0000 | COLORS[i]);
            if i == self.color {
                c.stroke_shape(s.inset(-1.0), 18.0, if theme::t().dark { 0xffff_ffff } else { 0xff1c_1c1e }, 3);
            }
        }
        for i in 0..3 {
            let s = Self::swatch(tb, 6 + i);
            if i == self.size {
                c.fill_circle(s.cx(), s.cy(), 16.0, hexa(0xffffff, 0.45));
            }
            c.fill_circle(s.cx(), s.cy(), SIZES[i] / 2.0 + 1.5, if theme::t().dark { 0xffff_ffff } else { 0xff1c_1c1e });
        }
        ui::title_bar(c, r, "Sketch", None, &["Clear", "Undo"]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        match *e {
            Ev::Down(x, y) => {
                let bs = ui::right_buttons(r, &["Clear", "Undo"]);
                if bs[0].contains(x, y) {
                    self.strokes.clear();
                    self.redraw_all();
                    return true;
                }
                if bs[1].contains(x, y) {
                    self.strokes.pop();
                    self.redraw_all();
                    return true;
                }
                if y < r.y + ui::BAR_H {
                    return false;
                }
                let tb = Self::toolbar(r);
                if tb.contains(x, y) {
                    for i in 0..9 {
                        if Self::swatch(tb, i).inset(-6.0).contains(x, y) {
                            if i < 6 { self.color = i } else { self.size = i - 6 }
                        }
                    }
                    return true;
                }
                let s = Stroke { col: COLORS[self.color], w: SIZES[self.size], pts: alloc::vec![(x - r.x, y - r.y)] };
                self.paint(&s, 0);
                self.cur = Some(s);
                true
            }
            Ev::Move(x, y) => {
                let Some(mut s) = self.cur.take() else { return false };
                s.pts.push((x - r.x, y - r.y));
                let n = s.pts.len() - 1;
                self.paint(&s, n);
                self.cur = Some(s);
                true
            }
            Ev::Up(..) => {
                if let Some(s) = self.cur.take() {
                    self.strokes.push(s);
                }
                false
            }
            _ => false,
        }
    }
}
