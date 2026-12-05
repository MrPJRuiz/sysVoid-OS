//! Firmware-local civil time, advanced by the calibrated monotonic UI clock.
//! No network time or firmware calls after ExitBootServices.
use core::sync::atomic::{AtomicU64, Ordering};
static BASE: AtomicU64 = AtomicU64::new(0);
static ELAPSED: AtomicU64 = AtomicU64::new(0);
fn days(year: u16, month: u8) -> u8 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
pub fn seed(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> bool {
    if !(1900..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > days(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return false;
    }
    BASE.store(
        u64::from(year) << 40
            | u64::from(month) << 32
            | u64::from(day) << 24
            | u64::from(hour) << 16
            | u64::from(minute) << 8
            | u64::from(second),
        Ordering::Relaxed,
    );
    true
}
pub fn advance(seconds: u64) {
    ELAPSED.store(seconds, Ordering::Relaxed);
}
fn formatted(base: u64, elapsed: u64) -> ([u8; 8], [u8; 10]) {
    if base == 0 {
        return (*b"--:--   ", *b"No date   ");
    }
    let (mut year, mut month, mut day) =
        ((base >> 40) as u16, (base >> 32) as u8, (base >> 24) as u8);
    let total = ((base >> 16) & 255) * 3600
        + ((base >> 8) & 255) * 60
        + (base & 255)
        + elapsed.min(100 * 366 * 86400);
    for _ in 0..total / 86400 {
        day += 1;
        if day > days(year, month) {
            day = 1;
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
    }
    let (h, m) = (total / 3600 % 24, total / 60 % 60);
    let hour = match h % 12 {
        0 => 12,
        n => n,
    };
    let time = [
        b'0' + (hour / 10) as u8,
        b'0' + (hour % 10) as u8,
        b':',
        b'0' + (m / 10) as u8,
        b'0' + (m % 10) as u8,
        b' ',
        if h < 12 { b'A' } else { b'P' },
        b'M',
    ];
    let date = [
        b'0' + (year / 1000 % 10) as u8,
        b'0' + (year / 100 % 10) as u8,
        b'0' + (year / 10 % 10) as u8,
        b'0' + (year % 10) as u8,
        b'-',
        b'0' + month / 10,
        b'0' + month % 10,
        b'-',
        b'0' + day / 10,
        b'0' + day % 10,
    ];
    (time, date)
}
pub fn display() -> ([u8; 8], [u8; 10]) {
    formatted(
        BASE.load(Ordering::Relaxed),
        ELAPSED.load(Ordering::Relaxed),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leap_day_and_midnight() {
        let base = (2028u64 << 40) | (2 << 32) | (28 << 24) | (23 << 16) | (59 << 8) | 59;
        assert_eq!(formatted(base, 1), (*b"12:00 AM", *b"2028-02-29"));
        assert_eq!(formatted(base, 86401).1, *b"2028-03-01");
        assert!(!seed(2027, 2, 29, 0, 0, 0));
        assert_eq!(formatted(0, 0).0, *b"--:--   ");
    }
}
