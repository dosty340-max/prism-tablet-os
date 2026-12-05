//! Drawing for the system surfaces: status bar, lock screen, home widgets,
//! icon grid, dock, Control Center tiles, notification cards, boot logo.
use crate::apps::{AppId, ALL};
use crate::compositor::WALL;
use crate::data::{self, Notif};
use crate::gfx::{hexa, rgba, Backdrop, Canvas, GlassKind, Image, Paint, Rect, Shape};
use crate::icons;
use crate::text::{self, st, Align, F};
use crate::theme::{self, accent, label, label2, ACCENTS};
use crate::time;
use crate::ui::skpaint;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use tiny_skia::{FillRule, LineCap, LineJoin, PathBuilder, Stroke};

pub const DOCK: [AppId; 8] = [AppId::Settings, AppId::Notes, AppId::Sketch, AppId::Photos, AppId::Files, AppId::Calculator, AppId::Clock, AppId::Terminal];
pub const PAGES: usize = 2;
pub const ICON: f32 = 64.0;
pub const DOCK_ICON: f32 = 58.0;

pub fn page_apps(p: usize) -> &'static [AppId] {
    if p == 0 { &ALL[..12] } else { &ALL[12..] }
}

/// Icon rect for grid slot `i` on page `p` at scroll `page` (fractional).
pub fn grid_icon(p: usize, i: usize, page: f32) -> Rect {
    let cw = 880.0 / 6.0;
    let x = 372.0 + (i % 6) as f32 * cw + (cw - ICON) / 2.0 + (p as f32 - page) * 1280.0;
    let y = 60.0 + (i / 6) as f32 * 147.0;
    Rect::new(x, y, ICON, ICON)
}

pub fn widget_rects(p: usize, page: f32) -> Vec<Rect> {
    let dx = (p as f32 - page) * 1280.0;
    let x = 28.0 + dx;
    if p == 0 {
        alloc::vec![
            Rect::new(x, 44.0, 300.0, 136.0),
            Rect::new(x, 194.0, 300.0, 176.0),
            Rect::new(x, 384.0, 300.0, 128.0),
            Rect::new(x, 526.0, 143.0, 140.0),
            Rect::new(x + 157.0, 526.0, 143.0, 140.0),
        ]
    } else {
        alloc::vec![Rect::new(x, 44.0, 300.0, 196.0), Rect::new(x, 254.0, 300.0, 216.0), Rect::new(x, 484.0, 300.0, 182.0)]
    }
}

// ------------------------------------------------------------------ dock
pub struct DockItem {
    pub r: Rect,
    pub id: AppId,
}

pub fn dock_layout(recents: &[AppId], y_off: f32) -> (Rect, Vec<DockItem>, f32) {
    let (pad, gap) = (13.0, 14.0);
    let n = DOCK.len() + recents.len();
    let div = if recents.is_empty() { 0.0 } else { gap + 1.0 };
    let w = pad * 2.0 + n as f32 * DOCK_ICON + (n - 1) as f32 * gap + div;
    let r = Rect::new((1280.0 - w) / 2.0, 800.0 - 12.0 - 84.0 + y_off, w, 84.0);
    let mut items = Vec::new();
    let mut x = r.x + pad;
    let mut div_x = 0.0;
    for (i, id) in DOCK.iter().chain(recents.iter()).enumerate() {
        if i == DOCK.len() && !recents.is_empty() {
            div_x = x + 0.5 - gap / 2.0 + (gap + 1.0) / 2.0 - 0.5;
            x += div;
        }
        items.push(DockItem { r: Rect::new(x, r.y + 13.0, DOCK_ICON, DOCK_ICON), id: *id });
        x += DOCK_ICON + gap;
    }
    (r, items, div_x)
}

pub fn draw_icon(c: &mut Canvas, id: AppId, r: Rect, scale: f32, dim: f32) {
    let s = r.scale_about_center(scale);
    let base = (r.w * 2.0) as usize;
    if (scale - 1.0).abs() < 0.002 {
        let img = icons::get(id, base);
        c.blit(img, (r.x * 2.0) as i32, (r.y * 2.0) as i32, 255);
    } else {
        let img = icons::get(id, (base as f32 * 1.25) as usize);
        c.blit_scaled(img, s.px(), 255, None);
    }
    if dim > 0.0 {
        c.fill_shape(s, s.w * 0.22, &Paint::Solid(rgba(0, 0, 0, dim)));
    }
}

pub fn icon_label(c: &mut Canvas, id: AppId, r: Rect) {
    let lr = Rect::new(r.cx() - 60.0, r.bottom() + 7.0, 120.0, 14.0);
    let w = text::measure(id.name(), theme::ICON_LABEL);
    text::draw_shadowed(c, lr.cx() - w / 2.0, lr.cy() + 4.2, id.name(), theme::ICON_LABEL, 0xffff_ffff);
}

// ------------------------------------------------------------------ status bar
pub fn hm(t: &time::DateTime) -> String {
    format!("{}:{:02}", t.hour, t.min)
}

pub fn status_bar(c: &mut Canvas, on_wallpaper: bool, cpu: f32) {
    let col = if on_wallpaper { 0xffff_ffff } else { label() };
    let now = time::now();
    let sty = st(F::Semibold, 14.0, 0.0);
    let draw = |c: &mut Canvas, x: f32, s: &str, sty, col| if on_wallpaper { text::draw_shadowed(c, x, 17.0, s, sty, col) } else { text::draw(c, x, 17.0, s, sty, col) };
    let w = draw(c, 20.0, &hm(&now), sty, col);
    let date = format!("{} {} {}", &time::WDAYS[now.wday as usize][..3], &time::MONTHS[now.month as usize - 1][..3], now.day);
    draw(c, 20.0 + w + 8.0, &date, st(F::Medium, 14.0, 0.0), col);
    // right side: CPU dot, battery (plugged in)
    let mut x = 1260.0;
    let ac = "AC";
    x -= text::measure(ac, sty);
    draw(c, x, ac, sty, col);
    x -= 34.0;
    battery(c, x, 6.0, col);
    let pct = format!("{:.0}%", cpu * 100.0);
    let pw = text::measure(&pct, st(F::Medium, 13.0, 0.0));
    x -= 12.0 + pw;
    draw(c, x, &pct, st(F::Medium, 13.0, 0.0), col);
    let dot = if cpu < 0.3 { 0xff30_d158 } else if cpu < 0.7 { 0xffff_d60a } else { 0xffff_453a };
    c.fill_circle(x - 9.0, 12.0, 4.0, dot);
}

fn battery(c: &mut Canvas, x: f32, y: f32, col: u32) {
    let body = Rect::new(x, y, 25.0, 12.0);
    c.stroke_shape(body, 3.5, crate::gfx::with_alpha(col, 0.45), 2);
    c.fill_shape(Rect::new(x + 2.0, y + 2.0, 21.0, 8.0), 2.0, &Paint::Solid(col));
    c.fill_shape(Rect::new(x + 26.0, y + 4.0, 2.0, 4.0), 1.0, &Paint::Solid(crate::gfx::with_alpha(col, 0.45)));
    // charging bolt cut-out
    let inv = if (col & 0xff) > 128 { 0xff00_0000 } else { 0xffff_ffff };
    c.vector(body, |pm, ts| {
        let mut pb = PathBuilder::new();
        pb.move_to(x + 13.5, y + 1.5);
        pb.line_to(x + 9.0, y + 6.8);
        pb.line_to(x + 12.2, y + 6.8);
        pb.line_to(x + 11.0, y + 10.5);
        pb.line_to(x + 15.8, y + 5.2);
        pb.line_to(x + 12.6, y + 5.2);
        pb.close();
        pm.fill_path(&pb.finish().unwrap(), &skpaint(inv), FillRule::Winding, ts, None);
    });
}

// ------------------------------------------------------------------ glass helpers
pub fn wall_glass(c: &mut Canvas, r: Rect, radius: f32, kind: GlassKind) {
    let w = WALL.get();
    c.glass(r, radius, kind, theme::t().dark, &Backdrop::Full(&w.blur), true);
}

fn wtext() -> u32 {
    if theme::t().dark { 0xffff_ffff } else { 0xff1c_1c1e }
}
fn wtext2() -> u32 {
    if theme::t().dark { hexa(0xffffff, 0.62) } else { hexa(0x1c1c1e, 0.58) }
}

// ------------------------------------------------------------------ widgets
pub fn draw_widgets(c: &mut Canvas, page: f32) {
    for p in 0..PAGES {
        let rs = widget_rects(p, page);
        if rs[0].right() < -50.0 || rs[0].x > 1330.0 {
            continue;
        }
        if p == 0 {
            clock_widget(c, rs[0]);
            calendar_widget(c, rs[1]);
            sysmon_widget(c, rs[2]);
            notes_widget(c, rs[3]);
            photo_widget(c, rs[4]);
        } else {
            world_widget(c, rs[0]);
            reminders_widget(c, rs[1]);
            device_widget(c, rs[2]);
        }
    }
}

fn clock_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    let now = time::now();
    text::draw(c, r.x + 22.0, r.y + 72.0, &hm(&now), theme::WIDGET_CLOCK, wtext());
    let date = format!("{}, {} {}", time::WDAYS[now.wday as usize], time::MONTHS[now.month as usize - 1], now.day);
    text::draw(c, r.x + 24.0, r.y + 100.0, &date, st(F::Semibold, 15.0, -0.002), wtext());
    let up = crate::arch::uptime_us() / 1_000_000;
    let s = format!("Up {}h {:02}m · RTC local time", up / 3600, up / 60 % 60);
    text::draw(c, r.x + 24.0, r.y + 120.0, &s, theme::caption(), wtext2());
}

pub fn month_grid(c: &mut Canvas, r: Rect, y: i32, m: u32, today: Option<u32>, col: u32, col2: u32, cell_h: f32) {
    let cw = r.w / 7.0;
    // type scales with the cell (widget 11.5 pt … full-screen app ~19 pt)
    let fs = (cell_h * 0.24).clamp(11.5, 19.0);
    for (i, d) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
        text::draw_in(c, Rect::new(r.x + i as f32 * cw, r.y, cw, 14.0), d, st(F::Semibold, (fs * 0.85).max(10.5), 0.02), col2, Align::Center);
    }
    let first = time::first_wday(y, m);
    let n = time::days_in_month(y, m);
    for day in 1..=n {
        let idx = first + day - 1;
        let cell = Rect::new(r.x + (idx % 7) as f32 * cw, r.y + 16.0 + (idx / 7) as f32 * cell_h, cw, cell_h);
        let s = format!("{}", day);
        if Some(day) == today {
            let rr = (cell_h * 0.46).min(cw * 0.46).min(fs * 1.25);
            c.fill_circle(cell.cx(), cell.cy(), rr, accent());
            text::draw_in(c, cell, &s, st(F::Bold, fs, 0.0), 0xffff_ffff, Align::Center);
        } else {
            text::draw_in(c, cell, &s, st(F::Medium, fs, 0.0), col, Align::Center);
        }
    }
}

fn calendar_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    let now = time::now();
    text::draw(c, r.x + 20.0, r.y + 28.0, &time::MONTHS[now.month as usize - 1].to_uppercase(), st(F::Bold, 12.5, 0.04), accent());
    let yw = text::measure(&format!("{}", now.year), st(F::Semibold, 12.5, 0.02));
    text::draw(c, r.right() - 20.0 - yw, r.y + 28.0, &format!("{}", now.year), st(F::Semibold, 12.5, 0.02), wtext2());
    month_grid(c, Rect::new(r.x + 12.0, r.y + 40.0, r.w - 24.0, 130.0), now.year, now.month, Some(now.day), wtext(), wtext2(), 19.5);
}

pub fn sparkline(c: &mut Canvas, r: Rect, vals: &[f32], col: u32) {
    if vals.len() < 2 {
        return;
    }
    let n = vals.len();
    c.vector(r, |pm, ts| {
        let mut line = PathBuilder::new();
        let mut area = PathBuilder::new();
        area.move_to(r.x, r.bottom());
        for (i, v) in vals.iter().enumerate() {
            let x = r.x + r.w * i as f32 / (n - 1) as f32;
            let y = r.bottom() - v.clamp(0.0, 1.0) * r.h;
            if i == 0 {
                line.move_to(x, y)
            } else {
                line.line_to(x, y)
            }
            area.line_to(x, y);
        }
        area.line_to(r.right(), r.bottom());
        area.close();
        let mut fill = skpaint(col);
        let (cr, cg, cb) = ((col >> 16) as u8, (col >> 8) as u8, col as u8);
        fill.shader = tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(0.0, r.y),
            tiny_skia::Point::from_xy(0.0, r.bottom()),
            alloc::vec![tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(cr, cg, cb, 110)), tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(cr, cg, cb, 0))],
            tiny_skia::SpreadMode::Pad,
            tiny_skia::Transform::identity(),
        )
        .unwrap();
        pm.fill_path(&area.finish().unwrap(), &fill, FillRule::Winding, ts, None);
        pm.stroke_path(&line.finish().unwrap(), &skpaint(col), &Stroke { width: 1.8, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }, ts, None);
    });
}

fn sysmon_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    let sys = &data::d().sys;
    let m = crate::mem::stats();
    let mem = m.heap_used as f32 / m.heap_total as f32;
    let cpu: Vec<f32> = sys.cpu_hist.iter().copied().collect();
    let memh: Vec<f32> = sys.mem_hist.iter().copied().collect();
    let half = (r.w - 52.0) / 2.0;
    for (i, (name, val, hist, col)) in [("CPU", sys.cpu, &cpu, 0xff30_d158u32), ("Memory", mem, &memh, 0xff0a_84ff)].iter().enumerate() {
        let x = r.x + 20.0 + i as f32 * (half + 12.0);
        text::draw(c, x, r.y + 28.0, name, st(F::Semibold, 12.5, 0.02), wtext2());
        text::draw(c, x, r.y + 56.0, &format!("{:.0}%", val * 100.0), st(F::Semibold, 24.0, -0.01), wtext());
        sparkline(c, Rect::new(x, r.y + 66.0, half, 44.0), hist, *col);
    }
    let _ = m;
}

fn notes_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    c.fill_circle(r.x + 24.0, r.y + 23.0, 5.0, 0xffff_c400);
    text::draw(c, r.x + 35.0, r.y + 28.0, "Notes", st(F::Semibold, 12.5, 0.02), wtext2());
    if let Some(n) = data::d().notes.first() {
        text::draw(c, r.x + 18.0, r.y + 52.0, &ellipsize(&n.title, st(F::Semibold, 14.0, 0.0), r.w - 34.0), st(F::Semibold, 14.0, 0.0), wtext());
        for (i, l) in text::wrap(&n.body, st(F::Regular, 12.0, 0.0), r.w - 34.0).iter().take(4).enumerate() {
            text::draw(c, r.x + 18.0, r.y + 72.0 + i as f32 * 16.0, l, st(F::Regular, 12.0, 0.0), wtext2());
        }
    }
}

pub fn ellipsize(s: &str, sty: text::Style, w: f32) -> String {
    if text::measure(s, sty) <= w {
        return s.into();
    }
    let mut out: String = s.into();
    while !out.is_empty() && text::measure(&format!("{}…", out), sty) > w {
        out.pop();
    }
    format!("{}…", out.trim_end())
}

fn photo_widget(c: &mut Canvas, r: Rect) {
    let d = data::d();
    let Some(p) = d.photos.get(d.photo_of_day) else { return };
    c.shadow(r, 28.0, 12.0, 40.0, 0.25);
    // cover-fit crop of the photo into the widget
    let img = &p.img;
    let scale = (r.w * 2.0 / img.w as f32).max(r.h * 2.0 / img.h as f32);
    let dw = img.w as f32 * scale / 2.0;
    let dh = img.h as f32 * scale / 2.0;
    let dst = Rect::new(r.cx() - dw / 2.0, r.cy() - dh / 2.0, dw, dh);
    c.blit_scaled(img, dst.px(), 255, Some(Shape::new(r, 28.0)));
    // bottom scrim for legibility
    let scrim = Rect::new(r.x, r.bottom() - 46.0, r.w, 46.0);
    let old = c.set_clip(c.clip.intersect(&scrim.px()));
    c.fill_shape(r, 28.0, &Paint::Linear(0, rgba(0, 0, 0, 0.45), 0.0, scrim.y, 0.0, scrim.bottom()));
    c.set_clip(old);
    text::draw(c, r.x + 16.0, r.bottom() - 28.0, "PHOTO OF THE DAY", st(F::Bold, 9.0, 0.06), hexa(0xffffff, 0.8));
    text::draw(c, r.x + 16.0, r.bottom() - 13.0, &capitalize(p.name), st(F::Semibold, 13.0, 0.0), 0xffff_ffff);
    c.stroke_shape(r, 28.0, hexa(0xffffff, 0.30), 1);
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

pub const CITIES: [(&str, i32); 4] = [("London", 0), ("New York", -5), ("Tokyo", 9), ("Sydney", 11)];

pub fn city_time(off: i32) -> time::DateTime {
    let local = time::epoch_now() as i64;
    time::from_epoch(local - theme::t().tz as i64 * 3600 + off as i64 * 3600)
}

fn world_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    text::draw(c, r.x + 20.0, r.y + 28.0, "WORLD CLOCK", st(F::Bold, 12.0, 0.04), accent());
    for (i, (city, off)) in CITIES.iter().enumerate() {
        let y = r.y + 44.0 + i as f32 * 36.0;
        let t = city_time(*off);
        text::draw(c, r.x + 20.0, y + 22.0, city, st(F::Semibold, 15.0, 0.0), wtext());
        let diff = off - theme::t().tz;
        text::draw(c, r.x + 20.0, y + 36.0 - 0.5, &format!("{:+}h", diff), theme::caption(), wtext2());
        let s = hm(&t);
        text::draw_in(c, Rect::new(r.x, y, r.w - 20.0, 36.0), &s, st(F::Thin, 26.0, -0.01), wtext(), Align::Right);
    }
}

fn reminders_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    let d = data::d();
    let open = d.reminders.iter().filter(|x| !x.1).count();
    text::draw(c, r.x + 20.0, r.y + 28.0, "REMINDERS", st(F::Bold, 12.0, 0.04), 0xff7c_8cff);
    text::draw_in(c, Rect::new(r.x, r.y + 12.0, r.w - 20.0, 20.0), &format!("{}", open), st(F::Bold, 20.0, 0.0), wtext(), Align::Right);
    for (i, (t, done)) in d.reminders.iter().take(5).enumerate() {
        let y = r.y + 44.0 + i as f32 * 33.0;
        if *done {
            c.fill_circle(r.x + 30.0, y + 16.0, 8.0, 0xff7c_8cff);
        } else {
            c.stroke_shape(Rect::new(r.x + 22.0, y + 8.0, 16.0, 16.0), 8.0, wtext2(), 3);
        }
        text::draw(c, r.x + 48.0, y + 21.0, t, st(F::Medium, 14.0, 0.0), if *done { wtext2() } else { wtext() });
    }
}

fn device_widget(c: &mut Canvas, r: Rect) {
    wall_glass(c, r, 28.0, GlassKind::Regular);
    let m = crate::mem::stats();
    text::draw(c, r.x + 20.0, r.y + 28.0, "THIS DEVICE", st(F::Bold, 12.0, 0.04), accent());
    let up = crate::arch::uptime_us() / 1_000_000;
    let rows = [
        ("System", String::from("Prism 0.1 · aarch64")),
        ("Memory", format!("{} MiB", m.ram_total >> 20)),
        ("Display", String::from("2560 × 1600 @2x")),
        ("Uptime", format!("{}:{:02}:{:02}", up / 3600, up / 60 % 60, up % 60)),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = r.y + 40.0 + i as f32 * 33.0;
        text::draw(c, r.x + 20.0, y + 22.0, k, st(F::Medium, 13.5, 0.0), wtext2());
        text::draw_in(c, Rect::new(r.x, y, r.w - 20.0, 33.0), v, st(F::Semibold, 13.5, 0.0), wtext(), Align::Right);
    }
}

// ------------------------------------------------------------------ notifications
pub fn ago(epoch: u64) -> String {
    let d = time::epoch_now().saturating_sub(epoch);
    if d < 60 { "now".into() } else if d < 3600 { format!("{}m ago", d / 60) } else { format!("{}h ago", d / 3600) }
}

/// Glass notification card. `live` selects the backdrop source.
pub fn notif_card(c: &mut Canvas, r: Rect, n: &Notif, live: bool) {
    let dark = theme::t().dark;
    if live {
        c.glass_live(r, 22.0, GlassKind::Thick, dark, true);
    } else {
        let w = WALL.get();
        c.glass(r, 22.0, GlassKind::Thick, dark, &Backdrop::Full(&w.blur), true);
    }
    let (t1, t2) = if dark || !live { (wtext(), wtext2()) } else { (label(), label2()) };
    let img = icons::get(n.app, 56);
    c.blit(img, ((r.x + 14.0) * 2.0) as i32, ((r.y + 14.0) * 2.0) as i32, 255);
    text::draw(c, r.x + 52.0, r.y + 28.0, &n.app.name().to_uppercase(), st(F::Semibold, 11.0, 0.04), t2);
    let a = ago(n.epoch);
    text::draw_in(c, Rect::new(r.x, r.y + 16.0, r.w - 16.0, 16.0), &a, theme::caption(), t2, Align::Right);
    text::draw(c, r.x + 52.0, r.y + 50.0, &ellipsize(&n.title, st(F::Semibold, 15.0, 0.0), r.w - 70.0), st(F::Semibold, 15.0, 0.0), t1);
    text::draw(c, r.x + 52.0, r.y + 70.0, &ellipsize(&n.body, st(F::Regular, 14.0, 0.0), r.w - 70.0), st(F::Regular, 14.0, 0.0), t1);
}

// ------------------------------------------------------------------ lock screen
pub fn lock_screen(c: &mut Canvas, off: f32, notifs: &[Notif]) {
    let now = time::now();
    let date = format!("{}, {} {}", time::WDAYS[now.wday as usize], time::MONTHS[now.month as usize - 1], now.day);
    let y = -off;
    text::draw_in(c, Rect::new(0.0, 96.0 + y, 1280.0, 30.0), "", theme::title(), 0, Align::Center);
    let dw = text::measure(&date, st(F::Semibold, 21.0, -0.005));
    text::draw_shadowed(c, 640.0 - dw / 2.0, 122.0 + y, &date, st(F::Semibold, 21.0, -0.005), 0xffff_ffff);
    let t = hm(&now);
    let tw = text::measure(&t, theme::LOCK_CLOCK);
    text::draw_shadowed(c, 640.0 - tw / 2.0, 240.0 + y, &t, theme::LOCK_CLOCK, 0xffff_ffff);
    // notification stack: up to 3, peeking
    let n = notifs.len().min(3);
    for i in (0..n).rev() {
        let w = 460.0 - i as f32 * 24.0;
        let r = Rect::new(640.0 - w / 2.0, 330.0 + y + i as f32 * 12.0, w, 92.0);
        if i == 0 {
            notif_card(c, r, &notifs[0], false);
        } else {
            wall_glass(c, r, 22.0, GlassKind::Regular);
        }
    }
    if notifs.len() > 1 {
        let more = format!("{} more notification{}", notifs.len() - 1, if notifs.len() > 2 { "s" } else { "" });
        let mw = text::measure(&more, theme::caption());
        text::draw_shadowed(c, 640.0 - mw / 2.0, 330.0 + y + 92.0 + 26.0 + 12.0, &more, theme::caption(), hexa(0xffffff, 0.8));
    }
    let hint = "Swipe up to unlock";
    let hw = text::measure(hint, st(F::Semibold, 14.0, 0.01));
    text::draw_shadowed(c, 640.0 - hw / 2.0, 762.0 + y * 0.6, hint, st(F::Semibold, 14.0, 0.01), hexa(0xffffff, 0.9));
    home_indicator(c, 0xffff_ffff, y * 0.6);
}

pub fn home_indicator(c: &mut Canvas, col: u32, dy: f32) {
    let r = Rect::new(640.0 - 70.0, 787.0 + dy, 140.0, 5.0);
    c.shadow(r, 2.5, 0.0, 6.0, 0.25);
    c.fill_shape(r, 2.5, &Paint::Solid(col));
}

// ------------------------------------------------------------------ control center
pub struct Tile {
    pub r: Rect,
    pub kind: TileKind,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TileKind {
    Conn,
    Dark,
    Fps,
    Brightness,
    Accent,
    Wallpaper,
    Lock,
    App(AppId),
}

pub fn cc_tiles(dy: f32) -> Vec<Tile> {
    let (u, g, x0, y0) = (72.0, 14.0, 926.0, 56.0 + dy);
    let cell = |cx: f32, cy: f32, w: f32, h: f32| Rect::new(x0 + cx * (u + g), y0 + cy, w * u + (w - 1.0) * g, h);
    let mut v = alloc::vec![
        Tile { r: cell(0.0, 0.0, 2.0, 2.0 * u + g), kind: TileKind::Conn },
        Tile { r: cell(2.0, 0.0, 1.0, u), kind: TileKind::Dark },
        Tile { r: cell(3.0, 0.0, 1.0, u), kind: TileKind::Fps },
        Tile { r: cell(2.0, u + g, 2.0, u), kind: TileKind::Brightness },
        Tile { r: cell(0.0, 2.0 * (u + g), 4.0, 64.0), kind: TileKind::Accent },
        Tile { r: cell(0.0, 2.0 * (u + g) + 64.0 + g, 4.0, 116.0), kind: TileKind::Wallpaper },
    ];
    let ry = 2.0 * (u + g) + 64.0 + g + 116.0 + g;
    for (i, k) in [TileKind::Lock, TileKind::App(AppId::Notes), TileKind::App(AppId::Clock), TileKind::App(AppId::Calculator)].iter().enumerate() {
        v.push(Tile { r: cell(i as f32, ry, 1.0, u), kind: *k });
    }
    v
}

pub fn accent_dot(t: &Tile, i: usize) -> Rect {
    let n = ACCENTS.len() as f32;
    let step = (t.r.w - 40.0) / n;
    Rect::new(t.r.x + 20.0 + i as f32 * step + (step - 30.0) / 2.0, t.r.cy() - 15.0, 30.0, 30.0)
}
pub fn wallpaper_thumb(t: &Tile, i: usize) -> Rect {
    let w = (t.r.w - 16.0 * 4.0) / 3.0;
    Rect::new(t.r.x + 16.0 + i as f32 * (w + 16.0), t.r.y + 14.0, w, 64.0)
}

pub fn draw_tile(c: &mut Canvas, t: &Tile, thumbs: &[Image]) {
    let th = theme::t();
    let dark = th.dark;
    let on = match t.kind {
        TileKind::Dark => th.dark,
        TileKind::Fps => th.fps,
        _ => false,
    };
    c.glass_live(t.r, 22.0, GlassKind::Thick, dark, true);
    if on {
        c.fill_shape(t.r, 22.0, &Paint::Solid(crate::gfx::with_alpha(accent(), 0.92)));
    }
    let fg = if on || dark { 0xffff_ffff } else { 0xff1c_1c1e };
    let fg2 = if on || dark { hexa(0xffffff, 0.65) } else { hexa(0x1c1c1e, 0.55) };
    let r = t.r;
    match t.kind {
        TileKind::Conn => {
            for (i, (name, glyph)) in [("Wi-Fi", 0), ("Bluetooth", 1)].iter().enumerate() {
                let y = r.y + 20.0 + i as f32 * 66.0;
                c.fill_circle(r.x + 38.0, y + 22.0, 20.0, if dark { hexa(0xffffff, 0.16) } else { hexa(0x000000, 0.10) });
                conn_glyph(c, r.x + 38.0, y + 22.0, *glyph, fg2);
                text::draw(c, r.x + 66.0, y + 18.0, name, st(F::Semibold, 13.5, 0.0), fg);
                text::draw(c, r.x + 66.0, y + 35.0, "Not available", theme::caption(), fg2);
            }
        }
        TileKind::Dark => {
            c.fill_circle(r.cx(), r.y + 28.0, 11.0, fg);
            c.fill_circle(r.cx() + 6.0, r.y + 23.0, 9.5, if on { accent() } else { 0 });
            if !on {
                // crescent: punch with the tile tint approximated by drawing glass colour
                c.fill_circle(r.cx() + 6.0, r.y + 23.0, 9.5, if dark { 0xff3a_3a46 } else { 0xffe4_e4ee });
            }
            text::draw_in(c, Rect::new(r.x, r.y + 44.0, r.w, 20.0), "Dark", st(F::Semibold, 12.0, 0.0), fg, Align::Center);
        }
        TileKind::Fps => {
            text::draw_in(c, Rect::new(r.x, r.y + 14.0, r.w, 28.0), "60", st(F::Bold, 20.0, -0.02), fg, Align::Center);
            text::draw_in(c, Rect::new(r.x, r.y + 44.0, r.w, 20.0), "FPS", st(F::Semibold, 12.0, 0.0), fg, Align::Center);
        }
        TileKind::Brightness => {
            let v = th.brightness;
            let fill = Rect::new(r.x, r.y, r.w * v, r.h);
            let old = c.set_clip(c.clip.intersect(&fill.px()));
            c.fill_shape(r, 22.0, &Paint::Solid(hexa(0xffffff, 0.85)));
            c.set_clip(old);
            sun(c, r.x + 30.0, r.cy(), if v > 0.2 { 0xff1c_1c1e } else { fg });
            text::draw(c, r.x + 54.0, r.cy() + 5.0, &format!("Brightness {:.0}%", v * 100.0), st(F::Semibold, 13.0, 0.0), if v > 0.6 { 0xff1c_1c1e } else { fg });
        }
        TileKind::Accent => {
            for (i, (col, _)) in ACCENTS.iter().enumerate() {
                let d = accent_dot(t, i);
                c.fill_circle(d.cx(), d.cy(), 13.0, 0xff00_0000 | col);
                if i == th.accent {
                    c.stroke_shape(d.inset(-4.0), 19.0, fg, 3);
                }
            }
        }
        TileKind::Wallpaper => {
            for i in 0..3 {
                let wr = wallpaper_thumb(t, i);
                if let Some(img) = thumbs.get(i) {
                    c.blit_scaled(img, wr.px(), 255, Some(Shape::new(wr, 10.0)));
                }
                if i == th.wallpaper {
                    c.stroke_shape(wr.inset(-4.0), 13.0, fg, 3);
                }
                text::draw_in(c, Rect::new(wr.x, wr.bottom() + 6.0, wr.w, 22.0), crate::wallpaper::NAMES[i], st(F::Semibold, 12.0, 0.0), fg, Align::Center);
            }
        }
        TileKind::Lock => {
            let b = Rect::new(r.cx() - 9.0, r.y + 24.0, 18.0, 14.0);
            c.stroke_shape(Rect::new(r.cx() - 6.0, r.y + 13.0, 12.0, 18.0), 6.0, fg, 3);
            c.fill_shape(b, 3.0, &Paint::Solid(fg));
            text::draw_in(c, Rect::new(r.x, r.y + 44.0, r.w, 20.0), "Lock", st(F::Semibold, 12.0, 0.0), fg, Align::Center);
        }
        TileKind::App(id) => {
            draw_icon(c, id, Rect::new(r.cx() - 18.0, r.y + 11.0, 36.0, 36.0), 1.0, 0.0);
            text::draw_in(c, Rect::new(r.x, r.y + 44.0, r.w, 20.0), id.name(), st(F::Semibold, 11.0, 0.0), fg, Align::Center);
        }
    }
}

fn conn_glyph(c: &mut Canvas, cx: f32, cy: f32, kind: u32, col: u32) {
    c.vector(Rect::new(cx - 14.0, cy - 14.0, 28.0, 28.0), |pm, ts| {
        let p = skpaint(col);
        let s = Stroke { width: 2.2, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let mut pb = PathBuilder::new();
        if kind == 0 {
            for r in [4.0f32, 8.0, 12.0] {
                let a0 = -2.36f32;
                let a1 = -0.785f32;
                pb.move_to(cx + r * libm::cosf(a0), cy + 5.0 + r * libm::sinf(a0));
                for k in 1..=8 {
                    let a = a0 + (a1 - a0) * k as f32 / 8.0;
                    pb.line_to(cx + r * libm::cosf(a), cy + 5.0 + r * libm::sinf(a));
                }
            }
        } else {
            pb.move_to(cx - 5.0, cy - 4.0);
            pb.line_to(cx + 5.0, cy + 5.0);
            pb.line_to(cx, cy + 9.0);
            pb.line_to(cx, cy - 9.0);
            pb.line_to(cx + 5.0, cy - 5.0);
            pb.line_to(cx - 5.0, cy + 4.0);
        }
        // strike-through: unavailable
        pb.move_to(cx - 9.0, cy - 9.0);
        pb.line_to(cx + 9.0, cy + 9.0);
        pm.stroke_path(&pb.finish().unwrap(), &p, &s, ts, None);
    });
}

fn sun(c: &mut Canvas, cx: f32, cy: f32, col: u32) {
    c.fill_circle(cx, cy, 5.5, col);
    c.vector(Rect::new(cx - 13.0, cy - 13.0, 26.0, 26.0), |pm, ts| {
        let mut pb = PathBuilder::new();
        for i in 0..8 {
            let a = i as f32 * core::f32::consts::FRAC_PI_4;
            pb.move_to(cx + 8.5 * libm::cosf(a), cy + 8.5 * libm::sinf(a));
            pb.line_to(cx + 11.5 * libm::cosf(a), cy + 11.5 * libm::sinf(a));
        }
        pm.stroke_path(&pb.finish().unwrap(), &skpaint(col), &Stroke { width: 2.0, line_cap: LineCap::Round, ..Default::default() }, ts, None);
    });
}

// ------------------------------------------------------------------ boot logo
pub fn logo(px: usize) -> Image {
    let s = px as f32;
    crate::gfx::sprite(px, px, |pm| {
        let mut pb = PathBuilder::new();
        // rounded triangle (prism)
        let pts = [(0.5, 0.12), (0.90, 0.82), (0.10, 0.82)];
        let r = 0.10;
        for i in 0..3 {
            let (a, b, cc) = (pts[(i + 2) % 3], pts[i], pts[(i + 1) % 3]);
            let lerp = |p: (f32, f32), q: (f32, f32), t: f32| (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
            let len = |p: (f32, f32), q: (f32, f32)| libm::sqrtf((p.0 - q.0) * (p.0 - q.0) + (p.1 - q.1) * (p.1 - q.1));
            let p0 = lerp(b, a, r / len(a, b));
            let p1 = lerp(b, cc, r / len(b, cc));
            if i == 0 {
                pb.move_to(p0.0 * s, p0.1 * s);
            } else {
                pb.line_to(p0.0 * s, p0.1 * s);
            }
            pb.quad_to(b.0 * s, b.1 * s, p1.0 * s, p1.1 * s);
        }
        pb.close();
        let path = pb.finish().unwrap();
        let mut p = tiny_skia::Paint::default();
        p.anti_alias = true;
        p.shader = tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(0.1 * s, 0.2 * s),
            tiny_skia::Point::from_xy(0.9 * s, 0.85 * s),
            alloc::vec![
                tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(0x7b, 0x3f, 0xe4, 255)),
                tiny_skia::GradientStop::new(0.55, tiny_skia::Color::from_rgba8(0xe0, 0x39, 0x9b, 255)),
                tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(0xff, 0x8a, 0x3d, 255)),
            ],
            tiny_skia::SpreadMode::Pad,
            tiny_skia::Transform::identity(),
        )
        .unwrap();
        pm.fill_path(&path, &p, FillRule::Winding, tiny_skia::Transform::identity(), None);
        // glass facet
        let mut f = PathBuilder::new();
        f.move_to(0.5 * s, 0.2 * s);
        f.line_to(0.66 * s, 0.76 * s);
        f.line_to(0.2 * s, 0.76 * s);
        f.close();
        let mut gp = tiny_skia::Paint::default();
        gp.anti_alias = true;
        gp.set_color_rgba8(255, 255, 255, 60);
        pm.fill_path(&f.finish().unwrap(), &gp, FillRule::Winding, tiny_skia::Transform::identity(), None);
        let st = Stroke { width: s / 90.0, ..Default::default() };
        gp.set_color_rgba8(255, 255, 255, 110);
        pm.stroke_path(&path, &gp, &st, tiny_skia::Transform::identity(), None);
    })
}
