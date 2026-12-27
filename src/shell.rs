//! Talking to Windows: open windows, their icons, wallpaper, and hiding the built-in taskbar.
use crate::words::t;
use crate::image::{self, Image, Palette};
use std::process::Command;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::EnhancedStorage::PKEY_AppUserModel_ID, System::{Com::*, Threading::*},
    UI::{Shell::{PropertiesSystem::*, *}, WindowsAndMessaging::*}}};

#[derive(Clone, PartialEq)]
pub struct Window { pub hwnd: HWND, pub monitor: HMONITOR, pub app: String, pub small: bool }

pub fn class(h: HWND) -> String {
    let mut b = [0; 64];
    let n = unsafe { GetClassNameW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}
pub fn title(h: HWND) -> String {
    let mut b = [0; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n as usize])
}

/// The windows Alt+Tab would list, front to back.
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
        if IsWindowVisible(h).as_bool() && cloaked == 0 && GetWindowTextLengthW(h) > 0 && class(h) != "Progman"
            && (ex.contains(WS_EX_APPWINDOW) || !(owned || ex.contains(WS_EX_TOOLWINDOW) || ex.contains(WS_EX_NOACTIVATE))) {
            (*(l.0 as *mut Vec<Window>)).push(Window { hwnd: h, monitor: monitor(h), app: app_id(h), small: IsIconic(h).as_bool() });
        }
        TRUE
    }
    let mut v: Vec<Window> = vec![];
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut _ as _)); }
    v
}
/// Minimised windows are parked off-screen, so ask where they would come back.
fn monitor(h: HWND) -> HMONITOR {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if IsIconic(h).as_bool() && GetWindowPlacement(h, &mut p).is_ok() { MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST) } else { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }
    }
}
/// A shell path for the app's icon: its Start menu entry when it has one, else its program file.
fn app_id(h: HWND) -> String {
    unsafe {
        let id = SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&PKEY_AppUserModel_ID)).map(|v| v.to_string()).unwrap_or_default();
        format!("{id}|{}", program(h))
    }
}
pub fn program(h: HWND) -> String { program_of(process(h)) }
fn process(h: HWND) -> u32 { let mut pid = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); } pid }
pub fn program_of(pid: u32) -> String {
    unsafe {
        let (mut b, mut n) = ([0u16; 520], 520);
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() }
    }
}
/// Asks a window to close, so its app can still offer to save. False when Windows does not let us ask, as with an administrator's window.
pub fn close(h: HWND) -> bool { unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() } }
/// The process that "End task" may end. Store apps sit in a frame that they all share, so theirs is the one inside it.
pub fn killable(h: HWND) -> Option<u32> {
    unsafe extern "system" fn inner(c: HWND, l: LPARAM) -> BOOL { let o = &mut *(l.0 as *mut (u32, u32)); let p = process(c); if p != o.0 { o.1 = p; } (o.1 == 0).into() }
    let mut pid = process(h);
    if class(h) == "ApplicationFrameWindow" { let mut o = (pid, 0); unsafe { let _ = EnumChildWindows(Some(h), Some(inner), LPARAM(&mut o as *mut _ as _)); } pid = o.1; }
    (pid != 0 && pid != std::process::id() && may_end(&program_of(pid))).then_some(pid)
}
/// Never Explorer, which is also the desktop, nor a program we cannot even name.
fn may_end(exe: &str) -> bool { let n = exe.rsplit('\\').next().unwrap_or("").to_lowercase(); !matches!(n.as_str(), "" | "explorer.exe" | "applicationframehost.exe") }
pub fn end(pid: u32) -> Result<()> { unsafe { let p = OpenProcess(PROCESS_TERMINATE, false, pid)?; let r = TerminateProcess(p, 1); let _ = CloseHandle(p); r } }
/// The groups behind Win+X, each a name and a shortcut. Windows shows the last folder first.
pub fn winx() -> Vec<Vec<(String, std::path::PathBuf)>> {
    let files = |p: &std::path::Path| { let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).collect(); v.sort(); v };
    let top = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Microsoft\\Windows\\WinX");
    files(&top).iter().rev().map(|g| {
        let mut links: Vec<_> = files(g).into_iter().filter(|f| f.extension().is_some_and(|e| e == "lnk")).collect();
        links.reverse();
        links.into_iter().map(|l| (format!("{}{}", shown_name(&l), if asks_admin(&l) { t(" (administrator)") } else { "" }), l)).collect::<Vec<_>>()
    }).filter(|g| !g.is_empty()).collect()
}
/// A flag in the head of the shortcut file.
fn asks_admin(l: &std::path::Path) -> bool { std::fs::read(l).is_ok_and(|b| b.get(21).is_some_and(|f| f & 0x20 != 0)) }
/// The name in the language of Windows, which a shortcut may keep in the desktop.ini beside it.
fn shown_name(p: &std::path::Path) -> String {
    let mut i = SHFILEINFOW::default();
    unsafe { SHGetFileInfoW(&HSTRING::from(p), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME); }
    let s = String::from_utf16_lossy(&i.szDisplayName);
    s.trim_end_matches('\0').trim_end_matches(".lnk").into()
}
/// "12.3 MB", the way Windows writes it here.
pub fn bytes(n: i64) -> String { let mut b = [0u16; 32]; unsafe { let _ = StrFormatByteSizeW(n, &mut b); PCWSTR(b.as_ptr()).to_string().unwrap_or_default() } }
/// `msg` comes when something goes into the Recycle Bin or out of it.
pub fn watch_bin(to: HWND, msg: u32) {
    unsafe {
        let Ok(bin) = SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None) else { return };
        let one = SHChangeNotifyEntry { pidl: bin, fRecursive: TRUE };
        SHChangeNotifyRegister(to, SHCNRF_ShellLevel | SHCNRF_InterruptLevel, (SHCNE_DISKEVENTS | SHCNE_UPDATEIMAGE).0 as i32, msg, 1, &one);
        CoTaskMemFree(Some(bin as _));
    }
}
/// Clears the desktop, or brings the windows back when it is clear.
pub fn toggle_desktop() {
    // Straight to Explorer's own taskbar. The documented way, ToggleDesktop, clears the desktop but does not bring the windows back here.
    const TOGGLE: usize = 407;
    if let Some(t) = taskbars().iter().find(|t| program(**t).to_lowercase().ends_with("explorer.exe")) { unsafe { let _ = PostMessageW(Some(*t), WM_COMMAND, WPARAM(TOGGLE), LPARAM(0)); } }
}
pub fn icon(app: &str, size: i32) -> Option<Image> {
    let (id, exe) = app.split_once('|')?;
    let get = |path: String| -> Result<Image> {
        unsafe {
            let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
            let bmp = f.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)?;
            let mut i = Image { w: size as u32, h: size as u32, bgra: vec![0; (size * size * 4) as usize] };
            let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let dc = GetDC(None);
            let lines = GetDIBits(dc, bmp, 0, size as u32, Some(i.bgra.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            let _ = DeleteObject(bmp.into());
            if lines == 0 { return Err(E_FAIL.into()) }
            // Some shell icons come back without premultiplied alpha; a colour above its alpha gives them away.
            if i.bgra.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) {
                i.bgra.chunks_exact_mut(4).for_each(|p| for c in 0..3 { p[c] = (p[c] as u16 * p[3] as u16 / 255) as u8 });
            }
            Ok(i)
        }
    };
    (!id.is_empty()).then(|| get(format!("shell:AppsFolder\\{id}")).ok()).flatten().or_else(|| get(exe.into()).ok())
}

pub fn palette(monitor: RECT) -> Palette {
    let read = || -> Result<Palette> {
        unsafe {
            let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
            for i in 0..d.GetMonitorDevicePathCount()? {
                let id = d.GetMonitorDevicePathAt(i)?;
                let hit = d.GetMonitorRECT(PCWSTR(id.0)).is_ok_and(|r| r == monitor);
                let path = if hit { Some(d.GetWallpaper(PCWSTR(id.0))) } else { None };
                CoTaskMemFree(Some(id.0 as _));
                if let Some(p) = path {
                    let p = p?;
                    let s = p.to_hstring();
                    CoTaskMemFree(Some(p.0 as _));
                    return Ok(image::palette(&image::from_file(&s, 48)?));
                }
            }
            Err(E_FAIL.into())
        }
    };
    read().unwrap_or_default()
}

// ---- The built-in taskbar ----

/// The real ones only. Our tray window has the same class name on purpose.
pub fn taskbars() -> Vec<HWND> {
    let mut v = vec![];
    for name in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut prev = None;
        while let Ok(h) = unsafe { FindWindowExW(None, prev, name, None) } {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)); }
            if pid != std::process::id() { v.push(h); }
            prev = Some(h);
        }
    }
    v
}
fn taskbar_state(msg: u32, state: u32) -> u32 {
    let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, lParam: LPARAM(state as isize), ..Default::default() };
    unsafe { SHAppBarMessage(msg, &mut d) as u32 }
}
pub fn hide_taskbar() {
    taskbar_state(ABM_SETSTATE, ABS_AUTOHIDE);
    for b in taskbars() { unsafe { let _ = ShowWindow(b, SW_HIDE); } }
}
/// How the taskbar was before we hid it.
/// The PC is locked, shows a screen saver or belongs to someone else for now.
pub fn locked() -> bool {
    use windows::Win32::System::RemoteDesktop::*;
    unsafe {
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_NOT_PRESENT) { return true }
        // Behind the lock screen that sometimes answers 0, which means nothing, so the session is asked too.
        let (mut p, mut n) = (PWSTR::null(), 0);
        if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut p, &mut n).is_err() { return false }
        let i = p.0 as *const WTSINFOEXW;
        let is = n as usize >= size_of::<WTSINFOEXW>() && (*i).Level == 1 && (*i).Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32;
        WTSFreeMemory(p.0 as _);
        is
    }
}

static BEFORE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Windows remembers this setting, and the watchdog does not live to undo it when the PC shuts down.
/// Without this the taskbar hides itself after the next sign-in, also when we do not start.
pub fn give_back_at_shutdown() { taskbar_state(ABM_SETSTATE, BEFORE.load(std::sync::atomic::Ordering::SeqCst)); }
/// Starts the watchdog first, so there is never a hidden taskbar with nothing to bring it back.
pub fn take_over_taskbar() -> std::io::Result<()> {
    let state = taskbar_state(ABM_GETSTATE, 0);
    BEFORE.store(state, std::sync::atomic::Ordering::SeqCst);
    Command::new(std::env::current_exe()?).args(["watch", &std::process::id().to_string(), &state.to_string()]).spawn()?;
    hide_taskbar();
    // Explorer shows its bar again now and then. This fires only when it does.
    unsafe extern "system" fn shown(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, h: HWND, obj: i32, _: i32, _: u32, _: u32) {
        if obj == 0 && matches!(class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") { let _ = ShowWindow(h, SW_HIDE); }
    }
    unsafe { windows::Win32::UI::Accessibility::SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(shown), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); }
    Ok(())
}
/// The watchdog: waits for the bar to end, however it ends, then puts the taskbar back.
pub fn watch(pid: u32, state: u32) {
    unsafe { if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(p, INFINITE); } }
    taskbar_state(ABM_SETSTATE, state);
    for b in taskbars() { unsafe { let _ = ShowWindow(b, SW_SHOWNA); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] #[ignore] fn win_x() { for g in winx() { println!("--"); for l in g { println!("{}", l.0); } } }
    #[test] fn explorer_is_never_ended() { assert!(!may_end(r"C:\Windows\EXPLORER.EXE") && !may_end(r"C:\Windows\System32\ApplicationFrameHost.exe") && !may_end("") && may_end(r"C:\x\notes.exe")); }
}
