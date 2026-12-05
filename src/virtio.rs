//! virtio 1.x over PCI (modern transport): split virtqueues, GPU (2D) and input.
use crate::arch::{mb, r16, r32, r8, w16, w32, w8};
use crate::mem::alloc_pages;
use crate::pci::Dev;
use alloc::string::String;
use core::ptr::{read_volatile, write_volatile};

pub struct Transport {
    common: usize,
    notify: usize,
    mult: u32,
    pub dcfg: usize,
}

impl Transport {
    pub fn new(d: &Dev) -> Option<Transport> {
        d.enable();
        let (mut common, mut notify, mut mult, mut dcfg) = (0, 0, 0, 0);
        for c in d.caps() {
            if d.r8(c) != 0x09 {
                continue;
            }
            let ty = d.r8(c + 3);
            let bar = d.bar(d.r8(c + 4) as usize) as usize;
            let off = d.r32(c + 8) as usize;
            if bar == 0 {
                continue;
            }
            match ty {
                1 => common = bar + off,
                2 => {
                    notify = bar + off;
                    mult = d.r32(c + 16);
                }
                4 => dcfg = bar + off,
                _ => {}
            }
        }
        if common == 0 || notify == 0 {
            log!("virtio: {:04x} missing capabilities (BARs unassigned?)", d.device);
            return None;
        }
        let t = Transport { common, notify, mult, dcfg };
        unsafe {
            w8(common + 20, 0);
            while r8(common + 20) != 0 {}
            w8(common + 20, 1 | 2);
            w32(common + 0, 1);
            let hi = r32(common + 4);
            if hi & 1 == 0 {
                log!("virtio: device lacks VERSION_1");
                return None;
            }
            w32(common + 8, 1);
            w32(common + 12, 1); // VERSION_1
            w32(common + 8, 0);
            w32(common + 12, 0);
            w8(common + 20, 1 | 2 | 8);
            if r8(common + 20) & 8 == 0 {
                log!("virtio: FEATURES_OK rejected");
                return None;
            }
        }
        Some(t)
    }

    pub fn queue(&self, idx: u16, want: u16) -> Queue {
        unsafe {
            let c = self.common;
            w16(c + 22, idx);
            let max = r16(c + 24);
            let n = want.min(max);
            w16(c + 24, n);
            let desc = alloc_pages(16 * n as usize);
            let avail = alloc_pages(6 + 2 * n as usize);
            let used = alloc_pages(6 + 8 * n as usize);
            for (o, p) in [(32, desc as u64), (40, avail as u64), (48, used as u64)] {
                w32(c + o, p as u32);
                w32(c + o + 4, (p >> 32) as u32);
            }
            let noff = r16(c + 30) as usize;
            w16(c + 28, 1);
            Queue { n, desc: desc as *mut Desc, avail: avail as *mut u16, used: used as *mut u8, notify: self.notify + noff * self.mult as usize, idx, last_used: 0, avail_idx: 0 }
        }
    }

    pub fn ready(&self) {
        unsafe { w8(self.common + 20, 1 | 2 | 8 | 4) };
    }
}

#[repr(C)]
pub struct Desc {
    addr: u64,
    len: u32,
    flags: u16,
    next: u16,
}

pub struct Queue {
    pub n: u16,
    desc: *mut Desc,
    avail: *mut u16,
    used: *mut u8,
    notify: usize,
    idx: u16,
    last_used: u16,
    avail_idx: u16,
}

impl Queue {
    pub fn set_desc(&mut self, i: u16, addr: u64, len: u32, flags: u16, next: u16) {
        unsafe { write_volatile(self.desc.add(i as usize), Desc { addr, len, flags, next }) };
    }
    pub fn push(&mut self, head: u16) {
        unsafe {
            write_volatile(self.avail.add(2 + (self.avail_idx % self.n) as usize), head);
            mb();
            self.avail_idx = self.avail_idx.wrapping_add(1);
            write_volatile(self.avail.add(1), self.avail_idx);
            mb();
        }
    }
    pub fn kick(&self) {
        unsafe { w16(self.notify, self.idx) };
    }
    /// Next completed descriptor head, if any.
    pub fn pop(&mut self) -> Option<u16> {
        unsafe {
            let ui = read_volatile(self.used.add(2) as *const u16);
            if ui == self.last_used {
                return None;
            }
            mb();
            let e = self.used.add(4 + 8 * (self.last_used % self.n) as usize) as *const u32;
            self.last_used = self.last_used.wrapping_add(1);
            Some(read_volatile(e) as u16)
        }
    }
}

// ------------------------------------------------------------------ GPU
pub struct Gpu {
    q: Queue,
    req: *mut u8,
    resp: *mut u8,
    pub w: usize,
    pub h: usize,
    pub fb: *mut u32,
}

fn put(p: *mut u8, words: &[u32]) {
    for (i, w) in words.iter().enumerate() {
        unsafe { (p as *mut u32).add(i).write_volatile(*w) };
    }
}

impl Gpu {
    pub fn new(d: &Dev, w: usize, h: usize) -> Option<Gpu> {
        let t = Transport::new(d)?;
        let q = t.queue(0, 8);
        t.ready();
        let mut g = Gpu { q, req: alloc_pages(4096), resp: alloc_pages(4096), w, h, fb: alloc_pages(w * h * 4) as *mut u32 };
        // Display info (log only — we always render at our native size).
        put(g.req, &[0x0100, 0, 0, 0, 0, 0]);
        if g.cmd(24, 24 + 16 * 24) == 0x1101 {
            let r = g.resp as *const u32;
            unsafe { log!("gpu: host display 0: {}x{} enabled={}", *r.add(8), *r.add(9), *r.add(10)) };
        }
        // RESOURCE_CREATE_2D id 1, B8G8R8X8.
        put(g.req, &[0x0101, 0, 0, 0, 0, 0, 1, 2, w as u32, h as u32]);
        if g.cmd(40, 24) != 0x1100 {
            log!("gpu: create_2d failed");
            return None;
        }
        let fb = g.fb as u64;
        put(g.req, &[0x0106, 0, 0, 0, 0, 0, 1, 1, fb as u32, (fb >> 32) as u32, (w * h * 4) as u32, 0]);
        if g.cmd(48, 24) != 0x1100 {
            log!("gpu: attach_backing failed");
            return None;
        }
        put(g.req, &[0x0103, 0, 0, 0, 0, 0, 0, 0, w as u32, h as u32, 0, 1]);
        if g.cmd(48, 24) != 0x1100 {
            log!("gpu: set_scanout failed");
            return None;
        }
        log!("gpu: virtio-gpu scanout 0 = {}x{} BGRX, backing {:#x}", w, h, fb);
        Some(g)
    }

    fn cmd(&mut self, req_len: u32, resp_len: u32) -> u32 {
        self.q.set_desc(0, self.req as u64, req_len, 1, 1);
        self.q.set_desc(1, self.resp as u64, resp_len, 2, 0);
        self.q.push(0);
        self.q.kick();
        let t0 = crate::arch::cnt();
        loop {
            if self.q.pop().is_some() {
                break;
            }
            if crate::arch::cnt() - t0 > crate::arch::cnt_freq() {
                log!("gpu: command {:#x} timed out", unsafe { *(self.req as *const u32) });
                return 0;
            }
            core::hint::spin_loop();
        }
        unsafe { read_volatile(self.resp as *const u32) }
    }

    /// Push a rectangle of the backing store to the host and flush it.
    pub fn flush(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let off = ((y * self.w + x) * 4) as u64;
        let r = [x as u32, y as u32, w as u32, h as u32];
        put(self.req, &[0x0105, 0, 0, 0, 0, 0, r[0], r[1], r[2], r[3], off as u32, (off >> 32) as u32, 1, 0]);
        self.cmd(56, 24);
        put(self.req, &[0x0104, 0, 0, 0, 0, 0, r[0], r[1], r[2], r[3], 1, 0]);
        self.cmd(48, 24);
    }
}

// ------------------------------------------------------------------ input
pub struct Input {
    t: Transport,
    q: Queue,
    bufs: *mut u8,
    pub name: String,
    pub abs_max: [u32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct RawEv {
    pub ty: u16,
    pub code: u16,
    pub value: u32,
}

impl Input {
    pub fn new(d: &Dev) -> Option<Input> {
        let t = Transport::new(d)?;
        let mut q = t.queue(0, 64);
        let bufs = alloc_pages(8 * q.n as usize);
        for i in 0..q.n {
            q.set_desc(i, bufs as u64 + 8 * i as u64, 8, 2, 0);
            q.push(i);
        }
        t.ready();
        q.kick();
        let mut inp = Input { t, q, bufs, name: String::new(), abs_max: [0x7fff, 0x7fff] };
        let c = inp.t.dcfg;
        unsafe {
            w8(c, 1); // ID_NAME
            w8(c + 1, 0);
            let n = r8(c + 2) as usize;
            for i in 0..n.min(64) {
                inp.name.push(r8(c + 8 + i) as char);
            }
            for axis in 0..2u8 {
                w8(c, 0x12); // ABS_INFO
                w8(c + 1, axis);
                if r8(c + 2) >= 8 {
                    inp.abs_max[axis as usize] = r32(c + 12).max(1);
                }
            }
        }
        log!("input: '{}' ready ({} buffers, abs max {:?})", inp.name, inp.q.n, inp.abs_max);
        Some(inp)
    }

    pub fn poll(&mut self, out: &mut alloc::vec::Vec<RawEv>) {
        let mut any = false;
        while let Some(i) = self.q.pop() {
            let p = unsafe { self.bufs.add(8 * i as usize) };
            unsafe {
                out.push(RawEv { ty: read_volatile(p as *const u16), code: read_volatile(p.add(2) as *const u16), value: read_volatile(p.add(4) as *const u32) });
            }
            self.q.push(i);
            any = true;
        }
        if any {
            self.q.kick();
        }
    }
}
