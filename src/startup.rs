//! Starting with Windows: the same entry that Task Manager and Windows' own Startup apps page show and can switch off.
use windows::{core::*, Win32::{Foundation::ERROR_SUCCESS, System::Registry::*}};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Windows keeps here what was switched off in Task Manager. An odd first byte means off.
const ALLOWED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

/// Tests have an entry of their own, so they never change what really starts.
fn name() -> PCWSTR { if std::env::var_os("GUMDROP_HOME").is_none() { w!("Gumdrop") } else { w!("Gumdrop test") } }
fn command() -> Option<String> { Some(format!("\"{}\"", std::env::current_exe().ok()?.display())) }

fn entry() -> Option<String> {
    let (mut b, mut n) = ([0u16; 2048], 4096);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, name(), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?; }
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
fn write(command: &str) -> bool {
    let c = HSTRING::from(command);
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, name(), REG_SZ.0, Some(c.as_ptr() as _), (c.len() as u32 + 1) * 2) };
    if r != ERROR_SUCCESS { eprintln!("startup: {r:?}"); }
    r == ERROR_SUCCESS
}
fn off(state: &[u8]) -> bool { state.first().is_some_and(|b| b & 1 == 1) }
/// Whether Windows will start it at the next sign-in.
pub fn on() -> bool {
    let (mut b, mut n) = ([0u8; 64], 64);
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, ALLOWED, name(), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) };
    entry().is_some() && !(r.is_ok() && off(&b[..n as usize]))
}
/// Someone who switches it on here means it, also after switching it off in Task Manager.
pub fn set(on: bool) {
    if !on { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, name()); } return }
    if command().is_some_and(|c| write(&c)) { unsafe { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, ALLOWED, name()); } }
}
/// For somebody new. An entry that is there already, or was switched off in Task Manager, stays as it is.
pub fn first() { if entry().is_none() { if let Some(c) = command() { write(&c); } } }
/// An update is often unpacked to a new folder, so the copy that was opened last is the one that starts.
pub fn follow() {
    if let (Some(e), Some(c)) = (entry(), command()) { if !starts(&e, &c) { write(&c); } }
}
/// Whether the entry opens this program, with or without quotes, and whatever comes after it.
fn starts(entry: &str, command: &str) -> bool {
    let (e, c) = (entry.trim().to_lowercase(), command.to_lowercase());
    e.starts_with(&c) || e.strip_prefix(c.trim_matches('"')).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn knows_its_own_entry() {
        let c = r#""C:\My apps\gumdrop.exe""#;
        for e in [c, r#""c:\my apps\Gumdrop.exe" --top"#, r"C:\My apps\gumdrop.exe", r"C:\My apps\gumdrop.exe --top"] { assert!(starts(e, c), "{e}"); }
        for e in ["", r#""C:\Old\gumdrop.exe""#, r"C:\My apps\gumdrop.exe.old"] { assert!(!starts(e, c), "{e}"); }
    }
    #[test] fn reads_what_task_manager_wrote() { assert!(off(&[3, 0, 0]) && off(&[7]) && !off(&[2, 0, 0]) && !off(&[6]) && !off(&[])); }
}
