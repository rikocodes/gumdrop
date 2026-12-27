//! Newer versions from the project's own releases on GitHub. They wait for a click, or with `ALONE` for a moment when nobody uses the PC.
use crate::words::{lang, t};
use std::{sync::{LazyLock, Mutex}, time::{Duration, Instant, SystemTime}};
use windows::{core::*, Data::Json::JsonObject, Win32::{Foundation::*, Security::Cryptography::*, System::Com::*, UI::WindowsAndMessaging::PostMessageW}};

const LATEST: &str = "https://api.github.com/repos/rikocodes/gumdrop/releases/latest";
/// The only place a setup file may come from.
const FILES: &str = "https://github.com/rikocodes/gumdrop/releases/download/";
const SETUP: &str = "gumdrop-setup.exe";
pub const PAGE: &str = "https://github.com/rikocodes/gumdrop/releases/latest";
/// The sender of our own note about it.
pub const SENDER: &str = "Gumdrop update";
/// The sender of the note after an update.
pub const NEWS: &str = "Gumdrop news";
pub const OFF: &str = "no updates"; // the names of the choices in the settings
pub const ALONE: &str = "auto updates"; // only new users start with it, because the others were told that they choose when to install
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The public half of the project's own key, which is not on GitHub. Without a signature by it nothing installs by itself, so taking over the GitHub account is not enough. See package/sign-update.ps1.
const KEY: &str = include_str!("../package/update.key");
const SIGNED: &str = "https://raw.githubusercontent.com/rikocodes/gumdrop/main/package/signatures/";
/// Minutes that a release has to be out before it installs by itself, so a broken one can be taken back first.
const WAIT: i64 = 24 * 60;
// What MSG_UPDATE says. 0 is a new version.
pub const FAILED: usize = 1; pub const CLICKED: usize = 2; pub const READY: usize = 3; pub const LOOKED: usize = 4;
/// How the last look went, for the page about Gumdrop.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Not, Now, Done, Failed }
pub static LAST: Mutex<Look> = Mutex::new(Look::Not);
pub const HOME: &str = "https://github.com/rikocodes/gumdrop";

/// `sum` is the SHA-256 that GitHub worked out when the file was uploaded, and `since` the minute it came out or was replaced.
#[derive(Clone, PartialEq, Debug)]
pub struct Offer { pub version: String, url: String, sum: String, since: Option<i64> }
impl Offer {
    /// Whether it may install without a click, now or later. One that was tried before did not work out.
    pub fn alone(&self, tried: &str) -> bool { !KEY.trim().is_empty() && self.since.is_some() && self.version != tried }
    /// What is signed. The version is in it, so an old release cannot come back as a new one.
    fn signed(&self) -> String { format!("gumdrop {} {}", self.version, self.sum) }
    fn due(&self, tried: &str, now: i64) -> bool { self.alone(tried) && self.since.is_some_and(|s| now - s >= WAIT) }
}
pub static NEW: Mutex<Option<Offer>> = Mutex::new(None);

fn number(v: &str) -> Option<[u32; 3]> { v.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>()?.try_into().ok() }
/// What GitHub says about the newest release, when it is newer than `mine` and has a setup file that can be checked.
fn offer(json: &str, mine: &str) -> Option<Offer> {
    let o = JsonObject::Parse(&json.into()).ok()?;
    let version = o.GetNamedString(h!("tag_name")).ok()?.to_string().strip_prefix('v')?.to_string();
    if number(&version)? <= number(mine)? { return None }
    let minute = |o: &JsonObject, k: &HSTRING| crate::store::Typed::read(String::new(), &o.GetNamedString(k).ok()?.to_string()).map(|t| t.at);
    let out = minute(&o, h!("published_at"));
    o.GetNamedArray(h!("assets")).ok()?.into_iter().find_map(|a| {
        let a = a.GetObject().ok()?;
        let text = |n: &HSTRING| a.GetNamedString(n).ok().map(|s| s.to_string());
        let (url, sum) = (text(h!("browser_download_url"))?, text(h!("digest"))?.strip_prefix("sha256:")?.to_lowercase());
        (text(h!("name"))? == SETUP && url.starts_with(FILES) && sum.len() == 64).then(|| Offer { version: version.clone(), url, sum, since: out.zip(minute(&a, h!("created_at"))).map(|(a, b)| a.max(b)) })
    })
}
fn sum(data: &[u8]) -> Result<String> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out).ok()?; }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}
fn bytes(hex: &str) -> Option<Vec<u8>> { let h = hex.trim(); (h.len() % 2 == 0 && h.is_ascii()).then(|| (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect())? }
/// Whether `sign` is the signature of `text` by `key`: ECDSA on the curve P-256, in the forms Windows uses.
fn genuine(key: &str, text: &str, sign: &str) -> bool {
    let (Some(key), Some(sign), mut hash) = (bytes(key), bytes(sign), [0u8; 32]) else { return false };
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        if BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, text.as_bytes(), &mut hash).is_err() || BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut k, &key, 0).is_err() { return false }
        let ok = BCryptVerifySignature(k, None, &hash, &sign, BCRYPT_FLAGS(0)).is_ok();
        let _ = BCryptDestroyKey(k);
        ok
    }
}
fn aside(f: impl FnOnce() + Send + 'static) { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } f() }); }
fn post(hub: usize, msg: u32, what: usize) { unsafe { let _ = PostMessageW(Some(HWND(hub as _)), msg, WPARAM(what), LPARAM(0)); } }
fn newest() -> Result<Option<Offer>> { Ok(offer(&String::from_utf8_lossy(&crate::board::fetch(LATEST)?), VERSION)) }

/// Asks once. `msg` says LOOKED at the end, and 0 before that when there is a version that was not offered yet.
pub fn look(hub: HWND, msg: u32) {
    let hub = hub.0 as usize;
    *LAST.lock().unwrap() = Look::Now;
    aside(move || {
        let found = newest();
        *LAST.lock().unwrap() = if found.is_ok() { Look::Done } else { Look::Failed };
        // One that was taken back is not offered any more. Without an answer the last one stays.
        if let Ok(o) = found { let old = std::mem::replace(&mut *NEW.lock().unwrap(), o.clone()); if o.is_some() && o != old { post(hub, msg, 0); } }
        post(hub, msg, LOOKED);
    });
}
/// Only a copy that setup put there can be replaced by setup. One from the zip, or built here, stays where it is.
pub fn installed() -> bool { static I: LazyLock<bool> = LazyLock::new(|| std::env::current_exe().is_ok_and(|e| e.with_file_name("unins000.exe").exists())); *I }
/// Gets it after a click. `msg` says CLICKED when it is there, or FAILED.
pub fn install(o: Offer, hub: HWND, msg: u32) {
    let hub = hub.0 as usize;
    aside(move || post(hub, msg, match get(&o) { Ok(_) => CLICKED, Err(e) => { eprintln!("update: {e}"); FAILED } }));
}
/// Gets it without a click, once it is due. `msg` says READY when it is there. After any try it rests for an hour.
pub fn install_due(tried: &str, hub: HWND, msg: u32) {
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 60);
    let Some(o) = NEW.lock().unwrap().clone().filter(|o| o.due(tried, now)) else { return };
    let mut next = NEXT.lock().unwrap();
    if next.is_some_and(|n| n > Instant::now()) { return }
    *next = Some(Instant::now() + Duration::from_secs(3600));
    let hub = hub.0 as usize;
    aside(move || {
        // GitHub is asked again, because the release may have been taken back since.
        if !newest().is_ok_and(|n| n.as_ref() == Some(&o)) { return }
        let sign = crate::board::fetch(&format!("{SIGNED}v{}.txt", o.version)).unwrap_or_default();
        if !genuine(KEY, &o.signed(), &String::from_utf8_lossy(&sign)) { return eprintln!("update: not signed") }
        match get(&o) { Ok(_) => post(hub, msg, READY), Err(e) => eprintln!("update: {e}") }
    });
}
fn get(o: &Offer) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let data = crate::board::fetch(&o.url)?;
    if sum(&data)? != o.sum { return Err("not the file that was released".into()) }
    Ok(std::fs::write(std::env::temp_dir().join(SETUP), data)?)
}
/// Setup closes this bar, replaces it and starts the new one.
pub fn launch() -> std::io::Result<()> { std::process::Command::new(std::env::temp_dir().join(SETUP)).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/UPDATE=yes"]).spawn().map(|_| ()) }

/// What the note after an update says: how the release notes begin. They are in English only.
pub fn news() -> &'static str { if lang() == 0 { begin(include_str!(concat!("../docs/releases/v", env!("CARGO_PKG_VERSION"), ".md"))) } else { t("Click to see what\u{2019}s new") } }
fn begin(notes: &str) -> &str { let l = notes.trim_start_matches('\u{FEFF}').lines().find(|l| !l.trim().is_empty()).unwrap_or(""); l.find(". ").map_or(l, |i| &l[..=i]) }
pub fn page(version: &str) -> String { format!("https://github.com/rikocodes/gumdrop/releases/tag/v{version}") }

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str, name: &str, url: &str, digest: &str) -> String { format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"other.zip","digest":null,"browser_download_url":"x"}},{{"name":"{name}","digest":"{digest}","browser_download_url":"{url}"}}]}}"#) }
    #[test] fn offers_only_what_is_newer_and_ours() {
        let (url, good) = (format!("{FILES}v0.10.0/{SETUP}"), format!("sha256:{}", "a".repeat(64)));
        assert_eq!(offer(&release("v0.10.0", SETUP, &url, &good), "0.9.1").map(|o| o.version).as_deref(), Some("0.10.0"));
        for (tag, name, url, digest, mine) in [("v0.10.0", SETUP, &*url, &*good, "0.10.0"), ("v0.9.9", SETUP, &url, &good, "0.10.0"), ("v0.10", SETUP, &url, &good, "0.9.0"),
            ("v0.10.0", "gumdrop.zip", &url, &good, "0.9.0"), ("v0.10.0", SETUP, "https://github.com/someone/gumdrop/releases/download/v1/gumdrop-setup.exe", &good, "0.9.0"), ("v0.10.0", SETUP, &url, "sha256:", "0.9.0"), ("v0.10.0", SETUP, &url, "", "0.9.0")] {
            assert_eq!(offer(&release(tag, name, url, digest), mine), None, "{tag} {name} {url} {digest}");
        }
        assert_eq!(offer("<html>", "0.1.0"), None);
    }
    /// Made with ECDsaCng in PowerShell, like in sign-update.ps1, by a key that is gone.
    #[test] fn only_our_signature() {
        let (key, sign) = ("4543533120000000c4228bf2d725bad2fdf0dd807fe89e17f8ec462dbde2c457c2da7cad74575807b0ffe472b35d84f63255723e38f94a1f487715652436048abb699bfb2b05e219", "c123121f53abf87026adcb8839ee3e9c349b9569b6b6dc39477ae7b3bdae69dda24f3104562813fa16218af8ccf6630191a4bfa274927bd9290cfa1693b254b5");
        assert!(genuine(key, "gumdrop 1.2.3 abc", sign) && genuine(&format!("{key}\r\n"), "gumdrop 1.2.3 abc", &format!("{sign}\r\n")));
        assert!(!genuine(key, "gumdrop 1.2.4 abc", sign) && !genuine(key, "gumdrop 1.2.3 abc", &sign.replace('a', "b")));
        for (k, s) in [("", sign), (key, ""), (key, "404: Not Found"), (key, "\u{E9}\u{E9}"), (&key[2..], sign), (key, &sign[2..])] { assert!(!genuine(k, "gumdrop 1.2.3 abc", s)); }
    }
    #[test] fn waits_a_day() {
        let json = |out: &str, file: &str| format!(r#"{{"tag_name":"v2.0.0","published_at":"{out}","assets":[{{"name":"{SETUP}","digest":"sha256:{}","created_at":"{file}","browser_download_url":"{FILES}v2.0.0/{SETUP}"}}]}}"#, "a".repeat(64));
        let at = |s: &str| crate::store::Typed::read(String::new(), s).unwrap().at;
        let o = offer(&json("2026-12-27T17:34:43Z", "2026-12-27T17:30:00Z"), "1.0.0").unwrap();
        assert!(!o.due("", at("2026-12-28T17:33:00Z")) && o.due("", at("2026-12-28T17:34:00Z")) == !KEY.trim().is_empty());
        assert!(!o.due("2.0.0", at("2027-01-28T17:34:00Z"))); // tried before
        // A file that was replaced later starts the day again, and without a time it never installs by itself.
        assert!(!offer(&json("2026-12-27T17:34:43Z", "2026-12-28T12:00:00Z"), "1.0.0").unwrap().due("", at("2026-12-28T17:34:00Z")));
        assert!(!offer(&json("", "2026-12-27T17:30:00Z"), "1.0.0").unwrap().due("", i64::MAX));
    }
    #[test] fn begins() { assert_eq!((begin("\r\nOne 3.5 thing. Two.\r\n\r\n## New"), begin("One\nTwo. Three"), begin("")), ("One 3.5 thing.", "One", "")); }
    #[test] fn sums() { assert_eq!(sum(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    /// GitHub sends the download on to another address, so this fetches a real one. cargo test a_real_release -- --ignored
    #[test] #[ignore] fn a_real_release() {
        let b = crate::board::fetch(&format!("{FILES}v0.5.0/gumdrop-v0.5.0-windows-x64.zip")).unwrap();
        assert_eq!(sum(&b).unwrap(), "557cb67b82519c0002336651b865f595e53881aa487d01a91cfb3805b47dac8a");
        assert!(crate::board::fetch(LATEST).unwrap().starts_with(b"{"));
    }
}
