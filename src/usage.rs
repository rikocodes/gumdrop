//! How long you used each app, for today and the six days before. Kept in "screen time.txt" on this PC, and only while it is turned on.
use crate::{calendar, store};
use std::time::{Duration, Instant};
use windows::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::*};

const DAYS: i64 = 7;
const LEFT: u32 = 3 * 60_000; // after this long without a key or the mouse you are not there
/// A day, an app and its seconds.
type Row = (i64, String, u64);
pub struct Usage { rows: Vec<Row>, app: Option<String>, since: Instant, changed: u32 }

fn path() -> std::path::PathBuf { store::home().join("screen time.txt") }
fn today() -> i64 { calendar::now().div_euclid(calendar::DAY) }
fn read(t: &str) -> Vec<Row> { t.lines().filter_map(|l| { let mut p = l.splitn(3, '\t'); let (d, s, a) = (p.next()?, p.next()?, p.next()?); Some((d.parse().ok()?, a.into(), s.parse().ok()?)) }).collect() }
fn write(rows: &[Row]) -> String { rows.iter().map(|r| format!("{}\t{}\t{}\n", r.0, r.2, r.1)).collect() }
fn add(rows: &mut Vec<Row>, day: i64, app: &str, s: u64) {
    rows.retain(|r| r.0 > day - DAYS);
    match rows.iter_mut().find(|r| r.0 == day && r.1 == app) { Some(r) => r.2 += s, None => rows.push((day, app.into(), s)) }
}
pub fn away() -> bool {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, ..Default::default() };
    unsafe { GetLastInputInfo(&mut l).as_bool() && GetTickCount().wrapping_sub(l.dwTime) > LEFT }
}
impl Usage {
    pub fn new() -> Self { Self { rows: std::fs::read_to_string(path()).map_or(vec![], |t| read(&t)), app: None, since: Instant::now(), changed: 0 } }
    /// Called when another window comes to the front and once a minute. `playing` is a video or a song, which you watch without touching anything.
    pub fn count(&mut self, front: Option<&str>, playing: bool) {
        // More than the minute between two calls means that the PC slept.
        let s = self.since.elapsed().min(Duration::from_secs(65)).as_millis() as u64;
        if s >= 1000 || self.app.as_deref() != front {
            if let Some(a) = self.app.as_deref().filter(|_| playing || !away()) { add(&mut self.rows, today(), a, (s + 500) / 1000); }
            self.since = Instant::now();
        }
        self.app = front.map(Into::into);
    }
    /// Once a minute. Written every fifth time, to spare the disk.
    pub fn minute(&mut self) { self.changed += 1; if self.changed >= 5 { self.save(); } }
    pub fn save(&mut self) {
        self.changed = 0;
        let new = path().with_extension("new");
        if let Err(e) = std::fs::create_dir_all(store::home()).and_then(|_| std::fs::write(&new, write(&self.rows))).and_then(|_| std::fs::rename(&new, path())) { eprintln!("screen time: {e}"); }
    }
    /// The seconds of a day, that many days ago.
    pub fn day(&self, ago: i64) -> u64 { let d = today() - ago; self.rows.iter().filter(|r| r.0 == d).map(|r| r.2).sum() }
    /// The apps of today, most used first.
    pub fn apps(&self) -> Vec<(String, u64)> {
        let d = today();
        let mut v: Vec<_> = self.rows.iter().filter(|r| r.0 == d && r.2 >= 60).map(|r| (r.1.clone(), r.2)).collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.1));
        v
    }
}
/// "2h 05m", or "12 min".
pub fn long(s: u64) -> String { let m = s / 60; if m < 60 { crate::words::f("{} min", &[&m]) } else { crate::words::f("{}h {}m", &[&(m / 60), &format!("{:02}", m % 60)]) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn adds_up() {
        let mut v = read("1\t50\told\n9\t60\tid|C:\\a b.exe\nbroken\n");
        add(&mut v, 9, r"id|C:\a b.exe", 5);
        add(&mut v, 9, "b", 1);
        assert_eq!(v, [(9, r"id|C:\a b.exe".into(), 65), (9, "b".into(), 1)]);
        assert_eq!(read(&write(&v)), v);
        assert_eq!((long(720), long(7500)), ("12 min".into(), "2h 05m".into()));
    }
}
