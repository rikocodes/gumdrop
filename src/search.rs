//! The search box: apps, files, settings, sums and timers. Before you type it is the start panel: pinned apps, every app, and turning the PC off.
use crate::words::{self, f, t};
use crate::{ask, board, calendar, clip, day::MUTED, draw::*, image::{Image, Palette}, motion::{GLIDE, TOUCH}, panel::CUP, shell, store::{self, Pin}};
use std::{collections::HashMap, sync::{mpsc::*, Arc, Mutex}, time::Duration};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Power::SetSuspendState, Shutdown::LockWorkStation, Variant::*}, UI::{Shell::*, WindowsAndMessaging::*}}};

pub const WIDTH: f32 = 600.;
const INPUT: f32 = 52.;
/// The microphone at the end of the line.
pub const VOICE: Rect = Rect { left: WIDTH - 50., top: 8., right: WIDTH - 14., bottom: 44. };
const ROW: f32 = 44.;
const ROWS: usize = 7;
const FILES: usize = 4;
const ACROSS: usize = 6; // pinned apps in a line
const CELL: (f32, f32) = (96., 86.);
const FOOT: f32 = 52.;
const WHITE: [f32; 3] = [1.; 3];
// Names for the things that move.
const CHOSEN: u32 = 3; const CARET: u32 = 4; const NUDGE: u32 = 5; const RISE: u32 = 6; const LABEL: u32 = 7; const VOICED: u32 = 8;

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Open(String), Copy(String), Shot(Arc<clip::Shot>), Timer(Duration), Focus(Duration), StopTimer, Watch, Note(String), Type(&'static str), Nothing,
    Todo(store::Todo), Weather(String), News(String), Money(String), Calendar(String), Clock(String), Film(bool), StopFilm, SaveSpace(String), OpenSpace(String), DeleteSpace(String), SaveProfile(String), OpenProfile(String), DeleteProfile(String), NameFolder(u32, String),
    Event(String, i64, bool), Bar(&'static str), Launch(String), Power(Power), Setup, Choose(usize), Awake(Option<i64>), Microphone, Colour, Dark(bool), Repo(String), Countdown(Option<store::Typed>), Follow(&'static str, String), Habit(String),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power { Lock, Sleep, SignOut, Restart, Off }
#[derive(Clone, Debug)]
pub struct Found { pub title: String, pub note: String, pub action: Action, icon: Picture }
#[derive(Clone, PartialEq, Debug)]
enum Picture { App(String), Shot(Arc<clip::Shot>), Glyph(&'static str) }
/// Names the small copy of a picture among the icons.
fn shot_key(s: &clip::Shot) -> String { format!("{s:?}") }

type Apps = Arc<Mutex<Vec<(String, String)>>>; // name, id
type Recent = Arc<Mutex<Vec<String>>>; // paths, the newest first
type Files = Arc<Mutex<(String, Vec<String>)>>; // query, paths

pub struct Search {
    pub window: HWND, pub query: String, pub found: Vec<Found>, pub at: usize,
    apps: Apps, recent: Recent, files: Files, ask_files: Sender<String>, hub: HWND, msg: u32, icons: HashMap<String, Option<ID2D1Bitmap>>,
    top: usize, pub clips: Vec<(clip::Copied, bool)>, pub spaces: Vec<String>, pub filming: bool, pub profiles: Vec<String>, pub profile: String, pub bar: Vec<String>, zones: Vec<String>, pub pins: Vec<Pin>, pub folder: u32, pub quiet: bool, pub awake: bool, pub mic: Option<bool>, pub time: Option<(Vec<u64>, Vec<(String, String, u64)>)>, pub over: bool, pub sure: bool, // over: the mouse is on the microphone, folder: the one that gets a name, sure: the next press really restarts or turns off
}

impl Search {
    /// `msg` is posted to `hub` when apps, files or icons are ready.
    pub fn new(window: HWND, hub: HWND, msg: u32) -> Self {
        let (ask_files, rx) = channel();
        let files: Files = Default::default();
        let (out, to) = (files.clone(), hub.0 as usize);
        std::thread::spawn(move || find_files(rx, &out, HWND(to as _), msg));
        let s = Self { window, query: String::new(), filming: false, profiles: vec![], profile: String::new(), found: vec![], at: 0, apps: Default::default(), recent: Default::default(), files, ask_files, hub, msg, icons: HashMap::new(), top: 0, clips: vec![], spaces: vec![], bar: vec![], zones: vec![], pins: vec![], folder: 0, quiet: false, awake: false, mic: None, time: None, over: false, sure: false };
        s.load_apps();
        s
    }
    /// Runs in the background each time the box opens, so new apps appear without a restart.
    fn load_apps(&self) {
        let (out, recent, to, msg) = (self.apps.clone(), self.recent.clone(), self.hub.0 as usize, self.msg);
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
            let ready = || unsafe { let _ = PostMessageW(Some(HWND(to as _)), msg, WPARAM(0), LPARAM(0)); };
            if let Ok(a) = installed() { *out.lock().unwrap() = a; ready(); }
            let r = opened(40); // slower, so the apps go first
            *recent.lock().unwrap() = r;
            ready();
        });
    }
    pub fn open(&mut self) { self.query.clear(); self.at = 0; self.update(); self.load_apps(); }
    pub fn close(&mut self) { self.found.clear(); self.icons.clear(); self.clips.clear(); self.zones.clear(); }
    fn home(&self) -> bool { self.query.trim().is_empty() }
    fn lines(&self) -> f32 { self.pins.len().div_ceil(ACROSS) as f32 }
    pub fn height(&self) -> f32 {
        if self.home() { return INPUT + self.lines() * CELL.1 + FOOT }
        INPUT + if self.found.is_empty() { 0. } else { self.found.len().min(ROWS) as f32 * ROW + 8. }
    }
    /// Where item `i` of the start panel is: pinned apps, then All apps and Recent files, then the five buttons.
    fn seat(&self, i: usize) -> Rect {
        let y = INPUT + self.lines() * CELL.1 + 8.;
        match i.checked_sub(self.pins.len()) {
            None => rect(12. + (i % ACROSS) as f32 * CELL.0, INPUT + (i / ACROSS) as f32 * CELL.1, CELL.0, CELL.1),
            Some(0) => rect(12., y, 104., 36.),
            Some(1) => rect(120., y, 124., 36.),
            Some(n) => rect(WIDTH - 12. - (7 - n) as f32 * 40. + 4., y, 36., 36.),
        }
    }
    pub fn row(&self, x: f32, y: f32) -> Option<usize> {
        if self.home() { return (0..self.found.len()).find(|i| inside(&self.seat(*i), x, y)) }
        let n = ((y - INPUT) / ROW).floor();
        (n >= 0. && (n as usize) < self.found.len().min(ROWS)).then_some(n as usize + self.top)
    }
    pub fn step(&mut self, across: isize, down: isize) {
        self.sure = false;
        let (n, pins) = (self.found.len(), self.pins.len());
        if n == 0 { return }
        if !self.home() { self.at = (self.at as isize + down).rem_euclid(n as isize) as usize; return self.follow() }
        self.at = if self.at >= n { 0 } else if down > 0 && self.at < pins { (self.at + ACROSS).min(pins) } else if down < 0 && self.at >= pins { pins.saturating_sub(1) } else if down < 0 { self.at.checked_sub(ACROSS).unwrap_or(self.at) } else { self.at.saturating_add_signed(across).min(n - 1) };
    }
    /// Scrolls so the chosen row is visible.
    fn follow(&mut self) { self.top = self.top.clamp((self.at + 1).saturating_sub(ROWS), self.at); }
    /// Only for a long list, such as copied text.
    pub fn wheel(&mut self, by: isize) { if self.found.len() > ROWS { self.at = self.at.saturating_add_signed(by).min(self.found.len() - 1); self.follow(); } }
    pub fn ask(&mut self, q: &str) { self.query = q.into(); self.at = 0; self.update(); }

    pub fn typed(&mut self, c: u16) {
        type_in(&mut self.query, c);
        self.sure = false;
        self.at = 0;
        if self.query.trim().chars().count() >= 2 { let _ = self.ask_files.send(self.query.trim().to_lowercase()); }
        self.update();
    }
    /// Rebuilds the list from what is known now. Files join it when the Windows index answers.
    pub fn update(&mut self) {
        let q = self.query.trim().to_lowercase();
        let keep = self.found.get(self.at).filter(|_| self.at > 0).map(|f| f.action.clone());
        let before = self.found.len();
        self.found.clear();
        self.top = 0;
        if q.is_empty() {
            let one = |title: &str, action, g| Found { title: title.into(), note: String::new(), action, icon: Picture::Glyph(g) };
            self.found.extend(self.pins.iter().map(|p| Found { title: p.name.clone(), note: String::new(), action: Action::Launch(p.app.clone()), icon: Picture::App(format!("*{}", p.app)) }));
            self.found.extend([one(t("All apps"), Action::Type("apps "), "\u{E71D}"), one(t("Recent files"), Action::Type("recent "), "\u{E81C}"), one(t("Lock"), Action::Power(Power::Lock), "\u{E72E}"), one(t("Sleep"), Action::Power(Power::Sleep), "\u{E708}"),
                one(t("Sign out"), Action::Power(Power::SignOut), "\u{F3B1}"), one(t("Restart"), Action::Power(Power::Restart), "\u{E72C}"), one(t("Shut down"), Action::Power(Power::Off), "\u{E7E8}")]);
            // Nothing is chosen at first, so Enter in an empty box does nothing.
            if before != self.found.len() { self.at = self.found.len(); }
            return
        }
        if self.command() { self.at = keep.and_then(|k| self.found.iter().position(|f| f.action == k)).unwrap_or(0); self.follow(); return }
        let glyph = |title: String, note: &str, action, g| Found { title, note: note.into(), action, icon: Picture::Glyph(g) };
        let sum = ask::sum(&q);
        let typed = words::typed(&q);
        let unit = ask::convert(&q);
        let plain = sum.is_none() && unit.is_none() && ask::timer(&typed).is_none(); // sums and timers are not file names
        if let Some((n, u)) = unit { self.found.push(glyph(format!("{n} {u}"), t("Enter copies the answer"), Action::Copy(n), "\u{E8EF}")); }
        if let Some(a) = sum { self.found.push(glyph(a.clone(), t("Enter copies the answer"), Action::Copy(a), "\u{E8EF}")); }
        if let Some(d) = ask::timer(&typed) { self.found.push(if typed.starts_with("focus") { glyph(f("Focus for {}", &[&clock(d)]), t("Messages wait until it is over"), Action::Focus(d), "\u{E708}") } else { glyph(f("Start a timer for {}", &[&clock(d)]), t("Shows in the pill"), Action::Timer(d), "\u{E916}") }); }
        // Windows' own capture: an area, a window or a screen. What it copies lands in the clipboard history here too.
        if typed == "screenshot" { self.found.push(glyph(t("Take a screenshot").into(), t("Copied, and saved with your pictures"), Action::Open("ms-screenclip:".into()), "\u{E722}")); }
        if typed == "record" || typed == "record screen" {
            if self.filming { self.found.push(glyph(t("Stop the recording").into(), "", Action::StopFilm, "\u{E71A}")); } else {
                self.found.push(glyph(t("Record this screen").into(), t("With the sound of this PC, saved in your videos"), Action::Film(false), "\u{E714}"));
                self.found.push(glyph(t("Record this screen and the microphone").into(), t("With the sound of this PC, saved in your videos"), Action::Film(true), "\u{E720}"));
            }
        }
        if typed == "stopwatch" { self.found.push(glyph(t("Start the stopwatch").into(), t("Shows in the pill"), Action::Watch, "\u{E916}")); }
        if typed == "stopwatch" || typed == "stop timer" || q == "timer stop" || q == "cancel timer" { self.found.push(glyph(t("Stop the timer").into(), "", Action::StopTimer, "\u{E71A}")); }

        let files = self.files.lock().unwrap();
        // While a new answer is on its way, keep showing the old files that still match.
        let files: Vec<_> = files.1.iter().filter(|p| plain && (files.0 == q || name(p).to_lowercase().contains(&q))).take(FILES).cloned().collect();
        let mut hits: Vec<(u32, Found)> = self.apps.lock().unwrap().iter()
            .filter_map(|(n, id)| Some((rank(n, &q)?, Found { title: n.clone(), note: t("App  \u{2022}  Ctrl+P pins it to the bar").into(), action: Action::Open(format!("shell:AppsFolder\\{id}")), icon: Picture::App(format!("{id}|")) }))).collect();
        hits.extend(SETTINGS.iter().filter_map(|(n, extra, uri)| {
            // In both languages, because people know some pages by their English name.
            let best = |s: &'static str| rank(t(s), &q).or_else(|| rank(s, &q));
            let r = best(n).or_else(|| (q.len() >= 3).then(|| best(extra)).flatten().map(|r| r + 2))?;
            Some((r * 2 + 1, glyph(t(n).into(), t("Settings"), Action::Open(format!("ms-settings:{uri}")), "\u{E713}")))
        }));
        // It wins from the pages of Windows with the same words, because it is about this bar.
        hits.extend(rank(t("Gumdrop settings"), &q).or_else(|| (q.len() >= 3).then(|| rank(t("look theme colours dark light transparent"), &q)).flatten()).map(|r| (r * 2, glyph(t("Gumdrop settings").into(), t("How the bar looks and what it shows"), Action::Setup, "\u{E771}"))));
        hits.extend(rank(t("Do not disturb"), &q).or_else(|| rank("Do not disturb", &q)).map(|r| (r * 2, glyph(if self.quiet { t("Turn do not disturb off") } else { t("Turn do not disturb on") }.into(), t("Messages go to the list without a word"), Action::Choose(8), "\u{E7ED}"))));
        if let Some(r) = rank(t("Keep awake"), &q).or_else(|| rank("Keep awake", &q)) {
            let one = |title: &'static str, m| (r * 2, glyph(title.into(), t("Stops the PC from sleeping. The screen may turn off"), Action::Awake(m), CUP));
            if self.awake { hits.push(one(t("Let the PC sleep again"), None)); } else { hits.extend([one(t("Keep the PC awake"), Some(0)), one(t("Keep the PC awake for an hour"), Some(60))]); }
        }
        if let (Some(muted), Some(r)) = (self.mic, rank(t("Mute the microphone"), &q).or_else(|| rank("Mute the microphone", &q)).or_else(|| rank(t("Unmute the microphone"), &q))) {
            hits.push((r * 2, glyph(if muted { t("Unmute the microphone") } else { t("Mute the microphone") }.into(), t("In every app"), Action::Microphone, if muted { "\u{E720}" } else { MUTED })));
        }
        for (name, dark, sign) in [("Dark mode", true, "\u{E708}"), ("Light mode", false, "\u{E706}")] { hits.extend(rank(t(name), &q).or_else(|| rank(name, &q)).map(|r| (r * 2, glyph(t(name).into(), t("For Windows and its apps"), Action::Dark(dark), sign)))); }
        hits.extend(rank(t("Colour picker"), &q).or_else(|| rank("Color picker", &q)).map(|r| (r * 2, glyph(t("Colour picker").into(), t("Copies the colour of any point on the screen"), Action::Colour, "\u{EF3C}"))));
        hits.extend(self.spaces.iter().filter_map(|n| Some((rank(n, &q)? * 2, glyph(f("Open {}", &[&n]), t("Workspace"), Action::OpenSpace(n.clone()), "\u{E737}")))));
        hits.sort_by_key(|h| (h.0, h.1.title.chars().count()));
        // With a time it can only be an event. "USA today" may well be an app, so that offer comes last.
        let event = ask::event(self.query.trim(), calendar::now()).map(|(t, at, all_day)| (all_day, glyph(f("Add {}", &[&t]), &ask::when(at, all_day), Action::Event(t, at, all_day), "\u{E787}")));
        if let Some((all_day, e)) = event { if all_day { hits.push((9, e)); hits.truncate(ROWS); } else { self.found.push(e); } }
        let room = (ROWS - 1).saturating_sub(self.found.len());
        self.found.extend(hits.into_iter().map(|h| h.1).take(room - files.len().min(room)));
        self.found.extend(files.into_iter().map(|p| Found { title: name(&p).into(), note: p.rsplit_once('\\').map_or("", |x| x.0).into(), icon: Picture::App(format!("|{p}")), action: Action::Open(p) }).take(room));
        self.found.truncate(ROWS - 1);
        let typed = self.query.trim();
        self.found.push(glyph(f("Search the web for \u{201C}{}\u{201D}", &[&typed]), t("Google, in your browser"), Action::Open(web(typed)), "\u{E774}"));
        self.at = keep.and_then(|k| self.found.iter().position(|f| f.action == k)).unwrap_or(0);
    }

    /// Requests that start with a word of their own. True when this is one, so nothing else is searched.
    fn command(&mut self) -> bool {
        let q = words::typed(self.query.trim());
        let row = |title: String, note: &str, action, g| Found { title, note: note.into(), action, icon: Picture::Glyph(g) };
        let mut v = vec![];
        if q == "?" || q.eq_ignore_ascii_case("help") {
            v = HELP.iter().map(|(typed, n, a, g)| row(t(typed).into(), t(n), Action::Type(a), g)).collect();
        } else if let Some(f) = after(&q, "clip").or(after(&q, "clipboard")) {
            let f = f.to_lowercase();
            v.extend(self.clips.iter().filter(|c| match &c.0 { clip::Copied::Text(t) => t.to_lowercase().contains(&f), clip::Copied::Shot(_) => "picture".starts_with(&f) || words::t("Pictures").to_lowercase().starts_with(&f) }).map(|(t, pin)| match t {
                clip::Copied::Shot(s) => Found { title: words::f("Picture, {} \u{D7} {}", &[&s.w, &s.h]), note: words::f("Copied at {}", &[&crate::clock::at(s.at.rem_euclid(calendar::DAY))]), action: Action::Shot(s.clone()), icon: Picture::Shot(s.clone()) },
                clip::Copied::Text(t) => row(t.split_whitespace().take(40).collect::<Vec<_>>().join(" "), if *pin { words::t("Pinned") } else { "" }, Action::Copy(t.clone()), if *pin { "\u{E840}" } else { "\u{E8C8}" }),
            }));
            if v.is_empty() { v.push(row(if f.is_empty() { t("Nothing copied yet") } else { t("Nothing you copied matches") }.into(), t("Enter copies, Ctrl+P pins text"), Action::Nothing, "\u{E8C8}")); }
        } else if let Some(d) = after(&q, "todo").filter(|t| !t.is_empty()) {
            let d = ask::todo(d, calendar::now());
            v.push(row(f("Add to-do: {}", &[&d.text]), &d.due.map_or(t("Shows on the board. A day or a time after it adds an alert").into(), |(at, all_day)| f("Due {}", &[&ask::when(at, all_day)])), Action::Todo(d), "\u{E73A}"));
        } else if q.eq_ignore_ascii_case("screen time") {
            use crate::usage::long;
            match &self.time {
                None => v.push(row(t("Keep track of screen time").into(), t("How long you use each app. It stays on this PC"), Action::Choose(10), "\u{E916}")),
                Some((days, apps)) => {
                    let before = &days[1..];
                    let used = before.iter().filter(|d| **d > 0).count() as u64;
                    v.push(row(f("Today  \u{2022}  {}", &[&long(days[0])]), &if used == 0 { String::new() } else { f("{} a day before that", &[&long(before.iter().sum::<u64>() / used)]) }, Action::Nothing, "\u{E916}"));
                    v.extend(apps.iter().map(|(name, app, s)| Found { title: name.clone(), note: long(*s), action: Action::Launch(app.clone()), icon: Picture::App(format!("*{app}")) }));
                }
            }
        } else if let Some(n) = after(&q, "note").or(after(&q, "notes")) {
            v.push(row(if n.is_empty() { t("Open your notes").into() } else { f("Add to your notes: {}", &[&n]) }, t("Kept in notes.txt on this PC"), Action::Note(n.into()), "\u{E70B}"));
        } else if let Some(c) = after(&q, "weather").filter(|t| !t.is_empty()) {
            if c.eq_ignore_ascii_case("off") { v.push(row(t("Turn the weather off").into(), "", Action::Weather(String::new()), "\u{E753}")); }
            else { v.push(row(f("Show the weather for {}", &[&c]), t("Sends the city to Open-Meteo.com"), Action::Weather(c.into()), "\u{E753}")); }
        } else if let Some(l) = after(&q, "headlines").filter(|t| !t.is_empty()) {
            v.push(if l.starts_with("https://") { row(t("Show the headlines of this feed").into(), l, Action::News(l.into()), "\u{E736}") }
                else if l.eq_ignore_ascii_case("off") { row(t("Back to the usual headlines").into(), "", Action::News(String::new()), "\u{E736}") }
                else { row(t("Paste the address of a news feed").into(), t("RSS or Atom, starting with https://"), Action::Nothing, "\u{E736}") });
        } else if let Some(r) = after(&q, "github").filter(|t| !t.is_empty()) {
            v.push(if r.eq_ignore_ascii_case("off") { row(t("Stop following every repository").into(), "", Action::Repo(String::new()), "\u{E734}") }
                else if let Some(n) = crate::github::named(r) { row(f("Follow {}, or stop following it", &[&n]), t("Its stars, issues and pull requests, asked from GitHub"), Action::Repo(n), "\u{E734}") }
                else { row(t("Type the owner and the name of a public repository").into(), &f("Such as {}", &[&"microsoft/terminal"]), Action::Nothing, "\u{E734}") });
        } else if let Some(d) = after(&q, "countdown").filter(|t| !t.is_empty()) {
            v.push(if d.eq_ignore_ascii_case("off") { row(t("Forget every countdown").into(), "", Action::Countdown(None), "\u{E823}") }
                else if let Some((title, at, all_day)) = ask::event(d, calendar::now()) { row(f("Count the days to {}", &[&title]), &ask::when(at, all_day), Action::Countdown(Some(store::Typed { title, at, all_day })), "\u{E823}") }
                else { row(t("Type what you wait for, and its day").into(), &f("Such as {}", &[&format!("Rome {}", words::day_month(12, 7, false))]), Action::Nothing, "\u{E823}") });
        } else if let Some(u) = after(&q, "stock").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Stop following every share").into(), "", Action::Follow("stocks", String::new()), "\u{E9D2}") }
                else if let Some(u) = crate::accounts::symbol(u) { row(f("Follow {}, or stop following it", &[&u]), t("Shares in the United States, with a free key of Finnhub"), Action::Follow("stocks", u), "\u{E9D2}") }
                else { row(t("Type the symbol of a share").into(), &f("Such as {}", &[&"AAPL"]), Action::Nothing, "\u{E9D2}") });
        } else if let Some(u) = after(&q, "youtube").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Stop following every channel").into(), "", Action::Follow("youtube", String::new()), "\u{E714}") }
                else if let Some(u) = crate::accounts::handle(u) { row(f("Follow {}, or stop following it", &[&format!("@{u}")]), t("Its subscribers next to the clock, with a key of your own"), Action::Follow("youtube", u), "\u{E714}") }
                else { row(t("Type the name of a channel").into(), &f("Such as {}", &[&"@YouTube"]), Action::Nothing, "\u{E714}") });
        } else if let Some(u) = after(&q, "gmail").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Forget the address").into(), "", Action::Follow("gmail", String::new()), "\u{E715}") }
                else if let Some(u) = crate::mail::address(u) { row(f("Follow {}, or stop following it", &[&u]), t("Its unread mail next to the clock"), Action::Follow("gmail", u), "\u{E715}") }
                else { row(t("Type your address").into(), &f("Such as {}", &[&"name@gmail.com"]), Action::Nothing, "\u{E715}") });
        } else if let Some(u) = after(&q, "football").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Stop following every club").into(), "", Action::Follow("football", String::new()), "\u{E774}") }
                else if let Some(u) = crate::accounts::club(u) { row(f("Follow {}, or stop following it", &[&u]), t("Its matches next to the clock, with a free key of football-data.org"), Action::Follow("football", u), "\u{E774}") }
                else { row(t("Type the name of a club").into(), &f("Such as {}", &[&"Juventus"]), Action::Nothing, "\u{E774}") });
        } else if let Some(u) = after(&q, "habit").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Forget every habit").into(), "", Action::Habit(String::new()), "\u{E73E}") }
                else { row(f("Keep up {}, or forget it", &[&u]), t("Counts the days in a row"), Action::Habit(u.chars().take(40).collect()), "\u{E73E}") });
        } else if let Some(u) = after(&q, "website").filter(|t| !t.is_empty()) {
            v.push(if u.eq_ignore_ascii_case("off") { row(t("Stop watching every website").into(), "", Action::Follow("websites", String::new()), "\u{E95E}") }
                else if let Some(u) = crate::facts::site(u) { row(f("Watch {}, or stop watching it", &[&u]), t("Asks it every five minutes whether it still answers"), Action::Follow("websites", u), "\u{E95E}") }
                else { row(t("Type the address of a website").into(), &f("Such as {}", &[&"example.com"]), Action::Nothing, "\u{E95E}") });
        } else if let Some(m) = after(&q, "currency").or(after(&q, "currencies")) {
            v.push(match board::pair(m) {
                Some((a, b)) => row(f("Show {} in {}", &[&a, &b]), t("Asks Frankfurter.dev for the daily rate"), Action::Money(format!("{a} {b}")), "\u{E8AB}"),
                None => row(t("Type two currencies").into(), &f("Such as {}", &[&"EUR USD"]), Action::Nothing, "\u{E8AB}"),
            });
        } else if let Some(l) = after(&q, "calendar").filter(|t| !t.is_empty()) {
            if l.eq_ignore_ascii_case("off") { v.push(row(t("Remove all calendars").into(), "", Action::Calendar(String::new()), "\u{E787}")); }
            else if l.starts_with("https://") || l.starts_with("webcal://") || l.to_lowercase().ends_with(".ics") { v.push(row(t("Add this calendar").into(), l, Action::Calendar(l.into()), "\u{E787}")); }
            else { v.push(row(t("Paste a calendar link").into(), t("It starts with https://. The path of an .ics file works too"), Action::Nothing, "\u{E787}")); }
        } else if let Some(c) = after(&q, "clock").filter(|t| !t.is_empty()) {
            if self.zones.is_empty() { self.zones = calendar::zones(); }
            let c = c.to_lowercase();
            let mut z: Vec<_> = self.zones.iter().filter_map(|z| Some((rank(&board::city(z), &c)?, z))).collect();
            z.sort();
            v.extend(z.iter().take(ROWS).map(|(_, z)| row(f("Add a clock for {}", &[&board::city(z)]), z, Action::Clock(z.to_string()), "\u{E917}")));
            if v.is_empty() { v.push(row(t("No place by that name").into(), t("Try the biggest city nearby"), Action::Nothing, "\u{E917}")); }
        } else if let Some(f) = after(&q, "apps") {
            let f = f.to_lowercase();
            let mut a: Vec<_> = self.apps.lock().unwrap().iter().filter(|a| f.is_empty() || rank(&a.0, &f).is_some()).cloned().collect();
            a.sort_by_key(|a| (rank(&a.0, &f).filter(|_| !f.is_empty()), a.0.to_lowercase()));
            v.extend(a.into_iter().map(|(n, id)| Found { title: n, note: t("Ctrl+P pins it to the bar").into(), action: Action::Open(format!("shell:AppsFolder\\{id}")), icon: Picture::App(format!("{id}|")) }));
        } else if let Some(f) = after(&q, "recent") {
            let f = f.to_lowercase();
            v.extend(self.recent.lock().unwrap().iter().filter(|p| name(p).to_lowercase().contains(&f)).map(|p| Found { title: name(p).into(), note: p.rsplit_once('\\').map_or("", |x| x.0).into(), icon: Picture::App(format!("|{p}")), action: Action::Open(p.clone()) }));
            if v.is_empty() { v.push(row(if f.is_empty() { t("No recent files") } else { t("No recent file matches") }.into(), t("Windows keeps this list, and can be told not to in its privacy settings"), Action::Nothing, "\u{E81C}")); }
        } else if let Some(n) = after(&q, "bar").filter(|n| board::briefs().any(|b| board::called(b.1.0, n))) {
            v.extend(board::briefs().map(|b| b.1).filter(|b| board::called(b.0, n)).map(|k| { let n = k.0;  let (on, name) = (self.bar.iter().any(|b| b == n), t(board::label(n)).to_lowercase()); row(if on { f("Hide {} in the bar", &[&name]) } else { f("Show {} in the bar", &[&name]) }, t("Next to the clock"), Action::Bar(n), board::mark(k)) }));
        } else if let Some(n) = after(&q, "name folder").filter(|_| self.folder > 0) {
            v.push(row(if n.is_empty() { t("Name the folder after its apps").into() } else { f("Name the folder {}", &[&n]) }, if n.is_empty() { t("Or type a name") } else { "" }, Action::NameFolder(self.folder, n.into()), "\u{E8B7}"));
        } else if let Some(n) = after(&q, "save workspace").filter(|t| !t.is_empty()) {
            let old = self.spaces.iter().any(|s| s.eq_ignore_ascii_case(n));
            v.push(row(if old { f("Replace workspace {}", &[&n]) } else { f("Save workspace {}", &[&n]) }, t("Remembers which windows are open, and where"), Action::SaveSpace(n.into()), "\u{E74E}"));
        } else if let Some(n) = after(&q, "save profile").filter(|t| !t.is_empty()) {
            let old = self.profiles.iter().any(|s| s.eq_ignore_ascii_case(n));
            v.push(row(if old { f("Replace profile {}", &[&n]) } else { f("Save profile {}", &[&n]) }, t("Remembers the apps, the places and the look of the bar"), Action::SaveProfile(n.into()), "\u{E74E}"));
        } else if let Some(n) = after(&q, "delete profile") {
            v.extend(self.profiles.iter().filter(|s| s.to_lowercase().contains(&n.to_lowercase())).map(|s| row(f("Delete profile {}", &[&s]), t("The bar stays as it is"), Action::DeleteProfile(s.clone()), "\u{E74D}")));
        } else if let Some(n) = after(&q, "profile").or(after(&q, "profiles")) {
            v.extend(self.profiles.iter().filter(|s| s.to_lowercase().contains(&n.to_lowercase())).map(|s| row(f("Switch to {}", &[&s]), if *s == self.profile { t("On now") } else { t("Profile") }, Action::OpenProfile(s.clone()), "\u{E748}")));
            if v.is_empty() { v.push(row(t("Save the bar as a profile").into(), t("Type a name after \u{201C}save profile\u{201D}"), Action::Type("save profile "), "\u{E74E}")); }
        } else if let Some(n) = after(&q, "delete workspace") {
            v.extend(self.spaces.iter().filter(|s| s.to_lowercase().contains(&n.to_lowercase())).map(|s| row(f("Delete workspace {}", &[&s]), t("Windows stay open"), Action::DeleteSpace(s.clone()), "\u{E74D}")));
        } else if let Some(n) = after(&q, "workspace").or(after(&q, "workspaces")) {
            v.extend(self.spaces.iter().filter(|s| s.to_lowercase().contains(&n.to_lowercase())).map(|s| row(f("Open {}", &[&s]), t("Workspace"), Action::OpenSpace(s.clone()), "\u{E737}")));
            if v.is_empty() { v.push(row(t("Save the open windows").into(), t("Type a name after \u{201C}save workspace\u{201D}"), Action::Type("save workspace "), "\u{E74E}")); }
        }
        self.found = v;
        !self.found.is_empty()
    }

    pub fn draw(&self, c: &mut Canvas, pal: Palette, h: f32) -> Result<()> {
        c.plate(rect(0., 0., WIDTH, h), 24., crate::SHADE, pal)?;
        c.text("\u{E721}", rect(16., 0., 24., INPUT), icons(16.), pal.accent, 1.)?;
        let big = Font { size: 16., ..TEXT };
        let hint = self.query.is_empty();
        c.text(if hint { t("Search apps, files and the web, or type ? for more") } else { &self.query }, rect(50., 0., VOICE.left - 56., INPUT), big, WHITE, if hint { 0.5 } else { 1. })?;
        let x = if hint { 50. } else { 51. + c.width(&self.query, big) };
        let x = c.motion.to(CARET, 0, x, (0.09, 0.));
        if x < VOICE.left - 4. { c.fill(rect(x - 1., 16., 1.5, 20.), 0.5, pal.accent, 1.)?; }
        let over = c.motion.to(VOICED, 0, self.over as u8 as f32, TOUCH);
        c.fill(VOICE, 12., WHITE, 0.09 * over)?;
        c.text("\u{E720}", VOICE, icons(15.), WHITE, 0.65 + 0.35 * over)?;
        c.clip(rect(0., 0., WIDTH, h - 4.), |c| if self.home() { self.start(c, pal) } else { self.rows(c, pal) })
    }
    fn start(&self, c: &mut Canvas, pal: Palette) -> Result<()> {
        c.glow(CHOSEN, (self.at < self.found.len()).then(|| self.seat(self.at)), 14., pal.accent, 0.18)?;
        let small = Font { size: 12., ..TEXT };
        for (i, f) in self.found.iter().enumerate() {
            let (r, on) = (self.seat(i), i == self.at);
            let mid = ((r.left + r.right) / 2., (r.top + r.bottom) / 2.);
            let up = c.motion.to(RISE, i as isize, on as u8 as f32, GLIDE);
            match &f.icon {
                Picture::App(a) => {
                    if let Some(Some(b)) = self.icons.get(a) { c.moved(1. + 0.08 * up, (mid.0, r.top + 30.), (0., -1.5 * up), 1., |c| c.picture(b, rect(mid.0 - 16., r.top + 14., 32., 32.), 0., 1.))?; }
                    else if self.icons.contains_key(a) { c.text("\u{E737}", rect(mid.0 - 16., r.top + 14., 32., 32.), icons(24.), WHITE, 0.7)?; }
                    c.text(&f.title, rect(r.left + 6., r.top + 54., CELL.0 - 12., 20.), Font { centre: true, ..small }, WHITE, 0.85)?;
                }
                Picture::Shot(_) => {} // never at the start
                Picture::Glyph(g) if matches!(f.action, Action::Type(_)) => { c.text(g, rect(r.left + 10., r.top, 20., 36.), icons(14.), pal.accent, 1.)?; c.text(&f.title, rect(r.left + 38., r.top, r.right - r.left - 42., 36.), TEXT, WHITE, 0.9)?; }
                Picture::Glyph(g) => c.moved(1. + 0.1 * up, mid, (0., 0.), 1., |c| c.text(g, r, icons(15.), WHITE, 0.75 + 0.25 * up))?,
            }
        }
        // The buttons have no words of their own, so the chosen one is named beside them.
        let named = self.found.get(self.at).filter(|f| matches!(f.action, Action::Power(_)));
        let shown = c.motion.to(LABEL, 0, named.is_some() as u8 as f32, TOUCH);
        if let Some(f) = named {
            let t = if self.sure { words::f("Press again to {}", &[&f.title.to_lowercase()]) } else { f.title.clone() };
            let (w, x) = (c.width(&t, small), self.seat(self.pins.len() + 2));
            c.text(&t, rect(x.left - w - 12. + 4. * (1. - shown), x.top, w + 4., 36.), small, if self.sure { [1., 0.62, 0.2] } else { WHITE }, 0.8 * shown)?;
        }
        Ok(())
    }
    fn rows(&self, c: &mut Canvas, pal: Palette) -> Result<()> {
        c.glow(CHOSEN, (!self.found.is_empty()).then(|| rect(8., INPUT + self.at.saturating_sub(self.top) as f32 * ROW, WIDTH - 16., ROW)), 14., pal.accent, 0.18)?;
        for (i, f) in self.found.iter().enumerate().skip(self.top).take(ROWS) {
            let y = INPUT + (i - self.top) as f32 * ROW;
            let r = rect(20., y + 10., 24., 24.);
            let on = c.motion.to(NUDGE, (i - self.top) as isize, (i == self.at) as u8 as f32, TOUCH);
            match &f.icon {
                Picture::App(a) => if let Some(Some(b)) = self.icons.get(a) { c.picture(b, r, 0., 1.)? },
                Picture::Shot(s) => if let Some(Some(b)) = self.icons.get(&shot_key(s)) { let k = 32. / s.w.max(s.h) as f32; let (w, h) = ((s.w as f32 * k).max(2.), (s.h as f32 * k).max(2.)); c.picture(b, rect(32. - w / 2., y + 22. - h / 2., w, h), 3., 1.)? },
                Picture::Glyph(g) => c.text(g, r, icons(18.), pal.accent, 1.)?,
            }
            let w = c.width(&f.title, TEXT).min(WIDTH * 0.55);
            c.text(&f.title, rect(56., y, w + 4., ROW), TEXT, WHITE, 1.)?;
            c.text(&f.note, rect(56. + w + 14., y, WIDTH - w - 118., ROW), Font { size: 12., ..TEXT }, WHITE, if f.note == t("Ctrl+P pins it to the bar") { 0.55 * on } else { 0.55 })?; // the same tip on every line would be noise
            if on > 0.01 { c.text("\u{E751}", rect(WIDTH - 42. - 4. * (1. - on), y, 24., ROW), icons(12.), WHITE, 0.6 * on)?; }
        }
        Ok(())
    }
    /// Loads one missing icon, so typing never waits for a slow one. True when there was one to load.
    pub fn load_icon(&mut self, c: &Canvas, scale: f32) -> bool {
        if let Some(s) = self.found.iter().skip(self.top).take(ROWS).find_map(|f| match &f.icon { Picture::Shot(s) if !self.icons.contains_key(&shot_key(s)) => Some(s.clone()), _ => None }) { self.icons.insert(shot_key(&s), c.bitmap(&s.small).ok()); return true }
        let Some(a) = self.found.iter().skip(self.top).take(if self.home() { 60 } else { ROWS }).find_map(|f| match &f.icon { Picture::App(a) if !self.icons.contains_key(a) => Some(a.clone()), _ => None }) else { return false };
        // A star marks the bigger icon of the start panel.
        let b = shell::icon(a.trim_start_matches('*'), (if a.starts_with('*') { 32. } else { 24. } * scale) as i32).and_then(|i: Image| c.bitmap(&i).ok());
        self.icons.insert(a, b);
        true
    }
}
/// What follows a command word, or None when `q` is not that command.
pub fn after<'a>(q: &'a str, word: &str) -> Option<&'a str> {
    let (a, b) = q.split_at_checked(word.len())?;
    (a.eq_ignore_ascii_case(word) && (b.is_empty() || b.starts_with(' '))).then(|| b.trim())
}
pub const HELP: &[(&str, &str, &str, &str)] = &[
    ("apps", "Every app on this PC, by name", "apps ", "\u{E71D}"),
    ("recent", "Files you opened lately", "recent ", "\u{E81C}"),
    ("clip", "Text and pictures you copied before", "clip ", "\u{E8C8}"), ("save workspace work", "Remembers the open windows. Later, \u{201C}workspace\u{201D} opens them", "save workspace ", "\u{E74E}"),
    ("save profile work", "Remembers how the bar is set up. Later, \u{201C}profile\u{201D} switches to it", "save profile ", "\u{E748}"),
    ("Gym Fri 7am", "Adds an event. The pill tells you 30 minutes before", "", "\u{E787}"), ("bar processor", "Keeps a small number next to the clock", "bar ", "\u{E950}"),
    ("todo pay rent friday 9am", "Adds a to-do to the board. The pill tells you when it is time", "todo ", "\u{E73A}"), ("timer 10 min", "Counts down in the pill", "timer ", "\u{E916}"), ("screenshot", "An area, a window or the whole screen", "screenshot", "\u{E722}"), ("record", "Films the screen the mouse is on. A click on the pill stops it", "record", "\u{E714}"), ("screen time", "How long you used each app today", "screen time", "\u{E916}"), ("stopwatch", "Counts up in the pill", "stopwatch", "\u{E916}"), ("note wifi code 1234", "Writes a line in your notes. Without a line it opens them", "note ", "\u{E70B}"), ("weather Rome", "Shows it on the board", "weather ", "\u{E753}"),
    ("headlines https://\u{2026}", "The news of any RSS or Atom feed next to the clock", "headlines ", "\u{E736}"),
    ("github owner/name", "Keeps the stars of a public repository next to the clock", "github ", "\u{E734}"),
    ("countdown Rome 12 August", "Counts the days next to the clock", "countdown ", "\u{E823}"), ("website example.com", "Tells next to the clock whether it still answers", "website ", "\u{E95E}"), ("stock AAPL", "Keeps the price of a share next to the clock", "stock ", "\u{E9D2}"), ("gmail name@gmail.com", "Keeps your unread mail next to the clock", "gmail ", "\u{E715}"), ("football Juventus", "Keeps the matches of a club next to the clock", "football ", "\u{E774}"), ("habit read", "Counts the days in a row that you did it", "habit ", "\u{E73E}"), ("youtube @YouTube", "Keeps the subscribers of a channel next to the clock", "youtube ", "\u{E714}"),
    ("colour picker", "Copies the colour of any point on the screen", "colour picker", "\u{EF3C}"),
    ("10 km in miles", "Lengths, weights, volumes, speeds and temperatures", "", "\u{E8EF}"),
    ("clock Tokyo", "Adds a clock to the board", "clock ", "\u{E917}"), ("currency EUR USD", "Keeps an exchange rate next to the clock", "currency ", "\u{E8AB}"), ("calendar https://\u{2026}", "Adds any calendar link to the board", "calendar ", "\u{E787}"),
];
/// Letters and digits stay, everything else is written as its bytes, so a search can never change the address.
fn web(q: &str) -> String { format!("https://www.google.com/search?q={}", q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()) }
fn icons(size: f32) -> Font { Font { size, icons: true, centre: true, bold: false } }
fn name(p: &str) -> &str { p.rsplit('\\').next().unwrap_or(p) }
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// One key press in a line of text.
pub fn type_in(t: &mut String, c: u16) {
    match c {
        8 => { t.pop(); }
        127 => { let s = t.trim_end(); let n = s.rfind(' ').map_or(0, |i| i + 1); t.truncate(n); } // Ctrl+Backspace
        22 => t.push_str(&clip::paste().unwrap_or_default().chars().filter(|c| !c.is_control()).take(1000).collect::<String>()), // Ctrl+V
        // shortcut: characters outside the basic plane (emoji) are ignored, join surrogate pairs if anyone searches with them.
        _ => if let Some(c) = char::from_u32(c as u32).filter(|c| !c.is_control()) { t.push(c) },
    }
}
/// Lower is better: whole name, start of the name, start of a word, anywhere. `q` is lower case.
pub fn rank(name: &str, q: &str) -> Option<u32> {
    let (n, q) = (words::fold(name), words::fold(q));
    let q = q.as_str();
    if n == q { return Some(0) }
    if n.starts_with(q) { return Some(1) }
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).collect();
    if q.split_whitespace().all(|p| words.iter().any(|w| w.starts_with(p))) { return Some(2) }
    (q.chars().count() >= 2 && n.contains(q)).then_some(3)
}

pub fn run(a: &Action) {
    unsafe {
        match a {
            Action::Open(p) => { ShellExecuteW(None, w!("open"), &HSTRING::from(p.as_str()), None, None, SW_SHOWNORMAL); }
            Action::Copy(t) => clip::copy(t),
            Action::Shot(s) => clip::copy_shot(s.clone()),
            Action::Power(_) if crate::BESIDE.load(std::sync::atomic::Ordering::SeqCst) => {} // a bar under test never ends your work
            Action::Power(Power::Lock) => { let _ = LockWorkStation(); }
            Action::Power(Power::Sleep) => { std::thread::spawn(|| SetSuspendState(false, false, false)); } // returns when the PC wakes up
            // Windows' own command. It asks programs with unsaved work first.
            Action::Power(p) => { ShellExecuteW(None, None, w!("shutdown.exe"), match p { Power::Off => w!("/s /t 0"), Power::SignOut => w!("/l"), _ => w!("/r /t 0") }, None, SW_HIDE); }
            _ => {} // the bar itself does the rest
        }
    }
}
/// The files opened last, from the shortcuts that Windows itself keeps. Those that are gone are left out, and so are folders.
pub fn opened(most: usize) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(format!("{}\\Microsoft\\Windows\\Recent", std::env::var("APPDATA").unwrap_or_default())) else { return vec![] };
    let mut all: Vec<_> = dir.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "lnk")).filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    all.sort_by(|a, b| b.cmp(a));
    let mut v: Vec<String> = vec![];
    for (_, l) in all.into_iter().take(120) {
        if let Some(p) = target(&l).filter(|p| !v.contains(p) && std::path::Path::new(p).is_file()) { v.push(p); }
        if v.len() == most { break }
    }
    v
}
fn target(link: &std::path::Path) -> Option<String> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link), STGM_READ).ok()?;
        let mut b = [0u16; 1024];
        l.GetPath(&mut b, std::ptr::null_mut(), 0).ok()?;
        let p = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
        (!p.is_empty() && !p.starts_with("\\\\")).then_some(p) // a file on another PC could keep us waiting
    }
}
/// Everything in the Start menu's app list.
fn installed() -> Result<Vec<(String, String)>> {
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut v = vec![];
        loop {
            let mut one = [None];
            if all.Next(&mut one, None).is_err() { break }
            let Some(i) = one[0].take() else { break };
            let get = |k| i.GetDisplayName(k).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s });
            if let (Ok(n), Ok(id)) = (get(SIGDN_NORMALDISPLAY), get(SIGDN_PARENTRELATIVEPARSING)) { v.push((n, id)); }
        }
        Ok(v)
    }
}

/// Asks the Windows Search index. It runs on its own thread and always answers the newest question.
fn find_files(rx: Receiver<String>, out: &Files, hub: HWND, msg: u32) {
    unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
    let mut db: Option<IDispatch> = None;
    while let Ok(mut q) = rx.recv() {
        while let Ok(newer) = rx.try_recv() { q = newer; }
        let r = (|| {
            if db.is_none() { db = Some(connect()?); }
            query(db.as_ref().unwrap(), &q)
        })();
        // The index service can restart. Connect again next time.
        if r.is_err() { db = None; }
        *out.lock().unwrap() = (q, r.unwrap_or_default());
        unsafe { let _ = PostMessageW(Some(hub), msg, WPARAM(0), LPARAM(0)); }
    }
}
fn connect() -> Result<IDispatch> {
    unsafe {
        let d: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("ADODB.Connection"))?, None, CLSCTX_INPROC_SERVER)?;
        call(&d, w!("Open"), DISPATCH_METHOD, &["Provider=Search.CollatorDSO;Extended Properties='Application=Windows';".into()])?;
        Ok(d)
    }
}
fn query(db: &IDispatch, q: &str) -> Result<Vec<String>> {
    // Only letters and digits reach the query, so what is typed can never change its meaning.
    let words: Vec<String> = q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| format!("\"{w}*\"")).collect();
    if words.is_empty() { return Ok(vec![]) }
    let sql = format!("SELECT TOP 100 System.ItemUrl FROM SYSTEMINDEX WHERE SCOPE='file:' AND CONTAINS(System.FileName,'{}') ORDER BY System.DateModified DESC", words.join(" AND "));
    let rows = object(call(db, w!("Execute"), DISPATCH_METHOD, &[sql.as_str().into()])?)?;
    let mut v = vec![];
    while !bool::try_from(&call(&rows, w!("EOF"), DISPATCH_PROPERTYGET, &[])?)? {
        let fields = object(call(&rows, w!("Fields"), DISPATCH_PROPERTYGET, &[])?)?;
        let field = object(call(&fields, w!("Item"), DISPATCH_PROPERTYGET, &[0i32.into()])?)?;
        // The address, because the display path is translated ("C:\Utilisateurs") and cannot be opened.
        let url = BSTR::try_from(&call(&field, w!("Value"), DISPATCH_PROPERTYGET, &[])?)?.to_string();
        if let Some(p) = url.strip_prefix("file:").map(|p| p.replace('/', "\\")).filter(|p| wanted(p)) { v.push(p); }
        call(&rows, w!("MoveNext"), DISPATCH_METHOD, &[])?;
    }
    // Newest first already; a better match on the name comes before a newer file.
    v.sort_by_key(|p| rank(name(p), q).unwrap_or(4));
    v.truncate(FILES);
    Ok(v)
}
/// Leaves out what programs write for themselves: hidden folders, caches and build output.
fn wanted(p: &str) -> bool {
    !p.split('\\').any(|f| f.starts_with(['.', '$']) || ["appdata", "node_modules", "__pycache__", "target", "obj", "library", "intermediate", "programdata", "windows"].contains(&f.to_lowercase().as_str()))
}
fn object(v: VARIANT) -> Result<IDispatch> { IDispatch::try_from(&v) }
fn call(d: &IDispatch, name: PCWSTR, kind: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
    unsafe {
        let mut id = 0;
        d.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0, &mut id)?;
        let mut args = args.to_vec();
        let p = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
        let mut out = VARIANT::default();
        d.Invoke(id, &GUID::zeroed(), 0, kind, &p, Some(&mut out), None, None)?;
        Ok(out)
    }
}

/// Name, other words people try, and the page in Windows Settings.
pub const SETTINGS: &[(&str, &str, &str)] = &[
    ("Display", "screen resolution brightness scale monitor", "display"), ("Night light", "blue light", "nightlight"), ("Sound", "volume audio speaker microphone", "sound"),
    ("Volume mixer", "app sound", "apps-volume"), ("Notifications", "alerts focus do not disturb", "notifications"), ("Power and battery", "sleep energy", "powersleep"),
    ("Storage", "disk space drive", "storagesense"), ("Multitasking", "snap desktops", "multitasking"), ("Clipboard", "copy history", "clipboard"), ("About this PC", "specs name version", "about"),
    ("Bluetooth and devices", "headphones pair", "bluetooth"), ("Printers and scanners", "print", "printers"), ("Mouse", "pointer cursor", "mousetouchpad"), ("Touchpad", "trackpad gestures", "devices-touchpad"),
    ("Typing", "keyboard autocorrect", "typing"), ("Network and internet", "connection", "network-status"), ("Wi-Fi", "wifi wireless", "network-wifi"), ("Ethernet", "cable lan ip", "network-ethernet"),
    ("VPN", "network", "network-vpn"), ("Mobile hotspot", "share internet", "network-mobilehotspot"), ("Proxy", "network", "network-proxy"), ("Background", "wallpaper picture", "personalization-background"),
    ("Colours", "colors dark mode light accent", "personalization-colors"), ("Themes", "look icons", "themes"), ("Lock screen", "personalise", "lockscreen"), ("Taskbar", "tray", "taskbar"), ("Fonts", "text", "fonts"),
    ("Installed apps", "uninstall remove programs", "appsfeatures"), ("Default apps", "browser open with", "defaultapps"), ("Startup apps", "autostart boot", "startupapps"), ("Your account", "user profile", "yourinfo"),
    ("Sign-in options", "password pin fingerprint face", "signinoptions"), ("Date and time", "clock timezone", "dateandtime"), ("Language and region", "keyboard layout", "regionlanguage"), ("Game Mode", "gaming fps", "gaming-gamemode"),
    ("Accessibility text size", "bigger font", "easeofaccess-display"), ("Magnifier", "zoom", "easeofaccess-magnifier"), ("Narrator", "screen reader", "easeofaccess-narrator"), ("Privacy and security", "permissions", "privacy"),
    ("Camera privacy", "webcam permission", "privacy-webcam"), ("Microphone privacy", "permission", "privacy-microphone"), ("Windows Update", "upgrade patch", "windowsupdate"), ("Recovery", "reset restore", "recovery"),
    ("Troubleshoot", "fix problem", "troubleshoot"), ("For developers", "developer mode", "developers"),
];

#[cfg(test)]
mod tests {
    use super::*;
    /// Only counts, so no names of files are printed. cargo test recent_files -- --ignored --nocapture
    #[test] #[ignore] fn recent_files() { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } let t = std::time::Instant::now(); let v = opened(40); println!("{} files in {} ms", v.len(), t.elapsed().as_millis()); assert!(v.iter().all(|p| std::path::Path::new(p).is_file())); }
    #[test] fn ranking() {
        assert_eq!(rank("Discord", "discord"), Some(0));
        assert_eq!(rank("Discord", "dis"), Some(1));
        assert_eq!(rank("Visual Studio Code", "code"), Some(2));
        assert_eq!(rank("Visual Studio Code", "vis co"), Some(2));
        assert_eq!(rank("Visual Studio Code", "tudio"), Some(3));
        assert_eq!(rank("Discord", "zoom"), None);
        assert_eq!(rank("Discord", "o"), None);
    }
    #[test] fn file_noise() {
        assert!(wanted(r"C:\Users\me\Documents\budget.xlsx"));
        for p in [r"C:\Users\me\AppData\Local\x.txt", r"C:\code\app\target\debug\x.o", r"C:\code\.git\config"] { assert!(!wanted(p), "{p}"); }
    }
    #[test] fn web_addresses() { assert_eq!(web("a&b=\u{E9} c"), "https://www.google.com/search?q=a%26b%3D%C3%A9%20c"); }
    #[test] fn commands() { assert_eq!((after("Todo  buy Milk", "todo"), after("clip", "clip"), after("clipper", "clip"), after("\u{E9}", "clip")), (Some("buy Milk"), Some(""), None, None)); }
    #[test] fn clocks() { assert_eq!((clock(Duration::from_secs(65)), clock(Duration::from_secs(3601))), ("1:05".into(), "1:00:01".into())); }
}
