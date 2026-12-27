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
/// The apps pinned to the Windows taskbar, in their order, and whether Gumdrop up to 0.7.1 failed to see them. Only reads.
// shortcut: they come from a value Microsoft does not document; if it changes, nothing is brought over and pinning by hand still works.
pub fn pinned() -> Vec<(Pin, bool)> {
    let mut n = 0u32;
    let place = (HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband"), w!("Favorites"));
    let mut b = vec![];
    unsafe {
        if RegGetValueW(place.0, place.1, place.2, RRF_RT_REG_BINARY, None, None, Some(&mut n)).is_err() { return vec![] }
        b.resize(n as usize, 0u8);
        if RegGetValueW(place.0, place.1, place.2, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_err() { return vec![] }
    }
    let mut v: Vec<(Pin, bool)> = vec![];
    for one in entries(&b) {
        let Some((pin, missed)) = read_pin(one) else { continue };
        // shortcut: two pins of one program that Windows gives no names of their own count as one, like their windows do.
        if !v.iter().any(|p| same(&p.0.app, &pin.app)) { v.push((pin, missed)); }
    }
    v
}
/// A shortcut file, or an entry of the Start menu. None when what it opens is gone.
fn read_pin(one: &[u8]) -> Option<(Pin, bool)> {
    let item: IShellItem2 = unsafe { SHCreateItemFromIDList(one.as_ptr() as _) }.ok()?;
    let read = |p: Result<PWSTR>| unsafe { let p = p?; let s = p.to_string(); CoTaskMemFree(Some(p.0 as _)); Result::Ok(s?) };
    let value = |k: *const PROPERTYKEY| read(unsafe { item.GetString(k) }).unwrap_or_default();
    let id = value(&PKEY_AppUserModel_ID);
    let (app, missed) = match read(unsafe { item.GetDisplayName(SIGDN_FILESYSPATH) }) {
        Ok(file) => {
            let file = std::path::Path::new(&file);
            if !file.is_file() { return None }
            // The shortcut of File Explorer names no program, but its windows do.
            let exe = if id == "Microsoft.Windows.Explorer" { format!(r"{}\explorer.exe", std::env::var("SystemRoot").unwrap_or(r"C:\Windows".into())) } else { value(&PKEY_Link_TargetParsingPath) };
            (format!("{id}|{exe}"), hidden(one, &file.file_name()?.to_string_lossy()))
        }
        Err(_) => {
            unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(format!("shell:AppsFolder\\{id}")), None) }.ok()?;
            (key(&id), !id.split_once('!').is_some_and(|i| i.0.contains('_')))
        }
    };
    if app.len() < 3 { return None }
    Some((Pin { app, name: read(unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }).ok()?, folder: 0 }, missed))
}
/// The items in the value: each is a zero, its length, and the list of ids that Windows' own functions take.
fn entries(b: &[u8]) -> Vec<&[u8]> {
    // Windows trusts the lengths inside the list, so they are followed to its end first.
    let whole = |l: &[u8]| { let mut at = 0; loop { match l.get(at..at + 2).map(|n| u16::from_le_bytes([n[0], n[1]]) as usize) { Some(0) => return at > 0, Some(n) if n > 1 => at += n, _ => return false } } };
    let (mut v, mut rest) = (vec![], b);
    while let [0, a, b, c, d, tail @ ..] = rest {
        let Some((one, next)) = tail.split_at_checked(u32::from_le_bytes([*a, *b, *c, *d]) as usize) else { break };
        if whole(one) { v.push(one); }
        rest = next;
    }
    v
}
/// Older versions searched for the file name, and lost it when the number in front of it happened to read as a letter.
fn hidden(one: &[u8], file: &str) -> bool {
    let name: Vec<u8> = file.encode_utf16().flat_map(u16::to_le_bytes).collect();
    !one.windows(name.len() + 2).any(|w| w[2..] == name && u16::from_le_bytes([w[0], w[1]]) < 32)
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
    #[test] fn pins_in_bytes() {
        let list = |file: &str, before: u32| { let w: Vec<u8> = before.to_le_bytes().into_iter().chain(file.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)).collect(); [&(w.len() as u16 + 2).to_le_bytes()[..], &w, &[0, 0]].concat() };
        let entry = |l: &[u8]| [&[0][..], &(l.len() as u32).to_le_bytes(), l].concat();
        // The numbers Windows wrote in front of these on a real PC.
        let (a, b, broken) = (list("Discord.lnk", 0x159641), list("Figma.lnk", 0x118A3C4), [9, 0, 1, 0]);
        assert_eq!(entries(&[entry(&a), entry(&broken), entry(&b), vec![255]].concat()), [&a[..], &b[..]]);
        assert_eq!(entries(&[entry(&a), vec![0, 255, 255, 0, 0, 1]].concat()), [&a[..]]);
        assert!(entries(&[]).is_empty() && !hidden(&a, "Discord.lnk") && hidden(&b, "Figma.lnk"));
    }
    /// Only reads. cargo test pinned -- --ignored --nocapture
    #[test] #[ignore] fn pinned_on_this_pc() { unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); } for (p, missed) in pinned() { println!("{} = {}{}", p.name, p.app, if missed { ", new" } else { "" }); } }
    #[test] fn pairing() {
        let p = |a: &str, t: &str| Placed { app: a.into(), title: t.into(), ..Default::default() };
        let w = |n: isize, a: &str, t: &str| (HWND(n as _), a.to_string(), t.to_string());
        let saved = [p("web", "one"), p("web", "two"), p("notes", "n")];
        let (pairs, left) = pair(&saved, &[w(1, "web", "two"), w(2, "web", "other"), w(3, "game", "g")]);
        assert_eq!(pairs.iter().map(|x| (x.0.0 as isize, x.1.title.as_str())).collect::<Vec<_>>(), [(1, "two"), (2, "one")]);
        assert_eq!(left, [&saved[2]]);
    }
}
