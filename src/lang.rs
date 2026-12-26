//! The keyboard languages of this PC: which there are, which is in use, and changing to another.
use windows::{core::*, Win32::{Foundation::*, Globalization::*, System::Registry::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

/// `short` is the language as the bar shows it, `land` the country its keys are from. Two layouts of one language differ only in the keys.
#[derive(Clone, PartialEq, Debug)]
pub struct Layout { pub id: isize, pub short: String, pub land: String, pub name: String, pub keys: String }

// shortcut: two input methods of one language, such as Pinyin and Wubi, count as one, and Win+Space still tells them apart. List text service profiles when someone uses both.
pub fn ids() -> Vec<isize> {
    unsafe {
        let mut v = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        let n = GetKeyboardLayoutList(Some(&mut v)).max(0) as usize;
        v[..n.min(v.len())].iter().map(|h| h.0 as isize).collect()
    }
}
/// The one the window in front types with, or None when that window does not tell.
pub fn now() -> Option<isize> { unsafe { Some(GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)).0 as isize).filter(|h| *h != 0) } }
pub fn describe(id: isize) -> Layout {
    let (language, keys) = (id as u32 & 0xFFFF, keys_of(id as u32));
    Layout { id, short: about(language, LOCALE_SISO639LANGNAME2).to_uppercase(), land: about(keys & 0xFFFF, LOCALE_SISO3166CTRYNAME), name: about(language, LOCALE_SLOCALIZEDDISPLAYNAME), keys: value(keys, w!("Layout Text")) }
}
/// What the bar shows: nothing with only one layout, and the country too when the language alone does not tell them apart.
pub fn label(all: &[Layout], now: isize) -> String {
    let Some(l) = all.iter().find(|l| l.id == now).filter(|_| all.len() > 1) else { return String::new() };
    if all.iter().filter(|o| o.short == l.short).count() > 1 { format!("{} {}", l.short, l.land) } else { l.short.clone() }
}
/// Changes the language of `front`, which gets the keyboard back.
pub fn switch(id: isize, front: HWND) {
    unsafe {
        let _ = SetForegroundWindow(front);
        let _ = PostMessageW(Some(front), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(id));
    }
}

fn about(language: u32, what: u32) -> String {
    let mut b = [0; 128];
    let n = unsafe { GetLocaleInfoW(language, what, Some(&mut b)) }.max(1) as usize;
    String::from_utf16_lossy(&b[..n - 1])
}
const LAYOUTS: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layouts";
fn value(keys: u32, name: PCWSTR) -> String {
    let (mut b, mut size) = ([0u16; 128], 256);
    unsafe { if RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!("{LAYOUTS}\\{keys:08X}")), name, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut size)).is_err() { return String::new() } }
    String::from_utf16_lossy(&b[..(size as usize / 2).saturating_sub(1)])
}
/// The name of a layout in the registry. Its handle holds that name's lower half, or a number to look it up by when it starts with F.
fn keys_of(id: u32) -> u32 {
    match id >> 28 {
        0xE => id,
        0xF => numbered(id >> 16 & 0xFFF).unwrap_or(id & 0xFFFF),
        _ => id >> 16,
    }
}
fn numbered(n: u32) -> Option<u32> {
    unsafe {
        let mut all = HKEY::default();
        RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(LAYOUTS), None, KEY_READ, &mut all).ok().ok()?;
        let found = (0..).map_while(|i| {
            let (mut b, mut len) = ([0u16; 16], 16);
            RegEnumKeyExW(all, i, Some(PWSTR(b.as_mut_ptr())), &mut len, None, None, None, None).is_ok().then(|| u32::from_str_radix(&String::from_utf16_lossy(&b[..len as usize]), 16).unwrap_or(0))
        }).find(|k| u32::from_str_radix(&value(*k, w!("Layout Id")), 16) == Ok(n));
        let _ = RegCloseKey(all);
        found
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn fake(id: isize, short: &str, land: &str, name: &str, keys: &str) -> Layout { Layout { id, short: short.into(), land: land.into(), name: name.into(), keys: keys.into() } }
    #[test] fn labels() {
        let v = [fake(1, "ENG", "US", "", ""), fake(2, "FRA", "FR", "", ""), fake(3, "FRA", "IT", "", "")];
        assert_eq!((label(&v, 1), label(&v, 3), label(&v, 9), label(&v[..1], 1)), ("ENG".into(), "FRA IT".into(), String::new(), String::new()));
    }
    /// These layouts come with every Windows.
    #[test] fn names() {
        let l = describe(0x0409_0409);
        assert_eq!((l.short.as_str(), l.land.as_str(), l.keys.as_str()), ("ENG", "US", "US"));
        assert_eq!((describe(0x0410_040C).short.as_str(), describe(0x0410_040C).land.as_str(), keys_of(0xF002_0409)), ("FRA", "IT", 0x0001_0409)); // Dvorak
    }
    /// Only reads. cargo test languages -- --ignored --nocapture
    #[test] #[ignore] fn languages_of_this_pc() { let v: Vec<_> = ids().into_iter().map(describe).collect(); println!("{v:#x?}\nin use: {:x?}, shown as {:?}", now(), label(&v, now().unwrap_or(0))); }
}
