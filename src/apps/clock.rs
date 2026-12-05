//! Clock (world clock, timer, stopwatch) and Calendar.
use super::{body, App, AppId, Req};
use crate::gfx::{hexa, Canvas, Paint, Rect};
use crate::home::{city_time, hm, month_grid, CITIES};
use crate::input::Ev;
use crate::text::{self, st, Align, F};
use crate::theme::{self, accent, label, label2};
use crate::time;
use crate::ui::{self, skpaint};
use alloc::format;
use alloc::vec::Vec;
use tiny_skia::{LineCap, PathBuilder, Stroke};

pub fn analog(c: &mut Canvas, cx: f32, cy: f32, rad: f32, h: u32, m: u32, s: u32, dark_face: bool) {
    let face = if dark_face { 0xff1c_1c1e } else { 0xffff_ffff };
    let ink = if dark_face { 0xffff_ffff } else { 0xff1c_1c1e };
    c.shadow(Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, 4.0, 14.0, 0.18);
    c.fill_circle(cx, cy, rad, face);
    c.vector(Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0), |pm, ts| {
        let mut ticks = PathBuilder::new();
        for i in 0..12 {
            let a = i as f32 * core::f32::consts::PI / 6.0;
            let (sn, cs) = (libm::sinf(a), libm::cosf(a));
            let r0 = if i % 3 == 0 { rad * 0.78 } else { rad * 0.84 };
            ticks.move_to(cx + sn * r0, cy - cs * r0);
            ticks.line_to(cx + sn * rad * 0.9, cy - cs * rad * 0.9);
        }
        let tk = Stroke { width: (rad / 40.0).max(1.2), line_cap: LineCap::Round, ..Default::default() };
        pm.stroke_path(&ticks.finish().unwrap(), &skpaint(crate::gfx::with_alpha(ink, 0.6)), &tk, ts, None);
        let hand = |pm: &mut tiny_skia::PixmapMut, frac: f32, len: f32, w: f32, col: u32| {
            let a = frac * core::f32::consts::TAU;
            let mut pb = PathBuilder::new();
            pb.move_to(cx - libm::sinf(a) * rad * 0.12, cy + libm::cosf(a) * rad * 0.12);
            pb.line_to(cx + libm::sinf(a) * rad * len, cy - libm::cosf(a) * rad * len);
            pm.stroke_path(&pb.finish().unwrap(), &skpaint(col), &Stroke { width: w, line_cap: LineCap::Round, ..Default::default() }, ts, None);
        };
        hand(pm, ((h % 12) as f32 + m as f32 / 60.0) / 12.0, 0.5, rad / 12.0, ink);
        hand(pm, (m as f32 + s as f32 / 60.0) / 60.0, 0.74, rad / 16.0, ink);
        hand(pm, s as f32 / 60.0, 0.8, (rad / 60.0).max(1.0), 0xffff_9f0a);
    });
    c.fill_circle(cx, cy, rad / 22.0 + 1.0, 0xffff_9f0a);
}

pub struct Clock {
    tab: usize,
    timer_total: f32,
    timer_left: f32,
    timer_run: bool,
    sw_acc: f64,
    sw_start: Option<f64>,
    laps: Vec<f64>,
    last_shown: i64,
}

impl Clock {
    pub fn new() -> Clock {
        Clock { tab: 0, timer_total: 60.0, timer_left: 60.0, timer_run: false, sw_acc: 0.0, sw_start: None, laps: Vec::new(), last_shown: -1 }
    }
    fn seg(r: Rect) -> Rect {
        let b = body(r);
        let w = 420.0f32.min(b.w - 40.0);
        Rect::new(b.cx() - w / 2.0, b.y + 20.0, w, 34.0)
    }
    fn sw_time(&self) -> f64 {
        self.sw_acc + self.sw_start.map(|s| crate::arch::now_s() - s).unwrap_or(0.0)
    }
    fn buttons(r: Rect) -> (Rect, Rect) {
        let b = body(r);
        let y = b.bottom() - 120.0;
        (Rect::new(b.cx() - 190.0, y, 150.0, 56.0), Rect::new(b.cx() + 40.0, y, 150.0, 56.0))
    }
}

fn round_btn(c: &mut Canvas, r: Rect, l: &str, col: u32) {
    c.fill_shape(r, r.h / 2.0, &Paint::Solid(crate::gfx::with_alpha(col, 0.22)));
    text::draw_in(c, r, l, st(F::Semibold, 17.0, 0.0), col, Align::Center);
}

impl App for Clock {
    fn id(&self) -> AppId {
        AppId::Clock
    }
    fn tick(&mut self, dt: f32, req: &mut Req) -> bool {
        if self.timer_run {
            self.timer_left -= dt;
            if self.timer_left <= 0.0 {
                self.timer_left = 0.0;
                self.timer_run = false;
                let m = (self.timer_total / 60.0) as u32;
                req.notify = Some(("Timer finished".into(), format!("Your {} minute timer is done.", m.max(1))));
                return true;
            }
        }
        let key = match self.tab {
            0 => time::epoch_now() as i64,
            1 => (self.timer_left * 10.0) as i64,
            _ => (self.sw_time() * 30.0) as i64,
        };
        let changed = key != self.last_shown;
        self.last_shown = key;
        changed
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let b = body(r);
        let dark = theme::t().dark;
        ui::segmented(c, Self::seg(r), &["World Clock", "Timer", "Stopwatch"], self.tab);
        match self.tab {
            0 => {
                let now = time::now();
                let mut list: Vec<(&str, time::DateTime, i32)> = alloc::vec![("Local", now, theme::t().tz)];
                for (cn, off) in CITIES {
                    list.push((cn, city_time(off), off));
                }
                let cols = if r.w > 800.0 { 5 } else { 2 };
                let cw = (b.w - 40.0) / cols as f32;
                for (i, (name, t, off)) in list.iter().enumerate() {
                    let cx = b.x + 20.0 + cw * ((i % cols) as f32 + 0.5);
                    let cy = b.y + 190.0 + (i / cols) as f32 * 260.0;
                    let rad = (cw * 0.36).min(84.0);
                    analog(c, cx, cy, rad, t.hour, t.min, t.sec, dark);
                    text::draw_in(c, Rect::new(cx - 100.0, cy + rad + 14.0, 200.0, 24.0), name, theme::title(), label(), Align::Center);
                    let d = off - theme::t().tz;
                    let sub = if *name == "Local" { hm(t) } else { format!("{} · {:+}h", hm(t), d) };
                    text::draw_in(c, Rect::new(cx - 100.0, cy + rad + 38.0, 200.0, 20.0), &sub, theme::caption(), label2(), Align::Center);
                }
            }
            1 => {
                let cx = b.cx();
                let cy = b.y + 290.0;
                let rad = 170.0f32.min(b.w * 0.3);
                let frac = if self.timer_total > 0.0 { self.timer_left / self.timer_total } else { 0.0 };
                c.vector(Rect::new(cx - rad - 10.0, cy - rad - 10.0, rad * 2.0 + 20.0, rad * 2.0 + 20.0), |pm, ts| {
                    let ring = PathBuilder::from_circle(cx, cy, rad).unwrap();
                    pm.stroke_path(&ring, &skpaint(theme::fill()), &Stroke { width: 12.0, ..Default::default() }, ts, None);
                    if frac > 0.001 {
                        let mut pb = PathBuilder::new();
                        let n = (frac * 120.0) as usize + 2;
                        for k in 0..=n {
                            let a = -core::f32::consts::FRAC_PI_2 + frac * core::f32::consts::TAU * k as f32 / n as f32;
                            let (x, y) = (cx + rad * libm::cosf(a), cy + rad * libm::sinf(a));
                            if k == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
                        }
                        pm.stroke_path(&pb.finish().unwrap(), &skpaint(0xffff_9f0a), &Stroke { width: 12.0, line_cap: LineCap::Round, ..Default::default() }, ts, None);
                    }
                });
                let s = libm::ceilf(self.timer_left) as u32;
                text::draw_in(c, Rect::new(cx - 200.0, cy - 40.0, 400.0, 80.0), &format!("{}:{:02}", s / 60, s % 60), st(F::Thin, 72.0, -0.01), label(), Align::Center);
                text::draw_in(c, Rect::new(cx - 200.0, cy + 40.0, 400.0, 30.0), &format!("{} min timer", (self.timer_total / 60.0) as u32), theme::ui(), label2(), Align::Center);
                let (b1, b2) = Self::buttons(r);
                round_btn(c, b1, if self.timer_run { "Cancel" } else { "+1 min" }, label());
                round_btn(c, b2, if self.timer_run { "Pause" } else { "Start" }, if self.timer_run { 0xffff_9f0a } else { 0xff30_d158 });
            }
            _ => {
                let t = self.sw_time();
                let s = format!("{:02}:{:02}.{:02}", (t / 60.0) as u32, (t % 60.0) as u32, ((t * 100.0) % 100.0) as u32);
                text::draw_in(c, Rect::new(b.x, b.y + 110.0, b.w, 120.0), &s, st(F::Thin, 96.0, 0.0), label(), Align::Center);
                for (i, l) in self.laps.iter().rev().take(6).enumerate() {
                    let y = b.y + 270.0 + i as f32 * 40.0;
                    let w = 420.0f32.min(b.w - 40.0);
                    let rr = Rect::new(b.cx() - w / 2.0, y, w, 40.0);
                    text::draw_in(c, rr, &format!("Lap {}", self.laps.len() - i), theme::body(), label(), Align::Left);
                    text::draw_in(c, rr, &format!("{:02}:{:02}.{:02}", (l / 60.0) as u32, (l % 60.0) as u32, ((l * 100.0) % 100.0) as u32), theme::body(), label(), Align::Right);
                    ui::separator_line(c, rr.x, rr.bottom(), rr.w);
                }
                let (b1, b2) = Self::buttons(r);
                let run = self.sw_start.is_some();
                round_btn(c, b1, if run { "Lap" } else { "Reset" }, label());
                round_btn(c, b2, if run { "Stop" } else { "Start" }, if run { 0xffff_453a } else { 0xff30_d158 });
            }
        }
        let _ = hexa(0, 0.0);
        ui::title_bar(c, r, "Clock", None, &[]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let Ev::Down(x, y) = *e else { return false };
        if let Some(i) = ui::seg_hit(Self::seg(r), 3, x, y) {
            self.tab = i;
            return true;
        }
        let (b1, b2) = Self::buttons(r);
        match self.tab {
            1 => {
                if b1.contains(x, y) {
                    if self.timer_run {
                        self.timer_run = false;
                        self.timer_left = self.timer_total;
                    } else {
                        self.timer_total = (self.timer_total + 60.0).min(99.0 * 60.0);
                        self.timer_left = self.timer_total;
                    }
                    return true;
                }
                if b2.contains(x, y) {
                    if !self.timer_run && self.timer_left <= 0.0 {
                        self.timer_left = self.timer_total;
                    }
                    self.timer_run = !self.timer_run;
                    return true;
                }
            }
            2 => {
                let now = crate::arch::now_s();
                if b1.contains(x, y) {
                    if self.sw_start.is_some() {
                        self.laps.push(self.sw_time());
                    } else {
                        self.sw_acc = 0.0;
                        self.laps.clear();
                    }
                    return true;
                }
                if b2.contains(x, y) {
                    match self.sw_start.take() {
                        Some(s) => self.sw_acc += now - s,
                        None => self.sw_start = Some(now),
                    }
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

// ------------------------------------------------------------------ Calendar
pub struct Calendar {
    y: i32,
    m: u32,
    sel: u32,
}
impl Calendar {
    pub fn new() -> Calendar {
        let n = time::now();
        Calendar { y: n.year, m: n.month, sel: n.day }
    }
    fn grid(r: Rect) -> Rect {
        let b = body(r);
        let w = (b.w * 0.62).min(760.0).max(300.0).min(b.w - 40.0);
        Rect::new(b.x + 24.0, b.y + 80.0, w, b.h - 120.0)
    }
    fn nav(r: Rect) -> (Rect, Rect) {
        let g = Self::grid(r);
        (Rect::new(g.right() - 92.0, g.y - 56.0, 40.0, 36.0), Rect::new(g.right() - 44.0, g.y - 56.0, 40.0, 36.0))
    }
}
impl App for Calendar {
    fn id(&self) -> AppId {
        AppId::Calendar
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let g = Self::grid(r);
        let now = time::now();
        text::draw(c, g.x, g.y - 26.0, &format!("{} {}", time::MONTHS[self.m as usize - 1], self.y), st(F::Bold, 30.0, -0.01), label());
        let (p, n) = Self::nav(r);
        ui::button(c, p, "‹", false);
        ui::button(c, n, "›", false);
        let today = if now.year == self.y && now.month == self.m { Some(now.day) } else { None };
        let cell_h = ((g.h - 20.0) / 6.0).min(80.0);
        ui::card_bg(c, Rect::new(g.x - 8.0, g.y - 8.0, g.w + 16.0, cell_h * 6.0 + 34.0), 18.0);
        // selected day ring
        let first = time::first_wday(self.y, self.m);
        let idx = first + self.sel - 1;
        let cw = g.w / 7.0;
        let cell = Rect::new(g.x + (idx % 7) as f32 * cw, g.y + 16.0 + (idx / 7) as f32 * cell_h, cw, cell_h);
        c.fill_shape(cell.inset(4.0), 12.0, &Paint::Solid(crate::gfx::with_alpha(accent(), 0.16)));
        month_grid(c, g, self.y, self.m, today, label(), label2(), cell_h);
        let b = body(r);
        if b.right() - g.right() > 200.0 {
            let side = Rect::new(g.right() + 32.0, g.y - 8.0, b.right() - g.right() - 56.0, 220.0);
            ui::card_bg(c, side, 18.0);
            let wd = (first + self.sel - 1) % 7;
            text::draw(c, side.x + 20.0, side.y + 34.0, time::WDAYS[wd as usize], theme::ui(), accent());
            text::draw(c, side.x + 20.0, side.y + 90.0, &format!("{}", self.sel), st(F::Thin, 64.0, -0.02), label());
            text::draw(c, side.x + 20.0, side.y + 130.0, &format!("{} {}", time::MONTHS[self.m as usize - 1], self.y), theme::body(), label2());
            text::draw(c, side.x + 20.0, side.y + 190.0, "No events", theme::body(), label2());
        }
        ui::title_bar(c, r, "Calendar", None, &["Today"]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let Ev::Down(x, y) = *e else { return false };
        let (p, n) = Self::nav(r);
        if p.contains(x, y) || n.contains(x, y) {
            if p.contains(x, y) {
                if self.m == 1 { self.m = 12; self.y -= 1 } else { self.m -= 1 }
            } else if self.m == 12 { self.m = 1; self.y += 1 } else { self.m += 1 }
            self.sel = 1;
            return true;
        }
        if ui::right_buttons(r, &["Today"])[0].contains(x, y) {
            *self = Calendar::new();
            return true;
        }
        let g = Self::grid(r);
        let cell_h = ((g.h - 20.0) / 6.0).min(80.0);
        if g.contains(x, y) && y > g.y + 16.0 {
            let col = ((x - g.x) / (g.w / 7.0)) as u32;
            let row = ((y - g.y - 16.0) / cell_h) as u32;
            let idx = row * 7 + col;
            let first = time::first_wday(self.y, self.m);
            if idx >= first && idx - first < time::days_in_month(self.y, self.m) {
                self.sel = idx - first + 1;
                return true;
            }
        }
        false
    }
}
