//! The readings that only the bar itself knows: timers, switches, sound and what you copied. A few are buttons, and do their work with one click.
use super::*;
use board::Brief;
use details::{Act, Details, Row};
use search::Action;
use store::Typed;

/// The minutes of a pomodoro: work, a break, and the longer one after the last of `ROUNDS`.
const WORK: u64 = 25;
const REST: [u64; 2] = [5, 15];
pub const ROUNDS: u32 = 4;
const TIMES: [u64; 5] = [5, 10, 15, 30, 60];
const LIST: usize = 7;
const HABITS: usize = 7;
const GLASSES: u32 = 8;

fn say(text: impl Into<String>, more: impl Into<String>) -> Brief { Brief { text: text.into(), more: more.into(), ..Default::default() } }
fn state(name: &'static str, on: bool) -> String { format!("{}{}", t(name), if on { t(", on") } else { t(", off") }) }
fn minutes(m: u64) -> Duration { Duration::from_secs(m * 60) }
/// What comes after a part of a pomodoro: the round, whether it is a break, and its minutes.
fn after((round, rest): (u32, bool)) -> (u32, bool, u64) { if rest { (round % ROUNDS + 1, false, WORK) } else { (round, true, REST[(round == ROUNDS) as usize]) } }

fn today() -> i64 { calendar::now().div_euclid(calendar::DAY) }
/// The days in a row that still count: a habit that was missed yesterday starts afresh.
fn streak(h: &store::Habit, day: i64) -> u32 { if h.last >= day - 1 { h.run } else { 0 } }
/// Done today, or not after all.
fn tick(h: &mut store::Habit, day: i64) { if h.last == day { h.run = h.run.saturating_sub(1); h.last = if h.run > 0 { day - 1 } else { 0 }; } else { (h.run, h.last) = (streak(h, day) + 1, day); } }

impl App {
    pub fn reading(&self, name: &str) -> Option<Brief> {
        let s = &self.panel.status;
        let quiet = self.settings.has("quiet");
        let running = |ours: bool| self.timer.filter(|_| self.pomodoro.is_some() == ours).map(|e| search::clock(self.left(e)));
        let mut b = match name {
            "timer" => match running(false) { Some(c) => Brief { widest: "59:59", ..say(c, self.counting()) }, None => say("", t("Timer")) },
            "pomodoro" => match running(true) { Some(c) => Brief { widest: "59:59", ..say(c, self.round()) }, None => say("", "Pomodoro") },
            "countdown" => match facts::coming(&self.settings.countdowns, calendar::now()).first() { Some(c) => say(facts::until(c.at.div_euclid(calendar::DAY), calendar::now()), c.title.clone()), None => say("\u{2014}", t("Nothing to count down to yet")) },
            "habits" => { let (all, day) = (&self.settings.habits, today()); if all.is_empty() { say("\u{2014}", t("Type habit and its name in search")) } else { let n = all.iter().filter(|h| h.last == day).count(); Brief { part: Some(n as f32 / all.len() as f32), calm: true, ..say(format!("{n}/{}", all.len()), t("Habits done today")) } } }
            "water" => { let n = self.glasses(); Brief { widest: "10/8", part: Some((n as f32 / GLASSES as f32).min(1.)), calm: true, ..say(format!("{n}/{GLASSES}"), t("Glasses of water today")) } }
            "volume" => match s.volume { Some(v) => Brief { sign: panel::speaker(s), widest: "100%", ..say(if s.muted { t("Muted").into() } else { format!("{:.0}%", v * 100.) }, s.outputs.iter().find(|o| o.on).map_or(String::new(), |o| o.name.clone())) }, None => say("\u{2014}", t("No sound device")) },
            "microphone" => match s.mic { Some(muted) => Brief { sign: if muted { day::MUTED } else { "\u{E720}" }, ..say("", if muted { t("Microphone muted") } else { t("Microphone") }) }, None => say("\u{2014}", t("No microphone")) },
            "brightness" => match self.bars.first().and_then(|b| s.brightness.get(&(b.monitor.0 as isize))) { Some(v) => Brief { widest: "100%", ..say(format!("{:.0}%", v * 100.), t("Screen brightness")) }, None => say("\u{2014}", t("This screen does not let itself be dimmed")) },
            "keep awake" => match self.panel.awake { None => say("", state("Keep awake", false)), Some(None) => say(t("On"), t("The PC stays awake")), Some(Some(at)) => say(board::hour(at), t("The PC stays awake")) },
            "do not disturb" => Brief { sign: if quiet { "\u{E7ED}" } else { "\u{EA8F}" }, ..say("", state("Do not disturb", quiet)) },
            "dark mode" => Brief { sign: if self.panel.dark { "\u{E708}" } else { "\u{E706}" }, ..say("", state("Dark mode", self.panel.dark)) },
            "notifications" => say(self.notes.len().to_string(), if self.notes.is_empty() { t("Nothing new") } else { t("Notifications") }),
            "recycle bin" => say(self.bin.0.to_string(), self.binned()),
            "clipboard" => say(self.history.len().to_string(), t("Copied since the bar started")),
            "workspaces" => say(self.settings.spaces.len().to_string(), t("Workspaces")),
            "wi-fi" | "bluetooth" => { let (n, on) = if name == "wi-fi" { ("Wi-Fi", s.wifi) } else { ("Bluetooth", s.bluetooth) }; match on { Some(on) => say("", state(n, on)), None => say("\u{2014}", t("Not on this PC")) } }
            "record" => match &self.film { Some(_) => Brief { sign: "\u{E71A}", ..say("", t("Stop the recording")) }, None => say("", t("Record the screen")) },
            "screenshot" | "colour picker" | "on-screen keyboard" | "show desktop" | "lock" | "night light" | "task view" | "task manager" | "emoji" | "voice typing" | "second screen" => say("", t(board::label(name))),
            _ => return None,
        };
        if b.sign.is_empty() { b.sign = board::BRIEF.iter().find(|k| k.0 == name).map_or("", |k| k.2); }
        Some(b)
    }
    fn round(&self) -> String { match self.pomodoro { Some((_, true)) => t("Break").into(), Some((n, _)) => f("Focus {} of {}", &[&n, &ROUNDS]), None => String::new() } }

    pub fn card(&self, name: &str, d: Details) -> Details {
        let run = |name: String, on: bool, a: Act| Row { act: Some(a), ..Row::new(name, if on { t("On") } else { "" }) };
        let Some(b) = self.reading(name) else { return d };
        let d = Details { big: b.text.clone(), note: b.more.clone(), ..d };
        let s = &self.panel.status;
        match name {
            "timer" => {
                let mut rows = vec![];
                if self.timer.is_some() && self.pomodoro.is_none() { rows.push(run(t("Stop").into(), false, Act::Run(Action::StopTimer))); }
                else { rows.extend(TIMES.iter().map(|m| run(f("{} min", &[m]), false, Act::Run(Action::Timer(minutes(*m)))))); rows.push(run(t("Stopwatch").into(), false, Act::Run(Action::Watch))); }
                Details { note: if b.text.is_empty() { String::new() } else { b.more }, rows, ..d }
            }
            "pomodoro" => match self.pomodoro {
                None => Details { note: t("25 minutes of focus, then a break of 5").into(), rows: vec![run(t("Start").into(), false, Act::Pomodoro)], ..d },
                Some(_) => Details { part: self.timer.map(|e| 1. - self.left(e).as_secs_f32() / self.timer_length.max(1.)), rows: vec![run(t("On to the next part").into(), false, Act::Pomodoro), run(t("Stop").into(), false, Act::Run(Action::StopTimer))], ..d },
            },
            "countdown" => {
                let (all, now) = (&self.settings.countdowns, calendar::now());
                let rows = facts::coming(all, now).into_iter().take(LIST).map(|c| Row { note: if c.all_day { facts::long_date(c.at.div_euclid(calendar::DAY)) } else { ask::when(c.at, false) }, act: all.iter().position(|o| o == c).map(Act::Countdown), ..Row::new(c.title.clone(), facts::until(c.at.div_euclid(calendar::DAY), now)) });
                Details { big: String::new(), note: String::new(), rows: rows.chain([run(t("Add a day\u{2026}").into(), false, Act::Run(Action::Type("countdown ")))]).collect(), ..d }
            }
            "habits" => {
                let day = today();
                let rows = self.settings.habits.iter().enumerate().take(HABITS).map(|(i, h)| Row { note: f("Days in a row: {}", &[&streak(h, day)]), act: Some(Act::Habit(i)), ..Row::new(h.name.clone(), if h.last == day { "\u{2713}" } else { "" }) });
                Details { big: String::new(), note: if self.settings.habits.is_empty() { String::new() } else { t("A click when it is done").into() }, part: None, rows: rows.chain([run(t("Add a habit\u{2026}").into(), false, Act::Run(Action::Type("habit ")))]).collect(), ..d }
            }
            "water" => Details { part: b.part, rows: std::iter::once(run(t("One more glass").into(), false, Act::Water(1))).chain((self.glasses() > 0).then(|| run(t("One less").into(), false, Act::Water(-1)))).collect(), ..d },
            "volume" => { let Some(v) = s.volume else { return d }; Details { part: Some(if s.muted { 0. } else { v }), rows: std::iter::once(run(if s.muted { t("Unmute") } else { t("Mute") }.into(), false, Act::Mute)).chain(s.outputs.iter().map(|o| run(o.name.clone(), o.on, Act::Output(o.id.clone())))).collect(), ..d } }
            // Of the screen it is on.
            "brightness" => match self.board.open.and_then(|b| self.bars.get(b)).and_then(|b| s.brightness.get(&(b.monitor.0 as isize))) { Some(v) => Details { big: format!("{:.0}%", v * 100.), note: String::new(), part: Some(*v), rows: [1., 0.75, 0.5, 0.25, 0.].iter().map(|k| run(format!("{:.0}%", k * 100.), (v - k).abs() < 0.01, Act::Bright(*k))).collect(), ..d }, None => Details { big: "\u{2014}".into(), note: t("This screen does not let itself be dimmed").into(), ..d } },
            "keep awake" => { let on = self.panel.awake; Details { big: String::new(), note: match on { Some(Some(at)) => f("Until {}", &[&board::hour(at)]), _ => String::new() }, rows: vec![run(t("For an hour").into(), matches!(on, Some(Some(_))), Act::Run(Action::Awake(Some(60)))), run(t("Until I turn it off").into(), on == Some(None), Act::Run(Action::Awake(Some(0)))), run(t("Let the PC sleep again").into(), false, Act::Run(Action::Awake(None)))], ..d } }
            "notifications" => Details { big: String::new(), note: if self.notes.is_empty() { b.more } else { String::new() }, rows: self.notes.iter().take(LIST).map(|n| Row { note: n.body.lines().next().unwrap_or("").into(), ..Row::new(n.title.clone(), "") }).chain([run(t("Open the list of Windows").into(), false, Act::Alerts)]).collect(), ..d },
            "recycle bin" => Details { big: String::new(), rows: std::iter::once(run(t("Open").into(), false, Act::Run(Action::Open("shell:RecycleBinFolder".into())))).chain((self.bin.0 > 0).then(|| run(t("Empty Recycle Bin").into(), false, Act::Empty))).collect(), ..d },
            "clipboard" => {
                let rows: Vec<_> = self.clips().into_iter().take(LIST).map(|c| match c.0 { clip::Copied::Text(x) => run(x.split_whitespace().take(20).collect::<Vec<_>>().join(" "), false, Act::Run(Action::Copy(x))), clip::Copied::Shot(p) => run(f("Picture, {} \u{D7} {}", &[&p.w, &p.h]), false, Act::Run(Action::Shot(p))) }).collect();
                Details { big: String::new(), note: if rows.is_empty() { t("Nothing copied yet") } else { t("A click copies it again") }.into(), rows, ..d }
            }
            "workspaces" => Details { big: String::new(), note: String::new(), rows: self.settings.spaces.iter().take(LIST).map(|s| run(s.name.clone(), false, Act::Run(Action::OpenSpace(s.name.clone())))).chain([run(t("Save the open windows").into(), false, Act::Run(Action::Type("save workspace ")))]).collect(), ..d },
            _ => d,
        }
    }
    /// The ones that are a button. True when this was one.
    pub fn press_reading(&mut self, name: &str) -> bool {
        let a = match name {
            "microphone" if self.panel.status.mic.is_some() => Action::Microphone,
            "do not disturb" => Action::Choose(8),
            "dark mode" => Action::Dark(!self.panel.dark),
            "screenshot" => Action::Open("ms-screenclip:".into()),
            "colour picker" => Action::Colour,
            "on-screen keyboard" => Action::Open("osk.exe".into()),
            "night light" => Action::Open("ms-settings:nightlight".into()), // Windows lets no app switch it
            "lock" => Action::Power(search::Power::Lock),
            "show desktop" => { shell::toggle_desktop(); return true }
            "wi-fi" if self.panel.status.wifi.is_some() => { let _ = self.control_status.send(status::Cmd::Wifi); return true }
            "bluetooth" if self.panel.status.bluetooth.is_some() => { let _ = self.control_status.send(status::Cmd::Bluetooth); return true }
            "record" => if self.film.is_some() { Action::StopFilm } else { Action::Film(false) },
            "task manager" => Action::Open("taskmgr.exe".into()),
            // These are parts of Windows that only their keys open.
            "task view" | "emoji" | "voice typing" | "second screen" => { self.close_board(); press(&[VK_LWIN, match name { "task view" => VK_TAB, "emoji" => VK_OEM_PERIOD, "voice typing" => VK_H, _ => VK_P }]); return true }
            _ => return false,
        };
        self.close_board();
        self.act(&a);
        true
    }
    /// A click on a line of a card. The card stays for a switch, where you may want to see what it did, and closes for everything else.
    pub fn use_act(&mut self, a: Act) {
        let screen = self.board.open.and_then(|b| self.bars.get(b)).map(|b| b.monitor.0 as isize);
        match a {
            Act::Open(l) => { self.close_board(); return search::run(&Action::Open(l)) }
            Act::Breaks(m) => { self.settings.breaks = m; self.saved(); self.read_numbers(); self.draw_all(Kind::Clock); }
            Act::Run(a) => {
                if !matches!(a, Action::Timer(_) | Action::Watch | Action::StopTimer | Action::Awake(_)) { self.close_board(); }
                self.act(&a);
                if matches!(a, Action::Copy(_) | Action::Shot(_)) { self.tell(t("Copied").into()); }
            }
            Act::Plan(p) => { facts::use_plan(p); let _ = self.feed.send(board::Cmd::Again("power plan")); }
            Act::Output(id) => { let _ = self.control_status.send(status::Cmd::Output(id)); }
            Act::Mute => { let _ = self.control_status.send(status::Cmd::Mute); }
            Act::Bright(v) => if let Some(m) = screen { self.panel.status.brightness.insert(m, v); let _ = self.control_status.send(status::Cmd::Brightness(m, v)); },
            Act::Pomodoro => self.next_part(),
            Act::Countdown(_) => {} // only a right click does something
            Act::Habit(i) => { if let Some(h) = self.settings.habits.get_mut(i) { tick(h, today()); } self.saved(); }
            Act::Water(n) => { self.settings.water = (today(), self.glasses().saturating_add_signed(n)); self.saved(); }
            Act::Speed => facts::measure(self.feed.clone()),
            Act::Key(name) => if let Some(k) = clip::paste().filter(|k| accounts::keep(name, k)) { self.history.retain(|h| *h != clip::Copied::Text(k.clone())); let _ = self.feed.send(board::Cmd::Again(name)); } else { self.tell(t("What you copied is not such a key").into()); },
            Act::Forget(name) => { accounts::forget(name); let _ = self.feed.send(board::Cmd::Again(name)); }
            // Windows asks first. On a thread, because a full one takes a while.
            Act::Empty => { self.close_board(); empty_bin(); }
            Act::Alerts => { self.close_board(); return press(&[VK_LWIN, VK_N]) }
        }
        if self.read_numbers() { self.draw_all(Kind::Clock); }
        self.draw_board();
    }
    /// Starts a pomodoro, or goes on to its next part.
    pub fn next_part(&mut self) {
        let (round, rest, m) = self.pomodoro.map_or((1, false, WORK), after);
        if rest { self.start_timer(minutes(m)); } else { self.start_focus(minutes(m)); }
        self.pomodoro = Some((round, rest));
    }
    /// The same day again takes it out.
    pub fn count_down(&mut self, c: Option<Typed>) {
        let all = &mut self.settings.countdowns;
        match c { None => all.clear(), Some(c) => { all.retain(|o| o.at.div_euclid(calendar::DAY) >= calendar::now().div_euclid(calendar::DAY)); if let Some(i) = all.iter().position(|o| *o == c) { all.remove(i); } else { all.push(c); } } }
        self.follow("countdown", self.settings.countdowns.is_empty());
    }
    /// The same name again takes it out.
    pub fn new_habit(&mut self, name: String) {
        let all = &mut self.settings.habits;
        if name.is_empty() { all.clear() } else if let Some(i) = all.iter().position(|h| h.name.to_lowercase() == name.to_lowercase()) { all.remove(i); } else { all.truncate(HABITS - 1); all.push(store::Habit { name, ..Default::default() }); }
        self.follow("habits", self.settings.habits.is_empty());
    }
    fn glasses(&self) -> u32 { if self.settings.water.0 == today() { self.settings.water.1 } else { 0 } }
    /// Adds a website, a share or a channel to its reading, or takes it out when it is there. An empty one takes out all.
    pub fn follow_one(&mut self, name: &str, u: &str) {
        let (all, most) = match name { "websites" => (&mut self.settings.sites, facts::SITES), "stocks" => (&mut self.settings.stocks, accounts::FOLLOWED), "football" => (&mut self.settings.clubs, accounts::FOLLOWED), "gmail" => (&mut self.settings.mail, 1), _ => (&mut self.settings.channels, accounts::FOLLOWED) };
        if u.is_empty() { all.clear() } else if let Some(i) = all.iter().position(|o| o.eq_ignore_ascii_case(u)) { all.remove(i); } else { all.truncate(most - 1); all.insert(0, u.into()); }
        let none = all.is_empty();
        self.follow(name, none);
    }
    /// A list is shown as soon as there is something in it, and gone with the last.
    fn follow(&mut self, name: &str, empty: bool) { if empty == self.settings.bar.iter().any(|b| b == name) { self.toggle_number(name.into()) } else { self.saved() } }
}
pub fn empty_bin() { std::thread::spawn(|| unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = SHEmptyRecycleBinW(None, None, 0); }); }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn days_in_a_row() {
        let mut h = store::Habit::default();
        for d in [100, 101, 102] { tick(&mut h, d); }
        assert_eq!((streak(&h, 102), streak(&h, 103), streak(&h, 104)), (3, 3, 0));
        tick(&mut h, 102); // not after all
        assert_eq!((streak(&h, 102), h.last), (2, 101));
        tick(&mut h, 102);
        assert_eq!(h.run, 3);
        tick(&mut h, 105);
        assert_eq!((h.run, h.last), (1, 105));
    }
    #[test] fn pomodoro() {
        let mut v = vec![(1, false, WORK)];
        for _ in 0..8 { let l = v[v.len() - 1]; v.push(after((l.0, l.1))); }
        assert_eq!(v, [(1, false, 25), (1, true, 5), (2, false, 25), (2, true, 5), (3, false, 25), (3, true, 5), (4, false, 25), (4, true, 15), (1, false, 25)]);
    }
}
