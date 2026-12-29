//! How loud each app is: what the volume mixer of Windows shows. Used by the sound page while it is open.
use crate::words::t;
use std::collections::HashMap;
use windows::{core::*, Win32::{Foundation::*, Media::Audio::*, Storage::{EnhancedStorage::PKEY_FileDescription, Packaging::Appx::GetApplicationUserModelId}, System::{Com::*, Diagnostics::ToolHelp::*, Threading::*}, UI::Shell::{IShellItem2, SHCreateItemFromParsingName}}};

/// One app, however many sounds it plays at once. `app` is its key as in shell::icon, and empty for the sounds of Windows itself.
#[derive(Clone, PartialEq, Debug)]
pub struct Voice { pub key: isize, pub app: String, pub name: String, pub volume: f32, pub muted: bool }
#[derive(Default)]
pub struct Mixer { all: Vec<(Voice, Vec<ISimpleAudioVolume>)>, names: HashMap<String, String> }
impl Mixer {
    /// Looks for the apps again, on every output, since an app can have one of its own.
    pub fn read(&mut self, devices: &IMMDeviceEnumerator) {
        let mut found: Vec<(String, Vec<ISimpleAudioVolume>)> = vec![];
        for (app, v) in sessions(devices).unwrap_or_default() { match found.iter_mut().find(|f| f.0 == app) { Some(f) => f.1.push(v), None => found.push((app, vec![v])) } }
        self.all = found.into_iter().map(|(app, v)| {
            let name = self.names.entry(app.clone()).or_insert_with(|| name(&app)).clone();
            (Voice { key: key(&app), app, name, volume: 0., muted: false }, v)
        }).collect();
        self.all.sort_by_cached_key(|(v, _)| (v.app.is_empty(), v.name.to_lowercase(), v.key));
    }
    /// The levels as they are now. An app with several shows the loudest.
    pub fn voices(&self) -> Vec<Voice> {
        self.all.iter().map(|(v, all)| unsafe { Voice {
            volume: all.iter().filter_map(|s| s.GetMasterVolume().ok()).fold(0., f32::max),
            muted: all.iter().all(|s| s.GetMute().is_ok_and(|m| m.as_bool())), ..v.clone()
        } }).collect()
    }
    pub fn level(&self, key: isize, v: f32) { for s in self.of(key) { unsafe { let _ = s.SetMasterVolume(v.clamp(0., 1.), std::ptr::null()); } } self.mute(key, v <= 0.); }
    pub fn mute(&self, key: isize, on: bool) { for s in self.of(key) { unsafe { let _ = s.SetMute(on, std::ptr::null()); } } }
    fn of(&self, key: isize) -> impl Iterator<Item = &ISimpleAudioVolume> { self.all.iter().filter(move |a| a.0.key == key).flat_map(|a| &a.1) }
}
/// The one that belongs to a player, by the id it gives Windows for its songs. That is the id of its app, the name of its program, or an id that only its windows carry, which are in `windows` as "id|exe".
pub fn of_player<'a>(all: &'a [Voice], player: &str, windows: &[&str]) -> Option<&'a Voice> {
    if player.is_empty() { return None }
    let split = |a: &str| { let a = a.to_lowercase(); a.split_once('|').map_or((String::new(), String::new()), |(i, e)| (i.into(), e.into())) };
    let player = player.to_lowercase();
    let program = player.rsplit('\\').next().unwrap_or(""); // a program without an id of its own gets its path, with a number for the folder it is in
    let window = windows.iter().map(|w| split(w)).find(|w| w.0 == player).map(|w| w.1);
    all.iter().find(|v| {
        let (id, exe) = split(&v.app);
        let file = exe.rsplit('\\').next().unwrap_or("");
        let stem = file.strip_suffix(".exe").unwrap_or(file);
        // Chrome adds its profile: "Chrome.UserData.Profile1".
        id == player || !file.is_empty() && (file == program || program.split('.').next() == Some(stem) || window.as_ref() == Some(&exe))
    })
}
fn key(app: &str) -> isize { use std::hash::*; let mut h = DefaultHasher::new(); app.hash(&mut h); (h.finish() >> 4) as isize }

fn sessions(devices: &IMMDeviceEnumerator) -> Result<Vec<(String, ISimpleAudioVolume)>> {
    unsafe {
        let (mut v, outputs) = (vec![], devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?);
        for i in 0..outputs.GetCount()? {
            // One output that is just going away must not hide the others.
            let Ok(all) = outputs.Item(i).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for n in 0..all.GetCount().unwrap_or(0) {
                let Ok(s) = all.GetSession(n).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                if s.GetState().is_ok_and(|s| s == AudioSessionStateExpired) { continue }
                let app = if s.IsSystemSoundsSession() == S_OK { String::new() } else { match s.GetProcessId().ok().and_then(app) { Some(a) => a, None => continue } };
                if let Ok(volume) = s.cast() { v.push((app, volume)); }
            }
        }
        Ok(v)
    }
}
/// The app a process belongs to, or None when it has just ended.
fn app(mut pid: u32) -> Option<String> {
    let mut exe = crate::shell::program_of(pid);
    // Teams, WhatsApp and others play through a helper that they all share, so ask who started it.
    for _ in 0..4 {
        if !exe.to_lowercase().ends_with("\\msedgewebview2.exe") { break }
        let Some(p) = parent(pid) else { break };
        let up = crate::shell::program_of(p);
        if up.is_empty() { break }
        (pid, exe) = (p, up);
    }
    let mut id = String::new();
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let (mut b, mut n) = ([0u16; 260], 260);
            if GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))) == ERROR_SUCCESS { id = String::from_utf16_lossy(&b[..(n as usize).saturating_sub(1)]); }
            let _ = CloseHandle(p);
        }
    }
    (!exe.is_empty()).then(|| format!("{id}|{exe}"))
}
fn parent(pid: u32) -> Option<u32> {
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let (mut more, mut hit) = (Process32FirstW(all, &mut e).is_ok(), None);
        while more && hit.is_none() { if e.th32ProcessID == pid { hit = Some(e.th32ParentProcessID); } more = Process32NextW(all, &mut e).is_ok(); }
        let _ = CloseHandle(all);
        hit
    }
}
/// A program's own description, such as "Google Chrome" for chrome.exe. Store apps have a name in the Start menu.
pub fn name(app: &str) -> String {
    let Some((id, exe)) = app.split_once('|') else { return t("System sounds").into() };
    let said = || -> Result<String> { unsafe {
        let p = SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(exe), None)?.GetString(&PKEY_FileDescription)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s?)
    } };
    if id.is_empty() { if let Some(s) = said().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) { return s } }
    crate::spaces::name(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn finds_the_player() {
        let v = |app: &str| Voice { key: key(app), app: app.into(), name: String::new(), volume: 1., muted: false };
        let all = [v(""), v(r"|C:\a\Chrome.exe"), v(r"|C:\s\Spotify.exe"), v(r"Zune_8!Music|C:\z\Media.exe"), v(r"|C:\f\firefox.exe")];
        let at = |p: &str| of_player(&all, p, &[r"308046B|C:\f\firefox.exe"]).map(|f| all.iter().position(|a| a == f).unwrap());
        assert_eq!(["Chrome", "Chrome.UserData.Profile1", "Spotify.exe", "zune_8!Music", "308046B", "vlc.exe", "", r"{6D809377}\s\Spotify.exe"].map(at), [Some(1), Some(1), Some(2), Some(3), Some(4), None, None, Some(2)]);
    }
    /// Sets every app to the level it already has, so nothing is heard to change. cargo test mixer_of -- --ignored --nocapture
    #[test] #[ignore] fn mixer_of_this_pc() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let d: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap() };
        let mut m = Mixer::default();
        let t = std::time::Instant::now();
        m.read(&d);
        let first = t.elapsed();
        m.read(&d);
        println!("{first:?} the first time, {:?} after", t.elapsed() - first);
        let before = m.voices();
        for v in &before { println!("{:3.0}% {} {} ({})", v.volume * 100., if v.muted { "muted" } else { "" }, v.name, v.app); if v.volume > 0. && !v.muted && m.all.iter().any(|a| a.0.key == v.key && a.1.len() == 1) { m.level(v.key, v.volume); } }
        assert!(!before.is_empty());
        assert_eq!(before, m.voices());
    }
}
