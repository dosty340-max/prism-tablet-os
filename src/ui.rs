//! Shared UI kit for apps: glass title bar, buttons, toggles, segmented
//! controls, list rows, sliders — all from the DESIGN.md tokens.
use crate::gfx::{hexa, rgba, Canvas, GlassKind, Paint, Rect};
use crate::text::{self, Align, Style};
use crate::theme::{self, accent, card, fill, label, label2, separator};

pub const BAR_H: f32 = 76.0;

pub fn hit(r: Rect, x: f32, y: f32) -> bool {
    r.contains(x, y)
}

/// Glass title bar across the top of an app rect (status bar lives in its
/// top 24 pt). `left`/`right` are text buttons.
pub fn title_bar(c: &mut Canvas, r: Rect, title: &str, left: Option<&str>, right: &[&str]) {
    let bar = Rect::new(r.x, r.y, r.w, BAR_H);
    c.glass_live(bar.offset(0.0, -40.0).inset_h(-0.0).with_h(BAR_H + 40.0), 0.0, GlassKind::Regular, theme::t().dark, false);
    c.fill_rect(Rect::new(r.x, r.y + BAR_H - 0.5, r.w, 0.5), separator());
    let sty = theme::title();
    text::draw_in(c, Rect::new(r.x, r.y + 24.0, r.w, 52.0), title, sty, label(), Align::Center);
    if let Some(l) = left {
        pill(c, left_button(r, l), l);
    }
    for (b, l) in right_buttons(r, right).iter().zip(right) {
        pill(c, *b, l);
    }
}

fn pill(c: &mut Canvas, b: Rect, l: &str) {
    c.fill_shape(b, b.h / 2.0, &Paint::Solid(if theme::t().dark { hexa(0xffffff, 0.10) } else { hexa(0xffffff, 0.65) }));
    c.stroke_shape(b, b.h / 2.0, if theme::t().dark { hexa(0xffffff, 0.14) } else { hexa(0x000000, 0.06) }, 1);
    text::draw_in(c, b, l, theme::ui(), accent(), Align::Center);
}

pub fn left_button(r: Rect, l: &str) -> Rect {
    let w = text::measure(l, theme::ui()) + 28.0;
    Rect::new(r.x + 16.0, r.y + 34.0, w, 32.0)
}

/// Right-side bar buttons, index 0 is the rightmost.
pub fn right_buttons(r: Rect, labels: &[&str]) -> alloc::vec::Vec<Rect> {
    let mut x = r.right() - 16.0;
    labels
        .iter()
        .map(|l| {
            let w = text::measure(l, theme::ui()) + 28.0;
            x -= w;
            let b = Rect::new(x, r.y + 34.0, w, 32.0);
            x -= 10.0;
            b
        })
        .collect()
}

pub fn button(c: &mut Canvas, b: Rect, l: &str, filled: bool) {
    if filled {
        c.fill_shape(b, 12.0, &Paint::Solid(accent()));
        text::draw_in(c, b, l, theme::ui(), 0xffff_ffff, Align::Center);
    } else {
        c.fill_shape(b, 12.0, &Paint::Solid(fill()));
        text::draw_in(c, b, l, theme::ui(), accent(), Align::Center);
    }
}

/// iOS-style switch, 51×31 pt at (x, y); `on` animates 0..1.
pub fn toggle(c: &mut Canvas, x: f32, y: f32, on: f32) {
    let r = Rect::new(x, y, 51.0, 31.0);
    let off_col = if theme::t().dark { hexa(0x39393d, 1.0) } else { hexa(0xe9e9ea, 1.0) };
    c.fill_shape(r, 15.5, &Paint::Solid(crate::gfx::lerp_color(off_col, accent(), on)));
    let kx = x + 2.0 + on * 20.0;
    c.shadow(Rect::new(kx, y + 2.0, 27.0, 27.0), 13.5, 2.0, 6.0, 0.18);
    c.fill_circle(kx + 13.5, y + 15.5, 13.5, 0xffff_ffff);
}
pub fn toggle_rect(x: f32, y: f32) -> Rect {
    Rect::new(x, y, 51.0, 31.0)
}

pub fn segmented(c: &mut Canvas, r: Rect, items: &[&str], sel: usize) {
    c.fill_shape(r, 9.0, &Paint::Solid(fill()));
    let w = r.w / items.len() as f32;
    let s = Rect::new(r.x + sel as f32 * w + 2.0, r.y + 2.0, w - 4.0, r.h - 4.0);
    c.shadow(s, 7.0, 2.0, 6.0, 0.12);
    c.fill_shape(s, 7.0, &Paint::Solid(if theme::t().dark { hexa(0x636366, 1.0) } else { 0xffff_ffff }));
    for (i, it) in items.iter().enumerate() {
        let cell = Rect::new(r.x + i as f32 * w, r.y, w, r.h);
        text::draw_in(c, cell, it, theme::ui(), label(), Align::Center);
    }
}
pub fn seg_hit(r: Rect, n: usize, x: f32, y: f32) -> Option<usize> {
    if !r.contains(x, y) {
        return None;
    }
    Some((((x - r.x) / (r.w / n as f32)) as usize).min(n - 1))
}

/// Grouped list row inside a card. `pos`: 0 single, 1 first, 2 middle, 3 last.
pub fn row(c: &mut Canvas, r: Rect, title: &str, detail: &str, selected: bool, chevron: bool) {
    if selected {
        c.fill_shape(r.inset(4.0), 10.0, &Paint::Solid(accent()));
    }
    let (tc, dc) = if selected { (0xffff_ffff, hexa(0xffffff, 0.8)) } else { (label(), label2()) };
    text::draw_in(c, Rect::new(r.x + 18.0, r.y, r.w - 36.0, r.h), title, theme::body(), tc, Align::Left);
    let dx = if chevron { 34.0 } else { 18.0 };
    text::draw_in(c, Rect::new(r.x, r.y, r.w - dx, r.h), detail, theme::body(), dc, Align::Right);
    if chevron {
        let (x, y) = (r.right() - 22.0, r.cy());
        let col = if selected { 0xffff_ffff } else { theme::label3() };
        c.vector(Rect::new(x - 6.0, y - 8.0, 12.0, 16.0), |pm, ts| {
            let mut pb = tiny_skia::PathBuilder::new();
            pb.move_to(x - 3.0, y - 6.0);
            pb.line_to(x + 3.0, y);
            pb.line_to(x - 3.0, y + 6.0);
            let p = pb.finish().unwrap();
            pm.stroke_path(&p, &skpaint(col), &tiny_skia::Stroke { width: 2.0, line_cap: tiny_skia::LineCap::Round, line_join: tiny_skia::LineJoin::Round, ..Default::default() }, ts, None);
        });
    }
}

pub fn separator_line(c: &mut Canvas, x: f32, y: f32, w: f32) {
    c.fill_rect(Rect::new(x, y, w, 0.5), separator());
}

pub fn card_bg(c: &mut Canvas, r: Rect, radius: f32) {
    c.fill_shape(r, radius, &Paint::Solid(card()));
}

/// Horizontal slider, value 0..1.
pub fn slider(c: &mut Canvas, r: Rect, v: f32) {
    let track = Rect::new(r.x, r.cy() - 3.0, r.w, 6.0);
    c.fill_shape(track, 3.0, &Paint::Solid(fill()));
    c.fill_shape(Rect::new(r.x, track.y, r.w * v, 6.0), 3.0, &Paint::Solid(accent()));
    let kx = r.x + r.w * v;
    c.shadow(Rect::new(kx - 13.0, r.cy() - 13.0, 26.0, 26.0), 13.0, 2.0, 6.0, 0.2);
    c.fill_circle(kx, r.cy(), 13.0, 0xffff_ffff);
}

pub fn skpaint(c: u32) -> tiny_skia::Paint<'static> {
    let mut p = tiny_skia::Paint::default();
    let a = (c >> 24) as u8;
    // un-premultiply for tiny-skia's colour API
    let un = |v: u32| if a == 0 { 0 } else { ((v & 255) * 255 / a as u32).min(255) as u8 };
    p.set_color_rgba8(un(c >> 16), un(c >> 8), un(c), a);
    p.anti_alias = true;
    p
}

/// Fill a background for an app rect.
pub fn app_bg(c: &mut Canvas, r: Rect) {
    c.fill_rect(r, theme::app_bg());
}

pub fn centered(c: &mut Canvas, r: Rect, s: &str, sty: Style, col: u32) {
    text::draw_in(c, r, s, sty, col, Align::Center);
}

pub fn placeholder_color() -> u32 {
    rgba(128, 128, 128, 0.5)
}

pub trait RectExt {
    fn with_h(&self, h: f32) -> Rect;
    fn with_w(&self, w: f32) -> Rect;
    fn inset_h(&self, d: f32) -> Rect;
}
impl RectExt for Rect {
    fn with_h(&self, h: f32) -> Rect {
        Rect::new(self.x, self.y, self.w, h)
    }
    fn with_w(&self, w: f32) -> Rect {
        Rect::new(self.x, self.y, w, self.h)
    }
    fn inset_h(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y, self.w - 2.0 * d, self.h)
    }
}
