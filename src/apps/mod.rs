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
