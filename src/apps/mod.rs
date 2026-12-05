//! Apps: ids, metadata and the App trait the shell drives.
use crate::gfx::{Canvas, Rect};
use crate::input::Ev;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum AppId {
    Settings,
    Notes,
    Sketch,
    Photos,
    Files,
    Calculator,
    Clock,
    Monitor,
    Terminal,
    Calendar,
    Reminders,
    Converter,
    Tips,
}

pub const ALL: [AppId; 13] = [
    AppId::Settings, AppId::Notes, AppId::Sketch, AppId::Photos, AppId::Files, AppId::Calculator, AppId::Clock,
    AppId::Monitor, AppId::Terminal, AppId::Calendar, AppId::Reminders, AppId::Converter, AppId::Tips,
];

impl AppId {
    pub fn name(self) -> &'static str {
        match self {
            AppId::Settings => "Settings",
            AppId::Notes => "Notes",
            AppId::Sketch => "Sketch",
            AppId::Photos => "Photos",
            AppId::Files => "Files",
            AppId::Calculator => "Calculator",
            AppId::Clock => "Clock",
            AppId::Monitor => "Monitor",
            AppId::Terminal => "Terminal",
            AppId::Calendar => "Calendar",
            AppId::Reminders => "Reminders",
            AppId::Converter => "Converter",
            AppId::Tips => "Tips",
        }
    }
    pub fn colors(self) -> (u32, u32) {
        match self {
            AppId::Settings => (0x9a9aa6, 0x45454f),
            AppId::Notes => (0xffd84d, 0xff9500),
            AppId::Sketch => (0xff72b0, 0xa93cf0),
            AppId::Photos => (0xffbb4d, 0xff3b6b),
            AppId::Files => (0x5ccbff, 0x0a63f0),
            AppId::Calculator => (0xffb340, 0xff6200),
            AppId::Clock => (0x464652, 0x121216),
            AppId::Monitor => (0x3ddc97, 0x078a5b),
            AppId::Terminal => (0x34343d, 0x0b0b0e),
            AppId::Calendar => (0xff6b6b, 0xdc1f5c),
            AppId::Reminders => (0x8a96ff, 0x4b3fe0),
            AppId::Converter => (0x42e2d2, 0x0786b0),
            AppId::Tips => (0xb197fc, 0x6d35e8),
        }
    }
}

/// Everything an app may ask the system for during an event.
#[derive(Default)]
pub struct Req {
    pub notify: Option<(alloc::string::String, alloc::string::String)>,
    pub open: Option<AppId>,
    pub wallpaper_changed: bool,
}

pub trait App {
    fn id(&self) -> AppId;
    /// Draw into `r` (logical pt). Must paint every pixel of `r`.
    fn draw(&mut self, c: &mut Canvas, r: Rect);
    /// Handle pointer (in logical pt) and key events. Return true to redraw.
    fn event(&mut self, e: &Ev, r: Rect, req: &mut Req) -> bool;
    /// Advance time; return true while animating / needing redraw.
    fn tick(&mut self, _dt: f32, _req: &mut Req) -> bool {
        false
    }
}

pub mod calc;
pub mod clock;
pub mod files;
pub mod monitor;
pub mod notes;
pub mod photos;
pub mod settings;
pub mod sketch;
pub mod terminal;

use alloc::boxed::Box;

pub fn make(id: AppId) -> Box<dyn App> {
    match id {
        AppId::Settings => Box::new(settings::Settings::new()),
        AppId::Notes => Box::new(notes::Notes::new()),
        AppId::Reminders => Box::new(notes::Reminders::new()),
        AppId::Tips => Box::new(notes::Tips),
        AppId::Sketch => Box::new(sketch::Sketch::new()),
        AppId::Photos => Box::new(photos::Photos::new()),
        AppId::Files => Box::new(files::Files::new()),
        AppId::Calculator => Box::new(calc::Calculator::new()),
        AppId::Converter => Box::new(calc::Converter::new()),
        AppId::Clock => Box::new(clock::Clock::new()),
        AppId::Calendar => Box::new(clock::Calendar::new()),
        AppId::Monitor => Box::new(monitor::Monitor::new()),
        AppId::Terminal => Box::new(terminal::Terminal::new()),
    }
}

/// Content area under the glass title bar.
pub fn body(r: Rect) -> Rect {
    Rect::new(r.x, r.y + crate::ui::BAR_H, r.w, r.h - crate::ui::BAR_H)
}

pub fn pos(e: &Ev) -> Option<(f32, f32)> {
    match *e {
        Ev::Down(x, y) | Ev::Move(x, y) | Ev::Up(x, y) => Some((x, y)),
        _ => None,
    }
}

/// Double-tap detector shared by apps.
pub struct Taps {
    last: f64,
    lx: f32,
    ly: f32,
}
impl Taps {
    pub const fn new() -> Taps {
        Taps { last: -1.0, lx: 0.0, ly: 0.0 }
    }
    pub fn double(&mut self, x: f32, y: f32) -> bool {
        let now = crate::arch::now_s();
        let d = now - self.last < 0.35 && (x - self.lx).abs() < 30.0 && (y - self.ly).abs() < 30.0;
        self.last = if d { -1.0 } else { now };
        self.lx = x;
        self.ly = y;
        d
    }
}
