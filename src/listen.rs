//! Which apps use the microphone or the camera now. Windows writes that down for its own privacy page.
use std::{sync::Mutex, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows::{core::*, Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, Registry::*, SystemInformation::GetTickCount64, Threading::*}}};

const PLACE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore");
/// Whether it is the camera, and the app: its program, or the name of its package.
pub type Use = (bool, String);
static NOW: Mutex<Vec<Use>> = Mutex::new(vec![]);
pub fn now() -> Vec<Use> { NOW.lock().unwrap().clone() }

/// `changed` is called when an app starts or stops, and is told whether that was only the first look.
pub fn watch(changed: impl Fn(bool) + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let (mut k, Ok(news)) = (HKEY::default(), CreateEventW(None, false, false, None)) else { return };
        if RegOpenKeyExW(HKEY_CURRENT_USER, PLACE, None, KEY_NOTIFY, &mut k).is_err() { return }
        for n in 0.. {
            // Asked for before reading, so nothing falls in between.
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(news), true).is_err() { return }
            let new = read();
            let was = std::mem::replace(&mut *NOW.lock().unwrap(), new.clone());
            if new != was { changed(n == 0); }
            // An app that crashed never says that it stopped, so while one is there it is looked at again.
            WaitForSingleObject(news, if new.is_empty() { INFINITE } else { 5000 });
        }
    });
}
fn read() -> Vec<Use> {
    // What was left open before Windows started is an old mistake: the PC lost power, or the app was removed.
    let booted = (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() - Duration::from_millis(unsafe { GetTickCount64() })).as_nanos() as u64 / 100 + 116_444_736_000_000_000;
    let mut running: Option<Vec<String>> = None;
    let mut v = vec![];
    for (camera, what) in [(false, "microphone"), (true, "webcam")] {
        for (at, desktop) in [(what.to_string(), false), (format!(r"{what}\NonPackaged"), true)] {
            for key in keys(&at) {
                let time = |name: PCWSTR| { let (mut t, mut n) = (0u64, 8u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{}\{at}\{key}", PLACE.display())), name, RRF_RT_REG_QWORD, None, Some(&mut t as *mut _ as _), Some(&mut n)) }.is_ok().then_some(t) };
                if !open(time(w!("LastUsedTimeStart")), time(w!("LastUsedTimeStop")), booted) { continue }
                let app = if desktop { key.replace('#', r"\") } else { key };
                if desktop && !running.get_or_insert_with(programs).iter().any(|p| p.eq_ignore_ascii_case(app.rsplit('\\').next().unwrap_or(&app))) { continue }
                v.push((camera, app));
            }
        }
    }
    v
}
/// In use is written as an end of 0.
fn open(start: Option<u64>, stop: Option<u64>, booted: u64) -> bool { stop == Some(0) && start.is_some_and(|s| s > booted) }
fn keys(at: &str) -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{}\{at}", PLACE.display())), None, KEY_READ, &mut k).is_err() { return v }
        for i in 0.. {
            let (mut b, mut n) = ([0u16; 256], 256);
            if RegEnumKeyExW(k, i, Some(PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_err() { break }
            v.push(String::from_utf16_lossy(&b[..n as usize]));
        }
        let _ = RegCloseKey(k);
    }
    v
}
/// The file name of every program that runs.
fn programs() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(all, &mut p).is_ok();
        while more { v.push(PCWSTR(p.szExeFile.as_ptr()).to_string().unwrap_or_default()); more = Process32NextW(all, &mut p).is_ok(); }
        let _ = CloseHandle(all);
    }
    v
}
/// "Zoom is using the camera and the microphone". `v` has the names of the apps.
pub fn says(v: &[Use]) -> String {
    let what = match (v.iter().any(|u| u.0), v.iter().any(|u| !u.0)) { (true, true) => "the camera and the microphone", (true, _) => "the camera", _ => "the microphone" };
    let mut names: Vec<&str> = vec![];
    for (_, n) in v { if !names.contains(&n.as_str()) { names.push(n); } }
    match names[..] { [] => String::new(), [a] => format!("{a} is using {what}"), [a, b] => format!("{a} and {b} are using {what}"), [a, ..] => format!("{a} and {} more are using {what}", names.len() - 1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn in_use() {
        assert_eq!([(Some(9), Some(0)), (Some(9), Some(10)), (Some(3), Some(0)), (Some(9), None), (None, Some(0))].map(|(a, b)| open(a, b, 5)), [true, false, false, false, false]);
        let u = |c, n: &str| (c, n.to_string());
        assert_eq!((says(&[]), says(&[u(false, "Zoom"), u(true, "Zoom")]), says(&[u(false, "A"), u(false, "B")]), says(&[u(true, "A"), u(true, "B"), u(true, "C")])),
            (String::new(), "Zoom is using the camera and the microphone".into(), "A and B are using the microphone".into(), "A and 2 more are using the camera".into()));
    }
    /// Prints how many apps use them now. Run it with: cargo test listening -- --ignored --nocapture
    #[test] #[ignore] fn listening() { let t = std::time::Instant::now(); let v = read(); println!("{} in {:?}", v.len(), t.elapsed()); }
}
