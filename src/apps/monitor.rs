//! System Monitor: live CPU / memory / compositor stats and the task list
//! with per-task CPU time measured by the scheduler.
use super::{body, App, AppId, Req};
use crate::data;
use crate::gfx::{Canvas, Rect};
use crate::home::sparkline;
use crate::input::Ev;
use crate::sched;
use crate::text::{self, st, Align, F};
use crate::theme::{self, label, label2};
use crate::ui;
use alloc::format;
use alloc::vec::Vec;

pub struct Monitor {
    t: f32,
}
impl Monitor {
    pub fn new() -> Monitor {
        Monitor { t: 0.0 }
    }
}

impl App for Monitor {
    fn id(&self) -> AppId {
        AppId::Monitor
    }
    fn tick(&mut self, dt: f32, _req: &mut Req) -> bool {
        self.t += dt;
        if self.t >= 0.5 {
            self.t = 0.0;
            return true;
        }
        false
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let b = body(r);
        let d = data::d();
        let m = crate::mem::stats();
        let cols = if r.w > 900.0 { 3 } else { 1 };
        let gap = 16.0;
        let cw = (b.w - 48.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = 168.0;
        let cpu: Vec<f32> = d.sys.cpu_hist.iter().copied().collect();
        let mem: Vec<f32> = d.sys.mem_hist.iter().map(|v| v / 8.0).collect();
        let cards = [
            ("CPU", format!("{:.0}%", d.sys.cpu * 100.0), String::from("1 core · busy = time not in WFI"), cpu, 0xff30_d158u32),
            ("Memory", format!("{:.1} MiB", m.heap_used as f32 / 1048576.0), format!("heap of {} MiB · {} MiB RAM", m.heap_total >> 20, m.ram_total >> 20), mem, 0xff0a_84ff),
            ("Compositor", format!("{:.0} fps", d.sys.fps), format!("{:.1} ms per frame (damaged area only)", d.sys.frame_ms), Vec::new(), 0xffbf_5af2),
        ];
        let mut y = b.y + 20.0;
        for (i, (name, big, sub, hist, col)) in cards.iter().enumerate() {
            let cx = b.x + 24.0 + (i % cols) as f32 * (cw + gap);
            let cy = y + (i / cols) as f32 * (ch + gap);
            let card = Rect::new(cx, cy, cw, ch);
            ui::card_bg(c, card, 18.0);
            text::draw(c, card.x + 20.0, card.y + 30.0, name, theme::ui(), label2());
            text::draw(c, card.x + 20.0, card.y + 66.0, big, st(F::Semibold, 30.0, -0.01), label());
            text::draw(c, card.x + 20.0, card.y + 88.0, sub, theme::caption(), label2());
            if !hist.is_empty() {
                sparkline(c, Rect::new(card.x + 20.0, card.y + 100.0, card.w - 40.0, 52.0), hist, *col);
            }
        }
        y += ((cards.len() + cols - 1) / cols) as f32 * (ch + gap) + 8.0;
        // task table
        let tasks = sched::tasks();
        let tw = b.w - 48.0;
        let table = Rect::new(b.x + 24.0, y, tw, 44.0 + tasks.len() as f32 * 40.0);
        ui::card_bg(c, table, 18.0);
        let colx = [table.x + 20.0, table.x + 90.0, table.x + tw * 0.45, table.x + tw * 0.62, table.x + tw * 0.80];
        for (k, h) in ["PID", "Task", "CPU", "CPU time", "Slices"].iter().enumerate() {
            text::draw(c, colx[k], table.y + 28.0, h, st(F::Semibold, 12.0, 0.04), label2());
        }
        for (i, t) in tasks.iter().enumerate() {
            let ry = table.y + 44.0 + i as f32 * 40.0;
            ui::separator_line(c, table.x + 20.0, ry, tw - 40.0);
            let rr = Rect::new(0.0, ry, 0.0, 40.0);
            let vals = [format!("{}", t.pid), t.name.clone(), format!("{:.1}%", t.pct), format!("{:.2} s", t.total_us as f32 / 1e6), format!("{}", t.runs)];
            for (k, v) in vals.iter().enumerate() {
                text::draw_in(c, Rect::new(colx[k], rr.y, 300.0, rr.h), v, theme::body(), label(), Align::Left);
            }
        }
        ui::title_bar(c, r, "System Monitor", None, &[]);
    }
    fn event(&mut self, _e: &Ev, _r: Rect, _req: &mut Req) -> bool {
        false
    }
}
use alloc::string::String;
