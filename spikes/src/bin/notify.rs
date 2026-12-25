//! Spike: read notifications and find a login code. Prints counts only, never other apps' text.
//! notify.exe           status, then try to read our own test notification
//! notify.exe ask       first ask Windows for permission
use windows::{core::*, Data::Xml::Dom::XmlDocument, UI::Notifications::{Management::*, *}, Win32::{Foundation::*, Storage::Packaging::Appx::GetCurrentPackageFullName}};

/// First 4 to 8 digit run in text that talks about a code. shortcut: English words only, extend when messages move to the real app.
fn code(t: &str) -> Option<&str> {
    let low = t.to_lowercase();
    if !["code", "otp", "verification", "passcode"].iter().any(|w| low.contains(w)) { return None }
    t.split(|c: char| !c.is_ascii_digit()).find(|s| (4..=8).contains(&s.len()))
}

fn main() -> Result<()> {
    assert_eq!(code("Your login code is 482913."), Some("482913"));
    assert_eq!(code("Lunch at 1230?"), None);
    assert_eq!(code("Use code AB for 20% off"), None);

    let mut n = 0;
    println!("has package identity: {}", unsafe { GetCurrentPackageFullName(&mut n, None) } != APPMODEL_ERROR_NO_PACKAGE);
    let l = UserNotificationListener::Current()?;
    println!("access before: {:?}", l.GetAccessStatus());
    if std::env::args().nth(1).as_deref() == Some("ask") { println!("access after asking: {:?}", l.RequestAccessAsync()?.join()); }

    // Without a change event the real app would have to poll, which breaks the 0% idle target.
    let events = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let e = events.clone();
    let sub = l.NotificationChanged(&windows::Foundation::TypedEventHandler::new(move |_, _| { e.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Ok(()) }));
    println!("subscribe to changes: {:?}", sub.as_ref().map(|_| "ok"));

    let xml = XmlDocument::new()?;
    xml.LoadXml(h!("<toast><visual><binding template='ToastGeneric'><text>Taskbar spike</text><text>Your login code is 482913.</text></binding></visual><audio silent='true'/></toast>"))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    toast.SetTag(h!("spike"))?;
    // Borrow PowerShell's app id: an unpackaged test exe has none of its own.
    let app = h!("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe");
    ToastNotificationManager::CreateToastNotifierWithId(app)?.Show(&toast)?;
    std::thread::sleep(std::time::Duration::from_secs(2));

    println!("change events received: {}", events.load(std::sync::atomic::Ordering::SeqCst));
    let list = l.GetNotificationsAsync(NotificationKinds::Toast)?.join()?;
    println!("notifications readable: {}", list.Size()?);
    let mut found = false;
    for n in &list {
        let Ok(b) = n.Notification().and_then(|x| x.Visual()).and_then(|v| v.GetBinding(h!("ToastGeneric"))) else { continue };
        let text: Vec<String> = b.GetTextElements()?.into_iter().filter_map(|t| t.Text().ok()).map(|t| t.to_string()).collect();
        if text.first().map(String::as_str) == Some("Taskbar spike") { found = code(&text.join(" ")) == Some("482913"); }
    }
    ToastNotificationManager::History()?.RemoveGroupedTagWithId(h!("spike"), h!(""), app).ok();
    println!("{}", if found { "PASS" } else { "FAIL: could not read the test notification" });
    Ok(())
}
