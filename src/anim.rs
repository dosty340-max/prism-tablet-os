//! Springs (DESIGN.md › Motion). Semi-implicit Euler, 4 substeps.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub v: f32,
    pub vel: f32,
    pub target: f32,
    k: f32,
    d: f32,
    eps: f32,
}

impl Spring {
    pub const fn new(v: f32, k: f32, d: f32) -> Spring {
        Spring { v, vel: 0.0, target: v, k, d, eps: 0.0008 }
    }
    pub const fn snappy(v: f32) -> Spring {
        Spring::new(v, 520.0, 42.0)
    }
    pub const fn smooth(v: f32) -> Spring {
        Spring::new(v, 260.0, 30.0)
    }
    pub const fn bouncy(v: f32) -> Spring {
        Spring::new(v, 300.0, 20.0)
    }
    /// Settling tolerance in the spring's own units (default suits 0..1).
    pub const fn eps(mut self, e: f32) -> Spring {
        self.eps = e;
        self
    }
    pub fn set(&mut self, t: f32) {
        self.target = t;
    }
    pub fn snap(&mut self, v: f32) {
        self.v = v;
        self.target = v;
        self.vel = 0.0;
    }
    /// Follow a finger directly (keeps the velocity for the release).
    pub fn drag(&mut self, v: f32, dt: f32) {
        if dt > 0.0 {
            self.vel = self.vel * 0.5 + 0.5 * (v - self.v) / dt;
        }
        self.v = v;
        self.target = v;
    }
    pub fn moving(&self) -> bool {
        self.v != self.target || self.vel != 0.0
    }
    /// Advance; returns true while still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.moving() {
            return false;
        }
        let h = dt / 4.0;
        for _ in 0..4 {
            let a = -self.k * (self.v - self.target) - self.d * self.vel;
            self.vel += a * h;
            self.v += self.vel * h;
        }
        if (self.v - self.target).abs() < self.eps && self.vel.abs() < self.eps * 20.0 {
            self.v = self.target;
            self.vel = 0.0;
        }
        true
    }
}

/// Rubber-band an overscroll offset against a dimension.
pub fn rubber(off: f32, dim: f32) -> f32 {
    let s = off.signum();
    let o = off.abs();
    s * (1.0 - 1.0 / (o * 0.55 / dim + 1.0)) * dim
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t)
}

pub fn selftest() {
    let mut s = Spring::smooth(0.0);
    s.set(1.0);
    let mut n = 0;
    while s.step(1.0 / 60.0) {
        n += 1;
        assert!(n < 600, "spring never settles");
    }
    assert!(s.v == 1.0 && n > 5);
    assert!((rubber(10_000.0, 100.0) - 100.0).abs() < 2.0 && rubber(50.0, 100.0) < 50.0 && rubber(0.0, 100.0) == 0.0);
}
