//! Notes (list + editor with keyboard typing), Reminders, Tips.
use super::{body, pos, App, AppId, Req};
use crate::data::{self, Note};
use crate::gfx::{hexa, Canvas, Paint, Rect};
use crate::input::{key, Ev};
use crate::text::{self, st, Align, F};
use crate::theme::{self, accent, label, label2, label3};
use crate::ui;
use alloc::format;
use alloc::string::String;

pub struct Notes {
    sel: usize,
    blink: f32,
    scroll: f32,
}

impl Notes {
    pub fn new() -> Notes {
        Notes { sel: 0, blink: 0.0, scroll: 0.0 }
    }
    fn split(r: Rect) -> (Rect, Rect) {
        let b = body(r);
        let lw = (r.w * 0.36).min(320.0);
        (Rect::new(b.x, b.y, lw, b.h), Rect::new(b.x + lw, b.y, b.w - lw, b.h))
    }
    fn item(list: Rect, i: usize) -> Rect {
        Rect::new(list.x + 12.0, list.y + 64.0 + i as f32 * 76.0, list.w - 24.0, 72.0)
    }
}

fn title_of(body: &str) -> String {
    let first = body.lines().next().unwrap_or("").trim();
    if first.is_empty() { "New Note".into() } else { first.chars().take(40).collect() }
}

impl App for Notes {
    fn id(&self) -> AppId {
        AppId::Notes
    }
    fn tick(&mut self, dt: f32, _req: &mut Req) -> bool {
        let before = self.blink < 0.5;
        self.blink = (self.blink + dt) % 1.0;
        before != (self.blink < 0.5)
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        let dark = theme::t().dark;
        ui::app_bg(c, r);
        let (list, ed) = Self::split(r);
        c.fill_rect(list, if dark { 0xff15_151a } else { 0xffec_ecf1 });
        c.fill_rect(Rect::new(list.right() - 0.5, list.y, 0.5, list.h), theme::separator());
        let notes = &data::d().notes;
        text::draw(c, list.x + 22.0, list.y + 46.0, "Notes", theme::large_title(), label());
        let cnt = format!("{} notes", notes.len());
        text::draw_in(c, Rect::new(list.x, list.y + 26.0, list.w - 22.0, 24.0), &cnt, theme::caption(), label2(), Align::Right);
        for (i, n) in notes.iter().enumerate() {
            let it = Self::item(list, i);
            if it.y > r.bottom() {
                break;
            }
            let selected = i == self.sel;
            if selected {
                c.fill_shape(it, 14.0, &Paint::Solid(0xffff_c400));
            }
            let (t1, t2) = if selected { (0xff1c_1c1e, hexa(0x1c1c1e, 0.7)) } else { (label(), label2()) };
            text::draw(c, it.x + 16.0, it.y + 28.0, &crate::home::ellipsize(&n.title, st(F::Semibold, 15.0, 0.0), it.w - 32.0), st(F::Semibold, 15.0, 0.0), t1);
            let prev: String = n.body.lines().skip(1).collect::<alloc::vec::Vec<_>>().join(" ");
            let prev = if prev.is_empty() { String::from("No additional text") } else { prev };
            text::draw(c, it.x + 16.0, it.y + 52.0, &crate::home::ellipsize(&prev, theme::caption(), it.w - 32.0), theme::caption(), t2);
        }
        if let Some(n) = notes.get(self.sel) {
            let x = ed.x + 40.0;
            let w = ed.w - 80.0;
            text::draw(c, x, ed.y + 30.0, "Edited in RAM · type to write", theme::caption(), label3());
            let sty = theme::body();
            let lh = sty.size * 1.55;
            let mut y = ed.y + 64.0 - self.scroll;
            let lines = text::wrap(&n.body, sty, w);
            let mut last = (x, y);
            for (i, l) in lines.iter().enumerate() {
                let s = if i == 0 { st(F::Bold, 24.0 * theme::t().text_scale, -0.01) } else { sty };
                if i == 0 {
                    y += 8.0;
                }
                let adv = text::draw(c, x, y, l, s, label());
                last = (x + adv, y);
                y += if i == 0 { 38.0 } else { lh };
            }
            if self.blink < 0.5 {
                c.fill_rect(Rect::new(last.0 + 2.0, last.1 - 18.0, 2.0, 22.0), accent());
            }
        }
        ui::title_bar(c, r, "", None, &["New", "Delete"]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let notes = &mut data::d().notes;
        if let Ev::Key { code, ch, down: true } = *e {
            let Some(n) = notes.get_mut(self.sel) else { return false };
            match code {
                key::BACKSPACE => {
                    n.body.pop();
                }
                key::ENTER => n.body.push('\n'),
                _ => match ch {
                    Some(ch) if ch >= ' ' => n.body.push(ch),
                    _ => return false,
                },
            }
            n.title = title_of(&n.body);
            self.blink = 0.0;
            return true;
        }
        let Ev::Down(x, y) = *e else { return false };
        let bs = ui::right_buttons(r, &["New", "Delete"]);
        if bs[0].contains(x, y) {
            notes.insert(0, Note { title: "New Note".into(), body: String::new() });
            self.sel = 0;
            return true;
        }
        if bs[1].contains(x, y) && !notes.is_empty() {
            notes.remove(self.sel);
            self.sel = self.sel.min(notes.len().saturating_sub(1));
            return true;
        }
        let (list, _) = Self::split(r);
        for i in 0..notes.len() {
            if Self::item(list, i).contains(x, y) {
                self.sel = i;
                return true;
            }
        }
        false
    }
}

// ------------------------------------------------------------------ Reminders
pub struct Reminders {
    editing: bool,
}
impl Reminders {
    pub fn new() -> Reminders {
        Reminders { editing: false }
    }
    fn row(r: Rect, i: usize) -> Rect {
        let b = body(r);
        let w = (b.w - 80.0).min(720.0);
        Rect::new(b.cx() - w / 2.0, b.y + 96.0 + i as f32 * 56.0, w, 56.0)
    }
}
impl App for Reminders {
    fn id(&self) -> AppId {
        AppId::Reminders
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let rem = &data::d().reminders;
        let first = Self::row(r, 0);
        text::draw(c, first.x, first.y - 30.0, "Reminders", st(F::Bold, 30.0 * theme::t().text_scale, -0.01), 0xff7c_8cff);
        let open = rem.iter().filter(|x| !x.1).count();
        text::draw_in(c, Rect::new(first.x, first.y - 56.0, first.w, 30.0), &format!("{} open", open), theme::ui(), label2(), Align::Right);
        if !rem.is_empty() {
            let card = Rect::new(first.x, first.y, first.w, rem.len() as f32 * 56.0);
            ui::card_bg(c, card, 14.0);
        }
        for (i, (t, done)) in rem.iter().enumerate() {
            let rr = Self::row(r, i);
            let cc = Rect::new(rr.x + 16.0, rr.cy() - 12.0, 24.0, 24.0);
            if *done {
                c.fill_circle(cc.cx(), cc.cy(), 12.0, 0xff7c_8cff);
                c.fill_circle(cc.cx(), cc.cy(), 5.0, 0xffff_ffff);
            } else {
                c.stroke_shape(cc, 12.0, label3(), 3);
            }
            let s = if self.editing && i + 1 == rem.len() { format!("{}|", t) } else { t.clone() };
            text::draw_in(c, Rect::new(rr.x + 56.0, rr.y, rr.w - 70.0, rr.h), &s, theme::body(), if *done { label2() } else { label() }, Align::Left);
            if i + 1 < rem.len() {
                ui::separator_line(c, rr.x + 56.0, rr.bottom(), rr.w - 56.0);
            }
        }
        ui::title_bar(c, r, "Reminders", None, &["Add", "Clear Done"]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let rem = &mut data::d().reminders;
        if let Ev::Key { code, ch, down: true } = *e {
            if !self.editing {
                return false;
            }
            let Some(last) = rem.last_mut() else { return false };
            match code {
                key::BACKSPACE => {
                    last.0.pop();
                }
                key::ENTER => self.editing = false,
                _ => {
                    if let Some(ch) = ch.filter(|c| *c >= ' ') {
                        last.0.push(ch)
                    }
                }
            }
            return true;
        }
        let Ev::Down(x, y) = *e else { return false };
        let bs = ui::right_buttons(r, &["Add", "Clear Done"]);
        if bs[0].contains(x, y) {
            rem.push((String::new(), false));
            self.editing = true;
            return true;
        }
        if bs[1].contains(x, y) {
            rem.retain(|x| !x.1);
            self.editing = false;
            return true;
        }
        for i in 0..rem.len() {
            if Self::row(r, i).contains(x, y) {
                rem[i].1 = !rem[i].1;
                return true;
            }
        }
        let _ = pos(e);
        false
    }
}

// ------------------------------------------------------------------ Tips
pub struct Tips;
const TIPS: [(&str, &str); 8] = [
    ("Unlock", "Swipe up anywhere on the lock screen. Let go early and it springs back."),
    ("Go home", "Swipe up from the bottom edge of any app."),
    ("App switcher", "Swipe up from the bottom and hold. Flick a card up to quit the app."),
    ("Control Center", "Drag down from the top-right corner: dark mode, brightness, accent, wallpaper, FPS."),
    ("Notifications", "Drag down from the top-left. Swipe a card sideways to dismiss it."),
    ("Dock in apps", "A short swipe up from the bottom reveals the dock over an app."),
    ("Split View", "Drag an icon from that dock to the left or right edge. Drag the divider to 1/3, 1/2 or 2/3."),
    ("Keyboard", "Esc goes home, F2 toggles the FPS overlay, typing goes to the focused app."),
];
impl App for Tips {
    fn id(&self) -> AppId {
        AppId::Tips
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let b = body(r);
        let cols = if r.w > 900.0 { 2 } else { 1 };
        let w = ((b.w - 48.0 - (cols as f32 - 1.0) * 16.0) / cols as f32).min(560.0);
        let x0 = b.cx() - (w * cols as f32 + 16.0 * (cols as f32 - 1.0)) / 2.0;
        text::draw(c, x0, b.y + 50.0, "Getting around", theme::large_title(), label());
        for (i, (t, d)) in TIPS.iter().enumerate() {
            let card = Rect::new(x0 + (i % cols) as f32 * (w + 16.0), b.y + 74.0 + (i / cols) as f32 * 128.0, w, 112.0);
            ui::card_bg(c, card, 20.0);
            c.fill_shape(Rect::new(card.x + 18.0, card.y + 18.0, 32.0, 32.0), 9.0, &Paint::Linear(0xffb1_97fc, 0xff6d_35e8, card.x, card.y, card.x + 50.0, card.y + 50.0));
            text::draw_in(c, Rect::new(card.x + 18.0, card.y + 18.0, 32.0, 32.0), &format!("{}", i + 1), st(F::Bold, 15.0, 0.0), 0xffff_ffff, Align::Center);
            text::draw(c, card.x + 64.0, card.y + 40.0, t, theme::title(), label());
            for (k, l) in text::wrap(d, theme::body(), card.w - 82.0).iter().take(2).enumerate() {
                text::draw(c, card.x + 64.0, card.y + 66.0 + k as f32 * 21.0, l, theme::body(), label2());
            }
        }
        ui::title_bar(c, r, "Tips", None, &[]);
    }
    fn event(&mut self, _e: &Ev, _r: Rect, _req: &mut Req) -> bool {
        false
    }
}
