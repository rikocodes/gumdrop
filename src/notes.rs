//! Notifications from other apps, and the login codes inside them. Nothing is stored or sent anywhere.
use std::sync::{mpsc::*, Arc, Mutex};
use windows::{core::*, Foundation::TypedEventHandler, UI::Notifications::{Management::*, *}, Win32::{Foundation::*, System::Com::*, UI::WindowsAndMessaging::PostMessageW}};

/// `window` is where a click goes, or 0. `sign` is drawn in front, or a bell when it is empty.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Note { pub title: String, pub body: String, pub code: Option<String>, pub window: isize, pub sign: &'static str }
pub type Inbox = Arc<Mutex<Vec<Note>>>;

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
    let (tx, rx) = channel();
    l.NotificationChanged(&TypedEventHandler::new(move |_, a: Ref<UserNotificationChangedEventArgs>| {
        if let Some(a) = a.as_ref() { if a.ChangeKind()? == UserNotificationChangedKind::Added { let _ = tx.send(a.UserNotificationId()?); } }
        Ok(())
    }))?;
    while let Ok(id) = rx.recv() {
        if let Ok(n) = l.GetNotification(id).and_then(|n| read(&n)) { out.lock().unwrap().push(n); changed(); }
    }
    Ok(())
}
fn read(n: &UserNotification) -> Result<Note> {
    let text = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?.GetTextElements()?;
    let mut lines = text.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string().split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty());
    let title = lines.next().unwrap_or_default();
    let body = lines.collect::<Vec<_>>().join(" ");
    let code = code(&format!("{title} {body}"));
    Ok(Note { title, body, code, ..Default::default() })
}

/// Finds a 4 to 8 digit code in text that talks about one. "123 456" and "123-456" count as one code.
pub fn code(text: &str) -> Option<String> {
    let low = text.to_lowercase();
    // shortcut: English, French, Spanish, German, Italian and Portuguese words; add more as people ask.
    let word = ["code", "otp", "passcode", "verification", "vérification", "código", "codice", "one-time", "2fa"].iter().filter_map(|w| low.find(w)).min()?;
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
    #[test] fn codes() {
        for (t, c) in [("Your login code is 482913.", "482913"), ("G-482913 is your Google verification code.", "482913"), ("482 913 est votre code de vérification", "482913"),
            ("Use 123-456 as your one-time password", "123456"), ("Order 20261225 confirmed? Your code: 7741", "7741"), ("Su código es 5521", "5521")] {
            assert_eq!(code(t).as_deref(), Some(c), "{t}");
        }
        for t in ["Lunch at 1230?", "Use code SAVE20 for $4000 off", "Code review at 14:30", "The code costs 1299 €", "Your code expires in 10 minutes", "Zip code changed", "Version 10.2045 of Code"] { assert_eq!(code(t), None, "{t}"); }
    }
}
