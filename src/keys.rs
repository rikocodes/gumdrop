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

/// Win with a number, the number in the low byte counted from 0, and the keys held with it.
pub const PICK: usize = 10;
pub const SHIFT: usize = 0x100;
pub const CONTROL: usize = 0x200;
pub const ALT: usize = 0x400;
/// Win with T, B, A, N and X.
pub const APPS: usize = 11;
pub const CORNER: usize = 12;
pub const CONTROLS: usize = 13;
pub const NOTES: usize = 14;
pub const MENU: usize = 15;
/// Caps Lock was let go.
pub const CAPS: usize = 16;
/// A volume key, in LPARAM.
pub const SOUND: usize = 17;
/// A number typed while the switcher is up, in LPARAM.
pub const NUMBER: usize = 18;
/// Delete, while the switcher is up.
pub const CLOSE: usize = 19;
/// The number on a key, also where a keyboard needs Shift for its numbers.
fn number(vk: VIRTUAL_KEY) -> Option<u16> { match vk.0 { k @ 0x30..=0x39 => Some(k - 0x30), k @ 0x60..=0x69 => Some(k - 0x60), _ => None } }
/// True while the volume keys are for us.
pub static VOLUME: AtomicBool = AtomicBool::new(false);
/// What a key means together with Win. The others stay with Windows.
fn with_win(vk: VIRTUAL_KEY, shift: bool, control: bool, alt: bool) -> Option<(usize, u16)> {
    let more = shift as usize * SHIFT + control as usize * CONTROL + alt as usize * ALT;
    match vk {
        VIRTUAL_KEY(k @ 0x30..=0x39) => Some((PICK, ((k as usize + 9 - 0x30) % 10 + more) as u16)),
        _ if more > 0 => None,
        VK_T => Some((APPS, 0)), VK_B => Some((CORNER, 0)), VK_A => Some((CONTROLS, 0)), VK_N => Some((NOTES, 0)), VK_X => Some((MENU, 0)),
        _ => None,
    }
}
/// The key that was taken from Windows and is still down, so it does not see that one come up either.
static TAKEN: AtomicIsize = AtomicIsize::new(0);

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
/// Gives a key that was taken after all back to the window in front.
pub fn pass(vk: VIRTUAL_KEY) {
    let k = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: OURS, ..Default::default() } } };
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
    if !down && vk == VK_CAPITAL { send(CAPS, 0); }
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
    if matches!(vk, VK_VOLUME_UP | VK_VOLUME_DOWN | VK_VOLUME_MUTE) && VOLUME.load(SeqCst) { if down { send(SOUND, vk.0); } return true }
    if TAKEN.load(SeqCst) == vk.0 as isize { if !down { TAKEN.store(0, SeqCst); } return true }
    if down && WIN_DOWN.load(SeqCst) && !SWITCHING.load(SeqCst) {
        if let Some((what, c)) = with_win(vk, held(VK_SHIFT), held(VK_CONTROL), held(VK_MENU)) { TAKEN.store(vk.0 as isize, SeqCst); mask(); send(what, c); return true }
    }
    if down && !WIN_DOWN.load(SeqCst) && !SWITCHING.load(SeqCst) && !held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_MENU) && crate::peep::takes(vk) { TAKEN.store(vk.0 as isize, SeqCst); return true }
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
        VK_DELETE => send(CLOSE, 0),
        k if number(k).is_some() => send(NUMBER, number(k).unwrap_or(0)),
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn numbers() { assert_eq!((number(VIRTUAL_KEY(0x31)), number(VK_NUMPAD9), number(VK_A)), (Some(1), Some(9), None)); }
    #[test] fn with_the_windows_key() {
        let k = |c: u8, s, t, a| with_win(VIRTUAL_KEY(c as u16), s, t, a);
        assert_eq!((k(b'1', false, false, false), k(b'0', false, false, false)), (Some((PICK, 0)), Some((PICK, 9))));
        assert_eq!(k(b'3', true, true, false), Some((PICK, (2 + SHIFT + CONTROL) as u16)));
        assert_eq!((k(b'X', false, false, false), k(b'N', true, false, false), k(b'D', false, false, false)), (Some((MENU, 0)), None, None));
    }
}
