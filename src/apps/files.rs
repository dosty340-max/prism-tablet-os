//! Files: browse / create / delete in the in-memory filesystem, preview files.
use super::{body, App, AppId, Req};
use crate::data::{self, base, join, parent};
use crate::gfx::{Canvas, Paint, Rect, Shape};
use crate::input::Ev;
use crate::text::{self, Align};
use crate::theme::{self, accent, label, label2};
use crate::ui;
use alloc::format;
use alloc::string::String;

pub struct Files {
    cwd: String,
    sel: Option<String>,
}

impl Files {
    pub fn new() -> Files {
        Files { cwd: "/".into(), sel: None }
    }
    fn split(r: Rect) -> (Rect, Option<Rect>) {
        let b = body(r);
        if r.w < 700.0 {
            return (b, None);
        }
        let lw = (b.w * 0.5).min(520.0);
        (Rect::new(b.x, b.y, lw, b.h), Some(Rect::new(b.x + lw, b.y, b.w - lw, b.h)))
    }
    fn row(list: Rect, i: usize) -> Rect {
        Rect::new(list.x + 16.0, list.y + 64.0 + i as f32 * 54.0, list.w - 32.0, 54.0)
    }
    fn buttons() -> [&'static str; 3] {
        ["Delete", "New File", "New Folder"]
    }
}

fn glyph(c: &mut Canvas, r: Rect, dir: bool) {
    if dir {
        c.fill_shape(Rect::new(r.x, r.y + 2.0, r.w * 0.45, 8.0), 2.5, &Paint::Solid(0xff4f_a8ff));
        c.fill_shape(Rect::new(r.x, r.y + 6.0, r.w, r.h - 8.0), 4.0, &Paint::Linear(0xff6c_bcff, 0xff1e_7cf2, r.x, r.y, r.x, r.bottom()));
    } else {
        let p = Rect::new(r.x + 4.0, r.y, r.w - 8.0, r.h);
        c.fill_shape(p, 4.0, &Paint::Solid(if theme::t().dark { 0xff3a_3a40 } else { 0xffff_ffff }));
        c.stroke_shape(p, 4.0, theme::separator(), 1);
        for k in 0..3 {
            c.fill_rect(Rect::new(p.x + 5.0, p.y + 8.0 + k as f32 * 6.0, p.w - 10.0, 1.5), theme::label3());
        }
    }
}

impl App for Files {
    fn id(&self) -> AppId {
        AppId::Files
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        ui::app_bg(c, r);
        let fs = &data::d().fs;
        let (list, prev) = Self::split(r);
        let items = fs.list(&self.cwd);
        text::draw(c, list.x + 16.0, list.y + 46.0, if self.cwd == "/" { "On My Prism" } else { base(&self.cwd) }, theme::large_title(), label());
        text::draw_in(c, Rect::new(list.x, list.y + 26.0, list.w - 16.0, 24.0), &self.cwd, theme::caption(), label2(), Align::Right);
        if !items.is_empty() {
            let card = Rect::new(list.x + 16.0, list.y + 64.0, list.w - 32.0, items.len() as f32 * 54.0);
            ui::card_bg(c, card, 14.0);
        } else {
            text::draw_in(c, Rect::new(list.x, list.y + 80.0, list.w, 40.0), "Empty folder", theme::body(), label2(), Align::Center);
        }
        for (i, (name, dir, size)) in items.iter().enumerate() {
            let rr = Self::row(list, i);
            let path = join(&self.cwd, name);
            let selected = self.sel.as_deref() == Some(path.as_str());
            if selected {
                c.fill_shape(rr.inset(3.0), 10.0, &Paint::Solid(crate::gfx::with_alpha(accent(), 0.18)));
            }
            glyph(c, Rect::new(rr.x + 14.0, rr.y + 13.0, 30.0, 28.0), *dir);
            text::draw_in(c, Rect::new(rr.x + 58.0, rr.y, rr.w - 160.0, rr.h), name, theme::body(), label(), Align::Left);
            let det = if *dir { format!("{} items", fs.list(&path).len()) } else { format!("{} bytes", size) };
            text::draw_in(c, Rect::new(rr.x, rr.y, rr.w - 16.0, rr.h), &det, theme::caption(), label2(), Align::Right);
            if i + 1 < items.len() {
                ui::separator_line(c, rr.x + 58.0, rr.bottom(), rr.w - 58.0);
            }
        }
        if let Some(pr) = prev {
            c.fill_rect(Rect::new(pr.x, pr.y, 0.5, pr.h), theme::separator());
            match self.sel.as_deref().and_then(|p| fs.read(p).map(|t| (p, t))) {
                Some((p, txt)) => {
                    text::draw(c, pr.x + 28.0, pr.y + 46.0, base(p), theme::title(), label());
                    let card = Rect::new(pr.x + 24.0, pr.y + 64.0, pr.w - 48.0, pr.h - 100.0);
                    ui::card_bg(c, card, 14.0);
                    let photo = data::d().photos.iter().find(|ph| p == format!("/Photos/{}.png", ph.name));
                    if let Some(ph) = photo {
                        let s = ((card.w - 32.0) / ph.img.w as f32).min((card.h - 32.0) / ph.img.h as f32);
                        let ir = Rect::new(card.cx() - ph.img.w as f32 * s / 2.0, card.y + 16.0, ph.img.w as f32 * s, ph.img.h as f32 * s);
                        c.blit_scaled(&ph.img, ir.px(), 255, Some(Shape::new(ir, 10.0)));
                    } else {
                        for (i, l) in text::wrap(txt, theme::body(), card.w - 40.0).iter().enumerate().take(28) {
                            text::draw(c, card.x + 20.0, card.y + 34.0 + i as f32 * 22.0, l, theme::body(), label());
                        }
                    }
                }
                None => text::draw_in(c, Rect::new(pr.x, pr.y + 200.0, pr.w, 40.0), "Select a file to preview", theme::body(), label2(), Align::Center),
            }
        }
        ui::title_bar(c, r, "Files", if self.cwd != "/" { Some("Back") } else { None }, &Self::buttons());
    }
    fn event(&mut self, e: &Ev, r: Rect, _req: &mut Req) -> bool {
        let Ev::Down(x, y) = *e else { return false };
        let fs = &mut data::d().fs;
        if self.cwd != "/" && ui::left_button(r, "Back").contains(x, y) {
            self.cwd = parent(&self.cwd).into();
            self.sel = None;
            return true;
        }
        let bs = ui::right_buttons(r, &Self::buttons());
        if bs[0].contains(x, y) {
            if let Some(p) = self.sel.take() {
                fs.rm(&p);
            }
            return true;
        }
        if bs[1].contains(x, y) || bs[2].contains(x, y) {
            let dir = bs[2].contains(x, y);
            let stem = if dir { "untitled folder" } else { "untitled" };
            let mut n = 1;
            let path = loop {
                let name = match (dir, n) {
                    (true, 1) => String::from(stem),
                    (true, n) => format!("{} {}", stem, n),
                    (false, 1) => format!("{}.txt", stem),
                    (false, n) => format!("{} {}.txt", stem, n),
                };
                let p = join(&self.cwd, &name);
                if fs.find(&p).is_none() {
                    break p;
                }
                n += 1;
            };
            if dir { fs.mkdir(&path) } else { fs.write(&path, "") };
            self.sel = Some(path);
            return true;
        }
        let (list, _) = Self::split(r);
        let items = fs.list(&self.cwd);
        for (i, (name, dir, _)) in items.iter().enumerate() {
            if Self::row(list, i).contains(x, y) {
                let p = join(&self.cwd, name);
                if *dir {
                    self.cwd = p;
                    self.sel = None;
                } else {
                    self.sel = Some(p);
                }
                return true;
            }
        }
        false
    }
}
