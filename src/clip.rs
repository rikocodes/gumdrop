//! Copying, and the text you copied before. The history lives in memory only; pinned items are saved.
use windows::{core::*, Win32::{Foundation::*, System::{DataExchange::*, Memory::*}}};

const KEEP: usize = 50;
const LONGEST: usize = 100_000; // letters; a longer copy is not worth the memory
const TEXT_FORMAT: u32 = 13; // CF_UNICODETEXT

pub fn copy(t: &str) {
    let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) else { return };
        std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(m) as *mut u16, t.len());
        let _ = GlobalUnlock(m);
        if OpenClipboard(None).is_ok() { let _ = EmptyClipboard(); let _ = SetClipboardData(TEXT_FORMAT, Some(HANDLE(m.0))); let _ = CloseClipboard(); }
    }
}
/// The outer error means another program is holding the clipboard.
fn open<T>(f: impl FnOnce() -> Option<T>) -> Result<Option<T>> {
    unsafe { OpenClipboard(None)?; let t = f(); let _ = CloseClipboard(); Ok(t) }
}
fn text() -> Option<String> {
    unsafe {
        let m = HGLOBAL(GetClipboardData(TEXT_FORMAT).ok()?.0);
        let p = GlobalLock(m) as *const u16;
        if p.is_null() { return None }
        let s = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
        let s = &s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())];
        let s = (s.len() <= LONGEST).then(|| String::from_utf16_lossy(s));
        let _ = GlobalUnlock(m);
        s
    }
}
pub fn paste() -> Option<String> { open(text).ok().flatten() }
/// Password managers mark their copies with these names.
fn secret() -> bool {
    unsafe {
        let has = |n| { let f = RegisterClipboardFormatW(n); IsClipboardFormatAvailable(f).is_ok().then_some(f) };
        if has(w!("ExcludeClipboardContentFromMonitorProcessing")).is_some() || has(w!("Clipboard Viewer Ignore")).is_some() { return true }
        let Some(f) = has(w!("CanIncludeInClipboardHistory")) else { return false };
        let Ok(h) = GetClipboardData(f) else { return true };
        let p = GlobalLock(HGLOBAL(h.0)) as *const u32;
        if p.is_null() { return true }
        let no = GlobalSize(HGLOBAL(h.0)) < 4 || p.read_unaligned() == 0;
        let _ = GlobalUnlock(HGLOBAL(h.0));
        no
    }
}
/// Adds what was just copied to the history, newest first.
pub fn remember(history: &mut Vec<String>) -> Result<()> {
    if let Some(t) = open(|| if secret() { None } else { text() })? { add(history, t); }
    Ok(())
}
fn add(history: &mut Vec<String>, t: String) {
    if t.trim().is_empty() { return }
    history.retain(|h| *h != t);
    history.insert(0, t);
    history.truncate(KEEP);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn history() {
        let mut h = vec![];
        for t in ["a", "b", "  ", "a"] { add(&mut h, t.into()); }
        assert_eq!(h, ["a", "b"]);
        for i in 0..60 { add(&mut h, i.to_string()); }
        assert_eq!((h.len(), h[0].as_str()), (KEEP, "59"));
    }
}
