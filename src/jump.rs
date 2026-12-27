//! An app's own list for its right-click menu: recent files, its groups such as "Most visited", and its tasks.
//! Windows has no public way to read the list of another app. These are the objects its own taskbar uses, the same way Open-Shell reads them.
use crate::words::t;
use std::ffi::c_void;
use windows::{core::*, Win32::{Foundation::*, Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_IsDestListSeparator, PKEY_Title}, System::Com::*,
    UI::{Shell::{Common::{IObjectArray, IObjectCollection}, PropertiesSystem::IPropertyStore, *}, WindowsAndMessaging::*}}};

const WORDS: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 20 }; // System.AppUserModel.ActivationContext
const MOST: u32 = 10; // in one group
/// `title` is empty for the app's tasks.
pub struct Group { pub title: String, pub items: Vec<Item> }
pub struct Item { pub name: String, what: IUnknown }

#[repr(C)]
struct Category { kind: i32, name: *mut u16, count: i32, room: [i32; 10] } // `name` is a number for the groups Windows fills itself
#[interface("507101cd-f6ad-46c8-8e20-eeb9e6bac47f")]
unsafe trait ICustomList: IUnknown {
    fn a(&self) -> HRESULT;
    fn set_app(&self, id: PCWSTR) -> HRESULT;
    fn b(&self) -> HRESULT;
    fn count(&self, n: *mut u32) -> HRESULT;
    fn category(&self, i: u32, flags: i32, c: *mut Category) -> HRESULT;
    fn c(&self) -> HRESULT;
    fn items(&self, i: u32, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
}
#[interface("e9c5ef8d-fd41-4f72-ba87-eb03bad5817c")]
unsafe trait IAutomaticList: IUnknown {
    fn open(&self, id: PCWSTR, link: PCWSTR, x: PCWSTR) -> HRESULT;
    fn has(&self, b: *mut BOOL) -> HRESULT;
    fn list(&self, kind: i32, most: u32, flags: u32, iid: *const GUID, out: *mut *mut c_void) -> HRESULT;
}
#[interface("de25675a-72de-44b4-9373-05170450c140")]
unsafe trait IAppResolver: IUnknown {
    fn of_shortcut(&self, item: *mut c_void, id: *mut PWSTR) -> HRESULT;
    fn of_link(&self, link: *mut c_void, id: *mut PWSTR) -> HRESULT;
    fn of_window(&self, h: HWND, id: *mut PWSTR, a: *mut BOOL, b: *mut BOOL, c: *mut BOOL) -> HRESULT;
}

unsafe fn taken(p: PWSTR) -> String { if p.is_null() { return String::new() } let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }
/// The name Windows files this app's list under.
fn id(app: &str, window: HWND) -> String {
    let (id, exe) = app.split_once('|').unwrap_or(("", app));
    if !id.is_empty() { return id.into() }
    unsafe {
        let Ok(r) = CoCreateInstance::<_, IAppResolver>(&GUID::from_u128(0x660b90c8_73a9_4b58_8cae_355b7f55341b), None, CLSCTX_ALL) else { return String::new() };
        let mut p = PWSTR::null();
        if !window.is_invalid() && r.of_window(window, &mut p, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()).is_ok() { return taken(p) }
        if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(exe), None) { if r.of_shortcut(i.as_raw(), &mut p).is_ok() { return taken(p) } }
        String::new()
    }
}
/// A text that may be a pointer into some program's own texts.
fn plain(s: &str) -> String {
    let mut b = [0u16; 256];
    if unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut b, None) }.is_ok() { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) } else { s.into() }
}
fn property(s: &IPropertyStore, k: &PROPERTYKEY) -> String { unsafe { s.GetValue(k).map(|v| v.to_string()).unwrap_or_default() } }
fn item(what: IUnknown) -> Option<Item> {
    unsafe {
        if let Ok(i) = what.cast::<IShellItem>() { return Some(Item { name: taken(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?), what }) }
        let s: IPropertyStore = what.cast().ok()?;
        if s.GetValue(&PKEY_AppUserModel_IsDestListSeparator).is_ok_and(|v| bool::try_from(&v).unwrap_or(false)) { return None }
        let mut name = plain(&property(&s, &PKEY_Title));
        if name.is_empty() {
            let list = what.cast::<IShellLinkW>().ok()?.GetIDList().ok()?;
            name = SHGetNameFromIDList(list, SIGDN_NORMALDISPLAY).map(|p| taken(p)).unwrap_or_default();
            CoTaskMemFree(Some(list as _));
        }
        (!name.is_empty()).then_some(Item { name, what })
    }
}
fn all(get: impl FnOnce(*const GUID, *mut *mut c_void) -> HRESULT) -> Vec<Item> {
    unsafe {
        let mut p = std::ptr::null_mut();
        if get(&IObjectCollection::IID, &mut p).is_err() || p.is_null() { return vec![] }
        let c: IObjectArray = match IObjectCollection::from_raw(p).cast() { Ok(c) => c, Err(_) => return vec![] };
        (0..c.GetCount().unwrap_or(0)).filter_map(|i| item(c.GetAt(i).ok()?)).collect()
    }
}
pub fn read(app: &str, window: HWND) -> Vec<Group> {
    let id = id(app, window);
    if id.is_empty() { return vec![] }
    let id = HSTRING::from(id);
    let (mut v, mut tasks) = (vec![], vec![]);
    unsafe {
        let auto = CoCreateInstance::<_, IUnknown>(&GUID::from_u128(0xf0ae1542_f497_484b_a175_a20db09144ba), None, CLSCTX_ALL).and_then(|u| u.cast::<IAutomaticList>()).ok().filter(|a| a.open(PCWSTR(id.as_ptr()), PCWSTR::null(), PCWSTR::null()).is_ok());
        let files = |kind: i32, title: &str| Group { title: title.into(), items: auto.as_ref().map(|a| all(|iid, out| a.list(kind, MOST, 1, iid, out))).unwrap_or_default() };
        v.push(files(0, t("Pinned")));
        let custom = CoCreateInstance::<_, IUnknown>(&DestinationList, None, CLSCTX_ALL).and_then(|u| u.cast::<ICustomList>()).ok().filter(|c| c.set_app(PCWSTR(id.as_ptr())).is_ok());
        let mut n = 0;
        if let Some(c) = &custom {
            let _ = c.count(&mut n);
            for i in 0..n {
                let mut k = Category { kind: -1, name: std::ptr::null_mut(), count: 0, room: [0; 10] };
                if c.category(i, 1, &mut k).is_err() { continue }
                let own = || all(|iid, out| c.items(i, iid, out));
                match k.kind {
                    0 => { let mut items = own(); items.truncate(MOST as usize); v.push(Group { title: plain(&taken(PWSTR(k.name))), items }) }
                    1 => match k.name as usize as u32 { 1 => v.push(files(2, t("Often used"))), 2 => v.push(files(1, t("Recent"))), _ => {} },
                    2 => tasks.extend(own()),
                    _ => {}
                }
            }
        }
        if n == 0 { v.push(files(1, t("Recent"))); }
    }
    v.push(Group { title: String::new(), items: tasks });
    v.retain(|g| !g.items.is_empty());
    v
}
impl Item {
    /// Opens it with the app whose list this is.
    pub fn open(&self, app: &str, h: HWND) {
        unsafe {
            if let Ok(i) = self.what.cast::<IShellItem>() {
                if with_app(&i, app.split_once('|').map_or(app, |a| a.1)).is_none() {
                    if let Ok(list) = SHGetIDListFromObject(&i) {
                        let _ = ShellExecuteExW(&mut SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_IDLIST, lpIDList: list as _, nShow: SW_SHOWNORMAL.0, ..Default::default() });
                        CoTaskMemFree(Some(list as _));
                    }
                }
                return
            }
            // A task of a Store app has no program to start, only words for the app.
            if let Ok(s) = self.what.cast::<IPropertyStore>() {
                let (id, words) = (property(&s, &PKEY_AppUserModel_ID), property(&s, &WORDS));
                if !words.is_empty() && !id.is_empty() {
                    let _ = CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_ALL).and_then(|m| m.ActivateApplication(&HSTRING::from(id), &HSTRING::from(words), AO_NONE));
                    return
                }
            }
            let Ok(menu) = self.what.cast::<IContextMenu>() else { return };
            let Ok(m) = CreatePopupMenu() else { return };
            if menu.QueryContextMenu(m, 0, 1, 1000, CMF_DEFAULTONLY).is_ok() {
                let id = GetMenuDefaultItem(m, 0, GET_MENU_DEFAULT_ITEM_FLAGS(0));
                if id != u32::MAX && id > 0 { let _ = menu.InvokeCommand(&CMINVOKECOMMANDINFO { cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32, hwnd: h, lpVerb: PCSTR((id - 1) as usize as _), nShow: SW_SHOWNORMAL.0, ..Default::default() }); }
            }
            let _ = DestroyMenu(m);
        }
    }
}
/// A picture from an editor's list should open in that editor, not in the app that normally opens pictures.
unsafe fn with_app(i: &IShellItem, exe: &str) -> Option<()> {
    let path = taken(i.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
    let kind = path.rsplit('\\').next()?.rfind('.').map(|_| format!(".{}", path.rsplit('.').next().unwrap_or("")))?;
    let list = SHAssocEnumHandlers(&HSTRING::from(kind), ASSOC_FILTER_NONE).ok()?;
    loop {
        let mut one = [None];
        list.Next(&mut one, None).ok()?;
        let h = one[0].take()?;
        if taken(h.GetName().ok()?).eq_ignore_ascii_case(exe) { return h.Invoke(&i.BindToHandler::<_, IDataObject>(None, &BHID_DataObject).ok()?).ok() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Only reads, and prints counts, not names. cargo test lists_on_this_pc -- --ignored --nocapture
    #[test] #[ignore] fn lists_on_this_pc() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        for w in crate::shell::windows() {
            let g = read(&w.app, w.hwnd);
            println!("{} (id known: {}): {}", w.app.rsplit('\\').next().unwrap_or(""), !w.app.starts_with('|'), g.iter().map(|g| format!("{}={}", if g.title.is_empty() { "tasks" } else { &g.title }, g.items.len())).collect::<Vec<_>>().join(", "));
        }
    }
}
