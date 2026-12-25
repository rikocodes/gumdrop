//! Reads standard calendar files (.ics): single and repeating events, in any time zone. Times are minutes since 1970 on the local clock.
use std::collections::HashSet;
use windows::{core::*, Globalization, Win32::{Foundation::*, Globalization::*, System::{SystemInformation::GetLocalTime, Time::*}}};

pub const DAY: i64 = 1440;
#[derive(Clone, PartialEq, Debug)]
pub struct Event { pub start: i64, pub end: i64, pub title: String, pub all_day: bool }

/// Days since 1970 for a date, and back.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, doy) = (y.div_euclid(400), (153 * ((m + 9) % 12) + 2) / 5 + d - 1);
    let yoe = y.rem_euclid(400);
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
/// 0 is Monday.
pub fn weekday(day: i64) -> i64 { (day + 3).rem_euclid(7) }
/// The number of the week a day is in. The week belongs to the year its Thursday is in.
pub fn week(day: i64) -> i64 { let t = day - weekday(day) + 3; (t - days(civil(t).0, 1, 1)) / 7 + 1 }
pub fn month_length(y: i64, m: i64) -> i64 { days(y + m / 12, m % 12 + 1, 1) - days(y, m, 1) }
pub fn now() -> i64 { let t = unsafe { GetLocalTime() }; minutes(&t) }
fn minutes(t: &SYSTEMTIME) -> i64 { days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 60 + t.wMinute as i64 }

#[derive(Clone, PartialEq, Debug)]
enum Zone { Local, Utc, Named(String) }
struct Clock(Globalization::Calendar);
impl Clock {
    fn new(zone: &str) -> Result<Self> {
        let c = Globalization::Calendar::new()?;
        c.ChangeCalendarSystem(h!("GregorianCalendar"))?;
        c.ChangeClock(h!("24HourClock"))?;
        c.ChangeTimeZone(&zone.into())?;
        Ok(Self(c))
    }
    fn utc(&self, t: i64) -> Result<i64> {
        let (y, m, d) = civil(t.div_euclid(DAY));
        let c = &self.0;
        c.SetDay(1)?; c.SetYear(y as i32)?; c.SetMonth(m as i32)?; c.SetDay(d as i32)?;
        c.SetHour((t.rem_euclid(DAY) / 60) as i32)?; c.SetMinute((t % 60) as i32)?; c.SetSecond(0)?; c.SetNanosecond(0)?;
        Ok(c.GetDateTime()?.UniversalTime / 600_000_000 - 11_644_473_600 / 60)
    }
}
/// Hour, minute and how many days it is ahead of here.
pub fn time_in(zone: &str) -> Option<(i32, i32, i64)> {
    let c = Clock::new(zone).ok()?.0;
    c.SetToNow().ok()?;
    let day = days(c.Year().ok()? as i64, c.Month().ok()? as i64, c.Day().ok()? as i64);
    Some((c.Hour().ok()?, c.Minute().ok()?, day - now().div_euclid(DAY)))
}
/// Every place Windows knows the time of, such as "Asia/Tokyo".
pub fn zones() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut e = U_ZERO_ERROR;
        let all = ucal_openTimeZones(&mut e);
        if all.is_null() { return v }
        loop {
            let mut n = 0;
            let p = uenum_unext(all, &mut n, &mut e);
            if p.is_null() || e.0 > 0 { break }
            let z = String::from_utf16_lossy(std::slice::from_raw_parts(p, n as usize));
            if z.contains('/') && !z.starts_with("Etc/") && !z.starts_with("SystemV/") { v.push(z); }
        }
        uenum_close(all);
    }
    v
}
/// Outlook writes Windows' own zone names. Turn those into the common ones.
fn named(tzid: &str) -> Zone {
    let id = tzid.trim_matches('"');
    if matches!(id, "UTC" | "GMT" | "Etc/UTC") { return Zone::Utc }
    if Clock::new(id).is_ok() { return Zone::Named(id.into()) }
    unsafe {
        let (w, mut b, mut e) = (id.encode_utf16().collect::<Vec<_>>(), [0u16; 64], U_ZERO_ERROR);
        let n = ucal_getTimeZoneIDForWindowsID(w.as_ptr(), w.len() as i32, PCSTR::null(), b.as_mut_ptr(), 64, &mut e);
        if e.0 <= 0 && n > 0 { return Zone::Named(String::from_utf16_lossy(&b[..n as usize])) }
    }
    Zone::Local
}
fn from_utc(t: i64) -> i64 {
    unsafe {
        let ticks = ((t + 11_644_473_600 / 60) * 600_000_000) as u64;
        let (mut a, mut b) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        let f = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        if FileTimeToSystemTime(&f, &mut a).is_err() || SystemTimeToTzSpecificLocalTimeEx(None, &a, &mut b).is_err() { return t }
        minutes(&b)
    }
}

/// "20261225" or "20261225T140000Z". The second value says whether it is only a date.
fn stamp(v: &str) -> Option<(i64, bool, bool)> {
    let n = |a: usize, b: usize| v.get(a..b)?.parse::<i64>().ok();
    let d = days(n(0, 4)?, n(4, 6)?, n(6, 8)?) * DAY;
    if v.len() < 13 { return Some((d, true, false)) }
    Some((d + n(9, 11)? * 60 + n(11, 13)?, false, v.ends_with('Z')))
}
fn length(v: &str) -> i64 {
    let (mut n, mut total, minus) = (0, 0, v.starts_with('-'));
    let mut time = false;
    for c in v.chars() {
        match c { '0'..='9' => n = n * 10 + c as i64 - 48, 'T' => time = true, 'W' => { total += n * 7 * DAY; n = 0 } 'D' => { total += n * DAY; n = 0 } 'H' => { total += n * 60; n = 0 } 'M' if time => { total += n; n = 0 } _ => n = 0 }
    }
    if minus { 0 } else { total }
}
#[derive(Clone, Default)]
struct Raw { uid: String, title: String, start: Option<(i64, bool, String)>, end: Option<i64>, length: Option<i64>, rule: String, skip: Vec<i64>, instead: Option<i64>, cancelled: bool }

/// Every event that touches the days from `from` up to `to`, in order.
pub fn read(ics: &str, from: i64, to: i64) -> Vec<Event> {
    let flat = ics.replace("\r\n", "\n").replace("\n ", "").replace("\n\t", "");
    let (mut all, mut cur, mut inner) = (vec![], None::<Raw>, 0);
    for l in flat.lines() {
        let Some((head, v)) = split(l) else { continue };
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or("").to_ascii_uppercase();
        let zone = parts.find_map(|p| p.strip_prefix("TZID=")).unwrap_or("").to_string();
        match (name.as_str(), &mut cur) {
            ("BEGIN", None) if v == "VEVENT" => cur = Some(Raw::default()),
            ("BEGIN", Some(_)) => inner += 1, // reminders inside an event have their own times
            ("END", Some(_)) if inner > 0 => inner -= 1,
            ("END", Some(_)) => all.extend(cur.take()),
            (_, Some(e)) if inner == 0 => match name.as_str() {
                "UID" => e.uid = v.into(),
                "SUMMARY" => e.title = v.replace("\\n", " ").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\"),
                "DTSTART" => e.start = stamp(v).map(|s| (s.0, s.1, if s.2 { "UTC".into() } else { zone })),
                "DTEND" => e.end = stamp(v).map(|s| s.0),
                "DURATION" => e.length = Some(length(v)),
                "RRULE" => e.rule = v.into(),
                "EXDATE" => e.skip.extend(v.split(',').filter_map(stamp).map(|s| s.0)),
                "RECURRENCE-ID" => e.instead = stamp(v).map(|s| s.0),
                "STATUS" => e.cancelled = v == "CANCELLED",
                _ => {}
            },
            _ => {}
        }
    }
    // shortcut: a moved or skipped date is matched on the clock of its own series; one written in another zone is missed.
    let moved: HashSet<(String, i64)> = all.iter().filter_map(|e| Some((e.uid.clone(), e.instead?))).collect();
    let mut out = vec![];
    for e in all.into_iter().filter(|e| !e.cancelled) {
        let Some((start, all_day, tz)) = e.start else { continue };
        let zone = if all_day || tz.is_empty() { Zone::Local } else { named(&tz) };
        let clock = match &zone { Zone::Named(z) => Clock::new(z).ok(), _ => None };
        let utc = |t| match (&zone, &clock) { (Zone::Utc, _) => Some(t), (_, Some(c)) => c.utc(t).ok(), _ => None };
        let long = e.end.map(|x| x - start).or(e.length).unwrap_or(if all_day { DAY } else { 0 }).max(0);
        let days: Vec<i64> = if e.rule.is_empty() { vec![start] } else { repeat(&e.rule, start, (to + 1) * DAY, utc) };
        for t in days {
            if e.instead.is_none() && (e.skip.contains(&t) || e.skip.contains(&(t - t.rem_euclid(DAY))) && all_day || moved.contains(&(e.uid.clone(), t))) { continue }
            // A day of slack, because zones move an event by hours.
            if t + long < (from - 1) * DAY || t > (to + 1) * DAY { continue }
            let s = utc(t).map_or(t, from_utc);
            if s + long.max(1) <= from * DAY || s >= to * DAY { continue }
            out.push(Event { start: s, end: s + long, title: e.title.clone(), all_day });
        }
    }
    out.sort_by(|a, b| (a.start, !a.all_day, &a.title).cmp(&(b.start, !b.all_day, &b.title)));
    out
}
/// Splits at the first ':' that is not inside quotes.
fn split(l: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    let i = l.find(|c| { if c == '"' { quoted = !quoted; } c == ':' && !quoted })?;
    Some((&l[..i], l[i + 1..].trim_end()))
}

/// The start of every repeat up to `end`, on the event's own clock.
fn repeat(rule: &str, start: i64, end: i64, utc: impl Fn(i64) -> Option<i64>) -> Vec<i64> {
    let get = |k: &str| rule.split(';').find_map(|p| p.strip_prefix(k)?.strip_prefix('='));
    let nums = |k| get(k).map(|v| v.split(',').filter_map(|n| n.parse::<i64>().ok()).collect::<Vec<_>>()).unwrap_or_default();
    let step = get("INTERVAL").and_then(|n| n.parse().ok()).unwrap_or(1i64).max(1);
    let count = get("COUNT").and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    let until = get("UNTIL").and_then(stamp);
    let by: Vec<(i64, i64)> = get("BYDAY").map(|v| v.split(',').filter_map(|d| {
        let (n, d) = d.split_at(d.len().checked_sub(2)?);
        Some((if n.is_empty() { 0 } else { n.parse().ok()? }, ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|x| *x == d)? as i64))
    }).collect()).unwrap_or_default();
    let (dates, months, pick) = (nums("BYMONTHDAY"), nums("BYMONTH"), nums("BYSETPOS"));
    let (first, clock) = (start.div_euclid(DAY), start.rem_euclid(DAY));
    let (y, m, d) = civil(first);
    let on = |day: i64| by.is_empty() || by.iter().any(|b| b.1 == weekday(day));
    let in_month = |y: i64, m: i64| -> Vec<i64> {
        let (a, len) = (days(y, m, 1), month_length(y, m));
        let mut v: Vec<i64> = if !dates.is_empty() { dates.iter().map(|n| if *n < 0 { len + n } else { n - 1 }).filter(|n| (0..len).contains(n)).map(|n| a + n).filter(|x| on(*x)).collect() }
        else if !by.is_empty() {
            by.iter().flat_map(|(n, w)| {
                let all: Vec<i64> = (a..a + len).filter(|x| weekday(*x) == *w).collect();
                match *n { 0 => all, n if n > 0 => all.get(n as usize - 1).copied().into_iter().collect(), n => all.len().checked_sub(-n as usize).map(|i| all[i]).into_iter().collect() }
            }).collect()
        } else if d <= len { vec![a + d - 1] } else { vec![] };
        v.sort_unstable();
        v
    };
    let mut out = vec![];
    let mut seen = 0;
    for n in 0..40_000 {
        let (mut c, begins) = match get("FREQ") {
            Some("DAILY") => { let x = first + n * step; (if on(x) && (months.is_empty() || months.contains(&civil(x).1)) { vec![x] } else { vec![] }, x) }
            Some("WEEKLY") => {
                let a = first - weekday(first) + n * step * 7;
                (if by.is_empty() { vec![a + weekday(first)] } else { (a..a + 7).filter(|x| on(*x)).collect() }, a)
            }
            Some("MONTHLY") => {
                let i = y * 12 + m - 1 + n * step;
                let (y, m) = (i.div_euclid(12), i.rem_euclid(12) + 1);
                (if months.is_empty() || months.contains(&m) { in_month(y, m) } else { vec![] }, days(y, m, 1))
            }
            Some("YEARLY") => {
                let y = y + n * step;
                (if months.is_empty() { in_month(y, m) } else { months.iter().flat_map(|m| in_month(y, *m)).collect() }, days(y, 1, 1))
            }
            _ => return vec![start],
        };
        if begins * DAY > end { break }
        if !pick.is_empty() { let len = c.len() as i64; c = pick.iter().filter_map(|p| c.get(usize::try_from(if *p < 0 { len + p } else { p - 1 }).ok()?).copied()).collect(); }
        for x in c.into_iter().filter(|x| *x >= first) {
            let t = x * DAY + clock;
            let past = until.is_some_and(|(u, date, z)| if date { x * DAY > u } else if z { utc(t).unwrap_or(t) > u } else { t > u });
            if seen >= count || past || t > end { return out }
            seen += 1;
            out.push(t);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(y: i64, m: i64, d: i64, h: i64) -> i64 { days(y, m, d) * DAY + h * 60 }
    fn rule(r: &str, s: i64, to: i64) -> Vec<(i64, i64, i64)> { repeat(r, s, to, Some).iter().map(|t| civil(t / DAY)).collect() }
    #[test] fn dates() {
        assert_eq!((days(1970, 1, 1), days(2026, 12, 25), civil(20812), weekday(20812)), (0, 20812, (2026, 12, 25), 4));
        assert_eq!((month_length(2024, 2), month_length(2100, 2), month_length(2026, 12)), (29, 28, 31));
        for d in [-800_000, -1, 0, 59, 60, 11_016, 900_000] { let (y, m, x) = civil(d); assert_eq!(days(y, m, x), d); }
    }
    #[test] fn weeks() { assert_eq!([(2026, 12, 25), (2027, 1, 1), (2027, 1, 4), (2024, 12, 30)].map(|(y, m, d)| week(days(y, m, d))), [52, 53, 1, 1]); }
    #[test] fn repeats() {
        let s = at(2026, 1, 5, 9);
        assert_eq!(rule("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;COUNT=4", s, i64::MAX), [(2026, 1, 5), (2026, 1, 7), (2026, 1, 19), (2026, 1, 21)]);
        assert_eq!(rule("FREQ=MONTHLY;BYDAY=-1FR;UNTIL=20260331T235959Z", s, i64::MAX), [(2026, 1, 30), (2026, 2, 27), (2026, 3, 27)]);
        assert_eq!(rule("FREQ=MONTHLY;COUNT=3", at(2026, 1, 31, 9), i64::MAX), [(2026, 1, 31), (2026, 3, 31), (2026, 5, 31)]);
        assert_eq!(rule("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1;COUNT=2", s, i64::MAX), [(2026, 1, 30), (2026, 2, 27)]);
        assert_eq!(rule("FREQ=YEARLY;UNTIL=20280105", s, i64::MAX).len(), 3);
        assert_eq!(rule("FREQ=DAILY", s, at(2026, 1, 7, 9)).len(), 3);
    }
    #[test] fn a_file() {
        let day = days(2026, 7, 6);
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20260706T090000\r\nDTEND:20260706T093000\r\nRRULE:FREQ=DAILY;COUNT=4\r\nEXDATE:20260707T090000\r\nSUMMARY:Stand\r\n up\\, daily\r\nBEGIN:VALARM\r\nDTSTART:19990101T000000\r\nEND:VALARM\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID:20260708T090000\r\nDTSTART:20260708T110000\r\nDURATION:PT1H\r\nSUMMARY:Moved\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20260706\r\nSUMMARY:Trip\r\nDTEND;VALUE=DATE:20260708\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:20260706T100000\r\nSTATUS:CANCELLED\r\nSUMMARY:No\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let e: Vec<_> = read(ics, day, day + 7).into_iter().map(|e| ((e.start - day * DAY) / 60, e.end - e.start, e.title)).collect();
        assert_eq!(e, [(0, 2880, "Trip".into()), (9, 30, "Standup, daily".into()), (59, 60, "Moved".into()), (81, 30, "Standup, daily".into())]);
    }
    #[test] fn time_zones() {
        // Both name styles, on both sides of the summer change: 9:00 in New York is 14:00 or 13:00 in UTC.
        for z in ["America/New_York", "Eastern Standard Time"] {
            let Zone::Named(n) = named(z) else { panic!("{z}") };
            let c = Clock::new(&n).unwrap();
            assert_eq!((c.utc(at(2026, 1, 15, 9)).unwrap(), c.utc(at(2026, 7, 15, 9)).unwrap()), (at(2026, 1, 15, 14), at(2026, 7, 15, 13)), "{z}");
        }
        assert_eq!(named("My made-up zone"), Zone::Local);
        assert!(zones().iter().any(|z| z == "Asia/Tokyo"));
        assert!(time_in("Asia/Tokyo").is_some());
    }
}
