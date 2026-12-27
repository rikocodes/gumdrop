//! Workspaces: saving where windows are, and putting them back.
// shortcut: remembers apps and positions, not the documents or tabs inside them; apps would each need their own support for that.
use crate::{shell::{self, Window}, store::{Pin, Placed}};
use windows::{core::*, Win32::{Foundation::*, Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath}, System::{Com::CoTaskMemFree, Registry::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

pub fn save(windows: &[Window]) -> Vec<Placed> {
    windows.iter().filter_map(|w| {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        unsafe { GetWindowPlacement(w.hwnd, &mut p).ok()?; }
        let r = p.rcNormalPosition;
        Some(Placed { app: w.app.clone(), title: shell::title(w.hwnd), show: p.showCmd, at: [r.left, r.top, r.right, r.bottom] })
    }).collect()
}
pub fn place(h: HWND, p: &Placed) {
    let show = match SHOW_WINDOW_CMD(p.show as i32) { SW_SHOWMAXIMIZED => SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED => SW_SHOWMINNOACTIVE, _ => SW_SHOWNOACTIVATE };
    let w = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, showCmd: show.0 as u32, rcNormalPosition: RECT { left: p.at[0], top: p.at[1], right: p.at[2], bottom: p.at[3] }, ..Default::default() };
    // Twice, because moving to a monitor with another scale resizes the window the first time.
    unsafe { let _ = SetWindowPlacement(h, &w); let _ = SetWindowPlacement(h, &w); }
}
/// Same Start menu entry, or the same program name when one of them has no entry. Folders change when an app updates itself.
pub fn same(a: &str, b: &str) -> bool {
    let part = |s: &str| { let (id, exe) = s.split_once('|').unwrap_or(("", s)); (id.to_string(), exe.rsplit('\\').next().unwrap_or("").to_lowercase()) };
    let (a, b) = (part(a), part(b));
    if a.0.is_empty() || b.0.is_empty() { a.1 == b.1 } else { a.0 == b.0 }
}
/// Pairs saved windows with open ones: same app and title first, then same app.
pub fn pair<'a>(saved: &'a [Placed], open: &[(HWND, String, String)]) -> (Vec<(HWND, &'a Placed)>, Vec<&'a Placed>) {
    let (mut free, mut left, mut pairs): (Vec<_>, Vec<_>, Vec<_>) = (open.iter().collect(), saved.iter().collect(), vec![]);
    for exact in [true, false] {
        left.retain(|p| {
            let Some(i) = free.iter().position(|w| same(&w.1, &p.app) && (!exact || w.2 == p.title)) else { return true };
            pairs.push((free.remove(i).0, *p));
            false
        });
    }
    (pairs, left)
}
/// What a person calls this app.
pub fn name(app: &str) -> String {
    if let Some(n) = crate::profiles::name(app) { return n }
    let (id, exe) = app.split_once('|').unwrap_or(("", app));
    let listed = |id: &str| -> Result<String> { unsafe {
        let p = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None)?.GetDisplayName(SIGDN_NORMALDISPLAY)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s?)
    } };
    if !id.is_empty() { if let Ok(n) = listed(id) { return n } }
    let file = exe.rsplit('\\').next().unwrap_or(exe);
    file.rsplit_once('.').map_or(file, |f| f.0).into()
}
/// The key of an app in the Start menu, with its program where Windows knows it. Some windows only tell us their program.
pub fn key(id: &str) -> String {
    let exe = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None).and_then(|i| {
        let p = i.GetString(&PKEY_Link_TargetParsingPath)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s?)
    }) }.unwrap_or_default();
    format!("{id}|{exe}")
}
/// The apps pinned to the Windows taskbar, in their order. Only reads.
// shortcut: the order comes from a value Microsoft does not document; if it changes, nothing is brought over and pinning by hand still works.
pub fn pinned() -> Vec<Pin> {
    let mut n = 0u32;
    let place = (HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband"), w!("Favorites"));
    let mut b = vec![];
    unsafe {
        if RegGetValueW(place.0, place.1, place.2, RRF_RT_REG_BINARY, None, None, Some(&mut n)).is_err() { return vec![] }
        b.resize(n as usize, 0u8);
        if RegGetValueW(place.0, place.1, place.2, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_err() { return vec![] }
    }
    let folder = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut v: Vec<Pin> = vec![];
    for t in words(&b) {
        let app = if t.ends_with(".lnk") {
            let file = folder.join(t.rsplit('\\').next().unwrap_or(&t));
            if !file.is_file() { continue }
            let read = |k: *const PROPERTYKEY| unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(file.as_path()), None).and_then(|i| { let p = i.GetString(k)?; let s = p.to_string(); CoTaskMemFree(Some(p.0 as _)); Ok(s?) }) }.unwrap_or_default();
            format!("{}|{}", read(&PKEY_AppUserModel_ID), read(&PKEY_Link_TargetParsingPath))
        } else { key(&t) };
        if app.len() < 3 || v.iter().any(|p| same(&p.app, &app)) { continue }
        let name = if t.ends_with(".lnk") { t.rsplit('\\').next().unwrap_or(&t).trim_end_matches(".lnk").into() } else { name(&app) };
        if t.ends_with(".lnk") || name != t { v.push(Pin { app, name, folder: 0 }); }
    }
    v
}
/// Shortcut names and Store app names inside a block of bytes, in order and once each.
fn words(b: &[u8]) -> Vec<String> {
    let mut found: Vec<(usize, String)> = vec![];
    for start in [0, 1] {
        let units: Vec<u16> = b.get(start..).unwrap_or(&[]).chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        let mut at = 0;
        for run in units.split(|u| *u < 32) {
            if let Ok(t) = String::from_utf16(run) {
                // Bytes in front of a Store name can read as one more letter, so only its tail counts.
                let tail = t.rsplit(|c: char| !c.is_ascii_alphanumeric() && !"._-!".contains(c)).next().unwrap_or("");
                let store = tail.split_once('!').is_some_and(|(a, b)| a.contains('_') && !b.is_empty());
                let t = if store { tail.to_string() } else { t };
                if t.ends_with(".lnk") && t.len() > 4 || store { found.push((start + at * 2, t)); }
            }
            at += run.len() + 1;
        }
    }
    found.sort();
    let mut once: Vec<String> = vec![];
    for (_, t) in found { if !once.contains(&t) { once.push(t); } }
    once
}
pub fn launch(app: &str, show: SHOW_WINDOW_CMD) { start(app, w!("open"), show); }
/// Windows asks first. An app that has no such form just opens nothing.
pub fn launch_as_admin(app: &str) { start(app, w!("runas"), SW_SHOWNORMAL); }
fn start(app: &str, how: PCWSTR, show: SHOW_WINDOW_CMD) {
    let (id, exe) = app.split_once('|').unwrap_or(("", app));
    if let Some(a) = crate::profiles::asks(app) { unsafe { ShellExecuteW(None, how, &HSTRING::from(exe), &HSTRING::from(a), None, show); } return }
    let entry = HSTRING::from(format!("shell:AppsFolder\\{id}"));
    unsafe {
        let listed = !id.is_empty() && SHCreateItemFromParsingName::<_, _, IShellItem>(&entry, None).is_ok();
        let what = if listed { entry } else { exe.into() };
        if !what.is_empty() { ShellExecuteW(None, how, &what, None, None, show); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn same_app() {
        assert!(same(r"|C:\WINDOWS\a.exe", r"|C:\Windows\2\A.exe") && same(r"id|C:\1\a.exe", r"id|C:\2\a.exe"));
        assert!(same(r"id|C:\a.exe", r"|C:\2\a.exe") && !same("id|", r"|C:\a.exe"));
        assert!(!same("one|C:\\web.exe", "two|C:\\web.exe") && !same("|a.exe", "|b.exe"));
    }
    #[test] fn names_in_bytes() {
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).chain([0, 0]).collect::<Vec<u8>>();
        let b = [vec![7], wide("Google Chrome.lnk"), vec![0, 1, 2], wide("5319275A.Chat_cv1g!App"), wide("no!t this"), wide("Google Chrome.lnk")].concat();
        assert_eq!(words(&b), ["Google Chrome.lnk", "5319275A.Chat_cv1g!App"]);
    }
    /// Only reads. cargo test pinned -- --ignored --nocapture
    #[test] #[ignore] fn pinned_on_this_pc() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } for p in pinned() { println!("{} = {}", p.name, p.app); } }
    #[test] fn pairing() {
        let p = |a: &str, t: &str| Placed { app: a.into(), title: t.into(), ..Default::default() };
        let w = |n: isize, a: &str, t: &str| (HWND(n as _), a.to_string(), t.to_string());
        let saved = [p("web", "one"), p("web", "two"), p("notes", "n")];
        let (pairs, left) = pair(&saved, &[w(1, "web", "two"), w(2, "web", "other"), w(3, "game", "g")]);
        assert_eq!(pairs.iter().map(|x| (x.0.0 as isize, x.1.title.as_str())).collect::<Vec<_>>(), [(1, "two"), (2, "one")]);
        assert_eq!(left, [&saved[2]]);
    }
}
