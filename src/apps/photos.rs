//! Photos: grid of the bundled photos + full-screen viewer with zoom & pan.
use super::{body, App, AppId, Req, Taps};
use crate::anim::Spring;
use crate::data;
use crate::gfx::{hexa, Canvas, Rect, Shape};
use crate::home::capitalize;
use crate::input::Ev;
use crate::text::{self, Align};
use crate::theme::{self, label, label2};
use crate::ui;
use alloc::format;

pub struct Photos {
    view: Option<usize>,
    zoom: Spring,
    pan: (f32, f32),
    drag: Option<(f32, f32, f32, f32)>,
    swipe: f32,
    taps: Taps,
}

impl Photos {
    pub fn new() -> Photos {
        Photos { view: None, zoom: Spring::smooth(1.0), pan: (0.0, 0.0), drag: None, swipe: 0.0, taps: Taps::new() }
    }
    fn cell(r: Rect, i: usize) -> Rect {
        let b = body(r);
        let cols = if r.w > 900.0 { 4 } else if r.w > 500.0 { 3 } else { 2 };
        let gap = 4.0;
        let w = (b.w - 32.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let h = w * 0.75;
        Rect::new(b.x + 16.0 + (i % cols) as f32 * (w + gap), b.y + 64.0 + (i / cols) as f32 * (h + gap), w, h)
    }
    fn fit(r: Rect, iw: usize, ih: usize, z: f32, pan: (f32, f32)) -> Rect {
        let s = (r.w / iw as f32).min(r.h / ih as f32) * z;
        let (w, h) = (iw as f32 * s, ih as f32 * s);
        Rect::new(r.cx() - w / 2.0 + pan.0, r.cy() - h / 2.0 + pan.1, w, h)
    }
}

impl App for Photos {
    fn id(&self) -> AppId {
        AppId::Photos
    }
    fn tick(&mut self, dt: f32, _req: &mut Req) -> bool {
        self.zoom.step(dt)
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        let photos = &data::d().photos;
        if let Some(i) = self.view {
            c.fill_rect(r, 0xff00_0000);
            let p = &photos[i];
            let fr = Self::fit(r, p.img.w, p.img.h, self.zoom.v, (self.pan.0 + self.swipe, self.pan.1));
            c.blit_scaled(&p.img, fr.px(), 255, None);
            ui::title_bar(c, r, &capitalize(p.name), Some("Done"), &[if self.zoom.target > 1.5 { "1×" } else { "2.5×" }]);
            let info = format!("{} of {} · {}×{} · double-tap to zoom", i + 1, photos.len(), p.img.w, p.img.h);
            text::draw_in(c, Rect::new(r.x, r.bottom() - 40.0, r.w, 20.0), &info, theme::caption(), hexa(0xffffff, 0.7), Align::Center);
            return;
        }
        ui::app_bg(c, r);
        let b = body(r);
        text::draw(c, b.x + 16.0, b.y + 46.0, "Library", theme::large_title(), label());
        text::draw_in(c, Rect::new(b.x, b.y + 26.0, b.w - 16.0, 24.0), &format!("{} photos", photos.len()), theme::caption(), label2(), Align::Right);
        for (i, p) in photos.iter().enumerate() {
            let cell = Self::cell(r, i);
            // cover crop
            let s = (cell.w / p.img.w as f32).max(cell.h / p.img.h as f32);
            let dst = Rect::new(cell.cx() - p.img.w as f32 * s / 2.0, cell.cy() - p.img.h as f32 * s / 2.0, p.img.w as f32 * s, p.img.h as f32 * s);
            let old = c.set_clip(c.clip.intersect(&cell.px()));
            c.blit_scaled(&p.img, dst.px(), 255, Some(Shape::new(cell, 6.0)));
            c.set_clip(old);
        }
        ui::title_bar(c, r, "Photos", None, &[]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let n = data::d().photos.len();
        match (*e, self.view) {
            (Ev::Down(x, y), None) => {
                for i in 0..n {
                    if Self::cell(r, i).contains(x, y) {
                        self.view = Some(i);
                        self.zoom.snap(1.0);
                        self.pan = (0.0, 0.0);
                        return true;
                    }
                }
                false
            }
            (Ev::Down(x, y), Some(_)) => {
                if ui::left_button(r, "Done").contains(x, y) {
                    self.view = None;
                    return true;
                }
                let zb = ui::right_buttons(r, &["2.5×"])[0];
                if zb.contains(x, y) || self.taps.double(x, y) {
                    if self.zoom.target > 1.5 {
                        self.zoom.set(1.0);
                        self.pan = (0.0, 0.0);
                    } else {
                        self.zoom.set(2.5);
                        if !zb.contains(x, y) {
                            self.pan = ((r.cx() - x) * 1.5, (r.cy() - y) * 1.5);
                        }
                    }
                    return true;
                }
                self.drag = Some((x, y, self.pan.0, self.pan.1));
                false
            }
            (Ev::Move(x, y), Some(_)) => {
                let Some((x0, y0, p0, p1)) = self.drag else { return false };
                if self.zoom.target > 1.5 {
                    self.pan = (p0 + x - x0, p1 + y - y0);
                } else {
                    self.swipe = x - x0;
                }
                true
            }
            (Ev::Up(..), Some(i)) => {
                self.drag = None;
                if self.swipe < -80.0 && i + 1 < n {
                    self.view = Some(i + 1);
                } else if self.swipe > 80.0 && i > 0 {
                    self.view = Some(i - 1);
                }
                self.swipe = 0.0;
                true
            }
            _ => false,
        }
    }
}
