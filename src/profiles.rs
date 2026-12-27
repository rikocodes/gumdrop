//! The profiles of a browser, each with a button of its own. Windows sees the windows of a second profile as another app,
//! named like "Chrome.UserData.Profile1", so a pin with that name gathers them by itself.
// shortcut: browsers built on Chromium only. Firefox names its windows by a number we cannot work out.
use crate::store;
use std::path::{Path, PathBuf};
use windows::{core::*, Data::Json::JsonObject};

const BROWSERS: [(&str, &str); 6] = [("chrome.exe", "Google\\Chrome"), ("msedge.exe", "Microsoft\\Edge"), ("brave.exe", "BraveSoftware\\Brave-Browser"), ("vivaldi.exe", "Vivaldi"), ("chromium.exe", "Chromium"), ("thorium.exe", "Thorium")];
const FIRST: &str = "Default";

/// One profile: the app it is to Windows, its folder, and the name you gave it.
#[derive(Debug, PartialEq)]
pub struct Profile { pub app: String, pub folder: String, pub name: String }

fn home(app: &str) -> Option<PathBuf> {
    let exe = app.rsplit(['\\', '|']).next()?.to_lowercase();
    let b = BROWSERS.iter().find(|b| b.0 == exe)?;
    Some(Path::new(&std::env::var_os("LOCALAPPDATA")?).join(b.1).join("User Data"))
}
/// Every profile of the browser `app`, or nothing when it is no browser we know.
pub fn all(app: &str) -> Vec<Profile> {
    home(app).and_then(|h| std::fs::read_to_string(h.join("Local State")).ok()).map_or(vec![], |t| read(app, &t))
}
fn read(app: &str, state: &str) -> Vec<Profile> {
    let Some((id, exe)) = app.split_once('|') else { return vec![] };
    let base = id.split(".UserData.").next().unwrap_or(id);
    if base.is_empty() { return vec![] }
    let mut v = vec![];
    let mut fill = || -> Result<()> {
        for p in JsonObject::Parse(&HSTRING::from(state))?.GetNamedObject(h!("profile"))?.GetNamedObject(h!("info_cache"))? {
            let folder = p.Key()?.to_string();
            let name = p.Value()?.GetObject()?.GetNamedString(h!("name"))?.to_string();
            let short: String = folder.chars().filter(char::is_ascii_alphanumeric).collect();
            v.push(Profile { app: if folder == FIRST { format!("{base}|{exe}") } else { format!("{base}.UserData.{short}|{exe}") }, folder, name });
        }
        Ok(())
    };
    let _ = fill();
    v.sort_by(|a, b| (a.folder != FIRST, &a.name).cmp(&(b.folder != FIRST, &b.name)));
    v
}
fn second(app: &str) -> Option<Profile> { if app.contains(".UserData.") { all(app).into_iter().find(|p| p.app == app) } else { None } }
/// What a second profile is called, with its browser.
pub fn name(app: &str) -> Option<String> {
    let p = second(app)?;
    Some(format!("{}, {}", p.name, crate::spaces::name(&all(app).first()?.app)))
}
/// The icon the browser made for it, with the picture of the profile on it.
pub fn icon(app: &str) -> Option<PathBuf> {
    std::fs::read_dir(home(app)?.join(second(app)?.folder)).ok()?.flatten().map(|f| f.path()).find(|f| f.to_string_lossy().ends_with(" Profile.ico"))
}
/// What to start the browser with. The first profile is only asked for by name once another one is pinned; else the browser picks.
pub fn asks(app: &str) -> Option<String> {
    home(app)?;
    let folder = match second(app) {
        Some(p) => p.folder,
        None if store::load().apps.iter().any(|p| p.app.contains(".UserData.") && home(&p.app) == home(app)) => FIRST.into(),
        None => return None,
    };
    Some(format!("--profile-directory=\"{folder}\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn profiles() {
        let v = read(r"Brave|C:\b\brave.exe", r#"{"profile": {"info_cache": {"Profile 1": {"name": "Work"}, "Default": {"name": "Me"}}}}"#);
        assert_eq!(v.iter().map(|p| (p.app.as_str(), p.name.as_str())).collect::<Vec<_>>(), [(r"Brave|C:\b\brave.exe", "Me"), (r"Brave.UserData.Profile1|C:\b\brave.exe", "Work")]);
        assert_eq!(read(&v[1].app, r#"{"profile": {"info_cache": {"Default": {"name": "Me"}}}}"#)[0].app, v[0].app);
        assert!(read(r"|C:\b\brave.exe", "{}").is_empty() && all(r"x|C:\notepad.exe").is_empty());
    }
}
