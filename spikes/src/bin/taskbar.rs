//! Spike: hide every taskbar, kill the app that hid it, check a watchdog brings it back.
//! taskbar.exe         run the test
//! taskbar.exe app N   hide, then idle (N = original appbar state, passed on to the watchdog)
//! taskbar.exe dog P N wait for process P to end, then restore state N
use std::{env, process::Command, thread::sleep, time::{Duration, Instant}};
use windows::{core::w, Win32::{Foundation::*, System::Threading::*, UI::{Shell::*, WindowsAndMessaging::*}}};

fn bars() -> Vec<HWND> {
    let mut v = vec![];
    unsafe {
        v.extend(FindWindowW(w!("Shell_TrayWnd"), None).ok());
        let mut prev = None;
        while let Ok(h) = FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), None) { v.push(h); prev = Some(h); }
    }
    v
}
fn appbar(msg: u32, state: u32) -> u32 {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: bars()[0], lParam: LPARAM(state as isize), ..Default::default() };
    unsafe { SHAppBarMessage(msg, &mut d) as u32 }
}
fn show(cmd: SHOW_WINDOW_CMD) { for b in bars() { unsafe { let _ = ShowWindow(b, cmd); } } }
fn restore(state: u32) { appbar(ABM_SETSTATE, state); show(SW_SHOWNA); }
fn visible() -> usize { bars().iter().filter(|b| unsafe { IsWindowVisible(**b).as_bool() }).count() }
fn work_area() -> RECT {
    let mut r = RECT::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as _), Default::default()).unwrap() };
    r
}

fn main() {
    let a: Vec<String> = env::args().collect();
    let me = env::current_exe().unwrap();
    match a.get(1).map(String::as_str) {
        Some("app") => {
            // The watchdog starts before anything is hidden, so there is no unprotected moment.
            Command::new(&me).args(["dog", &std::process::id().to_string(), &a[2]]).spawn().unwrap();
            appbar(ABM_SETSTATE, ABS_AUTOHIDE);
            loop { if visible() > 0 { show(SW_HIDE); } sleep(Duration::from_millis(100)); }
        }
        Some("dog") => unsafe {
            if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, a[2].parse().unwrap()) { WaitForSingleObject(p, INFINITE); }
            restore(a[3].parse().unwrap());
        },
        _ => {
            let (state, count, area) = (appbar(ABM_GETSTATE, 0), bars().len(), work_area());
            println!("before: {count} bars, {} visible, state {state}, work area {area:?}", visible());
            let mut ok = true;
            for round in 1..=5 {
                let mut app = Command::new(&me).args(["app", &state.to_string()]).spawn().unwrap();
                sleep(Duration::from_millis(1500));
                let (hidden, freed) = (visible() == 0, work_area());
                app.kill().unwrap(); // TerminateProcess: same as a crash, no cleanup code runs
                let t = Instant::now();
                while visible() < count && t.elapsed() < Duration::from_secs(5) { sleep(Duration::from_millis(5)); }
                let ms = t.elapsed().as_millis();
                sleep(Duration::from_millis(700));
                let same = visible() == count && appbar(ABM_GETSTATE, 0) == state && work_area() == area;
                println!("round {round}: hidden={hidden} work area while hidden={freed:?} restored in {ms} ms, identical={same}");
                ok &= hidden && same;
            }
            restore(state);
            println!("{}", if ok { "PASS" } else { "FAIL" });
        }
    }
}
