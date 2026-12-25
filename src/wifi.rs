//! The Wi-Fi networks around, and joining one. Windows is only asked while the list is on screen.
use crate::status::Cmd;
use std::{ffi::c_void, ptr::{addr_of, null_mut}, sync::mpsc::Sender};
use windows::{core::*, Win32::{Foundation::*, NetworkManagement::WiFi::*}};

/// What a network asks for. `Other` is a work account or an old kind of lock, which Windows' own settings handle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lock { Open, Password, Other }
/// `id` is the name as it is sent, which need not be text. `profile` is set when Windows already knows how to join.
#[derive(Clone, PartialEq, Debug)]
pub struct Network { pub name: String, pub id: Vec<u8>, pub bars: usize, pub lock: Lock, pub auth: i32, pub profile: Option<String>, pub on: bool }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Near { pub all: Vec<Network>, pub looking: bool,
    /// Windows shows networks only to programs that may know where you are.
    pub blocked: bool,
    pub joining: Option<String>, pub failed: Option<String> }
#[derive(Clone, PartialEq, Debug)]
pub enum News { Scanned, Changed, Joined(String, bool) }

// shortcut: the first Wi-Fi card only, add a choice when someone has two.
pub struct Wlan { handle: HANDLE, card: GUID, trying: Option<(String, bool)>, pub near: Near } // `trying`: the profile, and whether we made it

impl Wlan {
    /// Stays open from the first look on, because Windows says through it how a join ended.
    pub fn open(tell: Sender<Cmd>) -> Option<Self> {
        unsafe {
            let (mut version, mut handle, mut list) = (0, HANDLE::default(), null_mut());
            if WlanOpenHandle(2, None, &mut version, &mut handle) != 0 { return None }
            let card = (WlanEnumInterfaces(handle, None, &mut list) == 0).then(|| { let c = ((*list).dwNumberOfItems > 0).then(|| (*list).InterfaceInfo[0].InterfaceGuid); WlanFreeMemory(list as _); c }).flatten();
            let Some(card) = card else { WlanCloseHandle(handle, None); return None };
            WlanRegisterNotification(handle, WLAN_NOTIFICATION_SOURCE_ACM, true, Some(heard), Some(Box::into_raw(Box::new(tell)) as _), None, None);
            Some(Self { handle, card, trying: None, near: Default::default() })
        }
    }
    pub fn scan(&mut self) { self.near.looking = unsafe { WlanScan(self.handle, &self.card, None, None, None) } == 0; }
    pub fn list(&mut self) {
        let mut p = null_mut();
        let r = unsafe { WlanGetAvailableNetworkList(self.handle, &self.card, 0, None, &mut p) };
        self.near.blocked = r == ERROR_ACCESS_DENIED.0;
        if r != 0 { self.near.all.clear(); return }
        let found = unsafe {
            let v = std::slice::from_raw_parts(addr_of!((*p).Network) as *const WLAN_AVAILABLE_NETWORK, (*p).dwNumberOfItems as usize).iter().filter_map(network).collect();
            WlanFreeMemory(p as _);
            v
        };
        self.near.all = tidy(&self.near.all, found);
    }
    pub fn hear(&mut self, n: News) {
        match n {
            News::Scanned => self.near.looking = false,
            News::Joined(p, ok) if self.trying.as_ref().is_some_and(|t| t.0 == p) => {
                let made = self.trying.take().is_some_and(|t| t.1);
                let name = self.near.joining.take();
                if !ok { self.near.failed = name; if made { self.forget(&p); } } // a wrong password must not stay saved
            }
            _ => {}
        }
    }
    pub fn join(&mut self, n: &Network, key: &str) {
        if let Some((p, true)) = self.trying.take() { self.forget(&p); }
        let profile = n.profile.clone().unwrap_or(n.name.clone());
        let made = n.profile.is_none();
        self.near.joining = None;
        self.near.failed = Some(n.name.clone());
        // Never over one that exists: it may hold a password that works.
        if made && !self.save(&xml(n, key)) { return }
        let name = HSTRING::from(profile.as_str());
        let how = WLAN_CONNECTION_PARAMETERS { wlanConnectionMode: wlan_connection_mode_profile, strProfile: PCWSTR(name.as_ptr()), dot11BssType: dot11_BSS_type_infrastructure, ..Default::default() };
        if unsafe { WlanConnect(self.handle, &self.card, &how, None) } != 0 { if made { self.forget(&profile); } return }
        self.trying = Some((profile, made));
        self.near.joining = self.near.failed.take();
    }
    fn save(&self, xml: &str) -> bool { let mut why = 0; unsafe { WlanSetProfile(self.handle, &self.card, 0, &HSTRING::from(xml), None, false, None, &mut why) == 0 } }
    fn forget(&self, profile: &str) { unsafe { WlanDeleteProfile(self.handle, &self.card, &HSTRING::from(profile), None); } }
}
unsafe extern "system" fn heard(d: *mut L2_NOTIFICATION_DATA, to: *mut c_void) {
    let (d, to) = (&*d, &*(to as *const Sender<Cmd>));
    let code = WLAN_NOTIFICATION_ACM(d.NotificationCode as i32);
    let news = if [wlan_notification_acm_scan_complete, wlan_notification_acm_scan_fail].contains(&code) { News::Scanned }
        else if [wlan_notification_acm_scan_list_refresh, wlan_notification_acm_disconnected].contains(&code) { News::Changed }
        else if code == wlan_notification_acm_connection_complete && !d.pData.is_null() { let c = &*(d.pData as *const WLAN_CONNECTION_NOTIFICATION_DATA); News::Joined(text(&c.strProfileName), c.wlanReasonCode == WLAN_REASON_CODE_SUCCESS) }
        else { return };
    let _ = to.send(Cmd::Wlan(news));
}
fn text(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]) }
fn network(n: &WLAN_AVAILABLE_NETWORK) -> Option<Network> {
    let id = n.dot11Ssid.ucSSID[..(n.dot11Ssid.uSSIDLength as usize).min(32)].to_vec();
    let name: String = String::from_utf8_lossy(&id).chars().filter(|c| !c.is_control()).collect();
    let on = n.dwFlags & WLAN_AVAILABLE_NETWORK_CONNECTED != 0;
    if name.trim().is_empty() || !(on || n.bNetworkConnectable.as_bool()) { return None }
    let auth = n.dot11DefaultAuthAlgorithm;
    let lock = if !n.bSecurityEnabled.as_bool() || auth == DOT11_AUTH_ALGO_OWE { Lock::Open } else if auth == DOT11_AUTH_ALGO_RSNA_PSK || auth == DOT11_AUTH_ALGO_WPA3_SAE { Lock::Password } else { Lock::Other };
    let profile = (n.dwFlags & WLAN_AVAILABLE_NETWORK_HAS_PROFILE != 0).then(|| text(&n.strProfileName));
    Some(Network { name, id, bars: (n.wlanSignalQuality as usize / 25).min(3), lock, auth: auth.0, profile, on })
}
/// One line per network, the connected one first. The others keep their place, so a row never moves away from under the mouse.
fn tidy(old: &[Network], found: Vec<Network>) -> Vec<Network> {
    let mut all: Vec<Network> = vec![];
    // Windows lists a saved network twice, with and without its profile.
    for n in found {
        match all.iter_mut().find(|o| (&o.id, o.lock) == (&n.id, n.lock)) {
            Some(o) => { let bars = o.bars.max(n.bars); let on = o.on || n.on; if o.profile.is_none() { *o = n; } (o.bars, o.on) = (bars, on); }
            None => all.push(n),
        }
    }
    all.sort_by_key(|n| (!n.on, old.iter().position(|o| (&o.id, o.lock) == (&n.id, n.lock)).unwrap_or(usize::MAX), n.profile.is_none(), 3 - n.bars));
    all
}
pub fn good_key(k: &str) -> bool { k.is_ascii() && (8..64).contains(&k.len()) || k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()) }
fn xml(n: &Network, key: &str) -> String {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let hex: String = n.id.iter().map(|b| format!("{b:02X}")).collect();
    let (auth, cipher) = match DOT11_AUTH_ALGORITHM(n.auth) { DOT11_AUTH_ALGO_WPA3_SAE => ("WPA3SAE", "AES"), DOT11_AUTH_ALGO_OWE => ("OWE", "AES"), _ if n.lock == Lock::Password => ("WPA2PSK", "AES"), _ => ("open", "none") };
    let secret = if n.lock == Lock::Password { format!("<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>", if key.len() == 64 { "networkKey" } else { "passPhrase" }, safe(key)) } else { String::new() };
    // Anyone can give an open network a familiar name, so those are never joined unasked.
    let mode = if n.lock == Lock::Password { "auto" } else { "manual" };
    format!("<?xml version=\"1.0\"?><WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\"><name>{}</name><SSIDConfig><SSID><hex>{hex}</hex></SSID></SSIDConfig><connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>{secret}</security></MSM></WLANProfile>", safe(&n.name))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn fake(name: &str, bars: usize, lock: Lock, saved: bool, on: bool) -> Network { Network { name: name.into(), id: name.as_bytes().into(), bars, lock, auth: if lock == Lock::Open { 1 } else { 7 }, profile: saved.then(|| name.into()), on } }
    #[test] fn one_line_per_network_and_rows_stay_put() {
        let (a, b, c) = (fake("a", 1, Lock::Password, false, false), fake("b", 3, Lock::Password, false, false), fake("c", 0, Lock::Password, true, true));
        let first = tidy(&[], vec![a.clone(), b.clone(), c.clone(), Network { profile: None, bars: 2, on: false, ..c.clone() }]);
        assert_eq!(first.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["c", "b", "a"]);
        assert_eq!((first[0].bars, first[0].on, first[0].profile.is_some()), (2, true, true));
        let next = tidy(&first, vec![fake("new", 3, Lock::Open, false, false), Network { bars: 3, ..a }, Network { bars: 0, ..b }, c]);
        assert_eq!(next.iter().map(|n| n.name.as_str()).collect::<Vec<_>>(), ["c", "b", "a", "new"]);
    }
    #[test] fn keys() { assert!(good_key("12345678") && good_key(&"aF".repeat(32)) && !good_key("1234567") && !good_key(&"zz".repeat(32)) && !good_key("p\u{e0}ssword")); }
    /// Prints counts only, no names: cargo test networks_here -- --ignored --nocapture
    #[test] #[ignore] fn networks_here() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut w = Wlan::open(tx).expect("no Wi-Fi card");
        w.scan();
        println!("scan started: {}", w.near.looking);
        let t = std::time::Instant::now();
        while let Ok(Cmd::Wlan(n)) = rx.recv_timeout(std::time::Duration::from_secs(8)) { let done = n == News::Scanned; w.hear(n); if done { println!("scan done after {:?}", t.elapsed()); break } }
        w.list();
        let n = &w.near;
        println!("blocked: {}, networks: {}, connected: {}, saved: {}, locks: {:?}", n.blocked, n.all.len(), n.all.iter().filter(|n| n.on).count(), n.all.iter().filter(|n| n.profile.is_some()).count(), n.all.iter().map(|n| (n.lock, n.auth, n.bars)).collect::<Vec<_>>());
    }
    /// Saves made-up networks and removes them again, without connecting: cargo test windows_takes -- --ignored
    #[test] #[ignore] fn windows_takes_our_profiles() {
        let w = Wlan::open(std::sync::mpsc::channel().0).expect("no Wi-Fi card");
        for (auth, lock) in [(7, Lock::Password), (9, Lock::Password), (1, Lock::Open), (10, Lock::Open)] {
            let n = Network { auth, ..fake("bar test <&> \"1\"", 3, lock, false, false) };
            let saved = w.save(&xml(&n, "it's <a> & \"b\""));
            let twice = w.save(&xml(&n, "another one"));
            w.forget(&n.name);
            let again = w.save(&xml(&n, "it's <a> & \"b\""));
            w.forget(&n.name);
            assert!(saved && !twice && again, "kind {auth}: saved {saved}, written over {twice}, gone after forgetting {again}");
        }
    }
}
