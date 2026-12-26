//! Tells screen readers what is in the bar. Every island is a toolbar and everything in it that can be clicked is a button.
use windows::{core::*, Win32::{Foundation::*, System::{Com::SAFEARRAY, Ole::{SafeArrayCreateVector, SafeArrayPutElement}, Variant::*}, UI::{Accessibility::*, WindowsAndMessaging::{GetWindowRect, GetWindowTextW}}}};

/// Something that can be clicked: what it is called and where it is on the desktop, in pixels.
#[derive(Clone)]
pub struct Part { pub name: String, pub at: RECT }

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root(HWND);
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider)]
struct Button(HWND, usize);

/// The answer to WM_GETOBJECT.
pub fn answer(h: HWND, w: WPARAM, l: LPARAM) -> LRESULT { let r: IRawElementProviderSimple = Root(h).into(); unsafe { UiaReturnRawElementProvider(h, w, l, &r) } }
/// The keyboard moved to a part.
pub fn moved(h: HWND, n: usize) { unsafe { if UiaClientsAreListening().as_bool() { let b: IRawElementProviderSimple = Button(h, n).into(); let _ = UiaRaiseAutomationEvent(&b, UIA_AutomationFocusChangedEventId); } } }

fn how() -> Result<ProviderOptions> { Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading) }
fn nothing<T>() -> Result<T> { Err(Error::empty()) }
fn button(h: HWND, n: usize) -> Result<IRawElementProviderFragment> { if n < crate::parts(h).len() { Ok(Button(h, n).into()) } else { nothing() } }
fn place(r: RECT) -> UiaRect { UiaRect { left: r.left as f64, top: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 } }

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { how() }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> { nothing() }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let mut b = [0; 40];
        let n = unsafe { GetWindowTextW(self.0, &mut b) } as usize;
        Ok(if p == UIA_ControlTypePropertyId { UIA_ToolBarControlTypeId.0.into() } else if p == UIA_NamePropertyId { VARIANT::from(BSTR::from_wide(&b[..n])) } else { Default::default() })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { unsafe { UiaHostProviderFromHwnd(self.0) } }
}
impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if d == NavigateDirection_FirstChild { button(self.0, 0) } else if d == NavigateDirection_LastChild { button(self.0, crate::parts(self.0).len().wrapping_sub(1)) } else { nothing() }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> { nothing() } // Windows makes one from the window
    fn BoundingRectangle(&self) -> Result<UiaRect> { let mut r = RECT::default(); unsafe { GetWindowRect(self.0, &mut r)?; } Ok(place(r)) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { nothing() }
    fn SetFocus(&self) -> Result<()> { Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(self.to_interface()) }
}
impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let on = |r: &RECT| x >= r.left as f64 && x < r.right as f64 && y >= r.top as f64 && y < r.bottom as f64;
        crate::parts(self.0).iter().rposition(|p| on(&p.at)).map_or_else(|| Ok(self.to_interface()), |n| button(self.0, n))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> { crate::focused(self.0).map_or_else(nothing, |n| button(self.0, n)) }
}
impl IRawElementProviderSimple_Impl for Button_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> { how() }
    fn GetPatternProvider(&self, p: UIA_PATTERN_ID) -> Result<IUnknown> { if p == UIA_InvokePatternId { Ok(self.to_interface::<IInvokeProvider>().into()) } else { nothing() } }
    fn GetPropertyValue(&self, p: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match p {
            _ if p == UIA_ControlTypePropertyId => UIA_ButtonControlTypeId.0.into(),
            _ if p == UIA_NamePropertyId => crate::parts(self.0).get(self.1).map_or_else(Default::default, |p| VARIANT::from(BSTR::from(&p.name))),
            _ if p == UIA_IsEnabledPropertyId || p == UIA_IsKeyboardFocusablePropertyId => true.into(),
            _ if p == UIA_HasKeyboardFocusPropertyId => (crate::focused(self.0) == Some(self.1)).into(),
            _ => Default::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> { nothing() }
}
impl IRawElementProviderFragment_Impl for Button_Impl {
    fn Navigate(&self, d: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if d == NavigateDirection_Parent { Ok(Root(self.0).into()) } else if d == NavigateDirection_NextSibling { button(self.0, self.1 + 1) } else if d == NavigateDirection_PreviousSibling { button(self.0, self.1.wrapping_sub(1)) } else { nothing() }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let a = SafeArrayCreateVector(VT_I4, 0, 2);
            if a.is_null() { return Err(E_OUTOFMEMORY.into()) }
            for (i, v) in [UiaAppendRuntimeId as i32, self.1 as i32].iter().enumerate() { SafeArrayPutElement(a, &(i as i32), v as *const _ as _)?; }
            Ok(a)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> { crate::parts(self.0).get(self.1).map_or_else(nothing, |p| Ok(place(p.at))) }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> { nothing() }
    fn SetFocus(&self) -> Result<()> { crate::use_part(self.0, self.1, false); Ok(()) }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> { Ok(Root(self.0).into()) }
}
impl IInvokeProvider_Impl for Button_Impl { fn Invoke(&self) -> Result<()> { crate::use_part(self.0, self.1, true); Ok(()) } }
