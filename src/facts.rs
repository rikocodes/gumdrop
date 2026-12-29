//! What the smaller readings know: about this PC, its files, the sky and the web. Each is asked only while it is in the bar, on a thread of its own, and only those in `accounts` need a key.
use crate::{accounts, board::{self, Brief}, calendar::{self, civil, days, weekday, Event, DAY}, details::{Act, Details, Row}, news::Headline, search::{self, Action}, store::{self, Settings}, usage, words::{self, f, t}};
use std::time::{Duration, Instant};
use windows::{core::*, Data::Json::*, Networking::Connectivity::*, Win32::{Foundation::*, Globalization::GetUserDefaultGeoName, NetworkManagement::IpHelper::*, Storage::FileSystem::*, System::{Com::CoTaskMemFree, Power::*, SystemInformation::GetTickCount64}, UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT}}};

/// Where the response time is measured to: a server of Cloudflare that is near almost everyone.
const NEAR: [u8; 4] = [1, 1, 1, 1];
const LIST: usize = 7;
pub const SITES: usize = 5;
const MINUTE: Duration = Duration::from_secs(60);

/// A day of the forecast: which one, a small picture, the least and most degrees, and the chance of rain.
type Ahead = (i64, String, i32, i32, u32);
/// The weather beyond the temperature. `rain` is the chance of it in each of the next hours, from 0 to 1.
#[derive(Clone, Default, Debug)]
pub struct Outside { pub feels: f64, pub damp: f64, pub wind: f64, pub from: f64, pub gusts: f64, pub pressure: f64, pub uv: f64, pub most_uv: f64, pub days: Vec<Ahead>, pub hours: Vec<board::Hour>, pub rain: Vec<f32> }
#[derive(Clone, Default, Debug)]
pub struct Link { name: String, wireless: bool, bars: Option<u8>, speed: u64, address: String }
#[derive(Clone, Debug, PartialEq)]
pub struct Quake { size: f64, place: String, at: i64, link: String }
/// A game: its name, the price or worth, more about it, and where to get it.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer { name: String, price: String, more: String, link: String }
/// `sure` when the minute is known, and not only the day.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch { at: i64, sure: bool, rocket: String, what: String }
/// How fast this PC downloads, in bits a second.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum Speed { #[default] New, Busy, Lost, Known(f64) }
/// None is what was not asked yet, and an empty list is no answer.
#[derive(Clone, Default)]
pub struct Facts {
    pub sky: Option<Outside>, drives: Vec<(String, u64, u64)>, plans: (Vec<(u128, String)>, u128), link: Option<Link>, address: Option<String>, pings: Vec<Option<u32>>, holidays: Option<Vec<(i64, String)>>,
    recent: Option<Vec<String>>, downloads: Option<Vec<String>>, notes: Vec<String>, hacker: Option<Vec<Headline>>, past: Option<Vec<Headline>>, quakes: Option<Vec<Quake>>,
    pub accounts: accounts::Reports, read: Option<Vec<Headline>>, up: Option<Vec<(&'static str, &'static str, Option<u8>)>>,
    games: Option<Vec<Offer>>, deals: Option<Vec<Offer>>, launches: Option<Vec<Launch>>, speed: Speed,
    pub releases: Option<Vec<(String, String, String)>>, pub sites: Option<Vec<(String, Option<u32>)>>,
}
/// Puts an answer in its place. False when there was none, so it is asked again before long.
pub type Put = Box<dyn FnOnce(&mut Facts) -> bool + Send>;
/// Who to ask for a reading: a name for the question, how long its answer is good for, and the question itself. `open` while someone looks at a card.
pub fn source(name: &str, s: &Settings, open: bool) -> Option<(String, Duration, Box<dyn FnOnce() -> Put + Send>)> {
    /// The last answer stays when there is none now.
    fn list<T>(old: &mut Option<Vec<T>>, new: Vec<T>) -> bool { let ok = !new.is_empty(); if ok || old.is_none() { *old = Some(new); } ok }
    let live = |calm| if open { Duration::from_secs(2) } else { calm };
    let hour = MINUTE * 60;
    macro_rules! ask { ($every:expr, $get:expr, $put:expr) => { (name.to_string(), $every, Box::new(move || { let v = $get; Box::new(move |f: &mut Facts| { #[allow(clippy::redundant_closure_call)] ($put)(f, v) }) as Put }) as Box<dyn FnOnce() -> Put + Send>) } }
    Some(match name {
        "drives" => ask!(live(MINUTE), drives(), |f: &mut Facts, v| { f.drives = v; true }),
        "power plan" => ask!(live(MINUTE), plans(), |f: &mut Facts, v| { f.plans = v; true }),
        // What they say is put into words when it comes, so another language asks again.
        _ if accounts::known(name) => {
            let (n, list) = (name.to_string(), match name { "stocks" => s.stocks.clone(), "youtube" => s.channels.clone(), "gmail" => s.mail.clone(), "football" => s.clubs.clone(), _ => vec![] });
            let id = format!("{name} {} {}", words::lang(), list.join(" "));
            let (_, every, get) = ask!(if name == "youtube" { hour } else { MINUTE * 5 }, (accounts::report(&n, &list), n), |f: &mut Facts, (v, n)| accounts::put(&mut f.accounts, n, v));
            (id, every, get)
        }
        "most read" => { let (_, every, get) = ask!(hour * 6, most_read().unwrap_or_default(), |f: &mut Facts, v| list(&mut f.read, v)); (format!("{name} {}", words::lang()), every, get) }
        "services" => ask!(MINUTE * 10, SERVICES.map(|(n, host)| (n, host, health(host))).to_vec(), |f: &mut Facts, v: Vec<(&'static str, &'static str, Option<u8>)>| { let ok = v.iter().any(|s| s.2.is_some()); f.up = Some(v); ok }),
        "connection" => ask!(live(MINUTE), link().ok(), |f: &mut Facts, v| { f.link = Some(Option::unwrap_or_default(v)); true }),
        "internet address" => ask!(MINUTE * 30, address(), |f: &mut Facts, v: Option<String>| { let ok = v.is_some(); f.address = Some(v.unwrap_or_default()); ok }),
        "response time" => ask!(live(MINUTE), ping(), |f: &mut Facts, v| { f.pings.push(v); if f.pings.len() > 40 { f.pings.remove(0); } true }),
        "recent files" => ask!(live(MINUTE * 5), search::opened(), |f: &mut Facts, mut v: Vec<String>| { v.truncate(LIST); f.recent = Some(v); true }),
        "downloads" => ask!(live(MINUTE), downloads(), |f: &mut Facts, v| { f.downloads = Some(v); true }),
        "notes" => ask!(live(MINUTE), crate::pad::lines(), |f: &mut Facts, v| { f.notes = v; true }),
        "holidays" => ask!(hour * 24, holidays().unwrap_or_default(), |f: &mut Facts, v| list(&mut f.holidays, v)),
        "hacker news" => ask!(MINUTE * 15, crate::news::read("https://news.ycombinator.com/rss").unwrap_or_default(), |f: &mut Facts, v| list(&mut f.hacker, v)),
        "earthquakes" => ask!(MINUTE * 15, quakes().unwrap_or_default(), |f: &mut Facts, v| list(&mut f.quakes, v)),
        "on this day" => {
            let (_, m, d) = civil(calendar::now().div_euclid(DAY));
            let (_, every, get) = ask!(hour * 24, past(m, d).unwrap_or_default(), |f: &mut Facts, v| list(&mut f.past, v));
            (format!("{name} {m} {d} {}", words::lang()), every, get)
        }
        "free games" => ask!(hour * 3, given(), |f: &mut Facts, v: Result<Vec<Offer>>| list(&mut f.games, v.unwrap_or_default())),
        "game deals" => ask!(hour * 12, deals(), |f: &mut Facts, v: Result<Vec<Offer>>| list(&mut f.deals, v.unwrap_or_default())),
        "launches" => ask!(hour, launches(), |f: &mut Facts, v: Result<Vec<Launch>>| list(&mut f.launches, v.unwrap_or_default())),
        "releases" if !s.repos.is_empty() => { let all = s.repos.clone(); let (_, every, get) = ask!(hour, all.iter().filter_map(|n| release(n).ok()).collect(), |f: &mut Facts, v| list(&mut f.releases, v)); (format!("{name} {}", s.repos.join(" ")), every, get) }
        "websites" if !s.sites.is_empty() => { let all = s.sites.clone(); let (_, every, get) = ask!(MINUTE * 5, all.into_iter().map(|u| { let ms = answers(&u); (u, ms) }).collect(), |f: &mut Facts, v| { f.sites = Some(v); true }); (format!("{name} {}", s.sites.join(" ")), every, get) }
        _ => return None,
    })
}

// ---- This PC ----

fn drives() -> Vec<(String, u64, u64)> {
    let all = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| all >> i & 1 == 1).filter_map(|i| {
        let name = format!("{}:", (b'A' + i) as char);
        let root = HSTRING::from(format!("{name}\\"));
        // Only the ones in or on this PC. A drive of the network can take a minute to answer.
        if !matches!(unsafe { GetDriveTypeW(&root) }, 2 | 3) { return None }
        let (mut free, mut size) = (0, 0);
        unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut size), None).ok()?; }
        (size > 0).then(|| (name, size - free, size))
    }).collect()
}
fn link() -> Result<Link> {
    let p = NetworkInformation::GetInternetConnectionProfile()?;
    let a = p.NetworkAdapter()?;
    let id = a.NetworkAdapterId()?;
    let address = NetworkInformation::GetHostNames()?.into_iter().find(|h| h.Type().is_ok_and(|t| t == windows::Networking::HostNameType::Ipv4) && h.IPInformation().and_then(|i| i.NetworkAdapter()).and_then(|a| a.NetworkAdapterId()).is_ok_and(|i| i == id)).and_then(|h| h.CanonicalName().ok()).map_or(String::new(), |n| n.to_string());
    Ok(Link { name: p.ProfileName()?.to_string(), wireless: p.IsWlanConnectionProfile()?, bars: p.GetSignalBars().and_then(|b| b.Value()).ok(), speed: a.InboundMaxBitsPerSecond()?.max(a.OutboundMaxBitsPerSecond()?), address })
}
fn address() -> Option<String> { let t = board::get("https://api.ipify.org").ok()?; t.trim().parse::<std::net::IpAddr>().ok().map(|a| a.to_string()) }
/// The milliseconds a small packet needs there and back.
fn ping() -> Option<u32> {
    unsafe {
        let h = IcmpCreateFile().ok()?;
        let (data, mut reply) = ([0u8; 32], [0u64; 32]); // u64, so what Windows writes there is aligned
        let n = IcmpSendEcho(h, u32::from_ne_bytes(NEAR), data.as_ptr() as _, data.len() as u16, None, reply.as_mut_ptr() as _, size_of_val(&reply) as u32, 2000);
        let _ = IcmpCloseHandle(h);
        let r = &*(reply.as_ptr() as *const ICMP_ECHO_REPLY);
        (n > 0 && r.Status == 0).then_some(r.RoundTripTime)
    }
}
/// The newest files in the folder for downloads. One that is still on its way has another name, and is left out.
fn downloads() -> Vec<String> {
    let dir = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s }) };
    let mut all: Vec<_> = dir.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter_map(|e| { let m = e.metadata().ok()?; let n = e.file_name().to_string_lossy().to_lowercase(); (m.is_file() && n != "desktop.ini" && ![".crdownload", ".part", ".tmp"].iter().any(|x| n.ends_with(x))).then_some((m.modified().ok()?, e.path())) }).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().take(LIST).map(|a| a.1.to_string_lossy().into_owned()).collect()
}
/// The power plans of Windows by their number, with their names, and which one is on.
fn plans() -> (Vec<(u128, String)>, u128) {
    unsafe {
        let mut p = std::ptr::null_mut();
        let on = if PowerGetActiveScheme(None, &mut p).is_ok() && !p.is_null() { let g = (*p).to_u128(); let _ = LocalFree(Some(HLOCAL(p as _))); g } else { 0 };
        let all = (0..).map_while(|i| { let (mut g, mut n) = (GUID::zeroed(), size_of::<GUID>() as u32); PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as _), &mut n).is_ok().then_some(g) }).take(LIST).map(|g| {
            let (mut b, mut n) = ([0u16; 128], 256);
            let ok = PowerReadFriendlyName(None, Some(&g), None, None, Some(b.as_mut_ptr() as _), &mut n).is_ok();
            (g.to_u128(), if ok { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]) } else { String::new() })
        }).filter(|p| !p.1.is_empty()).collect();
        (all, on)
    }
}
pub fn use_plan(p: u128) { unsafe { let _ = PowerSetActiveScheme(None, Some(&GUID::from_u128(p))); } }

// ---- The web ----

/// By Nager.Date. Only the country of this PC goes there.
fn holidays() -> Result<Vec<(i64, String)>> {
    let mut b = [0u16; 8];
    let n = unsafe { GetUserDefaultGeoName(&mut b) };
    let land = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    if land.len() != 2 || !land.bytes().all(|c| c.is_ascii_uppercase()) { return Ok(vec![]) } // a region without a country has none
    feasts(&board::get(&format!("https://date.nager.at/api/v3/NextPublicHolidays/{land}"))?)
}
/// Not those that only a part of the country has.
fn feasts(t: &str) -> Result<Vec<(i64, String)>> {
    Ok(objects(&JsonArray::Parse(&t.into())?).iter().filter(|o| o.GetNamedBoolean(h!("global")).unwrap_or(true)).filter_map(|o| Some((day(&store::text(o, "date"))?, store::text(o, "localName")))).collect())
}
fn objects(a: &JsonArray) -> Vec<JsonObject> { a.into_iter().filter_map(|v| v.GetObject().ok()).collect() }
pub fn day(s: &str) -> Option<i64> { let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok(); Some(days(n(0, 4)?, n(5, 7)?, n(8, 10)?)) }
/// Earthquakes of 4.5 and more in the last day, by the United States Geological Survey. The strongest come first.
fn quakes() -> Result<Vec<Quake>> { shaken(&board::get("https://earthquake.usgs.gov/earthquakes/feed/v1.0/summary/4.5_day.geojson")?) }
fn shaken(t: &str) -> Result<Vec<Quake>> {
    let ahead = calendar::now() - std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 60); // from their clock to the one here
    let mut v: Vec<Quake> = store::objects(&JsonObject::Parse(&t.into())?, "features").iter().filter_map(|q| { let p = q.GetNamedObject(h!("properties")).ok()?; Some(Quake { size: store::number(&p, "mag"), place: store::text(&p, "place"), at: store::number(&p, "time") as i64 / 60_000 + ahead, link: page(store::text(&p, "url"))? }) }).collect();
    v.sort_by(|a, b| b.size.total_cmp(&a.size));
    v.truncate(LIST);
    Ok(v)
}
/// Whatever a click opens has to be a page.
pub fn page(link: String) -> Option<String> { link.starts_with("https://").then_some(link) }
/// What happened on this day in other years, by Wikipedia in your language.
fn past(m: i64, d: i64) -> Result<Vec<Headline>> {
    let ask = |kind: &str| -> Result<Vec<Headline>> { years(&board::get(&format!("https://api.wikimedia.org/feed/v1/wikipedia/{}/onthisday/{kind}/{m:02}/{d:02}", ["en", "zh", "it", "fr"][words::lang()]))?, kind) };
    match ask("selected") { Ok(v) if !v.is_empty() => Ok(v), _ => ask("events") } // not every language has a selection
}
fn years(t: &str, kind: &str) -> Result<Vec<Headline>> {
    Ok(store::objects(&JsonObject::Parse(&t.into())?, kind).iter().filter_map(|o| {
        let link = store::objects(o, "pages").iter().find_map(|p| page(p.GetNamedObject(h!("content_urls")).ok()?.GetNamedObject(h!("desktop")).ok()?.GetNamedString(h!("page")).ok()?.to_string()))?;
        Some((format!("{}  {}", store::number(o, "year"), store::text(o, "text")), link))
    }).take(LIST).collect())
}
/// What was read the most on Wikipedia in your language, yesterday or the day before when that is not counted yet.
fn most_read() -> Result<Vec<Headline>> {
    let today = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 86_400);
    let ask = |day: i64| { let (y, m, d) = civil(day); popular(&board::get(&format!("https://api.wikimedia.org/feed/v1/wikipedia/{}/featured/{y}/{m:02}/{d:02}", ["en", "zh", "it", "fr"][words::lang()]))?) };
    match ask(today - 1) { Ok(v) if !v.is_empty() => Ok(v), _ => ask(today - 2) }
}
fn popular(t: &str) -> Result<Vec<Headline>> {
    Ok(store::objects(&JsonObject::Parse(&t.into())?.GetNamedObject(h!("mostread"))?, "articles").iter().filter_map(|a| {
        let link = page(a.GetNamedObject(h!("content_urls")).ok()?.GetNamedObject(h!("desktop")).ok()?.GetNamedString(h!("page")).ok()?.to_string())?;
        Some((store::text(&a.GetNamedObject(h!("titles")).ok()?, "normalized"), link))
    }).take(LIST).collect())
}
/// Services that many depend on, and where each says how it is doing.
const SERVICES: [(&str, &str); 8] = [("GitHub", "www.githubstatus.com"), ("Cloudflare", "www.cloudflarestatus.com"), ("Discord", "discordstatus.com"), ("Claude", "status.claude.com"), ("OpenAI", "status.openai.com"), ("Vercel", "www.vercel-status.com"), ("npm", "status.npmjs.org"), ("Supabase", "status.supabase.com")];
/// From 0, all is well, to 3, it is down. None without an answer.
fn health(host: &str) -> Option<u8> { ill(&board::get(&format!("https://{host}/api/v2/status.json")).ok()?) }
fn ill(t: &str) -> Option<u8> { Some(match store::text(&JsonObject::Parse(&t.into()).ok()?.GetNamedObject(h!("status")).ok()?, "indicator").as_str() { "none" => 0, "minor" | "maintenance" => 1, "major" => 2, "critical" => 3, _ => return None }) }
/// Games for the PC that are given away, by GamerPower.
fn given() -> Result<Vec<Offer>> { gifts(&board::get("https://www.gamerpower.com/api/giveaways?platform=pc&type=game")?) }
fn gifts(page_text: &str) -> Result<Vec<Offer>> {
    Ok(objects(&JsonArray::Parse(&page_text.into())?).iter().filter_map(|o| {
        let name = store::text(o, "title");
        let end = day(&store::text(o, "end_date")).map(|d| f("Ends: {}", &[&long_date(d)]));
        Some(Offer { name: name.strip_suffix(" Giveaway").unwrap_or(&name).into(), price: t("For free").into(), more: end.unwrap_or_default(), link: page(store::text(o, "open_giveaway_url"))? })
    }).take(LIST).collect())
}
/// The best deals on Steam among games that people like, by CheapShark. It asks that a click goes through its own page.
fn deals() -> Result<Vec<Offer>> { cheap(&board::get(&format!("https://www.cheapshark.com/api/1.0/deals?storeID=1&onSale=1&steamRating=80&pageSize={LIST}"))?) }
fn cheap(t: &str) -> Result<Vec<Offer>> {
    Ok(objects(&JsonArray::Parse(&t.into())?).iter().map(|o| Offer { name: store::text(o, "title"), price: format!("{} USD", store::text(o, "salePrice")), more: f("{}% off, was {} USD", &[&store::text(o, "savings").parse::<f64>().unwrap_or(0.).floor(), &store::text(o, "normalPrice")]), link: format!("https://www.cheapshark.com/redirect?dealID={}", store::text(o, "dealID")) }).collect())
}
/// The next rockets, by The Space Devs. Without a key it answers fifteen times an hour.
fn launches() -> Result<Vec<Launch>> { rockets(&board::get("https://ll.thespacedevs.com/2.3.0/launches/upcoming/?limit=12&mode=list")?, accounts::ahead()) }
fn rockets(t: &str, ahead: i64) -> Result<Vec<Launch>> {
    Ok(store::objects(&JsonObject::Parse(&t.into())?, "results").iter().filter_map(|o| {
        let (name, how) = (store::text(o, "name"), o.GetNamedObject(h!("net_precision")).map_or(9., |p| store::number(&p, "id")));
        let (rocket, what) = name.split_once(" | ").unwrap_or(("", &name));
        // From 0, to the second, to 5, to the day. A month is no date to wait for.
        (how <= 5.).then_some(())?;
        Some(Launch { at: board::moment(&store::text(o, "net"))? + ahead, sure: how <= 1., rocket: rocket.into(), what: what.into() })
    }).collect())
}
/// Downloads zeros from the servers of Cloudflare: a few first, and more at once when that was too quick to say anything.
pub fn measure(tx: std::sync::mpsc::Sender<board::Cmd>) {
    let tell = move |s: Speed| { let _ = tx.send(board::Cmd::Fact("speed test".into(), Box::new(move |f| { f.speed = s; true }))); };
    tell(Speed::Busy);
    std::thread::spawn(move || {
        let load = |n: usize| { let at = Instant::now(); let got = board::fetch(&format!("https://speed.cloudflare.com/__down?bytes={n}")).ok()?.len(); (got == n).then(|| at.elapsed().as_secs_f64()) };
        let run = || {
            let greet = load(1000)?; // what it takes to connect
            let rate = |bytes: usize, s: f64| bytes as f64 * 8. / (s - greet).max(0.01);
            let few = rate(5_000_000, load(5_000_000)?);
            if few < 4e7 { return Some(few) }
            let at = Instant::now();
            let all: Option<Vec<f64>> = std::thread::scope(|s| (0..4).map(|_| s.spawn(|| load(20_000_000))).collect::<Vec<_>>().into_iter().map(|h| h.join().ok()?).collect());
            all?;
            Some(rate(80_000_000, at.elapsed().as_secs_f64()))
        };
        tell(run().map_or(Speed::Lost, Speed::Known));
    });
}
/// How long until a rocket goes.
fn left(l: &Launch, now: i64) -> String { if l.sure && l.at - now < DAY { usage::long((l.at - now).max(0) as u64 * 60) } else { until(l.at.div_euclid(DAY), now) } }
/// The newest release of a repository on GitHub: its name, the version and the page.
fn release(repo: &str) -> Result<(String, String, String)> {
    let o = JsonObject::Parse(&board::get(&format!("https://api.github.com/repos/{repo}/releases/latest"))?.into())?;
    Ok((repo.rsplit('/').next().unwrap_or(repo).into(), store::text(&o, "tag_name"), page(store::text(&o, "html_url")).ok_or(E_FAIL)?))
}
/// How long a website takes, or None when it does not answer or says that something is wrong.
fn answers(url: &str) -> Option<u32> { let at = Instant::now(); board::fetch(url).ok()?; Some(at.elapsed().as_millis() as u32) }
/// A website out of what was typed. Only over https, like everything the bar asks.
pub fn site(typed: &str) -> Option<String> {
    let s = typed.trim().trim_start_matches("https://").trim_end_matches('/');
    let host = s.split(['/', '?', ':']).next().unwrap_or("");
    (!s.contains("://") && !s.contains(char::is_whitespace) && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.chars().all(|c| c.is_alphanumeric() || "-.".contains(c))).then(|| format!("https://{s}"))
}
fn host(url: &str) -> &str { url.trim_start_matches("https://").trim_start_matches("www.") }

// ---- What they say ----

pub const WINDS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
pub const HEALTH: [&str; 4] = ["All well", "Small trouble", "Big trouble", "Down"];
pub const SUN: [&str; 5] = ["Low", "Moderate", "High", "Very high", "Extreme"];
/// The steps of the World Health Organization.
fn burning(uv: f64) -> &'static str { SUN[[3., 6., 8., 11.].iter().filter(|s| uv.round() >= **s).count()] }
fn wind(from: f64) -> &'static str { WINDS[(from.rem_euclid(360.) / 45.).round() as usize % 8] }
fn gone(k: f32) -> String { format!("{:.0}%", (k * 100.).floor()) }
/// How much of the day, the week, the month and the year is over.
fn over(now: i64) -> [f32; 4] {
    let (today, hours) = (now.div_euclid(DAY), now.rem_euclid(DAY) as f32 / DAY as f32);
    let (y, m, d) = civil(today);
    let part = |past: i64, all: i64| (past as f32 + hours) / all as f32;
    [hours, part(weekday(today), 7), part(d - 1, calendar::month_length(y, m)), part(today - days(y, 1, 1), days(y + 1, 1, 1) - days(y, 1, 1))]
}
/// How far away a day is.
pub fn until(day: i64, now: i64) -> String { match day - now.div_euclid(DAY) { 0 => t("Today").into(), 1 => t("Tomorrow").into(), n => f("{} days", &[&n]) } }
/// The ones that have not passed, the nearest first.
pub fn coming(s: &[store::Typed], now: i64) -> Vec<&store::Typed> { let mut v: Vec<_> = s.iter().filter(|c| c.at.div_euclid(DAY) >= now.div_euclid(DAY)).collect(); v.sort_by_key(|c| c.at); v }
pub fn long_date(day: i64) -> String { let (_, m, d) = civil(day); words::full_date(crate::calendar::weekday(day) as usize, d, m as usize - 1, true, false) }
fn since(minutes: u64) -> String { match minutes / 1440 { 0 => usage::long(minutes * 60), d => f("{}d {}h", &[&d, &(minutes / 60 % 24)]) } }
fn fast(bits: u64) -> String { if bits >= 1_000_000_000 { format!("{} Gbit/s", (bits as f64 / 1e8).round() / 10.) } else { format!("{} Mbit/s", bits / 1_000_000) } }
fn file(p: &str) -> &str { p.rsplit('\\').next().unwrap_or(p) }
fn say(text: impl Into<String>, more: impl Into<String>) -> Brief { Brief { text: text.into(), more: more.into(), ..Default::default() } }
fn short(s: &str) -> String { board::short(s, 18) }

impl Facts {
    /// As `Data::brief`, for the ones that are known here.
    pub fn brief(&self, name: &str, events: &[Event], now: i64) -> Option<Brief> {
        let (wait, none) = (|| say("\u{2026}", ""), || say("\u{2014}", t("No answer")));
        let first = |v: &Option<Vec<Headline>>| match v { None => wait(), Some(v) => v.first().map_or_else(none, |h| say(board::short(&h.0, 28), "")) };
        let today = now.div_euclid(DAY);
        Some(match name {
            "day progress" | "month progress" | "year progress" => {
                let [d, _, m, y] = over(now);
                let (k, what) = match name { "day progress" => (d, t("of the day is over")), "month progress" => (m, t("of the month is over")), _ => (y, t("of the year is over")) };
                // A ring that is almost full turns amber, and there is nothing wrong with an evening.
                Brief { widest: "99%", part: Some(k), calm: true, ..say(gone(k), what) }
            }
            "week" => say(f("Week {}", &[&calendar::week(today)]), f("Day {} of the year", &[&(today - days(civil(today).0, 1, 1) + 1)])),
            "today" => match events.iter().filter(|e| !e.all_day && e.end > now && e.start.div_euclid(DAY) <= today).min_by_key(|e| e.start) { Some(e) => say(short(&e.title), if e.start <= now { f("until {}", &[&board::hour(e.end)]) } else { board::hour(e.start) }), None => say("\u{2014}", t("Nothing more today")) },
            "uptime" => say(since(unsafe { GetTickCount64() } / 60_000), t("since Windows started")),
            "drives" => match self.drives.iter().max_by(|a, b| (a.1 as f64 / a.2 as f64).total_cmp(&(b.1 as f64 / b.2 as f64))) { None => wait(), Some((n, used, all)) => { let k = *used as f32 / *all as f32; Brief { part: Some(k), ..say(format!("{n} {:.0}%", k * 100.), f("{} GB free", &[&format!("{:.0}", board::gb(all - used))])) } } },
            "power plan" => match self.plans.0.iter().find(|p| p.0 == self.plans.1) { Some(p) => say(short(&p.1), t("Power plan")), None => wait() },
            _ if accounts::known(name) => accounts::brief(self.accounts.get(name)),
            "most read" => first(&self.read),
            "free games" | "game deals" => match if name == "free games" { &self.games } else { &self.deals } { None => wait(), Some(v) => v.first().map_or_else(none, |o| say(board::short(&o.name, 28), o.price.clone())) },
            "launches" => match &self.launches { None => wait(), Some(v) => v.iter().find(|l| l.at >= now).map_or_else(none, |l| say(left(l, now), l.what.clone())) },
            "speed test" => match self.speed { Speed::New => say("", t("Click to measure")), Speed::Busy => say("\u{2026}", t("Measuring")), Speed::Lost => none(), Speed::Known(s) => say(fast(s as u64), t("Internet speed")) },
            "services" => match &self.up { None => wait(), Some(v) if v.iter().all(|s| s.2.is_none()) => none(), Some(v) => match v.iter().filter(|s| s.2.is_some_and(|h| h > 0)).max_by_key(|s| s.2) { Some(s) => Brief { part: Some(1.), ..say(s.0, t(HEALTH[s.2.unwrap_or(0) as usize])) }, None => say(t("All well"), t("Big services")) } },
            "connection" => match &self.link { None => wait(), Some(l) if l.name.is_empty() => say("\u{2014}", t("Not connected")), Some(l) => say(short(&l.name), if let Some(b) = l.bars { f("Signal {} of 5", &[&b]) } else { fast(l.speed) }) },
            "internet address" => match self.address.as_deref() { None => wait(), Some("") => none(), Some(a) => say(a, t("Internet address")) },
            "response time" => match self.pings.last() { None => wait(), Some(None) => none(), Some(Some(ms)) => Brief { widest: "999 ms", ..say(format!("{ms} ms"), t("Response time")) } },
            "holidays" => match self.holidays.as_deref() { None => wait(), Some(v) => match v.iter().find(|h| h.0 >= today) { Some((d, n)) => say(until(*d, now), n.clone()), None => none() } },
            "recent files" | "downloads" => match if name == "downloads" { &self.downloads } else { &self.recent } { None => wait(), Some(v) => v.first().map_or_else(|| say("\u{2014}", t("Nothing here yet")), |p| say(short(file(p)), "")) },
            "notes" => self.notes.last().map_or_else(|| say("\u{2014}", t("Nothing written yet")), |n| say(short(n), "")),
            "hacker news" => first(&self.hacker),
            "on this day" => first(&self.past),
            "earthquakes" => match &self.quakes { None => wait(), Some(v) => v.first().map_or_else(none, |q| say(format!("M {:.1}", q.size), q.place.clone())) },
            "releases" => match &self.releases { None => say("\u{2014}", t("Type github and a repository in search")), Some(v) => v.first().map_or_else(none, |r| say(short(&r.1), r.0.clone())) },
            "websites" => match &self.sites { None => say("\u{2014}", t("Type website and an address in search")), Some(v) => match v.iter().find(|s| s.1.is_none()) { Some(s) => Brief { part: Some(1.), ..say(short(host(&s.0)), t("does not answer")) }, None => say(f("{} online", &[&v.len()]), v.iter().map(|s| host(&s.0)).collect::<Vec<_>>().join("  \u{2022}  ")) } },
            "forecast" | "next hours" | "weather details" | "rain" | "wind" | "uv" => match (&self.sky, name) {
                (None, _) => say("\u{2014}", t("Search \u{201C}weather Rome\u{201D}")),
                (Some(o), "forecast") => match o.days.get(1) { Some((_, icon, low, high, _)) => say(format!("{icon} {high}\u{B0}"), f("Tomorrow, {}\u{B0} to {}\u{B0}", &[low, high])), None => none() },
                (Some(o), "weather details") => say(format!("{:.0}\u{B0}", o.feels.round() + 0.), f("Feels like, humidity {}%", &[&o.damp])),
                (Some(o), "next hours") => o.hours.first().map_or_else(none, |h| say(format!("{} {}\u{B0}", h.1, h.2), f("at {}", &[&board::hour(h.0)]))),
                (Some(o), "rain") => { let k = o.rain.iter().take(3).fold(0f32, |a, v| a.max(*v)); Brief { widest: "\u{1F327}\u{FE0F} 99%", ..say(format!("\u{1F327}\u{FE0F} {:.0}%", k * 100.), t("Chance of rain in the next three hours")) } }
                (Some(o), "wind") => say(format!("{:.0} km/h", o.wind), f("From {}, gusts of {} km/h", &[&t(wind(o.from)), &o.gusts.round()])),
                (Some(o), _) => say(format!("UV {:.0}", o.uv), t(burning(o.uv))),
            },
            _ => return None,
        })
    }
    /// As `Data::details`, on top of what the bar says. `place` is the city of the weather.
    pub fn details(&self, name: &str, d: Details, events: &[Event], place: &str, now: i64) -> Details {
        let link = |h: &Headline| Row { act: Some(Act::Open(h.1.clone())), ..Row::new(h.0.clone(), "") };
        let run = |a| Some(Act::Run(a));
        let list = |d: Details, from: &str, v: &Option<Vec<Headline>>| match v { Some(v) if !v.is_empty() => Details { title: format!("{}  \u{2022}  {from}", d.title), big: String::new(), note: String::new(), rows: v.iter().map(link).collect(), ..d }, _ => d };
        let hint = |d: Details, what: &str, start: &'static str| Details { rows: vec![Row { act: run(Action::Type(start)), ..Row::new(what, "") }], ..d };
        let today = now.div_euclid(DAY);
        match name {
            "day progress" | "month progress" | "year progress" => Details { part: None, rows: ["Day", "Week", "Month", "Year"].iter().zip(over(now)).map(|(n, k)| Row { part: Some(k), ..Row::new(t(n), gone(k)) }).collect(), ..d },
            "week" => Details { rows: (0..7).map(|i| { let day = today - weekday(today) + i; let mut on = events.iter().filter(|e| e.start < (day + 1) * DAY && e.end > day * DAY); let first = on.next(); let (_, m, n) = civil(day);
                Row { note: first.map_or(String::new(), |e| match on.count() { 0 => e.title.clone(), n => f("{} and {} more", &[&e.title, &n]) }), ..Row::new(words::full_date(i as usize, n, m as usize - 1, false, true), if day == today { t("Today") } else { "" }) } }).collect(), ..d },
            "today" => { let rows: Vec<_> = events.iter().filter(|e| e.start < (today + 1) * DAY && e.end > today * DAY).take(8).map(|e| Row { note: if e.all_day { String::new() } else { format!("{} \u{2013} {}", board::hour(e.start), board::hour(e.end)) }, ..Row::new(e.title.clone(), if e.all_day { t("All day") } else if e.start <= now && e.end > now { t("Now") } else { "" }) }).collect(); if rows.is_empty() { d } else { Details { big: String::new(), note: long_date(today), rows, ..d } } }
            "uptime" => { let up = (unsafe { GetTickCount64() } / 60_000) as i64; Details { note: f("Since {}", &[&crate::ask::when(now - up, false)]), rows: vec![Row { note: t("Only a restart starts Windows afresh").into(), ..Row::new(t("Good to know"), "") }], ..d } }
            "drives" => Details { big: String::new(), note: String::new(), part: None, rows: self.drives.iter().map(|(n, used, all)| Row { act: run(Action::Open(format!("{n}\\"))), note: f("{} of {} GB", &[&format!("{:.0}", board::gb(*used)), &format!("{:.0}", board::gb(*all))]), part: Some(*used as f32 / *all as f32), ..Row::new(n.clone(), f("{} GB free", &[&format!("{:.0}", board::gb(all - used))])) }).collect(), ..d },
            "power plan" => Details { big: String::new(), note: String::new(), rows: self.plans.0.iter().map(|p| Row { act: Some(Act::Plan(p.0)), ..Row::new(p.1.clone(), if p.0 == self.plans.1 { t("On") } else { "" }) }).collect(), ..d },
            _ if accounts::known(name) => accounts::details(name, d, self.accounts.get(name)),
            "most read" => Details { title: d.title.clone(), ..list(d, "", &self.read) }, // its name says who counted
            "free games" | "game deals" => {
                let (all, by, home) = if name == "free games" { (&self.games, "GamerPower", "https://www.gamerpower.com/") } else { (&self.deals, "CheapShark", "https://www.cheapshark.com/") };
                let Some(v) = all.as_ref().filter(|v| !v.is_empty()) else { return d };
                Details { big: String::new(), note: String::new(), rows: v.iter().map(|o| Row { note: o.more.clone(), act: run(Action::Open(o.link.clone())), ..Row::new(o.name.clone(), o.price.clone()) }).chain([Row { act: run(Action::Open(home.into())), ..Row::new(f("By {}", &[&by]), "\u{203A}") }]).collect(), ..d }
            }
            "launches" => match &self.launches { Some(v) if v.iter().any(|l| l.at >= now) => Details { big: String::new(), note: f("By {}", &[&"The Space Devs"]), rows: v.iter().filter(|l| l.at >= now).take(6).map(|l| Row { note: [if l.sure { crate::ask::when(l.at, false) } else { long_date(l.at.div_euclid(DAY)) }, l.rocket.clone()].join("  \u{2022}  "), ..Row::new(l.what.clone(), left(l, now)) }).collect(), ..d }, _ => d },
            "speed test" => Details { note: match self.speed { Speed::Known(_) => t("Downloaded from Cloudflare").into(), Speed::Lost => t("No answer").into(), Speed::Busy => t("Measuring").into(), Speed::New => String::new() }, rows: vec![Row { note: t("It downloads up to 85 MB").into(), act: (self.speed != Speed::Busy).then_some(Act::Speed), ..Row::new(if self.speed == Speed::New { t("Measure") } else { t("Measure again") }, "") }], ..d },
            "services" => match &self.up { Some(v) => { let mut v = v.clone(); v.sort_by_key(|s| std::cmp::Reverse(s.2)); Details { big: String::new(), note: t("By their own status pages").into(), part: None, rows: v.iter().map(|s| Row { act: run(Action::Open(format!("https://{}", s.1))), ..Row::new(s.0, s.2.map_or(t("No answer"), |h| t(HEALTH[h as usize]))) }).collect(), ..d } } None => d },
            "connection" => match &self.link { Some(l) if !l.name.is_empty() => Details { big: l.name.clone(), note: if l.wireless { "Wi-Fi" } else { t("Cable") }.into(), rows: l.bars.map(|b| Row { part: Some((b as f32 / 5.).min(0.9)), ..Row::new(t("Signal"), f("{} of 5", &[&b])) }).into_iter().chain([Row::new(t("Speed"), fast(l.speed)), Row { act: run(Action::Copy(l.address.clone())), ..Row::new(t("Address in this network"), l.address.clone()) }]).collect(), ..d }, _ => d },
            "internet address" => match self.address.as_deref() { Some(a) if !a.is_empty() => Details { note: t("What websites see. Asked from ipify.org").into(), rows: vec![Row { act: run(Action::Copy(a.into())), ..Row::new(t("Copy"), "") }], ..d }, _ => d },
            "response time" => {
                let ok: Vec<u32> = self.pings.iter().flatten().copied().collect();
                let most = ok.iter().copied().max().unwrap_or(1).max(40) as f32;
                let rows = if ok.is_empty() { vec![] } else { vec![Row::new(t("Average"), format!("{} ms", ok.iter().sum::<u32>() / ok.len() as u32)), Row::new(t("Lost"), format!("{:.0}%", (self.pings.len() - ok.len()) as f32 * 100. / self.pings.len() as f32))] };
                Details { note: t("To a server of Cloudflare and back").into(), past: [vec![0.; 40 - self.pings.len().min(40)], self.pings.iter().map(|p| p.unwrap_or(0) as f32 / most).collect()].concat(), rows, ..d }
            }
            "holidays" => match self.holidays.as_deref() { Some(v) if !v.is_empty() => Details { title: format!("{}  \u{2022}  Nager.Date", d.title), rows: v.iter().filter(|h| h.0 >= today).take(6).map(|(day, n)| Row { note: long_date(*day), ..Row::new(n.clone(), until(*day, now)) }).collect(), big: String::new(), note: String::new(), ..d }, _ => d },
            "recent files" | "downloads" => match if name == "downloads" { &self.downloads } else { &self.recent } { Some(v) if !v.is_empty() => Details { big: String::new(), note: String::new(), rows: v.iter().map(|p| Row { act: run(Action::Open(p.clone())), ..Row::new(file(p), "") }).collect(), ..d }, _ => d },
            "notes" => { let skip = self.notes.len().saturating_sub(LIST); Details { big: String::new(), note: if self.notes.is_empty() { d.note } else { String::new() }, rows: self.notes[skip..].iter().map(|n| Row::new(n.clone(), "")).chain([Row { act: run(Action::Note(String::new())), ..Row::new(t("Open your notes"), "\u{203A}") }]).collect(), ..d } }
            "hacker news" => list(d, "ycombinator.com", &self.hacker),
            "on this day" => list(d, "Wikipedia", &self.past),
            "earthquakes" => match &self.quakes { Some(v) if !v.is_empty() => Details { title: format!("{}  \u{2022}  USGS", d.title), big: String::new(), note: t("The strongest of the last 24 hours").into(), rows: v.iter().map(|q| Row { act: run(Action::Open(q.link.clone())), note: q.place.clone(), ..Row::new(format!("M {:.1}", q.size), board::hour(q.at)) }).collect(), ..d }, _ => d },
            "releases" => match &self.releases { Some(v) if !v.is_empty() => Details { title: format!("{}  \u{2022}  GitHub", d.title), big: String::new(), note: String::new(), rows: v.iter().map(|r| Row { act: run(Action::Open(r.2.clone())), ..Row::new(r.0.clone(), short(&r.1)) }).collect(), ..d }, None => hint(d, t("Follow a repository\u{2026}"), "github "), _ => d },
            "websites" => match &self.sites { Some(v) => Details { big: String::new(), note: String::new(), part: None, rows: v.iter().map(|(u, ms)| Row { act: run(Action::Open(u.clone())), ..Row::new(host(u), ms.map_or(t("No answer").into(), |m| format!("{m} ms"))) }).chain([Row { act: run(Action::Type("website ")), ..Row::new(t("Add or remove one\u{2026}"), "") }]).collect(), ..d }, None => hint(d, t("Add a website\u{2026}"), "website ") },
            "forecast" | "next hours" | "weather details" | "rain" | "wind" | "uv" => {
                let Some(o) = &self.sky else { return hint(d, t("Choose a place\u{2026}"), "weather ") };
                let d = Details { title: format!("{}  \u{2022}  {place}  \u{2022}  Open-Meteo", d.title), ..d };
                match name {
                    "forecast" => Details { big: String::new(), note: String::new(), rows: o.days.iter().map(|(day, icon, low, high, rain)| Row { note: if *rain >= 10 { f("Rain {}%", &[rain]) } else { String::new() }, ..Row::new(if *day == today { t("Today").into() } else { words::day(weekday(*day) as usize).to_string() }, format!("{icon} {low}\u{B0} \u{2013} {high}\u{B0}")) }).collect(), ..d },
                    "next hours" => Details { big: String::new(), note: String::new(), rows: o.hours.iter().zip(&o.rain).map(|(h, k)| Row { note: if *k >= 0.1 { f("Rain {}%", &[&(k * 100.).round()]) } else { String::new() }, ..Row::new(board::hour(h.0), format!("{} {}\u{B0}", h.1, h.2)) }).collect(), ..d },
                    "rain" => Details { past: o.rain.clone(), ..d },
                    "uv" => Details { rows: vec![Row::new(t("Most today"), format!("{:.0}, {}", o.most_uv, t(burning(o.most_uv)).to_lowercase()))], ..d },
                    "wind" => Details { note: String::new(), rows: vec![Row::new(t("From"), t(wind(o.from))), Row::new(t("Gusts"), format!("{:.0} km/h", o.gusts))], ..d },
                    _ => Details { note: t("Feels like").into(), rows: vec![Row::new(t("Humidity"), format!("{:.0}%", o.damp)), Row::new(t("Wind"), format!("{:.0} km/h", o.wind)), Row::new(t("Air pressure"), format!("{:.0} hPa", o.pressure)), Row::new(t("UV index"), format!("{:.0}", o.uv))], ..d },
                }
            }
            _ => d,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn how_much_is_over() {
        let at = |y, m, d, h: i64| days(y, m, d) * DAY + h * 60;
        assert_eq!(over(at(2026, 6, 1, 12)), [0.5, 0.5 / 7., 0.5 / 30., 151.5 / 365.]); // a Monday
        assert_eq!(over(at(2028, 1, 1, 0)), [0., 5. / 7., 0., 0.]); // a leap year that starts on a Saturday
        assert!(over(at(2026, 12, 31, 23) + 59)[3] < 1. && gone(over(at(2026, 12, 31, 23) + 59)[3]) == "99%");
    }
    #[test] fn reads_the_answers() {
        assert_eq!(feasts(r#"[{"date":"2027-01-01","localName":"Jour de l'an","global":true},{"date":"2027-03-26","localName":"Vendredi saint","global":false},{"date":"bad","localName":"x"}]"#).unwrap(), [(days(2027, 1, 1), "Jour de l'an".into())]);
        let q = shaken(r#"{"features":[{"properties":{"mag":4.6,"place":"a","time":60000,"url":"https://a"}},{"properties":{"mag":6,"place":"b","time":0,"url":"https://b"}},{"properties":{"mag":9,"place":"c","time":0,"url":"file:///c"}}]}"#).unwrap();
        assert_eq!(q.iter().map(|q| (q.size, q.place.as_str())).collect::<Vec<_>>(), [(6., "b"), (4.6, "a")]);
        assert_eq!(years(r#"{"selected":[{"text":"It began","year":1999,"pages":[{"title":"x"},{"content_urls":{"desktop":{"page":"https://a/b"}}}]},{"text":"no page","year":1,"pages":[]}]}"#, "selected").unwrap(), [("1999  It began".into(), "https://a/b".to_string())]);
        assert!(feasts("<html>").is_err() && shaken("[]").is_err());
    }
    #[test] fn websites() {
        assert_eq!(["example.com", " https://example.com/ ", "a.b.org/x?y=1", "localhost", "http://example.com", "two words.com", "file:///c:/x.y", ""].map(site), [Some("https://example.com".into()), Some("https://example.com".into()), Some("https://a.b.org/x?y=1".into()), None, None, None, None, None]);
    }
    #[test] fn words_for_numbers() {
        assert_eq!([0., 2.4, 2.6, 6., 9., 12.].map(burning), ["Low", "Low", "Moderate", "High", "Very high", "Extreme"]);
        assert_eq!([0., 44., 200., 350., 359.].map(wind), ["N", "NE", "S", "N", "N"]);
        assert_eq!([90, 1500].map(since), ["1h 30m", "1d 1h"]);
        assert_eq!([100_000_000, 2_500_000_000].map(fast), ["100 Mbit/s", "2.5 Gbit/s"]);
    }
    #[test] fn games_and_rockets() {
        let g = gifts(r#"[{"title":"Portal (Epic Games) Giveaway","end_date":"2026-12-30 23:59:00","open_giveaway_url":"https://www.gamerpower.com/open/p"},{"title":"Bad","end_date":"N/A","open_giveaway_url":"http://x"},{"title":"Two","end_date":"N/A","open_giveaway_url":"https://y"}]"#).unwrap();
        assert_eq!(g.iter().map(|o| (o.name.as_str(), o.more.is_empty())).collect::<Vec<_>>(), [("Portal (Epic Games)", false), ("Two", true)]);
        let c = cheap(r#"[{"title":"Disco","salePrice":"3.99","normalPrice":"39.99","savings":"90.02","dealID":"a%3D"}]"#).unwrap();
        assert_eq!((c[0].price.as_str(), c[0].more.as_str(), c[0].link.as_str()), ("3.99 USD", "90% off, was 39.99 USD", "https://www.cheapshark.com/redirect?dealID=a%3D"));
        let r = rockets(r#"{"results":[{"name":"Falcon 9 | Starlink","net":"2026-12-30T01:28:00Z","net_precision":{"id":0}},{"name":"Vega","net":"2026-12-31T00:00:00Z","net_precision":{"id":7}},{"name":"Ariane 6","net":"2027-01-02T00:00:00Z","net_precision":{"id":5}}]}"#, 60).unwrap();
        assert_eq!(r.iter().map(|l| (l.rocket.as_str(), l.what.as_str(), l.sure)).collect::<Vec<_>>(), [("Falcon 9", "Starlink", true), ("", "Ariane 6", false)]);
        assert_eq!(left(&r[0], days(2026, 12, 29) * DAY + 23 * 60 + 28), usage::long(3 * 3600));
    }
    /// Asks this PC and every website: cargo test every_source -- --ignored --nocapture
    #[test] #[ignore] fn every_source() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
        let s = Settings { repos: vec!["microsoft/terminal".into()], sites: vec!["https://example.com".into(), "https://nothing.invalid".into()], ..Default::default() };
        let (mut f, mut bad) = (Facts::default(), vec![]);
        for (n, ..) in board::BRIEF { if let Some((_, _, ask)) = source(n, &s, false) { let at = Instant::now(); let ok = ask()(&mut f); println!("{n}: {ok} in {:?}, {} lines", at.elapsed(), f.details(n, Details::default(), &[], "", calendar::now()).rows.len()); if !ok { bad.push(n); } } }
        println!("{:?}", plans().0);
        assert!(bad.is_empty(), "{bad:?}");
    }
}
