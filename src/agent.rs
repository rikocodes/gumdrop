//! Coding agents call `gumdrop.exe agent <name> [json]` when they finish or need an answer. That call passes a note to the running bar and ends.
use crate::{notes::Note, store};
use std::io::Read;
use windows::{core::*, Data::Json::JsonObject, Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, Diagnostics::ToolHelp::*}, UI::WindowsAndMessaging::*}};

/// Codex passes its news as the last argument, Claude Code through standard input.
pub fn tell(args: &[String]) {
    let Some(name) = args.first() else { return };
    let mut json = args.get(1).cloned().unwrap_or_default();
    if json.is_empty() { let _ = std::io::stdin().take(1 << 20).read_to_string(&mut json); }
    let json = json.trim_start_matches('\u{FEFF}').to_string(); // some shells put one in front
    if name == "limits" { return crate::limits::keep(&json) }
    let Some((title, body)) = news(name, &json) else { return };
    let t: Vec<u16> = format!("{title}\n{body}").encode_utf16().collect();
    let d = COPYDATASTRUCT { dwData: terminal().0 as usize, cbData: t.len() as u32 * 2, lpData: t.as_ptr() as _ };
    unsafe { if let Ok(h) = FindWindowW(w!("BarControl"), None) { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as _), SMTO_ABORTIFHUNG, 1000, None); } }
}
fn news(name: &str, json: &str) -> Option<(String, String)> {
    let o = JsonObject::Parse(&json.into()).ok()?;
    let folder = store::text(&o, "cwd");
    let folder = folder.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or("").to_string();
    match (store::text(&o, "hook_event_name").as_str(), store::text(&o, "type").as_str()) {
        ("Stop", _) | (_, "agent-turn-complete") => Some((format!("{name} is done"), folder)),
        ("Notification", _) => Some((format!("{name} needs you"), [folder, store::text(&o, "message")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": "))),
        _ => None,
    }
}
/// The window this agent runs in: the nearest parent process that has one.
fn terminal() -> HWND {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let want = &mut *(l.0 as *mut (u32, HWND));
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == want.0 && IsWindowVisible(h).as_bool() && GetWindowTextLengthW(h) > 0 { want.1 = h; return FALSE }
        TRUE
    }
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return HWND::default() };
        let mut parents = std::collections::HashMap::new();
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut p);
        while more.is_ok() { parents.insert(p.th32ProcessID, p.th32ParentProcessID); more = Process32NextW(snap, &mut p); }
        let _ = CloseHandle(snap);
        let mut pid = std::process::id();
        for _ in 0..12 {
            let Some(up) = parents.get(&pid) else { break };
            pid = *up;
            let mut want = (pid, HWND::default());
            let _ = EnumWindows(Some(each), LPARAM(&mut want as *mut _ as _));
            if !want.1.is_invalid() && crate::shell::class(want.1) != "Progman" { return want.1 }
        }
        HWND::default()
    }
}
/// The other end, in the running bar.
pub unsafe fn heard(l: LPARAM) -> Option<Note> {
    let d = (l.0 as *const COPYDATASTRUCT).as_ref()?;
    if d.lpData.is_null() || d.cbData > 1 << 16 { return None }
    let bytes = std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize);
    let t = String::from_utf16_lossy(&bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>());
    let (title, body) = t.split_once('\n')?;
    Some(Note { title: title.into(), body: body.split_whitespace().collect::<Vec<_>>().join(" "), window: d.dwData as isize, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_both_agents() {
        let n = |j| news("X", j);
        assert_eq!(n(r#"{"hook_event_name":"Stop","cwd":"C:\\code\\my app\\"}"#), Some(("X is done".into(), "my app".into())));
        assert_eq!(n(r#"{"hook_event_name":"Notification","cwd":"/home/a","message":"Claude needs your permission"}"#), Some(("X needs you".into(), "a: Claude needs your permission".into())));
        assert_eq!(n(r#"{"type":"agent-turn-complete","cwd":"C:\\b"}"#), Some(("X is done".into(), "b".into())));
        assert_eq!((n(r#"{"type":"other"}"#), n("nonsense")), (None, None));
    }
}
