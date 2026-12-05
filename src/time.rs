//! Wall clock: PL031 RTC read once at boot, advanced by the generic timer.
use crate::arch::{r32, uptime_us};
use core::sync::atomic::{AtomicU64, Ordering};

static BOOT_EPOCH: AtomicU64 = AtomicU64::new(0);
static BOOT_UP_US: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    let s = unsafe { r32(0x0901_0000) } as u64; // PL031 RTCDR
    BOOT_EPOCH.store(s, Ordering::Relaxed);
    BOOT_UP_US.store(uptime_us(), Ordering::Relaxed);
    let t = now();
    log!("rtc: PL031 epoch {} → {:04}-{:02}-{:02} {:02}:{:02}:{:02}", s, t.year, t.month, t.day, t.hour, t.min, t.sec);
}

#[derive(Clone, Copy, PartialEq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub min: u32,
    pub sec: u32,
    pub wday: u32, // 0 = Sunday
}

pub fn epoch_now() -> u64 {
    BOOT_EPOCH.load(Ordering::Relaxed) + (uptime_us() - BOOT_UP_US.load(Ordering::Relaxed)) / 1_000_000
}

pub fn now() -> DateTime {
    from_epoch(epoch_now() as i64)
}

pub fn from_epoch(t: i64) -> DateTime {
    let days = t.div_euclid(86400);
    let rem = t.rem_euclid(86400) as u32;
    // Howard Hinnant's civil_from_days
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
    DateTime { year, month, day, hour: rem / 3600, min: rem / 60 % 60, sec: rem % 60, wday: ((days + 4).rem_euclid(7)) as u32 }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 },
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Weekday (0 = Sunday) of the first day of the month.
pub fn first_wday(y: i32, m: u32) -> u32 {
    // Zeller-like via days-from-civil
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 as i32 + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era as i64 * 146097 + doe as i64 - 719468;
    (days + 4).rem_euclid(7) as u32
}

pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const WDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Boot-time self-check (logic only, no hardware).
pub fn selftest() {
    let d = from_epoch(0);
    assert!(d.year == 1970 && d.month == 1 && d.day == 1 && d.wday == 4);
    let d = from_epoch(1_798_502_400); // 2026-12-29 00:00 UTC, Tuesday
    assert!(d.year == 2026 && d.month == 12 && d.day == 29 && d.wday == 2, "civil date");
    assert!(first_wday(2026, 12) == 2 && days_in_month(2028, 2) == 29);
}
