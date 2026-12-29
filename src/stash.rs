//! Files and pieces of text dropped on the pill, kept at hand. Of a file only the address is remembered: it stays where it is.
use crate::{with, Hit};
use std::cell::RefCell;
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, System::{Com::*, Memory::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::Shell::*}};

pub const MOST: usize = 16;
/// What a kept text starts with in the list. No path can.
const TEXT: &str = "text|";
const LONGEST: usize = 20_000;
/// The text itself, when it is one.
pub fn text(p: &str) -> Option<&str> { p.strip_prefix(TEXT) }
/// What it is called: the end of a path, or the start of a text.
pub fn name(p: &str) -> String { match text(p) { Some(t) => t.split_whitespace().take(12).collect::<Vec<_>>().join(" ").chars().take(60).collect(), None => p.trim_end_matches('\\').rsplit('\\').next().unwrap_or(p).into() } }
/// How a dropped text goes into the list. None for nothing, and for more than belongs in a settings file.
fn kept(t: &str) -> Option<String> { let t = t.trim_end_matches('\0').trim(); (!t.is_empty() && t.len() <= LONGEST).then(|| format!("{TEXT}{t}")) }

/// Takes files dropped on one pill.
#[implement(IDropTarget)]
struct Pill;
/// Never "move", because then the program the files come from would delete them.
fn answer(allowed: DROPEFFECT, wanted: bool) -> DROPEFFECT { [DROPEFFECT_LINK, DROPEFFECT_COPY].into_iter().find(|e| wanted && allowed.0 & e.0 != 0).unwrap_or(DROPEFFECT_NONE) }
impl IDropTarget_Impl for Pill_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let ok = d.as_ref().is_some_and(|d| !files(d).is_empty());
        with(|a| a.dropping(ok));
        unsafe { *e = answer(*e, ok); }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> { unsafe { *e = answer(*e, with(|a| a.drop_here).unwrap_or(false)); } Ok(()) }
    fn DragLeave(&self) -> Result<()> { with(|a| a.dropping(false)); Ok(()) }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let f = d.as_ref().map(files).unwrap_or_default();
        unsafe { *e = answer(*e, !f.is_empty()); }
        with(|a| { a.dropping(false); a.keep(f) });
        Ok(())
    }
}
/// The icons, where only the Recycle Bin takes files. Windows' own bin does the rest: it asks when it should, and can put them back.
#[implement(IDropTarget)]
struct Bin(HWND, RefCell<Option<IDropTarget>>);
impl Bin_Impl {
    fn over(&self, p: &POINTL) -> bool {
        let mut p = POINT { x: p.x, y: p.y };
        unsafe { let _ = ScreenToClient(self.0, &mut p); }
        with(|a| a.hit(self.0, LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize)) == Hit::Bin).unwrap_or(false)
    }
    /// What the bin says to files at this place.
    fn ask(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) {
        let bin = self.1.borrow().clone().filter(|_| self.over(p));
        unsafe {
            if !bin.is_some_and(|b| b.DragOver(k, *p, e).is_ok()) { *e = DROPEFFECT_NONE; }
            with(|a| a.binning(self.0, *e != DROPEFFECT_NONE));
        }
    }
}
impl IDropTarget_Impl for Bin_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let bin: Option<IDropTarget> = SHCreateItemFromParsingName::<_, _, IShellItem>(w!("shell:RecycleBinFolder"), None).and_then(|i| i.BindToHandler(None, &BHID_SFUIObject)).ok();
            let mut allowed = *e;
            *self.1.borrow_mut() = bin.filter(|b| b.DragEnter(d.as_ref(), k, *p, &mut allowed).is_ok());
        }
        self.ask(k, p, e);
        Ok(())
    }
    fn DragOver(&self, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> { self.ask(k, p, e); Ok(()) }
    fn DragLeave(&self) -> Result<()> {
        with(|a| a.binning(self.0, false));
        if let Some(b) = self.1.take() { unsafe { let _ = b.DragLeave(); } }
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, k: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        let over = self.over(p);
        with(|a| a.binning(self.0, false));
        let Some(b) = self.1.take() else { unsafe { *e = DROPEFFECT_NONE; } return Ok(()) };
        unsafe { if over { b.Drop(d.as_ref(), k, *p, e) } else { *e = DROPEFFECT_NONE; b.DragLeave() } }
    }
}
pub fn accept_bin(apps: HWND) { unsafe { if let Err(e) = RegisterDragDrop(apps, &IDropTarget::from(Bin(apps, Default::default()))) { eprintln!("bin: {e}"); } } }
pub fn accept(pill: HWND) { unsafe { if let Err(e) = RegisterDragDrop(pill, &IDropTarget::from(Pill)) { eprintln!("drop: {e}"); } } }
const fn format(kind: CLIPBOARD_FORMAT) -> FORMATETC { FORMATETC { cfFormat: kind.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 } }
/// The files, or else the text. A program that offers both, like a browser with a picture, means the file.
fn files(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP)) else {
            let Ok(mut m) = d.GetData(&format(CF_UNICODETEXT)) else { return vec![] };
            let (p, n) = (GlobalLock(m.u.hGlobal) as *const u16, GlobalSize(m.u.hGlobal) / 2);
            let t = if p.is_null() { String::new() } else { let all = std::slice::from_raw_parts(p, n); String::from_utf16_lossy(&all[..all.iter().position(|c| *c == 0).unwrap_or(n)]) };
            let _ = GlobalUnlock(m.u.hGlobal);
            ReleaseStgMedium(&mut m);
            return kept(&t).into_iter().collect()
        };
        let h = HDROP(m.u.hGlobal.0);
        let v = (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
            let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b));
            String::from_utf16_lossy(&b[..n as usize])
        }).filter(|p| !p.is_empty()).collect();
        ReleaseStgMedium(&mut m);
        v
    }
}
fn as_data(t: &str) -> Result<IDataObject> {
    unsafe {
        let d: IDataObject = SHCreateDataObject(None, None, None)?;
        let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let m = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2)?;
        std::ptr::copy_nonoverlapping(w.as_ptr(), GlobalLock(m) as *mut u16, w.len());
        let _ = GlobalUnlock(m);
        d.SetData(&format(CF_UNICODETEXT), &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: m }, ..Default::default() }, true)?;
        Ok(d)
    }
}
/// Carries a kept file or text out to another program. It returns when the mouse button comes up, so nothing may be borrowed here.
pub fn carry(path: &str) {
    unsafe {
        let d = match text(path) { Some(t) => as_data(t), None => SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None).and_then(|i| i.BindToHandler::<_, IDataObject>(None, &BHID_DataObject)) };
        let r = d.and_then(|d| SHDoDragDrop(None, &d, None, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0)));
        if let Err(e) = r { eprintln!("carry: {e}"); }
    }
}
/// False only when the file is certainly gone. A drive that is not plugged in may come back.
pub fn there(p: &str) -> bool { p.starts_with(r"\\") || std::path::Path::new(p).exists() || !p.get(..3).is_some_and(|d| std::path::Path::new(d).exists()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn never_moves() {
        let all = DROPEFFECT(7);
        assert_eq!((answer(all, true), answer(DROPEFFECT_COPY, true), answer(DROPEFFECT_MOVE, true), answer(all, false)), (DROPEFFECT_LINK, DROPEFFECT_COPY, DROPEFFECT_NONE, DROPEFFECT_NONE));
    }
    #[test] fn keeps_text() {
        let k = kept(" let a = 1;\n  let b = 2;\r\n\0").unwrap();
        assert_eq!((text(&k), name(&k).as_str()), (Some("let a = 1;\n  let b = 2;"), "let a = 1; let b = 2;"));
        assert_eq!((kept(" \n"), kept(&"a".repeat(LONGEST + 1)), text(r"C:\a.txt"), name(r"C:\b\a.txt").as_str()), (None, None, None, "a.txt"));
        unsafe { let _ = OleInitialize(None); }
        assert_eq!(files(&as_data("let a = 1;").unwrap()), ["text|let a = 1;"]); // out and in again
    }
    #[test] fn gone_or_only_unplugged() { assert!(there(r"C:\Windows\explorer.exe") && !there(r"C:\no such file") && there(r"\\server\x")); }
}
