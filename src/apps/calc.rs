//! Calculator and unit Converter.
use super::{body, App, AppId, Req};
use crate::gfx::{hexa, Canvas, Paint, Rect};
use crate::input::{key, Ev};
use crate::text::{self, st, Align, F};
use crate::theme::{self, label, label2};
use crate::ui;
use alloc::format;
use alloc::string::{String, ToString};

pub fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "Error".into();
    }
    if v == libm::trunc(v) && v.abs() < 1e12 {
        return format!("{}", v as i64);
    }
    let mut s = format!("{:.8}", v);
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s.len() > 14 { format!("{:.6e}", v) } else { s }
}

pub struct Calc {
    pub disp: String,
    acc: Option<f64>,
    op: Option<char>,
    fresh: bool,
}

impl Calc {
    pub fn new() -> Calc {
        Calc { disp: "0".into(), acc: None, op: None, fresh: true }
    }
    fn cur(&self) -> f64 {
        self.disp.parse().unwrap_or(0.0)
    }
    fn apply(a: f64, op: char, b: f64) -> f64 {
        match op {
            '+' => a + b,
            '−' => a - b,
            '×' => a * b,
            '÷' => a / b,
            _ => b,
        }
    }
    pub fn press(&mut self, k: &str) {
        match k {
            "AC" => *self = Calc::new(),
            "±" => {
                if self.disp.starts_with('-') {
                    self.disp.remove(0);
                } else if self.disp != "0" {
                    self.disp.insert(0, '-');
                }
            }
            "%" => self.disp = fmt_num(self.cur() / 100.0),
            "." => {
                if self.fresh {
                    self.disp = "0.".into();
                    self.fresh = false;
                } else if !self.disp.contains('.') {
                    self.disp.push('.');
                }
            }
            "+" | "−" | "×" | "÷" => {
                let o = k.chars().next().unwrap();
                if let (Some(a), Some(p), false) = (self.acc, self.op, self.fresh) {
                    let r = Self::apply(a, p, self.cur());
                    self.disp = fmt_num(r);
                    self.acc = Some(r);
                } else if !self.fresh || self.acc.is_none() {
                    self.acc = Some(self.cur());
                }
                self.op = Some(o);
                self.fresh = true;
            }
            "=" => {
                if let (Some(a), Some(p)) = (self.acc, self.op) {
                    self.disp = fmt_num(Self::apply(a, p, self.cur()));
                }
                self.acc = None;
                self.op = None;
                self.fresh = true;
            }
            "⌫" => {
                if !self.fresh {
                    self.disp.pop();
                    if self.disp.is_empty() || self.disp == "-" {
                        self.disp = "0".into();
                    }
                }
            }
            d => {
                if self.fresh || self.disp == "0" || self.disp == "Error" {
                    self.disp = d.into();
                    self.fresh = false;
                } else if self.disp.len() < 14 {
                    self.disp.push_str(d);
                }
            }
        }
    }
}

pub fn selftest() {
    let mut c = Calc::new();
    for k in ["1", "2", "+", "3", "×", "4", "="] {
        c.press(k);
    }
    assert!(c.disp == "60", "calc chain"); // immediate execution: (12+3)×4
    let mut c = Calc::new();
    for k in ["1", "÷", "4", "="] {
        c.press(k);
    }
    assert!(c.disp == "0.25");
    let mut c = Calc::new();
    for k in ["5", "÷", "0", "="] {
        c.press(k);
    }
    assert!(c.disp == "Error");
    assert!(convert(2, 0, 1, 100.0).abs() > 211.9 && convert(2, 0, 1, 100.0) < 212.1); // 100 °C = 212 °F
}

const KEYS: [[&str; 4]; 5] = [["AC", "±", "%", "÷"], ["7", "8", "9", "×"], ["4", "5", "6", "−"], ["1", "2", "3", "+"], ["0", "", ".", "="]];

fn key_rect(pad: Rect, row: usize, col: usize) -> Rect {
    let cw = pad.w / 4.0;
    let ch = pad.h / 5.0;
    let d = (cw.min(ch) - 14.0).max(20.0);
    let cx = pad.x + cw * (col as f32 + 0.5);
    let cy = pad.y + ch * (row as f32 + 0.5);
    if row == 4 && col == 0 {
        Rect::new(cx - d / 2.0, cy - d / 2.0, cw + d, d)
    } else {
        Rect::new(cx - d / 2.0, cy - d / 2.0, d, d)
    }
}

pub struct Calculator {
    c: Calc,
    pressed: Option<(usize, usize)>,
}
impl Calculator {
    pub fn new() -> Calculator {
        Calculator { c: Calc::new(), pressed: None }
    }
    fn pad(r: Rect) -> Rect {
        let b = body(r);
        let w = (b.w - 48.0).min(b.h * 0.72).min(520.0);
        Rect::new(b.cx() - w / 2.0, b.bottom() - w * 1.25 - 24.0, w, w * 1.25)
    }
}

impl App for Calculator {
    fn id(&self) -> AppId {
        AppId::Calculator
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        c.fill_rect(r, 0xff00_0000);
        let pad = Self::pad(r);
        let size = if self.c.disp.len() > 9 { 56.0 } else { 80.0 };
        text::draw_in(c, Rect::new(pad.x, pad.y - 110.0, pad.w - 12.0, 100.0), &self.c.disp, st(F::Thin, size, -0.02), 0xffff_ffff, Align::Right);
        for (ri, row) in KEYS.iter().enumerate() {
            for (ci, k) in row.iter().enumerate() {
                if k.is_empty() {
                    continue;
                }
                let kr = key_rect(pad, ri, ci);
                let op = ci == 3;
                let func = ri == 0 && ci < 3;
                let active = op && self.c.op == k.chars().next() && self.c.fresh;
                let mut col = if active { 0xffff_ffff } else if op { 0xffff_9f0a } else if func { 0xffa5_a5a5 } else { 0xff33_3336 };
                if self.pressed == Some((ri, ci)) {
                    col = crate::gfx::lerp_color(col, 0xffff_ffff, 0.3);
                }
                c.fill_shape(kr, kr.h / 2.0, &Paint::Solid(col));
                let tc = if active { 0xffff_9f0a } else if func { 0xff00_0000 } else { 0xffff_ffff };
                let lr = if ri == 4 && ci == 0 { Rect::new(kr.x, kr.y, kr.h, kr.h) } else { kr };
                text::draw_in(c, lr, k, st(F::Medium, kr.h * 0.38, 0.0), tc, Align::Center);
            }
        }
        ui::title_bar(c, r, "Calculator", None, &[]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        match *e {
            Ev::Key { code, ch, down: true } => {
                let k = match (code, ch) {
                    (key::ENTER, _) | (_, Some('=')) => "=".to_string(),
                    (key::BACKSPACE, _) => "⌫".into(),
                    (key::ESC, _) => return false,
                    (_, Some('*')) => "×".into(),
                    (_, Some('/')) => "÷".into(),
                    (_, Some('-')) => "−".into(),
                    (_, Some('c')) => "AC".into(),
                    (_, Some(c)) if c.is_ascii_digit() || c == '.' || c == '+' || c == '%' => c.to_string(),
                    _ => return false,
                };
                self.c.press(&k);
                true
            }
            Ev::Down(x, y) => {
                let pad = Self::pad(r);
                for (ri, row) in KEYS.iter().enumerate() {
                    for (ci, k) in row.iter().enumerate() {
                        if !k.is_empty() && key_rect(pad, ri, ci).contains(x, y) {
                            self.c.press(k);
                            self.pressed = Some((ri, ci));
                            return true;
                        }
                    }
                }
                false
            }
            Ev::Up(..) => self.pressed.take().is_some(),
            _ => false,
        }
    }
}

// ------------------------------------------------------------------ converter
const CATS: [&str; 4] = ["Length", "Mass", "Temperature", "Data"];
const UNITS: [&[(&str, f64)]; 4] = [
    &[("m", 1.0), ("km", 1000.0), ("cm", 0.01), ("mi", 1609.344), ("ft", 0.3048), ("in", 0.0254)],
    &[("kg", 1.0), ("g", 0.001), ("lb", 0.45359237), ("oz", 0.028349523)],
    &[("°C", 0.0), ("°F", 0.0), ("K", 0.0)],
    &[("B", 1.0), ("KiB", 1024.0), ("MiB", 1048576.0), ("GiB", 1073741824.0), ("bit", 0.125)],
];

pub fn convert(cat: usize, from: usize, to: usize, v: f64) -> f64 {
    if cat == 2 {
        let c = match from {
            0 => v,
            1 => (v - 32.0) * 5.0 / 9.0,
            _ => v - 273.15,
        };
        return match to {
            0 => c,
            1 => c * 9.0 / 5.0 + 32.0,
            _ => c + 273.15,
        };
    }
    v * UNITS[cat][from].1 / UNITS[cat][to].1
}

pub struct Converter {
    cat: usize,
    from: usize,
    to: usize,
    input: String,
}
impl Converter {
    pub fn new() -> Converter {
        Converter { cat: 0, from: 1, to: 3, input: "42".into() }
    }
    fn layout(r: Rect) -> (Rect, Rect, Rect, Rect, Rect) {
        let b = body(r);
        let w = (b.w - 48.0).min(560.0);
        let x = b.cx() - w / 2.0;
        let seg = Rect::new(x, b.y + 24.0, w, 36.0);
        let from = Rect::new(x, b.y + 80.0, w, 96.0);
        let to = Rect::new(x, b.y + 188.0, w, 96.0);
        let pad = Rect::new(x, b.y + 300.0, w, (b.bottom() - b.y - 320.0).min(w * 0.75));
        let swap = Rect::new(from.right() - 60.0, from.bottom() - 10.0, 44.0, 32.0);
        (seg, from, to, pad, swap)
    }
    fn keypress(&mut self, k: &str) {
        match k {
            "⌫" => {
                self.input.pop();
            }
            "C" => self.input.clear(),
            "." if self.input.contains('.') => {}
            "±" => {
                if self.input.starts_with('-') {
                    self.input.remove(0);
                } else {
                    self.input.insert(0, '-');
                }
            }
            d if self.input.len() < 12 => self.input.push_str(d),
            _ => {}
        }
    }
}
const PAD: [[&str; 4]; 3] = [["7", "8", "9", "⌫"], ["4", "5", "6", "C"], ["1", "2", "3", "±"]];
const PAD2: [&str; 2] = ["0", "."];

impl App for Converter {
    fn id(&self) -> AppId {
        AppId::Converter
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let (seg, from, to, pad, _swap) = Self::layout(r);
        ui::segmented(c, seg, &CATS, self.cat);
        let v: f64 = self.input.parse().unwrap_or(0.0);
        let units = UNITS[self.cat];
        for (rr, lab, val, u) in [(from, "From", if self.input.is_empty() { "0".into() } else { self.input.clone() }, self.from), (to, "To", fmt_num(convert(self.cat, self.from, self.to, v)), self.to)] {
            ui::card_bg(c, rr, 18.0);
            text::draw(c, rr.x + 20.0, rr.y + 28.0, lab, theme::caption(), label2());
            text::draw(c, rr.x + 20.0, rr.y + 74.0, &val, st(F::Semibold, 34.0, -0.01), label());
            let ub = Rect::new(rr.right() - 100.0, rr.y + 16.0, 84.0, 34.0);
            c.fill_shape(ub, 17.0, &Paint::Solid(theme::accent()));
            text::draw_in(c, ub, units[u].0, theme::ui(), 0xffff_ffff, Align::Center);
        }
        text::draw_in(c, Rect::new(to.x, to.bottom() + 2.0, to.w, 16.0), "tap a unit to change it", theme::caption(), label2(), Align::Center);
        let cw = pad.w / 4.0;
        let ch = pad.h / 4.0;
        for (ri, row) in PAD.iter().enumerate() {
            for (ci, k) in row.iter().enumerate() {
                let kr = Rect::new(pad.x + ci as f32 * cw + 5.0, pad.y + ri as f32 * ch + 5.0, cw - 10.0, ch - 10.0);
                c.fill_shape(kr, 14.0, &Paint::Solid(if ci == 3 { theme::fill() } else { theme::card() }));
                text::draw_in(c, kr, k, st(F::Medium, 22.0, 0.0), label(), Align::Center);
            }
        }
        for (ci, k) in PAD2.iter().enumerate() {
            let kr = Rect::new(pad.x + ci as f32 * cw * 2.0 + 5.0, pad.y + 3.0 * ch + 5.0, cw * 2.0 - 10.0, ch - 10.0);
            c.fill_shape(kr, 14.0, &Paint::Solid(theme::card()));
            text::draw_in(c, kr, k, st(F::Medium, 22.0, 0.0), label(), Align::Center);
        }
        let _ = hexa(0, 0.0);
        ui::title_bar(c, r, "Converter", None, &["Swap"]);
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        if let Ev::Key { code, ch, down: true } = *e {
            match (code, ch) {
                (key::BACKSPACE, _) => self.keypress("⌫"),
                (_, Some(c)) if c.is_ascii_digit() || c == '.' => self.keypress(&c.to_string()),
                _ => return false,
            }
            return true;
        }
        let Ev::Down(x, y) = *e else { return false };
        let (seg, from, to, pad, _) = Self::layout(r);
        if ui::right_buttons(r, &["Swap"])[0].contains(x, y) {
            core::mem::swap(&mut self.from, &mut self.to);
            return true;
        }
        if let Some(i) = ui::seg_hit(seg, 4, x, y) {
            self.cat = i;
            self.from = 0;
            self.to = 1.min(UNITS[i].len() - 1);
            return true;
        }
        let n = UNITS[self.cat].len();
        if from.contains(x, y) {
            self.from = (self.from + 1) % n;
            return true;
        }
        if to.contains(x, y) {
            self.to = (self.to + 1) % n;
            return true;
        }
        if pad.contains(x, y) {
            let ci = ((x - pad.x) / (pad.w / 4.0)) as usize;
            let ri = ((y - pad.y) / (pad.h / 4.0)) as usize;
            let k = if ri < 3 { PAD[ri][ci.min(3)] } else { PAD2[(ci / 2).min(1)] };
            self.keypress(k);
            return true;
        }
        false
    }
}
