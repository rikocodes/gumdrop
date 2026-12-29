//! Frosted glass. Windows blurs what lies behind a window, but not for one drawn like ours, so each see-through window gets a second one right behind it that shows only the blur.
use std::collections::HashMap;
use windows::{core::*, UI::Composition::{Compositor, CompositionBackdropBrush, CompositionRoundedRectangleGeometry, ContainerVisual, Desktop::DesktopWindowTarget, SpriteVisual}, System::DispatcherQueueController,
    Win32::{Foundation::*, Graphics::Dwm::*, System::{LibraryLoader::GetModuleHandleW, WinRT::{Composition::ICompositorDesktopInterop, *}}, UI::{Shell::*, WindowsAndMessaging::*}}};
use windows_numerics::{Vector2, Vector3};

/// A rounded piece of glass in pixels from the corner of its window, and how solid it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pane { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub radius: f32, pub a: f32 }
struct Behind { window: HWND, _target: DesktopWindowTarget, root: ContainerVisual, parts: Vec<(SpriteVisual, CompositionRoundedRectangleGeometry)>, shown: Vec<Pane> }
struct Maker { compositor: Compositor, brush: CompositionBackdropBrush, _queue: DispatcherQueueController }
/// Nothing is made before the first see-through window.
#[derive(Default)]
pub struct Frost { maker: Option<Maker>, all: HashMap<isize, Behind> }

impl Frost {
    /// Puts the blur behind `h` where these panes are, or takes it away when there are none.
    pub fn set(&mut self, h: HWND, panes: &[Pane]) {
        if h.is_invalid() || (panes.is_empty() && self.all.is_empty()) { return }
        self.all.retain(|_, b| unsafe { IsWindow(Some(b.window)).as_bool() });
        if panes.is_empty() {
            if let Some(b) = self.all.remove(&(h.0 as isize)) { unsafe { let _ = RemoveWindowSubclass(h, Some(follow), 1); let _ = DestroyWindow(b.window); } }
        } else if let Err(e) = self.lay(h, panes) { eprintln!("frost: {e}"); }
    }
    fn lay(&mut self, h: HWND, panes: &[Pane]) -> Result<()> {
        if self.maker.is_none() { self.maker = Some(Maker::new()?); }
        let m = self.maker.as_ref().unwrap();
        if !self.all.contains_key(&(h.0 as isize)) { self.all.insert(h.0 as isize, m.behind(h)?); }
        let b = self.all.get_mut(&(h.0 as isize)).unwrap();
        // Drawing a window at a new size does not tell the one behind it. And in front, the blur would hide every icon.
        let place = |h| { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } r };
        if place(h) != place(b.window) || unsafe { GetWindow(h, GW_HWNDNEXT) }.ok() != Some(b.window) { unsafe { beside(h, b.window); } }
        if b.shown == panes { return Ok(()) }
        while b.parts.len() < panes.len() {
            let (v, g) = (m.compositor.CreateSpriteVisual()?, m.compositor.CreateRoundedRectangleGeometry()?);
            v.SetBrush(&m.brush)?;
            v.SetClip(&m.compositor.CreateGeometricClipWithGeometry(&g)?)?;
            b.root.Children()?.InsertAtTop(&v)?;
            b.parts.push((v, g));
        }
        for (i, (v, g)) in b.parts.iter().enumerate() {
            let Some(p) = panes.get(i) else { v.SetOpacity(0.)?; continue };
            let (size, r) = (Vector2 { X: p.w.max(0.), Y: p.h.max(0.) }, p.radius.min(p.w / 2.).min(p.h / 2.).max(0.));
            v.SetOffset(Vector3 { X: p.x, Y: p.y, Z: 0. })?;
            v.SetSize(size)?;
            g.SetSize(size)?;
            g.SetCornerRadius(Vector2 { X: r, Y: r })?;
            v.SetOpacity(p.a)?;
        }
        b.shown = panes.to_vec();
        Ok(())
    }
}
impl Maker {
    fn new() -> Result<Self> {
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: GetModuleHandleW(None)?.into(), lpszClassName: w!("BarFrost"), ..Default::default() });
            let queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
            let compositor = Compositor::new()?;
            Ok(Self { brush: compositor.CreateHostBackdropBrush()?, compositor, _queue: queue })
        }
    }
    fn behind(&self, h: HWND) -> Result<Behind> {
        unsafe {
            // A click goes through it, to what is really there.
            let window = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BarFrost"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            let made = (|| {
                DwmSetWindowAttribute(window, DWMWA_USE_HOSTBACKDROPBRUSH, &TRUE as *const _ as _, 4)?;
                let target = self.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(window, false)?;
                let root = self.compositor.CreateContainerVisual()?;
                target.SetRoot(&root)?;
                SetWindowLongPtrW(window, GWLP_USERDATA, h.0 as isize);
                SetWindowSubclass(h, Some(follow), 1, window.0 as usize).ok()?;
                Ok(Behind { window, _target: target, root, parts: vec![], shown: vec![] })
            })();
            if made.is_err() { let _ = DestroyWindow(window); } else { beside(h, window); }
            made
        }
    }
}
/// Same place, right behind, and gone when the other one is.
unsafe fn beside(h: HWND, frost: HWND) {
    let mut r = RECT::default();
    let _ = GetWindowRect(h, &mut r);
    let _ = SetWindowPos(frost, Some(h), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE | SWP_NOOWNERZORDER | if IsWindowVisible(h).as_bool() { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
}
unsafe extern "system" fn follow(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, frost: usize) -> LRESULT {
    let frost = HWND(frost as _);
    match m {
        WM_WINDOWPOSCHANGED => beside(h, frost),
        WM_NCDESTROY => { let _ = RemoveWindowSubclass(h, Some(follow), 1); let _ = DestroyWindow(frost); }
        _ => {}
    }
    DefSubclassProc(h, m, w, l)
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Whoever raises it, it goes back behind its window. Windows does so too when it makes it the active one.
    if m == WM_WINDOWPOSCHANGED { let (p, front) = (&*(l.0 as *const WINDOWPOS), HWND(GetWindowLongPtrW(h, GWLP_USERDATA) as _)); if !front.is_invalid() && !p.flags.contains(SWP_NOZORDER) && p.hwndInsertAfter != front { beside(front, h); } }
    DefWindowProcW(h, m, w, l)
}
