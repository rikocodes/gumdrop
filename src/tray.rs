//! The icons apps leave in the tray. Apps look for a window called Shell_TrayWnd and send it their icon,
//! so ours stands in front, takes a copy, and passes every message on to the real one.
use crate::{image::Image, shell};
use std::{collections::HashMap, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, Arc, Mutex, OnceLock}};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW}, UI::{Shell::*, WindowsAndMessaging::*}}};

#[derive(Clone)]
pub struct Icon { pub owner: isize, pub id: u32, pub tip: String, callback: u32, version: u32, hidden: bool, added: bool, pub image: Option<Arc<Image>> }
pub type Shared = Arc<Mutex<Vec<Icon>>>;

/// What an app shows on its icon: a small picture, and how far something is.
#[derive(Clone, Default)]
pub struct Sign { pub badge: Option<Arc<Image>>, pub state: u32, pub part: f32 }
pub const STILL: u32 = 0; pub const UNKNOWN: u32 = 1; pub const FAILED: u32 = 4; pub const PAUSED: u32 = 8; // Windows' own numbers
static SIGNS: Mutex<Option<HashMap<isize, Sign>>> = Mutex::new(None);
/// Only of windows that are still there.
pub fn signs() -> HashMap<isize, Sign> {
    let mut s = SIGNS.lock().unwrap();
    let all = s.get_or_insert_default();
    all.retain(|w, _| unsafe { IsWindow(Some(HWND(*w as _))).as_bool() });
    all.clone()
}
/// One message from ITaskbarList. The numbers are not documented; Cairo's taskbar reads the same ones.
pub fn sign(m: u32, w: usize, l: isize) -> bool {
    const PART: u32 = WM_USER + 64; const STATE: u32 = WM_USER + 65; const BADGE: u32 = WM_USER + 79;
    if !matches!(m, PART | STATE | BADGE) { return false }
    let badge = if m == BADGE && l != 0 { picture(HICON(l as _)).map(Arc::new) } else { None }; // before the lock, because it can take a moment
    let mut all = SIGNS.lock().unwrap();
    let s = all.get_or_insert_default().entry(w as isize).or_default();
    match m {
        // An app that only tells how far it is means that it is at work.
        PART => { s.part = l as f32 / 65534.; if matches!(s.state, STILL | UNKNOWN) { s.state = 2; } }
        STATE => { s.state = l as u32; if s.state == STILL { s.part = 0.; } }
        _ => s.badge = badge,
    }
    true
}

static OURS: AtomicIsize = AtomicIsize::new(0);
static REAL: AtomicIsize = AtomicIsize::new(0);
/// Set just before we ask apps to add their icons again, so the bar can ignore its own request.
pub static ASKED: AtomicBool = AtomicBool::new(false);
static STATE: OnceLock<(Shared, isize, u32)> = OnceLock::new();

/// Its own thread: every app that touches its icon waits for this window to answer.
pub fn start(hub: HWND, msg: u32) -> Shared {
    let shared: Shared = Default::default();
    let _ = STATE.set((shared.clone(), hub.0 as isize, msg));
    std::thread::spawn(|| unsafe {
        let Ok(inst) = GetModuleHandleW(None) else { return };
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() });
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None) else { return };
        OURS.store(h.0 as isize, SeqCst);
        stay_first();
        // Where apps send the badges and progress of their icons.
        let _ = SetPropW(h, w!("TaskbandHWND"), Some(HANDLE(h.0)));
        ASKED.store(true, SeqCst);
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        // Apps give their icons badges only after they hear this. Explorer says it when a window is new, so older ones hear it from us.
        let ready = RegisterWindowMessageW(w!("TaskbarButtonCreated"));
        for w in shell::windows() { let _ = SendNotifyMessageW(w.hwnd, ready, WPARAM(0), LPARAM(0)); }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    });
    shared
}
/// Explorer sometimes puts its own window back in front of ours.
pub fn stay_first() {
    unsafe {
        let h = HWND(OURS.load(SeqCst) as _);
        if !h.is_invalid() && FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|f| f != h) { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if (WM_USER + 50..WM_USER + 100).contains(&m) {
        if sign(m, w.0, l.0) { if let Some((_, hub, msg)) = STATE.get() { let _ = PostMessageW(Some(HWND(*hub as _)), *msg, WPARAM(1), LPARAM(0)); } }
        // Explorer hears it too, so its own taskbar is right when it comes back.
        if let Some(b) = shell::taskbars().first().map(|t| GetPropW(*t, w!("TaskbandHWND"))).filter(|b| !b.is_invalid()) { return SendMessageW(HWND(b.0), m, Some(w), Some(l)) }
        return LRESULT(0)
    }
    if m != WM_COPYDATA { return DefWindowProcW(h, m, w, l) }
    let c = &*(l.0 as *const COPYDATASTRUCT);
    let icon = if c.dwData == 1 && !c.lpData.is_null() { std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize) } else { &[] };
    let mut answer = None;
    if let (Some((icons, hub, msg)), false) = (STATE.get(), icon.is_empty()) {
        let mut all = icons.lock().unwrap();
        if record(&mut all, icon) { let _ = PostMessageW(Some(HWND(*hub as _)), *msg, WPARAM(0), LPARAM(0)); }
        answer = ours(&all, icon);
    }
    let mut real = HWND(REAL.load(SeqCst) as _);
    if !IsWindow(Some(real)).as_bool() { real = shell::taskbars().first().copied().unwrap_or_default(); REAL.store(real.0 as isize, SeqCst); }
    if real.is_invalid() { return LRESULT(0) }
    if c.dwData == 0 && c.cbData == 64 { return reserve(real, w, c) }
    let r = SendMessageW(real, m, Some(w), Some(l));
    if answer == Some(true) && r.0 == 0 {
        // The real one had this icon already, from before we asked for it again, so for that one it is a change.
        let mut change = icon.to_vec();
        change[4..8].copy_from_slice(&NIM_MODIFY.0.to_le_bytes());
        SendMessageW(real, m, Some(w), Some(LPARAM(&COPYDATASTRUCT { lpData: change.as_ptr() as _, ..*c } as *const _ as _)));
    }
    answer.map_or(r, |a| LRESULT(a as isize))
}
/// What a tray that starts empty says, when that differs from what the real one may say. An app that hears its icon is there already
/// does not go on to tell how it wants its clicks, and one that changes an icon we never got has to add it first.
fn ours(all: &[Icon], d: &[u8]) -> Option<bool> {
    let u = |o: usize| d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let i = all.iter().find(|i| (i.owner, i.id) == (u(12) as i32 as isize, u(16)))?;
    match NOTIFY_ICON_MESSAGE(u(4)) { NIM_ADD => Some(true), NIM_MODIFY if !i.added => Some(false), _ => None }
}
/// A request to reserve a screen edge, from us or any other bar. Its details sit in memory that only the window it was
/// sent to can open, so Explorer needs its own copy, and the answer has to be copied back.
unsafe fn reserve(real: HWND, w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    const DETAILS: usize = 40; // the size of what is shared; its handle is at byte 48 of the message and the process at 56
    let mut msg = std::ptr::read_unaligned(c.lpData as *const [u8; 64]);
    let forward = |msg: &[u8; 64]| { let d = COPYDATASTRUCT { dwData: 0, cbData: 64, lpData: msg.as_ptr() as _ }; SendMessageW(real, WM_COPYDATA, Some(w), Some(LPARAM(&d as *const _ as _))) };
    let shared = HANDLE(i64::from_le_bytes(msg[48..56].try_into().unwrap()) as _);
    if shared.is_invalid() { return forward(&msg) }
    let ours = SHLockShared(shared, u32::from_le_bytes(msg[56..60].try_into().unwrap())) as *mut u8;
    if ours.is_null() { return forward(&msg) }
    let mut pid = 0;
    GetWindowThreadProcessId(real, Some(&mut pid));
    let copy = SHAllocShared(Some(ours as _), DETAILS as u32, pid);
    msg[48..56].copy_from_slice(&(copy.0 as i64).to_le_bytes());
    msg[56..60].copy_from_slice(&pid.to_le_bytes());
    let r = forward(&msg);
    let answer = SHLockShared(copy, pid) as *const u8;
    if !answer.is_null() { std::ptr::copy_nonoverlapping(answer, ours, DETAILS); let _ = SHUnlockShared(answer as _); }
    let _ = SHUnlockShared(ours as _);
    let _ = SHFreeShared(copy, pid);
    r
}

/// Reads one message: a marker, the action, then NOTIFYICONDATAW with 32-bit handles. True when something visible changed.
pub fn record(all: &mut Vec<Icon>, d: &[u8]) -> bool {
    let u = |o: usize| d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    if u(0) != 0x34753423 { return false }
    let (action, owner, id, flags) = (NOTIFY_ICON_MESSAGE(u(4)), u(12) as i32 as isize, u(16), NOTIFY_ICON_DATA_FLAGS(u(20)));
    let at = all.iter().position(|i| (i.owner, i.id) == (owner, id));
    match (action, at) {
        (NIM_DELETE, Some(i)) => { all.remove(i); true }
        (NIM_SETVERSION, Some(i)) => { all[i].version = u(808); false }
        (NIM_ADD | NIM_MODIFY, _) => {
            // Windows' own sound, network and battery icons. The quick controls replace them.
            if flags.contains(NIF_GUID) && (0x7820AE73..=0x7820AE75).contains(&u(944)) { return false }
            let i = at.unwrap_or_else(|| { all.push(Icon { owner, id, tip: String::new(), callback: 0, version: 0, hidden: false, added: false, image: None }); all.len() - 1 });
            let i = &mut all[i];
            i.added |= action == NIM_ADD;
            if flags.contains(NIF_MESSAGE) { i.callback = u(24); }
            if flags.contains(NIF_STATE) && u(292) & NIS_HIDDEN.0 != 0 { i.hidden = u(288) & NIS_HIDDEN.0 != 0; }
            if flags.contains(NIF_ICON) { i.image = picture(HICON(u(28) as i32 as isize as _)).map(Arc::new); }
            if flags.contains(NIF_TIP) { i.tip = String::from_utf16_lossy(&d.get(32..288).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()); }
            true
        }
        _ => false,
    }
}
fn picture(icon: HICON) -> Option<Image> {
    const S: i32 = 32;
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: S, biHeight: -S, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let b = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(dc, b.into());
        let drawn = DrawIconEx(dc, 0, 0, icon, S, S, 0, None, DI_NORMAL).is_ok();
        let _ = GdiFlush();
        let mut bgra = std::slice::from_raw_parts(bits as *const u8, (S * S * 4) as usize).to_vec();
        SelectObject(dc, old);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(dc);
        // Old icons have no transparency of their own, so everything drawn counts as solid.
        if bgra.chunks_exact(4).all(|p| p[3] == 0) { bgra.chunks_exact_mut(4).for_each(|p| if p[..3] != [0; 3] { p[3] = 255 }); }
        drawn.then_some(Image { w: S as u32, h: S as u32, bgra })
    }
}

impl Icon {
    /// The program it belongs to, which stays the same when that starts again.
    pub fn program(&self) -> String { shell::program(HWND(self.owner as _)).rsplit('\\').next().unwrap_or("").to_lowercase() }
    pub fn shown(&self) -> bool { !self.hidden && self.image.is_some() && unsafe { IsWindow(Some(HWND(self.owner as _))).as_bool() } }
    /// Passes a click on, in the form this icon asked for.
    pub fn click(&self, events: &[u32]) {
        if self.callback == 0 { return }
        let h = HWND(self.owner as _);
        unsafe {
            let (mut pid, mut p) = (0, POINT::default());
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid); // so its menu can take the keyboard
            let _ = GetCursorPos(&mut p);
            for e in events {
                let (w, l) = if self.version >= 4 { ((p.x & 0xFFFF) as usize | (p.y as u16 as usize) << 16, *e as isize | (self.id as isize & 0xFFFF) << 16) } else { (self.id as usize, *e as isize) };
                let _ = SendNotifyMessageW(h, self.callback, WPARAM(w), LPARAM(l));
            }
        }
    }
    pub fn left(&self) { if self.version >= 3 { self.click(&[WM_LBUTTONDOWN, WM_LBUTTONUP, NIN_SELECT]) } else { self.click(&[WM_LBUTTONDOWN, WM_LBUTTONUP]) } }
    pub fn double(&self) { self.click(&[WM_LBUTTONDBLCLK, WM_LBUTTONUP]) }
    pub fn right(&self) { if self.version >= 3 { self.click(&[WM_RBUTTONDOWN, WM_RBUTTONUP, WM_CONTEXTMENU]) } else { self.click(&[WM_RBUTTONDOWN, WM_RBUTTONUP]) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn message(action: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut d = vec![0u8; 964];
        for (o, v) in [(0, 0x34753423), (4, action), (12, 77), (16, 5), (20, flags), (24, 1025)] { d[o..o + 4].copy_from_slice(&u32::to_le_bytes(v)); }
        for (i, c) in tip.encode_utf16().enumerate() { d[32 + i * 2..34 + i * 2].copy_from_slice(&c.to_le_bytes()); }
        d
    }
    #[test] fn add_change_remove() {
        let mut v = vec![];
        assert!(record(&mut v, &message(NIM_ADD.0, (NIF_MESSAGE | NIF_TIP).0, "Hello")));
        assert_eq!((v[0].owner, v[0].id, v[0].callback, v[0].tip.as_str()), (77, 5, 1025, "Hello"));
        assert!(record(&mut v, &message(NIM_MODIFY.0, NIF_TIP.0, "Bye")));
        assert_eq!((v.len(), v[0].tip.as_str(), v[0].callback), (1, "Bye", 1025));
        assert!(record(&mut v, &message(NIM_DELETE.0, 0, "")) && v.is_empty());
    }
    #[test] fn answers() {
        let (mut v, say) = (vec![], |v: &mut Vec<Icon>, a: NOTIFY_ICON_MESSAGE| { let d = message(a.0, NIF_TIP.0, "Hello"); record(v, &d); ours(v, &d) });
        assert_eq!([NIM_SETVERSION, NIM_MODIFY, NIM_ADD, NIM_MODIFY, NIM_ADD, NIM_DELETE].map(|a| say(&mut v, a)), [None, Some(false), Some(true), None, Some(true), None]);
    }
    #[test] fn progress() {
        let me = 0; // no window, so nothing real is touched
        sign(WM_USER + 64, me, 32767);
        let now = || SIGNS.lock().unwrap().as_ref().unwrap().get(&0).map(|s| (s.state, (s.part * 10.).round())).unwrap();
        assert_eq!(now(), (2, 5.));
        sign(WM_USER + 65, me, PAUSED as isize); sign(WM_USER + 64, me, 65534);
        assert_eq!(now(), (PAUSED, 10.));
        sign(WM_USER + 65, me, 0);
        assert!(now() == (STILL, 0.) && !sign(WM_USER + 50, me, 1));
    }
    #[test] fn nonsense_is_ignored() { let mut v = vec![]; assert!(!record(&mut v, &[1, 2, 3]) && !record(&mut v, &[0; 964]) && v.is_empty()); }
}
