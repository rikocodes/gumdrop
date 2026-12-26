//! Takes over the Win key and Alt+Tab. Windows keeps both when an administrator window is in front,
//! because it does not show those key presses to normal programs.
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use windows::Win32::{Foundation::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// Sent to the control window as `msg`, with the letter in LPARAM for `CHAR`.
pub const SEARCH: usize = 0;
pub const NEXT: usize = 1;
pub const PREVIOUS: usize = 2;
pub const UP: usize = 3;
pub const DOWN: usize = 4;
pub const CHAR: usize = 5;
pub const BACK: usize = 6;
pub const COMMIT: usize = 7;
pub const CANCEL: usize = 8;
/// Keys were let go that may have changed the keyboard language. Windows tells no other program when it does.
pub const LANGUAGE: usize = 9;

/// True while the window switcher is up. The hook then swallows every key except Alt.
pub static SWITCHING: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_ALONE: AtomicBool = AtomicBool::new(false);
static HUB: AtomicIsize = AtomicIsize::new(0);
const OURS: usize = 0x7A5B; // marks keys sent from here

pub fn start(hub: HWND, msg: u32) {
    HUB.store(hub.0 as isize, SeqCst);
    MSG_ID.store(msg as isize, SeqCst);
    // Its own thread, so a busy interface never delays typing.
    std::thread::spawn(|| unsafe {
        if SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0).is_err() { return }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {}
    });
}
static MSG_ID: AtomicIsize = AtomicIsize::new(0);
fn send(what: usize, c: u16) { unsafe { let _ = PostMessageW(Some(HWND(HUB.load(SeqCst) as _)), MSG_ID.load(SeqCst) as u32, WPARAM(what), LPARAM(c as isize)); } }

/// Taps an unassigned key, so Windows does not open Start or a window's menu when Win or Alt is released.
fn mask() {
    let k = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } };
    unsafe { SendInput(&[k(false), k(true)], size_of::<INPUT>() as i32); }
}
fn held(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
    if code == 0 && k.dwExtraInfo != OURS && key(VIRTUAL_KEY(k.vkCode as u16), k, matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN)) { return LRESULT(1) }
    CallNextHookEx(None, code, w, l)
}
/// Returns true to swallow the key.
fn key(vk: VIRTUAL_KEY, k: &KBDLLHOOKSTRUCT, down: bool) -> bool {
    // Win+Space, Alt+Shift and Ctrl+Shift.
    if !down && match vk {
        VK_LWIN | VK_RWIN => !WIN_ALONE.load(SeqCst),
        VK_SPACE => WIN_DOWN.load(SeqCst),
        VK_LSHIFT | VK_RSHIFT => held(VK_MENU) || held(VK_CONTROL),
        VK_LMENU | VK_RMENU | VK_LCONTROL | VK_RCONTROL => held(VK_SHIFT),
        _ => false,
    } { send(LANGUAGE, 0); }
    if vk == VK_LWIN || vk == VK_RWIN {
        if !down { WIN_DOWN.store(false, SeqCst); if WIN_ALONE.swap(false, SeqCst) { mask(); send(SEARCH, 0); } }
        else if !WIN_DOWN.swap(true, SeqCst) { WIN_ALONE.store(!held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_MENU), SeqCst); }
        return false
    }
    WIN_ALONE.store(false, SeqCst);
    if vk == VK_LMENU || vk == VK_RMENU || vk == VK_MENU {
        if !down && SWITCHING.swap(false, SeqCst) { send(COMMIT, 0); }
        return false
    }
    let switching = SWITCHING.load(SeqCst);
    if !switching && !(vk == VK_TAB && k.flags.contains(LLKHF_ALTDOWN) && !held(VK_CONTROL)) { return false }
    if vk == VK_SHIFT || vk == VK_LSHIFT || vk == VK_RSHIFT { return false }
    if !down { return true }
    match vk {
        VK_TAB => {
            if !SWITCHING.swap(true, SeqCst) { mask(); }
            send(if held(VK_SHIFT) { PREVIOUS } else { NEXT }, 0);
        }
        VK_RIGHT => send(NEXT, 0),
        VK_LEFT => send(PREVIOUS, 0),
        VK_UP => send(UP, 0),
        VK_DOWN => send(DOWN, 0),
        VK_BACK => send(BACK, 0),
        VK_RETURN => { SWITCHING.store(false, SeqCst); send(COMMIT, 0) }
        VK_ESCAPE => { SWITCHING.store(false, SeqCst); send(CANCEL, 0) }
        _ => unsafe {
            // The letter as if Alt were not held, in the keyboard layout of the window in front.
            let mut b = [0; 4];
            let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
            if ToUnicodeEx(k.vkCode, k.scanCode, &[0; 256], &mut b, 4, Some(layout)) == 1 && b[0] >= 32 { send(CHAR, b[0]); }
        }
    }
    true
}
