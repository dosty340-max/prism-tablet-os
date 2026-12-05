//! Design tokens from DESIGN.md and the live appearance settings.
use crate::global::Global;
use crate::text::{st, Style, F};

pub struct Theme {
    pub dark: bool,
    pub accent: usize,
    pub text_scale: f32,
    pub wallpaper: usize,
    pub brightness: f32,
    pub fps: bool,
    pub tz: i32, // hours offset of the RTC's local time from UTC
}
pub static THEME: Global<Theme> = Global::new(Theme { dark: true, accent: 0, text_scale: 1.0, wallpaper: 0, brightness: 1.0, fps: false, tz: 1 });
pub fn t() -> &'static mut Theme {
    THEME.get()
}

pub const ACCENTS: [(u32, &str); 6] = [(0x0a84ff, "Blue"), (0xbf5af2, "Purple"), (0xff375f, "Pink"), (0xff9f0a, "Orange"), (0x30d158, "Green"), (0x40c8e0, "Teal")];

pub fn accent() -> u32 {
    0xff00_0000 | ACCENTS[t().accent].0
}
pub fn label() -> u32 {
    if t().dark { 0xffff_ffff } else { 0xff1c_1c1e }
}
pub fn label2() -> u32 {
    if t().dark { crate::gfx::hexa(0xffffff, 0.6) } else { crate::gfx::hexa(0x1c1c1e, 0.6) }
}
pub fn label3() -> u32 {
    if t().dark { crate::gfx::hexa(0xffffff, 0.35) } else { crate::gfx::hexa(0x1c1c1e, 0.35) }
}
pub fn app_bg() -> u32 {
    if t().dark { 0xff0b_0b0f } else { 0xfff2_f2f7 }
}
pub fn card() -> u32 {
    if t().dark { 0xff1c_1c22 } else { 0xffff_ffff }
}
pub fn fill() -> u32 {
    if t().dark { crate::gfx::hexa(0x767680, 0.24) } else { crate::gfx::hexa(0x767680, 0.12) }
}
pub fn separator() -> u32 {
    if t().dark { crate::gfx::hexa(0xffffff, 0.12) } else { crate::gfx::hexa(0x3c3c43, 0.18) }
}

fn sc(s: Style) -> Style {
    Style { size: s.size * t().text_scale, ..s }
}
pub const LOCK_CLOCK: Style = st(F::Thin, 112.0, -0.02);
pub const WIDGET_CLOCK: Style = st(F::Thin, 52.0, -0.015);
pub fn large_title() -> Style {
    sc(st(F::Bold, 28.0, -0.008))
}
pub fn title() -> Style {
    sc(st(F::Semibold, 17.0, -0.004))
}
pub fn body() -> Style {
    sc(st(F::Regular, 15.0, -0.002))
}
pub fn ui() -> Style {
    sc(st(F::Semibold, 13.0, 0.0))
}
pub const ICON_LABEL: Style = st(F::Medium, 11.5, 0.002);
pub fn caption() -> Style {
    sc(st(F::Medium, 11.0, 0.004))
}
pub fn fixed(f: F, size: f32) -> Style {
    st(f, size, 0.0)
}
