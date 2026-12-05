//! Shared system data: notes, reminders, notifications, the in-memory
//! filesystem, bundled photos and live system statistics.
use crate::apps::AppId;
use crate::gfx::Image;
use crate::global::Global;
use alloc::collections::VecDeque;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;

include!(concat!(env!("OUT_DIR"), "/photos.rs"));

pub struct Note {
    pub title: String,
    pub body: String,
}

pub struct Notif {
    pub id: u32,
    pub app: AppId,
    pub title: String,
    pub body: String,
    pub epoch: u64,
}

pub struct Sys {
    pub cpu: f32,
    pub cpu_hist: VecDeque<f32>,
    pub mem_hist: VecDeque<f32>,
    pub fps: f32,
    pub frame_ms: f32,
    pub boot_ms: u64,
}

pub struct Photo {
    pub name: &'static str,
    pub img: Image,
    pub thumb: Image,
}

pub struct Data {
    pub notes: Vec<Note>,
    pub reminders: Vec<(String, bool)>,
    pub notifs: Vec<Notif>,
    pub next_notif: u32,
    pub fs: Fs,
    pub sys: Sys,
    pub photos: Vec<Photo>,
    pub photo_of_day: usize,
}

pub static DATA: Global<Option<Data>> = Global::new(None);
pub fn d() -> &'static mut Data {
    DATA.get().as_mut().unwrap()
}

pub fn init() {
    let mut photos = Vec::new();
    for (name, w, h, bytes) in PHOTOS {
        let img = Image::from_raw(*w, *h, bytes);
        let small = crate::gfx::downsample4(&img.px, img.w, crate::gfx::IRect { x0: 0, y0: 0, x1: *w as i32, y1: *h as i32 });
        photos.push(Photo { name, img, thumb: small });
    }
    let now = crate::time::now();
    let mut fs = Fs { entries: Vec::new() };
    for d in ["/", "/Documents", "/Photos", "/System", "/Downloads"] {
        fs.entries.push((d.to_string(), None));
    }
    fs.write("/Documents/Welcome.txt", "Welcome to Prism.\nEverything here lives in RAM: create, edit and delete freely.");
    fs.write("/Documents/Ideas.md", "- glass everything\n- springs, not curves\n- 60 fps or bust");
    for p in &photos {
        fs.write(&format!("/Photos/{}.png", p.name), &format!("<image {}x{}>", p.img.w, p.img.h));
    }
    fs.write("/System/version.txt", concat!("Prism ", env!("CARGO_PKG_VERSION"), " (aarch64, no_std Rust)"));
    let notes = alloc::vec![
        Note { title: "Welcome".into(), body: "Prism is a tablet OS written from scratch in Rust.\nType here with the keyboard.".into() },
        Note { title: "Groceries".into(), body: "Oat milk\nBlueberries\nCoffee beans\nBasil".into() },
        Note { title: "Design notes".into(), body: "Glass: blur, saturate, tint, highlight, hairline, shadow, sheen.\nCorners are superellipses.".into() },
    ];
    let reminders = alloc::vec![("Water the plants".into(), false), ("Call Mum".into(), true), ("Book train tickets".into(), false), ("Back up photos".into(), false)];
    *DATA.get() = Some(Data {
        notes,
        reminders,
        notifs: Vec::new(),
        next_notif: 1,
        fs,
        sys: Sys { cpu: 0.0, cpu_hist: VecDeque::new(), mem_hist: VecDeque::new(), fps: 0.0, frame_ms: 0.0, boot_ms: 0 },
        photo_of_day: (now.day as usize) % photos.len().max(1),
        photos,
    });
}

pub fn notify(app: AppId, title: &str, body: &str) -> u32 {
    let d = d();
    let id = d.next_notif;
    d.next_notif += 1;
    d.notifs.insert(0, Notif { id, app, title: title.into(), body: body.into(), epoch: crate::time::epoch_now() });
    id
}

// ------------------------------------------------------------------ fs
/// Flat in-memory filesystem: absolute paths; `None` content = directory.
pub struct Fs {
    pub entries: Vec<(String, Option<String>)>,
}

pub fn parent(p: &str) -> &str {
    match p.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &p[..i],
    }
}
pub fn base(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}
pub fn join(dir: &str, name: &str) -> String {
    if name.starts_with('/') {
        return normalize(name);
    }
    normalize(&if dir == "/" { format!("/{}", name) } else { format!("{}/{}", dir, name) })
}
pub fn normalize(p: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for s in p.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let mut out = String::new();
    for s in parts {
        out.push('/');
        out.push_str(s);
    }
    if out.is_empty() { "/".into() } else { out }
}

impl Fs {
    pub fn find(&self, p: &str) -> Option<&(String, Option<String>)> {
        self.entries.iter().find(|e| e.0 == p)
    }
    pub fn is_dir(&self, p: &str) -> bool {
        matches!(self.find(p), Some((_, None)))
    }
    pub fn list(&self, dir: &str) -> Vec<(String, bool, usize)> {
        let mut v: Vec<_> = self.entries.iter().filter(|e| e.0 != "/" && parent(&e.0) == dir).map(|e| (base(&e.0).to_string(), e.1.is_none(), e.1.as_ref().map_or(0, |c| c.len()))).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.to_lowercase().cmp(&b.0.to_lowercase())));
        v
    }
    pub fn read(&self, p: &str) -> Option<&str> {
        self.find(p).and_then(|e| e.1.as_deref())
    }
    pub fn write(&mut self, p: &str, s: &str) -> bool {
        if !self.is_dir(parent(p)) || self.is_dir(p) {
            return false;
        }
        match self.entries.iter_mut().find(|e| e.0 == p) {
            Some(e) => e.1 = Some(s.into()),
            None => self.entries.push((p.into(), Some(s.into()))),
        }
        true
    }
    pub fn mkdir(&mut self, p: &str) -> bool {
        if self.find(p).is_some() || !self.is_dir(parent(p)) {
            return false;
        }
        self.entries.push((p.into(), None));
        true
    }
    /// Remove a file or (recursively) a directory.
    pub fn rm(&mut self, p: &str) -> bool {
        if p == "/" || self.find(p).is_none() {
            return false;
        }
        let pre = format!("{}/", p);
        self.entries.retain(|e| e.0 != p && !e.0.starts_with(&pre));
        true
    }
    pub fn count(&self) -> (usize, usize) {
        let dirs = self.entries.iter().filter(|e| e.1.is_none()).count();
        (self.entries.len() - dirs, dirs)
    }
}

pub fn selftest() {
    let mut fs = Fs { entries: alloc::vec![("/".into(), None)] };
    assert!(fs.mkdir("/a") && fs.write("/a/x.txt", "hi") && !fs.write("/nope/x", "y"));
    assert!(fs.read("/a/x.txt") == Some("hi") && fs.list("/").len() == 1);
    assert!(normalize("/a/b/../c/./") == "/a/c" && join("/a", "..") == "/" && join("/", "b") == "/b");
    assert!(fs.rm("/a") && fs.entries.len() == 1);
}
