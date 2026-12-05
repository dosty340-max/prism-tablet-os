//! The system shell: boot → lock → home, app lifecycle and every system
//! gesture (paging, dock, open/close zoom, home swipe, app switcher, Control
//! Center, Notification Center, split view, drag-to-split).
use crate::anim::{ease_out, rubber, Spring};
use crate::apps::{self, App, AppId, Req};
use crate::compositor::{self, damage, damage_all, FULL, H, W, WALL};
use crate::data;
use crate::gfx::{hexa, rgba, Backdrop, Canvas, GlassKind, IRect, Image, Paint, Rect, Shape};
use crate::home::{self, TileKind, DOCK, PAGES};
use crate::input::{key, Ev};
use crate::sched;
use crate::text::{self, st, Align, F};
use crate::theme::{self, label};
use alloc::boxed::Box;
use alloc::format;
use alloc::vec;
use alloc::vec::Vec;

const SCREEN: Rect = Rect::new(0.0, 0.0, 1280.0, 800.0);

pub struct Slot {
    pub app: Box<dyn App>,
    pub pid: u32,
    pub thumb: Option<Image>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fg {
    Home,
    Full(usize),
    Split(usize, usize),
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Boot,
    Lock,
    Home,
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    None,
    Grid(AppId, Rect),
    Widget(usize, usize, Rect),
}

#[derive(Clone, Copy, PartialEq)]
enum G {
    None,
    Swallow,
    Lock { y0: f32 },
    Home { x0: f32, y0: f32, target: Target, paging: bool, page0: f32 },
    Dock { x0: f32, y0: f32, id: AppId, r: Rect, dragging: bool, in_app: bool },
    Pull { cc: bool, y0: f32 },
    Bottom { y0: f32, last_y: f32, still: f32 },
    App { slot: usize },
    Divider,
    Cc { x0: f32, y0: f32, tile: Option<TileKind>, mode: u8 },
    Nc { x0: f32, y0: f32, card: Option<u32>, mode: u8 },
    Sw { x0: f32, y0: f32, card: Option<usize>, mode: u8, scroll0: f32 },
}

struct Zoom {
    img: Image,
    a: Rect, // collapsed end (icon / card)
    b: Rect, // expanded end
    t: Spring,
}

pub struct Shell {
    phase: Phase,
    boot_t: f32,
    logo: Image,
    lock: Spring,
    page: Spring,
    slots: Vec<Slot>,
    fg: Fg,
    focus: usize,
    recents: Vec<AppId>,
    zoom: Option<Zoom>,
    drag_snap: Option<Image>,
    drag_p: f32,
    dock_scale: Vec<Spring>,
    press: Spring,
    press_target: Target,
    cc: Spring,
    nc: Spring,
    sw: Spring,
    sw_scroll: Spring,
    sw_from: Option<(usize, Rect)>,
    fly: Option<(Image, Rect, Spring)>,
    app_dock: Spring,
    split: Spring,
    drag_icon: Option<(AppId, f32, f32)>,
    g: G,
    px: f32,
    py: f32,
    down: bool,
    last_t: f64,
    thumbs: Vec<Image>,
    thumbs_dark: bool,
    banner: Option<u32>,
    banner_y: Spring,
    banner_t: f32,
    nc_dx: Vec<(u32, Spring)>,
    nc_scroll: f32,
    last_min: u32,
    cpu: f32,
    seen_wall: (usize, bool),
    seen_bright: f32,
    seen_fps: bool,
    /// Base layer (home or apps) cached while only an overlay/zoom animates.
    base_cache: Vec<u32>,
    base_valid: bool,
    cc_dimmed: bool,
    seen_stats: u64,
}

fn full() -> Rect {
    SCREEN
}

fn downsample2(src: &[u32]) -> Image {
    let (w, h) = (W / 2, H / 2);
    let mut out = Image::new(w, h);
    for y in 0..h {
        let a = &src[2 * y * W..];
        let b = &src[(2 * y + 1) * W..];
        for x in 0..w {
            let p = [a[2 * x], a[2 * x + 1], b[2 * x], b[2 * x + 1]];
            let ch = |s: u32| p.iter().map(|v| (v >> s) & 255).sum::<u32>() / 4;
            out.px[y * w + x] = ch(24) << 24 | ch(16) << 16 | ch(8) << 8 | ch(0);
        }
    }
    out
}

impl Shell {
    pub fn new() -> Shell {
        let mut s = Shell {
            phase: Phase::Boot,
            boot_t: 0.0,
            logo: home::logo(240),
            lock: Spring::bouncy(0.0).eps(0.3),
            page: Spring::smooth(0.0),
            slots: Vec::new(),
            fg: Fg::Home,
            focus: 0,
            recents: vec![AppId::Monitor, AppId::Calendar, AppId::Reminders],
            zoom: None,
            drag_snap: None,
            drag_p: 0.0,
            dock_scale: (0..12).map(|_| Spring::snappy(1.0)).collect(),
            press: Spring::snappy(1.0),
            press_target: Target::None,
            cc: Spring::smooth(0.0),
            nc: Spring::smooth(0.0),
            sw: Spring::smooth(0.0),
            sw_scroll: Spring::smooth(0.0),
            sw_from: None,
            fly: None,
            app_dock: Spring::smooth(0.0),
            split: Spring::smooth(0.5),
            drag_icon: None,
            g: G::None,
            px: 640.0,
            py: 400.0,
            down: false,
            last_t: crate::arch::now_s(),
            thumbs: Vec::new(),
            thumbs_dark: true,
            banner: None,
            banner_y: Spring::smooth(0.0),
            banner_t: 0.0,
            nc_dx: Vec::new(),
            nc_scroll: 0.0,
            last_min: 99,
            cpu: 0.0,
            seen_wall: (0, true),
            seen_bright: 1.0,
            seen_fps: false,
            base_cache: Vec::new(),
            base_valid: false,
            cc_dimmed: false,
            seen_stats: 0,
        };
        s.make_thumbs();
        let boot = crate::arch::uptime_us() / 1000;
        data::d().sys.boot_ms = boot;
        data::notify(AppId::Calendar, "Today", &{
            let n = crate::time::now();
            format!("{}, {} {} — nothing scheduled", crate::time::WDAYS[n.wday as usize], crate::time::MONTHS[n.month as usize - 1], n.day)
        });
        let m = crate::mem::stats();
        data::notify(AppId::Monitor, "System ready", &format!("{} MiB RAM · 1 CPU · virtio-gpu 2560×1600", m.ram_total >> 20));
        data::notify(AppId::Settings, "Welcome to Prism", &format!("Booted to the lock screen in {}.{} s", boot / 1000, boot / 100 % 10));
        s
    }

    fn make_thumbs(&mut self) {
        let dark = theme::t().dark;
        self.thumbs = (0..3).map(|k| Image { w: 192, h: 120, px: crate::wallpaper::generate(k, dark, 192, 120) }).collect();
        self.thumbs_dark = dark;
    }

    fn ptr_rect(&self) -> IRect {
        Rect::new(self.px - 16.0, self.py - 16.0, 32.0, 32.0).px()
    }

    pub fn brightness(&self) -> f32 {
        theme::t().brightness
    }

    pub fn on_stats(&mut self, cpu: f32, fps: f32, ms: f32) {
        self.cpu = cpu;
        let sys = &mut data::d().sys;
        sys.cpu = cpu;
        sys.fps = fps;
        sys.frame_ms = ms;
        sys.cpu_hist.push_back(cpu);
        let m = crate::mem::stats();
        sys.mem_hist.push_back(m.heap_used as f32 / m.heap_total as f32 * 8.0);
        while sys.cpu_hist.len() > 60 {
            sys.cpu_hist.pop_front();
        }
        while sys.mem_hist.len() > 60 {
            sys.mem_hist.pop_front();
        }
        self.seen_stats += 1;
        damage(Rect::new(0.0, 0.0, 1280.0, 24.0).px());
        if self.fg == Fg::Home && self.phase == Phase::Home {
            let w = home::widget_rects(0, self.page.v);
            damage(w[2].px().grow(4));
        }
        if theme::t().fps {
            damage(Rect::new(540.0, 26.0, 200.0, 30.0).px());
        }
    }

    // ------------------------------------------------------------ app lifecycle
    fn slot_of(&mut self, id: AppId) -> usize {
        if let Some(i) = self.slots.iter().position(|s| s.app.id() == id) {
            return i;
        }
        let pid = sched::spawn(id.name());
        self.slots.push(Slot { app: apps::make(id), pid, thumb: None });
        log!("shell: launched {} (pid {})", id.name(), pid);
        self.slots.len() - 1
    }

    fn touch_recent(&mut self, id: AppId) {
        if DOCK.contains(&id) {
            return;
        }
        self.recents.retain(|&r| r != id);
        self.recents.insert(0, id);
        self.recents.truncate(3);
    }

    fn render_fg(&mut self, fg: Fg) -> Image {
        let mut buf = vec![0u32; W * H];
        let mut c = Canvas::new(buf.as_mut_ptr(), W, H);
        c.copy_from(&WALL.get().sharp, FULL);
        self.draw_apps(&mut c, fg);
        downsample2(&buf)
    }

    fn open_app(&mut self, id: AppId, from: Rect) {
        let i = self.slot_of(id);
        self.touch_recent(id);
        let img = self.render_fg(Fg::Full(i));
        let mut t = Spring::smooth(0.0);
        t.set(1.0);
        self.zoom = Some(Zoom { img, a: from, b: full(), t });
        self.fg = Fg::Full(i);
        self.focus = i;
        self.app_dock.snap(0.0);
        log!("shell: open {}", id.name());
        damage_all();
    }

    fn icon_rect_for(&self, id: AppId) -> Rect {
        if let Some(i) = home::page_apps(0).iter().position(|&a| a == id) {
            return home::grid_icon(0, i, self.page.v);
        }
        if let Some(i) = home::page_apps(1).iter().position(|&a| a == id) {
            return home::grid_icon(1, i, self.page.v);
        }
        Rect::new(608.0, 368.0, 64.0, 64.0)
    }

    /// Animate the foreground app(s) back into their icon.
    fn go_home(&mut self, from: Option<Rect>) {
        if self.fg == Fg::Home {
            return;
        }
        let fg = self.fg;
        let img = self.drag_snap.take().unwrap_or_else(|| self.render_fg(fg));
        let id = match fg {
            Fg::Full(i) | Fg::Split(i, _) => self.slots[i].app.id(),
            Fg::Home => unreachable!(),
        };
        self.store_thumbs(fg, &img);
        let mut t = Spring::smooth(1.0);
        t.set(0.0);
        self.zoom = Some(Zoom { img, a: self.icon_rect_for(id), b: from.unwrap_or(full()), t });
        self.fg = Fg::Home;
        self.app_dock.snap(0.0);
        log!("shell: home");
        damage_all();
    }

    fn store_thumbs(&mut self, fg: Fg, img: &Image) {
        match fg {
            Fg::Full(i) => self.slots[i].thumb = Some(img.clone()),
            Fg::Split(l, r) => {
                for i in [l, r] {
                    let t = self.render_fg(Fg::Full(i));
                    self.slots[i].thumb = Some(t);
                }
            }
            Fg::Home => {}
        }
    }

    fn open_switcher(&mut self, from: Option<Rect>) {
        let fg = self.fg;
        if let Some(img) = self.drag_snap.take() {
            self.store_thumbs(fg, &img);
        } else if fg != Fg::Home {
            let img = self.render_fg(fg);
            self.store_thumbs(fg, &img);
        }
        let cur = match fg {
            Fg::Full(i) | Fg::Split(i, _) => Some(i),
            Fg::Home => None,
        };
        self.sw_scroll.snap(cur.unwrap_or(self.slots.len().saturating_sub(1)) as f32);
        self.sw_from = cur.map(|i| (i, from.unwrap_or(full())));
        self.sw.snap(0.0);
        self.sw.set(1.0);
        self.fg = Fg::Home;
        self.zoom = None;
        self.app_dock.snap(0.0);
        log!("shell: app switcher ({} apps)", self.slots.len());
        damage_all();
    }

    fn sw_card(&self, i: usize) -> Rect {
        let (cw, ch) = (544.0, 340.0);
        Rect::new(640.0 - cw / 2.0 + (i as f32 - self.sw_scroll.v) * (cw + 48.0), 236.0, cw, ch)
    }

    fn close_slot(&mut self, i: usize) {
        let s = self.slots.remove(i);
        sched::exit(s.pid);
        log!("shell: closed {}", s.app.id().name());
        self.fg = Fg::Home;
        let n = self.slots.len();
        if n > 0 {
            let t = self.sw_scroll.target.min((n - 1) as f32);
            self.sw_scroll.set(t);
        }
    }

    fn split_x(&self) -> f32 {
        (self.split.v * 1280.0).clamp(0.0, 1280.0)
    }

    fn app_rects(&self, fg: Fg) -> Vec<(usize, Rect)> {
        match fg {
            Fg::Full(i) => vec![(i, full())],
            Fg::Split(l, r) => {
                let x = self.split_x();
                vec![(l, Rect::new(0.0, 0.0, (x - 3.0).max(0.0), 800.0)), (r, Rect::new(x + 3.0, 0.0, (1280.0 - x - 3.0).max(0.0), 800.0))]
            }
            Fg::Home => vec![],
        }
    }

    fn handle_req(&mut self, req: Req) {
        if let Some((t, b)) = req.notify {
            let id = match self.fg {
                Fg::Full(i) | Fg::Split(i, _) => self.slots.get(i).map(|s| s.app.id()).unwrap_or(AppId::Settings),
                Fg::Home => AppId::Clock,
            };
            self.post(id, &t, &b);
        }
        if let Some(id) = req.open {
            let r = self.icon_rect_for(id);
            self.open_app(id, r);
        }
    }

    fn post(&mut self, app: AppId, title: &str, body: &str) {
        let id = data::notify(app, title, body);
        if self.phase == Phase::Home && self.nc.target < 0.5 {
            self.banner = Some(id);
            self.banner_y.set(1.0);
            self.banner_t = 4.0;
        }
        damage_all();
    }

    // ------------------------------------------------------------ events
    pub fn event(&mut self, e: &Ev, _ctrl: bool) {
        sched::run(sched::SHELL, || self.event_inner(e));
    }

    fn event_inner(&mut self, e: &Ev) {
        let now = crate::arch::now_s();
        let dt = ((now - self.last_t) as f32).max(1.0 / 240.0);
        self.last_t = now;
        if let Ev::Down(x, y) | Ev::Move(x, y) | Ev::Up(x, y) = *e {
            damage(self.ptr_rect());
            self.px = x;
            self.py = y;
            damage(self.ptr_rect());
        }
        if self.phase == Phase::Boot {
            return;
        }
        match *e {
            Ev::Down(x, y) => {
                self.down = true;
                self.on_down(x, y);
            }
            Ev::Move(x, y) => {
                if self.down {
                    self.on_drag(x, y, dt);
                } else {
                    self.on_hover(x, y);
                }
            }
            Ev::Up(x, y) => {
                self.down = false;
                self.on_up(x, y);
                self.g = G::None;
            }
            Ev::Key { code, ch, down } => self.on_key(code, ch, down, e),
        }
    }

    fn on_key(&mut self, code: u16, _ch: Option<char>, down: bool, e: &Ev) {
        if down && code == key::ESC {
            if self.cc.target > 0.5 || self.nc.target > 0.5 || self.sw.target > 0.5 {
                self.cc.set(0.0);
                self.nc.set(0.0);
                self.sw.set(0.0);
            } else if self.phase == Phase::Lock {
                self.lock.set(820.0);
            } else {
                self.go_home(None);
            }
            damage_all();
            return;
        }
        if down && code == key::F1 + 1 {
            theme::t().fps = !theme::t().fps;
            return;
        }
        if self.fg != Fg::Home && self.zoom.is_none() && self.cc.target < 0.5 && self.nc.target < 0.5 {
            let i = self.focus.min(self.slots.len().saturating_sub(1));
            if let Some((_, r)) = self.app_rects(self.fg).into_iter().find(|(s, _)| *s == i) {
                let mut req = Req::default();
                let s = &mut self.slots[i];
                if sched::run(s.pid, || s.app.event(e, r, &mut req)) {
                    damage_all();
                }
                self.handle_req(req);
            }
        }
    }

    fn on_hover(&mut self, x: f32, y: f32) {
        let showing = (self.fg == Fg::Home && self.phase == Phase::Home && self.sw.target < 0.5) || self.app_dock.target > 0.5;
        if !showing {
            return;
        }
        let yo = self.dock_y_off();
        let (dr, items, _) = home::dock_layout(&self.recents, yo);
        let inside = dr.inset(-24.0).contains(x, y);
        for (i, it) in items.iter().enumerate() {
            let t = if inside { 1.0 + 0.14 * (1.0 - (x - it.r.cx()).abs() / 80.0).max(0.0) } else { 1.0 };
            self.dock_scale[i].set(t);
        }
    }

    fn dock_y_off(&self) -> f32 {
        if self.fg == Fg::Home { 0.0 } else { (1.0 - self.app_dock.v) * 120.0 }
    }

    fn on_down(&mut self, x: f32, y: f32) {
        if self.nc.target > 0.5 {
            let card = self.nc_card_at(x, y);
            self.g = G::Nc { x0: x, y0: y, card, mode: 0 };
            return;
        }
        if self.cc.target > 0.5 {
            let tile = home::cc_tiles(0.0).into_iter().find(|t| t.r.contains(x, y)).map(|t| t.kind);
            self.g = G::Cc { x0: x, y0: y, tile, mode: 0 };
            if tile == Some(TileKind::Brightness) {
                self.g = G::Cc { x0: x, y0: y, tile, mode: 3 };
            }
            return;
        }
        if self.sw.target > 0.5 {
            let card = (0..self.slots.len()).find(|&i| self.sw_card(i).contains(x, y));
            self.g = G::Sw { x0: x, y0: y, card, mode: 0, scroll0: self.sw_scroll.v };
            return;
        }
        if self.phase == Phase::Lock {
            self.g = G::Lock { y0: y + self.lock.v };
            return;
        }
        if y < 26.0 {
            self.g = G::Pull { cc: x > 853.0, y0: y };
            return;
        }
        if y > 772.0 {
            if self.fg != Fg::Home && self.zoom.is_none() {
                let fg = self.fg;
                self.drag_snap = Some(self.render_fg(fg));
                self.drag_p = 0.0;
            }
            self.g = G::Bottom { y0: y, last_y: y, still: 0.0 };
            return;
        }
        if self.fg != Fg::Home {
            if self.app_dock.target > 0.5 {
                let (dr, items, _) = home::dock_layout(&self.recents, 0.0);
                if dr.contains(x, y) {
                    if let Some((i, it)) = items.iter().enumerate().find(|(_, it)| it.r.inset(-7.0).contains(x, y)) {
                        self.dock_scale[i].set(1.18);
                        self.g = G::Dock { x0: x, y0: y, id: it.id, r: it.r, dragging: false, in_app: true };
                        return;
                    }
                    self.g = G::Swallow;
                    return;
                }
                self.app_dock.set(0.0);
                self.g = G::Swallow;
                damage_all();
                return;
            }
            if let Fg::Split(..) = self.fg {
                if (x - self.split_x()).abs() < 16.0 {
                    self.g = G::Divider;
                    return;
                }
            }
            if let Some((slot, r)) = self.app_rects(self.fg).into_iter().find(|(_, r)| r.contains(x, y)) {
                self.focus = slot;
                self.g = G::App { slot };
                self.app_event(slot, r, &Ev::Down(x, y));
            }
            return;
        }
        // home
        let (dr, items, _) = home::dock_layout(&self.recents, 0.0);
        if dr.contains(x, y) {
            if let Some((i, it)) = items.iter().enumerate().find(|(_, it)| it.r.inset(-7.0).contains(x, y)) {
                self.dock_scale[i].set(1.18);
                self.g = G::Dock { x0: x, y0: y, id: it.id, r: it.r, dragging: false, in_app: false };
            } else {
                self.g = G::Swallow;
            }
            damage(dr.px().grow(40));
            return;
        }
        let target = self.home_target(x, y);
        if target != Target::None {
            self.press_target = target;
            self.press.set(0.9);
        }
        self.g = G::Home { x0: x, y0: y, target, paging: false, page0: self.page.v };
        damage_all();
    }

    fn home_target(&self, x: f32, y: f32) -> Target {
        let p = libm::roundf(self.page.v) as usize;
        for (i, id) in home::page_apps(p).iter().enumerate() {
            let r = home::grid_icon(p, i, self.page.v);
            if r.inset(-10.0).contains(x, y) {
                return Target::Grid(*id, r);
            }
        }
        for (i, r) in home::widget_rects(p, self.page.v).iter().enumerate() {
            if r.contains(x, y) {
                return Target::Widget(p, i, *r);
            }
        }
        Target::None
    }

    fn app_event(&mut self, slot: usize, r: Rect, e: &Ev) {
        let mut req = Req::default();
        if let Some(s) = self.slots.get_mut(slot) {
            if sched::run(s.pid, || s.app.event(e, r, &mut req)) {
                damage_all();
            }
        }
        self.handle_req(req);
    }

    fn on_drag(&mut self, x: f32, y: f32, dt: f32) {
        match self.g {
            G::Lock { y0 } => {
                let off = (y0 - y).max(0.0);
                self.lock.drag(off, dt);
                damage_all();
            }
            G::Home { x0, y0, target, mut paging, page0 } => {
                let dx = x - x0;
                if !paging && dx.abs() > 10.0 && dx.abs() > (y - y0).abs() {
                    paging = true;
                    self.press.set(1.0);
                    self.press_target = Target::None;
                }
                if !paging && (y - y0).abs() > 14.0 {
                    self.press.set(1.0);
                    self.press_target = Target::None;
                }
                if paging {
                    let mut p = page0 - dx / 1280.0;
                    let max = (PAGES - 1) as f32;
                    if p < 0.0 {
                        p = -rubber(-p * 1280.0, 1280.0) / 1280.0;
                    } else if p > max {
                        p = max + rubber((p - max) * 1280.0, 1280.0) / 1280.0;
                    }
                    self.page.drag(p, dt);
                    damage_all();
                }
                self.g = G::Home { x0, y0, target, paging, page0 };
            }
            G::Dock { x0, y0, id, r, dragging, in_app } => {
                let moved = (x - x0).abs() + (y - y0).abs() > 12.0;
                if in_app && (moved || dragging) {
                    self.drag_icon = Some((id, x, y));
                    self.g = G::Dock { x0, y0, id, r, dragging: true, in_app };
                    damage_all();
                } else if !in_app && moved {
                    for s in self.dock_scale.iter_mut() {
                        s.set(1.0);
                    }
                    self.g = G::Swallow;
                }
            }
            G::Pull { cc, y0 } => {
                let v = ((y - y0) / 460.0).clamp(0.0, 1.2);
                if cc { self.cc.drag(v, dt) } else { self.nc.drag(v, dt) }
                damage_all();
            }
            G::Bottom { y0, last_y, still } => {
                let moved = (y - last_y).abs() > 2.5;
                self.g = G::Bottom { y0, last_y: if moved { y } else { last_y }, still: if moved { 0.0 } else { still } };
                if self.drag_snap.is_some() {
                    self.drag_p = ((y0 - y) / 520.0).clamp(0.0, 0.85);
                    damage_all();
                }
            }
            G::App { slot } => {
                if let Some((_, r)) = self.app_rects(self.fg).into_iter().find(|(s, _)| *s == slot) {
                    self.app_event(slot, r, &Ev::Move(x, y));
                }
            }
            G::Divider => {
                self.split.drag((x / 1280.0).clamp(0.05, 0.95), dt);
                damage_all();
            }
            G::Cc { x0, y0, tile, mode } => {
                let (dx, dy) = (x - x0, y - y0);
                if mode == 3 {
                    if let Some(t) = home::cc_tiles(0.0).iter().find(|t| t.kind == TileKind::Brightness) {
                        theme::t().brightness = ((x - t.r.x) / t.r.w).clamp(0.15, 1.0);
                        damage_all();
                    }
                } else if mode == 0 && dy < -12.0 && dy.abs() > dx.abs() {
                    self.g = G::Cc { x0, y0, tile, mode: 2 };
                } else if mode == 0 && (dx.abs() > 12.0 || dy.abs() > 12.0) {
                    self.g = G::Cc { x0, y0, tile, mode: 1 };
                }
                if let G::Cc { mode: 2, .. } = self.g {
                    self.cc.drag((1.0 + dy / 460.0).clamp(0.0, 1.0), dt);
                    damage_all();
                }
            }
            G::Nc { x0, y0, card, mode } => {
                let (dx, dy) = (x - x0, y - y0);
                let mut m = mode;
                if m == 0 && card.is_some() && dx.abs() > 12.0 && dx.abs() > dy.abs() {
                    m = 1;
                } else if m == 0 && dy.abs() > 12.0 {
                    m = 2;
                }
                if m == 1 {
                    if let Some(id) = card {
                        self.nc_offset(id).drag(dx, dt);
                    }
                } else if m == 2 {
                    self.nc.drag((1.0 + dy.min(0.0) / 600.0).clamp(0.0, 1.0), dt);
                }
                self.g = G::Nc { x0, y0, card, mode: m };
                damage_all();
            }
            G::Sw { x0, y0, card, mode, scroll0 } => {
                let (dx, dy) = (x - x0, y - y0);
                let mut m = mode;
                if m == 0 && dx.abs() > 12.0 && dx.abs() > dy.abs() {
                    m = 1;
                } else if m == 0 && card.is_some() && dy < -12.0 {
                    m = 2;
                }
                if m == 1 {
                    let n = self.slots.len().max(1) as f32;
                    let s = (scroll0 - dx / 592.0).clamp(-0.4, n - 0.6);
                    self.sw_scroll.drag(s, dt);
                }
                self.g = G::Sw { x0, y0, card, mode: m, scroll0 };
                damage_all();
            }
            G::None | G::Swallow => {}
        }
        self.on_hover(x, y);
    }

    fn nc_offset(&mut self, id: u32) -> &mut Spring {
        if let Some(i) = self.nc_dx.iter().position(|(n, _)| *n == id) {
            return &mut self.nc_dx[i].1;
        }
        self.nc_dx.push((id, Spring::smooth(0.0).eps(0.3)));
        &mut self.nc_dx.last_mut().unwrap().1
    }

    fn on_up(&mut self, x: f32, y: f32) {
        for s in self.dock_scale.iter_mut() {
            s.set(1.0);
        }
        match self.g {
            G::Lock { .. } => {
                if self.lock.v > 170.0 || self.lock.vel > 900.0 {
                    self.lock.set(820.0);
                    log!("shell: unlock");
                } else {
                    self.lock.set(0.0);
                }
            }
            G::Home { target, paging, .. } => {
                self.press.set(1.0);
                if paging {
                    let proj = self.page.v + self.page.vel * 0.18;
                    let t = libm::roundf(proj).clamp(0.0, (PAGES - 1) as f32);
                    self.page.set(t);
                } else {
                    match target {
                        Target::Grid(id, r) => self.open_app(id, r),
                        Target::Widget(p, i, r) => {
                            let id = if p == 0 {
                                [AppId::Clock, AppId::Calendar, AppId::Monitor, AppId::Notes, AppId::Photos][i]
                            } else {
                                [AppId::Clock, AppId::Reminders, AppId::Settings][i]
                            };
                            self.open_app(id, r);
                        }
                        Target::None => {}
                    }
                }
                self.press_target = Target::None;
            }
            G::Dock { id, r, dragging, in_app, .. } => {
                self.drag_icon = None;
                if dragging && in_app {
                    let cur = match self.fg {
                        Fg::Full(i) => Some(i),
                        Fg::Split(l, r) => Some(if x < self.split_x() { r } else { l }),
                        Fg::Home => None,
                    };
                    let new = self.slot_of(id);
                    self.touch_recent(id);
                    match cur {
                        Some(c) if c != new && (x < 320.0 || x > 960.0) => {
                            self.fg = if x < 320.0 { Fg::Split(new, c) } else { Fg::Split(c, new) };
                            self.split.snap(if x < 320.0 { 0.0 } else { 1.0 });
                            self.split.set(0.5);
                            self.focus = new;
                            log!("shell: split view {} | {}", self.slot_name(self.fg, 0), self.slot_name(self.fg, 1));
                        }
                        _ => {
                            let r2 = Rect::new(x - 29.0, y - 29.0, 58.0, 58.0);
                            self.open_app(id, r2);
                        }
                    }
                    self.app_dock.set(0.0);
                } else if !dragging {
                    self.open_app(id, r);
                }
                damage_all();
            }
            G::Pull { cc, .. } => {
                let s = if cc { &mut self.cc } else { &mut self.nc };
                let open = s.v > 0.3 || s.vel > 1.2;
                s.set(if open { 1.0 } else { 0.0 });
                if open {
                    log!("shell: {} open", if cc { "control center" } else { "notification center" });
                    if !cc {
                        self.banner = None;
                        self.banner_y.snap(0.0);
                    }
                }
            }
            G::Bottom { y0, .. } => {
                let dy = y0 - y;
                if self.drag_snap.is_some() {
                    let card = self.drag_card();
                    if dy > 110.0 {
                        self.go_home(Some(card));
                    } else if dy > 24.0 {
                        self.drag_snap = None;
                        self.app_dock.set(1.0);
                        self.bounce_back(card);
                    } else {
                        self.drag_snap = None;
                        self.bounce_back(card);
                    }
                    self.drag_p = 0.0;
                } else if self.fg == Fg::Home && self.zoom.is_none() && dy > 60.0 {
                    self.open_switcher(None);
                }
            }
            G::App { slot } => {
                if let Some((_, r)) = self.app_rects(self.fg).into_iter().find(|(s, _)| *s == slot) {
                    self.app_event(slot, r, &Ev::Up(x, y));
                }
            }
            G::Divider => {
                let v = self.split.v;
                if let Fg::Split(l, r) = self.fg {
                    if v < 0.16 {
                        self.fg = Fg::Full(r);
                        self.split.snap(0.5);
                    } else if v > 0.84 {
                        self.fg = Fg::Full(l);
                        self.split.snap(0.5);
                    } else {
                        let snaps = [1.0 / 3.0, 0.5, 2.0 / 3.0];
                        let t = *snaps.iter().min_by(|a, b| ((*a - v).abs()).partial_cmp(&(*b - v).abs()).unwrap()).unwrap();
                        self.split.set(t);
                    }
                }
                damage_all();
            }
            G::Cc { tile, mode, x0, y0 } => {
                if mode == 2 {
                    let open = self.cc.v > 0.6 && self.cc.vel > -1.0;
                    self.cc.set(if open { 1.0 } else { 0.0 });
                } else if mode == 0 {
                    match tile {
                        None => self.cc.set(0.0),
                        Some(k) => self.cc_tap(k, x0, y0),
                    }
                }
                damage_all();
            }
            G::Nc { card, mode, x0, y0 } => {
                if mode == 1 {
                    if let Some(id) = card {
                        let s = self.nc_offset(id);
                        if s.v.abs() > 150.0 || s.vel.abs() > 900.0 {
                            let t = if s.v > 0.0 { 1400.0 } else { -1400.0 };
                            s.set(t);
                        } else {
                            s.set(0.0);
                        }
                    }
                } else if mode == 2 {
                    let open = self.nc.v > 0.75;
                    self.nc.set(if open { 1.0 } else { 0.0 });
                } else if self.nc_clear_rect().contains(x0, y0) {
                    data::d().notifs.clear();
                    self.nc_dx.clear();
                } else if card.is_none() {
                    self.nc.set(0.0);
                }
                damage_all();
            }
            G::Sw { card, mode, .. } => {
                if mode == 1 {
                    let t = libm::roundf(self.sw_scroll.v + self.sw_scroll.vel * 0.15).clamp(0.0, self.slots.len().saturating_sub(1) as f32);
                    self.sw_scroll.set(t);
                } else if mode == 2 {
                    if let Some(i) = card {
                        let dy = y - match self.g {
                            G::Sw { y0, .. } => y0,
                            _ => y,
                        };
                        if dy < -110.0 {
                            let r = self.sw_card(i).offset(0.0, dy);
                            if let Some(img) = self.slots[i].thumb.take() {
                                let mut s = Spring::smooth(0.0);
                                s.set(1.0);
                                self.fly = Some((img, r, s));
                            }
                            self.close_slot(i);
                        }
                    }
                } else if let Some(i) = card {
                    let r = self.sw_card(i);
                    let img = self.slots[i].thumb.clone().unwrap_or_else(|| self.render_fg(Fg::Full(i)));
                    let mut t = Spring::smooth(0.0);
                    t.set(1.0);
                    self.zoom = Some(Zoom { img, a: r, b: full(), t });
                    self.fg = Fg::Full(i);
                    self.focus = i;
                    let id = self.slots[i].app.id();
                    self.touch_recent(id);
                    self.sw.snap(0.0);
                    log!("shell: switch to {}", id.name());
                } else {
                    self.sw.set(0.0);
                }
                damage_all();
            }
            G::None | G::Swallow => {}
        }
        damage_all();
    }

    fn slot_name(&self, fg: Fg, side: usize) -> &'static str {
        match fg {
            Fg::Split(l, r) => self.slots[if side == 0 { l } else { r }].app.id().name(),
            _ => "",
        }
    }

    fn bounce_back(&mut self, from: Rect) {
        let fg = self.fg;
        let img = self.render_fg(fg);
        let mut t = Spring::smooth(0.0);
        t.set(1.0);
        self.zoom = Some(Zoom { img, a: from, b: full(), t });
    }

    fn drag_card(&self) -> Rect {
        let p = self.drag_p;
        full().scale_about_center(1.0 - 0.55 * p).offset(0.0, -p * 160.0)
    }

    fn cc_tap(&mut self, k: TileKind, x: f32, y: f32) {
        let th = theme::t();
        let tiles = home::cc_tiles(0.0);
        let tile = tiles.iter().find(|t| t.kind == k).unwrap();
        match k {
            TileKind::Dark => th.dark = !th.dark,
            TileKind::Fps => th.fps = !th.fps,
            TileKind::Accent => {
                for i in 0..theme::ACCENTS.len() {
                    if home::accent_dot(tile, i).inset(-6.0).contains(x, y) {
                        th.accent = i;
                    }
                }
            }
            TileKind::Wallpaper => {
                for i in 0..3 {
                    if home::wallpaper_thumb(tile, i).inset(-4.0).contains(x, y) {
                        th.wallpaper = i;
                    }
                }
            }
            TileKind::Lock => {
                self.cc.snap(0.0);
                self.phase = Phase::Lock;
                self.lock.snap(0.0);
                self.go_home(None);
                self.zoom = None;
                log!("shell: locked");
            }
            TileKind::App(id) => {
                self.cc.set(0.0);
                if self.fg != Fg::Home {
                    self.fg = Fg::Home;
                }
                let r = tile.r;
                self.open_app(id, r);
            }
            TileKind::Brightness | TileKind::Conn => {}
        }
        log!("shell: cc tile {:?}", k);
    }

    fn nc_card_rect(&self, i: usize) -> Rect {
        Rect::new(380.0, 226.0 + i as f32 * 104.0 + (1.0 - self.nc.v) * -800.0 - self.nc_scroll, 520.0, 92.0)
    }
    fn nc_clear_rect(&self) -> Rect {
        Rect::new(820.0, 180.0 + (1.0 - self.nc.v) * -800.0, 80.0, 30.0)
    }
    fn nc_card_at(&self, x: f32, y: f32) -> Option<u32> {
        let d = data::d();
        d.notifs.iter().enumerate().find(|(i, _)| self.nc_card_rect(*i).contains(x, y)).map(|(_, n)| n.id)
    }

    // ------------------------------------------------------------ time
    pub fn tick(&mut self, dt: f32, _p: (f32, f32)) -> bool {
        sched::run(sched::SHELL, || self.tick_inner(dt))
    }

    fn tick_inner(&mut self, dt: f32) -> bool {
        let mut busy = false;
        if self.phase == Phase::Boot {
            self.boot_t += dt;
            // pre-render icons (grid, dock, small) while the logo shows:
            // ~5 ms each, so a few per frame keeps the boot animation smooth
            let n = apps::ALL.len();
            let k = ((self.boot_t / 2.0) * (3 * n) as f32) as usize;
            for i in 0..k.min(3 * n) {
                crate::icons::get(apps::ALL[i % n], [128, 116, 56][i / n]);
            }
            if self.boot_t > 2.4 {
                self.phase = Phase::Lock;
                log!("shell: boot animation done → lock screen");
            }
            damage_all();
            return true;
        }
        // appearance changes from Settings / Control Center
        let th = theme::t();
        if (th.wallpaper, th.dark) != self.seen_wall {
            self.seen_wall = (th.wallpaper, th.dark);
            compositor::set_wallpaper(th.wallpaper, th.dark);
            if self.thumbs_dark != th.dark {
                self.make_thumbs();
            }
            damage_all();
        }
        if th.brightness != self.seen_bright || th.fps != self.seen_fps {
            self.seen_bright = th.brightness;
            self.seen_fps = th.fps;
            damage_all();
        }
        let now = crate::time::now();
        if now.min != self.last_min {
            self.last_min = now.min;
            damage_all();
        }
        // lock → home
        if self.phase == Phase::Lock {
            busy |= self.lock.step(dt);
            if self.lock.target > 800.0 && self.lock.v > 790.0 {
                self.phase = Phase::Home;
                self.lock.snap(0.0);
                log!("shell: home screen");
            }
            if busy {
                damage_all();
            }
        }
        let mut anim = false;
        anim |= self.page.step(dt);
        anim |= self.press.step(dt);
        anim |= self.cc.step(dt);
        anim |= self.nc.step(dt);
        anim |= self.sw.step(dt);
        anim |= self.sw_scroll.step(dt);
        anim |= self.app_dock.step(dt);
        anim |= self.split.step(dt);
        anim |= self.banner_y.step(dt);
        let mut dock_anim = false;
        for s in self.dock_scale.iter_mut() {
            dock_anim |= s.step(dt);
        }
        if dock_anim {
            let (dr, _, _) = home::dock_layout(&self.recents, self.dock_y_off());
            damage(dr.px().grow(40));
        }
        for (_, s) in self.nc_dx.iter_mut() {
            anim |= s.step(dt);
        }
        // dismissed notifications
        let gone: Vec<u32> = self.nc_dx.iter().filter(|(_, s)| s.target.abs() > 1000.0 && s.v.abs() > 1200.0).map(|(id, _)| *id).collect();
        if !gone.is_empty() {
            data::d().notifs.retain(|n| !gone.contains(&n.id));
            self.nc_dx.retain(|(id, _)| !gone.contains(id));
            anim = true;
        }
        if let Some(z) = &mut self.zoom {
            anim |= z.t.step(dt);
            if !z.t.moving() {
                self.zoom = None;
                anim = true;
            }
        }
        if let Some((_, _, s)) = &mut self.fly {
            anim |= s.step(dt);
            if !s.moving() {
                self.fly = None;
            }
        }
        if self.banner.is_some() {
            self.banner_t -= dt;
            if self.banner_t < 0.0 {
                self.banner_y.set(0.0);
                if self.banner_y.v < 0.01 {
                    self.banner = None;
                }
            }
            anim = true;
        }
        if self.sw.target < 0.5 && self.sw.v < 0.01 {
            self.sw_from = None;
        }
        // hold-to-switcher during a bottom swipe
        if let G::Bottom { y0, last_y, still } = self.g {
            let s = still + dt;
            self.g = G::Bottom { y0, last_y, still: s };
            if self.drag_snap.is_some() && y0 - last_y > 80.0 && s > 0.22 {
                let card = self.drag_card();
                self.open_switcher(Some(card));
                self.g = G::Swallow;
                anim = true;
            }
        }
        // apps
        let fg_slots: Vec<usize> = self.app_rects(self.fg).iter().map(|(s, _)| *s).collect();
        let mut reqs = Vec::new();
        for (i, s) in self.slots.iter_mut().enumerate() {
            let mut req = Req::default();
            let r = sched::run(s.pid, || s.app.tick(dt, &mut req));
            if r && fg_slots.contains(&i) {
                damage_all();
            }
            reqs.push(req);
        }
        for r in reqs {
            self.handle_req(r);
        }
        if anim {
            damage_all();
        }
        busy || anim || dock_anim || self.press.moving()
    }

    // ------------------------------------------------------------ drawing
    pub fn draw(&mut self, c: &mut Canvas) {
        sched::run(sched::SHELL, || self.draw_inner(c));
    }

    fn draw_apps(&mut self, c: &mut Canvas, fg: Fg) {
        let rects = self.app_rects(fg);
        for (slot, r) in &rects {
            let old = c.set_clip(c.clip.intersect(&r.px()));
            if !c.clip.is_empty() {
                let s = &mut self.slots[*slot];
                sched::run(s.pid, || s.app.draw(c, *r));
            }
            c.set_clip(old);
        }
        if let Fg::Split(..) = fg {
            let x = self.split_x();
            c.fill_rect(Rect::new(x - 3.0, 0.0, 6.0, 800.0), 0xff00_0000);
            let h = Rect::new(x - 2.5, 370.0, 5.0, 60.0);
            c.fill_shape(h, 2.5, &Paint::Solid(hexa(0xffffff, 0.55)));
        }
    }

    fn draw_home(&mut self, c: &mut Canvas, rise: f32) {
        let page = self.page.v;
        let saved = c.clip;
        let _ = saved;
        home::draw_widgets(c, page);
        for p in 0..PAGES {
            for (i, id) in home::page_apps(p).iter().enumerate() {
                let r = home::grid_icon(p, i, page).offset(0.0, rise);
                if r.right() < -20.0 || r.x > 1300.0 {
                    continue;
                }
                let pressed = matches!(self.press_target, Target::Grid(t, _) if t == *id);
                let s = if pressed { self.press.v } else { 1.0 };
                home::draw_icon(c, *id, r, s, if pressed { (1.0 - self.press.v) * 2.0 } else { 0.0 });
                home::icon_label(c, *id, r);
            }
        }
        // page dots
        for p in 0..PAGES {
            let active = 1.0 - (page - p as f32).abs().min(1.0);
            c.fill_circle(640.0 - 9.0 + p as f32 * 18.0, 680.0, 4.0, rgba(255, 255, 255, 0.38 + 0.6 * active));
        }
        self.draw_dock(c, 0.0, false);
    }

    fn draw_dock(&mut self, c: &mut Canvas, y_off: f32, live: bool) {
        let (dr, items, div_x) = home::dock_layout(&self.recents, y_off);
        if dr.y > 820.0 {
            return;
        }
        if live {
            c.glass_live(dr, 32.0, GlassKind::Regular, theme::t().dark, true);
        } else {
            home::wall_glass(c, dr, 32.0, GlassKind::Clear);
        }
        if div_x > 0.0 {
            c.fill_rect(Rect::new(div_x, dr.y + 18.0, 1.0, dr.h - 36.0), rgba(255, 255, 255, 0.30));
        }
        for (i, it) in items.iter().enumerate() {
            let s = self.dock_scale[i].v;
            let r = it.r.offset(0.0, -(s - 1.0) * it.r.h / 2.0);
            home::draw_icon(c, it.id, r, s, 0.0);
            if self.slots.iter().any(|sl| sl.app.id() == it.id) {
                c.fill_circle(it.r.cx(), dr.bottom() - 6.0, 2.0, rgba(255, 255, 255, 0.8));
            }
        }
    }

    fn draw_card(c: &mut Canvas, img: &Image, r: Rect, radius: f32, shadow: bool) {
        if shadow {
            c.shadow(r, radius, 14.0, 40.0, 0.35);
        }
        c.blit_scaled(img, r.px(), 255, Some(Shape::new(r, radius)));
    }

    fn draw_inner(&mut self, c: &mut Canvas) {
        let dark = theme::t().dark;
        if self.phase == Phase::Boot {
            let t = self.boot_t;
            c.fill_irect(c.full(), 0xff00_0000);
            let a = if t < 0.9 { ease_out(t / 0.9) } else if t < 1.7 { 1.0 } else { 1.0 - ((t - 1.7) / 0.5).min(1.0) };
            let s = 0.92 + 0.08 * ease_out(t / 1.2);
            let lr = Rect::new(640.0 - 60.0 * s, 330.0 - 60.0 * s, 120.0 * s, 120.0 * s);
            c.blit_scaled(&self.logo, lr.px(), (a * 255.0) as u32, None);
            let tw = text::measure("Prism", st(F::Thin, 30.0, 0.12));
            let a8 = (a * 255.0) as u32;
            text::draw(c, 640.0 - tw / 2.0, 460.0, "Prism", st(F::Thin, 30.0, 0.12), crate::gfx::scale(0xffff_ffff, a8));
            return;
        }
        // ---------------- base layer
        let unlocking = if self.phase == Phase::Lock { (self.lock.v / 800.0).clamp(0.0, 1.0) } else { 1.0 };
        let in_switcher = self.sw.v > 0.001 || self.sw.target > 0.5;
        // While only an overlay (CC, NC) or the open/close zoom moves, the base
        // layer is static: draw it once, then restore it from a snapshot.
        let overlay_anim = self.cc.moving() || self.nc.moving() || self.zoom.is_some();
        let base_static = self.phase == Phase::Home && !in_switcher && self.drag_snap.is_none() && !self.press.moving() && !self.page.moving() && self.dock_scale.iter().all(|s| !s.moving());
        let use_cache = overlay_anim && base_static;
        if !use_cache && self.base_valid {
            self.base_valid = false;
            damage_all();
        }
        // the notification sheet is opaque above its rounded bottom edge:
        // don't draw anything there
        let saved_clip = c.clip;
        if self.nc.v > 0.001 {
            let covered = ((self.nc.v.clamp(0.0, 1.0) - 1.0) * 800.0 + 800.0 - 40.0) * 2.0;
            let mut cl = c.clip;
            cl.y0 = cl.y0.max(covered as i32);
            if cl.y0 >= cl.y1 {
                cl = IRect::EMPTY;
            }
            c.set_clip(cl);
        }
        let cc_dim = if self.cc.v > 0.001 { 0.30 * self.cc.v.clamp(0.0, 1.0) } else { 0.0 };
        if use_cache && self.base_valid {
            if cc_dim > 0.0 {
                c.copy_from_dimmed(&self.base_cache, c.clip, ((1.0 - cc_dim) * 255.0) as u32);
                self.cc_dimmed = true;
            } else {
                c.copy_from(&self.base_cache, c.clip);
            }
        } else if self.fg != Fg::Home && self.zoom.is_none() && self.drag_snap.is_none() {
            let fg = self.fg;
            self.draw_apps(c, fg);
        } else if !in_switcher {
            if self.phase == Phase::Lock {
                c.fill_irect(c.clip, rgba(0, 0, 0, 0.18 * (1.0 - unlocking)));
                if unlocking > 0.02 {
                    self.draw_home(c, 40.0 * (1.0 - ease_out(unlocking)));
                }
            } else {
                self.draw_home(c, 0.0);
            }
        }
        if use_cache && !self.base_valid {
            if c.clip == c.full() && saved_clip == c.full() {
                c.snapshot(&mut self.base_cache);
                self.base_valid = true;
            } else {
                damage_all();
            }
        }
        c.set_clip(saved_clip);
        if let Some(img) = &self.drag_snap {
            let r = self.drag_card();
            let rad = 24.0 + 10.0 * self.drag_p;
            Self::draw_card(c, img, r, rad, true);
        }
        if let Some(z) = &self.zoom {
            let t = z.t.v.clamp(-0.1, 1.1);
            let r = z.a.lerp(&z.b, t);
            let rad = z.a.w.min(z.a.h) * 0.22 * (1.0 - t) + 24.0 * t * (1.0 - t * t * t * 0.0);
            Self::draw_card(c, &z.img, r, rad.max(0.0), t < 0.98);
        }
        // ---------------- lock layer
        if self.phase == Phase::Lock {
            let n = &data::d().notifs;
            home::lock_screen(c, self.lock.v, n);
        }
        // ---------------- overlays
        if self.fg != Fg::Home && self.app_dock.v > 0.01 && self.zoom.is_none() {
            let y = (1.0 - self.app_dock.v) * 120.0;
            self.draw_dock(c, y, true);
        }
        if let Some((id, x, y)) = self.drag_icon {
            if x < 320.0 || x > 960.0 {
                let zone = if x < 320.0 { Rect::new(12.0, 36.0, 400.0, 752.0) } else { Rect::new(868.0, 36.0, 400.0, 752.0) };
                c.glass_live(zone, 24.0, GlassKind::Clear, dark, false);
                text::draw_in(c, zone, "Drop for Split View", st(F::Semibold, 15.0, 0.0), label(), Align::Center);
            }
            home::draw_icon(c, id, Rect::new(x - 32.0, y - 32.0, 64.0, 64.0), 1.12, 0.0);
        }
        if in_switcher {
            self.draw_switcher(c);
        }
        if self.cc.v > 0.001 {
            self.draw_cc(c);
        }
        if self.nc.v > 0.001 {
            self.draw_nc(c);
        }
        if let Some(id) = self.banner {
            if let Some(n) = data::d().notifs.iter().find(|n| n.id == id) {
                let r = Rect::new(400.0, -100.0 + self.banner_y.v * 136.0, 480.0, 92.0);
                home::notif_card(c, r, n, true);
            }
        }
        // ---------------- status bar
        let on_wall = self.fg == Fg::Home || self.zoom.is_some() || self.phase == Phase::Lock || self.cc.v > 0.5 || self.nc.v > 0.5 || in_switcher || self.drag_snap.is_some();
        if self.nc.v < 0.5 {
            home::status_bar(c, on_wall || dark, self.cpu);
        }
        if self.fg != Fg::Home && self.zoom.is_none() && self.drag_snap.is_none() && self.app_dock.v < 0.01 && !in_switcher {
            home::home_indicator(c, if dark { 0xffff_ffff } else { 0xff1c_1c1e }, 0.0);
        }
        if theme::t().fps {
            let s = data::d();
            let r = Rect::new(16.0, 756.0, 200.0, 28.0);
            c.glass_live(r, 14.0, GlassKind::Thick, true, false);
            let txt = format!("{:.0} fps · {:.1} ms · CPU {:.0}%", s.sys.fps, s.sys.frame_ms, s.sys.cpu * 100.0);
            text::draw_in(c, r, &txt, st(F::Semibold, 12.0, 0.0), 0xffff_ffff, Align::Center);
        }
        // pointer (iPadOS-style translucent disc)
        let pr = if self.down { 9.0 } else { 11.0 };
        c.fill_circle(self.px, self.py, pr + 1.0, rgba(0, 0, 0, 0.16));
        c.fill_circle(self.px, self.py, pr, rgba(235, 235, 240, if self.down { 0.75 } else { 0.55 }));
    }

    fn draw_switcher(&mut self, c: &mut Canvas) {
        let p = ease_out(self.sw.v);
        let w = WALL.get();
        let dark = theme::t().dark;
        c.glass(Rect::new(-40.0, -40.0, 1360.0, 880.0), 0.0, GlassKind::Thick, true, &Backdrop::Full(&w.blur), false);
        c.fill_irect(c.clip, rgba(0, 0, 0, 0.18 * p));
        if self.slots.is_empty() {
            text::draw_in(c, Rect::new(0.0, 360.0, 1280.0, 40.0), "No apps open", st(F::Semibold, 20.0, 0.0), hexa(0xffffff, 0.8), Align::Center);
        }
        for i in 0..self.slots.len() {
            let mut r = self.sw_card(i);
            if let Some((fi, from)) = self.sw_from {
                if fi == i {
                    r = from.lerp(&r, p);
                }
            }
            if let G::Sw { card: Some(ci), mode: 2, y0, .. } = self.g {
                if ci == i {
                    r = r.offset(0.0, (self.py - y0).min(0.0));
                }
            }
            if r.right() < -40.0 || r.x > 1320.0 {
                continue;
            }
            let id = self.slots[i].app.id();
            if self.slots[i].thumb.is_none() {
                let t = self.render_fg(Fg::Full(i));
                self.slots[i].thumb = Some(t);
            }
            let img = self.slots[i].thumb.as_ref().unwrap();
            Self::draw_card(c, img, r, 24.0, true);
            c.stroke_shape(r, 24.0, hexa(0xffffff, 0.22), 1);
            home::draw_icon(c, id, Rect::new(r.x + 2.0, r.y - 44.0, 32.0, 32.0), 1.0, 0.0);
            text::draw_shadowed(c, r.x + 44.0, r.y - 22.0, id.name(), st(F::Semibold, 15.0, 0.0), 0xffff_ffff);
        }
        if let Some((img, r, s)) = &self.fly {
            let rr = r.offset(0.0, -s.v * 500.0).scale_about_center(1.0 - 0.2 * s.v);
            c.blit_scaled(img, rr.px(), ((1.0 - s.v).max(0.0) * 255.0) as u32, Some(Shape::new(rr, 24.0)));
        }
        let _ = dark;
        text::draw_in(c, Rect::new(0.0, 640.0, 1280.0, 30.0), "Swipe a card up to close · tap to open", st(F::Medium, 13.0, 0.0), hexa(0xffffff, 0.7 * p), Align::Center);
    }

    fn draw_cc(&mut self, c: &mut Canvas) {
        let v = self.cc.v.clamp(0.0, 1.2);
        if !core::mem::take(&mut self.cc_dimmed) {
            c.fill_irect(c.clip, rgba(0, 0, 0, 0.30 * v.min(1.0)));
        }
        let dy = -(1.0 - v) * 560.0;
        if v < 0.02 {
            return;
        }
        // header
        let tiles = home::cc_tiles(dy);
        for t in &tiles {
            home::draw_tile(c, t, &self.thumbs);
        }
    }

    fn draw_nc(&mut self, c: &mut Canvas) {
        let v = self.nc.v.clamp(0.0, 1.0);
        let dy = -(1.0 - v) * 800.0;
        let w = WALL.get();
        let sheet = Rect::new(0.0, dy - 40.0, 1280.0, 840.0);
        c.glass(sheet, 40.0, GlassKind::Thick, true, &Backdrop::Full(&w.blur), false);
        let now = crate::time::now();
        let t = home::hm(&now);
        let tw = text::measure(&t, st(F::Thin, 72.0, -0.02));
        text::draw_shadowed(c, 640.0 - tw / 2.0, 120.0 + dy, &t, st(F::Thin, 72.0, -0.02), 0xffff_ffff);
        let date = format!("{}, {} {}", crate::time::WDAYS[now.wday as usize], crate::time::MONTHS[now.month as usize - 1], now.day);
        let dw = text::measure(&date, st(F::Semibold, 17.0, 0.0));
        text::draw_shadowed(c, 640.0 - dw / 2.0, 150.0 + dy, &date, st(F::Semibold, 17.0, 0.0), 0xffff_ffff);
        text::draw_shadowed(c, 382.0, 202.0 + dy, "Notifications", st(F::Bold, 22.0, -0.01), 0xffff_ffff);
        let notifs = &data::d().notifs;
        if notifs.is_empty() {
            text::draw_in(c, Rect::new(0.0, 300.0 + dy, 1280.0, 40.0), "No Notifications", st(F::Semibold, 17.0, 0.0), hexa(0xffffff, 0.7), Align::Center);
        } else {
            let cr = self.nc_clear_rect();
            c.fill_shape(cr, 15.0, &Paint::Solid(hexa(0xffffff, 0.18)));
            text::draw_in(c, cr, "Clear", st(F::Semibold, 13.0, 0.0), 0xffff_ffff, Align::Center);
        }
        let ids: Vec<u32> = notifs.iter().map(|n| n.id).collect();
        for (i, id) in ids.iter().enumerate() {
            let dx = self.nc_dx.iter().find(|(n, _)| n == id).map(|(_, s)| s.v).unwrap_or(0.0);
            let r = self.nc_card_rect(i).offset(dx, 0.0);
            if r.y > 820.0 {
                break;
            }
            let n = &data::d().notifs[i];
            home::notif_card(c, r, n, false); // sheet is static glass over the wallpaper: no live blur needed
        }
        home::home_indicator(c, 0xffff_ffff, dy);
    }
}
