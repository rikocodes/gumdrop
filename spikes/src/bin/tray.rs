//! Spike: list tray icons by standing in front of the real Shell_TrayWnd, then click one of our own.
//! Every message is passed on to the real taskbar, so icons keep working there.
use std::{cell::RefCell, collections::BTreeMap, time::{Duration, Instant}};
use windows::{core::{w, PWSTR}, Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

#[derive(Default)]
struct Icon { exe: String, tip: String, callback: u32, has_image: bool }
thread_local! {
    static ICONS: RefCell<BTreeMap<(u32, u32), Icon>> = Default::default();
    static REAL: RefCell<HWND> = Default::default();
    static CLICKS: RefCell<u32> = Default::default();
}
const CLICK: u32 = WM_APP + 1;

fn exe(h: HWND) -> String {
    unsafe {
        let (mut pid, mut buf, mut n) = (0, [0u16; 260], 260);
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return "?".into() };
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        if r.is_err() { return "?".into() }
        String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().unwrap().into()
    }
}

/// Payload is { magic, message, NOTIFYICONDATAW with 32-bit handles }.
fn record(d: &[u8]) {
    let u = |o: usize| d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    if d.len() < 32 + 256 || u(0) != 0x34753423 { return }
    let (msg, hwnd, id, flags) = (u(4), u(12), u(16), NOTIFY_ICON_DATA_FLAGS(u(20)));
    ICONS.with_borrow_mut(|m| {
        if msg == NIM_DELETE.0 { m.remove(&(hwnd, id)); return }
        if msg != NIM_ADD.0 && msg != NIM_MODIFY.0 { return }
        let i = m.entry((hwnd, id)).or_default();
        if i.exe.is_empty() { i.exe = exe(HWND(hwnd as usize as _)); }
        if flags.contains(NIF_MESSAGE) { i.callback = u(24); }
        if flags.contains(NIF_ICON) { i.has_image = u(28) != 0; }
        if flags.contains(NIF_TIP) {
            let t: Vec<u16> = d[32..288].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            i.tip = String::from_utf16_lossy(&t);
        }
    });
}

unsafe extern "system" fn tray_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_COPYDATA {
        let c = &*(l.0 as *const COPYDATASTRUCT);
        if c.dwData == 1 && !c.lpData.is_null() { record(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)); }
        return SendMessageW(REAL.with_borrow(|r| *r), m, Some(w), Some(l));
    }
    DefWindowProcW(h, m, w, l)
}
unsafe extern "system" fn icon_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == CLICK && l.0 as u32 == WM_LBUTTONUP { CLICKS.with_borrow_mut(|c| *c += 1); }
    DefWindowProcW(h, m, w, l)
}
fn pump(d: Duration) {
    let t = Instant::now();
    let mut m = MSG::default();
    while t.elapsed() < d {
        unsafe { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); } }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let real = FindWindowW(w!("Shell_TrayWnd"), None)?;
        REAL.set(real);
        let inst = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: inst, lpszClassName: w!("Shell_TrayWnd"), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(icon_proc), hInstance: inst, lpszClassName: w!("SpikeIcon"), ..Default::default() });
        // Topmost puts ours first when apps look the class up. It is never shown.
        let ours = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        SetWindowPos(ours, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
        println!("ours is found first: {}", FindWindowW(w!("Shell_TrayWnd"), None)? == ours);

        // Our own icon, to prove clicking without touching anyone else's app.
        let owner = CreateWindowExW(Default::default(), w!("SpikeIcon"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
        let mut nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: owner, uID: 7,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP, uCallbackMessage: CLICK, hIcon: LoadIconW(None, IDI_APPLICATION)?, ..Default::default() };
        for (a, b) in nid.szTip.iter_mut().zip("spike icon".encode_utf16()) { *a = b; }
        println!("own icon accepted by Windows: {}", Shell_NotifyIconW(NIM_ADD, &nid).as_bool());

        // Asks every app to add its icons again, as after an Explorer restart.
        SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0))?;
        pump(Duration::from_secs(12));

        ICONS.with_borrow(|m| {
            println!("{} icons:", m.len());
            for i in m.values() { println!("  {:<32} image={} clickable={} has_name={}", i.exe, i.has_image, i.callback != 0, !i.tip.is_empty()); }
            if let Some(i) = m.get(&(owner.0 as usize as u32, 7)) { let _ = PostMessageW(Some(owner), i.callback, WPARAM(7), LPARAM(WM_LBUTTONUP as isize)); }
        });
        pump(Duration::from_millis(200));
        let clicked = CLICKS.with_borrow(|c| *c) == 1;
        println!("click delivered: {clicked}");
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        DestroyWindow(ours)?;
        println!("{}", if clicked && ICONS.with_borrow(|m| !m.is_empty()) { "PASS" } else { "FAIL" });
    }
    Ok(())
}
