//! Cooperative scheduler bookkeeping. Every unit of work in the main loop runs
//! inside `run(pid, ..)`, which measures its CPU time (minus nested tasks), so
//! System Monitor shows real per-task CPU%.
use crate::arch::uptime_us;
use crate::global::Global;
use alloc::string::String;
use alloc::vec::Vec;

pub struct Task {
    pub pid: u32,
    pub name: String,
    pub win_us: u64,
    pub total_us: u64,
    pub pct: f32,
    pub runs: u64,
}

struct Sched {
    tasks: Vec<Task>,
    next: u32,
    cur: u32,
    child: u64,
}
static S: Global<Sched> = Global::new(Sched { tasks: Vec::new(), next: 0, cur: 0, child: 0 });

pub const IDLE: u32 = 0;
pub const KERNEL: u32 = 1;
pub const COMPOSITOR: u32 = 2;
pub const SHELL: u32 = 3;

pub fn init() {
    for n in ["idle", "kernel", "compositor", "shell"] {
        spawn(n);
    }
}

pub fn spawn(name: &str) -> u32 {
    let s = S.get();
    let pid = s.next;
    s.next += 1;
    s.tasks.push(Task { pid, name: String::from(name), win_us: 0, total_us: 0, pct: 0.0, runs: 0 });
    pid
}

pub fn exit(pid: u32) {
    S.get().tasks.retain(|t| t.pid != pid);
}

pub fn account(pid: u32, us: u64) {
    if let Some(t) = S.get().tasks.iter_mut().find(|t| t.pid == pid) {
        t.win_us += us;
        t.total_us += us;
        t.runs += 1;
    }
}

pub fn run<R>(pid: u32, f: impl FnOnce() -> R) -> R {
    let s = S.get();
    let (pcur, pchild) = (s.cur, s.child);
    s.cur = pid;
    s.child = 0;
    let t0 = uptime_us();
    let r = f();
    let dt = uptime_us() - t0;
    let s = S.get();
    account(pid, dt.saturating_sub(s.child));
    s.cur = pcur;
    s.child = pchild + dt;
    r
}

/// Close a statistics window of `span_us`.
pub fn window(span_us: u64) {
    for t in S.get().tasks.iter_mut() {
        t.pct = (t.win_us as f32 / span_us.max(1) as f32 * 100.0).min(100.0);
        t.win_us = 0;
    }
}

pub fn tasks() -> &'static [Task] {
    &S.get().tasks
}
