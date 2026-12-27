//! Newer versions from the project's own releases on GitHub. Nothing is installed without a click.
use std::sync::Mutex;
use windows::{core::*, Data::Json::JsonObject, Win32::{Foundation::*, Security::Cryptography::*, System::Com::*, UI::WindowsAndMessaging::PostMessageW}};

const LATEST: &str = "https://api.github.com/repos/rikocodes/gumdrop/releases/latest";
/// The only place a setup file may come from.
const FILES: &str = "https://github.com/rikocodes/gumdrop/releases/download/";
const SETUP: &str = "gumdrop-setup.exe";
pub const PAGE: &str = "https://github.com/rikocodes/gumdrop/releases/latest";
/// The sender of our own note about it.
pub const SENDER: &str = "Gumdrop update";
pub const OFF: &str = "no updates"; // the name of the choice in the settings

/// `sum` is the SHA-256 that GitHub worked out when the file was uploaded.
#[derive(Clone, PartialEq, Debug)]
pub struct Offer { pub version: String, url: String, sum: String }
pub static NEW: Mutex<Option<Offer>> = Mutex::new(None);

fn number(v: &str) -> Option<[u32; 3]> { v.split('.').map(|n| n.parse().ok()).collect::<Option<Vec<_>>>()?.try_into().ok() }
/// What GitHub says about the newest release, when it is newer than `mine` and has a setup file that can be checked.
fn offer(json: &str, mine: &str) -> Option<Offer> {
    let o = JsonObject::Parse(&json.into()).ok()?;
    let version = o.GetNamedString(h!("tag_name")).ok()?.to_string().strip_prefix('v')?.to_string();
    if number(&version)? <= number(mine)? { return None }
    o.GetNamedArray(h!("assets")).ok()?.into_iter().find_map(|a| {
        let a = a.GetObject().ok()?;
        let text = |n: &HSTRING| a.GetNamedString(n).ok().map(|s| s.to_string());
        let (url, sum) = (text(h!("browser_download_url"))?, text(h!("digest"))?.strip_prefix("sha256:")?.to_lowercase());
        (text(h!("name"))? == SETUP && url.starts_with(FILES) && sum.len() == 64).then(|| Offer { version: version.clone(), url, sum })
    })
}
fn sum(data: &[u8]) -> Result<String> {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out).ok()?; }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}
fn aside(f: impl FnOnce() + Send + 'static) { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } f() }); }
fn post(hub: usize, msg: u32, failed: bool) { unsafe { let _ = PostMessageW(Some(HWND(hub as _)), msg, WPARAM(failed as usize), LPARAM(0)); } }

/// Asks once. `msg` comes only when there is a version that was not offered yet.
pub fn look(hub: HWND, msg: u32) {
    let hub = hub.0 as usize;
    aside(move || {
        let Some(o) = crate::board::fetch(LATEST).ok().and_then(|b| offer(&String::from_utf8_lossy(&b), env!("CARGO_PKG_VERSION"))) else { return };
        if NEW.lock().unwrap().replace(o.clone()).as_ref() != Some(&o) { post(hub, msg, false); }
    });
}
/// Only a copy that setup put there can be replaced by setup. One from the zip, or built here, stays where it is.
pub fn installed() -> bool { std::env::current_exe().is_ok_and(|e| e.with_file_name("unins000.exe").exists()) }
/// Setup closes this bar, replaces it and starts the new one. `msg` with 1 says that it did not get that far.
pub fn install(o: Offer, hub: HWND, msg: u32) {
    let hub = hub.0 as usize;
    aside(move || if let Err(e) = run(&o) { eprintln!("update: {e}"); post(hub, msg, true); });
}
fn run(o: &Offer) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let data = crate::board::fetch(&o.url)?;
    if sum(&data)? != o.sum { return Err("not the file that was released".into()) }
    let to = std::env::temp_dir().join(SETUP);
    std::fs::write(&to, data)?;
    std::process::Command::new(&to).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).spawn()?;
    Ok(())
}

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
    #[test] fn sums() { assert_eq!(sum(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    /// GitHub sends the download on to another address, so this fetches a real one. cargo test a_real_release -- --ignored
    #[test] #[ignore] fn a_real_release() {
        let b = crate::board::fetch(&format!("{FILES}v0.5.0/gumdrop-v0.5.0-windows-x64.zip")).unwrap();
        assert_eq!(sum(&b).unwrap(), "557cb67b82519c0002336651b865f595e53881aa487d01a91cfb3805b47dac8a");
        assert!(crate::board::fetch(LATEST).unwrap().starts_with(b"{"));
    }
}
