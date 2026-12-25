//! Files dropped on the pill, kept at hand. Only their addresses are remembered: the files themselves stay where they are.
use crate::with;
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Ole::*, SystemServices::MODIFIERKEYS_FLAGS}, UI::Shell::*}};

pub const MOST: usize = 16;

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
pub fn accept(pill: HWND) { unsafe { if let Err(e) = RegisterDragDrop(pill, &IDropTarget::from(Pill)) { eprintln!("drop: {e}"); } } }
fn files(d: &IDataObject) -> Vec<String> {
    let want = FORMATETC { cfFormat: CF_HDROP.0, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
    unsafe {
        let Ok(mut m) = d.GetData(&want) else { return vec![] };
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
/// Carries a kept file out to another program. It returns when the mouse button comes up, so nothing may be borrowed here.
pub fn carry(path: &str) {
    unsafe {
        let r = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(path), None).and_then(|i| i.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|d| SHDoDragDrop(None, &d, None, DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0)));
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
    #[test] fn gone_or_only_unplugged() { assert!(there(r"C:\Windows\explorer.exe") && !there(r"C:\no such file") && there(r"\\server\x")); }
}
