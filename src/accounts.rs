//! Stripe and Linear, with a key that everyone makes for themselves. Windows keeps it in its Credential Manager: it is never drawn, never in the settings file and only sent to the service it is for.
use crate::{board::{self, Brief}, calendar, details::{Act, Details, Row}, facts, search::Action, store, words::*};
use windows::{core::*, Data::Json::*, Win32::Security::Credentials::*};

const LIST: usize = 7;
/// The readings here: the name, how its keys start, and the page to make one.
const ALL: [(&str, &[&str], &str); 2] = [
    // Only restricted ones. A whole secret key could move money, and a taskbar should not hold one.
    ("stripe", &["rk_live_", "rk_test_"], "https://dashboard.stripe.com/apikeys"),
    ("linear", &["lin_api_"], "https://linear.app/settings/account/security"),
];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble { NoKey, Refused, Offline }
type Answer<T> = std::result::Result<T, Trouble>;
/// Money in the smallest unit of a currency. `today` is what was paid since midnight, how many payments, and whether there were more than were counted. None for what the key may not read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stripe { today: Option<(Vec<(String, i64)>, usize, bool)>, ready: Option<Vec<(String, i64)>>, coming: Vec<(String, i64)>, test: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Issue { id: String, title: String, link: String, state: String, urgent: bool, due: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Linear { issues: Vec<Issue>, more: bool }

// ---- The keys ----

/// The bar of a test has keys of its own, so it never touches real ones.
fn place(name: &str) -> HSTRING { HSTRING::from(format!("Gumdrop{}/{name}", if std::env::var_os("GUMDROP_HOME").is_none() { "" } else { " test" })) }
pub fn key(name: &str) -> Option<String> {
    let mut c = std::ptr::null_mut();
    unsafe {
        CredReadW(&place(name), CRED_TYPE_GENERIC, None, &mut c).ok()?;
        let k = String::from_utf8(std::slice::from_raw_parts((*c).CredentialBlob, (*c).CredentialBlobSize as usize).to_vec()).ok();
        CredFree(c as _);
        k
    }
}
/// False when it is not a key for this service.
pub fn keep(name: &str, typed: &str) -> bool {
    let k = typed.trim();
    if whose(k) != Some(name) { return false }
    let (mut at, mut b): (Vec<u16>, _) = (place(name).iter().copied().chain([0]).collect(), k.as_bytes().to_vec());
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(at.as_mut_ptr()), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default() };
    unsafe { CredWriteW(&c, 0).is_ok() }
}
pub fn forget(name: &str) { unsafe { let _ = CredDeleteW(&place(name), CRED_TYPE_GENERIC, None); } }
/// The service that a text is a key for. The history of copies leaves such a text out.
pub fn whose(t: &str) -> Option<&'static str> {
    let t = t.trim();
    if t.len() > 300 || !t.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') { return None }
    ALL.iter().find(|a| a.1.iter().any(|s| t.strip_prefix(s).is_some_and(|k| k.len() >= 8))).map(|a| a.0)
}

// ---- What they say ----

fn ask(url: &str, key: &str, body: Option<&str>) -> Answer<(u32, JsonObject)> {
    // Stripe wants "Bearer" before the key, and Linear wants the key alone.
    let head = if body.is_some() { format!("Authorization: {key}\r\nContent-Type: application/json") } else { format!("Authorization: Bearer {key}") };
    let (status, all) = board::send(url, Some(&head), body).map_err(|_| Trouble::Offline)?;
    if status == 401 { return Err(Trouble::Refused) }
    // Whatever went wrong there, it says so as JSON too.
    Ok((status, JsonObject::Parse(&String::from_utf8_lossy(&all).as_ref().into()).map_err(|_| Trouble::Offline)?))
}
/// None when the key may not read this.
fn stripe_page(path: &str, key: &str) -> Answer<Option<JsonObject>> {
    match ask(&format!("https://api.stripe.com/v1/{path}"), key, None)? { (200, o) => Ok(Some(o)), (403, _) => Ok(None), _ => Err(Trouble::Offline) }
}
pub fn stripe() -> Answer<Stripe> {
    let k = key("stripe").ok_or(Trouble::NoKey)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let midnight = now / 60 * 60 - calendar::now().rem_euclid(calendar::DAY) * 60;
    let mut s = Stripe { test: k.starts_with("rk_test_"), ..Default::default() };
    if let Some(o) = stripe_page("balance", &k)? { (s.ready, s.coming) = (Some(sums(&o, "available")), sums(&o, "pending")); }
    let (mut all, mut last, mut more) = (vec![], String::new(), true);
    // shortcut: the first thousand payments of a day, count further when someone sells more
    for _ in 0..10 {
        let Some(o) = stripe_page(&format!("charges?limit=100&created%5Bgte%5D={midnight}{last}"), &k)? else { return if s.ready.is_none() { Err(Trouble::Refused) } else { Ok(s) } };
        let page = store::objects(&o, "data");
        last = page.last().map_or(String::new(), |c| format!("&starting_after={}", store::text(c, "id")));
        all.extend(page);
        more = o.GetNamedBoolean(h!("has_more")).unwrap_or(false);
        if !more || last.is_empty() { break }
    }
    let (sum, n) = paid(&all);
    s.today = Some((sum, n, more));
    Ok(s)
}
fn sums(o: &JsonObject, k: &str) -> Vec<(String, i64)> { store::objects(o, k).iter().map(|m| (store::text(m, "currency"), store::number(m, "amount") as i64)).collect() }
/// What came in, without what went back. A card that is only held has not paid yet.
fn paid(all: &[JsonObject]) -> (Vec<(String, i64)>, usize) {
    let (mut sum, mut n): (Vec<(String, i64)>, _) = (vec![], 0);
    for c in all.iter().filter(|c| store::text(c, "status") == "succeeded" && c.GetNamedBoolean(h!("captured")).unwrap_or(false)) {
        let (cur, much) = (store::text(c, "currency"), (store::number(c, "amount") - store::number(c, "amount_refunded")) as i64);
        n += 1;
        match sum.iter_mut().find(|s| s.0 == cur) { Some(s) => s.1 += much, None => sum.push((cur, much)) }
    }
    sum.sort_by_key(|s| std::cmp::Reverse(s.1));
    (sum, n)
}
/// Stripe counts in the smallest coin, and not every currency has a hundred of them. The krona of Iceland and the shilling of Uganda have none, but Stripe counts them as if.
fn money((cur, n): &(String, i64)) -> String {
    let coins = match cur.as_str() { "bif" | "clp" | "djf" | "gnf" | "jpy" | "kmf" | "krw" | "mga" | "pyg" | "rwf" | "vnd" | "vuv" | "xaf" | "xof" | "xpf" => 0, "bhd" | "jod" | "kwd" | "omr" | "tnd" => 3, _ => 2 };
    format!("{:.coins$} {}", *n as f64 / 10f64.powi(coins as i32), cur.to_uppercase())
}
fn several(v: &[(String, i64)]) -> String { if v.is_empty() { "0".into() } else { v.iter().take(3).map(money).collect::<Vec<_>>().join(", ") } }

pub fn linear() -> Answer<Linear> {
    let k = key("linear").ok_or(Trouble::NoKey)?;
    const ASK: &str = r#"{"query":"{ viewer { assignedIssues(first: 50, filter: { state: { type: { nin: [\"completed\", \"canceled\", \"duplicate\"] } } }) { nodes { identifier title url priority dueDate state { name } } pageInfo { hasNextPage } } } }"}"#;
    let (status, o) = ask("https://api.linear.app/graphql", &k, Some(ASK))?;
    if status != 200 { return Err(if status == 403 { Trouble::Refused } else { Trouble::Offline }) }
    issues(&o).ok_or(Trouble::Offline)
}
/// The urgent ones first, and those without a priority last.
fn issues(o: &JsonObject) -> Option<Linear> {
    let all = o.GetNamedObject(h!("data")).ok()?.GetNamedObject(h!("viewer")).ok()?.GetNamedObject(h!("assignedIssues")).ok()?;
    let mut v: Vec<_> = store::objects(&all, "nodes").iter().filter_map(|i| {
        let rank = store::number(i, "priority") as u32;
        Some((if rank == 0 { 9 } else { rank }, Issue { id: store::text(i, "identifier"), title: store::text(i, "title"), link: facts::page(store::text(i, "url"))?, state: i.GetNamedObject(h!("state")).map(|s| store::text(&s, "name")).unwrap_or_default(), urgent: rank == 1, due: store::text(i, "dueDate") }))
    }).collect();
    v.sort_by_key(|i| i.0);
    Some(Linear { issues: v.into_iter().map(|i| i.1).collect(), more: all.GetNamedObject(h!("pageInfo")).and_then(|p| p.GetNamedBoolean(h!("hasNextPage"))).unwrap_or(false) })
}

// ---- What the bar shows ----

fn say(text: impl Into<String>, more: impl Into<String>) -> Brief { Brief { text: text.into(), more: more.into(), ..Default::default() } }
fn trouble(e: Trouble) -> Brief { say("\u{2014}", match e { Trouble::NoKey => t("Click to add your key"), Trouble::Refused => t("The key was refused"), Trouble::Offline => t("No answer") }) }
fn payments(n: usize, more: bool) -> String { f("{} payments today", &[&format!("{n}{}", if more { "+" } else { "" })]) }

impl Stripe {
    fn brief(&self) -> Brief {
        match (&self.today, &self.ready) { (Some((sum, n, more)), _) => say(sum.first().map_or("0".into(), money), payments(*n, *more)), (_, Some(v)) => say(v.first().map_or("0".into(), money), t("Balance")), _ => trouble(Trouble::Refused) }
    }
    fn details(&self, d: Details) -> Details {
        let no = || t("The key may not read this").to_string();
        let mut rows = vec![match &self.today { Some((sum, n, more)) => Row { note: payments(*n, *more), ..Row::new(t("Today"), several(sum)) }, None => Row { note: no(), ..Row::new(t("Today"), "\u{2014}") } }];
        match &self.ready { Some(v) => { rows.push(Row::new(t("Balance"), several(v))); rows.push(Row::new(t("On its way"), several(&self.coming))); } None => rows.push(Row { note: no(), ..Row::new(t("Balance"), "\u{2014}") }) }
        rows.push(Row { act: Some(Act::Run(Action::Open("https://dashboard.stripe.com/".into()))), ..Row::new(t("Open Stripe"), "\u{203A}") });
        Details { big: String::new(), note: if self.test { t("A test key, so none of this is real money").into() } else { String::new() }, rows, ..d }
    }
}
impl Linear {
    fn brief(&self) -> Brief { say(format!("{}{}", self.issues.len(), if self.more { "+" } else { "" }), t("Open issues for you")) }
    fn details(&self, d: Details) -> Details {
        let row = |i: &Issue| {
            let mut note = vec![i.id.clone(), i.state.clone()];
            if i.urgent { note.push(t("Urgent").into()); }
            if let Some(day) = facts::day(&i.due) { note.push(f("due {}", &[&facts::long_date(day)])); }
            Row { act: Some(Act::Run(Action::Open(i.link.clone()))), note: note.join("  \u{2022}  "), ..Row::new(i.title.clone(), "") }
        };
        Details { big: String::new(), note: if self.issues.is_empty() { t("No open issues").into() } else { String::new() }, rows: self.issues.iter().take(LIST).map(row).collect(), ..d }
    }
}
/// What stands in the bar for one of these.
pub fn brief(name: &str, s: &Option<Answer<Stripe>>, l: &Option<Answer<Linear>>) -> Brief {
    match (name, s, l) { ("stripe", Some(Ok(s)), _) => s.brief(), ("linear", _, Some(Ok(l))) => l.brief(), ("stripe", Some(Err(e)), _) | ("linear", _, Some(Err(e))) => trouble(*e), _ => say("\u{2026}", "") }
}
/// Its card. Without a key that works it tells how to get one.
pub fn details(name: &str, d: Details, s: &Option<Answer<Stripe>>, l: &Option<Answer<Linear>>) -> Details {
    let Some((own, _, page)) = ALL.iter().find(|a| a.0 == name) else { return d };
    let mut d = match (name, s, l) {
        ("stripe", Some(Ok(s)), _) => s.details(d), ("linear", _, Some(Ok(l))) => l.details(d),
        ("stripe", Some(Err(e)), _) | ("linear", _, Some(Err(e))) if *e != Trouble::Offline => Details { big: String::new(), note: if *e == Trouble::NoKey { t("It needs a key that you make yourself") } else { t("The key was refused") }.into(), rows: vec![
            Row { note: if name == "stripe" { t("With Read for Balance and Charges") } else { t("With only Read allowed") }.into(), act: Some(Act::Run(Action::Open(page.to_string()))), ..Row::new(t("1. Make a key"), "\u{203A}") },
            Row { note: t("Windows keeps it safe, and it is never shown").into(), act: Some(Act::Key(own)), ..Row::new(t("2. Copy it, then click here"), "") }], ..d },
        _ => d,
    };
    if !matches!((name, s, l), ("stripe", None | Some(Err(Trouble::NoKey)), _) | ("linear", _, None | Some(Err(Trouble::NoKey)))) { d.rows.push(Row { act: Some(Act::Forget(own)), ..Row::new(t("Forget the key"), "") }); }
    d
}
/// The last figures stay while there is no answer. False asks again soon.
pub fn put<T>(old: &mut Option<Answer<T>>, new: Answer<T>) -> bool {
    let ok = !matches!(new, Err(Trouble::Offline));
    if ok || !matches!(old, Some(Ok(_))) { *old = Some(new); }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    fn json(t: &str) -> JsonObject { JsonObject::Parse(&t.into()).unwrap() }
    #[test] fn keys() {
        assert_eq!(["rk_live_51Habcdefgh", " rk_test_abcdefgh\r\n", "lin_api_abcdefgh12", "sk_live_abcdefghijk", "rk_live_", "rk_live_abc defghijk", "hello"].map(whose), [Some("stripe"), Some("stripe"), Some("linear"), None, None, None, None]);
        assert!(!keep("stripe", "sk_live_abcdefghijk") && !keep("linear", "rk_live_51Habcdefgh"));
    }
    #[test] fn coins() {
        assert_eq!([("usd", 1099), ("jpy", 1099), ("kwd", 1099), ("isk", 500), ("eur", -250)].map(|(c, n)| money(&(c.into(), n))), ["10.99 USD", "1099 JPY", "1.099 KWD", "5.00 ISK", "-2.50 EUR"]);
    }
    // The answers as the two services describe them.
    #[test] fn reads_stripe() {
        let b = json(r#"{"object":"balance","available":[{"amount":666670,"currency":"usd","source_types":{"card":666670}}],"livemode":false,"pending":[{"amount":61414,"currency":"usd"}]}"#);
        assert_eq!((sums(&b, "available"), sums(&b, "pending")), (vec![("usd".into(), 666670)], vec![("usd".into(), 61414)]));
        let c = json(r#"{"data":[{"amount":2000,"amount_refunded":500,"currency":"usd","status":"succeeded","captured":true},{"amount":900,"amount_refunded":0,"currency":"usd","status":"failed","captured":false},{"amount":700,"amount_refunded":0,"currency":"usd","status":"succeeded","captured":false},{"amount":9000,"amount_refunded":0,"currency":"eur","status":"succeeded","captured":true}]}"#);
        assert_eq!(paid(&store::objects(&c, "data")), (vec![("eur".into(), 9000), ("usd".into(), 1500)], 2));
    }
    #[test] fn reads_linear() {
        let l = issues(&json(r#"{"data":{"viewer":{"assignedIssues":{"nodes":[{"identifier":"A-1","title":"Later","url":"https://linear.app/a/1","priority":0,"dueDate":null,"state":{"name":"Backlog"}},{"identifier":"A-2","title":"Now","url":"https://linear.app/a/2","priority":1,"dueDate":"2027-01-03","state":{"name":"In Progress"}},{"identifier":"A-3","title":"x","url":"file:///c:/x","priority":2,"state":{"name":"Todo"}}],"pageInfo":{"hasNextPage":true}}}}}"#)).unwrap();
        assert_eq!((l.issues.iter().map(|i| (i.id.as_str(), i.urgent, i.due.as_str())).collect::<Vec<_>>(), l.more), (vec![("A-2", true, "2027-01-03"), ("A-1", false, "")], true));
        assert!(issues(&json(r#"{"data":null,"errors":[{"message":"x"}]}"#)).is_none());
    }
    #[test] fn figures_stay_when_the_web_is_gone() {
        let mut o = Some(Ok(1));
        assert!(!put(&mut o, Err(Trouble::Offline)) && o == Some(Ok(1)));
        assert!(put(&mut o, Err(Trouble::Refused)) && o == Some(Err(Trouble::Refused)));
    }
    /// Windows' own store, in the place for tests, and both services with a key that nobody has.
    #[test] #[ignore] fn a_key_nobody_has() {
        std::env::set_var("GUMDROP_HOME", std::env::temp_dir());
        assert!(keep("stripe", " rk_test_notarealkey ") && keep("linear", "lin_api_notarealkey"));
        assert_eq!((key("stripe").as_deref(), stripe(), linear()), (Some("rk_test_notarealkey"), Err(Trouble::Refused), Err(Trouble::Refused)));
        forget("stripe"); forget("linear");
        assert_eq!((key("linear"), stripe(), linear()), (None, Err(Trouble::NoKey), Err(Trouble::NoKey)));
    }
}
