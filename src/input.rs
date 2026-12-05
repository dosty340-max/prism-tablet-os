//! virtio-input → UI events. Tablet: absolute X/Y + BTN_LEFT (the "finger").
//! Keyboard: Linux keycodes → chars (US layout).
use crate::virtio::{Input, RawEv};
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Down(f32, f32),
    Move(f32, f32),
    Up(f32, f32),
    Key { code: u16, ch: Option<char>, down: bool },
}

pub mod key {
    pub const ESC: u16 = 1;
    pub const BACKSPACE: u16 = 14;
    pub const TAB: u16 = 15;
    pub const ENTER: u16 = 28;
    pub const LSHIFT: u16 = 42;
    pub const RSHIFT: u16 = 54;
    pub const LCTRL: u16 = 29;
    pub const UP: u16 = 103;
    pub const LEFT: u16 = 105;
    pub const RIGHT: u16 = 106;
    pub const DOWN: u16 = 108;
    pub const F1: u16 = 59;
}

pub struct Router {
    devs: Vec<Input>,
    raw: Vec<RawEv>,
    x: f32,
    y: f32,
    moved: bool,
    down: bool,
    shift: bool,
    pub ctrl: bool,
}

const LOWER: &[u8; 58] = b"\0\x1b1234567890-=\x08\tqwertyuiop[]\n\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const UPPER: &[u8; 58] = b"\0\x1b!@#$%^&*()_+\x08\tQWERTYUIOP{}\n\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";

impl Router {
    pub fn new(devs: Vec<Input>) -> Router {
        Router { devs, raw: Vec::new(), x: 640.0, y: 400.0, moved: false, down: false, shift: false, ctrl: false }
    }
    pub fn pos(&self) -> (f32, f32) {
        (self.x, self.y)
    }
    pub fn poll(&mut self, out: &mut Vec<Ev>) {
        for d in 0..self.devs.len() {
            self.raw.clear();
            let mut raw = core::mem::take(&mut self.raw);
            self.devs[d].poll(&mut raw);
            let max = self.devs[d].abs_max;
            for e in &raw {
                match (e.ty, e.code) {
                    (3, 0) => {
                        self.x = e.value as f32 * 1280.0 / (max[0] as f32 + 1.0);
                        self.moved = true;
                    }
                    (3, 1) => {
                        self.y = e.value as f32 * 800.0 / (max[1] as f32 + 1.0);
                        self.moved = true;
                    }
                    (1, 0x110) | (1, 0x14a) => {
                        if self.moved {
                            out.push(Ev::Move(self.x, self.y));
                            self.moved = false;
                        }
                        let dn = e.value != 0;
                        if dn != self.down {
                            self.down = dn;
                            out.push(if dn { Ev::Down(self.x, self.y) } else { Ev::Up(self.x, self.y) });
                        }
                    }
                    (1, code) if code < 0x100 => {
                        let down = e.value != 0;
                        match code {
                            key::LSHIFT | key::RSHIFT => self.shift = down,
                            key::LCTRL | 97 => self.ctrl = down,
                            _ => {}
                        }
                        let tab = if self.shift { UPPER } else { LOWER };
                        let ch = tab.get(code as usize).copied().filter(|&c| c >= 0x20 || c == b'\n' || c == b'\x08' || c == b'\t').map(|c| c as char);
                        out.push(Ev::Key { code, ch, down });
                    }
                    (0, _) => {
                        if self.moved {
                            out.push(Ev::Move(self.x, self.y));
                            self.moved = false;
                        }
                    }
                    _ => {}
                }
            }
            self.raw = raw;
        }
    }
}
