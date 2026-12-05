//! Terminal: a small shell over the in-memory filesystem and kernel stats.
use super::{body, App, AppId, Req, ALL};
use crate::data::{self, base, join};
use crate::gfx::{hexa, Canvas, Rect};
use crate::input::{key, Ev};
use crate::text::{self, st, F};
use crate::ui;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub struct Terminal {
    lines: Vec<String>,
    input: String,
    cwd: String,
    hist: Vec<String>,
    hidx: usize,
    blink: f32,
}

const SIZE: f32 = 14.0;
const CW: f32 = SIZE * 0.66;
const LH: f32 = SIZE * 1.45;

impl Terminal {
    pub fn new() -> Terminal {
        let mut t = Terminal { lines: Vec::new(), input: String::new(), cwd: "/".into(), hist: Vec::new(), hidx: 0, blink: 0.0 };
        t.lines.push(format!("Prism {} terminal — type 'help'", env!("CARGO_PKG_VERSION")));
        t.lines.push(String::new());
        t
    }
    fn prompt(&self) -> String {
        format!("prism:{}$ ", self.cwd)
    }
    fn out(&mut self, s: &str) {
        for l in s.split('\n') {
            self.lines.push(l.into());
        }
    }
    fn run(&mut self, cmd: &str, req: &mut Req) {
        let mut parts = cmd.split_whitespace();
        let Some(c) = parts.next() else { return };
        let args: Vec<&str> = parts.collect();
        let fs = &mut data::d().fs;
        let cwd = self.cwd.clone();
        let path = |a: &str| join(&cwd, a);
        match c {
            "help" => self.out("commands: ls cd pwd cat echo mkdir touch rm uname uptime free ps date dmesg\n          neofetch open notify history clear help\n  echo text > file   writes a file"),
            "ls" => {
                let p = args.first().map(|a| path(a)).unwrap_or(self.cwd.clone());
                if !fs.is_dir(&p) {
                    return self.out(&format!("ls: {}: no such directory", p));
                }
                let v: Vec<String> = fs.list(&p).iter().map(|(n, d, _)| if *d { format!("{}/", n) } else { n.clone() }).collect();
                self.out(&v.join("  "));
            }
            "cd" => {
                let p = args.first().map(|a| path(a)).unwrap_or("/".into());
                if fs.is_dir(&p) { self.cwd = p } else { self.out(&format!("cd: {}: no such directory", p)) }
            }
            "pwd" => self.out(&self.cwd.clone()),
            "cat" => match args.first().map(|a| path(a)).and_then(|p| fs.read(&p).map(|s| s.to_string())) {
                Some(s) => self.out(&s),
                None => self.out("cat: no such file"),
            },
            "echo" => {
                let s = args.join(" ");
                if let Some((text, file)) = s.split_once('>') {
                    let p = path(file.trim());
                    if !fs.write(&p, text.trim()) {
                        self.out("echo: cannot write there");
                    }
                } else {
                    self.out(&s);
                }
            }
            "mkdir" | "touch" | "rm" => {
                for a in &args {
                    let p = path(a);
                    let ok = match c {
                        "mkdir" => fs.mkdir(&p),
                        "touch" => fs.find(&p).is_some() || fs.write(&p, ""),
                        _ => fs.rm(&p),
                    };
                    if !ok {
                        self.out(&format!("{}: {}: failed", c, base(&p)));
                    }
                }
            }
            "uname" => self.out(concat!("Prism ", env!("CARGO_PKG_VERSION"), " aarch64 (no_std Rust kernel, UEFI boot)")),
            "uptime" => {
                let s = crate::arch::uptime_us() / 1_000_000;
                self.out(&format!("up {}:{:02}:{:02}, 1 cpu, load {:.0}%", s / 3600, s / 60 % 60, s % 60, data::d().sys.cpu * 100.0))
            }
            "free" => {
                let m = crate::mem::stats();
                self.out(&format!("RAM   {:>6} MiB\nheap  {:>6} MiB total, {:.1} MiB used", m.ram_total >> 20, m.heap_total >> 20, m.heap_used as f32 / 1048576.0));
            }
            "ps" => {
                self.out("  PID  CPU%   TIME     NAME");
                let rows: Vec<String> = crate::sched::tasks().iter().map(|t| format!("{:>5} {:>5.1} {:>6.2}s   {}", t.pid, t.pct, t.total_us as f32 / 1e6, t.name)).collect();
                for r in rows {
                    self.out(&r);
                }
            }
            "date" => {
                let n = crate::time::now();
                self.out(&format!("{} {} {} {:02}:{:02}:{:02} {}", &crate::time::WDAYS[n.wday as usize][..3], &crate::time::MONTHS[n.month as usize - 1][..3], n.day, n.hour, n.min, n.sec, n.year));
            }
            "dmesg" => {
                let h = crate::serial::history();
                let v: Vec<&str> = h.lines().filter(|l| l.starts_with('[')).collect();
                for l in v.iter().skip(v.len().saturating_sub(24)) {
                    self.out(l);
                }
            }
            "neofetch" => {
                let m = crate::mem::stats();
                let s = crate::arch::uptime_us() / 1_000_000;
                let info = [
                    String::from("prism@tablet"),
                    String::from("------------"),
                    String::from(concat!("OS: Prism ", env!("CARGO_PKG_VERSION"), " aarch64")),
                    String::from("Kernel: no_std Rust, own MMU/GIC/virtio"),
                    format!("Uptime: {}m {}s", s / 60, s % 60),
                    String::from("Display: 2560x1600 (@2x)"),
                    format!("Memory: {:.0}MiB / {}MiB", m.heap_used as f32 / 1048576.0, m.ram_total >> 20),
                    format!("FPS: {:.0}", data::d().sys.fps),
                ];
                let art = ["      /\\      ", "     /  \\     ", "    / /\\ \\    ", "   / /  \\ \\   ", "  / /____\\ \\  ", " /__________\\ ", "              ", "              "];
                for (a, i) in art.iter().zip(info.iter()) {
                    self.out(&format!("{} {}", a, i));
                }
            }
            "open" => match args.first().and_then(|n| ALL.iter().find(|a| a.name().eq_ignore_ascii_case(n))) {
                Some(id) => req.open = Some(*id),
                None => self.out("open: unknown app"),
            },
            "notify" => req.notify = Some(("Terminal".into(), args.join(" "))),
            "history" => {
                let h: Vec<String> = self.hist.iter().enumerate().map(|(i, c)| format!("{:>4}  {}", i + 1, c)).collect();
                for l in h {
                    self.out(&l);
                }
            }
            "clear" => self.lines.clear(),
            _ => self.out(&format!("{}: command not found", c)),
        }
    }
}

impl App for Terminal {
    fn id(&self) -> AppId {
        AppId::Terminal
    }
    fn tick(&mut self, dt: f32, _req: &mut Req) -> bool {
        let b = self.blink < 0.5;
        self.blink = (self.blink + dt) % 1.0;
        b != (self.blink < 0.5)
    }
    fn draw(&mut self, c: &mut Canvas, r: Rect) {
        c.fill_rect(r, 0xff0c_0c10);
        let b = body(r);
        let cols = ((b.w - 40.0) / CW) as usize;
        let rows = ((b.h - 30.0) / LH) as usize;
        let mut all: Vec<(String, u32)> = Vec::new();
        for l in &self.lines {
            if l.is_empty() {
                all.push((String::new(), 0));
            }
            let chars: Vec<char> = l.chars().collect();
            for chunk in chars.chunks(cols.max(1)) {
                all.push((chunk.iter().collect(), 0));
            }
        }
        let p = format!("{}{}", self.prompt(), self.input);
        let pc: Vec<char> = p.chars().collect();
        for chunk in pc.chunks(cols.max(1)) {
            all.push((chunk.iter().collect(), 1));
        }
        if pc.is_empty() || pc.len() % cols.max(1) == 0 {
            all.push((String::new(), 1));
        }
        let start = all.len().saturating_sub(rows);
        let sty = st(F::Medium, SIZE, 0.0);
        let mut last = (b.x, b.y);
        for (i, (l, kind)) in all[start..].iter().enumerate() {
            let y = b.y + 20.0 + (i + 1) as f32 * LH;
            let mut x = b.x + 20.0;
            let plen = if *kind == 1 && i + start == all.len() - pc.len().div_ceil(cols.max(1)).max(1) { self.prompt().chars().count() } else { 0 };
            for (k, ch) in l.chars().enumerate() {
                let col = if k < plen { 0xff5a_f28a } else { 0xffe6_e6ea };
                let mut buf = [0u8; 4];
                let s = ch.encode_utf8(&mut buf);
                // Inter is proportional: centre each glyph in its fixed cell
                let gx = x + ((CW - text::measure(s, sty)) / 2.0).max(0.0);
                text::draw(c, libm::roundf(gx * 2.0) / 2.0, y, s, sty, col);
                x += CW;
            }
            last = (x, y);
        }
        if self.blink < 0.5 {
            c.fill_rect(Rect::new(last.0 + 1.0, last.1 - SIZE, CW, SIZE * 1.25), hexa(0xe6e6ea, 0.85));
        }
        ui::title_bar(c, r, "Terminal", None, &[]);
    }
    fn event(&mut self, e: &Ev, _r: Rect, req: &mut Req) -> bool {
        let Ev::Key { code, ch, down: true } = *e else { return false };
        self.blink = 0.0;
        match code {
            key::ENTER => {
                let cmd = core::mem::take(&mut self.input);
                self.lines.push(format!("{}{}", self.prompt(), cmd));
                if !cmd.trim().is_empty() {
                    self.hist.push(cmd.clone());
                }
                self.hidx = self.hist.len();
                self.run(cmd.trim(), req);
                if self.lines.len() > 400 {
                    self.lines.drain(..100);
                }
            }
            key::BACKSPACE => {
                self.input.pop();
            }
            key::UP => {
                if self.hidx > 0 {
                    self.hidx -= 1;
                    self.input = self.hist[self.hidx].clone();
                }
            }
            key::DOWN => {
                if self.hidx + 1 < self.hist.len() {
                    self.hidx += 1;
                    self.input = self.hist[self.hidx].clone();
                } else {
                    self.hidx = self.hist.len();
                    self.input.clear();
                }
            }
            _ => match ch {
                Some(c) if c >= ' ' => self.input.push(c),
                _ => return false,
            },
        }
        true
    }
}
