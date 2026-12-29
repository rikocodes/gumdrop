//! A window to write notes in. The text box is Windows' own, so undo, spelling out Chinese and screen readers just work.
//! What is written is kept in notes.txt beside the settings, a moment after the last key.
use crate::{store, words::h};
use std::cell::{Cell, RefCell};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW, UI::{Controls::{SetWindowTheme, EM_SETLIMITTEXT}, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*}}};

const PAD: i32 = 14;
const SAVE: usize = 1;
thread_local! {
    static OPEN: Cell<HWND> = Cell::new(HWND::default());
    static LOOK: Cell<([u8; 3], [u8; 3])> = const { Cell::new(([0; 3], [0; 3])) }; // the back and the ink
    static BRUSH: RefCell<Option<(HBRUSH, HFONT)>> = const { RefCell::new(None) };
}
fn path() -> std::path::PathBuf { store::home().join("notes.txt") }
fn colour(c: [u8; 3]) -> COLORREF { COLORREF(c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16) }
fn edit(w: HWND) -> HWND { unsafe { GetWindow(w, GW_CHILD).unwrap_or_default() } }
fn save(w: HWND) {
    let mut b = vec![0u16; unsafe { GetWindowTextLengthW(edit(w)) } as usize + 1];
    let n = unsafe { GetWindowTextW(edit(w), &mut b) } as usize;
    keep(&String::from_utf16_lossy(&b[..n]));
}
fn keep(t: &str) {
    let new = path().with_extension("new");
    if let Err(e) = std::fs::create_dir_all(store::home()).and_then(|_| std::fs::write(&new, t)).and_then(|_| std::fs::rename(&new, path())) { eprintln!("notes: {e}"); }
}
/// `old` with a line more at its end.
fn with_line(old: &str, line: &str) -> String { format!("{}{}{line}\r\n", old, if old.is_empty() || old.ends_with('\n') { "" } else { "\r\n" }) }
/// The lines that say something.
pub fn lines() -> Vec<String> { std::fs::read_to_string(path()).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect() }
pub fn shown() -> bool { !OPEN.get().is_invalid() }
/// Writes one line at the end, whether the window is open or not.
pub fn add(line: &str) {
    let w = OPEN.get();
    if w.is_invalid() { return keep(&with_line(&std::fs::read_to_string(path()).unwrap_or_default(), line)) }
    save(w);
    let all = with_line(&std::fs::read_to_string(path()).unwrap_or_default(), line);
    unsafe { let _ = SetWindowTextW(edit(w), &HSTRING::from(all.as_str())); }
    keep(&all);
}
/// Opens the window in the middle of `area`, or brings it back to the front.
pub fn open(area: RECT, scale: f32, back: [u8; 3], ink: [u8; 3]) -> Result<HWND> {
    unsafe {
        let old = OPEN.get();
        if !old.is_invalid() { let _ = ShowWindow(old, SW_RESTORE); return Ok(old) }
        LOOK.set((back, ink));
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        // Only the first call registers it.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(run), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("BarNotes"), ..Default::default() });
        let (wide, tall) = ((380. * scale) as i32, (420. * scale) as i32);
        let w = CreateWindowExW(WS_EX_TOOLWINDOW, w!("BarNotes"), &h("Notes"), WS_OVERLAPPEDWINDOW, (area.left + area.right - wide) / 2, (area.top + area.bottom - tall) / 2, wide, tall, None, None, Some(inst), None)?;
        let dark: BOOL = (ink[0] > 128).into();
        let _ = DwmSetWindowAttribute(w, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as _, 4);
        for (what, c) in [(DWMWA_CAPTION_COLOR, back), (DWMWA_TEXT_COLOR, ink)] { let _ = DwmSetWindowAttribute(w, what, &colour(c) as *const _ as _, 4); }
        let e = CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_NOHIDESEL) as u32), 0, 0, 0, 0, Some(w), None, Some(inst), None)?;
        if dark.as_bool() { let _ = SetWindowTheme(e, w!("DarkMode_Explorer"), None); }
        SendMessageW(e, EM_SETLIMITTEXT, Some(WPARAM(0)), None);
        let _ = SetWindowTextW(e, &HSTRING::from(std::fs::read_to_string(path()).unwrap_or_default()));
        OPEN.set(w);
        paint(w);
        let _ = ShowWindow(w, SW_SHOW);
        let n = WPARAM(GetWindowTextLengthW(e) as usize);
        SendMessageW(e, 0xB1, Some(n), Some(LPARAM(n.0 as isize))); // EM_SETSEL: go on after what is there
        Ok(w)
    }
}
/// Makes the brush and the letters for the screen the window is on.
unsafe fn paint(w: HWND) {
    drop_tools();
    let k = GetDpiForWindow(w) as i32;
    let font = CreateFontW(-15 * k / 96, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Text"));
    BRUSH.set(Some((CreateSolidBrush(colour(LOOK.get().0)), font)));
    SendMessageW(edit(w), WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    fit(w);
}
fn drop_tools() { if let Some((b, f)) = BRUSH.take() { unsafe { let _ = DeleteObject(b.into()); let _ = DeleteObject(f.into()); } } }
unsafe fn fit(w: HWND) {
    let mut r = RECT::default();
    let _ = GetClientRect(w, &mut r);
    let p = PAD * GetDpiForWindow(w) as i32 / 96;
    let _ = MoveWindow(edit(w), p, p / 2, r.right - p - p / 3, r.bottom - p, true);
}
extern "system" fn run(w: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_SIZE => fit(w),
            WM_SETFOCUS => { let _ = SetFocus(Some(edit(w))); }
            WM_DPICHANGED => { let r = &*(l.0 as *const RECT); let _ = SetWindowPos(w, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); paint(w); }
            WM_COMMAND if (a.0 >> 16) as u32 == EN_CHANGE => { SetTimer(Some(w), SAVE, 700, None); }
            WM_TIMER => { let _ = KillTimer(Some(w), SAVE); save(w); }
            WM_CTLCOLOREDIT => {
                let (back, ink) = LOOK.get();
                let dc = HDC(a.0 as _);
                SetBkColor(dc, colour(back));
                SetTextColor(dc, colour(ink));
                return LRESULT(BRUSH.with_borrow(|b| b.map_or(0, |b| b.0.0 as isize)))
            }
            WM_ERASEBKGND => { let mut r = RECT::default(); let _ = GetClientRect(w, &mut r); if let Some(b) = BRUSH.with_borrow(|b| *b) { FillRect(HDC(a.0 as _), &r, b.0); } return LRESULT(1) }
            WM_CLOSE | WM_ENDSESSION => { save(w); if m == WM_CLOSE { let _ = DestroyWindow(w); } return LRESULT(0) }
            WM_NCDESTROY => { OPEN.set(HWND::default()); drop_tools(); }
            _ => {}
        }
        DefWindowProcW(w, m, a, l)
    }
}
/// Before the bar ends.
pub fn close() { let w = OPEN.get(); if !w.is_invalid() { save(w); } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lines() { assert_eq!((with_line("", "a"), with_line("a", "b"), with_line("a\r\n", "b")), ("a\r\n".into(), "a\r\nb\r\n".into(), "a\r\nb\r\n".into())); }
}
