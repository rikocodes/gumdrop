//! A look at the file that is chosen in Explorer or on the desktop, with the Space key. Its window lives on a thread of its own, because a slow file or Explorer must never hold up the bar.
//! Explorer keeps the keyboard, so its arrow keys go on to the next file and this window follows.
use crate::{keys, look, shell, words::{f, t}};
use std::{cell::RefCell, io::Read, os::windows::fs::MetadataExt, path::Path, sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::SeqCst}};
use windows::{core::*, Win32::{Foundation::*, Globalization::{MultiByteToWideChar, CP_ACP}, Graphics::{Dwm::*, Gdi::*}, System::{Com::*, LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64, Variant::VARIANT},
    UI::{Controls::{SetWindowTheme, ShowScrollBar, EM_GETLINECOUNT}, HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, Shell::{*, PropertiesSystem::*}, WindowsAndMessaging::*}}};

const TOGGLE: u32 = WM_APP + 1;
const CLOSE: u32 = WM_APP + 2;
const HEAD: i32 = 52;
const MOST_TEXT: u64 = 256 * 1024;
const IN_CLOUD: u32 = 0x400000 | 0x40000 | 0x1000; // reading such a file would download it
const TOP_BROWSER: GUID = GUID::from_u128(0x4C96BE40_915C_11CF_99D3_00AA004AE837);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static ON: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
static TYPED: AtomicU64 = AtomicU64::new(0);

pub fn turn(on: bool) {
    ON.store(on, SeqCst);
    if on && WINDOW.load(SeqCst) == 0 { std::thread::spawn(|| if let Err(e) = unsafe { live() } { eprintln!("preview: {e}"); }); }
    if !on { tell(CLOSE); }
}
fn tell(m: u32) { let w = WINDOW.load(SeqCst); if w != 0 { unsafe { let _ = PostMessageW(Some(HWND(w as _)), m, WPARAM(0), LPARAM(0)); } } }
/// Asked for every key that goes down without Windows, Alt, Ctrl or Shift. True when it is for the preview.
pub fn takes(vk: VIRTUAL_KEY) -> bool {
    if !ON.load(SeqCst) { return false }
    let now = unsafe { GetTickCount64() };
    if (0x30..=0x5A).contains(&vk.0) { TYPED.store(now, SeqCst); return false }
    if vk != VK_SPACE && !(vk == VK_ESCAPE && OPEN.load(SeqCst)) { return false }
    let front = unsafe { GetForegroundWindow() };
    if OPEN.load(SeqCst) && (ours(front) || explorer(front)) { tell(if vk == VK_SPACE { TOGGLE } else { CLOSE }); return true }
    // A space in the middle of a name that is typed to find a file.
    if vk == VK_ESCAPE || now - TYPED.load(SeqCst) < 1000 || !explorer(front) || !listed(front) { return false }
    tell(TOGGLE);
    true
}
fn ours(w: HWND) -> bool { w.0 as isize == WINDOW.load(SeqCst) }
fn explorer(w: HWND) -> bool { matches!(shell::class(w).as_str(), "CabinetWClass" | "Progman" | "WorkerW") }
/// The keyboard is in the list of files, and not in a name, an address or the search box.
fn listed(w: HWND) -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetWindowThreadProcessId(w, None), &mut g) }.is_ok() && matches!(shell::class(g.hwndFocus).as_str(), "DirectUIHWND" | "SysListView32")
}

/// The first of the chosen files in the window in front, or on the desktop.
unsafe fn chosen(front: HWND) -> Option<String> {
    let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
    let browser = |d: IDispatch| -> Option<IShellBrowser> { d.cast::<IServiceProvider>().ok()?.QueryService(&TOP_BROWSER).ok() };
    let b = if shell::class(front) != "CabinetWClass" {
        let mut w = 0;
        browser(all.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &VARIANT::default(), SWC_DESKTOP, &mut w, SWFO_NEEDDISPATCH).ok()?)?
    } else {
        // Each tab is a window of its own to Explorer. The one you see is the first of them.
        let tab = FindWindowExW(Some(front), None, w!("ShellTabWindowClass"), None).ok()?;
        (0..all.Count().ok()?).filter_map(|i| browser(all.Item(&VARIANT::from(i)).ok()?)).find(|b| b.GetWindow().is_ok_and(|w| w == tab))?
    };
    let one = b.QueryActiveShellView().ok()?.cast::<IFolderView2>().ok()?.GetSelection(false).ok()?.GetItemAt(0).ok()?;
    let p = one.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0 as _));
    s
}

enum View { Picture(HBITMAP, SIZE), Text(String), Handler(IPreviewHandler), Nothing }
struct Shown { path: String, name: String, note: String, view: View }
thread_local! { static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) }; static TOOLS: RefCell<Option<(HBRUSH, HFONT, HFONT, bool)>> = const { RefCell::new(None) }; }
impl Drop for Shown { fn drop(&mut self) { unsafe { match &self.view { View::Picture(b, _) => { let _ = DeleteObject((*b).into()); } View::Handler(h) => { let _ = h.Unload(); } _ => {} } } } }

/// Text as it is written in a file: with a mark at its start, as UTF-8, or in the old letters of this PC. None when it is something else.
fn read_text(b: &[u8], cut: bool) -> Option<String> {
    let wide = |f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    let s = if b.starts_with(&[0xFF, 0xFE]) { wide(u16::from_le_bytes) } else if b.starts_with(&[0xFE, 0xFF]) { wide(u16::from_be_bytes) } else if b.contains(&0) { return None } else {
        let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
        match std::str::from_utf8(b) {
            Ok(s) => s.into(),
            Err(e) if cut && e.valid_up_to() + 4 > b.len() => String::from_utf8_lossy(&b[..e.valid_up_to()]).into(), // cut in the middle of a letter
            Err(_) => { let mut w = vec![0u16; b.len()]; let n = unsafe { MultiByteToWideChar(CP_ACP, Default::default(), b, Some(&mut w)) }; String::from_utf16_lossy(&w[..n.max(0) as usize]) }
        }
    };
    Some(s.replace("\r\n", "\n").replace('\n', "\r\n"))
}
fn folder(p: &Path) -> (String, usize) {
    let mut v: Vec<(bool, String)> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| (!e.file_type().is_ok_and(|t| t.is_dir()), e.file_name().to_string_lossy().into_owned())).collect();
    v.sort_by_key(|e| (e.0, e.1.to_lowercase()));
    (v.iter().take(500).map(|e| format!("{}{}\r\n", e.1, if e.0 { "" } else { "\\" })).collect(), v.len())
}
/// The file came from the internet. Windows' own preview pane does not open such files either, since a preview runs the code of another program on them.
fn from_afar(p: &str) -> bool { std::fs::read_to_string(format!("{p}:Zone.Identifier")).is_ok_and(|t| t.lines().any(|l| matches!(l.trim(), "ZoneId=3" | "ZoneId=4"))) }
unsafe fn thumbnail(p: &str, size: SIZE, how: SIIGBF) -> Option<View> {
    let b = SHCreateItemFromParsingName::<_, _, IShellItemImageFactory>(&HSTRING::from(p), None).ok()?.GetImage(size, how).ok()?;
    let mut i = BITMAP::default();
    GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _));
    // Some programs leave out how solid their picture is, and then it would be drawn as light.
    if !i.bmBits.is_null() && i.bmBitsPixel == 32 {
        let dots = std::slice::from_raw_parts_mut(i.bmBits as *mut u8, i.bmWidthBytes as usize * i.bmHeight as usize);
        if dots.iter().skip(3).step_by(4).all(|a| *a == 0) { dots.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255); }
    }
    Some(View::Picture(b, SIZE { cx: i.bmWidth, cy: i.bmHeight }))
}
/// The program that Windows shows this kind of file with in Explorer's preview pane. It runs outside of the bar.
unsafe fn handler(p: &str) -> Option<IPreviewHandler> {
    let end = Path::new(p).extension()?.to_string_lossy().into_owned();
    let (mut id, mut n) = ([0u16; 64], 64);
    AssocQueryStringW(ASSOCF_INIT_DEFAULTTOSTAR, ASSOCSTR_SHELLEXTENSION, &HSTRING::from(format!(".{end}")), w!("{8895b1c6-b41f-4c1c-a562-0d564250836f}"), Some(PWSTR(id.as_mut_ptr())), &mut n).ok().ok()?;
    let h: IPreviewHandler = CoCreateInstance(&CLSIDFromString(PCWSTR(id.as_ptr())).ok()?, None, CLSCTX_LOCAL_SERVER).ok()?;
    let p = HSTRING::from(p);
    let by_stream = || h.cast::<IInitializeWithStream>()?.Initialize(&SHCreateStreamOnFileEx(&p, STGM_READ.0 | STGM_SHARE_DENY_NONE.0, 0, false, None)?, STGM_READ.0);
    let by_file = || h.cast::<IInitializeWithFile>()?.Initialize(&p, STGM_READ.0);
    let by_item = || h.cast::<IInitializeWithItem>()?.Initialize(&SHCreateItemFromParsingName::<_, _, IShellItem>(&p, None)?, STGM_READ.0);
    by_stream().or_else(|_| by_file()).or_else(|_| by_item()).ok()?;
    Some(h)
}
unsafe fn load(path: String, room: SIZE) -> Shown {
    let p = Path::new(&path);
    let name = p.file_name().map_or(path.clone(), |n| n.to_string_lossy().into_owned());
    let Ok(m) = std::fs::metadata(p) else { return Shown { path, name, note: String::new(), view: View::Nothing } };
    if m.is_dir() { let (list, n) = folder(p); return Shown { path, name, note: if n == 1 { t("1 item").into() } else { f("{} items", &[&n]) }, view: View::Text(list) } }
    let (mut note, away) = (shell::bytes(m.len() as i64), m.file_attributes() & IN_CLOUD != 0);
    if away { note = format!("{note}  \u{2022}  {}", t("Only in the cloud")); }
    let icon = || thumbnail(&path, SIZE { cx: 128, cy: 128 }, SIIGBF_ICONONLY).unwrap_or(View::Nothing);
    let view = if away { icon() } else {
        // A document is better in its own program, where it scrolls, and some of them are text inside.
        let paper = matches!(p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "rtf" | "odt" | "msg" | "eml"));
        let mut b = vec![];
        let text = std::fs::File::open(p).and_then(|f| f.take(MOST_TEXT).read_to_end(&mut b)).ok().and_then(|_| read_text(&b, m.len() > MOST_TEXT));
        if let Some(s) = text.filter(|_| !paper) { View::Text(s) } else {
            let far = from_afar(&path);
            let shot = || thumbnail(&path, room, SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT);
            let page = || (!far).then(|| handler(&path)).flatten().map(View::Handler);
            if paper { page().or_else(shot) } else { shot().or_else(page) }.unwrap_or_else(|| { if far { note = format!("{note}  \u{2022}  {}", t("From the internet, so it is not opened here")); } icon() })
        }
    };
    Shown { path, name, note, view }
}

/// Everything about a file in the middle of the screen that Explorer is on.
unsafe fn show(w: HWND, path: String, front: HWND) {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(if explorer(front) && shell::class(front) == "CabinetWClass" { front } else { w }, MONITOR_DEFAULTTONEAREST), &mut m);
    let r = m.rcWork;
    // On that screen first, so its scale is the one that counts.
    if !OPEN.load(SeqCst) { let _ = SetWindowPos(w, None, (r.left + r.right) / 2, (r.top + r.bottom) / 2, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE); }
    let k = GetDpiForWindow(w) as i32;
    let (at, head) = (|v: i32| v * k / 96, HEAD * k / 96);
    let room = SIZE { cx: (r.right - r.left) * 7 / 10, cy: (r.bottom - r.top) * 7 / 10 - head };
    SHOWN.set(None); // lets go of the old file first
    let new = load(path, room);
    let size = match &new.view { View::Picture(_, s) => SIZE { cx: s.cx.max(at(320)), cy: s.cy.max(at(180)) }, View::Nothing => SIZE { cx: at(320), cy: at(60) }, View::Text(_) => SIZE { cx: at(680).min(room.cx), cy: at(520).min(room.cy) }, View::Handler(_) => SIZE { cx: at(820).min(room.cx), cy: room.cy } };
    let (wide, tall) = (size.cx + at(20), size.cy + head + at(10));
    let edit = GetWindow(w, GW_CHILD).unwrap_or_default();
    let _ = SetWindowTextW(w, &HSTRING::from(new.name.as_str()));
    let _ = SetWindowPos(w, Some(HWND_TOPMOST), (r.left + r.right - wide) / 2, (r.top + r.bottom - tall) / 2, wide, tall, SWP_NOACTIVATE);
    let inside = RECT { left: at(10), top: head, right: at(10) + size.cx, bottom: head + size.cy };
    if let View::Text(s) = &new.view { let _ = SetWindowTextW(edit, &HSTRING::from(s.as_str())); let _ = MoveWindow(edit, inside.left + at(6), inside.top, size.cx - at(6), size.cy, true); let _ = ShowScrollBar(edit, SB_VERT, SendMessageW(edit, EM_GETLINECOUNT, None, None).0 as i32 * at(18) > size.cy); }
    let _ = ShowWindow(edit, if matches!(new.view, View::Text(_)) { SW_SHOWNA } else { SW_HIDE });
    let _ = InvalidateRect(Some(w), None, true);
    let _ = ShowWindow(w, SW_SHOWNA);
    if let View::Handler(h) = &new.view { if h.SetWindow(w, &inside).and_then(|_| h.DoPreview()).is_err() { eprintln!("preview: that file cannot be shown"); } let _ = h.SetRect(&inside); }
    SHOWN.set(Some(new));
    let _ = InvalidateRect(Some(w), None, false); // a preview program can let it paint before its name is known
    OPEN.store(true, SeqCst);
    SetTimer(Some(w), 1, 150, None);
}
unsafe fn close(w: HWND) { OPEN.store(false, SeqCst); let _ = KillTimer(Some(w), 1); let _ = ShowWindow(w, SW_HIDE); SHOWN.set(None); }
unsafe fn live() -> Result<()> {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(run), hInstance: inst, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: w!("BarPreview"), style: CS_DROPSHADOW, ..Default::default() });
    let w = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("BarPreview"), None, WS_POPUP | WS_CLIPCHILDREN, 0, 0, 0, 0, None, None, Some(inst), None)?;
    let _ = DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4);
    CreateWindowExW(Default::default(), w!("EDIT"), None, WS_CHILD | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32), 0, 0, 0, 0, Some(w), None, Some(inst), None)?;
    WINDOW.store(w.0 as isize, SeqCst);
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    Ok(())
}
fn colours(dark: bool) -> (COLORREF, COLORREF, COLORREF) { if dark { (COLORREF(0x201E1C), COLORREF(0xF2F2F2), COLORREF(0xA8A8A8)) } else { (COLORREF(0xF9F8F7), COLORREF(0x1A1A1A), COLORREF(0x666666)) } }
/// The brush and the letters, made again when the scale or the colours of Windows changed.
unsafe fn tools(w: HWND) {
    drop_tools();
    let (k, dark) = (GetDpiForWindow(w) as i32, look::dark());
    let font = |size: i32, heavy| CreateFontW(-size * k / 96, 0, 0, 0, heavy, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Text"));
    let (big, small) = (font(15, 600), font(13, 400));
    TOOLS.set(Some((CreateSolidBrush(colours(dark).0), big, small, dark)));
    if let Ok(e) = GetWindow(w, GW_CHILD) { SendMessageW(e, WM_SETFONT, Some(WPARAM(small.0 as usize)), Some(LPARAM(1))); let _ = SetWindowTheme(e, if dark { w!("DarkMode_Explorer") } else { w!("Explorer") }, None); }
}
fn drop_tools() { if let Some((b, x, y, _)) = TOOLS.take() { unsafe { for o in [b.into(), x.into(), y.into()] { let _ = DeleteObject(o); } } } }
unsafe fn paint(w: HWND) {
    let mut p = PAINTSTRUCT::default();
    let dc = BeginPaint(w, &mut p);
    let (mut r, k) = (RECT::default(), GetDpiForWindow(w) as i32);
    let _ = GetClientRect(w, &mut r);
    let at = |v: i32| v * k / 96;
    if let Some((back, big, small, dark)) = TOOLS.with_borrow(|t| *t) {
        FillRect(dc, &r, back);
        // A line around it, or it would melt into a window of the same colour.
        let line = CreateSolidBrush(COLORREF(if dark { 0x4A4644 } else { 0xC4C0BE }));
        FrameRect(dc, &r, line);
        let _ = DeleteObject(line.into());
        SHOWN.with_borrow(|s| { let Some(s) = s else { return };
            SetBkMode(dc, TRANSPARENT);
            for (text, font, c, y) in [(&s.name, big, colours(dark).1, 8), (&s.note, small, colours(dark).2, 28)] {
                SelectObject(dc, font.into());
                SetTextColor(dc, c);
                let mut line = RECT { left: at(16), top: at(y), right: r.right - at(16), bottom: at(y + 20) };
                DrawTextW(dc, &mut text.encode_utf16().collect::<Vec<_>>(), &mut line, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | DT_VCENTER);
            }
            if let View::Picture(b, size) = &s.view {
                let from = CreateCompatibleDC(Some(dc));
                let old = SelectObject(from, (*b).into());
                let (x, y) = ((r.right - size.cx) / 2, at(HEAD) + (r.bottom - at(HEAD) - at(10) - size.cy) / 2);
                let _ = AlphaBlend(dc, x, y, size.cx, size.cy, from, 0, 0, size.cx, size.cy, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() });
                SelectObject(from, old);
                let _ = DeleteDC(from);
            }
        });
    }
    let _ = EndPaint(w, &p);
}
extern "system" fn run(w: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            TOGGLE if OPEN.load(SeqCst) => close(w),
            TOGGLE => { let front = GetForegroundWindow(); match chosen(front) { Some(p) => { tools(w); show(w, p, front) } None => keys::pass(VK_SPACE) } } // Explorer picks the file under its frame then
            CLOSE => close(w),
            WM_TIMER => {
                let front = GetForegroundWindow();
                if !ours(front) && !explorer(front) { close(w) } else if !ours(front) {
                    // A name that is being changed, or nothing chosen for a moment, leaves the last file there.
                    if let Some(p) = chosen(front).filter(|p| SHOWN.with_borrow(|s| s.as_ref().is_some_and(|s| s.path != *p))) { show(w, p, front) }
                }
            }
            WM_PAINT => { paint(w); return LRESULT(0) }
            WM_ERASEBKGND => return LRESULT(1),
            WM_DPICHANGED => tools(w),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_CTLCOLORSTATIC => if let Some((back, _, _, dark)) = TOOLS.with_borrow(|t| *t) {
                SetBkColor(HDC(a.0 as _), colours(dark).0);
                SetTextColor(HDC(a.0 as _), colours(dark).1);
                return LRESULT(back.0 as isize)
            }
            _ => {}
        }
        DefWindowProcW(w, m, a, l)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn texts() {
        assert_eq!(read_text(b"\xEF\xBB\xBFa\nb\r\nc", false).as_deref(), Some("a\r\nb\r\nc"));
        assert_eq!(read_text(&[0xFF, 0xFE, b'h', 0, b'i', 0], false).as_deref(), Some("hi"));
        assert_eq!((read_text(b"MZ\0\0", false), read_text(b"ab\xC3", true).as_deref()), (None, Some("ab")));
        assert!(read_text(b"caf\xE9 au lait", false).is_some_and(|s| s.starts_with("caf") && s.ends_with(" au lait")));
    }
    /// The file in GUMDROP_PEEP with the program that Windows has for it, in a window that stays hidden.
    #[test] #[ignore] fn hands_a_file_over() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let w = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC"), None, WS_POPUP, 0, 0, 400, 300, None, None, None, None).unwrap();
            let h = handler(&std::env::var("GUMDROP_PEEP").unwrap()).expect("no program for it");
            h.SetWindow(w, &RECT { left: 0, top: 0, right: 400, bottom: 300 }).and_then(|_| h.DoPreview()).unwrap();
            h.Unload().unwrap();
            let _ = DestroyWindow(w);
        }
    }
}
