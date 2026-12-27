//! Virtual desktops. Windows tells which there are in the registry, but has no public way to move between them,
//! so that goes through its own shortcuts: Ctrl+Win+Left and Right, D for a new one, F4 to close one.
use crate::words::f;
use windows::{core::*, Win32::{Foundation::*, System::Registry::*, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::PostMessageW}}};

const PLACE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops");

/// What they are called, and which one you are on.
#[derive(Clone, PartialEq, Debug)]
pub struct Desks { pub names: Vec<String>, pub at: usize }
impl Default for Desks { fn default() -> Self { Self { names: vec!["Desktop 1".into()], at: 0 } } }

fn bytes(name: PCWSTR) -> Vec<u8> {
    let (mut b, mut n) = (vec![0u8; 16 * 64], 16 * 64);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PLACE, name, RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    b.truncate(if r.is_ok() { n as usize } else { 0 });
    b
}
fn name(id: &[u8]) -> Option<String> {
    let g = GUID { data1: u32::from_le_bytes(id[..4].try_into().ok()?), data2: u16::from_le_bytes(id[4..6].try_into().ok()?), data3: u16::from_le_bytes(id[6..8].try_into().ok()?), data4: id[8..16].try_into().ok()? };
    let (mut b, mut n) = ([0u16; 128], 256);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\Desktops\\{{{g:?}}}", PLACE.to_string().ok()?)), w!("Name"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?; }
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])).filter(|s| !s.is_empty())
}
/// `all` holds 16 bytes for each desktop.
fn sort(all: &[u8], now: &[u8], name: impl Fn(&[u8]) -> Option<String>) -> Desks {
    let ids: Vec<&[u8]> = all.chunks_exact(16).collect();
    if ids.is_empty() { return Desks::default() }
    Desks { at: ids.iter().position(|i| *i == now).unwrap_or(0), names: ids.iter().enumerate().map(|(n, i)| name(i).unwrap_or_else(|| f("Desktop {}", &[&(n + 1)]))).collect() }
}
pub fn read() -> Desks { sort(&bytes(w!("VirtualDesktopIDs")), &bytes(w!("CurrentVirtualDesktop")), name) }

/// Sends `msg` whenever they change. It sleeps in between.
pub fn watch(hub: HWND, msg: u32) {
    let hub = hub.0 as isize;
    std::thread::spawn(move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PLACE, None, KEY_NOTIFY, &mut k).is_err() { return }
        while RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, None, false).is_ok() { let _ = PostMessageW(Some(HWND(hub as _)), msg, WPARAM(0), LPARAM(0)); }
    });
}
pub fn go(d: &Desks, to: usize) { for _ in 0..to.min(d.names.len() - 1).abs_diff(d.at) { crate::press(&[VK_LCONTROL, VK_LWIN, if to > d.at { VK_RIGHT } else { VK_LEFT }]); } }
pub fn view() { crate::press(&[VK_LWIN, VK_TAB]); }
pub fn add() { crate::press(&[VK_LCONTROL, VK_LWIN, VK_D]); }
/// Its windows move to the desktop next to it.
pub fn close() { crate::press(&[VK_LCONTROL, VK_LWIN, VK_F4]); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sorts() {
        let (a, b) = ([1u8; 16], [2u8; 16]);
        let d = sort(&[a, b].concat(), &b, |i| (i[0] == 2).then(|| "Work".into()));
        assert_eq!(d, Desks { names: vec!["Desktop 1".into(), "Work".into()], at: 1 });
        assert_eq!(sort(&[], &[], |_| None), Desks::default());
        assert_eq!(sort(&a, &b, |_| None).at, 0);
    }
    #[test] #[ignore] fn here() { let d = read(); println!("{} desktops, on number {}", d.names.len(), d.at + 1); }
}
