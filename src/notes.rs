//! Notifications from other apps, and the login codes inside them. Nothing is stored or sent anywhere: what was there
//! before the bar started is read again from Windows, and what Windows drops is dropped here.
//! Windows lets a listener see only the words of a notification, so there is no way to press its buttons or to answer it.
use std::sync::{Arc, Mutex};
use windows::{core::*, UI::Notifications::{Management::*, *}, Win32::{Foundation::*, System::{Com::*, Registry::*}, UI::WindowsAndMessaging::PostMessageW}};

/// `window` is where a click goes, or 0. `sign` is drawn in front, or a bell when it is empty.
/// `id` is Windows' number for it, or 0 when it is our own. `app` is who sent it, and `old` ones were there before the bar.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Note { pub title: String, pub body: String, pub code: Option<String>, pub window: isize, pub sign: &'static str, pub id: u32, pub app: String, pub old: bool,
    /// Earbuds get a card of their own, with how full they are.
    pub buds: bool, pub battery: Option<u8>, pub each: crate::airpods::Each }
pub type Inbox = Arc<Mutex<Vec<Note>>>;
/// Numbers of those that Windows no longer has.
pub static GONE: Mutex<Vec<u32>> = Mutex::new(vec![]);

/// Takes one away from Windows too, or all of them.
pub fn dismiss(id: Option<u32>) {
    if crate::BESIDE.load(std::sync::atomic::Ordering::SeqCst) { return } // a bar under test must not touch real messages
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let _ = UserNotificationListener::Current().and_then(|l| match id { Some(id) => l.RemoveNotification(id), None => l.ClearNotifications() });
    });
}

const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
/// Turns off the banner and the sound that Windows itself has for an app, as its own Settings do, and gives back what was there. The message still reaches the list.
pub fn still(app: &str) -> (Option<u32>, Option<String>) {
    let at = HSTRING::from(format!("{APPS}\\{app}"));
    let (mut banner, mut n, mut sound, mut m) = (0u32, 4u32, [0u16; 512], 1024u32);
    unsafe {
        let was = (RegGetValueW(HKEY_CURRENT_USER, &at, w!("ShowBanner"), RRF_RT_REG_DWORD, None, Some(&mut banner as *mut _ as _), Some(&mut n)).is_ok().then_some(banner),
            RegGetValueW(HKEY_CURRENT_USER, &at, w!("SoundFile"), RRF_RT_REG_SZ, None, Some(sound.as_mut_ptr() as _), Some(&mut m)).is_ok().then(|| String::from_utf16_lossy(&sound[..(m as usize / 2).saturating_sub(1)])));
        put(&at, (Some(0), Some("")));
        was
    }
}
/// Gives Windows back what `still` found.
pub fn speak(app: &str, was: &(Option<u32>, Option<String>)) { unsafe { put(&HSTRING::from(format!("{APPS}\\{app}")), (was.0, was.1.as_deref())) } }
unsafe fn put(at: &HSTRING, (banner, sound): (Option<u32>, Option<&str>)) {
    if crate::BESIDE.load(std::sync::atomic::Ordering::SeqCst) { return } // a bar under test leaves Windows alone
    match banner { Some(b) => { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, at, w!("ShowBanner"), REG_DWORD.0, Some(&b as *const _ as _), 4); } None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, at, w!("ShowBanner")); } }
    match sound { Some(s) => { let s = HSTRING::from(s); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, at, w!("SoundFile"), REG_SZ.0, Some(s.as_ptr() as _), (s.len() as u32 + 1) * 2); } None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, at, w!("SoundFile")); } }
}

/// New notes land in the inbox, then `msg` is posted. Needs the app to be registered with Windows (see package\register.ps1).
pub fn start(hub: HWND, msg: u32) -> Inbox {
    let inbox: Inbox = Default::default();
    let (out, to) = (inbox.clone(), hub.0 as usize);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let _ = listen(&out, || unsafe { let _ = PostMessageW(Some(HWND(to as _)), msg, WPARAM(0), LPARAM(0)); });
    });
    inbox
}
fn listen(out: &Inbox, changed: impl Fn()) -> Result<()> {
    let l = UserNotificationListener::Current()?;
    if l.RequestAccessAsync()?.join()? != UserNotificationListenerAccessStatus::Allowed { return Ok(()) }
    // Looked at every two seconds. Windows can also tell when one arrives, but on a clean Windows (seen in Windows Sandbox) asking for that
    // crashes its notification service, and after a few times no app can show notifications until the next sign-in.
    let mut had: Option<Vec<u32>> = None;
    loop {
        if let Ok(all) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|o| o.join()) {
            let mut all: Vec<(u32, UserNotification)> = all.into_iter().filter_map(|n| Some((n.Id().ok()?, n))).collect();
            all.sort_by_key(|n| n.1.CreationTime().map_or(0, |t| t.UniversalTime));
            let ids: Vec<u32> = all.iter().map(|n| n.0).collect();
            if had.as_ref() != Some(&ids) {
                let (first, before) = (had.is_none(), had.unwrap_or_default());
                GONE.lock().unwrap().extend(before.iter().filter(|i| !ids.contains(i)));
                out.lock().unwrap().extend(all.iter().filter(|n| !before.contains(&n.0)).filter_map(|n| Some(Note { old: first, ..read(&n.1).ok()? })));
                had = Some(ids);
                changed();
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
fn read(n: &UserNotification) -> Result<Note> {
    let text = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let mut lines = text.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    let title = lines.next().unwrap_or_default();
    let body = lines.collect::<Vec<_>>().join(" ");
    let code = code(&format!("{title} {body}"));
    let app = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|a| a.to_string()).unwrap_or_default();
    Ok(Note { title, body, code, app, id: n.Id()?, ..Default::default() })
}

/// Finds a 4 to 8 digit code in text that talks about one. "123 456" and "123-456" count as one code.
pub fn code(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    // shortcut: English, French, Spanish, German, Italian, Portuguese and Chinese words; add more as people ask.
    let word = ["\u{9A8C}\u{8BC1}\u{7801}", "\u{6821}\u{9A8C}\u{7801}", "\u{52A8}\u{6001}\u{7801}", "code", "otp", "passcode", "verification", "vérification", "código", "codice", "one-time", "2fa"].iter().filter_map(|w| low.find(w)).min()?;
    let c: Vec<char> = low.chars().collect();
    let word = low[..word].chars().count();
    let (mut i, mut best) = (0, None::<(usize, String)>);
    while i < c.len() {
        if !c[i].is_ascii_digit() { i += 1; continue }
        let from = i;
        let run = |mut j: usize| { while j < c.len() && c[j].is_ascii_digit() { j += 1 } j };
        let mut to = run(i);
        // Two halves of three digits.
        if to - from == 3 && c.get(to).is_some_and(|x| matches!(x, ' ' | '-')) && run(to + 1) == to + 4 { to += 4; }
        i = to;
        let before = from.checked_sub(1).map(|b| c[b]);
        let money = |x: Option<&char>| x.is_some_and(|x| "$€£%".contains(*x));
        let part = |a: Option<&char>, b: Option<&char>| a.is_some_and(|x| matches!(x, '.' | ',' | ':' | '/')) && b.is_some_and(|x| x.is_ascii_digit());
        let glued = before.is_some_and(char::is_alphabetic) || c.get(to).is_some_and(|x| x.is_alphabetic());
        if glued || money(before.as_ref()) || money(c.get(to)) || (c.get(to) == Some(&' ') && money(c.get(to + 1))) || part(c.get(to), c.get(to + 1)) || part(before.as_ref(), from.checked_sub(2).and_then(|b| c.get(b))) { continue }
        let digits: String = c[from..to].iter().filter(|x| x.is_ascii_digit()).collect();
        // The number closest to the word "code" wins over order numbers and dates.
        if (4..=8).contains(&digits.len()) && best.as_ref().is_none_or(|b| from.abs_diff(word) < b.0) { best = Some((from.abs_diff(word), digits)); }
    }
    best.map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Sends one notification of its own, reads it back and takes it away again. The others stay. cargo test one_of_our_own -- --ignored --nocapture
    #[test] #[ignore] fn one_of_our_own() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let l = UserNotificationListener::Current().unwrap();
        let all = || -> Vec<Note> { l.GetNotificationsAsync(NotificationKinds::Toast).unwrap().join().unwrap().into_iter().filter_map(|n| read(&n).ok()).collect() };
        let ours = |n: &&Note| n.title == "Gumdrop test";
        let others = all().len();
        std::process::Command::new("powershell").args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "tests/toast.ps1"]).status().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        let n = all().iter().find(ours).cloned().expect("Windows shows it to us");
        println!("from {}, {} others", n.app, others);
        dismiss(Some(n.id));
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!((all().iter().filter(ours).count(), all().len()), (0, others));
    }
    #[test] fn codes() {
        for (t, c) in [("Your login code is 482913.", "482913"), ("G-482913 is your Google verification code.", "482913"), ("482 913 est votre code de vérification", "482913"),
            ("Use 123-456 as your one-time password", "123456"), ("Order 20261225 confirmed? Your code: 7741", "7741"), ("Su código es 5521", "5521"), ("您的验证码是 482913，请勿告诉他人", "482913")] {
            assert_eq!(code(t).as_deref(), Some(c), "{t}");
        }
        for t in ["Lunch at 1230?", "Use code SAVE20 for $4000 off", "Code review at 14:30", "The code costs 1299 €", "Your code expires in 10 minutes", "Zip code changed", "Version 10.2045 of Code"] { assert_eq!(code(t), None, "{t}"); }
    }
}
