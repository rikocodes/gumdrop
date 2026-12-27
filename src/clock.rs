//! How a time and a date are written: Gumdrop's own way, or the way chosen in the region settings of Windows.
use crate::{store::Settings, words};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::{core::*, Win32::{Foundation::SYSTEMTIME, Globalization::*, System::SystemInformation::GetLocalTime}};

static REGION: AtomicBool = AtomicBool::new(false);
static SECONDS: AtomicBool = AtomicBool::new(false);
pub fn follow(s: &Settings) { REGION.store(s.has("region"), SeqCst); SECONDS.store(s.has("seconds"), SeqCst); }
pub fn seconds() -> bool { SECONDS.load(SeqCst) }

fn region_time(t: &SYSTEMTIME, how: TIME_FORMAT_FLAGS) -> String { let mut b = [0; 80]; let n = unsafe { GetTimeFormatEx(PCWSTR::null(), how, Some(t), None, Some(&mut b)) }; text(&b, n) }
fn region_date(t: &SYSTEMTIME, how: ENUM_DATE_FORMATS_FLAGS, shape: PCWSTR) -> String { let mut b = [0; 160]; let n = unsafe { GetDateFormatEx(PCWSTR::null(), how, Some(t), shape, Some(&mut b), None) }; text(&b, n) }
fn text(b: &[u16], n: i32) -> String { String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]) }

/// The time now, for the clock in the bar.
pub fn time() -> String {
    let t = unsafe { GetLocalTime() };
    match (REGION.load(SeqCst), seconds()) {
        (true, s) => region_time(&t, if s { Default::default() } else { TIME_NOSECONDS }),
        (_, true) => format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
        _ => format!("{:02}:{:02}", t.wHour, t.wMinute),
    }
}
/// The parts of a time that stand under each other in a bar at the side.
pub fn stack(t: &str) -> Vec<&str> { t.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect() }
/// Minutes since midnight, for everything that is not now.
pub fn at(minutes: i64) -> String {
    let (h, m) = ((minutes / 60).rem_euclid(24), minutes.rem_euclid(60));
    if REGION.load(SeqCst) { region_time(&SYSTEMTIME { wYear: 2000, wMonth: 1, wDay: 1, wHour: h as u16, wMinute: m as u16, ..Default::default() }, TIME_NOSECONDS) } else { format!("{h:02}:{m:02}") }
}
pub fn date() -> String {
    let t = unsafe { GetLocalTime() };
    if REGION.load(SeqCst) { return region_date(&t, DATE_LONGDATE, PCWSTR::null()) }
    words::full_date((t.wDayOfWeek as usize + 6) % 7, t.wDay, (t.wMonth as usize + 11) % 12, false, false)
}
/// Short enough for the small island next to the clock.
pub fn short_date() -> String {
    let t = unsafe { GetLocalTime() };
    if REGION.load(SeqCst) { return region_date(&t, Default::default(), w!("ddd d MMM")) }
    words::full_date((t.wDayOfWeek as usize + 6) % 7, t.wDay, (t.wMonth as usize + 11) % 12, true, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn writes_times() {
        assert_eq!((at(15 * 60 + 4), at(24 * 60 + 5)), ("15:04".into(), "00:05".into()));
        assert_eq!((stack("15:04"), stack("3:04:09 PM"), stack("3.04")), (vec!["15", "04"], vec!["3", "04", "09", "PM"], vec!["3", "04"]));
        let t = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 26, wHour: 15, wMinute: 4, ..Default::default() };
        assert!(region_time(&t, TIME_NOSECONDS).contains("04") && region_date(&t, DATE_LONGDATE, PCWSTR::null()).contains("2026"));
    }
}
