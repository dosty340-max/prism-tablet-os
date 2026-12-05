//! Settings: appearance, wallpaper, display, date & time, About (real data).
use super::{body, pos, App, AppId, Req};
use crate::gfx::{hexa, Canvas, Paint, Rect, Shape};
use crate::input::Ev;
use crate::text::{self, st, Align, F};
use crate::theme::{self, label, label2, ACCENTS};
use crate::ui;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

const SECTIONS: [&str; 5] = ["Appearance", "Wallpaper", "Display", "Date & Time", "About"];

pub struct Settings {
    sel: usize,
    drag_slider: bool,
    thumbs: Vec<crate::gfx::Image>,
    thumbs_dark: bool,
    t: f32,
}

impl Settings {
    pub fn new() -> Settings {
        Settings { sel: 0, drag_slider: false, thumbs: Vec::new(), thumbs_dark: false, t: 0.0 }
    }
    fn layout(r: Rect) -> (Rect, Rect) {
        let b = body(r);
        let sw = (r.w * 0.34).min(300.0);
        (Rect::new(b.x, b.y, sw, b.h), Rect::new(b.x + sw, b.y, b.w - sw, b.h))
    }
    fn row_rect(side: Rect, i: usize) -> Rect {
        Rect::new(side.x + 14.0, side.y + 66.0 + i as f32 * 50.0, side.w - 28.0, 48.0)
    }
    fn group(&self, pane: Rect, y: f32, h: f32) -> Rect {
        Rect::new(pane.x + 24.0, y, (pane.w - 48.0).min(640.0), h)
    }
}

fn about_rows() -> Vec<(&'static str, String)> {
    let midr: u64;
    unsafe { core::arch::asm!("mrs {}, midr_el1", out(reg) midr) };
    let imp = match (midr >> 24) & 0xff {
        0x61 => "Apple",
        0x41 => "Arm",
        0x51 => "Qualcomm",
        _ => "Unknown",
    };
    let m = crate::mem::stats();
    let up = crate::arch::uptime_us() / 1_000_000;
    let d = crate::data::d();
    let (files, dirs) = d.fs.count();
    alloc::vec![
        ("Name", String::from("Prism")),
        ("Version", String::from(concat!(env!("CARGO_PKG_VERSION"), " (aarch64, no_std Rust)"))),
        ("Processor", format!("{} part {:#05x} rev {} · 1 core", imp, (midr >> 4) & 0xfff, midr & 0xf)),
        ("Timer", format!("{} MHz generic timer, {} Hz tick", crate::arch::cnt_freq() / 1_000_000, crate::arch::HZ)),
        ("Memory", format!("{} MiB RAM · heap {:.1} / {} MiB", m.ram_total >> 20, m.heap_used as f32 / 1048576.0, m.heap_total >> 20)),
        ("Display", String::from("virtio-gpu 2560 × 1600 · 2× scale")),
        ("Uptime", format!("{}:{:02}:{:02}", up / 3600, up / 60 % 60, up % 60)),
        ("Boot time", format!("{} ms to lock screen", d.sys.boot_ms)),
        ("Compositor", format!("{:.0} fps · {:.1} ms/frame", d.sys.fps, d.sys.frame_ms)),
        ("Files", format!("{} files, {} folders (in memory)", files, dirs)),
    ]
}

impl App for Settings {
    fn id(&self) -> AppId {
        AppId::Settings
    }
    fn tick(&mut self, dt: f32, _req: &mut Req) -> bool {
        self.t += dt;
        if self.sel == 4 && self.t > 1.0 {
            self.t = 0.0;
            return true;
        }
        false
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        let th = theme::t();
        ui::app_bg(c, r);
        let (side, pane) = Self::layout(r);
        c.fill_rect(side, if th.dark { 0xff15_151a } else { 0xffe9_e9ef });
        c.fill_rect(Rect::new(side.right() - 0.5, side.y, 0.5, side.h), theme::separator());
        text::draw(c, side.x + 24.0, side.y + 46.0, "Settings", theme::large_title(), label());
        for (i, s) in SECTIONS.iter().enumerate() {
            ui::row(c, Self::row_rect(side, i), s, "", i == self.sel, false);
        }
        let x = pane.x + 24.0;
        text::draw(c, x, pane.y + 46.0, SECTIONS[self.sel], theme::large_title(), label());
        let y0 = pane.y + 70.0;
        match self.sel {
            0 => {
                let g = self.group(pane, y0, 56.0);
                ui::card_bg(c, g, 14.0);
                text::draw_in(c, g.inset(18.0), "Dark Mode", theme::body(), label(), Align::Left);
                ui::toggle(c, g.right() - 69.0, g.y + 12.5, if th.dark { 1.0 } else { 0.0 });
                let g2 = self.group(pane, y0 + 76.0, 110.0);
                ui::card_bg(c, g2, 14.0);
                text::draw(c, g2.x + 18.0, g2.y + 30.0, "Accent Colour", theme::body(), label());
                for (i, (col, name)) in ACCENTS.iter().enumerate() {
                    let d = Rect::new(g2.x + 18.0 + i as f32 * 62.0, g2.y + 44.0, 40.0, 40.0);
                    c.fill_circle(d.cx(), d.cy(), 15.0, 0xff00_0000 | col);
                    if i == th.accent {
                        c.stroke_shape(d.inset(-1.0), 21.0, label(), 3);
                    }
                    text::draw_in(c, Rect::new(d.x - 10.0, d.bottom() + 2.0, 60.0, 14.0), name, theme::caption(), label2(), Align::Center);
                }
            }
            1 => {
                if self.thumbs.is_empty() || self.thumbs_dark != th.dark {
                    self.thumbs = (0..3).map(|k| crate::gfx::Image { w: 384, h: 240, px: crate::wallpaper::generate(k, th.dark, 384, 240) }).collect();
                    self.thumbs_dark = th.dark;
                }
                let w = ((pane.w - 48.0 - 32.0) / 3.0).min(200.0);
                for i in 0..3 {
                    let tr = Rect::new(x + i as f32 * (w + 16.0), y0, w, w * 0.625);
                    c.shadow(tr, 16.0, 6.0, 20.0, 0.2);
                    c.blit_scaled(&self.thumbs[i], tr.px(), 255, Some(Shape::new(tr, 16.0)));
                    if i == th.wallpaper {
                        c.stroke_shape(tr.inset(-5.0), 20.0, theme::accent(), 4);
                    }
                    text::draw_in(c, Rect::new(tr.x, tr.bottom() + 10.0, tr.w, 20.0), crate::wallpaper::NAMES[i], theme::ui(), label(), Align::Center);
                }
                text::draw(c, x, y0 + w * 0.625 + 70.0, "Wallpapers are generated at 2560 × 1600 when selected; the blurred glass", theme::caption(), label2());
                text::draw(c, x, y0 + w * 0.625 + 88.0, "backdrop is pre-computed once per wallpaper.", theme::caption(), label2());
            }
            2 => {
                let g = self.group(pane, y0, 92.0);
                ui::card_bg(c, g, 14.0);
                text::draw(c, g.x + 18.0, g.y + 28.0, "Brightness", theme::body(), label());
                ui::slider(c, Rect::new(g.x + 18.0, g.y + 48.0, g.w - 36.0, 30.0), th.brightness);
                let g2 = self.group(pane, y0 + 110.0, 100.0);
                ui::card_bg(c, g2, 14.0);
                text::draw(c, g2.x + 18.0, g2.y + 30.0, "Text Size", theme::body(), label());
                let si = if th.text_scale < 0.95 { 0 } else if th.text_scale < 1.05 { 1 } else { 2 };
                ui::segmented(c, Rect::new(g2.x + 18.0, g2.y + 48.0, g2.w - 36.0, 34.0), &["Small", "Default", "Large"], si);
                let g3 = self.group(pane, y0 + 228.0, 56.0);
                ui::card_bg(c, g3, 14.0);
                text::draw_in(c, g3.inset(18.0), "Show FPS Overlay", theme::body(), label(), Align::Left);
                ui::toggle(c, g3.right() - 69.0, g3.y + 12.5, if th.fps { 1.0 } else { 0.0 });
            }
            3 => {
                let g = self.group(pane, y0, 120.0);
                ui::card_bg(c, g, 14.0);
                let now = crate::time::now();
                text::draw(c, g.x + 18.0, g.y + 30.0, "Local time (from the PL031 RTC)", theme::body(), label());
                text::draw(c, g.x + 18.0, g.y + 56.0, &format!("{:04}-{:02}-{:02}  {:02}:{:02}:{:02}", now.year, now.month, now.day, now.hour, now.min, now.sec), st(F::Semibold, 17.0, 0.0), label());
                text::draw(c, g.x + 18.0, g.y + 90.0, &format!("Time zone: UTC{:+}", th.tz), theme::body(), label());
                ui::button(c, Rect::new(g.right() - 120.0, g.y + 70.0, 44.0, 34.0), "−", false);
                ui::button(c, Rect::new(g.right() - 64.0, g.y + 70.0, 44.0, 34.0), "+", false);
                text::draw(c, x, y0 + 150.0, "The VM has no time-zone database; the offset only affects the World Clock.", theme::caption(), label2());
            }
            _ => {
                let rows = about_rows();
                let g = self.group(pane, y0, rows.len() as f32 * 46.0);
                ui::card_bg(c, g, 14.0);
                for (i, (k, v)) in rows.iter().enumerate() {
                    let rr = Rect::new(g.x, g.y + i as f32 * 46.0, g.w, 46.0);
                    text::draw_in(c, rr.inset_x(18.0), k, theme::body(), label(), Align::Left);
                    text::draw_in(c, rr.inset_x(18.0), &crate::home::ellipsize(v, theme::body(), rr.w * 0.62), theme::body(), label2(), Align::Right);
                    if i + 1 < rows.len() {
                        ui::separator_line(c, rr.x + 18.0, rr.bottom(), rr.w - 18.0);
                    }
                }
            }
        }
        ui::title_bar(c, r, "", None, &[]);
        let _ = Paint::Solid(hexa(0, 0.0));
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let Some((x, y)) = pos(e) else { return false };
        let th = theme::t();
        let (side, pane) = Self::layout(r);
        let y0 = pane.y + 70.0;
        if let Ev::Up(..) = e {
            self.drag_slider = false;
            return false;
        }
        if self.sel == 2 && (self.drag_slider || matches!(e, Ev::Down(..))) {
            let g = self.group(pane, y0, 92.0);
            let sr = Rect::new(g.x + 18.0, g.y + 40.0, g.w - 36.0, 46.0);
            if self.drag_slider || sr.contains(x, y) {
                self.drag_slider = true;
                th.brightness = ((x - sr.x) / sr.w).clamp(0.15, 1.0);
                return true;
            }
        }
        if !matches!(e, Ev::Down(..)) {
            return false;
        }
        for i in 0..SECTIONS.len() {
            if Self::row_rect(side, i).contains(x, y) {
                self.sel = i;
                return true;
            }
        }
        match self.sel {
            0 => {
                let g = self.group(pane, y0, 56.0);
                if g.contains(x, y) {
                    th.dark = !th.dark;
                    return true;
                }
                let g2 = self.group(pane, y0 + 76.0, 110.0);
                for i in 0..ACCENTS.len() {
                    if Rect::new(g2.x + 18.0 + i as f32 * 62.0, g2.y + 44.0, 40.0, 40.0).contains(x, y) {
                        th.accent = i;
                        return true;
                    }
                }
            }
            1 => {
                let w = ((pane.w - 48.0 - 32.0) / 3.0).min(200.0);
                for i in 0..3 {
                    if Rect::new(pane.x + 24.0 + i as f32 * (w + 16.0), y0, w, w * 0.625).contains(x, y) {
                        th.wallpaper = i;
                        return true;
                    }
                }
            }
            2 => {
                let g2 = self.group(pane, y0 + 110.0, 100.0);
                if let Some(i) = ui::seg_hit(Rect::new(g2.x + 18.0, g2.y + 48.0, g2.w - 36.0, 34.0), 3, x, y) {
                    th.text_scale = [0.9, 1.0, 1.15][i];
                    return true;
                }
                if self.group(pane, y0 + 228.0, 56.0).contains(x, y) {
                    th.fps = !th.fps;
                    return true;
                }
            }
            3 => {
                let g = self.group(pane, y0, 120.0);
                if Rect::new(g.right() - 120.0, g.y + 70.0, 44.0, 34.0).contains(x, y) {
                    th.tz = (th.tz - 1).max(-12);
                    return true;
                }
                if Rect::new(g.right() - 64.0, g.y + 70.0, 44.0, 34.0).contains(x, y) {
                    th.tz = (th.tz + 1).min(14);
                    return true;
                }
            }
            _ => {}
        }
        false
    }
}

trait InsetX {
    fn inset_x(&self, d: f32) -> Rect;
}
impl InsetX for Rect {
    fn inset_x(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y, self.w - 2.0 * d, self.h)
    }
}
