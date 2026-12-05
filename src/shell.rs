//! Placeholder shell (milestone 3): pointer only.
use crate::compositor::damage;
use crate::gfx::{Canvas, Rect};
use crate::input::Ev;

pub struct Shell {
    px: f32,
    py: f32,
    down: bool,
}

impl Shell {
    pub fn new() -> Shell {
        Shell { px: 640.0, py: 400.0, down: false }
    }
    fn ptr_rect(&self) -> Rect {
        Rect::new(self.px - 14.0, self.py - 14.0, 28.0, 28.0)
    }
    pub fn event(&mut self, e: &Ev, _ctrl: bool) {
        damage(self.ptr_rect().px());
        match *e {
            Ev::Down(x, y) | Ev::Move(x, y) | Ev::Up(x, y) => {
                self.px = x;
                self.py = y;
            }
            Ev::Key { ch: Some(c), down: true, .. } => log!("key '{}'", c),
            _ => {}
        }
        self.down = matches!(e, Ev::Down(..)) || (self.down && !matches!(e, Ev::Up(..)));
        damage(self.ptr_rect().px());
    }
    pub fn tick(&mut self, _dt: f32, _p: (f32, f32)) -> bool {
        false
    }
    pub fn draw(&mut self, c: &mut Canvas) {
        let a = if self.down { 0.55 } else { 0.35 };
        c.fill_circle(self.px, self.py, if self.down { 10.0 } else { 12.0 }, crate::gfx::rgba(255, 255, 255, a));
        c.stroke_shape(Rect::new(self.px - 12.0, self.py - 12.0, 24.0, 24.0), 12.0, crate::gfx::rgba(0, 0, 0, 0.18), 1);
    }
    pub fn brightness(&self) -> f32 {
        1.0
    }
    pub fn on_stats(&mut self, _cpu: f32, _fps: f32, _ms: f32) {}
}
