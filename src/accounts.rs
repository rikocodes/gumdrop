//! Accounts of other services, with a key that everyone makes for themselves. Windows keeps it in its Credential Manager: it is never drawn, never in the settings file and only sent to the service it is for.
use crate::{board::{self, Brief}, calendar::{self, civil, DAY}, details::{Act, Details, Row}, facts, github::count, mail, search::Action, store, words::*};
use std::collections::HashMap;
use windows::{core::*, Data::Json::*, Win32::Security::Credentials::*};

const LIST: usize = 7;
/// How many shares, channels and clubs one can follow.
pub const FOLLOWED: usize = 7;
/// Pages that are read of a long list.
const PAGES: u32 = 10;
/// `starts` is how its keys start. The ones that start with nothing special are known by their length instead, from `long.0` to `long.1`. `page` is where to make one, `rights` the least it needs, and `home` what opens from the card.
struct Service { name: &'static str, starts: &'static [&'static str], long: (usize, usize), page: &'static str, rights: &'static str, home: &'static str, ask: fn(&str, &[String]) -> Answer<Report> }
/// Where a service has keys that may only read, no other is taken: a taskbar should not hold one that can move money or delete a database.
const ALL: [Service; 15] = [
    Service { name: "gmail", starts: &[], long: (16, 16), page: "https://myaccount.google.com/apppasswords", rights: "It needs 2-Step Verification at Google", home: "https://mail.google.com/", ask: gmail },
    Service { name: "steam friends", starts: &[], long: (32, 32), page: "https://steamcommunity.com/dev/apikey", rights: "It asks for a domain, and localhost will do", home: "", ask: steam },
    Service { name: "football", starts: &[], long: (32, 32), page: "https://www.football-data.org/client/register", rights: "A free account at football-data.org has one", home: "", ask: football },
    Service { name: "stripe", starts: &["rk_live_", "rk_test_"], long: (0, 0), page: "https://dashboard.stripe.com/apikeys", rights: "With Read for Balance and Charges", home: "https://dashboard.stripe.com/", ask: stripe },
    Service { name: "polar", starts: &["polar_oat_"], long: (0, 0), page: "https://polar.sh/dashboard", rights: "In Settings of Polar, with only orders:read", home: "https://polar.sh/dashboard", ask: polar },
    Service { name: "paddle", starts: &["pdl_live_apikey_", "pdl_sdbx_apikey_"], long: (0, 0), page: "https://vendors.paddle.com/authentication-v2", rights: "With only Read for Metrics", home: "https://vendors.paddle.com/", ask: paddle },
    Service { name: "dodo payments", starts: &["dodo_live_", "dodo_test_"], long: (0, 0), page: "https://app.dodopayments.com/developer/api-keys", rights: "With only Read for Payments", home: "https://app.dodopayments.com/", ask: dodo },
    Service { name: "gumroad", starts: &[], long: (43, 64), page: "https://gumroad.com/settings/advanced", rights: "Add an application, then take a Read only token", home: "https://gumroad.com/dashboard/sales", ask: gumroad },
    Service { name: "stocks", starts: &[], long: (20, 40), page: "https://finnhub.io/dashboard", rights: "A free account at Finnhub has one", home: "", ask: stocks },
    Service { name: "plausible", starts: &[], long: (43, 128), page: "https://plausible.io/settings/api-keys", rights: "Of the kind Stats API", home: "https://plausible.io/sites", ask: plausible },
    Service { name: "dub", starts: &["dub_"], long: (0, 0), page: "https://app.dub.co/settings/tokens", rights: "With Read only", home: "https://app.dub.co/", ask: dub },
    Service { name: "linear", starts: &["lin_api_"], long: (0, 0), page: "https://linear.app/settings/account/security", rights: "With only Read allowed", home: "", ask: linear },
    Service { name: "github inbox", starts: &["ghp_"], long: (0, 0), page: "https://github.com/settings/tokens/new?scopes=notifications&description=Gumdrop", rights: "A classic one, with only notifications", home: "https://github.com/notifications", ask: inbox },
    Service { name: "supabase", starts: &["sbp_fc"], long: (0, 0), page: "https://supabase.com/dashboard/account/tokens", rights: "A scoped one, with Read only for Projects", home: "https://supabase.com/dashboard/projects", ask: supabase },
    Service { name: "youtube", starts: &["AIza"], long: (0, 0), page: "https://console.cloud.google.com/apis/credentials", rights: "An API key for only YouTube Data API v3", home: "https://studio.youtube.com/", ask: youtube },
];
/// The ones that `sales` adds up.
const SHOPS: [&str; 5] = ["stripe", "polar", "paddle", "dodo payments", "gumroad"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble { NoKey, Refused, Offline }
type Answer<T> = std::result::Result<T, Trouble>;
/// Amounts in the smallest unit of their currency.
type Money = Vec<(String, i64)>;
/// What was paid on a day: the day, the currency, how much, and how many payments.
type Sale = (i64, String, i64, usize);
/// What a service said, ready to show. A shop also says what it took today and in the last seven days.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report { text: String, more: String, note: String, past: Vec<f32>, under: Vec<String>, rows: Vec<Row>, today: Money, week: Money }
pub type Reports = HashMap<String, Answer<Report>>;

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
    let k = &if mail::password(typed) { typed.split_whitespace().collect() } else { typed.trim().to_string() };
    if !fits(name, k) { return false }
    let (mut at, mut b): (Vec<u16>, _) = (place(name).iter().copied().chain([0]).collect(), k.as_bytes().to_vec());
    let c = CREDENTIALW { Type: CRED_TYPE_GENERIC, TargetName: PWSTR(at.as_mut_ptr()), CredentialBlobSize: b.len() as u32, CredentialBlob: b.as_mut_ptr(), Persist: CRED_PERSIST_LOCAL_MACHINE, ..Default::default() };
    unsafe { CredWriteW(&c, 0).is_ok() }
}
pub fn forget(name: &str) { unsafe { let _ = CredDeleteW(&place(name), CRED_TYPE_GENERIC, None); } }
fn one(name: &str) -> Option<&'static Service> { ALL.iter().find(|s| s.name == name) }
pub fn known(name: &str) -> bool { name == "sales" || one(name).is_some() }
fn plain(t: &str) -> bool { t.len() <= 300 && t.bytes().all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)) }
/// The service that a text is a key for, as far as its start tells. The history of copies leaves such a text out.
pub fn whose(t: &str) -> Option<&'static str> {
    let t = t.trim();
    if mail::password(t) { return Some("gmail") }
    if !plain(t) { return None }
    ALL.iter().find(|a| a.starts.iter().any(|s| t.strip_prefix(s).is_some_and(|k| k.len() >= 8))).map(|a| a.name)
}
fn fits(name: &str, k: &str) -> bool { match whose(k) { Some(w) => w == name, None => plain(k) && one(name).is_some_and(|s| s.starts.is_empty() && (s.long.0..=s.long.1).contains(&k.len()) && (s.long.1 > 40 || k.bytes().all(|c| c.is_ascii_alphanumeric()))) } }

// ---- Asking ----

fn bearer(key: &str) -> String { format!("Authorization: Bearer {key}") }
fn call(url: &str, head: &str, body: Option<&str>) -> Answer<(u32, JsonValue)> {
    let head = if body.is_some() { format!("{head}\r\nContent-Type: application/json") } else { head.to_string() };
    let (status, all) = board::send(url, Some(&head), body).map_err(|_| Trouble::Offline)?;
    if status == 401 { return Err(Trouble::Refused) }
    // Whatever went wrong there, it says so as JSON too.
    Ok((status, JsonValue::Parse(&String::from_utf8_lossy(&all).as_ref().into()).map_err(|_| Trouble::Offline)?))
}
/// For where a key that may not read this is as good as a wrong one.
fn read(url: &str, head: &str, body: Option<&str>) -> Answer<JsonValue> { match call(url, head, body)? { (200, v) => Ok(v), (403, _) => Err(Trouble::Refused), _ => Err(Trouble::Offline) } }
fn object(v: JsonValue) -> Answer<JsonObject> { v.GetObject().map_err(|_| Trouble::Offline) }
fn array(v: JsonValue) -> Answer<Vec<JsonObject>> { Ok(v.GetArray().map_err(|_| Trouble::Offline)?.into_iter().filter_map(|v| v.GetObject().ok()).collect()) }
fn yes(o: &JsonObject, k: &str) -> bool { o.GetNamedBoolean(&k.into()).unwrap_or(false) }
fn under(o: &JsonObject, k: &str) -> JsonObject { o.GetNamedObject(&k.into()).or_else(|_| JsonObject::new()).expect("an empty object") }
/// Reads page after page. True with it when there were more than are counted.
// shortcut: the first ten pages of a week, count further when someone sells more
fn pages(mut page: impl FnMut(u32) -> Answer<(Vec<Sale>, bool)>) -> Answer<(Vec<Sale>, bool)> {
    let (mut all, mut more) = (vec![], true);
    for n in 0..PAGES { let (v, m) = page(n)?; all.extend(v); more = m; if !m { break } }
    Ok((all, more))
}
/// Minutes since 1970, in London and by the clock here.
fn utc() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 60) }
pub fn ahead() -> i64 { let d = calendar::now() - utc(); (d as f64 / 15.).round() as i64 * 15 } // the two are read one after the other
fn today() -> i64 { calendar::now().div_euclid(DAY) }
/// When the seven days that a shop shows began.
fn week_ago() -> i64 { (today() - 6) * DAY - ahead() }
fn date(day: i64) -> String { let (y, m, d) = civil(day); format!("{y}-{m:02}-{d:02}") }
fn stamp(at: i64) -> String { format!("{}T{:02}:{:02}:00Z", date(at.div_euclid(DAY)), at.rem_euclid(DAY) / 60, at.rem_euclid(60)) }
/// The day here of a time in London such as "2026-12-29T23:30:00Z".
fn day_of(o: &JsonObject, k: &str) -> Option<i64> { Some((board::moment(&store::text(o, k))? + ahead()).div_euclid(DAY)) }
fn whole(o: &JsonObject, k: &str) -> i64 { store::number(o, k) as i64 }

// ---- The shops ----

/// None when the key may not read this.
fn stripe_page(path: &str, key: &str) -> Answer<Option<JsonObject>> { match call(&format!("https://api.stripe.com/v1/{path}"), &bearer(key), None)? { (200, v) => Ok(Some(object(v)?)), (403, _) => Ok(None), _ => Err(Trouble::Offline) } }
fn stripe(k: &str, _: &[String]) -> Answer<Report> {
    let balance = stripe_page("balance", k)?;
    let (mut last, mut barred) = (String::new(), false);
    let got = pages(|_| {
        let Some(o) = stripe_page(&format!("charges?limit=100&created%5Bgte%5D={}{last}", week_ago() * 60), k)? else { barred = true; return Ok((vec![], false)) };
        let page = store::objects(&o, "data");
        last = page.last().map_or(String::new(), |c| format!("&starting_after={}", store::text(c, "id")));
        Ok((charges(&page), yes(&o, "has_more") && !last.is_empty()))
    })?;
    let no = |name: &str| Row { note: t("The key may not read this").into(), ..Row::new(name, "\u{2014}") };
    let mut r = if !barred { takings(today(), &got.0, got.1) } else {
        let Some(b) = &balance else { return Err(Trouble::Refused) };
        Report { text: sums(b, "available").first().map_or("0".into(), money), more: t("Balance").into(), rows: vec![no(t("Today"))], ..Default::default() }
    };
    match &balance { Some(b) => r.rows.extend([Row::new(t("Balance"), several(&sums(b, "available"))), Row::new(t("On its way"), several(&sums(b, "pending")))]), None => r.rows.push(no(t("Balance"))) }
    Ok(tested(r, k.starts_with("rk_test_")))
}
fn sums(o: &JsonObject, k: &str) -> Money { store::objects(o, k).iter().map(|m| (store::text(m, "currency"), whole(m, "amount"))).collect() }
/// What came in, without what went back. A card that is only held has not paid yet.
fn charges(all: &[JsonObject]) -> Vec<Sale> { all.iter().filter(|c| store::text(c, "status") == "succeeded" && yes(c, "captured")).map(|c| ((whole(c, "created") / 60 + ahead()).div_euclid(DAY), store::text(c, "currency"), whole(c, "amount") - whole(c, "amount_refunded"), 1)).collect() }

fn polar(k: &str, _: &[String]) -> Answer<Report> {
    let got = pages(|n| {
        let o = object(read(&format!("https://api.polar.sh/v1/orders/?limit=100&page={}&created_after={}", n + 1, stamp(week_ago())), &bearer(k), None)?)?;
        Ok((orders(&store::objects(&o, "items")), whole(&under(&o, "pagination"), "max_page") > n as i64 + 1))
    })?;
    Ok(takings(today(), &got.0, got.1))
}
/// Without the taxes, which Polar pays on.
fn orders(all: &[JsonObject]) -> Vec<Sale> { all.iter().filter(|o| ["paid", "partially_refunded"].contains(&store::text(o, "status").as_str())).filter_map(|o| Some((day_of(o, "created_at")?, store::text(o, "currency"), whole(o, "net_amount") - whole(o, "refunded_amount"), 1))).collect() }

/// Paddle adds up each day itself, so its key need not read who bought what. Its days are those of London.
fn paddle(k: &str, _: &[String]) -> Answer<Report> {
    let (sandbox, now) = (k.starts_with("pdl_sdbx_"), utc().div_euclid(DAY));
    let o = object(read(&format!("https://{}api.paddle.com/metrics/revenue?from={}&to={}", if sandbox { "sandbox-" } else { "" }, date(now - 6), date(now + 1)), &bearer(k), None)?)?;
    let mut r = takings(now, &revenue(&o), false);
    r.note = t("After taxes and fees, in the days of UTC").into();
    Ok(tested(r, sandbox))
}
fn revenue(o: &JsonObject) -> Vec<Sale> {
    let d = under(o, "data");
    store::objects(&d, "timeseries").iter().filter_map(|p| Some((board::moment(&store::text(p, "timestamp"))?.div_euclid(DAY), store::text(&d, "currency_code"), store::text(p, "amount").parse().ok()?, whole(p, "count") as usize))).collect()
}

fn dodo(k: &str, _: &[String]) -> Answer<Report> {
    let test = k.starts_with("dodo_test_");
    let got = pages(|n| {
        let all = store::objects(&object(read(&format!("https://{}.dodopayments.com/payments?status=succeeded&page_size=100&page_number={n}&created_at_gte={}", if test { "test" } else { "live" }, stamp(week_ago())), &bearer(k), None)?)?, "items");
        Ok((payments(&all), all.len() == 100))
    })?;
    Ok(tested(takings(today(), &got.0, got.1), test))
}
/// How much went back is not in the list, only whether all of it did.
fn payments(all: &[JsonObject]) -> Vec<Sale> { all.iter().filter(|p| store::text(p, "status") == "succeeded" && store::text(p, "refund_status") != "full").filter_map(|p| Some((day_of(p, "created_at")?, store::text(p, "currency"), whole(p, "total_amount"), 1))).collect() }

fn gumroad(k: &str, _: &[String]) -> Answer<Report> {
    let mut next = String::new();
    let got = pages(|_| {
        let o = object(read(&format!("https://api.gumroad.com/v2/sales?after={}{next}", date(today() - 8)), &bearer(k), None)?)?;
        let key = store::text(&o, "next_page_key");
        next = format!("&page_key={key}");
        Ok((sold(&store::objects(&o, "sales")), !key.is_empty() && plain(&key)))
    })?;
    Ok(takings(today(), &got.0, got.1))
}
/// Its `price` is in cents of a US dollar, whatever the buyer paid with.
fn sold(all: &[JsonObject]) -> Vec<Sale> { all.iter().filter(|s| !yes(s, "refunded") && !yes(s, "chargedback")).filter_map(|s| Some((day_of(s, "created_at")?, "usd".into(), whole(s, "price"), 1))).collect() }

fn add(sum: &mut Money, cur: &str, much: i64) { let cur = cur.to_lowercase(); match sum.iter_mut().find(|s| s.0 == cur) { Some(s) => s.1 += much, None => sum.push((cur, much)) } }
fn total<'a>(all: impl Iterator<Item = &'a Sale>) -> (Money, usize) {
    let (mut sum, mut n) = (vec![], 0);
    for s in all { add(&mut sum, &s.1, s.2); n += s.3; }
    sum.sort_by_key(|s| std::cmp::Reverse(s.1));
    (sum, n)
}
/// What a shop shows: today, the last seven days, and each of them as a bar in the currency that brings the most.
fn takings(today: i64, all: &[Sale], more: bool) -> Report {
    let ((day, n), (week, all_n)) = (total(all.iter().filter(|s| s.0 == today)), total(all.iter().filter(|s| (today - 6..=today).contains(&s.0))));
    let plus = |n: usize| format!("{n}{}", if more { "+" } else { "" });
    let main = week.first().map_or(String::new(), |w| w.0.clone());
    let days: Vec<i64> = (today - 6..=today).map(|d| all.iter().filter(|s| s.0 == d && s.1.eq_ignore_ascii_case(&main)).map(|s| s.2).sum()).collect();
    let most = days.iter().copied().max().unwrap_or(0).max(1) as f32;
    Report { text: day.first().map_or("0".into(), money), more: f("Payments today: {}", &[&n]), past: if all_n == 0 { vec![] } else { days.iter().map(|d| *d as f32 / most).collect() }, under: if all_n == 0 { vec![] } else { (today - 6..=today).map(|d| short_day(calendar::weekday(d) as usize)).collect() },
        rows: vec![Row { note: f("Payments: {}", &[&n]), ..Row::new(t("Today"), several(&day)) }, Row { note: f("Payments: {}", &[&plus(all_n)]), ..Row::new(t("Last 7 days"), several(&week)) }], today: day, week, ..Default::default() }
}
fn tested(r: Report, test: bool) -> Report { if test { Report { note: t("A test key, so none of this is real money").into(), ..r } } else { r } }
/// Stripe counts in the smallest coin, and not every currency has a hundred of them. The krona of Iceland and the shilling of Uganda have none, but Stripe counts them as if.
fn money((cur, n): &(String, i64)) -> String {
    let coins = match cur.as_str() { "bif" | "clp" | "djf" | "gnf" | "jpy" | "kmf" | "krw" | "mga" | "pyg" | "rwf" | "vnd" | "vuv" | "xaf" | "xof" | "xpf" => 0, "bhd" | "jod" | "kwd" | "omr" | "tnd" => 3, _ => 2 };
    format!("{:.coins$} {}", *n as f64 / 10f64.powi(coins as i32), cur.to_uppercase())
}
fn several(v: &[(String, i64)]) -> String { if v.is_empty() { "0".into() } else { v.iter().take(3).map(money).collect::<Vec<_>>().join(", ") } }

/// Every shop with a key, added up. Currencies stay apart, because what one is worth in another changes.
fn sales() -> Answer<Report> {
    let got: Vec<_> = SHOPS.iter().filter_map(|n| Some((*n, key(n)?))).map(|(n, k)| (n, one(n).map_or(Err(Trouble::NoKey), |s| (s.ask)(&k, &[])))).collect();
    if !got.is_empty() && got.iter().all(|g| g.1 == Err(Trouble::Offline)) { return Err(Trouble::Offline) }
    Ok(together(&got))
}
fn together(got: &[(&'static str, Answer<Report>)]) -> Report {
    let (mut day, mut week) = (vec![], vec![]);
    for r in got.iter().filter_map(|g| g.1.as_ref().ok()) { for (c, n) in &r.today { add(&mut day, c, *n); } for (c, n) in &r.week { add(&mut week, c, *n); } }
    for v in [&mut day, &mut week] { v.sort_by_key(|s| std::cmp::Reverse(s.1)); }
    let shops = got.iter().map(|(n, r)| match r { Ok(r) => Row { note: f("{} in 7 days", &[&several(&r.week)]), ..Row::new(t(board::label(n)), several(&r.today)) }, Err(e) => Row { note: said(*e).into(), ..Row::new(t(board::label(n)), "\u{2014}") } });
    let missing = SHOPS.iter().filter(|n| !got.iter().any(|g| g.0 == **n)).map(|n| Row { act: Some(Act::Run(Action::Bar(n))), ..Row::new(f("Add {}\u{2026}", &[&t(board::label(n))]), "") });
    let (some, heard) = (!got.is_empty(), got.iter().filter(|g| g.1.is_ok()).count());
    Report { text: if heard > 0 { day.first().map_or("0".into(), money) } else { "\u{2014}".into() }, more: if !some { t("Add a shop first") } else if heard < got.len() { t("Not every shop answered") } else { t("Sales today, of all your shops") }.into(), note: if some { String::new() } else { t("Each shop is a widget with a key of its own").into() },
        rows: (heard > 0).then(|| [Row::new(t("Today"), several(&day)), Row::new(t("Last 7 days"), several(&week))]).into_iter().flatten().chain(shops).chain(missing).collect(), today: day, week, ..Default::default() }
}

// ---- Shares and visitors ----

/// Nothing is followed yet, and this is how to.
fn follow(more: &str, start: &'static str) -> Report { Report { text: "\u{2014}".into(), more: more.into(), rows: vec![Row { act: Some(Act::Run(Action::Type(start))), ..Row::new(more, "") }], ..Default::default() } }
/// By Finnhub. A free key asks sixty times a minute, for shares in the United States.
fn stocks(k: &str, all: &[String]) -> Answer<Report> {
    if all.is_empty() { return Ok(follow(t("Type stock and a symbol in search"), "stock ")) }
    let mut v = vec![];
    // A symbol that its plan leaves out is refused as well, so that says nothing about the key.
    for s in all { v.push((s.clone(), match call(&format!("https://finnhub.io/api/v1/quote?symbol={s}"), &format!("X-Finnhub-Token: {k}"), None)? { (200, o) => quote(&object(o)?), (403, _) => None, _ => return Err(Trouble::Offline) })); }
    let row = |(s, q): &(String, Option<(f64, f64)>)| match q { Some((now, up)) => Row { note: f("{} today", &[&change(*up)]), ..Row::new(s.clone(), format!("{now:.2}")) }, None => Row { note: t("Not among the shares of a free key").into(), ..Row::new(s.clone(), "\u{2014}") } };
    let (first, up) = match &v[0] { (s, Some((now, up))) => (format!("{s} {now:.2}"), change(*up)), (s, None) => (format!("{s} \u{2014}"), String::new()) };
    Ok(Report { text: first, more: up, note: t("By Finnhub, for your own use").into(), rows: v.iter().map(row).chain([Row { act: Some(Act::Run(Action::Type("stock "))), ..Row::new(t("Add or remove one\u{2026}"), "") }]).collect(), ..Default::default() })
}
/// The price and the change since yesterday in percent. A symbol that nobody knows costs nothing.
fn quote(o: &JsonObject) -> Option<(f64, f64)> { let c = store::number(o, "c"); (c > 0.).then(|| (c, store::number(o, "dp"))) }
fn change(up: f64) -> String { format!("{}{:.2}%", if up < 0. { "\u{2212}" } else { "+" }, up.abs()) }
/// A symbol out of what was typed, such as BRK.B.
pub fn symbol(typed: &str) -> Option<String> { let s = typed.trim().trim_start_matches('$').to_uppercase(); ((1..=12).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:".contains(&c)) && s.bytes().any(|c| c.is_ascii_alphanumeric())).then_some(s) }

/// The visitors of today, of the first sites of the account.
fn plausible(k: &str, _: &[String]) -> Answer<Report> {
    let sites: Vec<String> = store::objects(&object(read(&format!("https://plausible.io/api/v1/sites?limit={LIST}"), &bearer(k), None)?)?, "sites").iter().map(|s| store::text(s, "domain")).collect();
    let mut v = vec![];
    for s in sites { let o = object(read("https://plausible.io/api/v2/query", &bearer(k), Some(&format!(r#"{{"site_id":{},"metrics":["visitors","pageviews"],"date_range":"day"}}"#, store::q(&s))))?)?; v.push((s, visitors(&o))); }
    Ok(Report { text: count(v.iter().map(|s| s.1.0).sum()), more: t("Visitors today").into(), note: if v.is_empty() { t("No website there yet") } else { t("Visitors today") }.into(), rows: v.iter().map(|(s, (n, p))| Row { note: f("{} pages looked at", &[&count(*p)]), act: facts::page(format!("https://plausible.io/{s}")).map(|l| Act::Run(Action::Open(l))), ..Row::new(s.clone(), count(*n)) }).collect(), ..Default::default() })
}
fn visitors(o: &JsonObject) -> (u64, u64) { let m = store::objects(o, "results").first().map_or(vec![], |r| store::list(r, "metrics")); let n = |i: usize| m.get(i).and_then(|v| v.GetNumber().ok()).unwrap_or(0.) as u64; (n(0), n(1)) }

/// The short links of the last seven days.
fn dub(k: &str, _: &[String]) -> Answer<Report> { Ok(clicks(&array(read("https://api.dub.co/analytics?event=composite&groupBy=timeseries&interval=7d", &bearer(k), None)?)?)) }
fn clicks(v: &[JsonObject]) -> Report {
    let sum = |k: &str| v.iter().map(|o| whole(o, k)).sum::<i64>();
    let most = v.iter().map(|o| whole(o, "clicks")).max().unwrap_or(0).max(1) as f32;
    Report { text: count(sum("clicks") as u64), more: t("Clicks in 7 days").into(), note: t("Last 7 days").into(), past: v.iter().map(|o| whole(o, "clicks") as f32 / most).collect(), rows: vec![Row::new(t("Clicks"), count(sum("clicks") as u64)), Row::new(t("Leads"), count(sum("leads") as u64)), Row { note: money(&("usd".into(), sum("saleAmount"))), ..Row::new(t("Sales"), count(sum("sales") as u64)) }], ..Default::default() }
}

fn youtube(k: &str, all: &[String]) -> Answer<Report> {
    if all.is_empty() { return Ok(follow(t("Type youtube and a channel in search"), "youtube ")) }
    let mut v = vec![];
    // Google calls a wrong key a bad question.
    for h in all { v.push(match call(&format!("https://www.googleapis.com/youtube/v3/channels?part=snippet,statistics&forHandle=%40{h}"), &format!("X-Goog-Api-Key: {k}"), None)? { (200, o) => (h, channel(&object(o)?)), (400 | 403, _) => return Err(Trouble::Refused), _ => return Err(Trouble::Offline) }); }
    let row = |(h, c): &(&String, Option<Channel>)| Row { act: Some(Act::Run(Action::Open(format!("https://www.youtube.com/@{h}")))), ..match c { Some(c) => Row { note: f("{} views, {} videos", &[&count(c.2), &count(c.3)]), ..Row::new(c.0.clone(), c.1.map_or("\u{2014}".into(), count)) }, None => Row { note: t("There is no such channel").into(), ..Row::new(format!("@{h}"), "\u{2014}") } } };
    let first = v[0].1.as_ref();
    Ok(Report { text: first.and_then(|c| c.1).map_or("\u{2014}".into(), count), more: first.map_or_else(|| format!("@{}", v[0].0), |c| f("Subscribers of {}", &[&c.0])), note: t("Subscribers").into(), rows: v.iter().map(row).chain([Row { act: Some(Act::Run(Action::Type("youtube "))), ..Row::new(t("Add or remove one\u{2026}"), "") }]).collect(), ..Default::default() })
}
/// The name of a channel, its subscribers unless it hides them, its views and its videos.
type Channel = (String, Option<u64>, u64, u64);
fn channel(o: &JsonObject) -> Option<Channel> {
    let c = store::objects(o, "items").into_iter().next()?;
    let (s, n) = (under(&c, "statistics"), |s: &JsonObject, k: &str| store::text(s, k).parse().unwrap_or(0));
    Some((store::text(&under(&c, "snippet"), "title"), (!yes(&s, "hiddenSubscriberCount")).then(|| n(&s, "subscriberCount")), n(&s, "viewCount"), n(&s, "videoCount")))
}
/// The handle of a channel, out of @name or its address.
// shortcut: handles in the letters of English only, encode the others when someone follows one
pub fn handle(typed: &str) -> Option<String> { let s = typed.trim().trim_end_matches('/'); let s = s.rsplit_once("youtube.com/@").map_or(s, |s| s.1).trim_start_matches('@'); ((3..=30).contains(&s.len()) && plain(s)).then(|| s.to_string()) }

// ---- Mail and games ----

fn gmail(k: &str, all: &[String]) -> Answer<Report> {
    let Some(a) = all.first() else { return Ok(follow(t("Type gmail and your address in search"), "gmail ")) };
    Ok(post(mail::unread(a, k)?))
}
fn post((n, new): (usize, Vec<mail::Letter>)) -> Report {
    Report { text: count(n as u64), more: t("Unread mail").into(), note: if n == 0 { t("Nothing new").into() } else { String::new() }, rows: new.into_iter().map(|l| Row { note: l.subject, act: Some(Act::Run(Action::Open(l.link))), ..Row::new(l.from, "") }).collect(), ..Default::default() }
}

/// The account that was last used in Steam on this PC.
fn player() -> Option<String> {
    use windows::Win32::System::Registry::*;
    let (mut b, mut n) = ([0u16; 512], 1024);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()?; }
    latest(&std::fs::read_to_string(format!("{}/config/loginusers.vdf", String::from_utf16_lossy(&b[..(n as usize / 2).max(1) - 1]))).ok()?)
}
fn latest(file: &str) -> Option<String> {
    let (mut id, mut first) = (None, None);
    for l in file.lines() {
        let w: Vec<_> = l.split('"').skip(1).step_by(2).collect();
        match w[..] { [n] if n.len() == 17 && n.bytes().all(|c| c.is_ascii_digit()) => { id = Some(n.to_string()); if first.is_none() { first = id.clone(); } } [k, "1"] if k.eq_ignore_ascii_case("mostrecent") => return id, _ => {} }
    }
    first
}
fn steam(k: &str, _: &[String]) -> Answer<Report> {
    let who = if cfg!(test) { Some("76561197960435530".into()) } else { player() }; // a test asks about nobody here
    let Some(id) = who else { return Ok(Report { text: "\u{2014}".into(), more: t("Sign in to Steam on this PC first").into(), note: t("Sign in to Steam on this PC first").into(), ..Default::default() }) };
    let head = format!("x-webapi-key: {k}");
    // Here 401 is a list that is private, and 403 a wrong key.
    let (status, b) = board::send(&format!("https://api.steampowered.com/ISteamUser/GetFriendList/v1/?steamid={id}"), Some(&head), None).map_err(|_| Trouble::Offline)?;
    match status { 200 => {} 401 => return Ok(Report { text: "\u{2014}".into(), more: t("Your list of friends is private").into(), note: t("Your list of friends is private").into(), ..Default::default() }), 403 => return Err(Trouble::Refused), _ => return Err(Trouble::Offline) }
    let o = JsonObject::Parse(&String::from_utf8_lossy(&b).as_ref().into()).map_err(|_| Trouble::Offline)?;
    let ids: Vec<_> = store::objects(&under(&o, "friendslist"), "friends").iter().map(|f| store::text(f, "steamid")).collect();
    let mut v = vec![];
    for part in ids.chunks(100) { v.extend(store::objects(&under(&object(read(&format!("https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?steamids={}", part.join(",")), &head, None)?)?, "response"), "players")); }
    Ok(friends(&v))
}
/// Those who play come first.
fn friends(v: &[JsonObject]) -> Report {
    let mut on: Vec<_> = v.iter().filter(|p| whole(p, "personastate") > 0).map(|p| (store::text(p, "gameextrainfo"), store::text(p, "personaname"), matches!(whole(p, "personastate"), 3 | 4))).collect();
    on.sort_by_key(|p| (p.0.is_empty(), p.2, p.1.to_lowercase()));
    Report { text: on.len().to_string(), more: match on.iter().filter(|p| !p.0.is_empty()).count() { 0 => t("Friends online").into(), n => f("Friends online, {} in a game", &[&n]) }, note: if on.is_empty() { t("Nobody is online").into() } else { String::new() },
        rows: on.iter().take(LIST).map(|(game, n, away)| Row { note: game.clone(), ..Row::new(n.clone(), if !game.is_empty() { t("In a game") } else if *away { t("Away") } else { t("Online") }) }).chain([Row { act: Some(Act::Run(Action::Open("steam://open/friends".into()))), ..Row::new(f("Open {}", &[&"Steam"]), "\u{203A}") }]).collect(), ..Default::default() }
}

/// The big leagues, by football-data.org. A free key gets the scores a little late.
fn football(k: &str, clubs: &[String]) -> Answer<Report> {
    let now = utc().div_euclid(DAY);
    let url = format!("https://api.football-data.org/v4/matches?dateFrom={}&dateTo={}", date(now - 1), date(now + if clubs.is_empty() { 1 } else { 8 }));
    match call(&url, &format!("X-Auth-Token: {k}"), None)? { (200, o) => Ok(played(&store::objects(&object(o)?, "matches"), clubs, calendar::now(), ahead())), (400 | 403, _) => Err(Trouble::Refused), _ => Err(Trouble::Offline) }
}
/// What is on now comes first, then what comes next, then what is over. Without a club it is about today.
fn played(all: &[JsonObject], clubs: &[String], now: i64, ahead: i64) -> Report {
    let today = now.div_euclid(DAY);
    let mut v: Vec<_> = all.iter().filter_map(|m| {
        let at = board::moment(&store::text(m, "utcDate"))? + ahead;
        let side = |k: &str| { let s = under(m, k); let n = store::text(&s, "shortName"); (if n.is_empty() { store::text(&s, "name") } else { n }, store::text(&s, "name")) };
        let (home, away) = (side("homeTeam"), side("awayTeam"));
        let state = match store::text(m, "status").as_str() { "IN_PLAY" | "PAUSED" | "LIVE" => 0, "SCHEDULED" | "TIMED" => 1, "FINISHED" | "AWARDED" => 2, _ => return None };
        let ours = clubs.iter().any(|c| [&home.0, &home.1, &away.0, &away.1].iter().any(|n| n.to_lowercase().contains(&c.to_lowercase())));
        if if clubs.is_empty() { state != 0 && at.div_euclid(DAY) != today } else { !ours } { return None }
        let full = under(&under(m, "score"), "fullTime");
        let score = if state == 1 { board::hour(at) } else { format!("{} \u{2013} {}", whole(&full, "home"), whole(&full, "away")) };
        Some((state, if state == 2 { -at } else { at }, format!("{} \u{2013} {}", home.0, away.0), score, at, store::text(&under(m, "competition"), "name")))
    }).collect();
    v.sort_by_key(|m| (m.0, m.1));
    let row = |m: &(i32, i64, String, String, i64, String)| Row { note: [match m.0 { 0 => t("Playing now").to_string(), 1 if m.4.div_euclid(DAY) == today => t("Today").into(), 1 => facts::long_date(m.4.div_euclid(DAY)), _ => t("Over").into() }, m.5.clone()].join("  \u{2022}  "), ..Row::new(m.2.clone(), m.3.clone()) };
    let none = if clubs.is_empty() { t("No match today") } else { t("No match this week") };
    Report { text: v.first().map_or("\u{2014}".into(), |m| m.3.clone()), more: v.first().map_or(none.into(), |m| m.2.clone()), note: if v.is_empty() { none } else { t("By football-data.org, a little late") }.into(), rows: v.iter().take(LIST - 1).map(row).chain([Row { act: Some(Act::Run(Action::Type("football "))), ..Row::new(t("Add or remove a club\u{2026}"), "") }]).collect(), ..Default::default() }
}
/// The name of a club, as far as it was typed.
pub fn club(typed: &str) -> Option<String> { let s = typed.trim(); ((3..=40).contains(&s.chars().count()) && s.chars().all(|c| c.is_alphanumeric() || " .-'\u{2019}&".contains(c))).then(|| s.to_string()) }

// ---- Work ----

fn linear(k: &str, _: &[String]) -> Answer<Report> {
    const ASK: &str = r#"{"query":"{ viewer { assignedIssues(first: 50, filter: { state: { type: { nin: [\"completed\", \"canceled\", \"duplicate\"] } } }) { nodes { identifier title url priority dueDate state { name } } pageInfo { hasNextPage } } } }"}"#;
    issues(&object(read("https://api.linear.app/graphql", &format!("Authorization: {k}"), Some(ASK))?)?).ok_or(Trouble::Offline) // the key alone, without "Bearer"
}
/// The urgent ones first, and those without a priority last.
fn issues(o: &JsonObject) -> Option<Report> {
    let all = o.GetNamedObject(h!("data")).ok()?.GetNamedObject(h!("viewer")).ok()?.GetNamedObject(h!("assignedIssues")).ok()?;
    let mut v: Vec<_> = store::objects(&all, "nodes").iter().filter_map(|i| {
        let (rank, mut note) = (whole(i, "priority"), vec![store::text(i, "identifier"), store::text(&under(i, "state"), "name")]);
        if rank == 1 { note.push(t("Urgent").into()); }
        if let Some(day) = facts::day(&store::text(i, "dueDate")) { note.push(f("due {}", &[&facts::long_date(day)])); }
        Some((if rank == 0 { 9 } else { rank }, Row { act: Some(Act::Run(Action::Open(facts::page(store::text(i, "url"))?))), note: note.join("  \u{2022}  "), ..Row::new(store::text(i, "title"), "") }))
    }).collect();
    v.sort_by_key(|i| i.0);
    Some(Report { text: format!("{}{}", v.len(), if yes(&under(&all, "pageInfo"), "hasNextPage") { "+" } else { "" }), more: t("Open issues for you").into(), note: if v.is_empty() { t("No open issues").into() } else { String::new() }, rows: v.into_iter().take(LIST).map(|i| i.1).collect(), ..Default::default() })
}

fn inbox(k: &str, _: &[String]) -> Answer<Report> { Ok(threads(&array(read("https://api.github.com/notifications?per_page=50", &bearer(k), None)?)?)) }
fn threads(v: &[JsonObject]) -> Report {
    let row = |o: &JsonObject| {
        let (s, r) = (under(o, "subject"), under(o, "repository"));
        let why = match store::text(o, "reason").as_str() { "review_requested" => t("Wants your review"), "mention" | "team_mention" => t("Mentions you"), "assign" => t("Given to you"), "ci_activity" => t("Checks"), "security_alert" => t("Security"), _ => "" };
        Some(Row { act: Some(Act::Run(Action::Open(facts::page(web(&store::text(&s, "url")).unwrap_or_else(|| store::text(&r, "html_url")))?))), note: [store::text(&r, "full_name").as_str(), why].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{2022}  "), ..Row::new(store::text(&s, "title"), "") })
    };
    Report { text: format!("{}{}", v.len(), if v.len() == 50 { "+" } else { "" }), more: t("Unread on GitHub").into(), note: if v.is_empty() { t("Nothing new").into() } else { String::new() }, rows: v.iter().filter_map(row).take(LIST).collect(), ..Default::default() }
}
/// The page of an issue or a pull request, which GitHub only names by where its program reads it.
fn web(api: &str) -> Option<String> { let s = api.strip_prefix("https://api.github.com/repos/")?; (s.contains("/issues/") || s.contains("/pulls/")).then(|| format!("https://github.com/{}", s.replacen("/pulls/", "/pull/", 1))) }

fn supabase(k: &str, _: &[String]) -> Answer<Report> { Ok(projects(&array(read("https://api.supabase.com/v1/projects", &bearer(k), None)?)?)) }
/// The ones with trouble come first.
fn projects(v: &[JsonObject]) -> Report {
    let mut all: Vec<_> = v.iter().map(|p| { let (rank, s) = match store::text(p, "status").as_str() { "ACTIVE_HEALTHY" => (3, "Running"), "INACTIVE" => (2, "Paused"), "ACTIVE_UNHEALTHY" | "INIT_FAILED" | "RESTORE_FAILED" | "PAUSE_FAILED" => (0, "In trouble"), _ => (1, "Changing") }; (rank, s, store::text(p, "name"), store::text(p, "ref")) }).collect();
    all.sort_by_key(|p| p.0);
    Report { text: f("{} of {}", &[&all.iter().filter(|p| p.0 == 3).count(), &all.len()]), more: all.iter().find(|p| p.0 == 0).map_or_else(|| t("Projects that run").into(), |p| format!("{}: {}", p.2, t(p.1))), note: if all.is_empty() { t("No project there yet").into() } else { String::new() }, rows: all.iter().take(LIST).map(|p| Row { act: plain(&p.3).then(|| Act::Run(Action::Open(format!("https://supabase.com/dashboard/project/{}", p.3)))), ..Row::new(p.2.clone(), t(p.1)) }).collect(), ..Default::default() }
}

// ---- What the bar shows ----

/// Asks one of them. `list` is what is followed there.
pub fn report(name: &str, list: &[String]) -> Answer<Report> {
    if name == "sales" { return sales() }
    let k = key(name).ok_or(Trouble::NoKey)?;
    let s = one(name).ok_or(Trouble::NoKey)?;
    let mut r = (s.ask)(&k, list)?;
    if !s.home.is_empty() { r.rows.push(Row { act: Some(Act::Run(Action::Open(s.home.into()))), ..Row::new(f("Open {}", &[&t(board::label(name))]), "\u{203A}") }); }
    Ok(r)
}
fn said(e: Trouble) -> &'static str { match e { Trouble::NoKey => t("Click to add your key"), Trouble::Refused => t("The key was refused"), Trouble::Offline => t("No answer") } }
pub fn brief(a: Option<&Answer<Report>>) -> Brief { let (text, more) = match a { None => ("\u{2026}", ""), Some(Ok(r)) => (r.text.as_str(), r.more.as_str()), Some(Err(e)) => ("\u{2014}", said(*e)) }; Brief { text: text.into(), more: more.into(), ..Default::default() } }
/// Its card. Without a key that works it tells how to get one.
pub fn details(name: &str, d: Details, a: Option<&Answer<Report>>) -> Details {
    let mut d = match a {
        Some(Ok(r)) => Details { big: String::new(), note: r.note.clone(), past: r.past.clone(), under: r.under.clone(), rows: r.rows.clone(), ..d },
        Some(Err(e)) if *e != Trouble::Offline => { let Some(s) = one(name) else { return d }; Details { big: String::new(), note: if *e == Trouble::NoKey { if name == "gmail" { t("An app password opens your whole mailbox") } else { t("It needs a key that you make yourself") } } else { t("The key was refused") }.into(), rows: vec![
            Row { note: t(s.rights).into(), act: Some(Act::Run(Action::Open(s.page.into()))), ..Row::new(t("1. Make a key"), "\u{203A}") },
            Row { note: t("Windows keeps it safe, and it is never shown").into(), act: Some(Act::Key(s.name)), ..Row::new(t("2. Copy it, then click here"), "") }], ..d } }
        _ => d,
    };
    if let (Some(s), false) = (one(name), matches!(a, None | Some(Err(Trouble::NoKey)))) { d.rows.push(Row { act: Some(Act::Forget(s.name)), ..Row::new(t("Forget the key"), "") }); }
    d
}
/// The last figures stay while there is no answer. False asks again soon.
pub fn put(all: &mut Reports, name: String, new: Answer<Report>) -> bool {
    let ok = new != Err(Trouble::Offline);
    if ok || !matches!(all.get(&name), Some(Ok(_))) { all.insert(name, new); }
    ok
}

#[cfg(test)]
pub const RIGHTS: [&str; 15] = { let mut v = [""; 15]; let mut i = 0; while i < 15 { v[i] = ALL[i].rights; i += 1; } v };
#[cfg(test)]
mod tests {
    use super::*;
    fn json(t: &str) -> JsonObject { JsonObject::Parse(&t.into()).unwrap() }
    fn all(t: &str) -> Vec<JsonObject> { array(JsonValue::Parse(&t.into()).unwrap()).unwrap() }
    fn row(r: &Row) -> (&str, &str, &str) { (&r.name, &r.text, &r.note) }
    #[test] fn keys() {
        assert_eq!(["rk_live_51Habcdefgh", " rk_test_abcdefgh\r\n", "lin_api_abcdefgh12", "sk_live_abcdefghijk", "rk_live_", "rk_live_abc defghijk", "hello", "sbp_0123456789abcdef", "sbp_fc0123456789", "ghp_abcdefghijkl"].map(whose), [Some("stripe"), Some("stripe"), Some("linear"), None, None, None, None, None, Some("supabase"), Some("github inbox")]);
        assert!(!keep("stripe", "sk_live_abcdefghijk") && !keep("linear", "rk_live_51Habcdefgh") && !keep("supabase", "sbp_0123456789abcdef"));
        assert!(!fits("stocks", "sk_live_awholesecretkey"), "a key of another service that is not known here");
        // Without a start of its own a key is known by its length, and never one of another service.
        let long = "a".repeat(43);
        assert_eq!([fits("stocks", "c0123456789abcdefghi"), fits("stocks", "hello"), fits("stocks", "rk_live_51Habcdefghijk"), fits("gumroad", &long), fits("stocks", &long), fits("stocks", "c0123456789\r\nabcdefghi"), fits("stripe", &long)], [true, false, false, true, false, false, false]);
        assert_eq!([" brk.b", "$aapl", "", "A B", "a/b?c", "..."].map(symbol), [Some("BRK.B".into()), Some("AAPL".into()), None, None, None, None]);
        assert_eq!(["@GoogleDevelopers", "https://www.youtube.com/@mkbhd/", "a b c", "x&key=1"].map(handle), [Some("GoogleDevelopers".into()), Some("mkbhd".into()), None, None]);
    }
    #[test] fn games() {
        assert_eq!((whose("abcd efgh ijkl mnop"), fits("gmail", "abcdefghijklmnop"), fits("stocks", "abcdefghijklmnop")), (Some("gmail"), true, false));
        let p = post((1200, vec![mail::Letter { from: "Ann".into(), subject: "Hi".into(), link: "https://mail.google.com/mail/#inbox/1".into() }]));
        assert_eq!((p.text.as_str(), row(&p.rows[0])), (count(1200).as_str(), ("Ann", "", "Hi")));
        let users = |b: &str| format!("\"users\"\n{{\n\t\"76561197960265729\"\n\t{{\n\t\t\"AccountName\"\t\t\"a\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t}}\n\t\"76561197960265730\"\n\t{{\n\t\t\"MostRecent\"\t\t\"{b}\"\n\t}}\n}}");
        assert_eq!([users("1"), users("0"), String::new()].map(|u| latest(&u)), [Some("76561197960265730".into()), Some("76561197960265729".into()), None]);
        let r = friends(&all(r#"[{"personaname":"Zed","personastate":1},{"personaname":"Off","personastate":0},{"personaname":"Ann","personastate":3},{"personaname":"Max","personastate":1,"gameextrainfo":"Portal"}]"#));
        assert_eq!((r.text.as_str(), r.rows.iter().map(row).take(3).collect::<Vec<_>>()), ("3", vec![("Max", "In a game", "Portal"), ("Zed", "Online", ""), ("Ann", "Away", "")]));
        let m = |at: &str, s: &str, h: &str, a: &str, n: &str| format!(r#"{{"utcDate":"{at}","status":"{s}","competition":{{"name":"Serie A"}},"homeTeam":{{"shortName":"{h}","name":"{h} FC"}},"awayTeam":{{"shortName":"{a}","name":"{a}"}},"score":{{"fullTime":{{"home":{n},"away":{n}}}}}}}"#);
        let v = all(&format!("[{},{},{},{}]", m("2026-12-29T14:00:00Z", "FINISHED", "Roma", "Lazio", "1"), m("2026-12-29T19:45:00Z", "TIMED", "Juventus", "Milan", "null"), m("2026-12-29T17:00:00Z", "IN_PLAY", "Inter", "Napoli", "2"), m("2027-01-03T17:00:00Z", "TIMED", "Milan", "Roma", "null")));
        let now = calendar::days(2026, 12, 29) * DAY + 18 * 60;
        let names = |c: &[&str]| played(&v, &c.iter().map(|c| c.to_string()).collect::<Vec<_>>(), now, 60).rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&[])[..3], ["Inter \u{2013} Napoli", "Juventus \u{2013} Milan", "Roma \u{2013} Lazio"]);
        assert_eq!(names(&["milan"])[..2], ["Juventus \u{2013} Milan", "Milan \u{2013} Roma"]);
        assert_eq!((names(&["Ajax"]).len(), played(&v, &[], now, 60).text.as_str()), (1, "2 \u{2013} 2"));
    }
    #[test] fn coins() {
        assert_eq!([("usd", 1099), ("jpy", 1099), ("kwd", 1099), ("isk", 500), ("eur", -250)].map(|(c, n)| money(&(c.into(), n))), ["10.99 USD", "1099 JPY", "1.099 KWD", "5.00 ISK", "-2.50 EUR"]);
        assert_eq!([1.234, -0.4, 0.].map(change), ["+1.23%", "\u{2212}0.40%", "+0.00%"]);
        assert_eq!(stamp(calendar::days(2026, 12, 29) * DAY + 61), "2026-12-29T01:01:00Z");
    }
    // The answers as the services describe them.
    #[test] fn reads_the_shops() {
        let b = json(r#"{"object":"balance","available":[{"amount":666670,"currency":"usd","source_types":{"card":666670}}],"livemode":false,"pending":[{"amount":61414,"currency":"usd"}]}"#);
        assert_eq!((sums(&b, "available"), sums(&b, "pending")), (vec![("usd".into(), 666670)], vec![("usd".into(), 61414)]));
        let noon = |d: i64| stamp(d * DAY + 720 - ahead());
        let d = today();
        let c = charges(&all(&format!(r#"[{{"created":{0},"amount":2000,"amount_refunded":500,"currency":"usd","status":"succeeded","captured":true}},{{"created":{0},"amount":900,"amount_refunded":0,"currency":"usd","status":"failed","captured":false}},{{"created":{0},"amount":700,"amount_refunded":0,"currency":"usd","status":"succeeded","captured":false}}]"#, (d * DAY + 720 - ahead()) * 60)));
        assert_eq!(c, [(d, "usd".into(), 1500, 1)]);
        let o = orders(&all(&format!(r#"[{{"created_at":"{}","status":"paid","net_amount":1000,"refunded_amount":0,"tax_amount":220,"currency":"usd"}},{{"created_at":"{}","status":"partially_refunded","net_amount":900,"refunded_amount":400,"currency":"eur"}},{{"created_at":"{0}","status":"pending","net_amount":5,"currency":"usd"}}]"#, noon(d), noon(d - 1))));
        assert_eq!(o, [(d, "usd".into(), 1000, 1), (d - 1, "eur".into(), 500, 1)]);
        let p = revenue(&json(r#"{"data":{"timeseries":[{"timestamp":"2026-12-28T00:00:00Z","amount":"57509","count":3}],"currency_code":"USD"}}"#));
        assert_eq!(p, [(calendar::days(2026, 12, 28), "USD".into(), 57509, 3)]);
        let y = payments(&all(&format!(r#"[{{"created_at":"{}","status":"succeeded","total_amount":400,"currency":"USD","refund_status":null}},{{"created_at":"{0}","status":"succeeded","total_amount":9,"currency":"USD","refund_status":"full"}}]"#, noon(d))));
        assert_eq!(y, [(d, "USD".into(), 400, 1)]);
        let g = sold(&all(&format!(r#"[{{"created_at":"{}","price":1000,"currency":"eur","refunded":false,"chargedback":false}},{{"created_at":"{0}","price":7,"refunded":true}}]"#, noon(d))));
        assert_eq!(g, [(d, "usd".into(), 1000, 1)]);
        let r = takings(d, &[o, y.clone()].concat(), true);
        assert_eq!((r.text.as_str(), r.today.clone(), r.week.clone()), ("14.00 USD", vec![("usd".into(), 1400)], vec![("usd".into(), 1400), ("eur".into(), 500)]));
        assert_eq!((r.past, r.under.len(), row(&r.rows[1]).1), (vec![0., 0., 0., 0., 0., 0., 1.], 7, "14.00 USD, 5.00 EUR"));
        let none = takings(d, &[], false);
        assert_eq!((none.text.as_str(), none.past.len(), row(&none.rows[0]).1), ("0", 0, "0"));
        let s = together(&[("stripe", Ok(takings(d, &c, false))), ("dodo payments", Ok(takings(d, &y, false))), ("polar", Err(Trouble::Refused))]);
        assert_eq!((s.text.as_str(), s.rows.len(), row(&s.rows[2]), row(&s.rows[4]).1), ("19.00 USD", 7, ("Stripe", "15.00 USD", "15.00 USD in 7 days"), "\u{2014}"));
        let none = together(&[("polar", Err(Trouble::Refused))]);
        assert_eq!((none.text.as_str(), none.more.as_str(), none.rows.len(), s.more.as_str()), ("\u{2014}", "Not every shop answered", 5, "Not every shop answered"));
        assert_eq!((together(&[]).text.as_str(), together(&[]).rows.len()), ("\u{2014}", 5));
    }
    #[test] fn reads_the_others() {
        let l = issues(&json(r#"{"data":{"viewer":{"assignedIssues":{"nodes":[{"identifier":"A-1","title":"Later","url":"https://linear.app/a/1","priority":0,"dueDate":null,"state":{"name":"Backlog"}},{"identifier":"A-2","title":"Now","url":"https://linear.app/a/2","priority":1,"dueDate":"2027-01-03","state":{"name":"In Progress"}},{"identifier":"A-3","title":"x","url":"file:///c:/x","priority":2,"state":{"name":"Todo"}}],"pageInfo":{"hasNextPage":true}}}}}"#)).unwrap();
        assert_eq!((l.text.as_str(), l.rows.len(), l.rows[0].name.as_str(), l.rows[1].note.as_str()), ("2+", 2, "Now", "A-1  \u{2022}  Backlog"));
        assert!(l.rows[0].note.starts_with("A-2  \u{2022}  In Progress  \u{2022}  Urgent  \u{2022}  due "));
        assert!(issues(&json(r#"{"data":null,"errors":[{"message":"x"}]}"#)).is_none());
        assert_eq!([r#"{"c":261.74,"d":1.2,"dp":0.88,"pc":259.45}"#, r#"{"c":0,"d":null,"dp":null}"#].map(|t| quote(&json(t))), [Some((261.74, 0.88)), None]);
        assert_eq!([r#"{"results":[{"metrics":[120,340],"dimensions":[]}]}"#, r#"{"results":[]}"#].map(|t| visitors(&json(t))), [(120, 340), (0, 0)]);
        let c = clicks(&all(r#"[{"start":"a","clicks":10,"leads":1,"sales":1,"saleAmount":4900},{"start":"b","clicks":5,"leads":0,"sales":0,"saleAmount":0}]"#));
        assert_eq!((c.text.as_str(), c.past, row(&c.rows[2])), ("15", vec![1., 0.5], ("Sales", "1", "49.00 USD")));
        assert_eq!([r#"{"items":[{"snippet":{"title":"G"},"statistics":{"viewCount":"5","subscriberCount":"2","hiddenSubscriberCount":false,"videoCount":"3"}}]}"#, r#"{"items":[{"snippet":{"title":"G"},"statistics":{"viewCount":"5","subscriberCount":"0","hiddenSubscriberCount":true,"videoCount":"3"}}]}"#, r#"{"kind":"x"}"#].map(|t| channel(&json(t))), [Some(("G".into(), Some(2), 5, 3)), Some(("G".into(), None, 5, 3)), None]);
        let n = threads(&all(r#"[{"reason":"review_requested","subject":{"title":"Fix","url":"https://api.github.com/repos/a/b/pulls/12"},"repository":{"full_name":"a/b","html_url":"https://github.com/a/b"}},{"reason":"subscribed","subject":{"title":"v2","url":null},"repository":{"full_name":"a/b","html_url":"https://github.com/a/b"}}]"#));
        assert_eq!((n.text.as_str(), n.rows.iter().map(|r| (r.note.as_str(), r.act.clone())).collect::<Vec<_>>()), ("2", vec![("a/b  \u{2022}  Wants your review", Some(Act::Run(Action::Open("https://github.com/a/b/pull/12".into())))), ("a/b", Some(Act::Run(Action::Open("https://github.com/a/b".into()))))]));
        let p = projects(&all(r#"[{"ref":"abc","name":"Shop","status":"ACTIVE_HEALTHY"},{"ref":"def","name":"Blog","status":"ACTIVE_UNHEALTHY"},{"ref":"g","name":"Old","status":"INACTIVE"}]"#));
        assert_eq!((p.text.as_str(), p.more.as_str(), p.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>()), ("1 of 3", "Blog: In trouble", vec!["Blog", "Old", "Shop"]));
    }
    #[test] fn figures_stay_when_the_web_is_gone() {
        let (mut o, r) = (Reports::new(), Report { text: "1".into(), ..Default::default() });
        assert!(put(&mut o, "a".into(), Ok(r.clone())) && !put(&mut o, "a".into(), Err(Trouble::Offline)) && o["a"] == Ok(r));
        assert!(put(&mut o, "a".into(), Err(Trouble::Refused)) && o["a"] == Err(Trouble::Refused));
    }
    /// Draws the cards with figures of nobody: cargo test account_pictures -- --ignored, then look in target\\snap
    #[test] #[ignore] fn account_pictures() {
        let (d, sale) = (today(), |n: i64, c: &str, much: i64| (today() - n, c.to_string(), much, 1));
        let mut c = crate::draw::Canvas::new(1200, 1400).unwrap();
        c.hold = true;
        let mut take = |name: &str, r: Report| {
            let x = details(name, Details { name: name.into(), title: t(board::label(name)).into(), ..Default::default() }, Some(&Ok(r)));
            let (w, h) = ((crate::details::WIDTH * 2.) as i32, (x.height() * 2.) as i32);
            c.motion.forget(0);
            c.paint(windows::Win32::Foundation::HWND::default(), windows::Win32::Foundation::RECT { left: 0, top: 0, right: w, bottom: h }, crate::SHADE, 2., |c| x.draw(c, crate::image::Palette::default(), board::Hit::None)).unwrap();
            c.save(&format!("target\\snap\\account-{name}.bmp"));
        };
        let polar = takings(d, &[sale(0, "usd", 4900), sale(1, "usd", 2900), sale(1, "eur", 1900), sale(3, "usd", 9800), sale(6, "usd", 1200)], false);
        let dodo = takings(d, &[sale(0, "usd", 1500), sale(2, "eur", 700)], false);
        take("polar", tested(polar.clone(), true));
        take("sales", together(&[("polar", Ok(polar)), ("dodo payments", Ok(dodo)), ("stripe", Err(Trouble::Refused))]));
        take("gmail", post((3, vec![("Anna Rossi", "Dinner on Friday, and who brings the cake this time around?"), ("GitHub", "[someone/project] Run failed"), ("me@example.com", "")].into_iter().map(|(f, s)| mail::Letter { from: f.into(), subject: s.into(), link: "https://mail.google.com/".into() }).collect())));
        take("steam friends", friends(&all(r#"[{"personaname":"Zed","personastate":1},{"personaname":"Ann","personastate":3},{"personaname":"Max","personastate":1,"gameextrainfo":"Baldur's Gate 3"}]"#)));
        let now = calendar::now();
        let game = |n: i64, s: &str, h: &str, a: &str, x: &str| format!(r#"{{"utcDate":"{}","status":"{s}","competition":{{"name":"Premier League"}},"homeTeam":{{"shortName":"{h}"}},"awayTeam":{{"shortName":"{a}"}},"score":{{"fullTime":{{"home":{x},"away":0}}}}}}"#, stamp(now + n));
        take("football", played(&all(&format!("[{},{},{}]", game(-60, "IN_PLAY", "Brighton Hove", "Nottingham", "2"), game(3000, "TIMED", "Juventus", "Milan", "null"), game(-900, "FINISHED", "Leeds United", "Wolverhampton", "1"))), &["o".into(), "u".into()], now, 0));
        take("dub", clicks(&(1..8).map(|n| json(&format!(r#"{{"clicks":{},"leads":2,"sales":1,"saleAmount":4900}}"#, n * n * 7 % 90))).collect::<Vec<_>>()));
        take("supabase", projects(&all(r#"[{"ref":"abc","name":"Shop","status":"ACTIVE_HEALTHY"},{"ref":"def","name":"Blog","status":"ACTIVE_UNHEALTHY"},{"ref":"g","name":"Old","status":"INACTIVE"}]"#)));
        take("github inbox", threads(&all(r#"[{"reason":"review_requested","subject":{"title":"Fix the clock on the second screen when it wakes up","url":"https://api.github.com/repos/a/b/pulls/12"},"repository":{"full_name":"someone/project","html_url":"https://github.com/a/b"}},{"reason":"subscribed","subject":{"title":"v2.0","url":null},"repository":{"full_name":"someone/project","html_url":"https://github.com/a/b"}}]"#)));
    }
    /// Windows' own store, in the place for tests, and every service with a key that nobody has.
    #[test] #[ignore] fn a_key_nobody_has() {
        std::env::set_var("GUMDROP_HOME", std::env::temp_dir());
        for s in &ALL {
            let k = format!("{}{}", s.starts.last().unwrap_or(&""), "notarealkey".repeat(6).chars().take(if s.long.0 > 0 { s.long.0 } else { 24 }).collect::<String>());
            assert!(keep(s.name, &format!(" {k} ")), "{}", s.name);
            let got = (key(s.name), report(s.name, &[if s.name == "gmail" { "nobody@example.com" } else { "AAPL" }.into()]));
            forget(s.name);
            println!("{}: {:?}", s.name, got.1.as_ref().err());
            assert_eq!((got.0.as_deref(), got.1, report(s.name, &[])), (Some(k.as_str()), Err(Trouble::Refused), Err(Trouble::NoKey)), "{}", s.name);
        }
        assert_eq!(report("sales", &[]).unwrap().text, "\u{2014}");
    }
}
