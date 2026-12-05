//! M4 test scene: static glass over wallpaper, live glass over moving content,
//! icons, text, a spring-driven panel.
use crate::anim::Spring;
use crate::apps::{AppId, ALL};
use crate::compositor::{damage_all, WALL};
use crate::gfx::{rgba, Backdrop, Canvas, GlassKind, Rect};
use crate::input::Ev;
use crate::text::{self, Align};
use crate::theme;

pub struct Shell {
    px: f32,
    py: f32,
    slide: Spring,
    t: f32,
}

impl Shell {
    pub fn new() -> Shell {
        Shell { px: 640.0, py: 400.0, slide: Spring::bouncy(0.0), t: 0.0 }
    }
    pub fn event(&mut self, e: &Ev, _ctrl: bool) {
        damage_all();
        match *e {
            Ev::Down(x, y) => {
                self.px = x;
                self.py = y;
                self.slide.set(if self.slide.target > 0.5 { 0.0 } else { 1.0 });
            }
            Ev::Move(x, y) | Ev::Up(x, y) => {
                self.px = x;
                self.py = y;
            }
            Ev::Key { ch: Some('d'), down: true, .. } => {
                theme::t().dark = !theme::t().dark;
                crate::compositor::set_wallpaper(0, theme::t().dark);
            }
            _ => {}
        }
    }
    pub fn tick(&mut self, dt: f32, _p: (f32, f32)) -> bool {
        self.t += dt;
        let m = self.slide.step(dt);
        if m {
            damage_all();
        }
        m
    }
    pub fn draw(&mut self, c: &mut Canvas) {
        let dark = theme::t().dark;
        let wall = WALL.get();
        let bd = Backdrop::Full(&wall.blur);
        // static glass widget
        let w = Rect::new(28.0, 44.0, 300.0, 150.0);
        c.glass(w, 28.0, GlassKind::Regular, dark, &bd, true);
        text::draw_shadowed(c, 48.0, 128.0, "9:41", theme::WIDGET_CLOCK, 0xffffffff);
        text::draw(c, 48.0, 168.0, "Saturday, December 5", theme::ui(), 0xffffffff);
        // icons
        for (i, id) in ALL.iter().enumerate() {
            let x = 372.0 + (i % 6) as f32 * 146.0 + 41.0;
            let y = 60.0 + (i / 6) as f32 * 120.0;
            c.blit(crate::icons::get(*id, 128), (x * 2.0) as i32, (y * 2.0) as i32, 255);
            text::draw_in(c, Rect::new(x - 30.0, y + 70.0, 124.0, 14.0), id.name(), theme::ICON_LABEL, 0xffffffff, Align::Center);
            let _: AppId = *id;
        }
        // moving content + live glass over it
        let s = self.slide.v;
        c.fill_shape(Rect::new(420.0 + s * 300.0, 430.0, 220.0, 180.0), 28.0, &crate::gfx::Paint::Linear(0xff30d158, 0xff0a84ff, 420.0, 430.0, 640.0, 610.0));
        c.fill_circle(700.0 - s * 200.0, 520.0, 60.0, 0xffff9f0a);
        c.glass_live(Rect::new(480.0, 470.0, 380.0, 120.0), 28.0, GlassKind::Regular, dark, true);
        text::draw_in(c, Rect::new(500.0, 470.0, 340.0, 120.0), "Live glass", theme::title(), theme::label(), Align::Center);
        // dock
        let dock = Rect::new(240.0, 704.0, 800.0, 84.0);
        c.glass(dock, 32.0, GlassKind::Clear, dark, &bd, true);
        for i in 0..8 {
            let x = 262.0 + i as f32 * 72.0;
            c.blit(crate::icons::get(ALL[i], 116), (x * 2.0) as i32, (717.0 * 2.0) as i32, 255);
        }
        c.fill_circle(self.px, self.py, 12.0, rgba(255, 255, 255, 0.35));
    }
    pub fn brightness(&self) -> f32 {
        1.0
    }
    pub fn on_stats(&mut self, _cpu: f32, _fps: f32, _ms: f32) {}
}
