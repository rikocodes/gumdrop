//! Spike: take over the Win key and Alt+Tab with a low-level keyboard hook, using simulated key presses.
use std::{sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst}, time::{Duration, Instant}};
use windows::{core::PWSTR, Win32::{Foundation::*, System::Threading::*, UI::{Input::KeyboardAndMouse::*, Shell::IsUserAnAdmin, WindowsAndMessaging::*}}};

static ON: AtomicBool = AtomicBool::new(false);
static WIN_ALONE: AtomicBool = AtomicBool::new(false);
static WIN_TAPS: AtomicU32 = AtomicU32::new(0);
static ALT_TABS: AtomicU32 = AtomicU32::new(0);
static WORST_US: AtomicU32 = AtomicU32::new(0);
const OURS: usize = 0x7A5B; // marks keys sent by the hook itself

fn key(vk: u16, up: bool, tag: usize) {
    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT {
        wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, time: 0, dwExtraInfo: tag } } };
    unsafe { SendInput(&[i], size_of::<INPUT>() as i32); }
}
// An unassigned key between Win/Alt down and up stops Windows opening Start or a menu.
fn mask() { key(0xE8, false, OURS); key(0xE8, true, OURS); }

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let t = Instant::now();
    let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
    let mut eat = false;
    if code == 0 && ON.load(SeqCst) && k.dwExtraInfo != OURS {
        let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
        if win && down { WIN_ALONE.store(true, SeqCst); }
        else if win { if WIN_ALONE.swap(false, SeqCst) { WIN_TAPS.fetch_add(1, SeqCst); mask(); } }
        else { WIN_ALONE.store(false, SeqCst); }
        if k.vkCode == VK_TAB.0 as u32 && k.flags.contains(LLKHF_ALTDOWN) {
            eat = true;
            if down { ALT_TABS.fetch_add(1, SeqCst); mask(); }
        }
    }
    WORST_US.fetch_max(t.elapsed().as_micros() as u32, SeqCst);
    if eat { LRESULT(1) } else { CallNextHookEx(None, code, w, l) }
}

fn foreground() -> (isize, String) {
    unsafe {
        let h = GetForegroundWindow();
        let (mut pid, mut buf, mut n) = (0, [0u16; 260], 260);
        GetWindowThreadProcessId(h, Some(&mut pid));
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let _ = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
            let _ = CloseHandle(p);
        } else { n = 0 }
        (h.0 as isize, String::from_utf16_lossy(&buf[..n as usize]).rsplit('\\').next().unwrap().to_string())
    }
}
fn pause(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn tap_win() { key(VK_LWIN.0, false, 0); pause(40); key(VK_LWIN.0, true, 0); pause(900); }
fn alt_tab() {
    key(VK_LMENU.0, false, 0); pause(40); key(VK_TAB.0, false, 0); pause(40); key(VK_TAB.0, true, 0);
    pause(250); key(VK_LMENU.0, true, 0); pause(600);
}

fn main() {
    println!("running as administrator: {}", unsafe { IsUserAnAdmin().as_bool() });
    std::thread::spawn(|| unsafe {
        let _h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0).unwrap();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    });
    pause(300);
    let start = foreground();

    ON.store(true, SeqCst);
    tap_win(); let a = foreground();
    alt_tab(); let b = foreground();
    ON.store(false, SeqCst);
    let (wins, tabs, us) = (WIN_TAPS.load(SeqCst), ALT_TABS.load(SeqCst), WORST_US.load(SeqCst));

    // Control: the same presses with the takeover off must reach Windows.
    tap_win(); let c = foreground();
    tap_win();
    let d0 = foreground();
    alt_tab(); let d = foreground();
    alt_tab();

    println!("start in:            {}", start.1);
    println!("takeover, Win tap:   {} (caught {wins})", a.1);
    println!("takeover, Alt+Tab:   {} (caught {tabs})", b.1);
    println!("control, Win tap:    {}", c.1);
    println!("control, Alt+Tab:    {} -> {} (window changed: {})", d0.1, d.1, d.0 != d0.0);
    println!("slowest hook call:   {us} us");
    let caught = wins == 1 && tabs == 1 && a.0 == start.0 && b.0 == start.0;
    println!("{}", match (caught, c.0 != start.0 && d.0 != d0.0) {
        (true, true) => "PASS", (true, false) => "INCONCLUSIVE: control presses did not reach Windows", _ => "FAIL" });
}
