//! Copying, and the text and pictures you copied before. The history lives in memory only; pinned text is saved.
use crate::image::{self, Image};
use std::sync::{atomic::{AtomicU32, Ordering::SeqCst}, Arc, Mutex};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, DataExchange::*, Memory::*}}};

const KEEP: usize = 50;
const LONGEST: usize = 100_000; // letters; a longer copy is not worth the memory
const TEXT_FORMAT: u32 = 13; // CF_UNICODETEXT
const BITMAP_FORMAT: u32 = 8; // CF_DIB
const SHOTS: usize = 10;
const HEAVY: usize = 40 << 20; // bytes, for all kept pictures together

/// A copied picture. `small` is for the list, `at` the minute it was copied.
pub struct Shot { id: u32, png: Vec<u8>, pub w: u32, pub h: u32, pub small: Image, pub at: i64 }
impl PartialEq for Shot { fn eq(&self, o: &Self) -> bool { self.id == o.id } }
impl std::fmt::Debug for Shot { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Shot {}", self.id) } }
#[derive(Clone, PartialEq, Debug)]
pub enum Copied { Text(String), Shot(Arc<Shot>) }
/// Pictures that are ready to go in the history.
static READY: Mutex<Vec<Shot>> = Mutex::new(vec![]);

unsafe fn give(format: u32, b: &[u8]) {
    let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return };
    std::ptr::copy_nonoverlapping(b.as_ptr(), GlobalLock(m) as *mut u8, b.len());
    let _ = GlobalUnlock(m);
    let _ = SetClipboardData(format, Some(HANDLE(m.0)));
}
/// Puts a picture back, as it was and as the plain bitmap that every program takes. On a thread, because a big one takes a moment.
pub fn copy_shot(s: Arc<Shot>) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(b) = image::whole(&s.png).map(|i| bitmap(&i)) else { return };
        if OpenClipboard(None).is_err() { return }
        let _ = EmptyClipboard();
        give(RegisterClipboardFormatW(w!("PNG")), &s.png);
        give(BITMAP_FORMAT, &b);
        let _ = CloseClipboard();
    });
}
/// A bitmap knows nothing of see-through, so that becomes white. Its last line comes first.
fn bitmap(i: &Image) -> Vec<u8> {
    let mut b: Vec<u8> = [40, i.w, i.h, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    for line in i.bgra.chunks_exact(i.w as usize * 4).rev() { for p in line.chunks_exact(4) { let rest = 255 - p[3]; b.extend([p[0].saturating_add(rest), p[1].saturating_add(rest), p[2].saturating_add(rest), 255]); } }
    b
}
/// The bitmap on the clipboard as a file: the same with a few bytes in front, that say where the pixels start.
fn file(dib: &[u8]) -> Option<Vec<u8>> {
    let n = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (head, bits, packed, colours) = (n(0)?, n(12)? >> 16, n(16)?, n(32)?);
    let masks = if head == 40 { match packed { 3 => 12, 6 => 16, _ => 0 } } else { 0 };
    let table = 4 * if colours > 0 { colours.min(256) } else if bits <= 8 { 1 << bits } else { 0 };
    let start = 14 + head.checked_add(masks + table)?;
    Some([&b"BM"[..], &(14 + dib.len() as u32).to_le_bytes(), &[0; 4], &start.to_le_bytes(), dib].concat())
}
fn data(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let m = HGLOBAL(GetClipboardData(format).ok()?.0);
        let p = GlobalLock(m) as *const u8;
        if p.is_null() { return None }
        let b = Some(GlobalSize(m)).filter(|n| *n <= 200 << 20).map(|n| std::slice::from_raw_parts(p, n).to_vec());
        let _ = GlobalUnlock(m);
        b
    }
}
/// The picture on the clipboard, and whether it is a PNG already.
fn picture() -> Option<(Vec<u8>, bool)> { unsafe { data(RegisterClipboardFormatW(w!("PNG"))).map(|b| (b, true)).or_else(|| Some((file(&data(BITMAP_FORMAT)?)?, false))) } }
fn shot(b: Vec<u8>, is_png: bool, at: i64) -> Result<Shot> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let (w, h, small) = image::glance(&b, 64)?;
    Ok(Shot { id: NEXT.fetch_add(1, SeqCst), png: if is_png { b } else { image::png(&b)? }, w, h, small, at })
}
/// Moves the pictures that are ready into the history. The oldest make room.
pub fn collect(history: &mut Vec<Copied>) { for s in READY.lock().unwrap().drain(..) { put(history, s); } }
fn put(history: &mut Vec<Copied>, s: Shot) {
    // Windows may hand a picture back with a few empty bytes behind it.
    let old = history.iter().position(|h| matches!(h, Copied::Shot(o) if s.png.starts_with(&o.png)));
    let s = match old.map(|i| history.remove(i)) { Some(Copied::Shot(o)) => Shot { id: o.id, png: o.png.clone(), w: o.w, h: o.h, small: s.small, at: s.at }, _ => s };
    history.insert(0, Copied::Shot(Arc::new(s)));
    let (mut n, mut heavy) = (0, 0);
    history.retain(|h| { let Copied::Shot(s) = h else { return true }; n += 1; heavy += s.png.len(); n <= SHOTS && heavy <= HEAVY });
    history.truncate(KEEP);
}

pub fn copy(t: &str) {
    let t: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2) else { return };
        std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(m) as *mut u16, t.len());
        let _ = GlobalUnlock(m);
        // Another program may be reading it just now, which takes only a moment.
        if (0..10).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(5)); false }) { let _ = EmptyClipboard(); let _ = SetClipboardData(TEXT_FORMAT, Some(HANDLE(m.0))); let _ = CloseClipboard(); }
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
/// Another program may still have a look at what was just copied, so this tries for a moment.
pub fn paste() -> Option<String> { (0..10).find_map(|n| { if n > 0 { std::thread::sleep(std::time::Duration::from_millis(20)); } open(text).ok() }).flatten() }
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
/// Adds what was just copied to the history, newest first. A picture takes a moment, and `ready` is called when `collect` has it.
/// What a program offers as both, such as cells of a table, is kept as text.
pub fn remember(history: &mut Vec<Copied>, now: i64, ready: impl FnOnce() + Send + 'static) -> Result<()> {
    let Some((t, p)) = open(|| if secret() { None } else { let t = text(); let p = if t.is_none() { picture() } else { None }; Some((t, p)) })? else { return Ok(()) };
    if let Some(t) = t { add(history, t); }
    if let Some((b, is_png)) = p { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } if let Ok(s) = shot(b, is_png, now) { READY.lock().unwrap().push(s); ready(); } }); }
    Ok(())
}
fn add(history: &mut Vec<Copied>, t: String) {
    if t.trim().is_empty() || crate::accounts::whose(&t).is_some() { return } // a key for an account is nobody's business
    let t = Copied::Text(t);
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
        assert_eq!(h, ["a", "b"].map(|t| Copied::Text(t.into())));
        for i in 0..60 { add(&mut h, i.to_string()); }
        assert_eq!((h.len(), h[0].clone()), (KEEP, Copied::Text("59".into())));
    }
    #[test] fn pictures() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        // Two by two: red, half see-through black, green, blue.
        let i = Image { w: 2, h: 2, bgra: vec![0, 0, 255, 255, 0, 0, 0, 128, 0, 255, 0, 255, 255, 0, 0, 255] };
        let f = file(&bitmap(&i)).unwrap();
        let s = shot(f.clone(), false, 0).unwrap();
        assert_eq!(((s.w, s.h), image::whole(&s.png).unwrap().bgra), ((2, 2), vec![0, 0, 255, 255, 127, 127, 127, 255, 0, 255, 0, 255, 255, 0, 0, 255]));
        assert!(file(&[1, 2, 3]).is_none() && shot(vec![1; 90], true, 0).is_err());
        let mut h = vec![Copied::Text("t".into())];
        let again = [s.png.clone(), vec![0; 5]].concat();
        put(&mut h, s);
        add(&mut h, "u".into());
        put(&mut h, shot(again, true, 7).unwrap());
        assert!(h.len() == 3 && matches!(&h[0], Copied::Shot(s) if s.at == 7) && h[1] == Copied::Text("u".into()));
        for n in 1..20u8 { put(&mut h, shot(file(&bitmap(&Image { w: 1, h: 1, bgra: vec![n, 0, 0, 255] })).unwrap(), false, 0).unwrap()); }
        assert_eq!(h.iter().filter(|h| matches!(h, Copied::Shot(_))).count(), SHOTS);
    }
}
