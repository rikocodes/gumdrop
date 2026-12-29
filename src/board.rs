//! The board that opens from the clock: calendar, weather, PC load, to-dos and your own widgets.
//! Nothing on it updates while it is closed. Only calendars are read then, to announce meetings.
use crate::words::{self, f, t};
use crate::{details::{self, Details, Row}, motion::{FOLD, POP, TOUCH}, calendar::{self, civil, days, weekday, Event, DAY}, draw::*, image::Palette, notes::{Inbox, Note}, search::clock, store::{self, Settings}};
use crate::{facts::{self, Facts, Outside}, github::{self, Repo}, moon};
use std::{collections::{HashMap, HashSet}, sync::{mpsc::*, Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Data::Json::*, Foundation::Uri, Win32::{Foundation::*, NetworkManagement::IpHelper::*, Networking::WinHttp::*, Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{Com::*, SystemInformation::*, Threading::GetSystemTimes}, UI::WindowsAndMessaging::PostMessageW}};

pub const WIDTH: f32 = 700.;
const PAD: f32 = 12.;
const LEFT: f32 = 292.;
const HALF: f32 = 184.;
const TALL: f32 = 84.;
const SPACE: f32 = 8.;
pub const TODOS: usize = 8;
const OWN: usize = 6; // custom widgets
const POINTS: usize = 40;
const WHITE: [f32; 3] = [1.; 3];
const TIMERS: [u32; 3] = [5, 15, 25];

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Card { pub title: String, pub text: String, pub note: String }
/// One of the next hours: its minute since 1970 in that city, a small picture and the degrees.
pub type Hour = (i64, String, i32);
/// How clean the air is on the European scale, and what is in it, in micrograms: fine dust, coarse dust, ozone and nitrogen dioxide.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Air { pub index: f64, pub parts: [f64; 4], /* grains in a cubic metre, for each of `POLLEN`, and None where nobody counts them */ pub pollen: [Option<f64>; 6] }
pub const POLLEN: [&str; 6] = ["Grass", "Birch", "Alder", "Olive", "Mugwort", "Ragweed"];
/// All that is known about the weather in a city.
#[derive(Clone, Default, Debug)]
pub struct Sky { card: Card, sun: Vec<(i64, bool)>, hours: Vec<Hour>, air: Option<Air>, outside: Option<Outside> }
#[derive(Clone, Default)]
pub struct Data {
    cpu: Vec<f32>, graphics: Option<(f32, Option<f32>)>, limits: Vec<crate::limits::Limit>, memory: (u64, u64), disk: (u64, u64), net: (u64, u64),
    traffic: Vec<u64>, rate: Option<(String, Option<f64>)>, sun: Vec<(i64, bool)>, // the pair of currencies and its rate, and when the sun comes (true) and goes
    weather: Card, hours: Vec<Hour>, air: Option<Air>, busy: Vec<crate::busy::App>, news: Option<(String, Vec<crate::news::Headline>)>, repos: Option<Vec<Repo>>, events: Vec<Event>, calendar_note: String, own: Vec<Card>, facts: Facts,
}
/// A reading for the bar: the name the settings use, its name on the screen, its sign and its place in `GROUPS`.
pub type Kind = (&'static str, &'static str, &'static str, usize);
pub const GROUPS: [&str; 7] = ["This PC", "Time and plans", "Weather", "The world", "Files and tools", "Switches", "Your accounts"];
/// All of them. The first five need a look every few seconds, see `run`.
pub const BRIEF: [Kind; 101] = [
    ("processor", "Processor", "\u{EEA1}", 0), ("graphics card", "Graphics card", "\u{E950}", 0), ("memory", "Memory", "\u{EEA0}", 0), ("disk", "Disk", "\u{EDA2}", 0), ("network", "Network", "\u{E896}", 0), ("battery", "Battery", "\u{EBA7}", 0), ("devices", "Bluetooth battery", "\u{E702}", 0), ("busiest apps", "Busiest apps", "\u{E9D9}", 0), ("memory apps", "Apps by memory", "\u{E9D9}", 0), ("uptime", "Time since start", "\u{E72C}", 0), ("drives", "Drives", "\u{EDA2}", 0), ("connection", "Connection", "\u{E701}", 0), ("speed test", "Internet speed", "\u{EC4A}", 0), ("internet address", "Internet address", "\u{EC27}", 0), ("response time", "Response time", "\u{EC4A}", 0), ("power plan", "Power plan", "\u{E945}", 0),
    ("date", "Date", "\u{E787}", 1), ("world clock", "World clock", "\u{E774}", 1), ("next event", "Next event", "\u{E8BF}", 1), ("today", "Today\u{2019}s events", "\u{E8BF}", 1), ("week", "Week", "\u{E8C0}", 1), ("to-dos", "To-dos", "\u{E73A}", 1), ("timer", "Timer", "\u{E916}", 1), ("pomodoro", "Pomodoro", "\u{E7C1}", 1), ("countdown", "Countdown", "\u{E823}", 1), ("breaks", "Break reminder", crate::panel::CUP, 1), ("screen time", "Screen time", "\u{E916}", 1), ("day progress", "Day progress", "\u{EB05}", 1), ("month progress", "Month progress", "\u{EB05}", 1), ("year progress", "Year progress", "\u{EB05}", 1), ("habits", "Habits", "\u{E73E}", 1), ("water", "Water", "\u{EB42}", 1), ("holidays", "Holidays", "\u{E76E}", 1),
    ("weather", "Weather", "", 2), ("forecast", "Forecast", "", 2), ("next hours", "Next hours", "", 2), ("weather details", "Weather details", "\u{E9CA}", 2), ("rain", "Chance of rain", "", 2), ("wind", "Wind", "", 2), ("uv", "UV index", "", 2), ("sun", "Sunrise and sunset", "\u{E706}", 2), ("air quality", "Air quality", "\u{EB42}", 2), ("pollen", "Pollen", "\u{E8BE}", 2), ("moon", "Moon", "", 2),
    ("currencies", "Currencies", "\u{E8AB}", 3), ("headlines", "Headlines", "\u{E736}", 3), ("hacker news", "Hacker News", "\u{E8F3}", 3), ("on this day", "On this day", "\u{E81C}", 3), ("most read", "Most read on Wikipedia", "\u{E82D}", 3), ("earthquakes", "Earthquakes", "\u{E909}", 3), ("free games", "Free games", "\u{E7FC}", 3), ("game deals", "Game deals", "\u{E8EC}", 3), ("launches", "Rocket launches", "\u{E909}", 3), ("AI limits", "AI limits", "\u{E99A}", 3), ("github", "GitHub", "\u{E734}", 3), ("releases", "GitHub releases", "\u{E8EC}", 3), ("websites", "Websites", "\u{E95E}", 3), ("services", "Big services", "\u{E753}", 3),
    ("notes", "Notes", "\u{E70B}", 4), ("clipboard", "Clipboard", "\u{E77F}", 4), ("recent files", "Recent files", "\u{E8A5}", 4), ("downloads", "Downloads", "\u{E896}", 4), ("recycle bin", "Recycle Bin", "\u{E74D}", 4), ("workspaces", "Workspaces", "\u{E737}", 4), ("screenshot", "Screenshot", "\u{E722}", 4), ("colour picker", "Colour picker", "\u{EF3C}", 4), ("on-screen keyboard", "On-screen keyboard", "\u{E765}", 4), ("show desktop", "Show desktop", "\u{E7F4}", 4), ("task view", "Task view", "\u{E7C4}", 4), ("task manager", "Task Manager", "\u{E9D9}", 4), ("record", "Record the screen", "\u{E7C8}", 4), ("emoji", "Emoji", "\u{E899}", 4), ("voice typing", "Voice typing", "\u{F12E}", 4), ("lock", "Lock", "\u{E72E}", 4),
    ("volume", "Volume", "\u{E767}", 5), ("wi-fi", "Wi-Fi", "\u{E701}", 5), ("bluetooth", "Bluetooth", "\u{E702}", 5), ("second screen", "Second screen", "\u{EBC6}", 5), ("microphone", "Microphone", "\u{E720}", 5), ("brightness", "Screen brightness", "\u{E793}", 5), ("keep awake", "Keep awake", crate::panel::CUP, 5), ("do not disturb", "Do not disturb", "\u{EA8F}", 5), ("night light", "Night light", "\u{EC46}", 5), ("dark mode", "Dark mode", "\u{E708}", 5), ("notifications", "Notifications", "\u{EA8F}", 5),
    ("gmail", "Gmail", "\u{E715}", 6), ("steam friends", "Steam friends", "\u{E7FC}", 6), ("football", "Football", "\u{E774}", 6), ("sales", "All sales", "\u{EAFC}", 6), ("stripe", "Stripe", "\u{E8C7}", 6), ("polar", "Polar", "\u{E774}", 6), ("paddle", "Paddle", "\u{E7BF}", 6), ("dodo payments", "Dodo Payments", "\u{E719}", 6), ("gumroad", "Gumroad", "\u{E8EC}", 6), ("stocks", "Stocks", "\u{E9D2}", 6), ("plausible", "Plausible", "\u{EB05}", 6), ("dub", "Dub", "\u{E71B}", 6), ("linear", "Linear", "\u{EADF}", 6), ("github inbox", "GitHub inbox", "\u{E715}", 6), ("supabase", "Supabase", "\u{EE94}", 6), ("youtube", "YouTube", "\u{E714}", 6),
];
/// The ones that mean something on this PC.
pub fn briefs() -> impl Iterator<Item = (usize, &'static Kind)> { let battery = crate::status::battery().is_some(); BRIEF.iter().enumerate().filter(move |b| battery || b.1.0 != "battery") }
/// Its name on the screen. The names above are for the settings file.
pub fn label(name: &str) -> &'static str { BRIEF.iter().find(|b| b.0 == name).map_or("", |b| b.1) }
/// The sign in a list. In the bar the weather and the moon are small pictures instead.
pub fn mark(k: &Kind) -> &'static str { match k.0 { "moon" => "\u{E708}", _ if k.2.is_empty() => "\u{E753}", _ => k.2 } }
/// The ones that come with the weather of a city.
pub const SKY: [&str; 10] = ["pollen", "next hours", "weather", "sun", "air quality", "forecast", "weather details", "rain", "wind", "uv"];
/// Whether a question is one for that reading. Some have more behind the name, such as the language.
fn about(question: &str, name: &str) -> bool { question.strip_prefix(name).is_some_and(|r| r.is_empty() || r.starts_with(' ')) }
/// Whether `typed` is the start of its name, in English or as shown.
pub fn called(name: &str, typed: &str) -> bool { let q = words::fold(typed); name.to_lowercase().starts_with(&q) || words::fold(t(label(name))).starts_with(&q) }
/// One of them, ready to draw: the widest text it gets, so the bar does not wobble, more to say under the mouse, and a part or a past to show.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Brief { pub calm: bool, /* a full ring is nothing to look out for */ pub sign: &'static str, pub text: String, pub widest: &'static str, pub more: String, pub part: Option<f32>, pub past: Vec<f32> }
pub const PAST: usize = 10;
impl Data {
    pub fn events(&self) -> &[Event] { &self.events }
    pub fn weather(&self) -> &Card { &self.weather }
    pub fn hours(&self) -> &[Hour] { &self.hours }
    /// A card as a few characters.
    pub fn brief(&self, name: &str) -> Option<Brief> {
        let text = |t: &str| t.chars().take(14).collect::<String>();
        let part = |v: (u64, u64)| { let k = v.0 as f32 / v.1.max(1) as f32; Brief { text: if v.1 == 0 { "\u{2026}".into() } else { format!("{:.0}%", k * 100.) }, widest: "99%", more: f("{} of {} GB", &[&format!("{:.0}", gb(v.0)), &format!("{:.0}", gb(v.1))]), part: Some(k), ..Default::default() } };
        let b = match name {
            "processor" => {
                let past = (0..PAST).map(|i| (self.cpu.len() + i).checked_sub(PAST).map_or(0., |i| self.cpu[i])).collect();
                Brief { text: self.cpu.last().map_or("\u{2026}".into(), |v| format!("{:.0}%", v * 100.)), widest: "99%", more: t("Processor").into(), past, ..Default::default() }
            }
            "graphics card" => {
                let (k, warm) = self.graphics?;
                let load = format!("{:.0}%", k * 100.);
                Brief { text: warm.map_or(load.clone(), |w| format!("{load}  {w:.0}\u{B0}")), widest: if warm.is_some() { "99%  99\u{B0}" } else { "99%" }, more: t("Graphics card").into(), part: Some(k), ..Default::default() }
            }
            // The one closest to its end, and all of them under the mouse.
            "AI limits" => match self.limits.iter().max_by(|a, b| a.used.total_cmp(&b.used)) {
                None => Brief { text: "\u{2014}".into(), more: t("No limits seen yet").into(), ..Default::default() },
                Some(l) => Brief { text: format!("{:.0}%", l.used), widest: "99%", part: Some((l.used / 100.).min(1.) as f32), more: crate::limits::told(&self.limits, calendar::now()), ..Default::default() },
            },
            "memory" => part(self.memory),
            "disk" => part(self.disk),
            // Next to the most of the last minute. A few kilobytes are always on their way, and stay low.
            "network" => Brief { text: speed(self.net.0), widest: "99.9 MB/s", past: { let last = &self.traffic[self.traffic.len().saturating_sub(PAST)..]; let most = last.iter().fold(200_000, |a, v| a.max(*v)) as f32 / 0.9; (0..PAST).map(|i| (last.len() + i).checked_sub(PAST).map_or(0., |i| last[i] as f32 / most)).collect() }, more: f("{} up", &[&speed(self.net.1)]), ..Default::default() },
            "weather" => Brief { text: self.weather.text.clone(), more: self.weather.note.clone(), ..Default::default() },
            "currencies" => match &self.rate {
                Some((pair, Some(r))) => { let (a, b) = pair.split_once(' ')?; let r = rate(*r); Brief { more: format!("1 {a} = {r} {b}"), text: r, ..Default::default() } }
                Some((pair, None)) => Brief { text: "\u{2014}".into(), more: format!("{pair}  \u{2022}  {}", t("No answer")), ..Default::default() },
                None => Brief { text: "\u{2026}".into(), ..Default::default() },
            },
            "next event" => {
                let now = calendar::now();
                match self.events.iter().filter(|e| !e.all_day && e.start > now).min_by_key(|e| e.start) { Some(e) => Brief { text: crate::ask::due(e.start, false, now).0, more: e.title.chars().take(40).collect(), ..Default::default() }, None => Brief { text: "\u{2014}".into(), more: t("Nothing planned").into(), ..Default::default() } }
            }
            "sun" => match self.sun.iter().find(|s| s.0 > calendar::now()) { Some((at, up)) => Brief { text: hour(*at), more: t(if *up { "Sunrise" } else { "Sunset" }).into(), ..Default::default() }, None => Brief { text: "\u{2014}".into(), more: t("Sunrise and sunset").into(), ..Default::default() } },
            "pollen" => match self.air.as_ref().map(Air::worst) { Some(Some((n, v))) => Brief { text: format!("{v:.0}"), more: if v < 1. { t("No pollen in the air").into() } else { f("{}, grains in a cubic metre", &[&t(n)]) }, ..Default::default() }, a => Brief { text: "\u{2014}".into(), more: if a.is_some() { t("Only counted in Europe") } else { t("Pollen") }.into(), ..Default::default() } },
            "air quality" => match &self.air { Some(a) => Brief { text: format!("{:.0}", a.index), widest: "99", more: t(clean(a.index)).into(), ..Default::default() }, None => Brief { text: "\u{2014}".into(), more: t("Air quality").into(), ..Default::default() } },
            "busiest apps" => match self.busy.first() { Some(a) => Brief { text: format!("{} {:.0}%", short(&a.name, 12), a.cpu * 100.), more: gigabytes(a.memory), ..Default::default() }, None => Brief { text: "\u{2026}".into(), ..Default::default() } },
            "headlines" => match &self.news { Some((_, v)) if !v.is_empty() => Brief { text: short(&v[0].0, 28), ..Default::default() }, Some(_) => Brief { text: "\u{2014}".into(), more: t("No answer").into(), ..Default::default() }, None => Brief { text: "\u{2026}".into(), ..Default::default() } },
            "moon" => { let (p, lit) = moon::phase(calendar::now()); Brief { text: format!("{} {:.0}%", moon::picture(p), lit * 100.), more: t(moon::NAMES[p]).into(), ..Default::default() } }
            "github" => match &self.repos {
                Some(v) if !v.is_empty() => Brief { text: github::count(v[0].stars), more: v[0].name.clone(), ..Default::default() },
                Some(_) => Brief { text: "\u{2014}".into(), more: t("No answer").into(), ..Default::default() },
                None => Brief { text: "\u{2014}".into(), more: t("Type github and a repository in search").into(), ..Default::default() },
            },
            // The first one is the busiest, and memory is counted apart.
            "memory apps" => match self.busy.iter().max_by_key(|a| a.memory) { Some(a) => Brief { text: format!("{} {:.1} GB", short(&a.name, 12), gb(a.memory)), more: t("The most memory").into(), ..Default::default() }, None => Brief { text: "\u{2026}".into(), ..Default::default() } },
            _ if BRIEF.iter().any(|b| b.0 == name) => self.facts.brief(name, &self.events, calendar::now())?,
            _ => { let o = self.own.iter().find(|o| o.title == name)?; Brief { text: text(&o.text), more: name.into(), ..Default::default() } }
        };
        Some(Brief { sign: BRIEF.iter().find(|b| b.0 == name).map_or("", |b| b.2), ..b })
    }
    /// Everything that is known about one of them, for the card that opens from it. The first lines are what the bar says.
    pub fn details(&self, name: &str) -> Details {
        let (now, b) = (calendar::now(), self.brief(name).unwrap_or_default());
        let title = if BRIEF.iter().any(|b| b.0 == name) { t(label(name)).into() } else { name.into() };
        let d = Details { name: name.into(), title, big: b.text, note: b.more, part: b.part, ..Default::default() };
        let room = |v: (u64, u64)| [("Used", v.0), ("Free", v.1.saturating_sub(v.0))].map(|(n, v)| Row::new(t(n), format!("{:.1} GB", gb(v)))).into();
        let past = |v: Vec<f32>| [vec![0.; POINTS - v.len().min(POINTS)], v].concat();
        let sun = |n: usize| self.sun.iter().filter(|s| s.0 > now).take(n).map(|(at, up)| Row::new(t(if *up { "Sunrise" } else { "Sunset" }), crate::ask::due(*at, false, now).0)).collect();
        match name {
            // As in the bar, a calm one is measured against its own highest.
            "processor" => { let most = self.cpu.iter().fold(0.25, |a: f32, v| a.max(*v)); Details { note: String::new(), past: past(self.cpu.iter().map(|v| v / most).collect()), ..d } }
            "graphics card" => Details { big: self.graphics.map_or(d.big, |g| format!("{:.0}%", g.0 * 100.)), note: String::new(), rows: self.graphics.and_then(|g| g.1).map(|w| Row::new(t("Temperature"), format!("{w:.0}\u{B0}"))).into_iter().collect(), ..d },
            "memory" => Details { rows: room(self.memory), ..d },
            "disk" => Details { title: t("Disk C:").into(), rows: room(self.disk), ..d },
            "network" => { let most = self.traffic.iter().fold(200_000, |a, v| a.max(*v)) as f32; Details { big: format!("\u{2193} {}", speed(self.net.0)), note: format!("\u{2191} {}", speed(self.net.1)), past: past(self.traffic.iter().map(|v| *v as f32 / most).collect()), ..d } }
            "weather" => Details { title: format!("{}  \u{2022}  Open-Meteo", self.weather.title), rows: [self.hours.iter().map(|h| Row::new(hour(h.0), format!("{} {}\u{B0}", h.1, h.2))).collect(), sun(2)].concat(), ..d },
            "sun" => Details { big: String::new(), note: String::new(), rows: sun(4), ..d },
            "AI limits" if !self.limits.is_empty() => { let (note, rows) = crate::limits::details(&self.limits, now); Details { big: String::new(), note, part: None, rows, ..d } }
            "currencies" => { let rows = self.rate.as_ref().and_then(|(pair, r)| { let ((a, b), r) = (pair.split_once(' ')?, (*r)?); Some(vec![Row::new(format!("100 {a}"), format!("{} {b}", rate(r * 100.))), Row::new(format!("1 {b}"), format!("{} {a}", rate(1. / r)))]) }); Details { rows: rows.unwrap_or_default(), ..d } }
            "next event" => {
                let today = now.div_euclid(DAY) * DAY;
                let rows: Vec<_> = self.events.iter().filter(|e| if e.all_day { e.start >= today } else { e.start > now }).take(6).map(|e| Row::new(e.title.clone(), crate::ask::due(e.start, e.all_day, now).0)).collect();
                if rows.is_empty() { d } else { Details { big: String::new(), note: String::new(), rows, ..d } }
            }
            "pollen" => match self.air.as_ref().filter(|a| a.worst().is_some()) { Some(a) => { let mut v: Vec<_> = POLLEN.iter().zip(a.pollen).filter_map(|(n, v)| Some((t(n), v?))).collect(); v.sort_by(|a, b| b.1.total_cmp(&a.1)); Details { title: format!("{}  \u{2022}  Open-Meteo", self.weather.title), big: String::new(), note: t("Grains in a cubic metre of air").into(), rows: v.into_iter().map(|(n, v)| Row::new(n, format!("{v:.0}"))).collect(), ..d } } None => d },
            "air quality" => match &self.air { Some(a) => Details { title: format!("{}  \u{2022}  Open-Meteo", self.weather.title), part: Some((a.index / 100.).min(1.) as f32), rows: ["Fine dust", "Coarse dust", "Ozone", "Nitrogen dioxide"].iter().zip(a.parts).map(|(n, v)| Row::new(t(n), format!("{v:.0} \u{B5}g/m\u{B3}"))).collect(), ..d }, None => d },
            "busiest apps" => Details { big: String::new(), note: t("Processor and memory").into(), rows: self.busy.iter().map(|a| Row { note: gigabytes(a.memory), part: Some(a.cpu), ..Row::new(a.name.clone(), format!("{:.0}%", a.cpu * 100.)) }).collect(), ..d },
            "memory apps" => { let mut all = self.busy.clone(); all.sort_by_key(|a| std::cmp::Reverse(a.memory)); let whole = self.memory.1.max(1) as f32; Details { big: String::new(), note: String::new(), rows: all.iter().take(5).map(|a| Row { part: Some(a.memory as f32 / whole), ..Row::new(a.name.clone(), format!("{:.1} GB", gb(a.memory))) }).collect(), ..d } }
            "headlines" => match &self.news { Some((from, v)) if !v.is_empty() => Details { title: format!("{}  \u{2022}  {}", d.title, crate::news::source(from)), big: String::new(), note: String::new(), rows: v.iter().map(|(name, to)| Row { act: Some(details::Act::Open(to.clone())), ..Row::new(name.clone(), "") }).collect(), ..d }, _ => d },
            "moon" => { let [full, new] = moon::next(now).map(|at| crate::ask::due(at.div_euclid(DAY) * DAY, true, now).0); Details { rows: vec![Row::new(t(moon::NAMES[4]), full), Row::new(t(moon::NAMES[0]), new)], ..d } }
            "github" => match &self.repos { Some(v) if !v.is_empty() => Details { big: String::new(), note: String::new(), rows: v.iter().map(|r| Row { act: Some(details::Act::Open(format!("https://github.com/{}", r.name))), ..Row::new(r.says(), "") }).collect(), ..d }, _ => d },
            _ => match self.own.iter().find(|o| o.title == name) { Some(o) => Details { big: o.text.clone(), note: o.note.clone(), ..d }, None => self.facts.details(name, d, &self.events, &self.weather.title, now) },
        }
    }
}
/// `Open` tells which reading a card is about, or None for the whole board. `Fact` is an answer to a question of `facts`, and `Again` asks one again now. `Look` asks for the weather once. `Seen` is false while a game covers every screen.
pub enum Cmd { Open(Option<String>), Close, Look, Seen(bool), Settings(Settings), Weather(Sky), News(String, Vec<crate::news::Headline>), Repos(Vec<Option<Repo>>), Money(String, Option<f64>), Calendars(Vec<String>, usize), Own(usize, Card), Fact(String, facts::Put), Again(&'static str) }
pub type Shared = Arc<Mutex<Data>>;

// ---- Where the numbers come from ----

pub fn start(hub: HWND, msg: u32, inbox: Inbox, note_msg: u32, settings: Settings) -> (Sender<Cmd>, Shared) {
    let (tx, rx) = channel();
    let shared: Shared = Default::default();
    let (out, send, to) = (shared.clone(), tx.clone(), hub.0 as usize);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let post = |m| unsafe { let _ = PostMessageW(Some(HWND(to as _)), m, WPARAM(0), LPARAM(0)); };
        run(rx, send, &out, settings, || post(msg), |n| { inbox.lock().unwrap().push(n); post(note_msg); });
    });
    (tx, shared)
}
/// Runs a slow job beside the worker, so a website that does not answer never freezes the numbers.
fn aside(tx: &Sender<Cmd>, f: impl FnOnce() -> Cmd + Send + 'static) {
    let tx = tx.clone();
    std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } let _ = tx.send(f()); });
}
const MINUTE: Duration = Duration::from_secs(60);
const EARLY: i64 = 30; // minutes before a meeting
const CALM: Duration = Duration::from_secs(4); // a little less than the pause between two looks in the bar

fn run(rx: Receiver<Cmd>, tx: Sender<Cmd>, out: &Shared, mut set: Settings, changed: impl Fn(), tell: impl Fn(Note)) {
    let (mut open, mut one, mut files): (bool, Option<String>, Vec<Own>) = (false, None, vec![]);
    let mut last: HashMap<String, Instant> = HashMap::new(); // when each source was asked
    let (mut told, mut failed): (HashSet<(i64, String)>, HashSet<String>) = Default::default();
    let (mut cpu, mut net, mut card, mut busy) = (None, None, None, None);
    let mut texts: Vec<String> = vec![];
    let (mut read_on, mut seen, mut stale) = (0, true, true); // stale: the widget files are to be read again
    let _ = tx.send(Cmd::Close); // gets the calendars going
    loop {
        // The numbers in the bar are slower than on the board: often enough for a glance.
        let numbers = seen && set.bar.iter().any(|b| b == "busiest apps" || b == "memory apps" || BRIEF[..5].iter().any(|n| n.0 == b));
        let bar = if numbers { Some(Duration::from_secs(5)) } else if seen && !set.bar.is_empty() { Some(MINUTE) } else { None };
        // To the minute, but never asleep for long: the clock can change.
        let until = |minutes: i64| {
            let past = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 % 60);
            Duration::from_secs((minutes.min(15) * 60 - past).max(1) as u64)
        };
        let meeting = if set.calendars.is_empty() && set.events.is_empty() { None } else {
            let next = out.lock().unwrap().events.iter().filter(|e| !e.all_day && !told.contains(&(e.start, e.title.clone()))).map(|e| e.start - EARLY - calendar::now()).find(|m| *m > -EARLY);
            Some(until(next.unwrap_or(15)))
        };
        let todo = set.todos.iter().filter_map(|t| Some((t.alarm()?, t.text.clone()))).filter(|t| !told.contains(t)).map(|t| t.0 - calendar::now()).filter(|m| *m > -DAY).min().map(until);
        let wait = if open { Some(Duration::from_secs(2)) } else { bar.into_iter().chain(meeting).chain(todo).min() };
        let (mut look, mut news) = (false, false);
        let got = match wait { Some(w) => match rx.recv_timeout(w) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return }, None => match rx.recv() { Ok(c) => Some(c), Err(_) => return } };
        let tick = got.is_none();
        match got {
            Some(Cmd::Open(n)) => { (open, one) = (true, n); stale = true; (cpu, net) = (None, None); }
            Some(Cmd::Look) => look = true,
            Some(Cmd::Seen(s)) => { seen = s; (cpu, net) = (None, None); }
            Some(Cmd::Close) => (open, one) = (false, None),
            Some(Cmd::Settings(s)) => {
                if s.city != set.city { last.remove("weather"); let mut d = out.lock().unwrap(); (d.weather, d.sun, d.hours, d.air, d.facts.sky) = Default::default(); }
                if (&s.news, &s.language) != (&set.news, &set.language) { last.remove("headlines"); out.lock().unwrap().news = None; }
                if s.repos != set.repos { last.remove("github"); let mut d = out.lock().unwrap(); d.repos = None; d.facts.releases = None; }
                if s.sites != set.sites { out.lock().unwrap().facts.sites = None; }
                for (n, new) in [("stocks", s.stocks != set.stocks), ("youtube", s.channels != set.channels), ("gmail", s.mail != set.mail), ("football", s.clubs != set.clubs)] { if new { last.retain(|k, _| !about(k, n)); out.lock().unwrap().facts.accounts.remove(n); } }
                if s.money != set.money { last.remove("currencies"); out.lock().unwrap().rate = None; }
                if s.calendars != set.calendars { last.remove("calendars"); if s.calendars.is_empty() { texts.clear(); let mut d = out.lock().unwrap(); d.events.clear(); d.calendar_note.clear(); } }
                if s.events != set.events { read_on = 0; }
                // One that is added after its time has nothing to announce.
                told.extend(s.todos.iter().filter(|t| !set.todos.contains(t)).filter_map(|t| Some((t.alarm().filter(|a| *a <= calendar::now())?, t.text.clone()))));
                set = s;
            }
            Some(Cmd::Weather(s)) => { let mut d = out.lock().unwrap(); (d.weather, d.hours) = (s.card, s.hours); if !s.sun.is_empty() { d.sun = s.sun; } if s.air.is_some() { d.air = s.air; } if s.outside.is_some() { d.facts.sky = s.outside; } }
            // One without an answer is asked again in two minutes.
            Some(Cmd::Fact(k, put)) => if put(&mut out.lock().unwrap().facts) { failed.remove(&k); } else { failed.insert(k); },
            Some(Cmd::Again(k)) => last.retain(|n, _| !about(n, k) && !about(n, "sales")), // all sales use the keys of the shops
            Some(Cmd::News(f, v)) => { let mut d = out.lock().unwrap(); if !v.is_empty() || d.news.as_ref().is_none_or(|o| o.0 != f) { d.news = Some((f, v)); } }
            // One that does not answer keeps its last numbers, unless the list was changed since it was asked.
            Some(Cmd::Repos(v)) => if v.len() == set.repos.len() { let mut d = out.lock().unwrap(); let old = d.repos.take().unwrap_or_default(); d.repos = Some(v.into_iter().zip(&set.repos).filter_map(|(r, n)| r.or_else(|| old.iter().find(|o| o.name.eq_ignore_ascii_case(n)).cloned())).collect()); },
            // Without an answer the last one stays.
            Some(Cmd::Money(p, r)) => { let mut d = out.lock().unwrap(); if r.is_some() || d.rate.as_ref().is_none_or(|o| o.0 != p) { d.rate = Some((p, r)); } }
            Some(Cmd::Calendars(t, failed)) => {
                // Keep the old events when nothing could be read, for example without internet.
                if !t.is_empty() { texts = t; read_on = 0; }
                out.lock().unwrap().calendar_note = match failed { 0 => String::new(), 1 => words::t("1 calendar could not be read").into(), n => f("{} calendars could not be read", &[&n]) };
            }
            Some(Cmd::Own(i, c)) => if let Some(f) = files.get_mut(i) { f.last = c.clone(); if let Some(o) = out.lock().unwrap().own.get_mut(i) { *o = c; } },
            None => {}
        }
        if stale && (open || !set.bar.is_empty()) {
            stale = false;
            let old = std::mem::replace(&mut files, own_files());
            for f in &mut files { if let Some(o) = old.iter().find(|o| o.key == f.key) { f.last = o.last.clone(); } }
            out.lock().unwrap().own = files.iter().map(|f| f.last.clone()).collect(); }
        let today = calendar::now().div_euclid(DAY);
        if read_on != today {
            read_on = today;
            let mut e: Vec<Event> = texts.iter().flat_map(|t| calendar::read(t, today - 62, today + 400)).collect();
            // An event typed in search has no end, so it is given an hour.
            e.extend(set.events.iter().map(|t| Event { start: t.at, end: t.at + if t.all_day { DAY } else { 60 }, title: t.title.clone(), all_day: t.all_day }));
            e.sort_by_key(|e| (e.start, !e.all_day));
            out.lock().unwrap().events = e;
            news = true;
        }
        let mut due = |k: &str, every: Duration| { let d = last.get(k).is_none_or(|t| t.elapsed() >= if failed.contains(k) { every.min(MINUTE * 2) } else { every }); if d { last.insert(k.into(), Instant::now()); } d };
        if !set.calendars.is_empty() && due("calendars", MINUTE * 30) {
            let links = set.calendars.clone();
            aside(&tx, move || { let t: Vec<String> = links.iter().filter_map(|l| if l.contains("://") { get(l).ok() } else { std::fs::read_to_string(l).ok() }.filter(|t| t.contains("BEGIN:VCALENDAR"))).collect(); let n = links.len() - t.len(); Cmd::Calendars(t, n) });
        }
        // Only the reading that a card is about is asked every two seconds. The others stay as calm as in the bar.
        let live = |n: &str| one.as_deref() == Some(n);
        let kept = |n: &str| open || seen && set.bar.iter().any(|b| b == n);
        if open || look || news || seen && !set.bar.is_empty() {
            if !set.city.is_empty() && (look || SKY.iter().any(|n| kept(n))) && due("weather", MINUTE * 20) { let c = set.city.clone(); aside(&tx, move || Cmd::Weather(weather(&c).unwrap_or_else(|_| Sky { card: Card { title: c, text: "\u{2014}".into(), note: t("No answer").into() }, ..Default::default() }))); }
            if open || seen { for n in &set.bar { if let Some((k, every, ask)) = facts::source(n, &set, live(n)) { if due(&k, every) { aside(&tx, move || Cmd::Fact(k, ask())); } } } }
            // The rate is new once a day. Asking more often only finds it sooner, also after a time without internet.
            if set.bar.iter().any(|b| b == "currencies") && due("currencies", MINUTE * 60) { let (a, b) = pair(&set.money).unwrap_or_else(home_pair); aside(&tx, move || { let r = exchange(&a, &b).ok(); Cmd::Money(format!("{a} {b}"), r) }); }
            for (i, f) in files.iter().enumerate() { if kept(&f.title) && due(&f.key, f.every) { let f = f.clone(); aside(&tx, move || Cmd::Own(i, f.ask())); } }
            if (open || numbers) && (tick || cpu.is_none()) { measure(&mut out.lock().unwrap(), &mut cpu, &mut net, kept("network")); }
            if set.bar.iter().any(|b| b == "AI limits") && due("AI limits", MINUTE - Duration::from_secs(1)) { let l = crate::limits::all(); out.lock().unwrap().limits = l; }
            if seen && set.bar.iter().any(|b| b == "headlines") && due("headlines", MINUTE * 15) { let f = crate::news::feed(&set.news); aside(&tx, move || { let v = crate::news::read(&f).unwrap_or_default(); Cmd::News(f, v) }); }
            if seen && !set.repos.is_empty() && set.bar.iter().any(|b| b == "github") && due("github", MINUTE * 30) { let all = set.repos.clone(); aside(&tx, move || Cmd::Repos(all.iter().map(|n| github::read(n).ok()).collect())); }
            if numbers && set.bar.iter().any(|b| b == "busiest apps" || b == "memory apps") { if busy.is_none() || tick && (live("busiest apps") || live("memory apps") || due("busy", CALM)) { let v = busy.get_or_insert_with(crate::busy::Busy::default).look(); if !v.is_empty() { out.lock().unwrap().busy = v; } } } else { busy = None; }
            // Held only while it is shown.
            if numbers && kept("graphics card") { if tick && (live("graphics card") || due("card", CALM)) { let g = card.get_or_insert_with(crate::graphics::Graphics::new).look(); out.lock().unwrap().graphics = Some(g); } } else { card = None; }
            changed();
        }
        let now = calendar::now();
        let soon: Vec<Event> = out.lock().unwrap().events.iter().filter(|e| !e.all_day && (0..=EARLY).contains(&(e.start - now))).cloned().collect();
        for e in soon { if told.insert((e.start, e.title.clone())) { tell(Note { title: e.title.clone(), body: f("starts at {}", &[&hour(e.start)]), sign: "\u{E787}", ..Default::default() }); } }
        for t in &set.todos { if let Some(a) = t.alarm().filter(|a| (now - DAY + 1..=now).contains(a)) { if told.insert((a, t.text.clone())) { tell(Note { title: t.text.clone(), body: if t.due.is_some_and(|d| d.1) { "is for today".into() } else { "is due now".into() }, sign: "\u{E73A}", ..Default::default() }); } } }
        told.retain(|t| t.0 > now - DAY);
    }
}
/// Draws when a to-do is due at the end of its row. How much of the row that takes.
pub fn due_at_end(c: &mut Canvas, due: Option<(i64, bool)>, done: bool, b: &Rect) -> Result<f32> {
    let Some((at, all_day)) = due.filter(|_| !done) else { return Ok(0.) };
    let ((t, late), small) = (crate::ask::due(at, all_day, calendar::now()), Font { size: 12., ..TEXT });
    let w = c.width(&t, small) + 4.;
    c.text(&t, rect(b.right - 6. - w, b.top, w, b.bottom - b.top), small, if late { [1., 0.62, 0.2] } else { WHITE }, if late { 1. } else { 0.65 })?;
    Ok(w + 10.)
}
pub fn hour(t: i64) -> String { crate::clock::at(t.rem_euclid(DAY)) }

type Cpu = Option<(u64, u64)>;
/// Asking every network adapter is slow, so `traffic` says whether anyone looks at it.
fn measure(d: &mut Data, cpu: &mut Cpu, net: &mut Option<(u64, u64, Instant)>, traffic: bool) {
    unsafe {
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (mut idle, mut kernel, mut user) = Default::default();
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            let now = (n(idle), n(kernel) + n(user)); // kernel time includes idle time
            if let Some(old) = cpu.replace(now) {
                d.cpu.push(1. - (now.0 - old.0) as f32 / (now.1 - old.1).max(1) as f32);
                if d.cpu.len() > POINTS { d.cpu.remove(0); }
            }
        }
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut m).is_ok() { d.memory = (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys); }
        let (mut free, mut all) = (0, 0);
        if GetDiskFreeSpaceExW(w!("C:\\"), Some(&mut free), Some(&mut all), None).is_ok() { d.disk = (all - free, all); }
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if traffic && GetIfTable2(&mut t).is_ok() && !t.is_null() {
            let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
            // Real adapters only. Virtual ones repeat the same traffic. Bit 0 is "hardware interface".
            let sum = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 1 != 0).fold((0, 0), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets));
            FreeMibTable(t as _);
            if let Some((i, o, at)) = net.replace((sum.0, sum.1, Instant::now())) {
                let s = at.elapsed().as_secs_f64().max(0.1);
                let speed = |a: u64, b: u64| (a.saturating_sub(b) as f64 / s) as u64;
                d.net = (speed(sum.0, i), speed(sum.1, o));
                d.traffic.push(d.net.0);
                if d.traffic.len() > POINTS { d.traffic.remove(0); }
            }
        }
    }
}
// WinHTTP, because Windows.Web.Http cannot connect to api.open-meteo.com. Bad certificates are still refused.
pub fn get(url: &str) -> Result<String> { Ok(String::from_utf8_lossy(&fetch(url)?).into_owned()) }
pub fn fetch(url: &str) -> Result<Vec<u8>> { let (status, all) = send(url, None, None)?; if status == 200 { Ok(all) } else { Err(E_FAIL.into()) } }
/// Asks with a header of its own, and sends `body` when there is one. Such a header holds a key, so an answer that points to another address is not followed.
pub fn send(url: &str, head: Option<&str>, body: Option<&str>) -> Result<(u32, Vec<u8>)> {
    let url = url.replacen("webcal://", "https://", 1);
    let rest = url.strip_prefix("https://").ok_or(E_ACCESSDENIED)?;
    let (host, path) = rest.find(['/', '?']).map_or((rest, String::new()), |i| (&rest[..i], rest[i..].to_string()));
    let path = if path.starts_with('/') { path } else { format!("/{path}") };
    let (host, port) = host.split_once(':').map_or((host, 443), |(h, p)| (h, p.parse().unwrap_or(443)));
    struct Handle(*mut core::ffi::c_void);
    impl Drop for Handle { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) };
    unsafe {
        let session = open(WinHttpOpen(w!("Gumdrop/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 20_000)?;
        let server = open(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
        let ask = open(WinHttpOpenRequest(server.0, if body.is_some() { w!("POST") } else { w!("GET") }, &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if head.is_some() { WinHttpSetOption(Some(ask.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes()))?; }
        let (head, size) = (head.map(|h| h.encode_utf16().collect::<Vec<u16>>()), body.map_or(0, |b| b.len() as u32));
        let go = || WinHttpSendRequest(ask.0, head.as_deref(), body.map(|b| b.as_ptr() as _), size, size, 0);
        // The first question about a name sometimes finds nothing, and the next one does. Nothing was sent then, so it is safe to try again.
        if let Err(e) = go() { if e.code() != windows::core::HRESULT::from_win32(12007) { return Err(e) } std::thread::sleep(std::time::Duration::from_millis(500)); go()?; }
        WinHttpReceiveResponse(ask.0, std::ptr::null_mut())?;
        let (mut status, mut n) = (0u32, 4);
        WinHttpQueryHeaders(ask.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut status as *mut _ as _), &mut n, std::ptr::null_mut())?;
        let (mut all, mut part) = (vec![], vec![0u8; 16_384]);
        loop {
            WinHttpReadData(ask.0, part.as_mut_ptr() as _, part.len() as u32, &mut n)?;
            if n == 0 { break }
            all.extend_from_slice(&part[..n as usize]);
            if all.len() > 20 << 20 { return Err(E_OUTOFMEMORY.into()) }
        }
        Ok((status, all))
    }
}
/// Weather by Open-Meteo.com. The city goes there only after someone types one.
// shortcut: Celsius only; add a setting when someone asks for Fahrenheit.
fn weather(city: &str) -> Result<Sky> {
    let o = JsonObject::Parse(&get(&format!("https://geocoding-api.open-meteo.com/v1/search?count=10&language={}&name={}", &words::locale()[..2], Uri::EscapeComponent(&city.into())?))?.into())?;
    // The first answer is the best one, but in other languages a village in Australia can stand before Rome, so there the biggest wins.
    let mut all: Vec<_> = store::list(&o, "results").iter().filter_map(|r| r.GetObject().ok()).collect();
    if words::lang() > 0 { all.sort_by(|a, b| store::number(b, "population").total_cmp(&store::number(a, "population"))); }
    let Some(p) = all.first() else { return Ok(Sky { card: Card { title: city.into(), text: "\u{2014}".into(), note: t("City not found").into() }, ..Default::default() }) };
    let o = JsonObject::Parse(&get(&format!("https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_direction_10m,wind_gusts_10m,surface_pressure,uv_index&hourly=temperature_2m,weather_code,is_day,precipitation_probability&daily=temperature_2m_max,temperature_2m_min,sunrise,sunset,weather_code,uv_index_max,precipitation_probability_max&timezone=auto&forecast_days=7",
        store::number(p, "latitude"), store::number(p, "longitude")))?.into())?;
    let (now, day) = (o.GetNamedObject(h!("current"))?, o.GetNamedObject(h!("daily"))?);
    let of = |k| store::list(&day, k).first().and_then(|v| v.GetNumber().ok()).unwrap_or_default().round() + 0.; // or it could say -0
    let (icon, words) = sky(store::number(&now, "weather_code") as u32, store::number(&now, "is_day") != 0.);
    let mut sun: Vec<(i64, bool)> = [("sunrise", true), ("sunset", false)].iter().flat_map(|(k, up)| store::list(&day, k).into_iter().filter_map(|v| Some((moment(&v.GetString().ok()?.to_string())?, *up)))).collect();
    sun.sort();
    Ok(Sky { outside: outside(&o).ok(), sun, hours: next_hours(&o, 4).unwrap_or_default(), air: air(store::number(p, "latitude"), store::number(p, "longitude")).ok(), card: Card { title: store::text(p, "name"), text: format!("{icon} {}\u{B0}", store::number(&now, "temperature_2m").round() + 0.), note: f("{}, {}\u{B0} to {}\u{B0}", &[&words, &of("temperature_2m_min"), &of("temperature_2m_max")]) } })
}
/// The rest of the same answer: the days ahead, the rain of the next hours, and how it feels.
fn outside(o: &JsonObject) -> Result<Outside> {
    let [now, day, all] = ["current", "daily", "hourly"].map(|k| o.GetNamedObject(&k.into()));
    let (now, day, all) = (now?, day?, all?);
    let n = |v: &[IJsonValue], i: usize| v.get(i).and_then(|v| v.GetNumber().ok());
    let [code, low, high, wet, uv] = ["weather_code", "temperature_2m_min", "temperature_2m_max", "precipitation_probability_max", "uv_index_max"].map(|k| store::list(&day, k));
    let (at, rain) = (moment(&store::text(&now, "time")).unwrap_or(0), store::list(&all, "precipitation_probability"));
    let when = |v: &IJsonValue| moment(&v.GetString().ok()?.to_string());
    let g = |k| store::number(&now, k);
    Ok(Outside { hours: next_hours(o, 8)?, feels: g("apparent_temperature"), damp: g("relative_humidity_2m"), wind: g("wind_speed_10m"), from: g("wind_direction_10m"), gusts: g("wind_gusts_10m"), pressure: g("surface_pressure"), uv: g("uv_index"), most_uv: n(&uv, 0).unwrap_or(0.),
        days: store::list(&day, "time").iter().enumerate().filter_map(|(i, t)| Some((moment(&format!("{}T00:00", t.GetString().ok()?))?.div_euclid(DAY), sky(n(&code, i)? as u32, true).0.into(), n(&low, i)?.round() as i32, n(&high, i)?.round() as i32, n(&wet, i).unwrap_or(0.) as u32))).collect(),
        rain: store::list(&all, "time").iter().enumerate().filter(|(_, t)| when(t).is_some_and(|t| t > at)).filter_map(|(i, _)| Some(n(&rain, i)? as f32 / 100.)).take(24).collect() })
}
/// The four hours that start after now, by the clock of that city.
fn next_hours(o: &JsonObject, most: usize) -> Result<Vec<Hour>> {
    let (now, all) = (moment(&store::text(&o.GetNamedObject(h!("current"))?, "time")).unwrap_or(0), o.GetNamedObject(h!("hourly"))?);
    let [warm, code, day] = ["temperature_2m", "weather_code", "is_day"].map(|k| store::list(&all, k));
    let n = |v: &[IJsonValue], i: usize| v.get(i).and_then(|v| v.GetNumber().ok());
    Ok(store::list(&all, "time").iter().enumerate().filter_map(|(i, t)| Some((moment(&t.GetString().ok()?.to_string()).filter(|t| *t > now)?, sky(n(&code, i)? as u32, n(&day, i)? != 0.).0.into(), n(&warm, i)?.round() as i32))).take(most).collect())
}
/// Also by Open-Meteo.com, from the European Copernicus service.
// shortcut: the European scale everywhere, the American one when someone there asks for it
fn air(lat: f64, long: f64) -> Result<Air> {
    let o = JsonObject::Parse(&get(&format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={lat}&longitude={long}&current=european_aqi,pm2_5,pm10,ozone,nitrogen_dioxide,grass_pollen,birch_pollen,alder_pollen,olive_pollen,mugwort_pollen,ragweed_pollen&timezone=auto"))?.into())?.GetNamedObject(h!("current"))?;
    Ok(Air { index: o.GetNamedNumber(h!("european_aqi"))?, parts: ["pm2_5", "pm10", "ozone", "nitrogen_dioxide"].map(|k| store::number(&o, k)), pollen: ["grass", "birch", "alder", "olive", "mugwort", "ragweed"].map(|k| o.GetNamedNumber(&format!("{k}_pollen").into()).ok()) })
}
impl Air { fn worst(&self) -> Option<(&'static str, f64)> { POLLEN.iter().zip(self.pollen).filter_map(|(n, v)| Some((*n, v?))).max_by(|a, b| a.1.total_cmp(&b.1)) } }
/// The start of a text that may be too long for the bar.
pub fn short(s: &str, most: usize) -> String { if s.chars().count() <= most { s.into() } else { format!("{}\u{2026}", s.chars().take(most).collect::<String>().trim_end()) } }
fn gigabytes(n: u64) -> String { if gb(n) < 1. { f("{} MB of memory", &[&(n >> 20)]) } else { f("{} GB of memory", &[&format!("{:.1}", gb(n))]) } }
/// The names the European Environment Agency gives its steps.
pub const AIR: [&str; 6] = ["Good", "Fair", "Moderate", "Poor", "Very poor", "Extremely poor"];
fn clean(index: f64) -> &'static str { AIR[(index / 20.).clamp(0., 5.) as usize] }
/// "2026-12-27T16:42" in minutes since 1970.
pub fn moment(s: &str) -> Option<i64> { let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok(); Some(days(n(0, 4)?, n(5, 7)?, n(8, 10)?) * DAY + n(11, 13)? * 60 + n(14, 16)?) }
/// The currencies the European Central Bank gives a rate for.
const MONEY: &str = "AUD BRL CAD CHF CNY CZK DKK EUR GBP HKD HUF IDR ILS INR ISK JPY KRW MXN MYR NOK NZD PHP PLN RON SEK SGD THB TRY USD ZAR";
/// Two of them out of what was typed: "eur usd" or "EUR to USD".
pub fn pair(s: &str) -> Option<(String, String)> {
    let s = s.to_uppercase();
    let mut w = s.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| w.len() == 3 && MONEY.contains(w));
    let (a, b) = (w.next()?, w.next()?);
    (a != b).then(|| (a.into(), b.into()))
}
/// The currency of this PC in dollars, or the dollar in euros.
fn home_pair() -> (String, String) {
    let mut b = [0u16; 9];
    let n = unsafe { windows::Win32::Globalization::GetLocaleInfoEx(PCWSTR::null(), windows::Win32::Globalization::LOCALE_SINTLSYMBOL, Some(&mut b)) };
    pair(&format!("{} USD", String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]))).unwrap_or(("USD".into(), "EUR".into()))
}
/// By Frankfurter.dev, from the European Central Bank. Only the two names go there.
fn exchange(a: &str, b: &str) -> Result<f64> {
    let o = JsonObject::Parse(&get(&format!("https://api.frankfurter.dev/v1/latest?base={a}&symbols={b}"))?.into())?;
    o.GetNamedObject(h!("rates"))?.GetNamedNumber(&b.into())
}
/// Four digits that say something, whether it is yen or pounds.
fn rate(r: f64) -> String { let n = (3 - r.max(1e-9).log10().floor() as i32).clamp(0, 6) as usize; format!("{r:.n$}") }
fn sky(code: u32, day: bool) -> (&'static str, &'static str) {
    match code {
        0 => (if day { "\u{2600}\u{FE0F}" } else { "\u{1F319}" }, t("Clear")), 1 | 2 => (if day { "\u{26C5}" } else { "\u{1F319}" }, t("Some clouds")), 3 => ("\u{2601}\u{FE0F}", t("Cloudy")),
        45 | 48 => ("\u{2601}\u{FE0F}", t("Fog")) /* Windows draws the fog emoji as a white square */, 51..=67 | 80..=82 => ("\u{1F327}\u{FE0F}", t("Rain")), 71..=77 | 85 | 86 => ("\u{1F328}\u{FE0F}", t("Snow")), 95..=99 => ("\u{26C8}\u{FE0F}", t("Storm")), _ => ("", t("Weather")),
    }
}

/// A widget someone wrote: a JSON file in %APPDATA%\Gumdrop\widgets. It names a source and what to show, and cannot run anything.
#[derive(Clone, Debug)]
struct Own { key: String, title: String, url: String, file: String, show: String, note: String, every: Duration, last: Card }
fn own_files() -> Vec<Own> {
    let mut paths: Vec<_> = std::fs::read_dir(store::home().join("widgets")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    paths.sort();
    paths.iter().take(OWN).map(|p| {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        // The key holds the text too, so an edited widget is asked again at once.
        let t = std::fs::read_to_string(p).unwrap_or_default();
        own(&name, &t).unwrap_or(Own { key: name.clone() + &t, title: name.clone(), url: String::new(), file: String::new(), show: String::new(), note: String::new(), every: MINUTE, last: bad(&name, words::t("The file has a mistake in it")) })
    }).collect()
}
fn bad(title: &str, why: &str) -> Card { Card { title: title.into(), text: "\u{2014}".into(), note: why.into() } }
fn own(name: &str, t: &str) -> Option<Own> {
    let o = JsonObject::Parse(&t.trim_start_matches('\u{FEFF}').into()).ok()?;
    let g = |k| store::text(&o, k);
    let title = if g("title").is_empty() { name.to_string() } else { g("title") };
    let every = store::number(&o, "every").clamp(0., 1440.).max(if g("url").is_empty() { 1. / 30. } else { 1. }); // a file at most every 2 seconds
    Some(Own { key: format!("{name}{t}"), last: Card { title: title.clone(), ..Default::default() }, title, url: g("url"), file: g("file"), show: g("show"), note: g("note"), every: MINUTE.mul_f64(every) })
}
impl Own {
    fn ask(&self) -> Card {
        if self.show.is_empty() { return self.last.clone() }
        let t = if self.url.is_empty() { std::fs::read_to_string(&self.file).map_err(|_| "The file could not be read") } else { get(&self.url).map_err(|_| "No answer") };
        match t {
            Err(e) => bad(&self.title, e),
            Ok(t) => match JsonValue::Parse(&t.trim_start_matches('\u{FEFF}').into()) {
                Ok(v) => Card { title: self.title.clone(), text: fill(&self.show, &v), note: fill(&self.note, &v) },
                Err(_) => bad(&self.title, words::t("The answer was not JSON")),
            },
        }
    }
}
/// Replaces every {path} with that value, such as {items.0.name}.
fn fill(s: &str, v: &JsonValue) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some((a, b)) = rest.split_once('{') {
        let Some((path, after)) = b.split_once('}') else { break };
        out += a;
        out += &value(path, v).unwrap_or_else(|| "?".into());
        rest = after;
    }
    out + rest
}
fn value(path: &str, v: &JsonValue) -> Option<String> {
    let mut v: IJsonValue = v.cast().ok()?;
    for k in path.split('.').filter(|k| !k.is_empty()) {
        v = match v.ValueType().ok()? {
            JsonValueType::Array => v.GetArray().ok()?.into_iter().nth(k.parse().ok()?)?,
            _ => v.GetObject().ok()?.GetNamedValue(&k.into()).ok()?.cast().ok()?,
        };
    }
    Some(match v.ValueType().ok()? { JsonValueType::String => v.GetString().ok()?.to_string(), JsonValueType::Number => { let n = v.GetNumber().ok()?; ((n * 100.).round() / 100.).to_string() } _ => v.Stringify().ok()?.to_string() })
}

// ---- What it looks like ----

// Names for the things that move.
const TIME: u32 = 1; const ROW: u32 = 2; const TICK: u32 = 3; const STRIKE: u32 = 4; const ARROW: u32 = 5; const PAGE: u32 = 6; const CHOSEN: u32 = 7; const DAYS_HOVER: u32 = 8;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Month(i64), Day(i64), Timer(u32), StopTimer, Todo(usize), /// A line of a card that does something.
    Line(usize), Clock(usize), Alerts, Event(usize), Keep(Part), None }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { Month, Agenda, Weather, Timer, Cpu, Memory, Disk, Net, Clocks, Own(usize), Todos }
/// `one` is a single reading that stands here in place of the whole board, and `spot` where that is along the edge of the screen.
pub struct Board { pub window: HWND, pub open: Option<usize>, pub one: Option<Details>, pub spot: f32, pub hover: Hit, pub day: i64, pub data: Data, pub left: Option<Duration>, pub counting: &'static str, pub at: RECT, pub shot: Option<ID2D1Bitmap>, pub moving: Vec<Part> }

impl Board {
    pub fn new(window: HWND) -> Self { Self { window, open: None, one: None, spot: 0., hover: Hit::None, day: 0, data: Data::default(), left: None, counting: "", at: RECT::default(), shot: None, moving: vec![] } }
    pub fn today(&mut self) { self.day = calendar::now().div_euclid(DAY); }
    pub fn go(&mut self, by: i64) { self.day += by; }
    /// Same day in another month, or its last day.
    pub fn month(&mut self, by: i64) {
        let (y, m, d) = civil(self.day);
        let i = y * 12 + m - 1 + by;
        let (y, m) = (i.div_euclid(12), i.rem_euclid(12) + 1);
        self.day = days(y, m, d.min(calendar::month_length(y, m)));
    }
    fn parts(&self, s: &Settings) -> (Vec<(Part, Rect)>, f32) {
        let mut small = vec![Part::Weather, Part::Timer, Part::Cpu, Part::Memory, Part::Disk, Part::Net];
        if !s.clocks.is_empty() { small.push(Part::Clocks); }
        small.extend((0..self.data.own.len()).map(Part::Own));
        let x = PAD + LEFT + SPACE;
        let mut v: Vec<_> = small.iter().enumerate().map(|(i, p)| (*p, rect(x + (i % 2) as f32 * (HALF + SPACE), PAD + (i / 2) as f32 * (TALL + SPACE), if i + 1 == small.len() && i % 2 == 0 { HALF * 2. + SPACE } else { HALF }, TALL))).collect(); // an odd one out fills its row
        let y = PAD + small.len().div_ceil(2) as f32 * (TALL + SPACE);
        let month = 268.;
        let bottom = (y + 36. + s.todos.len().clamp(1, TODOS) as f32 * 28. + 6.).max(PAD + month + SPACE + 140.);
        v.push((Part::Todos, rect(x, y, HALF * 2. + SPACE, bottom - y)));
        v.push((Part::Month, rect(PAD, PAD, LEFT, month)));
        v.push((Part::Agenda, rect(PAD, PAD + month + SPACE, LEFT, bottom - PAD - month - SPACE)));
        (v, bottom + PAD)
    }
    pub fn width(&self) -> f32 { if self.one.is_some() { details::WIDTH } else { WIDTH } }
    pub fn height(&self, s: &Settings) -> f32 { self.one.as_ref().map_or_else(|| self.parts(s).1, Details::height) }
    /// The cards, left column first, in the order they come in.
    pub fn pieces(&self, s: &Settings) -> Vec<Rect> { if self.one.is_some() { return vec![rect(0., 0., self.width(), self.height(s))] } let mut v: Vec<_> = self.parts(s).0.into_iter().map(|p| p.1).collect(); v.sort_by(|a, b| (a.top + a.left * 0.3).total_cmp(&(b.top + b.left * 0.3))); v }
    /// The first day shown, and the box of day `i` after it.
    // shortcut: weeks start on Monday; follow the Windows setting when someone asks.
    fn grid(&self, r: &Rect) -> (i64, impl Fn(i64) -> Rect) {
        let (y, m, _) = civil(self.day);
        let first = days(y, m, 1);
        let (x, y, w) = (r.left + 8., r.top + 66., (LEFT - 16.) / 7.);
        (first - weekday(first), move |i| rect(x + (i % 7) as f32 * w, y + (i / 7) as f32 * 32., w, 32.))
    }
    fn arrows(r: &Rect) -> [(Rect, Hit, &'static str); 3] {
        [(rect(r.right - 112., r.top + 8., 30., 28.), Hit::Alerts, "\u{EA8F}"), (rect(r.right - 74., r.top + 8., 30., 28.), Hit::Month(-1), "\u{E76B}"), (rect(r.right - 40., r.top + 8., 30., 28.), Hit::Month(1), "\u{E76C}")]
    }
    fn timers(&self, r: &Rect) -> Vec<(Rect, Hit, String)> {
        let at = |i: usize, w| rect(r.left + 10. + i as f32 * 56., r.top + 42., w, 30.);
        if self.left.is_some() { return vec![(at(0, 80.), Hit::StopTimer, t("Stop").into())] }
        TIMERS.iter().enumerate().map(|(i, m)| (at(i, 50.), Hit::Timer(*m), f("{} min", &[&m]))).collect()
    }
    /// What a card is called in the settings, when it also fits in the bar.
    pub fn name(&self, p: Part) -> Option<String> {
        Some(match p { Part::Cpu => "processor", Part::Memory => "memory", Part::Disk => "disk", Part::Net => "network", Part::Weather => "weather", Part::Own(i) => &self.data.own.get(i)?.title, _ => return None }.into())
    }
    /// The events of the chosen day, and how many of them fit.
    fn agenda(&self, r: &Rect) -> (Vec<&Event>, usize) {
        let all: Vec<&Event> = self.on(self.day).collect();
        let room = ((r.bottom - r.top - 40.) / 28.) as usize;
        let n = if all.len() > room { room - 1 } else { all.len() };
        (all, n)
    }
    /// The typed event in this row, as its place in the settings. Events from a calendar link cannot be changed here.
    fn typed(s: &Settings, e: &Event) -> Option<usize> { s.events.iter().position(|t| t.at == e.start && t.title == e.title) }
    fn row(r: &Rect, i: usize) -> Rect { rect(r.left + 6., r.top + 34. + i as f32 * 28., r.right - r.left - 12., 28.) }

    pub fn hit(&self, s: &Settings, x: f32, y: f32) -> Hit {
        if let Some(d) = &self.one { return d.hit(x, y) }
        let Some((p, r)) = self.parts(s).0.into_iter().find(|p| inside(&p.1, x, y)) else { return Hit::None };
        match p {
            Part::Month => {
                if let Some(a) = Self::arrows(&r).iter().find(|a| inside(&a.0, x, y)) { return a.1 }
                let (first, at) = self.grid(&r);
                (0..42).find(|i| inside(&at(*i), x, y)).map_or(Hit::None, |i| Hit::Day(first + i))
            }
            Part::Timer => self.timers(&r).iter().find(|t| inside(&t.0, x, y)).map_or(Hit::None, |t| t.1),
            Part::Todos => (0..s.todos.len().min(TODOS)).find(|i| inside(&Self::row(&r, *i), x, y)).map_or(Hit::None, Hit::Todo),
            Part::Clocks => (0..s.clocks.len().min(3)).find(|i| inside(&zone_row(&r, *i), x, y)).map_or(Hit::None, Hit::Clock),
            Part::Agenda => { let (all, n) = self.agenda(&r); (0..n).find(|i| inside(&Self::row(&r, *i), x, y)).and_then(|i| Self::typed(s, all[i])).map_or(Hit::None, Hit::Event) }
            Part::Weather if s.city.is_empty() => Hit::None,
            p => if self.name(p).is_some() { Hit::Keep(p) } else { Hit::None },
        }
    }
    /// Notes which cards hold the things that move.
    pub fn touch(&mut self, what: &[u32]) {
        for w in what { let p = match *w { TIME => Part::Timer, ROW | TICK | STRIKE => Part::Todos, _ => Part::Month }; if !self.moving.contains(&p) { self.moving.push(p); } }
    }
    /// Draws everything, or `only` some cards over what is there.
    pub fn draw(&self, c: &mut Canvas, s: &Settings, pal: Palette, h: f32, only: Option<&[Part]>) -> Result<()> {
        if let Some(d) = &self.one { return d.draw(c, pal, self.hover) }
        if only.is_none() { c.plate(rect(0., 0., WIDTH, h), 24., crate::SHADE, pal)?; }
        let small = Font { size: 12., ..TEXT };
        let d = &self.data;
        for (p, r) in self.parts(s).0 {
            let kept = self.name(p).is_some_and(|n| s.bar.contains(&n));
            if only.is_some_and(|o| !o.contains(&p)) { continue }
            if only.is_some() { c.clip(r, |c| { c.wipe(); c.plate(rect(0., 0., WIDTH, h), 24., crate::SHADE, pal) })?; }
            c.fill(r, 12., WHITE, 0.055)?;
            let w = r.right - r.left - 24.;
            let line = |y: f32, h: f32| rect(r.left + 12., r.top + y, w, h);
            let card = |c: &mut Canvas, title: &str, text: &str, note: &str| -> Result<()> {
                c.text(title, line(8., 18.), small, WHITE, 0.65)?;
                c.text(text, line(27., 28.), Font { size: 20., bold: true, ..TEXT }, WHITE, 1.)?;
                c.text(note, line(57., 18.), small, WHITE, 0.65)
            };
            if kept || self.hover == Hit::Keep(p) { c.text(if kept { "\u{E840}" } else { "\u{E718}" }, rect(r.right - 30., r.top + 6., 22., 22.), icons(12.), if kept { pal.accent } else { WHITE }, if self.hover == Hit::Keep(p) { 1. } else { 0.7 })?; }
            let bar = |c: &mut Canvas, v: (u64, u64)| { let k = v.0 as f32 / v.1.max(1) as f32; let b = line(62., 5.); c.fill(b, 2.5, WHITE, 0.15)?; c.fill(rect(b.left, b.top, w * k, 5.), 2.5, pal.accent, 1.) };
            match p {
                Part::Weather if s.city.is_empty() => card(c, t("Weather"), "\u{2014}", t("Search \u{201C}weather Rome\u{201D}"))?,
                Part::Weather if d.weather.title.is_empty() => card(c, &s.city, "\u{2026}", "")?,
                Part::Weather => card(c, &format!("{}  \u{2022}  Open-Meteo", d.weather.title), &d.weather.text, &d.weather.note)?,
                Part::Cpu => {
                    card(c, t("Processor"), &d.cpu.last().map_or("\u{2026}".into(), |v| format!("{:.0}%", v * 100.)), "")?;
                    let step = w / POINTS as f32;
                    for (i, v) in d.cpu.iter().enumerate() { let t = (v * 22.).max(1.5); c.fill(rect(r.left + 12. + (POINTS - d.cpu.len() + i) as f32 * step, r.bottom - 10. - t, step - 1., t), 1., pal.accent, 0.9)?; }
                }
                Part::Memory => { card(c, t("Memory"), &if d.memory.1 == 0 { "\u{2026}".into() } else { f("{} of {} GB", &[&format!("{:.1}", gb(d.memory.0)), &format!("{:.0}", gb(d.memory.1))]) }, "")?; bar(c, d.memory)? }
                Part::Disk => { card(c, t("Disk C:"), &if d.disk.1 == 0 { "\u{2026}".into() } else { f("{} GB free", &[&format!("{:.0}", gb(d.disk.1 - d.disk.0))]) }, "")?; bar(c, d.disk)? }
                Part::Net => {
                    card(c, t("Network"), &format!("\u{2193} {}", speed(d.net.0)), &format!("\u{2191} {}", speed(d.net.1)))?;
                    let (step, most) = (w * 0.45 / POINTS as f32, d.traffic.iter().fold(200_000, |a, v| a.max(*v)) as f32);
                    for (i, v) in d.traffic.iter().enumerate() { let t = (*v as f32 / most * 22.).max(1.5); c.fill(rect(r.right - 12. - (d.traffic.len() - i) as f32 * step, r.bottom - 10. - t, step - 0.5, t), 0.75, pal.accent, 0.9)?; }
                }
                Part::Own(i) => { let o = &d.own[i]; card(c, &o.title, if o.text.is_empty() { "\u{2026}" } else { &o.text }, &o.note)? }
                Part::Timer => {
                    c.text(&self.left.map_or(t("Timer").into(), |l| format!("{}  \u{2022}  {}", self.counting, clock(l))), line(8., 22.), if self.left.is_some() { Font { bold: true, ..TEXT } } else { small }, WHITE, if self.left.is_some() { 1. } else { 0.65 })?;
                    for (b, _, _) in self.timers(&r) { c.fill(b, 8., WHITE, 0.09)?; }
                    c.glow(TIME, self.timers(&r).iter().find(|t| t.1 == self.hover).map(|t| t.0), 8., pal.accent, 0.35)?;
                    for (b, _, t) in self.timers(&r) { c.text(&t, b, Font { centre: true, ..small }, WHITE, 1.)?; }
                }
                Part::Clocks => for (i, z) in s.clocks.iter().take(3).enumerate() {
                    let b = zone_row(&r, i);
                    if self.hover == Hit::Clock(i) { c.fill(b, 8., WHITE, 0.1)?; }
                    c.text(&city(z), rect(b.left + 6., b.top, 100., 24.), small, WHITE, 0.8)?;
                    if let Some((h, m, day)) = calendar::time_in(z) { c.text(&format!("{h:02}:{m:02}{}", match day { 0 => "", d if d > 0 => " +1", _ => " \u{2212}1" }), rect(b.right - 66., b.top, 64., 24.), Font { bold: true, ..TEXT }, WHITE, 1.)?; }
                },
                Part::Todos => {
                    c.text(t("To-dos"), line(8., 20.), Font { bold: true, ..TEXT }, WHITE, 1.)?;
                    if s.todos.is_empty() { c.text(t("Search \u{201C}todo buy milk\u{201D} to add one"), line(36., 24.), small, WHITE, 0.65)?; }
                    let more = s.todos.len().saturating_sub(TODOS);
                    let hint = if more > 0 { f("{} more", &[&more]) } else if matches!(self.hover, Hit::Todo(_)) { t("Right-click removes").into() } else { String::new() };
                    c.text(&hint, rect(r.right - 132., r.top + 8., 124., 20.), small, WHITE, 0.6)?;
                    c.glow(ROW, match self.hover { Hit::Todo(i) if i < s.todos.len() => Some(Self::row(&r, i)), _ => None }, 8., WHITE, 0.08)?;
                    for (i, store::Todo { text: t, done, due }) in s.todos.iter().take(TODOS).enumerate() {
                        let b = Self::row(&r, i);
                        // The tick springs in, then a line runs through the words.
                        let k = c.motion.to(TICK, t.as_ptr() as isize, *done as u8 as f32, if *done { POP } else { TOUCH });
                        let mid = (b.left + 16., b.top + 14.);
                        c.fill(rect(b.left + 8., b.top + 6., 16., 16.), 5., WHITE, 0.16)?;
                        if k > 0.02 { c.moved(k, mid, (0., 0.), 1., |c| { c.fill(rect(b.left + 8., b.top + 6., 16., 16.), 5., pal.accent, 1.)?; c.text("\u{E73E}", rect(b.left + 8., b.top + 6., 16., 16.), icons(10.), pal.back, 1.) })?; }
                        let line = c.motion.to(STRIKE, t.as_ptr() as isize, *done as u8 as f32, FOLD);
                        let room = b.right - b.left - 40. - due_at_end(c, *due, *done, &b)?;
                        c.text(t, rect(b.left + 34., b.top, room, 28.), TEXT, WHITE, 1. - 0.55 * line)?;
                        if line > 0.01 { let w = c.width(t, TEXT).min(room); c.fill(rect(b.left + 34., b.top + 14., w * line, 1.), 0.5, WHITE, 0.45)?; }
                    }
                }
                Part::Month => {
                    let (y, m, _) = civil(self.day);
                    c.text(&words::month_year(m as usize - 1, y), line(8., 28.), Font { size: 15., bold: true, ..TEXT }, WHITE, 1.)?;
                    c.glow(ARROW, Self::arrows(&r).iter().find(|a| a.1 == self.hover).map(|a| a.0), 8., WHITE, 0.12)?;
                    for (b, _, g) in Self::arrows(&r) { c.text(g, b, icons(13.), WHITE, 0.9)?; }
                    let (first, at) = self.grid(&r);
                    for i in 0..7 { let b = at(i as i64); c.text(&words::day_letter(i), rect(b.left, b.top - 24., b.right - b.left, 22.), Font { centre: true, ..small }, WHITE, 0.5)?; }
                    let today = calendar::now().div_euclid(DAY);
                    // A new month slides in from the side it lies on, and the ring glides to the chosen day.
                    let month = (y * 12 + m) as f32;
                    let slide = (month - c.motion.to(PAGE, 0, month, FOLD)).clamp(-1., 1.);
                    let shown = (self.day - first, today - first);
                    let round = |i: i64| { let b = at(i); rect((b.left + b.right) / 2. - 14., b.top + 2., 28., 28.) };
                    c.glow(CHOSEN, (shown.0 != shown.1).then(|| round(shown.0)), 14., pal.accent, 0.30)?;
                    c.glow(DAYS_HOVER, match self.hover { Hit::Day(d) if d != self.day && d != today => Some(round(d - first)), _ => None }, 14., WHITE, 0.10)?;
                    c.clip(r, |c| c.moved(1., (0., 0.), (slide * 26., 0.), 1. - slide.abs() * 0.8, |c| { for i in 0..42 {
                        let (day, b) = (first + i, at(i));
                        let (_, dm, dd) = civil(day);
                        let k = rect((b.left + b.right) / 2. - 14., b.top + 2., 28., 28.);
                        if day == today { c.fill(k, 14., pal.accent, 0.9)?; }
                        c.text(&dd.to_string(), k, Font { centre: true, bold: day == today, ..TEXT }, if day == today { pal.back } else { WHITE }, if dm == m { 1. } else { 0.35 })?;
                        if day != today && self.on(day).next().is_some() { c.fill(rect((b.left + b.right) / 2. - 2., b.bottom - 6., 4., 4.), 2., pal.accent, 1.)?; }
                    } Ok::<(), Error>(()) }))?;
                }
                Part::Agenda => {
                    let (_, m, day) = civil(self.day);
                    c.text(&words::full_date(weekday(self.day) as usize, day, m as usize - 1, false, false), line(8., 20.), Font { bold: true, ..TEXT }, WHITE, 1.)?;
                    let (all, n) = self.agenda(&r);
                    if matches!(self.hover, Hit::Event(_)) { c.text(t("Right-click removes"), rect(r.right - 118., r.top + 8., 112., 20.), small, WHITE, 0.6)?; }
                    for (i, e) in all.iter().take(n).enumerate() {
                        let b = Self::row(&r, i);
                        if Self::typed(s, e).is_some_and(|t| self.hover == Hit::Event(t)) { c.fill(b, 8., WHITE, 0.08)?; }
                        c.fill(rect(b.left + 6., b.top + 6., 3., 16.), 1.5, pal.accent, 1.)?;
                        c.text(&if e.all_day { t("All day").into() } else if e.start < self.day * DAY { "\u{2026}".into() } else { hour(e.start) }, rect(b.left + 16., b.top, 48., 28.), small, WHITE, 0.7)?;
                        c.text(&e.title, rect(b.left + 66., b.top, b.right - b.left - 70., 28.), TEXT, WHITE, 1.)?;
                    }
                    if all.len() > n { c.text(&f("{} more", &[&(all.len() - n)]), Self::row(&r, n), small, WHITE, 0.6)?; }
                    let empty = if !d.calendar_note.is_empty() { &d.calendar_note } else if s.calendars.is_empty() { t("Search \u{201C}Gym Fri 7am\u{201D}, or paste a calendar link") } else { t("Nothing planned") };
                    if all.is_empty() { c.text(empty, line(36., 24.), small, WHITE, 0.65)?; }
                }
            }
        }
        Ok(())
    }
    fn on(&self, day: i64) -> impl Iterator<Item = &Event> { self.data.events.iter().filter(move |e| e.start < (day + 1) * DAY && e.start + (e.end - e.start).max(1) > day * DAY) }
}
fn zone_row(r: &Rect, i: usize) -> Rect { rect(r.left + 6., r.top + 6. + i as f32 * 24., r.right - r.left - 12., 24.) }
pub fn city(zone: &str) -> String { zone.rsplit('/').next().unwrap_or(zone).replace('_', " ") }
pub fn icons(size: f32) -> Font { Font { size, icons: true, centre: true, bold: false } }
pub fn gb(n: u64) -> f64 { n as f64 / (1u64 << 30) as f64 }
fn speed(n: u64) -> String { let k = n as f64 / 1000.; if k >= 1000. { format!("{:.1} MB/s", k / 1000.) } else { format!("{k:.0} KB/s") } }

#[cfg(test)]
mod tests {
    use super::*;
    /// What each question to this PC costs: cargo test --release cost_of_questions -- --ignored --nocapture
    #[test] #[ignore] fn cost_of_questions() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let used = || { let mut n = 0u64; unsafe { let _ = windows::Win32::System::WindowsProgramming::QueryThreadCycleTime(windows::Win32::System::Threading::GetCurrentThread(), &mut n); } n };
        let (t, c) = (Instant::now(), used());
        while t.elapsed().as_millis() < 200 {}
        let ghz = (used() - c) as f64 / t.elapsed().as_nanos() as f64;
        let cost = |name: &str, times: u32, f: &mut dyn FnMut()| { f(); let (t, c) = (Instant::now(), used()); for _ in 0..times { f(); } println!("{name:>16}: {:8.3} ms of processor, {:8.3} ms to wait", (used() - c) as f64 / ghz / 1e6 / times as f64, t.elapsed().as_secs_f64() * 1e3 / times as f64); };
        let s = Settings::default();
        for n in ["drives", "power plan", "connection", "recent files", "downloads", "notes"] { cost(n, 10, &mut || { let _ = (facts::source(n, &s, true).unwrap().2)(); }); }
        let (mut d, mut cpu, mut net) = (Data::default(), None, None);
        cost("numbers", 50, &mut || measure(&mut d, &mut cpu, &mut net, false));
        cost("with network", 50, &mut || measure(&mut d, &mut cpu, &mut net, true));
        let mut b = crate::busy::Busy::default();
        cost("busiest apps", 20, &mut || { b.look(); });
        let mut g = crate::graphics::Graphics::new();
        cost("graphics card", 20, &mut || { g.look(); });
        cost("AI limits", 10, &mut || { crate::limits::all(); });
        cost("open windows", 20, &mut || { crate::shell::windows(); });
        cost("all in words", 20, &mut || for k in BRIEF { let _ = d.brief(k.0); });
        cost("a copy", 100, &mut || { let _ = std::hint::black_box(d.clone()); });
    }
    #[test] fn own_widget() {
        let v = JsonValue::Parse(h!(r#"{"n": 12.345, "items": [{"name": "a"}, {"name": "b"}], "ok": true}"#)).unwrap();
        assert_eq!(fill("{n} of {items.1.name} {ok} {nope.x} {", &v), "12.35 of b true ? {");
        let o = own("file", r#"{"url": "https://a", "show": "{n}", "every": 0}"#).unwrap();
        assert_eq!((o.title.as_str(), o.every), ("file", MINUTE)); // never asks a website more than once a minute
        assert_eq!(own("f", r#"{"file": "x", "show": "{n}"}"#).unwrap().every, Duration::from_secs(2)); // zero would ask again without a pause
        assert!(own("x", "{oops").is_none());
        assert!(get("http://example.com").is_err());
    }
    #[test] fn money_and_sun() {
        let p = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!((pair("usd to eur"), pair("CHF/JPY"), pair("eur eur"), pair("abc usd"), pair("usd")), (p("USD", "EUR"), p("CHF", "JPY"), None, None, None));
        assert!(pair(&home_pair().0).is_none() && home_pair().0 != home_pair().1);
        assert_eq!([1.0697, 156.234, 0.006412, 17650.4, 0.93512].map(rate), ["1.070", "156.2", "0.006412", "17650", "0.9351"]);
        let at = moment("2026-12-27T16:42").unwrap();
        assert_eq!((at.rem_euclid(DAY), civil(at.div_euclid(DAY)), moment("soon")), (16 * 60 + 42, (2026, 12, 27), None));
        let now = calendar::now();
        let mut d = Data { sun: vec![(now - 5, true), (now + 60, false), (now + 900, true)], rate: Some(("EUR USD".into(), Some(1.0697))), traffic: vec![4_000, 2_000_000], ..Default::default() };
        assert_eq!((d.brief("sun").unwrap().more.as_str(), d.brief("currencies").unwrap().more.as_str()), ("Sunset", "1 EUR = 1.070 USD"));
        let past = d.brief("network").unwrap().past;
        assert!(past.len() == PAST && past[PAST - 1] == 0.9 && past[PAST - 2] < 0.01 && past[0] == 0.);
        assert_eq!(d.brief("next event").unwrap().more, "Nothing planned");
        let e = |start, title: &str| Event { start, end: start, title: title.into(), all_day: false };
        d.events = vec![e(now + 60 * 24 * 9, "Later"), e(now + 30, "Soon"), e(now - 30, "Past")];
        assert_eq!(d.brief("next event").unwrap().more, "Soon");
        d.events.sort_by_key(|e| e.start);
        let rows = |n: &str| d.details(n).rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!((rows("next event"), rows("sun"), rows("currencies")), (vec!["Soon".into(), "Later".into()], vec!["Sunset".into(), "Sunrise".into()], vec!["100 EUR".to_string(), "1 USD".into()]));
        assert_eq!((d.details("network").past.len(), d.details("nothing").rows.len()), (POINTS, 0));
    }
    /// Asks the real service, so it only runs when wanted: cargo test -- --ignored
    #[test] #[ignore] fn weather_answers() { let s = weather("Rome").unwrap(); assert!(s.card.text.contains('\u{B0}') && s.sun.len() >= 4 && s.hours.len() == 4 && s.air.as_ref().is_some_and(|a| a.worst().is_some()), "{s:?}"); println!("{s:?}"); assert!(exchange("EUR", "USD").is_ok_and(|r| r > 0.3 && r < 3.)); assert!(get("https://expired.badssl.com/").is_err()); }
    #[test] fn months_and_hits() {
        let mut b = Board::new(HWND::default());
        b.day = days(2026, 1, 31);
        b.month(1);
        assert_eq!(civil(b.day), (2026, 2, 28));
        b.month(-14);
        assert_eq!(civil(b.day), (2024, 12, 28));
        let s = Settings { todos: vec![store::Todo { text: "a".into(), ..Default::default() }], ..Default::default() };
        let (parts, _) = b.parts(&s);
        let r = parts.iter().find(|p| p.0 == Part::Month).unwrap().1;
        let (first, at) = b.grid(&r);
        assert_eq!((weekday(first), civil(first)), (0, (2024, 11, 25)));
        assert_eq!(b.hit(&s, at(8).left + 5., at(8).top + 5.), Hit::Day(first + 8));
        let t = parts.iter().find(|p| p.0 == Part::Todos).unwrap().1;
        assert_eq!((b.hit(&s, t.left + 20., t.top + 40.), b.hit(&s, t.left + 20., t.top + 70.)), (Hit::Todo(0), Hit::None));
    }
}
