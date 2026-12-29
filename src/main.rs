//! A taskbar made of floating islands: open apps, a pill for what is happening now, and the clock.
//! It sleeps until Windows, a player or the mouse says something changed. Only the bars beside a playing song move by themselves.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod agent;
mod ask;
mod blue;
mod board;
mod calendar;
mod clip;
mod day;
mod draw;
mod accounts;
mod facts;
mod film;
mod frost;
mod image;
mod access;
mod clock;
mod desks;
mod details;
mod jump;
mod keys;
mod lang;
mod listen;
mod look;
mod media;
mod card;
mod model;
mod mixer;
mod moon;
mod github;
mod motion;
mod notes;
mod graphics;
mod mail;
mod limits;
mod pad;
mod panel;
mod peep;
mod places;
mod profiles;
mod usage;
mod phones;
mod search;
mod setup;
mod shade;
mod shell;
mod skin;
mod spaces;
mod startup;
mod airpods;
mod busy;
mod news;
mod picker;
mod stash;
mod status;
mod store;
mod switcher;
mod tray;
mod update;
mod widgets;
mod wifi;
mod words;

use draw::*;
use media::{Cmd, Track};
use day::Row;
use clock::{date, time};
use store::Edge;
use motion::{FOLD, GLIDE, GROW, POP, TOUCH};
use notes::Note;
use words::{f, h, t};
use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::{atomic::Ordering::SeqCst, Arc}, time::{Duration, Instant}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, Media::Audio::{eMultimedia, eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator}, System::Diagnostics::Debug::MessageBeep, System::{Com::*, SystemServices::{MK_CONTROL, MK_SHIFT}, DataExchange::*, Ole::{OleInitialize, RevokeDragDrop}, LibraryLoader::GetModuleHandleW, SystemInformation::GetLocalTime},
    UI::{Controls::WM_MOUSELEAVE, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}}};

/// What a file is chosen for.
#[derive(Clone, PartialEq)]
enum Ask { Picture, Copy, Restore, Icon(String), Share, Look }
const LIP: f32 = GAP; // room for an island's shadow, which also reaches the edge of the screen
const SHADE: f32 = 22.; // and for a window's
const HEIGHT: f32 = 44.; // an island at rest
const SIGNED: f32 = 20.; // each sign at the end of the pill
const GAP: f32 = 6.; // around the islands
const SIZES: [(u32, &str); 4] = [(90, "Small"), (100, "Normal"), (115, "Large"), (130, "Extra large")];
const OPEN: (f32, f32) = (380., 136.); // the pill when it is open
const LEAST: (f32, f32) = (880., 640.); // a bar is made smaller on a screen with fewer units than this, so everything has a place
const MID: f32 = HEIGHT / 2.;
const ICON: f32 = 22.;
const SLOT: f32 = 44.;
const ROW: f32 = 40.; // from one row of apps to the next
const BIGGER: f32 = 0.4; // how much bigger an icon gets under the mouse, when that is on
const NAME: f32 = 104.; // for the words next to an icon. Always the same, so the bar holds still while titles change
const WHITE: [f32; 3] = [1.; 3];
const AMBER: [f32; 3] = [1., 0.62, 0.2]; // wants something from you

const MSG_MEDIA: u32 = WM_APP + 1;
const MSG_APPBAR: u32 = WM_APP + 2;
const MSG_KEY: u32 = WM_APP + 3;
const MSG_FOUND: u32 = WM_APP + 4;
const MSG_ICON: u32 = WM_APP + 5;
const MSG_STATUS: u32 = WM_APP + 6;
const MSG_TRAY: u32 = WM_APP + 7;
const MSG_NOTE: u32 = WM_APP + 8;
const MSG_BOARD: u32 = WM_APP + 9;
const TIMER_CLOCK: usize = 1;
const TIMER_LYRIC: usize = 2;
const TIMER_HOVER: usize = 3;
const TIMER_PROGRESS: usize = 4;
const TIMER_TICK: usize = 5;
const TIMER_NOTE: usize = 6;
const TIMER_PICK: usize = 20; // the search box is gone, so the screens can be read for the colour picker
const TIMER_CARD: usize = 19; // the slow sway of the thing on the card
const TIMER_CLIP: usize = 7;
const TIMER_SOUND: usize = 8;
const TIMER_LANGUAGE: usize = 9;
const TIMER_PEEK: usize = 10;
const TIMER_UNPEEK: usize = 11;
const TIMER_AWAY: usize = 12;
const TIMER_SECOND: usize = 13;
const TIMER_REEL: usize = 14;
const TIMER_FRAME: usize = 15;
const TIMER_UPDATE: usize = 18;
const TIMER_JOIN: usize = 16;
const TIMER_BIN: usize = 17;
const TIMER_AWAKE: usize = 30;
const TIMER_CALLED: usize = 32;
const TIMER_SCREENS: usize = 33; // whether the bars still fit the screens
const TIMER_SHUT: usize = 31; // whether a window that went away was really closed
const BRIEF: Duration = Duration::from_secs(5); // a window that was there for less was not one you worked in
const MSG_SHOT: u32 = WM_APP + 16; // a copied picture is ready
const MSG_USED: u32 = WM_APP + 15; // an app started or stopped using the microphone or the camera
const KEPT: f32 = 26.; // a tray icon that is always in the bar
const MSG_DESKS: u32 = WM_APP + 10;
const MSG_PICTURE: u32 = WM_APP + 11;
const MSG_REEL: u32 = WM_APP + 12;
const MSG_UPDATE: u32 = WM_APP + 13;
const MSG_QUIT: u32 = WM_APP + 14; // from setup, which knows this number
const MSG_FILM: u32 = WM_APP + 19; // a recording is ready
const MSG_BIN: u32 = WM_APP + 17; // something in the Recycle Bin changed
const MSG_BINNED: u32 = WM_APP + 18; // and what is in it now
const FOCUS: u64 = 25 * 60; // seconds
const CODE: f32 = 45.; // seconds a login code stays
const SONG: f32 = day::HEAD - 8.; // how far down the music starts in the open pill
const LOUD: f32 = 26.; // how much taller the song is with the volume of its app
const LINE_AT: (f32, f32) = (138., OPEN.0 - 156.); // where the line of the song starts, and how long it is
const NUMBERS: usize = 12; // readings next to the clock
const LISTED: usize = 100; // where an app's own list starts among the menu's numbers
/// The minutes between two breaks that can be chosen. The third is the usual.
const EVERY: [u32; 4] = [20, 30, 45, 60];
/// The first of the readings in the menu.
const BRIEFS: usize = 1300;
const KEEP: usize = 20; // notes you can scroll back through

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Apps, Pill, Clock }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit { Start, Desks, App(usize), More, Bin, Tray(usize), Language, Status, Clock, Desktop, Previous, Toggle, Next, Shuffle, Repeat, Seek, Loud, Hush, Row(Row), Number(usize), None }
/// One place in the apps island: a pinned app that is not running here, a window, or a folder of pinned apps.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Slot { Pin(usize), Win(usize), Folder(u32) }
/// What the mark under an icon says about its app: not running, a window to look at, or only minimized ones.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mark { Closed, Open, Small }
/// `id` names it for the things that move. `windows` are the ones it stands for on this screen, `name` is what is written next to it. `apps` are the ones in a folder.
#[derive(Clone)]
struct Item { slot: Slot, id: isize, windows: Vec<HWND>, app: String, apps: Vec<String>, pin: Option<usize>, mark: Mark, name: Option<String> }
impl Item { fn wide(&self) -> f32 { if self.name.is_some() { SLOT + NAME } else { SLOT } } }

type Worn = (String, bool, u32); // which file your picture is, whether it is for dark words, and how blurred
type Wound = (Worn, Vec<(image::Image, u32)>); // the frames of a moving picture, and what they were read for
struct Bar { monitor: HMONITOR, area: RECT, scale: f32, palette: image::Palette, wall: image::Palette, islands: [HWND; 3], covered: bool, away: bool, brink: HWND, fit: Fit, long: [f32; 2], name: String, edge: Edge, tall: bool } // `name` is empty for the main screen. `tall` is one with a second row of apps. `wall` are the colours of the wallpaper, before the look changed them, and `brink` lies along the edge and brings a hidden bar back. `long` is how much of the edge the apps and the clock take
/// What there is room for on the right of a screen: how many readings and tray icons, whether the keyboard language, and what is left over.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Fit { numbers: usize, icons: usize, language: bool, spare: f32 }
/// A window on its way in, or the picture of one on its way out.
struct Scene { window: HWND, at: RECT, scale: f32, shot: ID2D1Bitmap, k: f32, seconds: f32, from: (f32, f32), pieces: Vec<Rect>, pal: image::Palette, panes: Vec<frost::Pane> }
/// `rest` is where the mouse last stood still, and `onto` the icon it would share a folder with when it is let go.
struct Drag { island: HWND, id: isize, start: f32, x: f32, moving: bool, rest: f32, onto: Option<(isize, String, bool)> }
/// An island that is held. `start` and `at` are where the mouse was and is along the edge, and `grab` which part of the island it holds: the pill gets shorter when it closes.
struct Slide { island: HWND, start: f32, at: f32, grab: f32, moving: bool }
// Names for the things that move.
const WIDE: u32 = 1; const TALL: u32 = 2; const SAID: u32 = 3; const HOVER: u32 = 4; const ACTIVE: u32 = 5; const SEAT: u32 = 6; const SIZE: u32 = 7; const PRESS: u32 = 8;
const LIFT: u32 = 9; const JUMP: u32 = 10; const DIM: u32 = 11; const BACK: u32 = 20; const ACCENT: u32 = 21; const SHAKE: u32 = 12; const BADGE: u32 = 13; const LINE: u32 = 14; const TITLE: u32 = 15; const ARTIST: u32 = 16; const SIGN: u32 = 17; const OPENED: u32 = 18; const DIGIT: u32 = 19; const CORNER: u32 = 22; const SPREAD: u32 = 23; const MORE: u32 = 24; const METER: u32 = 25; const PAST: u32 = 26; const EDGE: u32 = 27; const MARK: u32 = 28; const DIP: u32 = 29; const STRIP: u32 = 30; const UNREAD: u32 = 31; const WORK: u32 = 32; const DONE: u32 = 33; const MANY: u32 = 34; const JOIN: u32 = 61; const USED: u32 = 62; const CARD: u32 = 65; const AWAY: u32 = 60; const SPOT: u32 = 66; const PUSH: u32 = 67; const LOUDER: u32 = 68; /* day.rs has 30 to 44 in the same window */ const DESK: u32 = 36;

/// What stands in front of the pill's words.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lead { Nothing, Name, Song, Timer, Code, Sign(&'static str) }
struct App {
    control: HWND, canvas: Canvas, bars: Vec<Bar>, edge: Edge, alone: bool, beside: bool, // `alone` when only one of the screens has a bar
    desks: desks::Desks, keyed: Option<(HWND, usize)>, // the part of an island that has the keyboard
    brink: Option<usize>, calm: u32, // the bar whose edge the mouse is at, and for how many ticks nobody needed one
    peek: switcher::Switcher, peeking: Option<(HWND, isize)>, // the previews, and the icon they belong to
    windows: Vec<shell::Window>, active: HWND, recent: Vec<HWND>, flashing: Vec<HWND>, icons: HashMap<String, Option<ID2D1Bitmap>>,
    media: media::Shared, send: std::sync::mpsc::Sender<Cmd>, track: Option<Track>, cover: Option<ID2D1Bitmap>, cover_colours: Option<image::Palette>,
    hover: (HWND, Hit), stale: Vec<isize>, open: Option<HWND>, moving: bool, last_frame: Instant, shell_hook: u32, taskbar_created: u32,
    search: search::Search, searching: Option<usize>, switcher: switcher::Switcher, film: Option<film::Film>, timer: Option<Instant>, timer_length: f32, usage: Option<usage::Usage>, pomodoro: Option<(u32, bool)>, up: bool, // pomodoro: the round, and whether this is the break after it
    rang: bool, small: (i32, i32),
    language: (String, f32), panel: panel::Panel, status: status::Shared, control_status: std::sync::mpsc::Sender<status::Cmd>, tray: tray::Shared, kept: Vec<(tray::Icon, ID2D1Bitmap)>,
    inbox: notes::Inbox, notes: Vec<Note>, note: Option<usize>, told: Option<(String, &'static str)>, reopen: Option<String>, seen: HashMap<isize, Instant>, shut: Vec<(HWND, String)>, called: Option<usize>, /* the closed app that the pill offers, since when each window is there, the ones that just went away, and the bar that the Windows key brought over a fullscreen window */ card: Option<card::Card>, shown_device: usize, heard: Option<(String, i32, bool)>, drop_here: bool, binning: bool, busy: bool, day: day::Day, numbers: Vec<Number>, held: Option<(String, (f32, f32))>,
    setup: setup::Setup, system: look::System, picture: Option<(ID2D1Bitmap, bool)>, worn: Worn, raw: Option<(String, image::Image)>, picked: Arc<std::sync::Mutex<Option<(Ask, std::path::PathBuf, std::io::Result<Option<store::Settings>>)>>>, reel: Vec<(Rc<image::Image>, u32)>, turn: usize, shown: usize, wound: Arc<std::sync::Mutex<Vec<Wound>>>, // your picture in the pill, which file it is and whether for dark words, one that was just chosen, and the frames of a moving one: which comes next, which one shows, and those that were just read
    settings: store::Settings, board: board::Board, feed: std::sync::mpsc::Sender<board::Cmd>, board_data: board::Shared, history: Vec<clip::Copied>,
    pressed: (HWND, Hit), drag: Option<Drag>, slide: Option<Slide>, seek: Option<f32>, turning: bool, player: Option<mixer::Voice>, gone: Vec<(isize, String, HMONITOR)>, names: RefCell<HashMap<String, String>>, signs: HashMap<isize, tray::Sign>, badges: HashMap<isize, ID2D1Bitmap>, arriving: Option<Scene>, leaving: Option<Scene>, ghost: HWND,
    /// While a colour is picked: what the screens showed, the window over them, and the loupe.
    picker: Option<picker::Picker>, glass: HWND, loupe: HWND,
    /// Minutes at the PC since the last break, and when they were counted.
    worked: (u32, Instant),
    focus: bool, held_back: usize, note_until: Option<Instant>, melted: Option<(shade::Cells, shade::Cells)>, drift: f32, phase: f32, beat: f32, signal: Option<[f32; 3]>, meter: Option<IAudioMeterInformation>, sound: [f32; 4], loudest: f32, began: Instant,
    used: Vec<listen::Use>, // the microphone or the camera, and the name of the app
    light: Option<u8>, // how bright the screen of a laptop is
    bin: (i64, i64), // how many things are in the Recycle Bin, and their size
    opening: Vec<(store::Placed, Instant)>, // windows a workspace is still waiting for
}
/// A reading in its own small island: `lead` is the room for its picture, `text` and `more` how wide the words are.
#[derive(PartialEq)]
struct Number { id: isize, show: board::Brief, lead: f32, text: f32, more: f32 }
impl Number {
    fn width(&self) -> f32 { 28. + self.lead + self.text }
}
thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });
/// Windows can call back into us while we are calling it. Those nested messages are skipped.
fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> { APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f)) }

/// Where tray icon `n` starts, after the readings.
fn kept_spot(lead: f32, n: usize) -> f32 { lead + 8. + n as f32 * KEPT }
/// Left edge of icon `n` inside its island. The first one is at `base`.
fn seat(base: f32, items: &[Item], n: usize) -> f32 { base + items.iter().take(n).map(Item::wide).sum::<f32>() }
/// The apps stand in one long line. What is past `turn` is drawn in the second row, which starts at the very end of the island: where that is, and whether it is there.
fn folded(turn: f32, v: f32) -> (f32, bool) { if v + SLOT / 2. >= turn { (v - turn + 4., true) } else { (v, false) } }
/// How many fit in `width`. When some do not, there is room for the count of them too.
fn fits(base: f32, items: &[Item], width: f32) -> usize {
    if seat(base, items, items.len()) + 4. <= width { return items.len() }
    (0..items.len()).rev().find(|n| seat(base, items, *n) + SLOT + 4. <= width).unwrap_or(0)
}
/// The clock and its signs, `fixed`, always stay. Then come the language, the tray icons and the readings, for as long as there is `room`.
fn fit(room: f32, fixed: f32, language: f32, icons: usize, numbers: &[f32]) -> Fit {
    let mut spare = room - fixed;
    let mut take = |w: f32| { let ok = w <= spare; if ok { spare -= w; } ok };
    let language = take(language);
    let icons = (0..icons).take_while(|n| take(KEPT + if *n == 0 { 8. } else { 0. })).count();
    let numbers = numbers.iter().take_while(|w| take(**w + GAP)).count();
    Fit { numbers, icons, language, spare }
}
/// Pixels in a unit, for a screen this big.
fn scale(a: RECT, dpi: u32, size: u32) -> f32 { (dpi as f32 / 96. * size as f32 / 100.).min((a.right - a.left) as f32 / LEAST.0).min((a.bottom - a.top) as f32 / LEAST.1) }
/// Pinned apps in their order, each replaced by its windows on this screen when it has some, then every other window.
fn arrange(pins: &[store::Pin], windows: &[(&str, bool)]) -> Vec<(Slot, Option<usize>)> {
    let (mut v, mut rest): (Vec<_>, Vec<usize>) = (vec![], (0..windows.len()).filter(|w| windows[*w].1).collect());
    for (p, pin) in pins.iter().enumerate() {
        let n = v.len();
        rest.retain(|w| { let mine = spaces::same(&pin.app, windows[*w].0); if mine { v.push((Slot::Win(*w), Some(p))); } !mine });
        if v.len() == n { v.push((Slot::Pin(p), Some(p))); }
    }
    v.extend(rest.into_iter().map(|w| (Slot::Win(w), None)));
    v
}
/// The places of one app become one, where its first window was.
fn grouped(places: Vec<(Slot, Option<usize>)>, windows: &[(&str, bool)]) -> Vec<(Slot, Option<usize>, Vec<usize>)> {
    let mut v: Vec<(Slot, Option<usize>, Vec<usize>)> = vec![];
    for (slot, pin) in places {
        let Slot::Win(w) = slot else { v.push((slot, pin, vec![])); continue };
        match v.iter_mut().find(|o| matches!(o.0, Slot::Win(f) if spaces::same(windows[f].0, windows[w].0))) { Some(o) => o.2.push(w), None => v.push((slot, pin, vec![w])) }
    }
    v
}
/// The folder a pin is in. An app that is alone in one is not in a folder.
fn folder(pins: &[store::Pin], p: usize) -> Option<u32> { let f = pins[p].folder; (f > 0 && pins.iter().filter(|p| p.folder == f).count() > 1).then_some(f) }
/// The places of the apps in a folder become one, where the first of them was.
fn foldered(places: Vec<(Slot, Option<usize>, Vec<usize>)>, pins: &[store::Pin]) -> Vec<(Slot, Option<usize>, Vec<usize>)> {
    let mut v: Vec<(Slot, Option<usize>, Vec<usize>)> = vec![];
    for (slot, pin, all) in places {
        let Some(f) = pin.and_then(|p| folder(pins, p)) else { v.push((slot, pin, all)); continue };
        match v.iter_mut().find(|o| o.0 == Slot::Folder(f)) { Some(o) => o.2.extend(all), None => v.push((Slot::Folder(f), pin, all)) }
    }
    v
}
/// The place whose icon a pinned one has passed, by enough that you can also stop on top of it.
fn passed(seats: &[f32], from: usize, want: f32) -> usize {
    let past = SLOT * 0.15;
    if want > seats[from] { (from + 1..seats.len()).rev().find(|n| want > seats[*n] + past) } else { (0..from).find(|n| want < seats[*n] - past) }.unwrap_or(from)
}
/// Moves a pin to the place of another. A folder moves as a whole, and nothing lands inside one.
fn moved(pins: &[store::Pin], from: usize, to: usize) -> Vec<store::Pin> {
    let mut v: Vec<Vec<usize>> = vec![];
    for p in 0..pins.len() {
        let f = folder(pins, p);
        match v.iter_mut().find(|o| f.is_some() && folder(pins, o[0]) == f) { Some(o) => o.push(p), None => v.push(vec![p]) }
    }
    let at = |p: usize| v.iter().position(|o| o.contains(&p)).unwrap_or(0);
    let (from, to) = (at(from), at(to));
    let one = v.remove(from);
    v.insert(to, one);
    v.concat().into_iter().map(|p| pins[p].clone()).collect()
}
/// `small` says for each window whether it is minimized.
fn mark(small: impl Iterator<Item = bool>) -> Mark { small.fold(Mark::Closed, |m, s| if !s { Mark::Open } else if m == Mark::Closed { Mark::Small } else { m }) }
/// The mark under the icon at `x`, `y`. The app in front has the bright line instead.
fn draw_mark(c: &mut Canvas, id: isize, (x, y): (f32, f32), m: Mark, front: bool, many: bool, colour: [f32; 3]) -> Result<()> {
    let there = c.motion.to(MARK, id, (m != Mark::Closed && !front) as u8 as f32, TOUCH);
    let hollow = c.motion.to(DIM, id, (m == Mark::Small) as u8 as f32, FOLD);
    let apart = c.motion.to(MANY, id, many as u8 as f32, GLIDE) * 3.5; // two for more than one window
    if there > 0.02 { for d in [-apart, apart].into_iter().take(1 + (apart > 0.1) as usize) { c.dot(x + SLOT / 2. + d, y + 36.75, hollow, there, colour, there)?; } }
    Ok(())
}
/// Never the same as a window's, because those are positive.
fn pin_id(app: &str) -> isize { use std::hash::*; let mut h = DefaultHasher::new(); app.hash(&mut h); -((h.finish() >> 2) as isize) - 1 }
/// What Windows calls a screen, and where it is.
fn screen(m: HMONITOR) -> (String, RECT) {
    let mut i = MONITORINFOEXW::default();
    i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    unsafe { let _ = GetMonitorInfoW(m, &mut i as *mut _ as _); }
    (String::from_utf16_lossy(&i.szDevice).trim_end_matches('\0').into(), i.monitorInfo.rcMonitor)
}
fn dpi(m: HMONITOR) -> u32 { let (mut x, mut y) = (96, 96); unsafe { let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); } x }
fn screens() -> Vec<HMONITOR> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { (*(l.0 as *mut Vec<HMONITOR>)).push(m); TRUE }
    let mut v: Vec<HMONITOR> = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as _)); }
    v
}
/// The names of the screens beside the main one, in the order Windows gives them.
fn other_screens() -> Vec<String> { screens().into_iter().map(screen).filter(|s| (s.1.left, s.1.top) != (0, 0)).map(|s| s.0).collect() }
fn covers(w: &RECT, m: &RECT) -> bool { w.left <= m.left && w.top <= m.top && w.right >= m.right && w.bottom >= m.bottom }
/// A maximised window can cover the monitor too, but it has a frame. A browser that was maximised stays so during a fullscreen video, and only takes its frame off.
fn fills(h: HWND, m: &RECT) -> bool { let mut r = RECT::default(); unsafe { GetWindowRect(h, &mut r).is_ok() && covers(&r, m) && !(IsZoomed(h).as_bool() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0) } }
fn on_top(h: HWND) -> bool { unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 } }

impl App {
    /// The buttons in the open pill, relative to its top left: what they look like, what they are called and whether they are on.
    fn buttons(t: &Track) -> Vec<(Rect, Hit, &'static str, &'static str, bool)> {
        let r = |x| rect(x, SONG + 87., 36., 36.);
        let (play, name) = if t.playing { ("\u{E769}", words::t("Pause")) } else { ("\u{E768}", words::t("Play")) };
        let mut v = vec![(r(191.), Hit::Previous, "\u{E892}", words::t("Previous song"), false), (r(233.), Hit::Toggle, play, name, false), (r(275.), Hit::Next, "\u{E893}", words::t("Next song"), false)];
        if let Some(on) = t.shuffle { v.push((r(149.), Hit::Shuffle, "\u{E8B1}", if on { words::t("Shuffle, on") } else { words::t("Shuffle, off") }, on)); }
        if let Some(m) = t.repeat {
            let (glyph, name) = match m { media::Repeat::Track => ("\u{E8ED}", words::t("Repeat, this song")), media::Repeat::List => ("\u{E8EE}", words::t("Repeat, all")), _ => ("\u{E8EE}", words::t("Repeat, off")) };
            v.push((r(317.), Hit::Repeat, glyph, name, m != media::Repeat::None));
        }
        v
    }
    /// The part of the song that is under the mouse, from 0 to 1.
    fn seek_at(&self, h: HWND, l: LPARAM) -> Option<f32> { let x = local(l, self.bars[self.find(h)?.0].scale, LIP).0; Some(((x - LINE_AT.0) / LINE_AT.1).clamp(0., 1.)) }
    /// The song line follows the mouse while it is held.
    fn drag_seek(&mut self, h: HWND, l: LPARAM) { if self.seek.is_some() { self.seek = self.seek_at(h, l); self.draw_all(Kind::Pill); } }
    /// The volume of the app that plays, below its song.
    fn loud_row() -> (Rect, (f32, f32)) { (rect(12., SONG + 125., 30., 30.), (54., OPEN.0 - 62.)) }
    /// How tall the song is in the open pill. Not every player has a volume of its own that can be found.
    fn song_room(&self) -> f32 { if self.track.is_none() { 0. } else { SONG + OPEN.1 + if self.player.is_some() { LOUD } else { 0. } } }
    /// Sets the player as loud as the place on its line that is under the mouse.
    fn turn(&mut self, h: HWND, l: LPARAM) {
        let (Some((b, _)), (_, (from, to))) = (self.find(h), Self::loud_row()) else { return };
        self.set_player(((local(l, self.bars[b].scale, LIP).0 - from) / (to - from)).clamp(0., 1.));
    }
    fn set_player(&mut self, v: f32) {
        let Some(p) = &mut self.player else { return };
        (p.volume, p.muted) = (v, v <= 0.);
        let _ = self.control_status.send(status::Cmd::Level(p.key, v));
        self.draw_all(Kind::Pill);
    }
    /// The apps with sound are only looked for while something shows them.
    fn want_voices(&self) { let _ = self.control_status.send(status::Cmd::Voices(self.open.is_some() && self.track.is_some() || self.panel.open.is_some() && self.panel.page == panel::Page::Outputs)); }
    /// Finds the app that plays among those with sound. While its line is held it stays as it is.
    fn find_player(&mut self) {
        if self.turning { return }
        let new = self.track.as_ref().and_then(|t| mixer::of_player(&self.panel.status.voices, &t.app, &self.windows.iter().map(|w| w.app.as_str()).collect::<Vec<_>>())).cloned();
        if new != self.player { self.player = new; self.draw_all(Kind::Pill); }
    }
    fn playing(&self) -> Option<&Track> { self.track.as_ref().filter(|t| t.playing) }
    fn items(&self, b: usize) -> Vec<Item> {
        let windows: Vec<_> = self.windows.iter().map(|w| (w.app.as_str(), self.settings.everywhere || self.alone || w.monitor == self.bars[b].monitor)).collect();
        let (places, group, names) = (arrange(&self.settings.apps, &windows), self.settings.has("group"), self.settings.has("names") && !self.bars[b].edge.side());
        let places = if group { grouped(places, &windows) } else { places.into_iter().map(|(s, p)| (s, p, if let Slot::Win(w) = s { vec![w] } else { vec![] })).collect() };
        let places = foldered(places, &self.settings.apps);
        let mut v: Vec<Item> = places.into_iter().map(|(slot, pin, all)| match slot {
            Slot::Pin(p) => { let app = &self.settings.apps[p].app; Item { slot, id: pin_id(app), windows: vec![], app: app.clone(), apps: vec![], pin, name: None,
                mark: mark(self.windows.iter().filter(|w| spaces::same(&w.app, app)).map(|w| w.small)) } } // a click goes to its window on the other screen, so the mark tells about that
            Slot::Folder(f) => {
                let apps: Vec<String> = self.settings.apps.iter().filter(|p| p.folder == f).map(|p| p.app.clone()).collect();
                let small = self.windows.iter().filter(|w| apps.iter().any(|a| spaces::same(a, &w.app))).map(|w| w.small);
                Item { slot, id: pin_id(&format!("folder {f}")), windows: all.iter().map(|w| self.windows[*w].hwnd).collect(), app: apps[0].clone(), pin, mark: mark(small), name: names.then(|| self.called(f)), apps }
            }
            Slot::Win(w) => {
                let w = &self.windows[w];
                // A group keeps the name of its pin, so its icon stays the same one when windows come and go.
                let id = if group { pin_id(pin.map_or(&w.app, |p| &self.settings.apps[p].app)) } else { w.hwnd.0 as isize };
                let name = names.then(|| if all.len() > 1 { self.app_name(&w.app) } else { shell::title(w.hwnd) });
                Item { slot, id, app: w.app.clone(), apps: vec![], pin, mark: mark(all.iter().map(|w| self.windows[*w].small)), windows: all.iter().map(|w| self.windows[*w].hwnd).collect(), name }
            }
        }).collect();
        // Names give way before an app has to.
        if names && fits(self.base(), &v, self.apps_room(b) - self.bin_room()) < v.len() { for i in &mut v { i.name = None; } }
        v
    }
    /// How long the edge with the bar is, in units.
    fn full(&self, b: usize) -> f32 { let b = &self.bars[b]; (if b.edge.side() { b.area.bottom - b.area.top } else { b.area.right - b.area.left }) as f32 / b.scale }
    /// The most an island beside the pill can take, so it never reaches the pill when that is open.
    fn room(&self, b: usize) -> f32 { (self.full(b) - self.berth(b)) / 2. - GAP * 2. }
    fn layout(&self, b: usize) -> &places::Layout { self.settings.layout_on(&self.bars[b].name) }
    /// This screen has that island.
    fn has(&self, b: usize, k: Kind) -> bool { !self.layout(b).off[k as usize] }
    /// The part of the edge that is kept free for the pill, so the others hold still when it opens. Without a pill there, the two others share all of it, with one gap less.
    fn berth(&self, b: usize) -> f32 { if !self.has(b, Kind::Pill) { -GAP } else if self.bars[b].edge.side() { HEIGHT } else { OPEN.0 } }
    /// With the pill out of the middle, the apps also take what the clock does not need, not even for a reading that grows under the mouse.
    fn apps_room(&self, b: usize) -> f32 {
        if self.has(b, Kind::Pill) && self.layout(b).places[1] == places::HOME[1] { return self.room(b) }
        if !self.has(b, Kind::Clock) { return self.room(b) * 2. + GAP }
        let fit = self.bars[b].fit;
        let grown = if self.bars[b].edge.side() { 0. } else { self.numbers.iter().take(fit.numbers).filter(|n| self.grows(b, n)).map(|n| n.more + 8.).fold(0., f32::max) };
        self.room(b) + (fit.spare - grown).max(0.)
    }
    /// How long each island is, and where it starts.
    fn long(&self, b: usize) -> [f32; 3] { let l = self.bars[b].long; [l[0], self.berth(b), l[1]] }
    fn begins(&self, b: usize) -> [f32; 3] {
        let (l, full) = (self.layout(b), self.full(b));
        let mut x = places::settle(&l.shown(), self.long(b), full);
        for k in (0..3).filter(|k| l.off[*k]) { x[k] = places::alone(places::of(&l.places, k), 0., full); } // what belongs to it still opens there
        x
    }
    /// Where an island starts in this frame, now that it is `now` long. One that is held follows the mouse.
    fn stand_at(&mut self, b: usize, kind: Kind, now: f32) -> f32 {
        let (k, full, long) = (kind as usize, self.full(b), self.long(b));
        let (at, free) = (places::of(&self.layout(b).places, k), (full - GAP * 2. - now).max(1.));
        let push = self.begins(b)[k] - places::alone(at, long[k], full);
        let held = self.slide.as_ref().filter(|s| s.moving && s.island == self.bars[b].islands[k]).map(|s| (s.at - s.grab * now).clamp(GAP, GAP + free));
        let (m, end) = (&mut self.canvas.motion, places::END as f32);
        if let Some(x) = held { m.set(SPOT, 0, (x - GAP) / free * end); m.set(PUSH, 0, 0.); return x }
        (GAP + m.to(SPOT, 0, at as f32, GLIDE) / end * free + m.to(PUSH, 0, push, GLIDE)).clamp(GAP, GAP + free)
    }
    fn named(&self, f: u32) -> Option<&String> { self.settings.folders.iter().find(|n| n.0 == f).map(|n| &n.1) }
    /// What a folder is called: the name you gave it, or the apps in it.
    fn called(&self, f: u32) -> String { self.named(f).cloned().unwrap_or_else(|| self.inside(&self.settings.apps.iter().filter(|p| p.folder == f).map(|p| p.app.clone()).collect::<Vec<_>>())) }
    fn inside(&self, apps: &[String]) -> String { apps.iter().map(|a| self.app_name(a)).collect::<Vec<_>>().join(", ") }
    /// Badges and progress that apps gave their icons.
    fn read_signs(&mut self) {
        self.signs = tray::signs();
        self.badges = self.signs.iter().filter_map(|(w, s)| Some((*w, self.canvas.bitmap(s.badge.as_ref()?).ok()?))).collect();
        self.draw_all(Kind::Apps);
    }
    fn app_name(&self, app: &str) -> String {
        if let Some(p) = self.settings.apps.iter().find(|p| spaces::same(&p.app, app)) { return p.name.clone() }
        self.names.borrow_mut().entry(app.into()).or_insert_with(|| spaces::name(app)).clone()
    }
    fn base(&self) -> f32 { 4. + SLOT * if self.settings.has("desktops") { 2. } else { 1. } }
    fn bin_room(&self) -> f32 { if self.settings.has("bin") { SLOT } else { 0. } }
    /// What the Recycle Bin holds, in words.
    fn binned(&self) -> String { match self.bin { (0, _) => t("Recycle Bin is empty").into(), (1, size) => f("Recycle Bin  \u{2022}  1 item, {}", &[&shell::bytes(size)]), (n, size) => f("Recycle Bin  \u{2022}  {} items, {}", &[&n, &shell::bytes(size)]) } }
    /// The icons there is room for, and how many more there are.
    fn shown(&self, b: usize) -> (Vec<Item>, usize) {
        let mut v = self.items(b);
        let turn = self.bend(b, &v);
        let n = if turn < f32::MAX { let two = ((turn - self.base()) / SLOT) as usize + self.second(b); if v.len() <= two { v.len() } else { two - 1 } } else { fits(self.base(), &v, self.apps_room(b) - self.bin_room()) };
        let extra = v.len() - n;
        v.truncate(n);
        (v, extra)
    }
    /// How many icons fit in the second row.
    fn second(&self, b: usize) -> usize { ((self.apps_room(b) - 8.) / SLOT).max(0.) as usize }
    /// Where the second row starts in the line of all apps. Only when that is on and one row is not enough. No icon has a name then, so all are as wide.
    fn bend(&self, b: usize, on: &[Item]) -> f32 {
        let (base, room) = (self.base(), self.apps_room(b) - self.bin_room() - 4.);
        if !self.settings.has("rows") || seat(base, on, on.len()) <= room || self.second(b) < 2 { return f32::MAX }
        base + ((room - base) / SLOT).max(0.).floor() * SLOT
    }
    /// Where the mouse is in the line of all apps, and whether it is on the second row.
    fn on_line(&self, l: LPARAM, b: usize) -> (f32, bool) {
        let ((x, y), turn, bar) = (local(l, self.bars[b].scale, LIP), self.bend(b, &self.items(b)), &self.bars[b]);
        let thick = self.canvas.motion.at_in(bar.islands[0].0 as isize, TALL, 0).max(HEIGHT);
        let (v, deep) = match bar.edge { Edge::Bottom => (x, thick - y), Edge::Top => (x, y), Edge::Left => (y, x), Edge::Right => (y, thick - x) };
        if turn < f32::MAX && deep > (HEIGHT + ROW) / 2. { (turn + (v - 4.).max(0.), true) } else { (v, false) }
    }
    fn find(&self, h: HWND) -> Option<(usize, Kind)> {
        self.bars.iter().enumerate().find_map(|(i, b)| Some((i, [Kind::Apps, Kind::Pill, Kind::Clock][b.islands.iter().position(|x| *x == h)?])))
    }
    /// What the pill says at rest, and what stands in front of it.
    fn message(&self, bar: usize) -> (String, Lead) {
        if let Some((d, o)) = self.drag.as_ref().and_then(|d| Some((d, d.onto.as_ref()?))) { if self.find(d.island).is_some_and(|f| f.0 == bar) { return (if o.2 { t("Drop to put it in the folder") } else { t("Drop to make a folder") }.into(), Lead::Sign("\u{E8B7}")) } }
        if let (Some((b, Kind::Apps)), Hit::App(i)) = (self.find(self.hover.0), self.hover.1) {
            if b == bar { if let Some(i) = self.items(b).get(i) { return (match i.slot { Slot::Folder(f) => self.named(f).map_or(String::new(), |n| format!("{n}  \u{2022}  ")) + &self.inside(&i.apps), Slot::Pin(p) => self.settings.apps[p].name.clone(), Slot::Win(_) if i.windows.len() > 1 => f("{}  \u{2022}  {} windows", &[&self.app_name(&i.app), &i.windows.len()]), Slot::Win(_) => shell::title(i.windows[0]) }, Lead::Name) } }
        }
        if self.find(self.hover.0) == Some((bar, Kind::Apps)) && self.hover.1 == Hit::Desks { return (f("{}  \u{2022}  {} of {}", &[&(self.desks.names[self.desks.at]), &(self.desks.at + 1), &self.desks.names.len()]), Lead::Name) }
        if self.binning && self.find(self.hover.0) == Some((bar, Kind::Apps)) { return (t("Drop to delete").into(), Lead::Sign("\u{E74D}")) }
        if self.find(self.hover.0) == Some((bar, Kind::Apps)) && self.hover.1 == Hit::Bin { return (self.binned(), Lead::Name) }
        if let (Some((b, Kind::Clock)), Hit::Tray(i)) = (self.find(self.hover.0), self.hover.1) { if let (true, Some(t)) = (b == bar, self.kept.get(i).and_then(|k| k.0.tip.lines().next()).filter(|t| !t.is_empty())) { return (t.into(), Lead::Name) } }
        // A reading without room to grow says the rest of it here.
        if let (Some((b, Kind::Clock)), Hit::Number(i)) = (self.find(self.hover.0), self.hover.1) { if let (true, Some(n)) = (b == bar, self.numbers.get(i).filter(|n| !self.bars[b].edge.side() && !n.show.more.is_empty() && !self.grows(b, n))) { return (n.show.more.clone(), Lead::Name) } }
        if self.drop_here { return (t("Drop to keep it here").into(), Lead::Sign("\u{E896}")) }
        if let Some((t, sign)) = &self.told { return (t.clone(), Lead::Sign(sign)) }
        if let Some(n) = self.note.and_then(|n| self.notes.get(n)) {
            if let Some(c) = &n.code { return (c.clone(), Lead::Code) }
            return ([&n.title, &n.body].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("  \u{2022}  "), Lead::Sign(if n.sign.is_empty() { "\u{EA8F}" } else { n.sign }))
        }
        if let (Some(f), false) = (&self.film, self.rang) { return (words::f("{}  \u{2022}  Recording, click to stop", &[&search::clock(Duration::from_secs(f.since.elapsed().as_secs()))]), Lead::Sign("\u{E7C8}")) }
        if self.rang {
            if !self.focus { return (t("Time\u{2019}s up").into(), Lead::Sign("\u{E916}")) }
            return (match self.held_back { 0 => t("Focus done").into(), 1 => t("Focus done  \u{2022}  1 message waited").into(), n => f("Focus done  \u{2022}  {} messages waited", &[&n]) }, Lead::Sign("\u{E708}"))
        }
        let left = self.timer.map(|t| format!("{}  \u{2022}  ", search::clock(self.left(t)))).unwrap_or_default();
        if let Some(t) = self.playing() {
            let song = if t.artist.is_empty() { t.title.clone() } else { format!("{}  \u{2022}  {}", t.title, t.artist) };
            return (left + t.line().0.unwrap_or(&song), Lead::Song)
        }
        if self.timer.is_some() { return (format!("{left}{}", self.counting()), Lead::Timer) }
        if !self.settings.stash.is_empty() { return (format!("{}  \u{2022}  {}", date(), day::count(self.settings.stash.len())), Lead::Nothing) }
        (date(), Lead::Nothing)
    }
    /// The rows of the open pill, and how tall it is.
    fn rows(&self, bar: usize) -> (Vec<(Row, Rect)>, f32) {
        let b = &self.bars[bar];
        let room = (b.area.bottom - b.area.top) as f32 / b.scale - GAP * 4.;
        let s = day::Shape { files: self.settings.stash.len(), song: self.song_room(), notes: self.notes.len(), counting: self.timer.is_some(), focus: self.focus, mic: self.microphone(), tight: false };
        let r = self.day.rows(s, OPEN.0);
        if r.1 <= room { r } else { self.day.rows(day::Shape { tight: true, ..s }, OPEN.0) }
    }
    /// The signs for a microphone and a camera that are in use.
    fn listening(&self) -> Vec<&'static str> {
        let s = &self.panel.status;
        [(false, if s.mic == Some(true) { day::MUTED } else { "\u{E720}" }), (true, "\u{E722}")].into_iter().filter(|i| self.used.iter().any(|u| u.0 == i.0) || !i.0 && s.hushed).map(|i| i.1)
            .chain(self.settings.has("quiet").then_some("\u{E7ED}")).chain(self.panel.awake.map(|_| panel::CUP)).collect()
    }
    /// The open pill has a button for the microphone while an app listens, or while the bar keeps it silent.
    fn microphone(&self) -> bool { self.panel.status.mic.is_some() && (self.panel.status.hushed || self.used.iter().any(|u| !u.0)) }
    fn toggle_microphone(&self) { let _ = self.control_status.send(status::Cmd::Microphone(self.panel.status.mic == Some(false))); }
    fn counting(&self) -> &'static str { if self.focus { t("Focus") } else if self.up { t("Stopwatch") } else { t("Timer") } }
    fn read_used(&mut self, first: bool) {
        let new: Vec<_> = listen::now().into_iter().map(|(camera, app)| (camera, self.user(&app))).collect();
        let more: Vec<_> = new.iter().filter(|u| !self.used.contains(u)).cloned().collect();
        self.used = new;
        if !first && !more.is_empty() { self.mention(listen::says(&more), if more[0].0 { "\u{E722}" } else { "\u{E720}" }); } else { self.say(); }
    }
    /// The name of an app that is only known by its program or its package.
    fn user(&self, app: &str) -> String {
        let desktop = app.contains('\\');
        let mine = |w: &str| { let (id, exe) = w.split_once('|').unwrap_or(("", w)); if desktop { exe.eq_ignore_ascii_case(app) } else { id.split('!').next().is_some_and(|f| f.eq_ignore_ascii_case(app)) } };
        if let Some(w) = self.windows.iter().map(|w| &w.app).chain(self.settings.apps.iter().map(|p| &p.app)).find(|w| mine(w)) { return self.app_name(w) }
        if desktop { return self.app_name(&format!("|{app}")) }
        let n = spaces::name(&format!("{app}!App|"));
        if n.is_empty() { app.split('_').next().unwrap_or(app).rsplit('.').next().unwrap_or(app).into() } else { n }
    }
    /// The pill of this bar shows a device. At the side there is only room for its words.
    fn carded(&self, bar: usize) -> bool { self.card.is_some() && (self.told.is_some() || self.note.is_some()) && !self.bars[bar].edge.side() && self.open != Some(self.bars[bar].islands[1]) }
    fn target(&mut self, bar: usize) -> (f32, f32) {
        if self.open == Some(self.bars[bar].islands[1]) { return (OPEN.0, self.rows(bar).1) }
        // A long message ends where the islands beside it start.
        let most = if self.bars[bar].edge.side() { f32::MAX } else {
            let (p, x, long) = (self.layout(bar).shown(), self.begins(bar), self.long(bar));
            let n = p.iter().position(|p| p.0 == 1).unwrap_or(0);
            let left = x[1] - if n == 0 { GAP } else { x[p[n - 1].0] + long[p[n - 1].0] + GAP };
            let right = if n + 1 >= p.len() { self.full(bar) } else { x[p[n + 1].0] } - GAP - x[1] - long[1];
            // It grows to both sides, by how far along the edge it is.
            let k = places::of(&p, 1) as f32 / places::END as f32;
            long[1] + (left.max(0.) / k).min(right.max(0.) / (1. - k))
        };
        if self.carded(bar) { return (card::SIZE.0.min(most), card::SIZE.1) }
        let (s, lead) = self.message(bar);
        // At the side there is no room for words that stay.
        if self.bars[bar].edge.side() && matches!(lead, Lead::Nothing | Lead::Song | Lead::Timer) { return (HEIGHT, HEIGHT) }
        // A song keeps one width, so the pill does not jump with every lyric.
        let room = self.listening().len() as f32 * SIGNED;
        ((room + match lead { Lead::Song => 340., Lead::Code => 230., Lead::Nothing | Lead::Name => (self.canvas.width(&s, TEXT) + 36.).clamp(120., 420.), _ => (self.canvas.width(&s, TEXT) + if matches!(lead, Lead::Sign(_)) && self.playing().is_some() { 82. } else { 58. }).clamp(120., 440.) }).min(most), HEIGHT)
    }

    /// The screens that should have a bar. When the chosen one is not connected, the others have it.
    fn chosen(&self) -> Vec<HMONITOR> {
        let all = screens();
        let one: Vec<_> = all.iter().copied().filter(|m| screen(*m).0 == self.settings.screen).collect();
        if one.is_empty() { all } else { one }
    }
    /// The screens are not where they were when the bars were built.
    fn outdated(&self) -> bool {
        let now = self.chosen();
        now.len() != self.bars.len() || now.iter().any(|m| { let a = screen(*m).1; !self.bars.iter().any(|b| b.monitor == *m && b.area == a && b.scale == scale(a, dpi(*m), self.settings.size())) })
    }
    /// Builds the islands for every monitor. Also used when monitors change.
    fn build(&mut self) -> Result<()> {
        let monitors = self.chosen();
        unsafe {
            for b in self.bars.drain(..) {
                SHAppBarMessage(ABM_REMOVE, &mut appbar(b.islands[0]));
                if !b.brink.is_invalid() { let _ = DestroyWindow(b.brink); }
                for h in b.islands { let _ = RevokeDragDrop(h); self.canvas.motion.forget(h.0 as isize); let _ = DestroyWindow(h); }
            }
            self.canvas.forget();
            let inst = GetModuleHandleW(None)?;
            self.alone = monitors.len() < screens().len();
            let hides = self.hides();
            for m in monitors {
                let (name, area) = screen(m);
                let dpi = dpi(m);
                let island = |title| CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BarIsland"), title, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None);
                let wall = shell::palette(area);
                let name = if (area.left, area.top) == (0, 0) { String::new() } else { name };
                let edge = self.settings.edges.iter().find(|e| e.0 == name).map_or(self.edge, |e| e.1);
                let b = Bar { monitor: m, area, edge, scale: scale(area, dpi, self.settings.size()), palette: self.settings.look.wear(wall, self.system), wall, islands: [island(&h("Apps"))?, island(&h("Now"))?, island(&h("Clock"))?], covered: false, away: false, brink: if hides { self.brink_at(area, dpi as f32 / 96., edge)? } else { HWND::default() }, fit: Fit::default(), long: [0.; 2], name, tall: false };
                stash::accept(b.islands[1]);
                stash::accept_bin(b.islands[0]);
                if self.beside { self.bars.push(b); continue }
                // Reserves the strip, so maximised windows stop at the islands.
                let mut a = appbar(b.islands[0]);
                a.uCallbackMessage = MSG_APPBAR;
                SHAppBarMessage(ABM_NEW, &mut a);
                if !hides { Self::reserve(&b); }
                self.bars.push(b);
            }
        }
        self.refresh();
        for i in 0..self.bars.len() { for k in [Kind::Apps, Kind::Pill, Kind::Clock] { self.draw(i, k); } self.show(i); }
        self.arm_away();
        Ok(())
    }

    fn reserve(b: &Bar) {
        let mut a = appbar(b.islands[0]);
        a.uEdge = [ABE_BOTTOM, ABE_TOP, ABE_LEFT, ABE_RIGHT][b.edge as usize];
        a.rc = b.area;
        let strip = ((HEIGHT + GAP * 2. + if b.tall { ROW } else { 0. }) * b.scale) as i32;
        match b.edge { Edge::Bottom => a.rc.top = a.rc.bottom - strip, Edge::Top => a.rc.bottom = a.rc.top + strip, Edge::Left => a.rc.right = a.rc.left + strip, Edge::Right => a.rc.left = a.rc.right - strip }
        unsafe { SHAppBarMessage(ABM_SETPOS, &mut a); }
    }

    // ---- Stepping aside ----
    /// A line two pixels thick, too faint to see, along the edge of the screen.
    fn brink_at(&self, a: RECT, s: f32, edge: Edge) -> Result<HWND> {
        let (t, w, h) = ((2. * s) as i32, a.right - a.left, a.bottom - a.top);
        let (x, y, w, h) = match edge { Edge::Bottom => (a.left, a.bottom - t, w, t), Edge::Top => (a.left, a.top, w, t), Edge::Left => (a.left, a.top, t, h), Edge::Right => (a.right - t, a.top, t, h) };
        unsafe {
            let b = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BarEdge"), None, WS_POPUP, x, y, w, h, None, None, Some(GetModuleHandleW(None)?.into()), None)?;
            SetLayeredWindowAttributes(b, COLORREF(0), 1, LWA_ALPHA)?;
            let _ = ShowWindow(b, SW_SHOWNA);
            Ok(b)
        }
    }
    fn hides(&self) -> bool { self.settings.has("hide") || self.settings.has("maximised") }
    /// Nothing on this screen asks the bar to go.
    fn clear(&self, b: usize) -> bool { !self.settings.has("hide") && !self.windows.iter().any(|w| w.monitor == self.bars[b].monitor && unsafe { IsZoomed(w.hwnd).as_bool() && !IsIconic(w.hwnd).as_bool() }) }
    /// Looks now and then whether the bar can go. It sleeps while they are all gone, unless a window that is made smaller brings them back: Windows does not tell when that happens.
    fn arm_away(&mut self) {
        self.calm = 0;
        unsafe { if self.settings.has("maximised") || self.settings.has("hide") && self.bars.iter().any(|b| !b.away) { SetTimer(Some(self.control), TIMER_AWAY, 300, None); } else { let _ = KillTimer(Some(self.control), TIMER_AWAY); } }
    }
    /// Someone looks at this bar, points at it, or it has something to say.
    fn needed(&self, b: usize) -> bool {
        // The mouse is on the menu then and not on the bar, and a bar that hides takes its menu along.
        self.in_use(b) || self.brink == Some(b) || self.find(self.hover.0).is_some_and(|f| f.0 == b) || self.has(b, Kind::Pill) && (self.told.is_some() || self.note.is_some() || self.rang)
    }
    /// Something of this bar is open, or has the keyboard.
    fn in_use(&self, b: usize) -> bool {
        self.busy || self.panel.open == Some(b) || self.board.open == Some(b) || self.searching == Some(b) || self.setup.open.is_some() || self.peek.open || self.drag.is_some() || self.slide.is_some() || self.drop_here
            || self.day.typing.is_some() || self.keyed.is_some_and(|k| self.bars[b].islands.contains(&k.0))
    }
    /// The Windows key brings a bar over a fullscreen window too, until nothing of it is in use.
    fn call(&mut self, b: usize) {
        self.come(b);
        if !self.bars[b].covered { return }
        self.called = Some(b);
        self.refresh();
        self.lift(b); // a game can be always on top as well
        unsafe { SetTimer(Some(self.control), TIMER_CALLED, 100, None); }
    }
    fn dismiss(&mut self) {
        if self.called.is_some_and(|b| b < self.bars.len() && self.in_use(b)) { return }
        self.called = None;
        unsafe { let _ = KillTimer(Some(self.control), TIMER_CALLED); }
        self.refresh();
    }
    fn leave_edge(&mut self) {
        let clear: Vec<usize> = (0..self.bars.len()).filter(|b| self.clear(*b)).collect();
        for b in &clear { if self.bars[*b].away { self.come(*b); } }
        let go: Vec<usize> = (0..self.bars.len()).filter(|b| !self.bars[*b].away && !clear.contains(b)).collect();
        if go.is_empty() || go.iter().any(|b| self.needed(*b)) { self.calm = 0; return }
        self.calm += 1;
        if self.calm < 3 { return }
        for b in go { self.step_aside(b, true); }
        self.arm_away();
    }
    /// Brings a bar back to the edge.
    fn come(&mut self, b: usize) { if self.bars.get(b).is_some_and(|b| b.away) { self.step_aside(b, false); } self.arm_away(); }
    fn come_all(&mut self) { for b in 0..self.bars.len() { self.come(b); } }
    fn step_aside(&mut self, b: usize, away: bool) {
        if std::mem::replace(&mut self.bars[b].away, away) == away { return }
        for k in [Kind::Apps, Kind::Pill, Kind::Clock] { self.draw(b, k); }
        if !away { self.show(b); }
        self.animate();
    }
    /// Fully gone, and not only on its way.
    fn gone_aside(&self, b: usize, h: HWND) -> bool { self.bars[b].away && (!self.canvas.motion.on || self.canvas.motion.at_in(h.0 as isize, AWAY, 0) > 0.99) }

    fn show(&self, i: usize) {
        if !self.bars[i].brink.is_invalid() { unsafe { let _ = ShowWindow(self.bars[i].brink, if self.bars[i].covered { SW_HIDE } else { SW_SHOWNA }); } }
        for (k, h) in self.bars[i].islands.into_iter().enumerate() { unsafe { let _ = ShowWindow(h, if self.bars[i].covered || self.layout(i).off[k] || self.gone_aside(i, h) { SW_HIDE } else { SW_SHOWNA }); } }
    }
    /// A window that is always on top lies over the bar once it comes forward, so the bar goes back above it. Not above one that fills the screen, like a screenshot tool.
    fn rise(&self) {
        let front = unsafe { GetForegroundWindow() };
        if !on_top(front) { return }
        for b in (0..self.bars.len()).filter(|b| !fills(front, &self.bars[*b].area)) { self.lift(b); }
    }
    fn lift(&self, b: usize) {
        let b = &self.bars[b];
        for h in [b.brink].into_iter().chain(b.islands).filter(|h| !h.is_invalid()) { unsafe { let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
    }
    /// Gives the time since the last call to the app that was in front, and goes on with the one of `front`.
    fn count_time(&mut self, front: HWND) {
        let playing = self.playing().is_some();
        if let Some(u) = &mut self.usage { let app = shell::windows().into_iter().find(|w| w.hwnd == front).map(|w| w.app); u.count(app.as_deref(), playing); }
    }
    /// Reads the open windows again and redraws what that changes.
    fn refresh(&mut self) {
        tray::stay_first();
        self.arm_language();
        let now = shell::windows();
        let front = unsafe { GetForegroundWindow() };
        if front != self.active { self.count_time(front); }
        if shell::class(front) != "BarIsland" { self.active = front; self.recent.retain(|h| *h != front); self.recent.insert(0, front); }
        for i in 0..self.bars.len() {
            // Game mode: the frontmost window on this monitor fills it completely. Small windows that always stay on top do not count.
            let covered = now.iter().filter(|w| w.monitor == self.bars[i].monitor && unsafe { !IsIconic(w.hwnd).as_bool() })
                .map(|w| (fills(w.hwnd, &self.bars[i].area), on_top(w.hwnd))).find(|(full, top)| *full || !top).is_some_and(|w| w.0) && self.called != Some(i);
            if covered != self.bars[i].covered { self.bars[i].covered = covered; let _ = self.feed.send(board::Cmd::Seen(self.bars.iter().any(|b| !b.covered))); self.arm_tick(); self.arm_sound(); self.show(i); self.draw(i, Kind::Pill); self.draw(i, Kind::Clock); }
        }
        self.take_volume();
        if self.switcher.open && self.switcher.prune(&now) { if self.switcher.shown.is_empty() && self.switcher.query.is_empty() { self.end_switch(false) } else { self.draw_switcher(true) } }
        // Keep the order icons first appeared in, instead of front to back.
        let mut next: Vec<_> = self.windows.iter().filter_map(|w| now.iter().find(|n| n.hwnd == w.hwnd).cloned()).collect();
        next.extend(now.into_iter().rev().filter(|n| !self.windows.iter().any(|w| w.hwnd == n.hwnd)));
        self.settle(&next);
        let before: Vec<Vec<Item>> = (0..self.bars.len()).map(|b| self.items(b)).collect();
        for w in &next { self.seen.entry(w.hwnd.0 as isize).or_insert_with(Instant::now); }
        for w in self.windows.iter().filter(|w| !next.iter().any(|n| n.hwnd == w.hwnd)) {
            if self.seen.remove(&(w.hwnd.0 as isize)).is_some_and(|t| t.elapsed() > BRIEF) { self.shut.push((w.hwnd, w.app.clone())); }
        }
        if !self.shut.is_empty() { unsafe { SetTimer(Some(self.control), TIMER_SHUT, 400, None); } }
        self.windows = next;
        let after: Vec<Vec<Item>> = (0..self.bars.len()).map(|b| self.items(b)).collect();
        for (b, old) in before.iter().enumerate() {
            for o in old.iter().filter(|o| matches!(o.slot, Slot::Win(_)) && !after.iter().flatten().any(|n| n.id == o.id)) {
                // The last window of a pinned app leaves its icon behind.
                if after[b].iter().any(|n| matches!(n.slot, Slot::Pin(_)) && spaces::same(&n.app, &o.app)) { self.canvas.motion.drop_item(o.id); } else if !self.bars[b].covered { self.gone.push((o.id, o.app.clone(), self.bars[b].monitor)); }
            }
        }
        self.gone.retain(|g| !after.iter().flatten().any(|n| n.id == g.0));
        // An icon ducks when its window is minimized, and hops when it comes back.
        for (b, old) in before.iter().enumerate() {
            self.canvas.motion.window = self.bars[b].islands[0].0 as isize;
            for i in self.items(b) {
                match (old.iter().find(|o| o.id == i.id).map(|o| o.mark), i.mark) {
                    (Some(Mark::Open), Mark::Small) => self.canvas.motion.knock(DIP, i.id, 80.),
                    (Some(Mark::Small), Mark::Open) => self.canvas.motion.knock(DIP, i.id, -80.),
                    _ => {}
                }
            }
        }
        self.recent.retain(|h| self.windows.iter().any(|w| w.hwnd == *h));
        self.flashing.retain(|h| *h != front && self.windows.iter().any(|w| w.hwnd == *h));
        // A pin that is out of sight starts at its own place next time, not where it was before.
        let shown: Vec<isize> = (0..self.bars.len()).flat_map(|b| self.items(b)).map(|i| i.id).collect();
        for p in &self.settings.apps { let id = pin_id(&p.app); if !shown.contains(&id) { self.canvas.motion.drop_item(id); } }
        for i in 0..self.bars.len() { self.draw(i, Kind::Apps); }
        self.peek_again();
        if self.panel.page == panel::Page::Apps { self.draw_panel(); if self.panel.more.is_empty() { self.close_panel(); } } // the last one was closed
    }
    fn draw_all(&mut self, k: Kind) { for i in 0..self.bars.len() { self.draw(i, k); } }

    fn draw(&mut self, i: usize, kind: Kind) {
        let (area, s, h, side) = (self.bars[i].area, self.bars[i].scale, self.bars[i].islands[kind as usize], self.bars[i].edge.side());
        if self.bars[i].covered || !self.has(i, kind) { return }
        if self.gone_aside(i, h) { unsafe { let _ = ShowWindow(h, SW_HIDE); } return }
        let (across, down) = ((area.right - area.left) as f32 / s, (area.bottom - area.top) as f32 / s);
        let target = if kind == Kind::Pill { self.target(i) } else { Default::default() };
        // Measured with noughts, so the island holds still while the seconds change.
        let time_width = if side { clock::stack(&time()).len() as f32 * 17. - 12. } else if kind == Kind::Clock { self.canvas.width(&time().chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect::<String>(), Font { bold: true, ..TEXT }) } else { 0. };
        let mut pal = self.bars[i].palette;
        // The pill takes on the colours of the song's cover.
        if let (Kind::Pill, Some(p), true) = (kind, self.cover_colours, self.playing().is_some() || self.open == Some(h)) { pal = self.settings.look.wear(p, self.system); }
        if kind == Kind::Pill { pal = look::dress(pal, &self.settings.skin); }
        let rows = if kind == Kind::Pill { self.rows(i).0 } else { Default::default() };
        self.canvas.motion.window = h.0 as isize;
        let shows = kind == Kind::Pill && self.carded(i);
        let m = &mut self.canvas.motion;
        let pal = image::Palette { back: m.colour(BACK, pal.back), accent: m.colour(ACCENT, pal.accent) };
        let (mut open, mut carded, mut apps, mut extra, mut taken) = (0., 0., vec![], 0, self.bars[i].long);
        let (was, mut turn) = (self.bars[i].fit, f32::MAX);
        let (w, ht) = match kind {
            Kind::Apps => {
                let base = self.base();
                (apps, extra) = self.shown(i);
                let last = seat(base, &apps, apps.len()) + if extra > 0 { SLOT } else { 0. };
                turn = self.bend(i, &self.items(i));
                let two = turn < f32::MAX;
                taken[0] = if two { (turn + self.bin_room() + 4.).max(last - turn + 8.) } else { last + 4. + self.bin_room() };
                if self.bars[i].tall != two { self.bars[i].tall = two; if !self.beside && !self.hides() { Self::reserve(&self.bars[i]); } }
                let (long, thick) = (self.canvas.motion.to(WIDE, 0, taken[0], GLIDE), self.canvas.motion.to(TALL, 0, if two { HEIGHT + ROW } else { HEIGHT }, GLIDE).max(HEIGHT));
                if side { (thick, long) } else { (long, thick) }
            }
            Kind::Pill => {
                let feel = if target.1 > HEIGHT { GROW } else if target.0 < m.at(WIDE, 0) { FOLD } else { GLIDE };
                let (w, ht) = (m.to(WIDE, 0, target.0, feel), m.to(TALL, 0, target.1, feel).max(HEIGHT));
                open = m.to(OPENED, 0, (target.1 > HEIGHT && !shows) as u8 as f32, feel).clamp(0., 1.);
                carded = m.to(CARD, 0, shows as u8 as f32, feel).clamp(0., 1.);
                (w, ht)
            }
            Kind::Clock => { 
                let over = if let (true, Hit::Number(n)) = (self.hover.0 == h, self.hover.1) { Some(n) } else { None };
                let fixed = self.status_width() + time_width + 28.;
                let wide: Vec<f32> = self.numbers.iter().map(|n| if side { HEIGHT } else { n.width() }).collect();
                let fit = fit(self.room(i), fixed, self.language_wide(i), self.kept.len(), &wide);
                self.bars[i].fit = fit;
                let rest = self.tray_room(i) + self.language_room(i) + fixed;
                taken[1] = rest;
                for (j, n) in self.numbers.iter().enumerate() { let more = if !side && over == Some(j) && self.grows(i, n) { n.more + 8. } else { 0. }; if j < fit.numbers { taken[1] += wide[j] + more + GAP; } self.canvas.motion.from(SPREAD, n.id, 0., if j < fit.numbers { wide[j] + more } else { 0. }, GLIDE); }
                let long = self.lead(h) + self.canvas.motion.to(WIDE, 0, rest, GLIDE);
                if side { (HEIGHT, long) } else { (long, HEIGHT) }
            }
        };
        let changed = std::mem::replace(&mut self.bars[i].long, taken) != taken || self.bars[i].fit != was;
        // How far along the edge it starts.
        let at = self.stand_at(i, kind, if side { ht } else { w }) + if kind == Kind::Pill { self.canvas.motion.at(SHAKE, 0) } else { 0. };
        let away = self.canvas.motion.to(AWAY, 0, self.bars[i].away as u8 as f32, if self.bars[i].away { FOLD } else { GLIDE }).clamp(0., 1.);
        let (x, y) = match self.bars[i].edge { Edge::Bottom => (at, down - GAP - ht), Edge::Top => (at, GAP), Edge::Left => (GAP, at), Edge::Right => (across - GAP - w, at) };
        let out = self.bars[i].edge.out();
        let at = pixels(area, s, rect(x + out.0 * 26. * away, y + out.1 * 26. * away, w, ht));
        let hit = if self.hover.0 == h { self.hover.1 } else { Hit::None };
        let pressed = if self.pressed.0 == h { self.pressed.1 } else { Hit::None };
        let (message, lead) = if kind == Kind::Pill { self.message(i) } else { (String::new(), Lead::Nothing) };
        for a in &apps { for app in std::iter::once(&a.app).chain(&a.apps) { self.load_icon(app.clone(), s); } }
        let code_left = self.note_until.map_or(0., |t| t.saturating_duration_since(Instant::now()).as_secs_f32() / CODE);
        let ring = self.timer.map(|t| self.left(t).as_secs_f32() / self.timer_length.max(1.) % 1.0001);
        let (lead_width, glyphs) = (self.lead(h), self.glyphs());
        let (fit, kept_end) = (self.bars[i].fit, lead_width + self.tray_room(i));
        let (quick, language, kept) = (kept_end + self.language_room(i), if fit.language { self.language.0.as_str() } else { "" }, &self.kept[..self.icons_in(i)]);
        let split = quick + self.status_width();
        let (day, set, numbers) = (&self.day, &self.settings, &self.numbers);
        let (seek, player, turning) = (self.seek, self.player.clone(), self.turning);
        let (used, using) = (self.listening(), listen::says(&self.used));
        let room = if kind == Kind::Pill { self.canvas.motion.to(USED, 0, used.len() as f32 * SIGNED, GLIDE) } else { 0. };
        let motif = self.settings.skin.motif([1.; 3], self.phase, if self.playing().is_some() { self.beat } else { 0. });
        let frame = self.reel.get(self.shown).filter(|_| kind == Kind::Pill).map(|f| f.0.clone());
        let picture = &self.picture;
        let (melted, drift, glow, signal, sound, singing, over) = (self.melted, self.drift, self.glow(), self.signal, self.sound, self.playing().is_some(), self.hover.0 == h);
        let view = day::View { set, pal, icons: &self.icons, notes: &self.notes, open, hover: if let Hit::Row(r) = hit { Some(r) } else { None }, now: calendar::now(), left: self.timer.zip(ring).map(|(t, k)| (search::clock(self.left(t)), k)), focus: self.focus, counting: self.counting(), used: &using, muted: self.panel.status.mic == Some(true) };
        let (signs, badges) = (&self.signs, &self.badges);
        let (icons, cover, track, active, flashing, gone, drag, on_top) = (&self.icons, &self.cover, &self.track, self.active, &self.flashing, &self.gone, self.drag.as_ref().filter(|d| d.moving), self.bars[i].edge == Edge::Top);
        let edge = self.bars[i].edge;
        let monitor = self.bars[i].monitor;
        let mut card = if kind == Kind::Pill { self.card.take() } else { None };
        (self.canvas.fade, self.canvas.open) = (1. - away, open.max(carded));
        let bin = self.settings.has("bin").then_some(self.bin.0 > 0);
        let (base, desks) = (self.base(), self.settings.has("desktops").then_some(&self.desks));
        let r = self.canvas.paint(h, at, LIP, s, |c| {
            // Too faint to see, but it makes the edge of the screen part of the island, so a click there still lands.
            c.fill(rect(-LIP, -LIP, w + LIP * 2., ht + LIP * 2.), 0., [0.; 3], 0.006)?;
            let lead_room = if kind == Kind::Clock { lead_width } else { 0. };
            let (plate, round) = (if side { rect(0., lead_room, w, ht - lead_room) } else { rect(lead_room, 0., w - lead_room, ht) }, HEIGHT / 2. + 6. * open.max(carded));
            if kind == Kind::Pill { c.ground(plate, round, LIP, pal, picture.as_ref(), frame.clone(), &set.skin)?; } else { c.plate(plate, round, LIP, pal)?; }
            // The tray icons that stay in the bar.
            let keep = |c: &mut Canvas| -> Result<()> {
                for (n, (_, b)) in kept.iter().enumerate() {
                    let (v, on) = (kept_spot(lead_width, n), pressed == Hit::Tray(n));
                    let (x, y) = if side { (9., v) } else { (v, 9.) };
                    let k = c.motion.to(PRESS, 20 + n as isize, if on { 0.86 } else { 1. }, if on { TOUCH } else { POP });
                    c.moved(k, (x + KEPT / 2., y + KEPT / 2.), (0., 0.), 1., |c| c.picture(b, rect(x + 5., y + 5., 16., 16.), 0., 1.))?;
                }
                Ok(())
            };
            let press = |c: &mut Canvas, n: isize, on: bool| c.motion.to(PRESS, n, if on { 0.86 } else { 1. }, if on { TOUCH } else { POP });
            match kind {
                Kind::Apps => {
                    // Where something `v` along the island is, and the plate behind it.
                    let place = |(v, up): (f32, bool)| { let deep = if up { ROW } else { 0. }; match edge { Edge::Bottom => (v, ht - HEIGHT - deep), Edge::Top => (v, deep), Edge::Left => (deep, v), Edge::Right => (w - HEIGHT - deep, v) } };
                    let spot = |v: f32| place(folded(turn, v));
                    let below = |(x, y): (f32, f32), long: f32| if side { rect(x + 4., y + 2., HEIGHT - 8., long - 4.) } else { rect(x + 2., y + 4., long - 4., HEIGHT - 8.) };
                    let under = |v: f32, long: f32| below(spot(v), long);
                    // The second row comes and goes with the room for it.
                    let there = ((if side { w } else { ht } - HEIGHT) / ROW).clamp(0., 1.);
                    let row = |v: f32| if folded(turn, v).1 { there } else { 1. };
                    let plate = |n: usize| under(seat(base, &apps, n), apps[n].wide());
                    let front = apps.iter().position(|a| a.windows.contains(&active));
                    c.glow(ACTIVE, front.map(plate), 12., pal.accent, 0.16)?;
                    let last = seat(base, &apps, apps.len());
                    let end = if turn < f32::MAX { turn } else { last + if extra > 0 { SLOT } else { 0. } };
                    c.glow(HOVER, match hit { Hit::Start => Some(under(4., SLOT)), Hit::Desks => Some(under(4. + SLOT, SLOT)), Hit::More => Some(under(last, SLOT)), Hit::Bin => Some(below(place((end, false)), SLOT)), Hit::App(n) if n < apps.len() && drag.is_none() => Some(plate(n)), _ => None }, 12., WHITE, 0.10)?;
                    let busy = |a: &Item| a.windows.iter().find_map(|w| signs.get(&(w.0 as isize)).filter(|s| s.state != tray::STILL));
                    c.glow(LINE, front.filter(|n| busy(&apps[*n]).is_none()).map(|n| { let (x, y) = spot(seat(base, &apps, n)); rect(x + 15., y + 35.5, 14., 2.5) }), 1.25, pal.accent, 1.)?;
                    let k = press(c, 0, pressed == Hit::Start);
                    // The four squares draw apart under the mouse.
                    let far = c.motion.to(LIFT, 0, (hit == Hit::Start) as u8 as f32, GLIDE);
                    let (x, y) = spot(4.);
                    c.moved(k, (x + SLOT / 2., y + MID), (0., 0.), 1., |c| { for (dx, dy) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { let d = 4. + far; c.fill(rect(x + SLOT / 2. + dx * d - 3.5, y + MID + dy * d - 3.5, 7., 7.), 1.5 + far * 1.5, pal.accent, 1.)?; } Ok::<(), Error>(()) })?;
                    if let Some(d) = desks {
                        let ((x, y), k) = (spot(4. + SLOT), press(c, 2, pressed == Hit::Desks));
                        c.moved(k, (x + SLOT / 2., y + MID), (0., 0.), 1., |c| c.text("\u{E7C4}", rect(x, y + 4., SLOT, 30.), Font { size: 15., icons: true, centre: true, bold: false }, WHITE, 0.92))?;
                        // A dot for each. The one you are on is longer.
                        let n = d.names.len().min(6);
                        let mut at = x + SLOT / 2. - (n as f32 * 5. + 3.) / 2.;
                        for i in 0..n { let on = c.motion.to(DESK, i as isize, (i == d.at.min(5)) as u8 as f32, GLIDE); c.fill(rect(at, y + 35., 3. + 5. * on, 3.), 1.5, if on > 0.5 { pal.accent } else { WHITE }, 0.45 + 0.55 * on)?; at += 5. + 5. * on; }
                    }
                    let one = |c: &mut Canvas, id: isize, app: &str, inside: &[String], v: f32, size: f32, a: f32, calls: bool, badge: Option<&ID2D1Bitmap>| -> Result<()> {
                        let (x, y) = spot(v);
                        // Up to four of the apps in a folder, small, on a plate of their own.
                        if !inside.is_empty() {
                            c.moved(size, (x + SLOT / 2., y + MID), (0., 0.), a, |c| {
                                c.fill(rect(x + 9., y + 8., 26., 26.), 8., WHITE, 0.14)?;
                                for (n, app) in inside.iter().take(4).enumerate() {
                                    let r = rect(x + 11.5 + (n % 2) as f32 * 11., y + 10.5 + (n / 2) as f32 * 11., 10., 10.);
                                    if let Some(Some(b)) = icons.get(app) { c.picture(b, r, 0., 1.)? } else { c.fill(r, 3., WHITE, 0.4)? }
                                }
                                Ok::<(), Error>(())
                            })
                        } else { match icons.get(app) {
                            Some(Some(b)) => c.moved(size, (x + SLOT / 2., y + MID), (0., 0.), a, |c| c.picture(b, rect(x + (SLOT - ICON) / 2., y + 10., ICON, ICON), 0., 1.)),
                            _ => c.moved(size, (x + SLOT / 2., y + MID), (0., 0.), a, |c| c.text("\u{E737}", rect(x + 2., y + 3., SLOT - 4., HEIGHT - 8.), Font { size: 16., icons: true, centre: true, bold: false }, WHITE, 0.9)),
                        } }?;
                        let mark = c.motion.from(BADGE, id, 0., calls as u8 as f32, POP);
                        if mark > 0.02 { let d = 4. * mark; c.fill(rect(x + 34. - d, y + 10. - d, d * 2., d * 2.), d, AMBER, 1.)?; }
                        // What the app itself hangs on its icon, such as how many messages wait.
                        let there = c.motion.from(UNREAD, id, 0., badge.is_some() as u8 as f32, POP);
                        if let (Some(b), true) = (badge, there > 0.02) { c.moved(there, (x + 32., y + 28.), (0., 0.), a, |c| c.picture(b, rect(x + 24., y + 20., 16., 16.), 0., 1.))?; }
                        Ok(())
                    };
                    for (id, app, _) in gone.iter().filter(|g| g.2 == monitor) {
                        let k = c.motion.to(SIZE, *id, 0., TOUCH);
                        if k > 0.02 { let x = c.motion.at(SEAT, *id); one(c, *id, app, &[], x, k, k, false, None)?; }
                    }
                    let (held, onto) = (drag.map(|d| d.id), drag.and_then(|d| Some(d.onto.as_ref()?.0)));
                    let badge = |a: &Item| a.windows.iter().find_map(|w| badges.get(&(w.0 as isize)));
                    let (grow, lift) = if set.has("grow") { (BIGGER, 3.) } else { (0.07, 1.5) };
                    for (n, a) in apps.iter().enumerate() {
                        let (id, pin) = (a.id, !matches!(a.slot, Slot::Win(_)));
                        if held == Some(id) { continue }
                        let v = c.motion.to(SEAT, id, seat(base, &apps, n), GLIDE);
                        let ((x, y), row) = (spot(v), row(v));
                        // The start of a folder, while an icon is held over this one.
                        let join = c.motion.to(JOIN, id, (onto == Some(id)) as u8 as f32, GLIDE);
                        if join > 0.02 { c.moved(0.8 + 0.2 * join, (x + SLOT / 2., y + MID), (0., 0.), 1., |c| c.fill(rect(x + 3., y + 3., 38., 38.), 12., pal.accent, 0.4 * join))?; }
                        let k = c.motion.from(SIZE, id, if pin { 1. } else if a.pin.is_some() { 0.8 } else { 0. }, 1., POP) * press(c, id, pressed == Hit::App(n)) * row;
                        let up = c.motion.to(LIFT, id, match hit { Hit::App(h) if drag.is_none() => match h.abs_diff(n) { 0 => 1., 1 if set.has("grow") => 0.4, _ => 0. }, _ => 0. }, GLIDE);
                        let work = busy(a);
                        draw_mark(c, id, (x, y), a.mark, front == Some(n) || work.is_some(), a.windows.len() > 1, pal.accent)?;
                        let seen = c.motion.from(WORK, id, 0., work.is_some() as u8 as f32, TOUCH);
                        if let (Some(w), true) = (work, seen > 0.02) {
                            // How far a download is. One that cannot tell fills the whole line, faintly.
                            let (colour, solid) = match w.state { tray::FAILED => ([0.95, 0.35, 0.35], 1.), tray::PAUSED => (AMBER, 1.), tray::UNKNOWN => (pal.accent, 0.5), _ => (pal.accent, 1.) };
                            let part = c.motion.from(DONE, id, 0., if w.state == tray::UNKNOWN { 1. } else { w.part }, GLIDE).clamp(0., 1.);
                            c.fill(rect(x + 10., y + 35.5, 24., 3.), 1.5, WHITE, 0.18 * seen)?;
                            c.fill(rect(x + 10., y + 35.5, (24. * part).max(3.), 3.), 1.5, colour, solid * seen)?;
                        }
                        let hop = c.motion.at(DIP, id) - c.motion.at(JUMP, id).abs();
                        c.moved(1., (0., 0.), (0., hop - up * lift), 1., |c| one(c, id, &a.app, &a.apps, v, k * (1. + up * grow), 1., a.windows.iter().any(|w| flashing.contains(w)), badge(a)))?;
                        if let Some(t) = &a.name { c.text(t, rect(x + 40., y, a.wide() - 50., HEIGHT), Font { size: 12., ..TEXT }, WHITE, if front == Some(n) { 1. } else { 0.8 } * k.min(1.))?; }
                    }
                    if let (Some(d), Some(a)) = (drag, apps.iter().find(|a| Some(a.id) == held)) { let k = c.motion.to(JOIN, -1, onto.is_some() as u8 as f32, GLIDE); one(c, a.id, &a.app, &a.apps, d.x, 1.15 - 0.45 * k, 1., false, badge(a))?; }
                    if extra > 0 { let k = press(c, 1, pressed == Hit::More); let (x, y) = spot(last); c.moved(k * row(last), (x + SLOT / 2., y + MID), (0., 0.), 1., |c| c.text(&format!("+{extra}"), rect(x, y, SLOT, HEIGHT), Font { centre: true, ..TEXT }, WHITE, 0.8))?; }
                    if let Some(full) = bin {
                        let (k, (x, y)) = (press(c, 3, pressed == Hit::Bin), place((c.motion.to(SEAT, 3, end, GLIDE), false)));
                        let up = c.motion.to(LIFT, 3, (hit == Hit::Bin) as u8 as f32, GLIDE);
                        c.moved(k * (1. + up * grow), (x + SLOT / 2., y + MID), (0., -up * lift), 1., |c| c.text("\u{E74D}", rect(x, y + 5., SLOT, 32.), Font { size: 17., icons: true, centre: true, bold: false }, WHITE, 0.92))?;
                        let there = c.motion.to(MARK, 3, full as u8 as f32, TOUCH);
                        if there > 0.02 { c.dot(x + SLOT / 2., y + 36.75, 0., there, pal.accent, there)?; }
                    }
                }
                // The same things under each other.
                Kind::Clock if side => {
                    keep(c)?;
                    let part = |a: f32, b: f32| rect(4., a + 3., HEIGHT - 8., b - a - 6.);
                    c.glow(HOVER, match hit { Hit::Language => Some(part(kept_end, quick)), Hit::Tray(n) => Some(rect(9., kept_spot(lead_width, n), KEPT, KEPT)), Hit::Status => Some(part(quick, split)), Hit::Clock => Some(part(split, ht)), _ => None }, 14., WHITE, 0.10)?;
                    let far = c.motion.to(STRIP, 0, (hit == Hit::Desktop) as u8 as f32, GLIDE);
                    if far > 0.02 { let k = press(c, 4, pressed == Hit::Desktop); c.fill(rect(MID - 9. * far * k, ht - 6.5, 18. * far * k, 2.5), 1.25, pal.accent, far)?; }
                    let small = Font { size: 10., centre: true, ..TEXT };
                    let mut y = 0.;
                    for (i, n) in numbers.iter().enumerate() {
                        let (long, b) = (c.motion.at(SPREAD, n.id).max(0.), &n.show);
                        let (there, over) = ((long / HEIGHT).min(1.), c.motion.to(MORE, n.id, (hit == Hit::Number(i)) as u8 as f32, TOUCH));
                        let (k, top) = (press(c, n.id, pressed == Hit::Number(i)), y);
                        let tint = if !b.calm && b.part.or(b.past.last().copied()).is_some_and(|p| p > 0.9) { AMBER } else { pal.accent };
                        c.moved(1., (0., 0.), (0., 0.), there, |c| c.plate(rect(0., top, HEIGHT, long), (HEIGHT / 2.).min(long / 2.), LIP, pal))?;
                        c.moved(k * there, (MID, top + long / 2.), (0., 0.), there * there, |c| {
                            c.fill(rect(4., top + 4., HEIGHT - 8., HEIGHT - 8.), HEIGHT / 2. - 4., WHITE, 0.08 * over)?;
                            if let Some(p) = b.part { c.ring(MID, top + 15., 6., p, tint)?; }
                            else if !b.past.is_empty() {
                                let most = b.past.iter().fold(0.25, |a: f32, v| a.max(*v));
                                for (j, v) in b.past.iter().enumerate() { let v = (v / most).clamp(0., 1.) * 11. + 2.; c.fill(rect(MID - b.past.len() as f32 * 1.75 + j as f32 * 3.5, top + 21. - v, 2.5, v), 1.25, tint, 0.35 + 0.6 * j as f32 / board::PAST as f32)?; }
                            }
                            else if !b.sign.is_empty() { c.text(b.sign, rect(0., top + if b.text.is_empty() { 13. } else { 6. }, HEIGHT, 18.), Font { size: 13., icons: true, centre: true, bold: false }, tint, 0.95)?; }
                            c.text(&b.text, rect(3., top + 22., HEIGHT - 6., 15.), small, WHITE, 0.92)
                        })?;
                        y += long + GAP * there;
                    }
                    let k = press(c, 3, pressed == Hit::Language);
                    c.moved(k, (MID, (kept_end + quick) / 2.), (0., 0.), 1., |c| c.text(language, rect(2., kept_end + 4., HEIGHT - 4., (quick - kept_end - 4.).max(0.)), Font { size: 11., ..small }, WHITE, 0.92))?;
                    let k = press(c, 1, pressed == Hit::Status);
                    c.moved(k, (MID, (quick + split) / 2.), (0., 0.), 1., |c| { for (i, g) in glyphs.iter().enumerate() { let (old, k) = c.motion.swap(SAID, i as isize, g); icon(c, &old, k, g, rect(0., quick + 7. + i as f32 * 24., HEIGHT, 24.), 15., WHITE, 0.92)?; } Ok::<(), Error>(()) })?;
                    let k = press(c, 2, pressed == Hit::Clock);
                    let rows = (ht - split - 16.) / 17.;
                    c.moved(k, (MID, (split + ht) / 2.), (0., 0.), 1., |c| { for (i, t) in clock::stack(&time()).into_iter().enumerate().take(rows.round() as usize) { let f = Font { bold: i == 0, centre: true, ..TEXT }; let r = rect(0., split + 6. + i as f32 * 17., HEIGHT, 18.); if i < 2 { c.roll(SAID + 100 + i as u32, t, r, f, WHITE, 0.95)? } else { c.text(t, r, f, WHITE, 0.7)? } } Ok::<(), Error>(()) })?
                }
                Kind::Clock => {
                    keep(c)?;
                    c.glow(HOVER, match hit { Hit::Language => Some(rect(kept_end + 4., 4., quick - kept_end - 4., HEIGHT - 8.)), Hit::Tray(n) => Some(rect(kept_spot(lead_width, n), 9., KEPT, KEPT)), Hit::Status => Some(rect(quick + 4., 4., split - quick - 4., HEIGHT - 8.)), Hit::Clock => Some(rect(split, 4., w - split - 4., HEIGHT - 8.)), _ => None }, 16., WHITE, 0.10)?;
                    let far = c.motion.to(STRIP, 0, (hit == Hit::Desktop) as u8 as f32, GLIDE);
                    if far > 0.02 { let k = press(c, 4, pressed == Hit::Desktop); c.fill(rect(w - 6.5, MID - 9. * far * k, 2.5, 18. * far * k), 1.25, pal.accent, far)?; }
                    let mut x = 0.;
                    for (i, n) in numbers.iter().enumerate() {
                        let (wide, b) = (c.motion.at(SPREAD, n.id).max(0.), &n.show);
                        if wide < 0.5 { continue } // no room for it
                        let (there, over) = ((wide / n.width()).min(1.), c.motion.to(MORE, n.id, (hit == Hit::Number(i)) as u8 as f32, TOUCH));
                        let k = press(c, n.id, pressed == Hit::Number(i));
                        let left = x;
                        c.moved(1., (0., 0.), (0., 0.), there, |c| c.plate(rect(left, 0., wide, HEIGHT), HEIGHT / 2., LIP, pal))?;
                        c.moved(k, (left + wide / 2., MID), (0., 0.), there * there, |c| c.clip(rect(left + 2., 0., (wide - 4.).max(0.), HEIGHT), |c| {
                            c.fill(rect(left + 4., 4., wide - 8., HEIGHT - 8.), HEIGHT / 2. - 4., WHITE, 0.08 * over)?;
                            let full = !b.calm && b.part.or(b.past.last().copied()).is_some_and(|p| p > 0.9);
                            let tint = if full { AMBER } else { pal.accent };
                            let at = left + 14.;
                            // They grow with the island. Later changes are one frame, because a glide every few seconds would cost more than everything else.
                            let calm = wide >= n.width() - 0.5;
                            let grow = |c: &mut Canvas, id: u32, j: isize, v: f32| { if calm { c.motion.set(id, j, v); } c.motion.from(id, j, 0., v, GLIDE) };
                            if let Some(p) = b.part { let p = grow(c, METER, n.id, p); c.ring(at + 8., MID, 7., p, tint)?; }
                            else if !b.past.is_empty() {
                                // A calm processor would be a flat line, so the bars are measured against the highest of them.
                                let top = b.past.iter().fold(0.25, |a: f32, v| a.max(*v));
                                for (j, v) in b.past.iter().enumerate() { let v = grow(c, PAST, n.id.wrapping_add(j as isize), *v / top).clamp(0., 1.) * 16. + 2.; c.fill(rect(at + j as f32 * 3.5, MID + 9. - v, 2.5, v), 1.25, tint, 0.35 + 0.6 * j as f32 / board::PAST as f32)?; } }
                            else if !b.sign.is_empty() { c.text(b.sign, rect(at, 0., 16., HEIGHT), Font { size: 13., icons: true, centre: true, bold: false }, tint, 0.95)?; }
                            // Numbers change all day, so they do not roll.
                            c.text(&b.text, rect(at + n.lead, 0., n.text + 4., HEIGHT), Font { size: 12., ..TEXT }, WHITE, 0.92)?;
                            if over > 0.02 { c.text(&b.more, rect(at + n.lead + n.text + 8. + 6. * (1. - over), 0., n.more + 4., HEIGHT), Font { size: 12., ..TEXT }, WHITE, 0.6 * over)?; }
                            Ok::<(), Error>(())
                        }))?;
                        x += wide + GAP * there;
                    }
                    let k = press(c, 3, pressed == Hit::Language);
                    c.moved(k, ((kept_end + quick) / 2., MID), (0., 0.), 1., |c| c.text(language, rect(kept_end + 4., 0., quick - kept_end - 4., HEIGHT), Font { size: 12., centre: true, ..TEXT }, WHITE, 0.92))?;
                    let k = press(c, 1, pressed == Hit::Status);
                    c.moved(k, ((quick + split) / 2., MID), (0., 0.), 1., |c| { for (i, g) in glyphs.iter().enumerate() { let (old, k) = c.motion.swap(SAID, i as isize, g); icon(c, &old, k, g, rect(quick + 10. + i as f32 * 24., 0., 24., HEIGHT), 15., WHITE, 0.92)?; } Ok::<(), Error>(()) })?;
                    let k = press(c, 2, pressed == Hit::Clock);
                    c.moved(k, ((split + w) / 2., MID), (0., 0.), 1., |c| { let (r, f) = (rect(split, 0., w - split - 4., HEIGHT), Font { bold: true, centre: true, ..TEXT }); if clock::seconds() { c.text(&time(), r, f, WHITE, 0.95) } else { c.roll(SAID + 100, &time(), r, f, WHITE, 0.95) } })?
                }
                Kind::Pill => {
                    let rest = (1. - open.max(carded) * 2.6).max(0.);
                    let top = if side { (ht - HEIGHT) / 2. } else if on_top { 0. } else { ht - HEIGHT };
                    let ease = motion::ease_out(open);
                    // The small cover becomes the big one instead of being replaced by it.
                    let seen = if lead == Lead::Song { 1. } else { motion::ease_out(open * 1.6 - 0.4) };
                    let size = motion::mix(28., 104., ease);
                    let art = (rect(motion::mix(8., 16., ease), motion::mix(top + 8., SONG + 16., ease), size, size), motion::mix(8., 14., ease));
                    // The cover's own colours glow through the open pill, and a light runs around it when something is done.
                    let field = melted.filter(|_| open > 0.05 && track.is_some() && !set.look.flat && !set.skin.busy()).map(|m| shade::flow(&m.0, drift));
                    let run = Some(c.motion.at(EDGE, 0)).filter(|k| *k > 0. && *k < 1.).map(|k| (k, signal.unwrap_or(pal.accent)));
                    // Only while the bars stand still themselves; on their way in or out they are drawn below.
                    let bars = (lead == Lead::Song && rest >= 1. && !side && motif.is_none()).then_some((w - 32. - room, top + MID, pal.accent));
                    let motif = motif.map(|m| skin::Motif { colour: pal.accent, ..m });
                    let spare = if track.is_some() && seen > 0. { (art.0, art.1 * c.round) } else { (rect(-99., -99., 0., 0.), 0.) }; // no cover, nothing to leave free
                    if field.is_some() || run.is_some() || bars.is_some() || motif.is_some() { c.after = Some(Light { outline: (rect(0.5, 0.5, w - 1., ht - 1.), (HEIGHT / 2. + 6. * open.max(carded)) * c.round - 0.5 * c.round), spare, field, strength: glow * open, run, bars, sound, motif, arrive: set.skin.arrive }); }
                    if let (Some(_), true) = (track, seen > 0.) {
                        let (r, round) = art;
                        match cover {
                            Some(b) => c.picture(b, r, round, seen)?,
                            None => { c.fill(r, round, pal.accent, 0.16 * seen)?; c.text("\u{E8D6}", r, Font { size: 15., icons: true, centre: true, bold: false }, pal.accent, seen)? }
                        }
                    }
                    if let (Some(d), true) = (&mut card, carded > 0.02) { d.draw(c, pal, (w, ht), if shows { target.0 } else { w.max(card::SIZE.0) }, on_top, carded)?; }
                    if rest > 0. {
                        c.moved(1., (0., 0.), (0., if on_top { -1. } else { 1. } * 10. * (1. - rest)), rest, |c| {
                            let mut x = 18.;
                            if !matches!(lead, Lead::Nothing | Lead::Name) { x = 42.; }
                            if side && matches!(lead, Lead::Nothing | Lead::Song | Lead::Timer) {
                                let t = unsafe { GetLocalTime() };
                                if let (Lead::Timer, Some(k)) = (lead, ring) { c.ring(MID, top + MID, 9., k, pal.accent)?; }
                                if lead == Lead::Nothing {
                                    c.text(&words::short_day((t.wDayOfWeek as usize + 6) % 7), rect(0., top + 5., w, 16.), Font { size: 10., centre: true, ..TEXT }, WHITE, 0.65)?;
                                    c.text(&t.wDay.to_string(), rect(0., top + 18., w, 20.), Font { size: 15., bold: true, centre: true, icons: false }, WHITE, 0.95)?;
                                }
                                if !used.is_empty() { c.fill(rect(w - 12., top + 6., 7., 7.), 3.5, pal.accent, 1.)?; }
                                return Ok(())
                            }
                            // Whoever listens or looks is at the very end, and the rest moves over for it.
                            if let Some(k) = Some(room / SIGNED).filter(|k| *k > 0.02) { for (n, g) in used.iter().enumerate() { c.text(g, rect(w - 10. - (used.len() - n) as f32 * SIGNED, top, SIGNED, HEIGHT), Font { size: 13., icons: true, centre: true, bold: false }, pal.accent, k.min(1.))?; } }
                            let (w, wide) = (w - room, target.0 - used.len() as f32 * SIGNED);
                            // While something else is being said, a song waits in the corner.
                            let aside = singing && matches!(lead, Lead::Sign(_));
                            let k = c.motion.to(CORNER, 0, aside as u8 as f32, POP);
                            if let (Some(b), true) = (cover, k > 0.02) { let r = rect(w - 34., top + 11., 22., 22.); c.moved(k, (w - 23., top + MID), (0., 0.), k, |c| c.picture(b, r, 11., 1.))?; }
                            if lead == Lead::Song {
                                x = 42.;
                                if rest < 1. && motif.is_none() { for (i, v) in sound.iter().enumerate() { let v = 3. + 13. * v; c.fill(rect(w - 32. + i as f32 * 4.5, top + MID - v / 2., 2.5, v), 1.25, pal.accent, 0.9)?; } }
                            }
                            let end = if aside || lead == Lead::Song { 40. } else { 16. };
                            if lead == Lead::Timer { if let Some(k) = ring { c.ring(MID, top + MID, 7., k, pal.accent)?; } }
                            if lead == Lead::Code {
                                // Key, digits that arrive one after another, and how long it stays.
                                let k = c.motion.from(BADGE, 0, 0., 1., POP);
                                c.moved(k, (MID, top + MID), (0., 0.), 1., |c| { c.fill(rect(9., top + 9., 26., 26.), 13., pal.accent, 0.20)?; c.text("\u{E8D7}", rect(9., top + 9., 26., 26.), Font { size: 13., icons: true, centre: true, bold: false }, pal.accent, 1.) })?;
                                let copy = c.motion.to(LIFT, 9, over as u8 as f32, TOUCH);
                                if copy < 0.98 { c.moved(1., (0., 0.), (0., 0.), 1. - copy, |c| c.ring(w - 23., top + MID, 7., code_left, pal.accent))?; }
                                if copy > 0.02 { c.text("\u{E8C8}", rect(w - 33., top + 12., 20., 20.), Font { size: 14., icons: true, centre: true, bold: false }, pal.accent, copy)?; }
                                let p = c.motion.from(DIGIT, 0, 0., 1., (1.1, 0.));
                                let big = Font { size: 17., bold: true, icons: false, centre: true };
                                let (n, step) = (message.chars().count(), 14.);
                                let gap = |i: usize| if n == 6 && i >= 3 { 8. } else { 0. };
                                let left = (42. + wide - 40.) / 2. - (n as f32 * step + gap(n)) / 2.;
                                for (i, d) in message.chars().enumerate() {
                                    let a = motion::ease_out((p - i as f32 * 0.09) / 0.35);
                                    if a > 0. { c.moved(1., (0., 0.), (0., 7. * (1. - a)), a, |c| c.soft(5. * (1. - a), |c| c.text(&d.to_string(), rect(left + i as f32 * step + gap(i) - 4., top, step + 8., HEIGHT), big, WHITE, 1.)))?; }
                                }
                                return Ok(())
                            }
                            c.motion.set(DIGIT, 0, 0.);
                            if let Lead::Sign(g) = lead {
                                let k = c.motion.from(BADGE, 0, 0., 1., POP);
                                c.moved(k, (MID, top + MID), (0., 0.), 1., |c| { c.fill(rect(9., top + 9., 26., 26.), 13., pal.accent, 0.20)?; c.text(g, rect(9., top + 9., 26., 26.), Font { size: 13., icons: true, centre: true, bold: false }, pal.accent, 1.) })?;
                            } else { c.motion.set(BADGE, 0, 0.); }
                            // As wide as it will be, so words are never cut short while the pill still grows.
                            let (mid, half) = ((x + w - end) / 2., (w.max(wide) - x - end) / 2.);
                            let place = rect(mid - half, top, half * 2., HEIGHT);
                            // Until then only what lies inside it shows. A countdown changes every second, so it does not roll: that would never stop moving.
                            c.clip(rect(x - 4., top, (w - end - x + 8.).max(0.), HEIGHT), |c| if ring.is_some() { c.text(&message, place, Font { centre: true, ..TEXT }, WHITE, 0.95) } else { c.roll(SAID, &message, place, Font { centre: true, ..TEXT }, WHITE, 0.95) })
                        })?;
                    }
                    if let (Some(t), true) = (track, open > 0.3) {
                        // Each line follows the one before it.
                        let step = |n: f32| motion::ease_out((open - 0.3 - n * 0.09) / 0.42);
                        let (left, wide) = LINE_AT;
                        let slide = |c: &mut Canvas, n: f32, f: &mut dyn FnMut(&mut Canvas) -> Result<()>| { let a = step(n); c.moved(1., (0., 0.), (14. * (1. - a), 0.), a, |c| f(c)) };
                        slide(c, 0., &mut |c| c.roll(TITLE, &t.title, rect(left, SONG + 15., wide, 22.), Font { size: 15., bold: true, ..TEXT }, WHITE, 1.))?;
                        slide(c, 1., &mut |c| c.roll(ARTIST, &t.artist, rect(left, SONG + 36., wide, 20.), TEXT, WHITE, 0.66))?;
                        if let Some(p) = t.position().filter(|_| t.length > 0) {
                            let small = Font { size: 11., ..TEXT };
                            let clock = |ms: u32| search::clock(Duration::from_millis(ms as u64));
                            slide(c, 2., &mut |c| {
                                // Playing moves it a hair every frame. Gliding there too would never come to rest, so only a jump in the song glides.
                                let to = seek.unwrap_or((p as f32 / t.length as f32).min(1.));
                                if seek.is_some() || (c.motion.at(LINE, 0) - to).abs() < 0.01 { c.motion.set(LINE, 0, to); }
                                let k = c.motion.from(LINE, 0, 0., to, GLIDE);
                                // Under the mouse it grows and gets a knob, so it shows that it can be dragged.
                                let grown = c.motion.to(LIFT, 10, (seek.is_some() || hit == Hit::Seek) as u8 as f32, TOUCH).clamp(0., 1.);
                                let (y, thick) = (SONG + 69., 4. + 2. * grown);
                                c.fill(rect(left, y - thick / 2., wide, thick), thick / 2., WHITE, 0.14)?;
                                c.fill(rect(left, y - thick / 2., (wide * k).max(thick), thick), thick / 2., pal.accent, 1.)?;
                                if grown > 0.02 { c.fill(rect(left + wide * k - 6. * grown, y - 6. * grown, 12. * grown, 12. * grown), 6. * grown, PEARL, 1.)?; }
                                let at = seek.map_or(p.min(t.length), |s| (s * t.length as f32) as u32);
                                c.text(&clock(at), rect(left, SONG + 74., 50., 14.), small, WHITE, 0.55)?;
                                let end = clock(t.length);
                                let w = c.width(&end, small);
                                c.text(&end, rect(left + wide - w, SONG + 74., w + 2., 14.), small, WHITE, 0.55)
                            })?;
                        }
                        slide(c, 3., &mut |c| {
                            c.glow(HOVER, Self::buttons(t).iter().find(|b| b.1 == hit).map(|b| b.0), 18., WHITE, 0.12)?;
                            for (r, id, glyph, _, on) in Self::buttons(t) {
                                let n = [Hit::Previous, Hit::Toggle, Hit::Next, Hit::Shuffle, Hit::Repeat].iter().position(|b| *b == id).unwrap_or(0);
                                let k = c.motion.to(PRESS, n as isize, if pressed == id { 0.8 } else { 1. }, if pressed == id { TOUCH } else { POP });
                                // Previous and next lean the way they go.
                                let lean = c.motion.to(LIFT, n as isize, if pressed == id { [-3., 0., 3., 0., 0.][n] } else { 0. }, if pressed == id { TOUCH } else { POP });
                                let (old, turn) = c.motion.swap(SIGN, n as isize, glyph);
                                c.moved(k, ((r.left + r.right) / 2., (r.top + r.bottom) / 2.), (lean, 0.), 1., |c| icon(c, &old, turn, glyph, r, if id == Hit::Toggle { 19. } else { 15. }, if on { pal.accent } else { WHITE }, 1.))?;
                                if on { c.fill(rect((r.left + r.right) / 2. - 2., r.bottom - 6., 4., 4.), 2., pal.accent, 1.)?; } // not by colour alone
                            }
                            Ok(())
                        })?;
                        if let Some(p) = &player { slide(c, 4., &mut |c| {
                            let ((r, (from, to)), over) = (Self::loud_row(), c.motion.to(LIFT, 11, (hit == Hit::Hush) as u8 as f32, TOUCH));
                            c.fill(r, 15., WHITE, 0.12 * over)?;
                            c.text(panel::loud(Some(p.volume), p.muted), r, Font { size: 15., icons: true, centre: true, bold: false }, WHITE, 0.92)?;
                            let near = c.motion.to(LIFT, 12, if turning { 1.6 } else { (hit == Hit::Loud) as u8 as f32 }, GLIDE);
                            let at = c.motion.to(LOUDER, 0, if p.muted { 0. } else { p.volume }, if turning { (0.05, 0.) } else { GLIDE }).clamp(0., 1.);
                            panel::line(c, pal, (from, to), (r.top + r.bottom) / 2., at, near)?;
                            let says = if p.muted { words::t("Muted").to_string() } else { format!("{:.0}%", p.volume * 100.) };
                            let small = Font { size: 12., ..TEXT };
                            let w = c.width(&says, small);
                            c.text(&says, rect(OPEN.0 - 16. - w, r.top, w + 4., 30.), small, WHITE, 0.62)
                        })?; }
                    }
                    if open > 0.2 { day.draw(c, &view, &rows)?; }
                }
            }
            Ok(())
        });
        self.canvas.fade = 1.;
        if card.is_some() { self.card = card; }
        if let Err(e) = r { eprintln!("draw {kind:?}: {e}"); }
        // The others may have to make room, or have more of it.
        if changed { for k in [Kind::Apps, Kind::Pill, Kind::Clock] { if k != kind { self.draw(i, k); } } }
    }

    /// One frame: moves everything on, then draws only the windows where something moved.
    fn step(&mut self) {
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.05);
        self.last_frame = Instant::now();
        let mut moved = self.canvas.motion.step(dt);
        // Kept until the pill is small again, so the thing does not vanish before its card does.
        if self.told.is_none() && self.note.is_none() && !self.canvas.motion.awake() { self.card = None; }
        let arrives = self.canvas.motion.on && self.card.as_ref().is_some_and(card::Card::arrives);
        if arrives { for b in &self.bars { let h = b.islands[1].0 as isize; if !self.stale.contains(&h) { self.stale.push(h); } } }
        // What the mouse is on changed, but nothing moves yet.
        for w in std::mem::take(&mut self.stale) { if let Some(m) = moved.iter_mut().find(|m| m.0 == w) { m.1.push(HOVER) } else { moved.push((w, vec![HOVER])) } }
        for (w, what) in moved {
            let w = HWND(w as _);
            if what.iter().all(|k| *k == LIGHT) && !self.arriving.as_ref().is_some_and(|a| a.window == w) && self.canvas.again(w) { continue }
            if let Some((b, k)) = self.find(w) { self.draw(b, k); }
            else if self.arriving.as_ref().is_some_and(|a| a.window == w) {} // its picture is on its way in
            else if w == self.panel.window { self.draw_panel(); }
            else if w == self.board.window { self.move_board(&what); }
            else if w == self.search.window { self.draw_search(); }
            else if w == self.setup.window { self.draw_setup(); }
            else if w == self.switcher.window && self.switcher.open { self.draw_switcher(false); }
            else if w == self.peek.window && self.peek.open { self.draw_peek(false); }
        }
        let motion = &mut self.canvas.motion;
        self.gone.retain(|g| { motion.window = self.bars.iter().find(|b| b.monitor == g.2 && !b.covered).map_or(0, |b| b.islands[0].0 as isize); let stays = motion.at(SIZE, g.0) > 0.02; if !stays { motion.drop_item(g.0); } stays });
        self.play(dt);
        self.moving = arrives || self.canvas.motion.awake() || self.arriving.is_some() || self.leaving.is_some();
    }
    fn animate(&mut self) { if !self.moving { self.moving = true; self.last_frame = Instant::now(); } }

    // ---- Windows coming and going ----
    /// Call after opening a window's state: draws it once, then lets that picture grow out of `from` (units inside the window).
    fn arrive(&mut self, window: HWND, from: (f32, f32), seconds: f32, pieces: Vec<Rect>, pal: image::Palette, draw: fn(&mut App)) {
        self.arriving = None;
        self.canvas.hold = true;
        draw(self);
        self.canvas.hold = false;
        if let (true, Ok(shot)) = (self.canvas.motion.on, self.canvas.shot()) {
            let (at, scale) = self.canvas.last;
            self.arriving = Some(Scene { window, at, scale, shot, k: 0., seconds, from, pieces, pal, panes: self.canvas.panes.clone() });
            self.play(0.);
            self.animate();
        } else { draw(self); }
        unsafe { let _ = ShowWindow(window, SW_SHOW); }
        focus(window);
    }
    /// Hides a window at once, so the keyboard goes back to the app behind it, and leaves a picture to fade out.
    fn leave(&mut self, window: HWND, from: (f32, f32), draw: fn(&mut App)) {
        self.arriving = None;
        if self.canvas.motion.on {
            self.canvas.hold = true;
            draw(self);
            self.canvas.hold = false;
            if let Ok(shot) = self.canvas.shot() {
                let (at, scale) = self.canvas.last;
                self.leaving = Some(Scene { window: self.ghost, at, scale, shot, k: 1., seconds: 0.11, from, pieces: vec![], pal: Default::default(), panes: self.canvas.panes.clone() });
                self.play(0.);
                unsafe { let _ = ShowWindow(self.ghost, SW_SHOWNA); }
                self.animate();
            }
        }
        unsafe { let _ = ShowWindow(window, SW_HIDE); }
        self.canvas.motion.forget(window.0 as isize);
        self.canvas.forget_one(window);
        if self.leaving.is_none() { let _ = self.canvas.resize(self.small.0, self.small.1); }
    }
    /// While a window is on its way in, news waits for the last frame.
    fn busy(&self, w: HWND) -> bool { !self.canvas.hold && self.arriving.as_ref().is_some_and(|a| a.window == w) }
    fn play(&mut self, dt: f32) {
        if let Some(mut a) = self.arriving.take() {
            a.k = (a.k + dt / a.seconds).min(1.);
            if a.k >= 1. {
                if a.window == self.panel.window { self.draw_panel(); } else if a.window == self.board.window { self.draw_board(); } else if a.window == self.setup.window { self.draw_setup(); } else { self.draw_search(); }
            } else {
                let out = self.bars.iter().find(|b| (b.area.left..b.area.right).contains(&((a.at.left + a.at.right) / 2)) && (b.area.top..b.area.bottom).contains(&((a.at.top + a.at.bottom) / 2))).map_or(self.edge, |b| b.edge).out();
                let k = motion::ease_out(a.k);
                                let e = (SHADE * a.scale).round() as i32;
                let inner = RECT { left: a.at.left + e, top: a.at.top + e, right: a.at.right - e, bottom: a.at.bottom - e };
                let (w, h) = ((inner.right - inner.left) as f32 / a.scale, (inner.bottom - inner.top) as f32 / a.scale);
                let edge = e as f32 / a.scale;
                let r = self.canvas.paint(a.window, inner, SHADE, a.scale, |c| c.moved(motion::mix(0.90, 1., k), a.from, (0., 0.), a.k * 4., |c| {
                    // Pieces with their own plate behind them would make a see-through one solid.
                    if c.look.clear > 0 { c.piece(&a.shot, rect(-edge, -edge, w + edge * 2., h + edge * 2.), edge, a.scale); c.panes(&a.panes, edge); return Ok(()) }
                    c.plate(rect(0., 0., w, h), 24., SHADE, a.pal)?;
                    for (n, p) in a.pieces.iter().enumerate() {
                        let late = n.min(7) as f32 * 0.05;
                        let k = motion::ease_out((a.k - late) / (1. - 0.35));
                        c.moved(1., (0., 0.), (out.0 * 14. * (1. - k), out.1 * 14. * (1. - k)), k, |c| c.piece(&a.shot, *p, edge, a.scale));
                    }
                    Ok(())
                }));
                if let Err(e) = r { eprintln!("arriving: {e}"); }
                self.arriving = Some(a);
            }
        }
        if let Some(mut a) = self.leaving.take() {
            a.k -= dt / a.seconds;
            if a.k <= 0. {
                unsafe { let _ = ShowWindow(self.ghost, SW_HIDE); }
                if self.panel.open.is_none() && self.board.open.is_none() && self.searching.is_none() && self.setup.open.is_none() && !self.switcher.open && !self.peek.open { let _ = self.canvas.resize(self.small.0, self.small.1); }
            } else {
                let (w, h) = ((a.at.right - a.at.left) as f32 / a.scale, (a.at.bottom - a.at.top) as f32 / a.scale);
                let r = self.canvas.paint(self.ghost, a.at, 0., a.scale, |c| { c.moved(motion::mix(0.96, 1., a.k), a.from, (0., 0.), a.k, |c| { c.piece(&a.shot, rect(0., 0., w, h), 0., a.scale); c.panes(&a.panes, 0.) }); Ok(()) });
                if let Err(e) = r { eprintln!("leaving: {e}"); }
                self.leaving = Some(a);
            }
        }
    }
    fn say(&mut self) { if self.read_numbers() { self.draw_all(Kind::Clock); } self.draw_all(Kind::Pill); self.animate(); }

    fn arm_clock(&self) {
        let t = unsafe { GetLocalTime() };
        unsafe { SetTimer(Some(self.control), TIMER_CLOCK, 60_050 - (t.wSecond as u32 * 1000 + t.wMilliseconds as u32), None); }
    }
    fn arm_second(&self) { unsafe { if clock::seconds() { SetTimer(Some(self.control), TIMER_SECOND, 1003 - GetLocalTime().wMilliseconds as u32, None); } else { let _ = KillTimer(Some(self.control), TIMER_SECOND); } } }
    fn arm_lyric(&self) {
        let next = self.playing().and_then(|t| t.line().1).filter(|_| self.bars.iter().any(|b| !b.covered));
        unsafe { match next { Some(ms) => { SetTimer(Some(self.control), TIMER_LYRIC, ms + 15, None); } None => { let _ = KillTimer(Some(self.control), TIMER_LYRIC); } } }
    }
    fn media_changed(&mut self) {
        let new = self.media.lock().unwrap().clone();
        let cover = |t: &Option<Track>| t.as_ref().and_then(|t| t.cover.as_ref().map(Arc::as_ptr));
        if cover(&new) != cover(&self.track) { let c = new.as_ref().and_then(|t| t.cover.as_ref()); self.cover = c.and_then(|c| self.canvas.bitmap(c).ok()); self.cover_colours = c.map(|c| image::palette(c)); let (old, live) = (self.melted.filter(|_| self.open.is_some() && self.canvas.motion.on), c.map(|c| image::melt(c))); self.melted = live.map(|m| (old.map_or(m, |o| o.0), m)); }
        // Another song came while the line was held: that place meant nothing in it.
        if !matches!((&self.track, &new), (Some(a), Some(b)) if b.seeks && b.position().is_some() && a.title == b.title && a.artist == b.artist) { self.seek = None; }
        let other = self.track.as_ref().map(|t| &t.app) != new.as_ref().map(|t| &t.app);
        self.track = new;
        if other { self.turning = false; self.find_player(); self.want_voices(); }
        let playing = self.playing().is_some();
        if let (false, Some(m)) = (playing, &mut self.melted) { m.0 = m.1; } // nothing would pour them in
        self.arm_sound();
        self.arm_lyric();
        self.say();
    }
    /// The bars beside a playing song and the colours behind it follow what the speakers really play. They sleep when nobody can see them.
    fn arm_sound(&mut self) {
        let on = self.canvas.motion.on && self.playing().is_some() && self.bars.iter().any(|b| !b.covered);
        if !on { self.meter = None; self.sound = [0.; 4]; unsafe { let _ = KillTimer(Some(self.control), TIMER_SOUND); } }
        else if self.meter.is_none() {
            // Asked again with every song, so another pair of speakers is picked up too.
            self.meter = unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(|d| d.GetDefaultAudioEndpoint(eRender, eMultimedia)).and_then(|d| d.Activate(CLSCTX_ALL, None)).ok() };
            if self.meter.is_some() { unsafe { SetTimer(Some(self.control), TIMER_SOUND, 40, None); } }
        }
    }
    /// How strongly the cover's colours glow, a little more with the music.
    fn glow(&self) -> f32 { 0.27 + 0.09 * self.beat }
    fn hear(&mut self) {
        if DARK.load(SeqCst) { return }
        let Some(loud) = self.meter.as_ref().and_then(|m| unsafe { m.GetPeakValue().ok() }) else { self.meter = None; unsafe { let _ = KillTimer(Some(self.control), TIMER_SOUND); } return };
        let t = self.began.elapsed().as_secs_f32();
        // Measured against the loudest of the last seconds, so they dance at a low volume too.
        self.loudest = loud.max(self.loudest * 0.995).max(0.01);
        let (loud, old) = (loud / self.loudest, self.sound);
        self.beat += (loud - self.beat) * 0.25;
        self.phase += (0.015 + 0.05 * self.beat) * self.settings.skin.speed as f32 / 50.;
        let (moves, motif) = (self.settings.skin.moves(), (self.phase, self.beat));
        if let Some(h) = self.open {
            self.sound = [0.; 4];
            self.drift += 0.012 + 0.04 * self.beat;
            // A new cover's colours pour into the old ones.
            if let Some((now, to)) = &mut self.melted { for (a, b) in now.iter_mut().flatten().zip(to.iter().flatten()) { *a += (b - *a) * 0.12; } }
            // Anything that moves draws the whole pill anyway.
            if self.canvas.motion.awake_but(h.0 as isize, LIGHT) { return }
            if self.settings.skin.busy() { if moves { self.canvas.relight(h, None, self.sound, motif); } }
            else if let Some(m) = &self.melted { self.canvas.relight(h, Some((shade::flow(&m.0, self.drift), self.glow())), self.sound, motif); }
            return
        }
        for (i, v) in self.sound.iter_mut().enumerate() {
            // One loudness for all four, so each leans on it in its own rhythm.
            let to = loud.powf(0.6) * (0.62 + 0.38 * (t * [7.3, 9.1, 6.1, 8.3][i] + i as f32 * 1.7).sin());
            *v += (to - *v) * if to > *v { 0.6 } else { 0.3 };
        }
        if self.settings.skin.patterned() { if !moves { return } }
        else if old.iter().zip(&self.sound).all(|(a, b)| (a - b).abs() < 0.02) { return }
        for b in 0..self.bars.len() { if !self.bars[b].covered && self.message(b).1 == Lead::Song {
            let h = self.bars[b].islands[1];
            if self.canvas.motion.awake_but(h.0 as isize, LIGHT) || !self.canvas.relight(h, None, self.sound, motif) { self.draw(b, Kind::Pill); }
        } }
    }
    fn set_open(&mut self, h: Option<HWND>) {
        if self.open == h { return }
        if h.is_none() { self.day.typing = None; }
        self.open = h;
        if let Some(b) = h.and_then(|h| self.find(h)).map(|f| f.0) {
            { let d = self.board_data.lock().unwrap(); self.day = day::Day::new(d.events(), &self.settings, calendar::now()); (self.day.weather, self.day.hours) = (d.weather().clone(), d.hours().to_vec()); }
            let _ = self.feed.send(board::Cmd::Look);
            for p in self.settings.stash.clone().into_iter().filter(|p| stash::text(p).is_none()) { self.load_icon(format!("|{p}"), self.bars[b].scale); }
        }
        self.want_voices();
        self.arm_sound();
        // The progress line moves only while someone is looking at it.
        unsafe { if h.is_some() { SetTimer(Some(self.control), TIMER_PROGRESS, 1000, None); } else { let _ = KillTimer(Some(self.control), TIMER_PROGRESS); } }
        self.draw_all(Kind::Pill);
    }
    fn hit(&self, h: HWND, l: LPARAM) -> Hit {
        let Some((b, kind)) = self.find(h) else { return Hit::None };
        let (x, y) = local(l, self.bars[b].scale, LIP);
        let v = if self.bars[b].edge.side() { y } else { x };
        match kind {
            Kind::Apps if v < 4. + SLOT && !self.on_line(l, b).1 => Hit::Start,
            Kind::Apps if v < self.base() && !self.on_line(l, b).1 => Hit::Desks,
            Kind::Apps => { let ((on, extra), base) = (self.shown(b), self.base()); let (last, (v, up)) = (seat(base, &on, on.len()), self.on_line(l, b)); if !up && v >= self.bend(b, &self.items(b)) { return if self.settings.has("bin") { Hit::Bin } else { Hit::None } } (0..on.len()).find(|n| v < seat(base, &on, n + 1)).map_or(if extra > 0 && v < last + SLOT { Hit::More } else if !up && self.settings.has("bin") { Hit::Bin } else { Hit::None }, Hit::App) }
            Kind::Clock if v < self.lead(h) => {
                let mut end = 0.;
                self.numbers.iter().position(|n| { end += self.spread(h, n); v < end }).map_or(Hit::None, Hit::Number)
            }
            // The very corner, so it is hit without aiming.
            Kind::Clock if v >= self.lead(h) + self.canvas.motion.at_in(h.0 as isize, WIDE, 0) - 8. => Hit::Desktop,
            Kind::Clock if v < self.lead(h) + self.tray_room(b) => Hit::Tray((((v - kept_spot(self.lead(h), 0)) / KEPT).max(0.) as usize).min(self.icons_in(b) - 1)),
            Kind::Clock if v < self.lead(h) + self.tray_room(b) + self.language_room(b) => Hit::Language,
            Kind::Clock if v < self.lead(h) + self.tray_room(b) + self.language_room(b) + self.status_width() => Hit::Status,
            Kind::Clock => Hit::Clock,
            // While it grows, its rows slide past the mouse, which does not point at any of them yet.
            Kind::Pill if self.open == Some(h) && self.canvas.motion.at_in(h.0 as isize, OPENED, 0) < 0.8 => Hit::None,
            Kind::Pill if self.open == Some(h) => {
                if let Some(t) = &self.track {
                    if let Some(b) = Self::buttons(t).iter().find(|(r, ..)| inside(&rect(r.left - 3., r.top - 3., 42., 42.), x, y)) { return b.1 } // they touch, so the highlight never blinks between them
                    if t.seeks && t.position().is_some() && inside(&rect(LINE_AT.0 - 6., SONG + 58., LINE_AT.1 + 12., 22.), x, y) { return Hit::Seek }
                    if self.player.is_some() {
                        let (r, (from, to)) = Self::loud_row();
                        if inside(&r, x, y) { return Hit::Hush }
                        if inside(&rect(from - 8., r.top, to - from + 16., 30.), x, y) { return Hit::Loud }
                    }
                }
                self.rows(b).0.iter().find(|r| r.0.clicks() && inside(&r.1, x, y)).map_or(Hit::None, |r| Hit::Row(r.0))
            }
            Kind::Pill => Hit::None,
        }
    }
    /// How far along its island the mouse is.
    fn along(&self, l: LPARAM, b: usize) -> f32 { let (x, y) = local(l, self.bars[b].scale, LIP); if self.bars[b].edge.side() { y } else { x } }
    fn hovered(&mut self, h: HWND, hit: Hit) {
        if self.hover == (h, hit) { return }
        let old = std::mem::replace(&mut self.hover, (h, hit));
        if old.0 != h && self.find(h).is_some_and(|f| f.1 == Kind::Pill) && self.quiet() { unsafe { SetTimer(Some(self.control), TIMER_HOVER, if self.track.is_some() { 140 } else { 220 }, None); } }
        for w in [old.0, h] { if let Some((b, k)) = self.find(w) {
            // The next frame draws it, so a mouse that crosses many things does not draw more often than the screen shows.
            if !self.canvas.motion.on { self.draw(b, k); } else if !self.stale.contains(&(w.0 as isize)) { self.stale.push(w.0 as isize); self.animate(); }
            if k == Kind::Apps || matches!((old.1, hit), (Hit::Tray(_) | Hit::Number(_), _) | (_, Hit::Tray(_) | Hit::Number(_))) { self.draw(b, Kind::Pill); }
        } }
        self.plan_peek();
    }
    /// True when the pill has nothing to say that opening it would hide.
    fn quiet(&self) -> bool { self.note.is_none() && self.told.is_none() && !self.rang && !self.drop_here && self.film.is_none() }
    /// The mouse over a device turns it.
    fn turn_card(&mut self, bar: usize, h: HWND, x: f32) { if h == self.bars[bar].islands[1] && self.carded(bar) { if let Some(c) = &mut self.card { c.mouse(Some(x)); } if !self.canvas.motion.on { self.draw(bar, Kind::Pill); } } }
    fn aim(&mut self, h: HWND, at: Option<(f32, f32)>) { self.canvas.light(h, at); }
    fn press(&mut self, h: HWND, l: LPARAM) {
        let hit = self.hit(h, l);
        self.pressed = (h, hit);
        if hit == Hit::Seek { self.seek = self.seek_at(h, l); }
        if hit == Hit::Loud { self.turning = true; self.turn(h, l); }
        self.close_peek();
        if let (Hit::App(n), Some((b, _))) = (hit, self.find(h)) {
            let (on, base) = (self.items(b), self.base());
            if let Some(i) = on.get(n) { let x = self.on_line(l, b).0; self.drag = Some(Drag { island: h, id: i.id, start: x, x: seat(base, &on, n), moving: false, rest: x, onto: None }); }
        }
        // Everything else can hold the whole island, apart from what has a drag of its own.
        if let (false, None, Some((b, _))) = (matches!(hit, Hit::App(_) | Hit::Seek | Hit::Loud | Hit::Row(Row::File(_))), &self.day.typing, self.find(h)) {
            let (mut r, at) = (RECT::default(), self.mouse_along(b));
            unsafe { let _ = GetWindowRect(h, &mut r); }
            let long = (if self.bars[b].edge.side() { r.bottom - r.top } else { r.right - r.left }) as f32 / self.bars[b].scale - LIP * 2.;
            self.slide = Some(Slide { island: h, start: at, at, grab: (self.along(l, b) / long).clamp(0., 1.), moving: false });
        }
        self.held = if let (Hit::Row(Row::File(i)), Some((b, _))) = (hit, self.find(h)) { self.settings.stash.get(i).map(|p| (p.clone(), local(l, self.bars[b].scale, LIP))) } else { None };
        if let Some((b, k)) = self.find(h) { self.draw(b, k); }
    }
    /// Where the mouse is along the edge of the screen, in units.
    fn mouse_along(&self, b: usize) -> f32 {
        let (mut p, a) = (POINT::default(), self.bars[b].area);
        unsafe { let _ = GetCursorPos(&mut p); }
        (if self.bars[b].edge.side() { p.y - a.top } else { p.x - a.left }) as f32 / self.bars[b].scale
    }
    /// Carries a whole island along the edge. The others make room at once, so you see where everything will be.
    fn slide(&mut self) -> bool {
        let Some((b, kind)) = self.slide.as_ref().and_then(|s| self.find(s.island)) else { return false };
        let at = self.mouse_along(b);
        let Some(s) = self.slide.as_mut() else { return false };
        s.at = at;
        if !s.moving {
            if (at - s.start).abs() < 6. { return false }
            s.moving = true;
            self.pressed = (HWND::default(), Hit::None);
            self.set_open(None);
            self.hovered(HWND::default(), Hit::None);
            // Above the islands it passes.
            unsafe { let _ = KillTimer(Some(self.control), TIMER_HOVER); let _ = SetWindowPos(self.bars[b].islands[kind as usize], Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        }
        self.draw(b, kind);
        let (k, full, long) = (kind as usize, self.full(b), self.long(b));
        // Where it was just drawn, measured by its own length: the pill is shorter than the room it has.
        let far = self.canvas.motion.at_in(self.bars[b].islands[k].0 as isize, SPOT, 0) as u32;
        let old = self.layout(b).shown();
        let new = places::carry(&old, k, places::mark(places::alone(far, long[k], full), long[k], full), long, full);
        if new != old { let name = self.bars[b].name.clone(); self.settings.layout_for(&name).put(new); self.draw_islands(); }
        true
    }
    fn draw_islands(&mut self) { for k in [Kind::Apps, Kind::Pill, Kind::Clock] { self.draw_all(k); } }
    /// The held island stays where it is now, or as near as the others allow.
    fn put_down(&mut self) -> bool {
        if !self.slide.take().is_some_and(|s| s.moving) { return false }
        self.pressed = (HWND::default(), Hit::None);
        self.saved();
        self.draw_islands();
        true
    }
    fn place_home(&mut self, b: usize) { let name = self.bars[b].name.clone(); self.settings.layout_for(&name).places = places::HOME; self.saved(); self.draw_islands(); }
    /// Shows an island on this screen, or leaves it out there.
    fn show_island(&mut self, b: usize, k: usize) {
        let (name, h) = (self.bars[b].name.clone(), self.bars[b].islands[k]);
        if !self.settings.layout_for(&name).flip(k) { return }
        if self.open == Some(h) { self.set_open(None); }
        if self.keyed.is_some_and(|k| k.0 == h) { self.keyed = None; }
        if self.panel.open == Some(b) { self.close_panel(); }
        if self.board.open == Some(b) { self.close_board(); }
        self.saved();
        self.lay_out();
    }
    /// The screen of this bar is the example for all of them.
    fn same_everywhere(&mut self, b: usize) { self.settings.layout = self.layout(b).clone(); self.settings.layouts.clear(); self.saved(); self.lay_out(); }
    /// After other islands were chosen: what is gone takes no room.
    fn lay_out(&mut self) {
        for b in 0..self.bars.len() {
            let off = self.layout(b).off;
            for (k, n) in [(0, 0), (2, 1)] { if off[k] { self.bars[b].long[n] = 0.; } }
            if off[2] { self.bars[b].fit = Fit::default(); }
        }
        self.draw_islands();
        for b in 0..self.bars.len() { self.show(b); }
    }
    /// The bar on this screen, or another one when only that has the island.
    fn near(&self, k: Kind) -> Option<usize> { let h = self.here(); std::iter::once(h).chain(0..self.bars.len()).find(|b| *b < self.bars.len() && self.has(*b, k)) }
    /// The kept file that just started to follow the mouse.
    fn pulled(&mut self, h: HWND, l: LPARAM) -> Option<String> {
        let (at, s) = (self.held.as_ref()?.1, self.bars[self.find(h)?.0].scale);
        let (x, y) = local(l, s, LIP);
        if (x - at.0).abs().max((y - at.1).abs()) < 6. { return None }
        self.pressed = (HWND::default(), Hit::None);
        self.held.take().map(|f| f.0)
    }
    /// Carries an icon along with the mouse. The others make room as it passes them.
    fn carry(&mut self, l: LPARAM) {
        let Some((b, _)) = self.drag.as_ref().and_then(|d| self.find(d.island)) else { return };
        let (on, base, (x, up)) = (self.items(b), self.base(), self.on_line(l, b));
        let x = if up { x } else { x.min(self.bend(b, &on) - 1.) }; // past the end of the first row is not the second one yet
        let Some(d) = self.drag.as_mut() else { return };
        if !d.moving && (x - d.start).abs() < 6. { return }
        d.moving = true;
        self.pressed = (HWND::default(), Hit::None);
        let Some(from) = on.iter().position(|i| i.id == d.id) else { self.drag = None; return };
        // Past either end it follows less and less, instead of stopping dead.
        // Pinned apps keep to the front.
        let pins = on.iter().filter(|i| i.pin.is_some()).count();
        let (first, last) = if on[from].pin.is_some() { (0, pins - 1) } else { (pins, on.len() - 1) };
        let (low, high) = (seat(base, &on, first), seat(base, &on, last));
        let soft = |over: f32| 24. * (1. - 1. / (over * 0.55 / 24. + 1.));
        let want = x - SLOT / 2.;
        d.x = if want < low { low - soft(low - want) } else if want > high { high + soft(want - high) } else { want };
        if on[from].pin.is_some() {
            // Held still on another icon for a moment, the two are about to share a folder.
            if (x - d.rest).abs() > 3. { d.rest = x; unsafe { SetTimer(Some(self.control), TIMER_JOIN, 350, None); } }
            let was = d.onto.is_some();
            if was && Self::beneath(&on, base, from, want).is_none_or(|n| d.onto.as_ref().is_some_and(|o| o.0 != on[n].id)) { d.onto = None; }
            if !was {
                let to = passed(&(0..=last).map(|n| seat(base, &on, n)).collect::<Vec<_>>(), from, want);
                self.shift(b, &on, from, to);
            } else if d.onto.is_none() { self.draw(b, Kind::Pill); }
        } else {
            let far = |n: &usize| (seat(base, &on, *n) - d.x).abs();
            let to = (first..=last).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(from);
            self.shift(b, &on, from, to);
        }
        self.draw(b, Kind::Apps);
    }
    /// The pinned app or folder under a carried icon that is not a folder itself.
    fn beneath(on: &[Item], base: f32, from: usize, want: f32) -> Option<usize> {
        if !on[from].apps.is_empty() { return None }
        (0..on.len()).find(|n| on[*n].pin.is_some() && on[*n].pin != on[from].pin && (seat(base, on, *n) - want).abs() < SLOT * 0.4)
    }
    /// The mouse stood still while it carried an icon.
    fn rested(&mut self) {
        unsafe { let _ = KillTimer(Some(self.control), TIMER_JOIN); }
        let Some((b, _)) = self.drag.as_ref().and_then(|d| self.find(d.island)) else { return };
        let (on, base) = (self.items(b), self.base());
        let Some(d) = self.drag.as_mut().filter(|d| d.moving && d.onto.is_none()) else { return };
        let Some(from) = on.iter().position(|i| i.id == d.id && i.pin.is_some()) else { return };
        let Some(n) = Self::beneath(&on, base, from, d.x) else { return };
        d.onto = on[n].pin.map(|p| (on[n].id, self.settings.apps[p].app.clone(), !on[n].apps.is_empty()));
        self.draw(b, Kind::Apps);
        self.draw(b, Kind::Pill);
    }
    /// Gives an icon the place of another.
    fn shift(&mut self, b: usize, on: &[Item], from: usize, to: usize) {
        let id = on[from].id;
        match (on[from].slot, on[to].slot, on[from].pin, on[to].pin) {
            _ if to == from => {}
            (_, _, Some(a), Some(b2)) if a != b2 => {
                let new = moved(&self.settings.apps, a, b2);
                let old = std::mem::replace(&mut self.settings.apps, new);
                // Past an app with many windows it may land further off than it was. Then it waits.
                let now = self.items(b).iter().position(|i| i.id == id).unwrap_or(from);
                if now.abs_diff(to) >= from.abs_diff(to) { self.settings.apps = old; }
            }
            (Slot::Win(_), Slot::Win(_), ..) => {
                // All windows of a group move along, past all windows of the other.
                let (mine, them) = (&on[from].windows, &on[to].windows);
                let (moved, mut rest): (Vec<_>, Vec<_>) = self.windows.drain(..).partition(|w| mine.contains(&w.hwnd));
                let at = if to > from { rest.iter().rposition(|w| them.contains(&w.hwnd)).map(|i| i + 1) } else { rest.iter().position(|w| them.contains(&w.hwnd)) }.unwrap_or(rest.len());
                rest.splice(at..at, moved);
                self.windows = rest;
            }
            _ => {}
        }
    }
    /// The button came up. True when that was a click and not the end of a drag.
    fn let_go(&mut self, h: HWND, l: LPARAM) -> bool {
        if self.put_down() { return false }
        if std::mem::take(&mut self.turning) { self.pressed = (HWND::default(), Hit::None); self.draw_all(Kind::Pill); return false }
        if let (Some(k), Some(t)) = (self.seek.take().and_then(|_| self.seek_at(h, l)), &mut self.track) {
            let ms = (k * t.length as f32) as u32;
            t.jump(ms); // the line stays where it was let go until the player answers
            let _ = self.send.send(Cmd::Seek(ms));
            self.pressed = (HWND::default(), Hit::None);
            self.draw_all(Kind::Pill);
            return false
        }
        let click = std::mem::replace(&mut self.pressed, (HWND::default(), Hit::None)) == (h, self.hit(h, l));
        let Some(d) = self.drag.take().filter(|d| d.moving) else { if let Some((b, k)) = self.find(h) { self.draw(b, k); } return click };
        self.held = None;
        unsafe { let _ = KillTimer(Some(self.control), TIMER_JOIN); }
        if let Some((b, _)) = self.find(h) {
            let (on, base) = (self.items(b), self.base());
            if let Some(from) = on.iter().position(|i| i.id == d.id).filter(|n| on[*n].pin.is_some()) {
                if let Some((_, with, _)) = &d.onto { let app = self.settings.apps[on[from].pin.unwrap_or(0)].app.clone(); self.put_with(&app, with); self.say(); return false }
                let far = |n: &usize| (seat(base, &on, *n) - d.x).abs();
                if let Some(to) = (0..on.len()).filter(|n| on[*n].pin.is_some()).min_by(|a, b| far(a).total_cmp(&far(b))) { self.shift(b, &on, from, to); }
            }
        }
        if d.id < 0 || self.settings.apps.iter().any(|p| self.windows.iter().any(|w| w.hwnd.0 as isize == d.id && spaces::same(&p.app, &w.app))) { self.saved(); }
        self.canvas.motion.window = h.0 as isize;
        self.canvas.motion.set(SEAT, d.id, d.x);
        if let Some((b, k)) = self.find(h) { self.draw(b, k); }
        false
    }
    fn click(&mut self, h: HWND, hit: Hit) {
        match hit {
            Hit::Start => self.toggle_search(),
            Hit::Desks => desks::view(),
            Hit::Tray(i) => if let Some(k) = self.kept.get(i) { k.0.left() },
            Hit::More => self.toggle_panel(h, panel::Page::Apps),
            Hit::Bin => search::run(&search::Action::Open("shell:RecycleBinFolder".into())),
            Hit::Language => self.toggle_panel(h, panel::Page::Languages),
            Hit::Status => self.toggle_panel(h, panel::Page::Main),
            Hit::Desktop => shell::toggle_desktop(),
            Hit::Number(i) if self.numbers.get(i).is_some_and(|n| n.id == pin_id("devices")) && self.next_device() => {}
            Hit::Number(i) if self.settings.bar.iter().find(|n| self.numbers.get(i).is_some_and(|o| o.id == pin_id(n))).cloned().is_some_and(|n| self.press_reading(&n)) => {}
            // The calendar of the board is all there is to say about the date.
            Hit::Number(i) if self.numbers.get(i).is_some_and(|n| n.id != pin_id("date")) => self.toggle_details(h, i),
            Hit::Clock | Hit::Number(_) => self.toggle_board(h),
            Hit::Row(Row::Todo(i)) => { if let Some(t) = self.settings.todos.get_mut(i) { t.done ^= true; self.saved(); self.say(); } }
            Hit::Row(Row::File(i)) => if let Some(p) = self.settings.stash.get(i).cloned() { if let Some(t) = stash::text(&p) { clip::copy(t); self.set_open(None); self.tell(words::t("Copied").into()) } else if stash::there(&p) { self.set_open(None); search::run(&search::Action::Open(p)) } else { self.unkeep(&p); self.tell(t("That file is gone").into()); } },
            Hit::Row(r) => self.use_row(h, r),
            Hit::Previous => { let _ = self.send.send(Cmd::Previous); }
            Hit::Toggle => { let _ = self.send.send(Cmd::Toggle); }
            Hit::Next => { let _ = self.send.send(Cmd::Next); }
            Hit::Shuffle => { let _ = self.send.send(Cmd::Shuffle); }
            Hit::Repeat => { let _ = self.send.send(Cmd::Repeat); }
            Hit::Seek | Hit::Loud => {} // press and let_go move them
            Hit::Hush => if let Some(p) = &mut self.player { p.muted = !p.muted; let _ = self.control_status.send(status::Cmd::Quiet(p.key, p.muted)); self.draw_all(Kind::Pill); },
            Hit::App(n) => {
                let Some(i) = self.find(h).and_then(|(b, _)| self.items(b).get(n).cloned()) else { return };
                let w = match i.slot {
                    Slot::Folder(_) => return self.open_folder(h, i.id),
                    Slot::Win(_) if i.windows.len() > 1 => return self.open_peek(), // which one?
                    Slot::Win(_) => i.windows[0],
                    Slot::Pin(_) => match self.windows.iter().find(|w| spaces::same(&w.app, &i.app)) {
                        Some(w) => w.hwnd, // open on another screen
                        None => return self.start(h, &i, false),
                    },
                };
                unsafe {
                    if w == self.active && !IsIconic(w).as_bool() { let _ = ShowWindowAsync(w, SW_MINIMIZE); return }
                }
                bring(w);
            }
            Hit::None => {
                if self.find(h).is_some_and(|f| f.1 == Kind::Pill && self.carded(f.0)) { return self.hush() }
                if self.told.is_some() {
                    if let Some(app) = self.reopen.take() { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } spaces::launch(&app, SW_SHOWNORMAL) }); self.hush(); }
                    return
                }
                if let (true, false, Some(f)) = (self.note.is_none(), self.rang, &self.film) { return f.stop() }
                if let Some(n) = self.note.take() { self.open_note(n); } else { self.rang = false; self.focus = self.focus && self.timer.is_some(); }
                self.say();
            }
        }
    }

    /// Starts an app, also when it is open already. Its icon hops while you wait.
    fn start(&mut self, h: HWND, i: &Item, admin: bool) {
        self.canvas.motion.window = h.0 as isize;
        self.canvas.motion.knock(JUMP, i.id, 150.);
        self.animate();
        let app = i.app.clone();
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } if admin { spaces::launch_as_admin(&app) } else { spaces::launch(&app, SW_SHOWNORMAL) } });
    }
    fn start_at(&mut self, h: HWND, hit: Hit, admin: bool) {
        let Hit::App(n) = hit else { return };
        if let Some(i) = self.find(h).and_then(|(b, _)| self.items(b).get(n).cloned()).filter(|i| i.apps.is_empty()) { self.close_peek(); self.start(h, &i, admin); }
    }
    /// What an icon stands for: its own window, or every window of a pinned app that is only open on another screen.
    fn windows_of(&self, i: &Item) -> Vec<shell::Window> {
        self.windows.iter().filter(|w| match i.slot { Slot::Win(_) => i.windows.contains(&w.hwnd), Slot::Pin(_) => spaces::same(&w.app, &i.app), Slot::Folder(_) => i.apps.iter().any(|a| spaces::same(&w.app, a)) }).cloned().collect()
    }

    /// The programs with a tray icon: what they are called, what the icon says, and whether it stays in the bar.
    fn programs(&self) -> Vec<(String, String, bool)> {
        let mut v: Vec<(String, String, bool)> = vec![];
        for i in self.tray.lock().unwrap().iter().filter(|i| i.shown()) { let p = i.program(); if !p.is_empty() && !v.iter().any(|o| o.0 == p) { v.push((p.clone(), i.tip.lines().next().unwrap_or("").into(), self.settings.tray.contains(&p))); } }
        v
    }

    // ---- Keyboard and screen readers ----
    /// Everything in an island that can be clicked, in order, with its name and its place in units.
    fn stops(&self, h: HWND) -> Vec<(Hit, String, Rect)> {
        let Some((b, kind)) = self.find(h) else { return vec![] };
        let side = self.bars[b].edge.side();
        let r = |a: f32, long: f32| if side { rect(0., a, HEIGHT, long) } else { rect(a, 0., long, HEIGHT) };
        match kind {
            Kind::Apps => {
                let ((on, extra), base, turn, edge, tall) = (self.shown(b), self.base(), self.bend(b, &self.items(b)), self.bars[b].edge, self.bars[b].tall);
                let place = |v: f32, up: bool, long: f32| { let far = up != matches!(edge, Edge::Bottom | Edge::Right); let deep = if tall && far { ROW } else { 0. }; if side { rect(deep, v, HEIGHT, long) } else { rect(v, deep, long, HEIGHT) } };
                let r = |v: f32, long: f32| { let (v, up) = folded(turn, v); place(v, up, long) };
                let mut v = vec![(Hit::Start, t("Start").to_string(), r(4., SLOT))];
                if self.settings.has("desktops") { v.push((Hit::Desks, f("Virtual desktops, {}", &[&(self.desks.names[self.desks.at])]), r(4. + SLOT, SLOT))); }
                for (n, i) in on.iter().enumerate() {
                    let name = match i.windows.len() { _ if !i.apps.is_empty() => f("Folder, {}{}", &[&(if let Slot::Folder(f) = i.slot { self.named(f).map_or(String::new(), |n| format!("{n}: ")) } else { String::new() }), &self.inside(&i.apps)]), 0 => f("{}, not open", &[&self.app_name(&i.app)]), 1 => format!("{}, {}", shell::title(i.windows[0]), self.app_name(&i.app)), w => f("{}, {} windows", &[&self.app_name(&i.app), &w]) };
                    v.push((Hit::App(n), name, r(seat(base, &on, n), i.wide())));
                }
                if extra > 0 { v.push((Hit::More, f("{} more apps", &[&extra]), r(seat(base, &on, on.len()), SLOT))); }
                if self.settings.has("bin") { v.push((Hit::Bin, self.binned(), if tall { place(turn, false, SLOT) } else { r(seat(base, &on, on.len()) + if extra > 0 { SLOT } else { 0. }, SLOT) })); }
                v
            }
            Kind::Pill => {
                let at = |id| self.canvas.motion.at_in(h.0 as isize, id, 0);
                let using = listen::says(&self.used);
                let state = |on, says: &'static str| if on { t(says) } else { "" }.to_string();
                let mut v = vec![(Hit::None, [self.message(b).0, using, state(self.microphone() && self.panel.status.mic == Some(true), "Microphone muted"), state(self.panel.awake.is_some(), "The PC stays awake")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  \u{2022}  "), rect(0., 0., at(WIDE), at(TALL).max(HEIGHT)))];
                if let (true, Some(t)) = (self.open == Some(h), &self.track) { v.extend(Self::buttons(t).into_iter().map(|(r, hit, _, name, _)| (hit, name.to_string(), r))); }
                if let (true, Some(p)) = (self.open == Some(h), &self.player) { v.push((Hit::Hush, format!("{}, {}", if p.muted { t("Unmute") } else { t("Mute") }, f("Volume of {}, {}%", &[&p.name, &((p.volume * 100.).round())])), Self::loud_row().0)); }
                v
            }
            Kind::Clock => {
                let (mut v, mut at) = (vec![], 0.);
                for (i, n) in self.numbers.iter().enumerate().take(self.bars[b].fit.numbers) { let long = self.spread(h, n); v.push((Hit::Number(i), format!("{} {}", n.show.text, n.show.more), r(at, long))); at += long; }
                let mut part = |hit, name: String, long: f32| { if long > 0. { v.push((hit, name, r(at, long))); at += long; } };
                for (i, k) in self.kept.iter().enumerate().take(self.icons_in(b)) { part(Hit::Tray(i), k.0.tip.lines().next().unwrap_or("").into(), KEPT + if i == 0 { 8. } else { 0. }); }
                part(Hit::Language, f("Keyboard language, {}", &[&self.language.0]), self.language_room(b));
                part(Hit::Status, t("Quick controls").into(), self.status_width());
                part(Hit::Clock, f("Board, {}, {}", &[&time(), &date()]), self.canvas.motion.at_in(h.0 as isize, WIDE, 0) - self.tray_room(b) - self.language_room(b) - self.status_width() - 8.);
                part(Hit::Desktop, t("Show desktop").into(), 8.);
                v
            }
        }
    }
    fn setup_parts(&self) -> Vec<access::Part> {
        let (mut w, s) = (RECT::default(), self.setup_bar().map_or(1., |b| b.scale));
        unsafe { let _ = GetWindowRect(self.setup.window, &mut w); }
        self.setup.parts(&self.settings).into_iter().map(|(_, name, r)| access::Part { name, at: pixels(w, s, rect(r.left + SHADE, r.top + SHADE, r.right - r.left, r.bottom - r.top)) }).collect()
    }
    fn on_desktop(&self, h: HWND, r: Rect) -> RECT {
        let (mut w, s) = (RECT::default(), self.find(h).map_or(1., |f| self.bars[f.0].scale));
        unsafe { let _ = GetWindowRect(h, &mut w); }
        pixels(w, s, rect(r.left + LIP, r.top + LIP, r.right - r.left, r.bottom - r.top))
    }
    /// Gives the keyboard to part `n` of an island.
    fn key_to(&mut self, h: HWND, n: usize) {
        let Some((hit, ..)) = self.stops(h).into_iter().nth(n) else { return };
        if let Some((b, _)) = self.find(h) { self.come(b); }
        let was = self.keyed.replace((h, n));
        if was.is_none_or(|w| w.0 != h) { focus(h); }
        self.hovered(h, hit);
        access::moved(h, n);
    }
    /// A key while the bar has the keyboard. Gives back what to open a menu for.
    fn key(&mut self, h: HWND, k: VIRTUAL_KEY) -> Option<(Hit, POINT)> {
        let (_, n) = self.keyed.filter(|k| k.0 == h)?;
        let (stops, all) = (self.stops(h), self.bars[self.find(h)?.0].islands);
        let islands: Vec<_> = self.layout(self.find(h)?.0).shown().into_iter().map(|p| all[p.0]).collect(); // as they stand
        let many = islands.len();
        let i = islands.iter().position(|x| *x == h)?;
        let last = |a: &Self, h| a.stops(h).len().saturating_sub(1);
        match k {
            VK_RIGHT | VK_DOWN => if n + 1 < stops.len() { self.key_to(h, n + 1) } else { self.key_to(islands[(i + 1) % many], 0) },
            VK_LEFT | VK_UP => if n > 0 { self.key_to(h, n - 1) } else { let to = islands[(i + many - 1) % many]; let n = last(self, to); self.key_to(to, n) },
            VK_TAB => self.key_to(islands[(i + if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { many - 1 } else { 1 }) % many], 0),
            VK_HOME => self.key_to(h, 0),
            VK_END => { let n = last(self, h); self.key_to(h, n) }
            VK_ESCAPE => { self.keyed = None; self.set_open(None); self.hovered(HWND::default(), Hit::None); if !self.active.is_invalid() { bring(self.active); } }
            VK_RETURN | VK_SPACE => self.use_stop(h, stops.get(n)?.0),
            VK_APPS | VK_F10 => { let r = self.on_desktop(h, stops.get(n)?.2); return Some((stops[n].0, POINT { x: r.left, y: r.top })) }
            _ => {}
        }
        None
    }
    fn use_stop(&mut self, h: HWND, hit: Hit) { if hit == Hit::None && self.quiet() { self.set_open(if self.open == Some(h) { None } else { Some(h) }); } else { self.click(h, hit); } }
    /// The Windows key together with another one. Windows would use these for its own taskbar, which is hidden.
    fn shortcut(&mut self, what: usize, c: usize) {
        if self.bars.is_empty() { return }
        // An app starts from its number also where the apps are left out. The rest needs its island, on this screen or on another.
        let b = match what { keys::PICK => Some(self.here()), keys::APPS => self.near(Kind::Apps), keys::NOTES => self.near(Kind::Pill), _ => self.near(Kind::Clock) };
        let Some(b) = b else { return };
        let islands = self.bars[b].islands;
        if what == keys::PICK { self.come(b); } else { self.call(b); } // a number goes straight to its window
        allow();
        match what {
            keys::PICK => {
                let (n, shift, control) = (c & 0xFF, c & keys::SHIFT != 0, c & keys::CONTROL != 0);
                let Some(i) = self.items(self.here()).get(n).cloned() else { return };
                if !i.apps.is_empty() { return self.click(islands[0], Hit::App(n)) }
                if shift { return self.start(islands[0], &i, control) }
                // Again and again goes through all its windows. The one used last comes first.
                let all = self.windows_of(&i);
                let mut by: Vec<HWND> = self.recent.iter().copied().filter(|r| all.iter().any(|w| w.hwnd == *r)).collect();
                by.extend(all.iter().map(|w| w.hwnd).filter(|w| !by.contains(w)).collect::<Vec<_>>());
                match by.len() { 0 | 1 => self.click(islands[0], Hit::App(n)), many if by[0] == self.active => bring(by[many - 1]), _ => bring(by[0]) }
            }
            keys::APPS => { let first = self.stops(islands[0]).iter().position(|s| matches!(s.0, Hit::App(_))).unwrap_or(0); match self.keyed { Some((h, _)) if h == islands[0] => { self.key(h, VK_RIGHT); } _ => self.key_to(islands[0], first) } }
            keys::CORNER => self.key_to(islands[2], 0),
            keys::CONTROLS => self.toggle_panel(islands[2], panel::Page::Main),
            keys::NOTES => if self.open == Some(islands[1]) { self.key(islands[1], VK_ESCAPE); } else { self.key_to(islands[1], 0); self.set_open(Some(islands[1])); self.day.list = true; self.draw_all(Kind::Pill); },
            _ => {}
        }
    }
    /// The shortcuts that open a menu: Win+X, and Win+Alt with a number.
    fn asks_menu(&self, what: usize, c: usize) -> Option<(HWND, Hit, POINT)> {
        let h = self.bars[self.near(Kind::Apps)?].islands[0];
        let hit = match what { keys::MENU => Hit::Start, keys::PICK if c & keys::ALT != 0 => Hit::App(c & 0xFF), _ => return None };
        let r = self.on_desktop(h, self.stops(h).into_iter().find(|s| s.0 == hit)?.2);
        Some((h, hit, POINT { x: r.left, y: r.top }))
    }

    // ---- Previews ----
    /// The icon under the mouse, when there is a window to show for it.
    fn peekable(&self) -> Option<(HWND, isize)> {
        let (h, Hit::App(n)) = self.hover else { return None };
        if self.drag.as_ref().is_some_and(|d| d.moving) { return None }
        let i = self.items(self.find(h)?.0).get(n)?.clone();
        (!self.windows_of(&i).is_empty()).then_some((h, i.id))
    }
    /// They wait a moment before they come, move along at once, and stay while the mouse is on its way to them.
    fn plan_peek(&mut self) {
        let over = self.peekable();
        unsafe {
            let _ = KillTimer(Some(self.control), TIMER_PEEK);
            let _ = KillTimer(Some(self.control), TIMER_UNPEEK);
            match (over, self.peeking) {
                (Some(_), None) => { SetTimer(Some(self.control), TIMER_PEEK, 420, None); }
                (Some(o), Some(p)) if o != p => self.open_peek(),
                (None, Some(_)) => { SetTimer(Some(self.control), TIMER_UNPEEK, 260, None); }
                _ => {}
            }
        }
    }
    fn open_peek(&mut self) {
        unsafe { let _ = KillTimer(Some(self.control), TIMER_PEEK); }
        let busy = self.panel.open.is_some() || self.board.open.is_some() || self.searching.is_some() || self.switcher.open;
        self.peeking = self.peekable().filter(|_| !busy);
        self.peek_again();
    }
    /// Shows the windows as they are now.
    fn peek_again(&mut self) {
        let Some((h, id)) = self.peeking else { return self.close_peek() };
        let item = self.find(h).filter(|f| !self.bars[f.0].covered).and_then(|(b, _)| self.items(b).into_iter().find(|i| i.id == id));
        let windows = item.map(|i| self.windows_of(&i)).unwrap_or_default();
        if windows.is_empty() { return self.close_peek() }
        if self.peek.open && self.peek.shown == windows { return }
        self.peek.show(windows);
        self.draw_peek(true);
    }
    fn close_peek(&mut self) {
        unsafe { let _ = KillTimer(Some(self.control), TIMER_PEEK); let _ = KillTimer(Some(self.control), TIMER_UNPEEK); }
        self.peeking = None;
        if !self.peek.open { return }
        unsafe { let _ = ShowWindow(self.peek.window, SW_HIDE); }
        self.peek.close();
        self.canvas.motion.forget(self.peek.window.0 as isize);
    }
    fn draw_peek(&mut self, linked: bool) {
        let Some((b, n)) = self.peeking.and_then(|(h, id)| { let b = self.find(h)?.0; let (v, base) = (self.shown(b).0, self.base()); let n = v.iter().position(|i| i.id == id)?; Some((b, folded(self.bend(b, &self.items(b)), seat(base, &v, n)).0)) }) else { return };
        let (s, area, pal) = (self.bars[b].scale, self.bars[b].area, self.bars[b].palette);
        let (w, h) = ((area.right - area.left) as f32 / s, (area.bottom - area.top) as f32 / s);
        if linked { if self.bars[b].edge.side() { self.peek.layout(0., h - GAP * 2.) } else { self.peek.layout(w - GAP * 2., h * 0.7) } }
        let g = self.peek.grid;
        self.canvas.motion.window = self.peek.window.0 as isize;
        let side = self.bars[b].edge.side();
        let v = self.canvas.motion.to(SEAT, 0, (self.begins(b)[0] + n + SLOT / 2. - if side { g.h } else { g.w } / 2.).clamp(GAP, (if side { h - g.h } else { w - g.w } - GAP).max(GAP)), GLIDE);
        // They rise out of the bar.
        let up = self.canvas.motion.from(LIFT, 0, 14., 0., GLIDE);
        let (r, out) = (self.float(b, g.w, g.h, v), self.bars[b].edge.out());
        let (x, y) = (r.left + out.0 * up, r.top + out.1 * up);
        for i in 0..self.peek.shown.len() { let key = self.peek.shown[i].app.clone(); self.load_icon(key, s); }
        let (p, icons) = (&self.peek, &self.icons);
        if let Err(e) = self.canvas.paint(p.window, pixels(area, s, rect(x, y, g.w, g.h)), 0., s, |c| p.draw(c, pal, icons)) { eprintln!("previews: {e}"); }
        if linked { self.peek.link(s); }
    }
    fn close_window(&mut self, h: HWND) { if !shell::close(h) { self.tell(t("Windows does not let me close that one").into()); } }

    /// Offers an app whose last window closed. One that only hides beside the clock keeps its window.
    fn offer(&mut self) {
        unsafe { let _ = KillTimer(Some(self.control), TIMER_SHUT); }
        let there = |app: &str| !matches!(std::path::Path::new(app.split_once('|').map_or("", |a| a.1)).try_exists(), Ok(false)); // an uninstaller removes itself
        let Some((_, app)) = std::mem::take(&mut self.shut).into_iter().rev().find(|(h, app)| !unsafe { IsWindow(Some(*h)).as_bool() } && !self.windows.iter().any(|w| spaces::same(&w.app, app)) && there(app)) else { return };
        if self.note.is_some() || self.rang { return } // as in mention
        self.tell_with(f("{} closed  \u{2022}  Click to reopen", &[&self.app_name(&app)]), "\u{E7A7}");
        self.reopen = Some(app);
        self.arm_note(5_000);
    }

    // ---- The open pill ----
    fn use_row(&mut self, h: HWND, row: Row) {
        match row {
            Row::Timer(m) => self.start_timer(Duration::from_secs(m as u64 * 60)),
            Row::Stop => self.stop_timer(),
            Row::Focus => self.start_focus(Duration::from_secs(FOCUS)),
            Row::Mic => self.toggle_microphone(),
            Row::Notes => self.day.list ^= true,
            Row::Layouts => { self.set_open(None); if self.searching.is_none() { self.toggle_search(); } self.search.ask(&words::begin("workspace ")); return self.draw_search() }
            Row::WeekDay(d) => { self.day.day = d; let e = self.board_data.lock().unwrap(); self.day.next(e.events(), calendar::now()); }
            Row::Add => { self.day.typing.get_or_insert_default(); focus(h); }
            Row::Note(i) => {
                let Some(n) = (self.notes.len() - 1).checked_sub(i) else { return };
                if self.notes[n].code.is_some() || self.notes[n].window != 0 || !self.notes[n].app.is_empty() { self.set_open(None); self.open_note(n); }
            }
            Row::Dismiss(i) => if let Some(n) = self.notes.len().checked_sub(i + 1) { let id = self.notes[n].id; if id != 0 { notes::dismiss(Some(id)); } self.drop_note(n); }
            Row::Clear => { self.notes.clear(); self.note = None; notes::dismiss(None); }
            _ => {}
        }
        self.draw_all(Kind::Pill);
    }
    /// A key while the line in the open pill has the keyboard.
    fn typed(&mut self, c: u16) {
        let Some(t) = &mut self.day.typing else { return };
        match c {
            27 => { self.set_open(None); if !self.active.is_invalid() { bring(self.active); } return }
            13 => {
                let (t, now) = (std::mem::take(t).trim().to_string(), calendar::now());
                if t.is_empty() { return }
                // "todo pay rent 9am" is a to-do with a time, and without the word it is an event.
                let own = search::after(&t, "todo").filter(|t| !t.is_empty());
                match ask::event(own.unwrap_or(&t), now) {
                    Some((title, mut at, all_day)) => {
                        // Without a day of its own it belongs to the day that is picked.
                        if self.day.day != now.div_euclid(calendar::DAY) && matches!(at.div_euclid(calendar::DAY) - now.div_euclid(calendar::DAY), 0 | 1) && !all_day { at = self.day.day * calendar::DAY + at.rem_euclid(calendar::DAY); }
                        if own.is_some() { self.settings.todos.push(store::Todo { text: title, done: false, due: Some((at, all_day)) }); self.saved(); } else { self.add_event(title, at, all_day); }
                    }
                    None => { self.settings.todos.push(store::Todo { text: own.unwrap_or(&t).into(), ..Default::default() }); self.saved(); }
                }
                self.day.left(&self.settings);
            }
            _ => search::type_in(t, c),
        }
        self.draw_all(Kind::Pill);
    }
    fn add_event(&mut self, title: String, at: i64, all_day: bool) {
        // Old ones go here, so the file never grows for ever.
        self.settings.events.retain(|e| e.at > calendar::now() - 60 * calendar::DAY);
        self.settings.events.push(store::Typed { title, at, all_day });
        self.saved();
    }

    // ---- Pinned apps and kept files ----
    fn toggle_pin(&mut self, app: &str) {
        let apps = &mut self.settings.apps;
        let n = apps.len();
        apps.retain(|p| !spaces::same(&p.app, app));
        let gone = apps.len() < n;
        let name = spaces::name(app);
        if !gone { apps.push(store::Pin { app: app.into(), name: name.clone(), folder: 0 }); }
        self.saved();
        self.refresh();
        self.tell(if gone { f("Unpinned {}", &[&name]) } else { f("Pinned {}", &[&name]) });
    }
    /// Puts an app in the folder of a pinned one, or makes a folder of the two.
    fn put_with(&mut self, app: &str, with: &str) {
        let apps = &mut self.settings.apps;
        let Some(to) = apps.iter().position(|p| p.app == with) else { return };
        let old = folder(apps, to);
        let f = old.unwrap_or_else(|| apps.iter().map(|p| p.folder).max().unwrap_or(0) + 1);
        apps[to].folder = f;
        // It goes behind the others, so the folder is where they were.
        let mut pin = match apps.iter().position(|p| spaces::same(&p.app, app)) { Some(p) => apps.remove(p), None => store::Pin { app: app.into(), name: spaces::name(app), folder: 0 } };
        pin.folder = f;
        let at = apps.iter().rposition(|p| p.folder == f).map_or(apps.len(), |p| p + 1);
        apps.insert(at, pin);
        if old.is_none() { self.settings.folders.retain(|n| n.0 != f); } // the name of an older one with this number
        self.saved();
        self.refresh();
    }
    /// Takes these out of their folder. They stay pinned, next to it.
    fn part(&mut self, out: &[String]) {
        for p in self.settings.apps.iter_mut().filter(|p| out.contains(&p.app)) { p.folder = 0; }
        self.saved();
        self.refresh();
    }
    fn dropping(&mut self, on: bool) { if self.drop_here != on { self.drop_here = on; self.set_open(None); self.say(); } }
    /// Files are held over the Recycle Bin, or not any more.
    fn binning(&mut self, apps: HWND, on: bool) { if self.binning != on { self.binning = on; if on { self.hovered(apps, Hit::Bin) } else { self.hovered(HWND::default(), Hit::None) } } }
    fn keep(&mut self, files: Vec<String>) {
        let Some(first) = files.first() else { return };
        let said = if files.len() == 1 { f("Kept {}", &[&stash::name(first)]) } else { f("Kept {} files", &[&files.len()]) };
        let s = &mut self.settings.stash;
        s.retain(|p| !files.contains(p));
        s.splice(0..0, files);
        s.truncate(stash::MOST);
        self.saved();
        self.tell(said);
    }
    fn unkeep(&mut self, path: &str) { self.settings.stash.retain(|p| p != path); self.icons.remove(&format!("|{path}")); self.saved(); self.say(); }
    /// The pinned apps and folders that an app can share a folder with, each by one of its apps, and what they are called.
    fn partners(&self, app: &str) -> Vec<(String, String)> {
        let pins = &self.settings.apps;
        let first = |p: usize| folder(pins, p).is_none_or(|f| pins.iter().position(|o| o.folder == f) == Some(p));
        (0..pins.len()).filter(|p| first(*p) && !spaces::same(&pins[*p].app, app)).map(|p| (pins[p].app.clone(), folder(pins, p).map_or(pins[p].name.clone(), |f| self.called(f)))).collect()
    }
    /// What the right-click menu is about.
    fn under(&self, h: HWND, hit: Hit) -> Under {
        match (hit, self.find(h)) {
            (Hit::Start, _) => Under::Start,
            (Hit::Bin, _) => Under::Bin(self.bin.0 > 0),
            (Hit::Desks, _) => Under::Desks(self.desks.clone()),
            (Hit::App(n), Some((b, _))) => self.items(b).get(n).map_or(Under::Nothing, |i| if i.apps.is_empty() { Under::App(i.clone(), self.windows_of(i).iter().map(|w| w.hwnd).collect()) } else { Under::Folder(if let Slot::Folder(f) = i.slot { f } else { 0 }, i.apps.clone()) }),
            (Hit::Row(Row::Note(i) | Row::Dismiss(i)), _) => self.sender(i),
            // The message that the pill shows now.
            (Hit::None, Some((_, Kind::Pill))) if self.open != Some(h) => self.note.map_or(Under::Nothing, |i| self.sender(i)),
            (Hit::Row(Row::File(i)), _) => self.settings.stash.get(i).map_or(Under::Nothing, |p| Under::File(p.clone())),
            _ => Under::Nothing,
        }
    }

    // ---- Messages ----
    /// The app behind a message, when Windows named one. Our own messages have none, and neither have those of a coding agent.
    fn sender(&self, i: usize) -> Under { self.notes.get(i).filter(|n| n.id != 0 && !n.app.is_empty()).map_or(Under::Nothing, |n| Under::Note(n.app.clone(), self.user(&n.app))) }
    fn silent(&self, app: &str) -> bool { self.settings.silent.iter().any(|s| s.app.eq_ignore_ascii_case(app) && (s.until == 0 || s.until > calendar::now())) }
    /// Its messages go to the list without a word, for this many minutes, or for good with 0.
    fn silence(&mut self, app: String, name: String, minutes: i64) {
        let until = if minutes == 0 { 0 } else { calendar::now() + minutes };
        match self.settings.silent.iter_mut().find(|s| s.app.eq_ignore_ascii_case(&app)) { Some(s) => s.until = until, None => { let was = notes::still(&app); self.settings.silent.push(store::Silent { app, name: name.clone(), until, was }); } }
        self.saved();
        self.tell_with(if until == 0 { f("{} is silent now", &[&name]) } else { f("{} is silent until {}", &[&name, &clock::at(until.rem_euclid(calendar::DAY))]) }, "\u{E7ED}");
        self.draw_setup_open();
    }
    /// Lets these apps speak again.
    fn unsilence(&mut self, which: impl Fn(&store::Silent) -> bool) {
        let (go, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.settings.silent).into_iter().partition(which);
        self.settings.silent = stay;
        if go.is_empty() { return }
        for s in &go { notes::speak(&s.app, &s.was); }
        self.saved();
        self.draw_setup_open();
    }
    fn draw_setup_open(&mut self) { if self.setup.open.is_some() { self.draw_setup(); } }
    /// A short answer to something you just did.
    fn tell(&mut self, s: String) { self.tell_with(s, "\u{E73E}"); }
    fn tell_with(&mut self, s: String, sign: &'static str) { self.come_all(); self.note = None; self.card = None; self.reopen = None; self.told = Some((s, sign)); self.arm_note(1800); self.say(); }
    /// What a device says about itself. Earbuds show themselves too.
    fn present(&mut self, d: &blue::Device) {
        self.tell_with(d.says(), d.sign);
        if d.sign == "\u{E7F6}" && model::buds(&d.name) { self.put_card(card::Card::new(d.name.clone(), d.battery, d.each)); self.arm_note(5_000); } else { self.arm_note(3_000); }
    }
    fn put_card(&mut self, c: card::Card) {
        self.card = Some(c);
        for b in &self.bars { self.canvas.motion.window = b.islands[1].0 as isize; card::start(&mut self.canvas.motion); }
        if self.canvas.motion.on { unsafe { SetTimer(Some(self.control), TIMER_CARD, 33, None); } }
        self.say();
    }
    /// The next of the devices that tell their battery, for a click on the smallest one in the bar.
    fn next_device(&mut self) -> bool {
        let all: Vec<_> = self.panel.status.paired.charged().into_iter().cloned().collect();
        if all.is_empty() { return false }
        if self.told.is_none() { self.shown_device = 0; }
        self.present(&all[self.shown_device % all.len()]);
        self.shown_device += 1;
        true
    }
    /// Nothing more to say.
    fn hush(&mut self) { unsafe { let _ = KillTimer(Some(self.control), TIMER_NOTE); } self.note = None; self.note_until = None; self.told = None; self.say(); }
    /// Something changed that nobody asked the bar for. A message or a login code that is being read stays.
    fn mention(&mut self, s: String, sign: &'static str) { if self.note.is_none() && !self.rang { self.tell_with(s, sign); } }
    fn arm_note(&self, ms: u32) { unsafe { SetTimer(Some(self.control), TIMER_NOTE, ms, None); } }
    fn show_note(&mut self, i: usize) {
        self.come_all();
        self.note = Some(i);
        self.told = None;
        self.card = None;
        let code = self.notes[i].code.is_some();
        self.note_until = code.then(|| Instant::now() + Duration::from_secs_f32(CODE));
        self.arm_note(if code { 1000 } else { 7_000 });
        if self.settings.skin.arrive != skin::Arrive::Light { self.signal(None); }
        let n = &self.notes[i];
        if n.buds { let c = card::Card::new(n.title.clone(), n.battery, n.each); return self.put_card(c) }
        self.say();
    }
    /// Goes to the app that sent it. Windows does not tell which message inside the app it was about.
    fn open_note(&mut self, n: usize) {
        let Some(note) = self.notes.get(n).cloned() else { return };
        if let Some(c) = note.code { search::run(&search::Action::Copy(c)); return self.tell(t("Copied").into()) }
        if note.app == update::SENDER { self.drop_note(n); return self.update() }
        if note.app == update::NEWS { self.drop_note(n); return search::run(&search::Action::Open(update::page(update::VERSION))) }
        let app = format!("{}|", note.app);
        if note.window != 0 { bring(HWND(note.window as _)) }
        else if !note.app.is_empty() {
            let open = |h: &HWND| self.windows.iter().any(|w| w.hwnd == *h && w.app.starts_with(&app));
            match self.recent.iter().copied().find(open).or_else(|| self.windows.iter().map(|w| w.hwnd).find(open)) {
                Some(w) => bring(w),
                None => { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } spaces::launch(&app, SW_SHOWNORMAL) }); }
            }
            notes::dismiss(Some(note.id));
            self.drop_note(n);
        }
    }
    fn update(&mut self) {
        let Some(o) = update::NEW.lock().unwrap().clone() else { return };
        if !update::installed() { return search::run(&search::Action::Open(update::PAGE.into())) }
        self.tell(f("Getting Gumdrop {}", &[&o.version]));
        update::install(o, self.control, MSG_UPDATE);
    }
    /// Nobody would miss the bar for a few seconds, and nothing that only it remembers is lost.
    fn free(&self) -> bool {
        self.timer.is_none() && self.panel.awake.is_none() && !self.rang && !pad::shown() && (shell::locked() || usage::away() && self.playing().is_none() && self.used.is_empty() && !self.bars.iter().any(|b| b.covered))
    }
    /// Once a minute.
    fn update_alone(&mut self) {
        if self.settings.tried == update::VERSION && !shell::locked() && !usage::away() && !self.bars.iter().any(|b| b.covered) {
            self.settings.tried.clear();
            self.settings.save();
            self.inbox.lock().unwrap().push(Note { title: f("Gumdrop {} is installed", &[&update::VERSION]), body: update::news().into(), sign: "\u{E896}", app: update::NEWS.into(), ..Default::default() });
            self.receive();
        }
        if self.settings.has(update::ALONE) && !self.settings.has(update::OFF) && update::installed() && self.free() { update::install_due(&self.settings.tried, self.control, MSG_UPDATE); }
    }
    /// The new version is there. It is written down first, because setup ends this program.
    fn replace(&mut self) {
        let Some(o) = update::NEW.lock().unwrap().clone() else { return };
        self.settings.tried = o.version;
        self.settings.save();
        if let Err(e) = update::launch() { eprintln!("update: {e}"); self.tell(t("The update did not arrive").into()); }
    }
    fn drop_note(&mut self, n: usize) {
        self.notes.remove(n);
        self.note = match self.note { Some(i) if i == n => None, Some(i) if i > n => Some(i - 1), o => o };
    }
    fn receive(&mut self) {
        // What Windows dropped goes here too, but not from under someone who is reading it.
        for id in notes::GONE.lock().unwrap().drain(..).collect::<Vec<_>>() {
            if let Some(n) = self.notes.iter().position(|n| n.id == id && id != 0) { if self.note == Some(n) { self.notes[n].id = 0; } else { self.drop_note(n); } }
        }
        if self.open.is_some() { self.draw_all(Kind::Pill); }
        let new: Vec<Note> = self.inbox.lock().unwrap().drain(..).collect();
        for n in new {
            // A login code stays up while ordinary messages wait in the history.
            let busy = self.note.and_then(|i| self.notes.get(i)).is_some_and(|c| c.code.is_some()) && n.code.is_none();
            self.notes.push(n);
            if self.notes.len() > KEEP { self.notes.remove(0); self.note = self.note.and_then(|i| i.checked_sub(1)); }
            // While you focus, messages wait. A login code is something you asked for, and our own signs are not messages.
            let n = &self.notes[self.notes.len() - 1];
            if n.old { continue }
            if n.code.is_none() && n.sign.is_empty() {
                if self.silent(&n.app) { continue }
                if self.focus && !self.rang { self.held_back += 1; continue }
                if self.settings.has("quiet") { continue }
            }
            if !busy { self.show_note(self.notes.len() - 1); }
        }
    }
    /// The wheel on the pill sets how loud the song is, and goes back through what you missed when there is none.
    fn scroll(&mut self, h: HWND, back: bool) {
        if self.playing().is_some() && self.note.is_none() {
            // Closed, it does not know yet how loud the player is now.
            if self.open != Some(h) { if self.quiet() { self.set_open(Some(h)); } return }
            let Some(v) = self.player.as_ref().map(|p| p.volume) else { return };
            return self.set_player(((v * 50.).round() + if back { 1. } else { -1. }).clamp(0., 50.) / 50.)
        }
        let Some(last) = self.notes.len().checked_sub(1) else { return };
        self.set_open(None);
        self.show_note(match self.note { None => last, Some(i) if back => i.saturating_sub(1), Some(i) => (i + 1).min(last) });
    }

    // ---- Quick controls ----
    /// The wheel on the signs next to the clock, in steps of two like Windows takes them.
    fn louder(&mut self, up: bool) {
        let Some(now) = self.panel.status.volume else { return };
        let v = ((now * 50.).round() + if up { 1. } else { -1. }).clamp(0., 50.) / 50.;
        self.use_panel(panel::Hit::Volume(v));
        self.draw_all(Kind::Clock);
        self.tell_with(f("Volume {}%", &[&((v * 100.).round())]), panel::speaker(&self.panel.status));
    }
    /// The volume keys come here while the pill can show what they do. Windows never sees them then, so it does not show a box of its own.
    fn take_volume(&self) { keys::VOLUME.store(self.panel.status.volume.is_some() && self.bars.iter().any(|b| !b.covered), SeqCst); }
    fn glyphs(&self) -> Vec<&'static str> {
        let s = &self.panel.status;
        let mut v = vec![panel::net_glyph(s.net), panel::speaker(s)];
        if let Some((p, plugged)) = status::battery() {
            const LEVELS: [[&str; 11]; 2] = [["\u{EBA0}", "\u{EBA1}", "\u{EBA2}", "\u{EBA3}", "\u{EBA4}", "\u{EBA5}", "\u{EBA6}", "\u{EBA7}", "\u{EBA8}", "\u{EBA9}", "\u{EBAA}"],
                ["\u{EBAB}", "\u{EBAC}", "\u{EBAD}", "\u{EBAE}", "\u{EBAF}", "\u{EBB0}", "\u{EBB1}", "\u{EBB2}", "\u{EBB3}", "\u{EBB4}", "\u{EBB5}"]];
            v.push(LEVELS[plugged as usize][(p as usize + 5) / 10]);
        }
        v
    }
    /// Not every device says when its battery changed, so they are asked now and then.
    fn read_devices(&self) { if calendar::now() % 5 == 0 && self.settings.bar.iter().any(|b| b == "brightness") { for b in &self.bars { let _ = self.control_status.send(status::Cmd::ReadBrightness(b.monitor.0 as isize)); } }
        if calendar::now() % 5 == 0 && self.settings.bar.iter().any(|b| b == "devices") { let _ = self.control_status.send(status::Cmd::Blue(blue::News::Changed)); } }
    /// The readings kept next to the clock. True when one changed.
    fn read_numbers(&mut self) -> bool {
        let f = Font { size: 12., ..TEXT };
        let shown: Vec<(isize, board::Brief)> = { let d = self.board_data.lock().unwrap(); self.settings.bar.iter().filter_map(|n| Some((pin_id(n), match n.as_str() {
            "date" => board::Brief { sign: "\u{E787}", text: clock::short_date(), more: words::f("Week {}", &[&calendar::week(calendar::now().div_euclid(calendar::DAY))]), ..Default::default() },
            "screen time" => { let u = self.usage.as_ref()?; board::Brief { sign: "\u{E916}", text: usage::long(u.day(0)), more: u.apps().first().map_or(t("Screen time").into(), |a| self.app_name(&a.0)), ..Default::default() } }
            "battery" => { let (p, plugged) = status::battery()?; board::Brief { sign: "\u{EBA7}", text: format!("{p}%"), more: if plugged { t("Plugged in") } else { t("On battery") }.into(), ..Default::default() } }
            "world clock" => {
                let z = self.settings.clocks.first()?;
                let (h, m, day) = calendar::time_in(z)?;
                board::Brief { sign: "\u{E774}", text: clock::at((h * 60 + m) as i64), more: format!("{}{}", board::city(z), match day { 0 => "", d if d > 0 => t(", tomorrow"), _ => t(", yesterday") }), ..Default::default() }
            }
            // The one that is empty first. The others are under the mouse, and a click shows them.
            "devices" => match self.panel.status.paired.charged()[..] { [] => board::Brief { sign: "\u{E702}", text: "\u{2014}".into(), more: t("No connected device tells its battery").into(), ..Default::default() }, ref all => board::Brief { sign: all[0].sign, text: format!("{}%", all[0].battery.unwrap_or(0)), more: all.iter().take(3).map(|d| format!("{} {}%", d.name, d.battery.unwrap_or(0))).collect::<Vec<_>>().join("  \u{2022}  "), ..Default::default() } },
            "to-dos" => { let mut left = self.settings.todos.iter().filter(|t| !t.done); let first = left.next(); board::Brief { sign: "\u{E73A}", text: (first.is_some() as usize + left.count()).to_string(), more: first.map_or(t("All done").into(), |t| t.text.chars().take(40).collect()), ..Default::default() } }
            "breaks" => board::Brief { sign: panel::CUP, text: self.to_break(), widest: "60 min", more: t("until a break").into(), ..Default::default() },
            n => match self.reading(n) { Some(b) => b, None => d.brief(n)? },
        }))).filter(|n| !n.1.text.is_empty() || !n.1.sign.is_empty()).collect() };
        let new: Vec<Number> = shown.into_iter().map(|(id, show)| {
            let lead = if show.part.is_some() { 24. } else if !show.past.is_empty() { board::PAST as f32 * 3.5 + 6. } else if show.sign.is_empty() { 0. } else if show.text.is_empty() { 16. } else { 22. };
            Number { id, lead, text: self.canvas.width(&show.text, f).max(self.canvas.width(show.widest, f)), more: self.canvas.width(&show.more, f), show }
        }).collect();
        if new == self.numbers { return false }
        for n in self.numbers.iter().filter(|n| !new.iter().any(|o| o.id == n.id)) { self.canvas.motion.drop_item(n.id); }
        self.numbers = new;
        true
    }
    /// How much room one takes now, with the gap after it, and all of them together.
    fn spread(&self, h: HWND, n: &Number) -> f32 { let w = self.canvas.motion.at_in(h.0 as isize, SPREAD, n.id).max(0.); w + GAP * (w / if self.find(h).is_some_and(|f| self.bars[f.0].edge.side()) { HEIGHT } else { n.width() }).min(1.) }
    /// The tray icons that stay in the bar, read again after any of them changed.
    fn read_kept(&mut self) {
        let all: Vec<tray::Icon> = if self.settings.tray.is_empty() { vec![] } else { self.tray.lock().unwrap().iter().filter(|i| i.shown()).cloned().collect() };
        self.kept = all.into_iter().filter(|i| self.settings.tray.contains(&i.program())).filter_map(|i| { let b = self.canvas.bitmap(i.image.as_ref()?).ok()?; Some((i, b)) }).collect();
        self.draw_all(Kind::Clock);
    }
    fn icons_in(&self, b: usize) -> usize { self.kept.len().min(self.bars[b].fit.icons) }
    fn tray_room(&self, b: usize) -> f32 { match self.icons_in(b) { 0 => 0., n => n as f32 * KEPT + 8. } }
    /// Whether a reading can show the rest of it beside itself.
    fn grows(&self, b: usize, n: &Number) -> bool { n.more + 8. <= self.bars[b].fit.spare }
    fn language_room(&self, b: usize) -> f32 { if self.bars[b].fit.language { self.language_wide(b) } else { 0. } }
    fn language_wide(&self, b: usize) -> f32 { if self.bars[b].edge.side() && self.language.1 > 0. { 28. } else { self.language.1 } }
    fn lead(&self, h: HWND) -> f32 { self.numbers.iter().map(|n| self.spread(h, n)).sum() }
    fn status_width(&self) -> f32 { 14. + self.glyphs().len() as f32 * 24. }
    /// A window that comes to the front, or is asked for another language, needs a moment to take it on.
    fn arm_language(&self) { unsafe { SetTimer(Some(self.control), TIMER_LANGUAGE, 200, None); } }
    fn read_language(&mut self) {
        let (ids, now) = (lang::ids(), lang::now().unwrap_or(self.panel.language));
        let p = &mut self.panel;
        if now == p.language && p.languages.iter().map(|l| l.id).eq(ids.iter().copied()) { return }
        (p.language, p.languages) = (now, ids.into_iter().map(lang::describe).collect());
        let label = lang::label(&p.languages, now);
        let wide = if label.is_empty() { 0. } else { self.canvas.width(&label, Font { size: 12., ..TEXT }) + 20. };
        self.language = (label, wide);
        self.draw_all(Kind::Clock);
        self.draw_panel();
    }
    fn toggle_panel(&mut self, h: HWND, page: panel::Page) {
        if self.panel.open.is_some() { if page == panel::Page::Main || page == self.panel.page { self.close_panel() } else { self.panel_page(page) } return }
        let Some((b, _)) = self.find(h) else { return };
        self.close_search();
        self.panel.front = unsafe { GetForegroundWindow() };
        self.panel.go(page);
        self.panel.open = Some(b);
        self.panel.monitor = self.bars[b].monitor.0 as isize;
        let _ = self.control_status.send(status::Cmd::ReadBrightness(self.panel.monitor));
        self.panel.icons = self.shown_icons();
        self.fill_more();
        let (from, ht) = (self.panel_from(), self.panel.height());
        self.arrive(self.panel.window, from, 0.30, self.panel.pieces(ht), self.bars[b].palette, App::draw_panel);
    }
    /// The apps in a folder, listed above it. A second click closes the list.
    fn open_folder(&mut self, h: HWND, id: isize) {
        let was = self.panel.folder;
        if self.panel.open.is_some() { self.close_panel(); if was == id { return } }
        self.panel.folder = id;
        self.panel.title = self.settings.apps.iter().map(|p| p.folder).find(|f| *f > 0 && pin_id(&format!("folder {f}")) == id).and_then(|f| self.named(f)).cloned().unwrap_or(t("Folder").into());
        self.toggle_panel(h, panel::Page::Apps);
    }
    fn shown_icons(&self) -> Vec<tray::Icon> { let n = self.panel.open.filter(|b| *b < self.bars.len()).map_or(self.kept.len(), |b| self.icons_in(b)); self.tray.lock().unwrap().iter().filter(|i| i.shown() && !self.kept[..n].iter().any(|k| (k.0.owner, k.0.id) == (i.owner, i.id))).cloned().collect() }
    fn panel_size(&self) -> (f32, f32) { (panel::WIDTH, self.panel.height()) }
    /// A place for a window next to the bar, that starts `v` along the edge if there is room.
    fn float(&self, b: usize, w: f32, h: f32, v: f32) -> Rect {
        let (a, s) = (self.bars[b].area, self.bars[b].scale);
        let (across, down, off) = ((a.right - a.left) as f32 / s, (a.bottom - a.top) as f32 / s, HEIGHT + GAP * 3.);
        let within = |long: f32, room: f32| v.clamp(GAP, (room - long - GAP).max(GAP));
        // Clear of a second row, but only where that is.
        let (from, long) = if self.bars[b].edge.side() { (within(h, down), h) } else { (within(w, across), w) };
        let apps = self.begins(b)[0];
        let off = off + if self.bars[b].tall && from < apps + self.bars[b].long[0] + GAP && from + long + GAP > apps { ROW } else { 0. };
        match self.bars[b].edge { Edge::Bottom => rect(within(w, across), down - off - h, w, h), Edge::Top => rect(within(w, across), off, w, h), Edge::Left => rect(off, within(h, down), w, h), Edge::Right => rect(across - off - w, within(h, down), w, h) }
    }
    /// The point of a window from which it grows: at the bar, next to what was clicked. `near` is how far that is from the end of the window.
    fn root(&self, b: usize, (w, h): (f32, f32), near: f32) -> (f32, f32) { match self.bars[b].edge { Edge::Bottom => (w - near, h), Edge::Top => (w - near, 0.), Edge::Left => (0., h - near), Edge::Right => (w, h - near) } }
    /// Where a window that is `long` starts when it ends together with the clock, and how far its root moves when there is no room for that.
    fn by_clock(&self, b: usize, long: f32) -> (f32, f32) { let v = self.begins(b)[2] + self.bars[b].long[1] - long; (v, (GAP - v).max(0.)) }
    /// The panel grows out of what was clicked: the count at the end of the apps, or the island on the right.
    fn panel_from(&self) -> (f32, f32) {
        let (w, h) = self.panel_size();
        let b = self.panel.open.unwrap_or(0);
        let long = if self.bars[b].edge.side() { h } else { w };
        self.root(b, (w, h), if self.panel.page == panel::Page::Apps { long / 2. } else { 60. + self.by_clock(b, long).1 })
    }
    /// The windows and closed apps behind the count.
    fn fill_more(&mut self) {
        let Some(b) = self.panel.open.filter(|b| *b < self.bars.len() && self.panel.page == panel::Page::Apps) else { return };
        let (all, s) = (self.items(b), self.bars[b].scale);
        let mut v = vec![];
        let shown = if self.panel.folder == 0 { &all[self.shown(b).0.len()..] } else { all.iter().find(|i| i.id == self.panel.folder).map_or(&[][..], std::slice::from_ref) };
        // A folder is a row for each window and closed app in it.
        let rows: Vec<Item> = shown.iter().flat_map(|i| if i.apps.is_empty() { vec![i.clone()] } else {
            i.apps.iter().map(|a| Item { id: pin_id(a), app: a.clone(), windows: self.windows.iter().filter(|w| spaces::same(&w.app, a)).map(|w| w.hwnd).collect(), ..i.clone() }).collect()
        }).collect();
        for i in &rows {
            self.load_icon(i.app.clone(), s);
            let (name, picture) = (self.app_name(&i.app), self.icons.get(&i.app).cloned().flatten());
            let one = |id, window, title, note| panel::More { id, window, app: i.app.clone(), name: title, note, on: window == self.active && !window.is_invalid(), picture: picture.clone() };
            if i.windows.is_empty() { v.push(one(i.id, HWND::default(), name.clone(), t("Closed").into())); }
            for w in &i.windows { v.push(one(w.0 as isize, *w, shell::title(*w), name.clone())); }
        }
        self.panel.more = v;
    }
    /// The icons of the apps in the mixer.
    fn fill_faces(&mut self) {
        let Some(s) = self.panel.open.and_then(|b| self.bars.get(b)).filter(|_| self.panel.page == panel::Page::Outputs).map(|b| b.scale) else { return };
        let all: Vec<_> = self.panel.status.voices.iter().filter(|v| !v.app.is_empty()).map(|v| (v.key, v.app.clone())).collect();
        for (key, app) in all { self.load_icon(app.clone(), s); if let Some(Some(b)) = self.icons.get(&app) { self.panel.faces.insert(key, b.clone()); } }
    }
    fn close_panel(&mut self) {
        if self.panel.open.is_none() { return }
        let from = self.panel_from();
        self.leave(self.panel.window, from, App::draw_panel);
        self.panel_looks(panel::Page::Main);
        self.panel.close();
    }
    /// Networks, devices and apps with sound are only looked for while their page is open.
    fn panel_looks(&self, next: panel::Page) {
        for (page, look) in [(panel::Page::Networks, status::Cmd::Look as fn(bool) -> status::Cmd), (panel::Page::Devices, status::Cmd::LookBlue), (panel::Page::Outputs, status::Cmd::Voices)] {
            if (next == page) != (self.panel.page == page) && !(page == panel::Page::Outputs && self.open.is_some() && self.track.is_some()) { let _ = self.control_status.send(look(next == page)); }
        }
    }
    fn panel_page(&mut self, p: panel::Page) {
        self.panel_looks(p);
        self.panel.go(p);
        self.draw_panel();
    }
    fn panel_back(&mut self) {
        if self.panel.ask.is_some() { self.panel.ask(None); self.draw_panel(); } else if !matches!(self.panel.page, panel::Page::Main | panel::Page::Apps) { self.panel_page(panel::Page::Main); } else { self.close_panel(); }
    }
    fn panel_typed(&mut self, c: u16) {
        if self.panel.ask.is_none() { return }
        if c == 13 { return self.use_panel(panel::Hit::Join) }
        search::type_in(&mut self.panel.typed, c);
        self.panel.typed = self.panel.typed.chars().take(64).collect();
        self.draw_panel();
    }
    /// A click on a row of a list.
    fn use_line(&mut self, i: usize) {
        let p = &mut self.panel;
        let settings = |a: &mut App, page: &str| { a.close_panel(); search::run(&search::Action::Open(format!("ms-settings:{page}"))) };
        if p.page == panel::Page::Outputs {
            if let Some(o) = p.status.outputs.get(i).filter(|o| !o.on) { let _ = self.control_status.send(status::Cmd::Output(o.id.clone())); }
            return
        }
        if p.page == panel::Page::Apps {
            let Some((w, app)) = p.more.get(i).map(|m| (m.window, m.app.clone())) else { return };
            self.close_panel();
            if w.is_invalid() { std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } spaces::launch(&app, SW_SHOWNORMAL) }); } else { bring(w); }
            return
        }
        if p.page == panel::Page::Languages {
            let (id, front) = (p.languages.get(i).map(|l| l.id), p.front);
            self.close_panel();
            if let Some(id) = id { lang::switch(id, front); self.arm_language(); }
            return
        }
        if p.page == panel::Page::Devices {
            if p.status.bluetooth != Some(true) { return }
            let Some(d) = p.status.paired.all.get(i).cloned() else { return settings(self, "bluetooth") }; // the last row
            if !d.sound || p.status.paired.busy.is_some() { return }
            let to = !d.on;
            (p.status.paired.busy, p.status.paired.failed) = (Some((d.id.clone(), to)), None);
            let _ = self.control_status.send(status::Cmd::Connect(d, to));
            return self.draw_panel()
        }
        if p.status.wifi != Some(true) { return }
        if p.status.near.blocked { return settings(self, "privacy-location") }
        let Some(n) = p.status.near.all.get(i).cloned() else { return };
        let is = |o: &Option<String>| o.as_ref() == Some(&n.name);
        if n.on || is(&p.status.near.joining) { return }
        if n.profile.is_some() && is(&p.status.near.failed) || n.profile.is_none() && n.lock == wifi::Lock::Other { return settings(self, "network-wifi") }
        if n.profile.is_none() && n.lock == wifi::Lock::Password { let again = is(&p.ask); p.ask((!again).then_some(n.name)); return self.draw_panel() }
        p.ask(None);
        self.join(n, String::new());
    }
    fn join(&mut self, n: wifi::Network, key: String) {
        (self.panel.status.near.joining, self.panel.status.near.failed) = (Some(n.name.clone()), None);
        let _ = self.control_status.send(status::Cmd::Join(n, key));
        self.draw_panel();
    }
    fn voice(&mut self, key: isize) -> Option<&mut mixer::Voice> { self.panel.status.voices.iter_mut().find(|v| v.key == key) }
    fn draw_panel(&mut self) {
        if self.busy(self.panel.window) { return }
        let Some(b) = self.panel.open.and_then(|i| self.bars.get(i)) else { return };
        let (s, area, pal) = (b.scale, b.area, b.palette);
        self.panel.icons = self.shown_icons();
        self.fill_more();
        self.fill_faces();
        self.panel.load(&self.canvas);
        self.canvas.motion.window = self.panel.window.0 as isize;
        let ht = self.canvas.motion.to(panel::TALL, 0, self.panel.height(), FOLD);
        let b = self.panel.open.unwrap_or(0);
        let long = if self.bars[b].edge.side() { ht } else { panel::WIDTH };
        let x = if self.panel.page == panel::Page::Apps { let (v, base) = (self.shown(b).0, self.base()); let n = v.iter().position(|i| i.id == self.panel.folder).unwrap_or(v.len()); self.begins(b)[0] + folded(self.bend(b, &self.items(b)), seat(base, &v, n)).0 + SLOT / 2. - long / 2. } else { self.by_clock(b, long).0 };
        let at = pixels(area, s, self.float(b, panel::WIDTH, ht, x));
        let p = &self.panel;
        if let Err(e) = self.canvas.paint(p.window, at, SHADE, s, |c| p.draw(c, pal, ht)) { eprintln!("panel: {e}"); }
    }
    fn status_changed(&mut self) {
        let old = std::mem::replace(&mut self.panel.status, self.status.lock().unwrap().clone());
        if let Some(d) = blue::news(&old.paired, &self.panel.status.paired).filter(|_| self.panel.open.is_none()).cloned() { if !d.on { self.mention(d.says(), d.sign); } else if self.note.is_none() && !self.rang { self.present(&d); } }
        self.read_numbers();
        let s = &self.panel.status;
        let heard = s.volume.map(|v| (s.outputs.iter().find(|o| o.on).map(|o| o.id.clone()).unwrap_or_default(), (v * 100.).round() as i32, s.muted));
        // Another device has its own volume, which nobody changed. With the quick controls open the slider tells.
        let changed = matches!((&self.heard, &heard), (Some(a), Some(b)) if a.0 == b.0 && a != b) && self.panel.open.is_none();
        self.heard = heard;
        if let (true, Some((_, v, muted))) = (changed, &self.heard) { self.mention(if *muted { t("Muted").into() } else { f("Volume {}%", &[&v]) }, panel::speaker(&self.panel.status)); }
        if (old.mic, old.hushed) != (self.panel.status.mic, self.panel.status.hushed) { self.say(); }
        self.find_player();
        self.take_volume();
        self.meter = None; // the speakers may be others now
        self.arm_sound();
        self.draw_all(Kind::Clock);
        self.draw_panel();
    }
    /// A press or drag on the panel. Sliders follow the mouse at once and Windows catches up.
    fn use_panel(&mut self, hit: panel::Hit) {
        use status::Cmd::*;
        let m = self.panel.monitor;
        let c = match hit {
            panel::Hit::Volume(v) => { self.panel.status.volume = Some(v); self.panel.status.muted = v <= 0.; Volume(v) }
            panel::Hit::Brightness(v) => { self.panel.status.brightness.insert(m, v); Brightness(m, v) }
            panel::Hit::Mute => Mute,
            // The one that is on turns it off, and so does the rest of the tile.
            panel::Hit::Awake(i) => {
                let now = self.panel.awake;
                return self.keep_awake(match i { 0 if now.is_some() => None, 1 if matches!(now, Some(Some(_))) => None, 2 if now == Some(None) => None, 1 => Some(60), _ => Some(0) })
            }
            panel::Hit::Dark => return self.darken(!self.panel.dark),
            panel::Hit::Level(k, v) => { if let Some(a) = self.voice(k) { (a.volume, a.muted) = (v, v <= 0.); } Level(k, v) }
            panel::Hit::Quiet(k) => { let Some(a) = self.voice(k) else { return }; a.muted = !a.muted; Quiet(k, a.muted) }
            panel::Hit::Bluetooth => return self.panel_page(panel::Page::Devices),
            panel::Hit::Saver => {
                let now = self.panel.status.saver.unwrap_or(0);
                // Off goes back to the level it had before, or to 20% when we did not turn it on.
                let to = if now < 100 { self.settings.saver = now; 100 } else if self.settings.saver > 0 { std::mem::take(&mut self.settings.saver) } else { 20 };
                self.saved();
                self.panel.status.saver = Some(to);
                Saver(to)
            }
            panel::Hit::Network if self.panel.status.wifi.is_some() => return self.panel_page(panel::Page::Networks),
            panel::Hit::Outputs => return self.panel_page(panel::Page::Outputs),
            panel::Hit::Page(i) => { self.close_panel(); return search::run(&search::Action::Open(panel::PAGES[i].2.into())) }
            panel::Hit::Back => return self.panel_back(),
            panel::Hit::Switch => if self.panel.page == panel::Page::Devices { Bluetooth } else { Wifi },
            panel::Hit::Line(i) => return self.use_line(i),
            panel::Hit::Close(i) => { if let Some(w) = self.panel.more.get(i).map(|m| m.window) { self.close_window(w); } return }
            panel::Hit::Reveal => { self.panel.shown = !self.panel.shown; return self.draw_panel() }
            panel::Hit::Join => {
                let key = self.panel.typed.clone();
                let n = self.panel.ask.as_ref().and_then(|a| self.panel.status.near.all.iter().find(|n| n.name == *a && n.lock == wifi::Lock::Password)).cloned();
                if let (Some(n), true) = (n, wifi::good_key(&key)) { self.panel.ask(None); self.join(n, key); }
                return
            }
            panel::Hit::Network => { self.close_panel(); return search::run(&search::Action::Open("ms-settings:network-status".into())) }
            _ => return,
        };
        let _ = self.control_status.send(c);
        self.draw_panel();
    }

    fn darken(&mut self, dark: bool) { look::darken(dark); self.panel.dark = dark; if self.read_numbers() { self.draw_all(Kind::Clock); } self.draw_panel(); }
    /// Keeps the PC from sleeping for this many minutes, with 0 until you turn it off. The screen may still go dark.
    fn keep_awake(&mut self, minutes: Option<i64>) {
        use windows::Win32::System::Power::*;
        self.panel.awake = minutes.map(|m| (m > 0).then(|| calendar::now() + m));
        unsafe {
            // It ends with this thread too, so the PC never stays awake without the bar.
            SetThreadExecutionState(if minutes.is_some() { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
            match minutes { Some(m) if m > 0 => { SetTimer(Some(self.control), TIMER_AWAKE, m as u32 * 60_000, None); } _ => { let _ = KillTimer(Some(self.control), TIMER_AWAKE); } }
        }
        self.say();
        self.draw_panel();
    }

    // ---- Board ----
    fn toggle_board(&mut self, h: HWND) {
        // From one reading it goes on to the whole board.
        if self.board.open.is_some() { let one = self.board.one.is_some(); self.close_board(); if !one { return } }
        let Some((b, _)) = self.find(h) else { return };
        self.open_board(b);
    }
    /// Opens what is known about the reading with this place, right above it, or closes that again.
    fn toggle_details(&mut self, h: HWND, i: usize) {
        let (Some((b, _)), Some(name)) = (self.find(h), self.settings.bar.iter().find(|n| self.numbers.get(i).is_some_and(|o| o.id == pin_id(n))).cloned()) else { return };
        let Some(r) = self.stops(h).into_iter().find(|s| s.0 == Hit::Number(i)).map(|s| self.on_desktop(h, s.2)) else { return };
        let same = self.board.open == Some(b) && self.board.one.as_ref().is_some_and(|d| d.name == name);
        self.close_board();
        if same { return }
        let (a, s) = (self.bars[b].area, self.bars[b].scale);
        self.board.spot = if self.bars[b].edge.side() { (r.top + r.bottom) / 2 - a.top } else { (r.left + r.right) / 2 - a.left } as f32 / s;
        self.board.one = Some(details::Details { name, ..Default::default() });
        self.open_board(b);
    }
    /// What the card of a reading says now. The board keeps most of it, and the rest is only known here.
    fn details(&self, name: &str) -> details::Details {
        use details::Row;
        let d = self.board.data.details(name);
        let more = |n: &str| self.numbers.iter().find(|o| o.id == pin_id(n)).map_or((String::new(), String::new()), |o| (o.show.text.clone(), o.show.more.clone()));
        match name {
            "screen time" => {
                let Some(u) = &self.usage else { return d };
                let (days, today) = ((0..7).rev().map(|n| u.day(n)).collect::<Vec<_>>(), calendar::now().div_euclid(calendar::DAY));
                let most = days.iter().copied().max().unwrap_or(0).max(1) as f32;
                details::Details { big: usage::long(u.day(0)), past: days.iter().map(|s| *s as f32 / most).collect(), under: (0..7).rev().map(|n| words::short_day(calendar::weekday(today - n) as usize)).collect(), rows: u.apps().iter().take(6).map(|(a, s)| Row::new(self.app_name(a), usage::long(*s))).collect(), ..d }
            }
            "battery" => {
                let Some((p, plugged)) = status::battery() else { return d };
                let left = status::lasts().filter(|_| !plugged).map(|s| Row::new(t("Time left"), usage::long(s)));
                details::Details { big: format!("{p}%"), note: more(name).1, part: Some(p as f32 / 100.), rows: left.into_iter().chain([Row::new(t("Battery saver"), if status::saving() { t("On") } else { t("Off") })]).collect(), ..d }
            }
            "world clock" => details::Details { rows: self.settings.clocks.iter().filter_map(|z| { let (h, m, day) = calendar::time_in(z)?; Some(Row::new(board::city(z), format!("{}{}", clock::at((h * 60 + m) as i64), match day { 0 => "", d if d > 0 => " +1", _ => " \u{2212}1" }))) }).collect(), ..d },
            "to-dos" => {
                let all = &self.settings.todos;
                let rows = all.iter().enumerate().take(board::TODOS).map(|(i, o)| Row { todo: Some((i, o.done)), ..Row::new(o.text.clone(), o.due.filter(|_| !o.done).map_or(String::new(), |(at, all_day)| ask::due(at, all_day, calendar::now()).0)) }).collect();
                let note = if all.is_empty() { t("Search \u{201C}todo buy milk\u{201D} to add one").into() } else if all.len() > board::TODOS { f("{} more", &[&(all.len() - board::TODOS)]) } else { String::new() };
                details::Details { note, rows, ..d }
            }
            "devices" => {
                let rows: Vec<_> = self.panel.status.paired.charged().into_iter().map(|b| details::Row { note: airpods::says(&b.each), part: b.battery.map(|b| b as f32 / 100.), ..details::Row::new(b.name.clone(), format!("{}%", b.battery.unwrap_or(0))) }).collect();
                let (big, note) = if rows.is_empty() { more(name) } else { Default::default() };
                details::Details { big, note, rows, ..d }
            }
            "breaks" => details::Details { big: self.to_break(), note: t("Three minutes away from the PC count as a break").into(), rows: EVERY.iter().map(|m| Row { act: Some(details::Act::Breaks(*m)), ..Row::new(f("Every {} minutes", &[m]), if *m == self.every() { t("On") } else { "" }) }).collect(), ..d },
            _ => self.card(name, d),
        }
    }
    fn every(&self) -> u32 { if self.settings.breaks == 0 { EVERY[2] } else { self.settings.breaks } }
    fn to_break(&self) -> String { f("{} min", &[&self.every().saturating_sub(self.worked.0)]) }
    /// Once a minute. Time away from the PC, or a PC that slept, is a break already.
    fn count_work(&mut self) {
        let slept = std::mem::replace(&mut self.worked.1, Instant::now()).elapsed() > Duration::from_secs(300);
        if slept || usage::away() || shell::locked() || !self.settings.bar.iter().any(|b| b == "breaks") { self.worked.0 = 0; return }
        self.worked.0 += 1;
        // Not in the middle of a game, a film or a focus. It waits until that is over.
        if self.worked.0 < self.every() || self.focus || self.bars.iter().all(|b| b.covered) { return }
        self.worked.0 = 0;
        self.inbox.lock().unwrap().push(Note { title: t("Time for a break").into(), body: t("Look away from the screen and move a little").into(), sign: panel::CUP, ..Default::default() });
        self.receive();
    }
    fn open_board(&mut self, b: usize) {
        self.close_search();
        self.close_panel();
        self.board.open = Some(b);
        self.board.today();
        let _ = self.feed.send(board::Cmd::Open(self.board.one.as_ref().map(|d| d.name.clone())));
        self.fill_board();
        self.arrive(self.board.window, self.board_from(b), 0.34, self.board.pieces(&self.settings), self.bars[b].palette, App::draw_board);
    }
    /// The board takes a copy of what is known now.
    fn fill_board(&mut self) {
        self.board.data = self.board_data.lock().unwrap().clone();
        if let Some(n) = self.board.one.as_ref().map(|d| d.name.clone()) { self.board.one = Some(self.details(&n)); }
    }
    fn board_from(&self, b: usize) -> (f32, f32) {
        let (w, ht) = (self.board.width(), self.board.height(&self.settings));
        let long = if self.bars[b].edge.side() { ht } else { w };
        if self.board.one.is_none() { return self.root(b, (w, ht), 40. + self.by_clock(b, long).1) }
        let r = self.float(b, w, ht, self.board.spot - long / 2.);
        self.root(b, (w, ht), if self.bars[b].edge.side() { r.bottom } else { r.right } - self.board.spot)
    }
    fn close_board(&mut self) {
        if self.board.open.is_none() { return }
        let from = self.board_from(self.board.open.unwrap_or(0));
        self.leave(self.board.window, from, App::draw_board);
        self.board.open = None;
        self.board.one = None;
        self.board.shot = None;
        self.board.hover = board::Hit::None;
        let _ = self.feed.send(board::Cmd::Close);
    }
    /// A board with many cards is drawn smaller, so all of it is on the screen.
    fn board_scale(&self, b: &Bar) -> f32 { b.scale.min(((b.area.bottom - b.area.top) as f32 - (HEIGHT + GAP * 4. + if b.tall { ROW } else { 0. }) * b.scale) / self.board.height(&self.settings)) }
    fn draw_board(&mut self) {
        if self.busy(self.board.window) || self.board.open.is_none() { return }
        self.fill_board();
        self.board.left = self.timer.map(|t| self.left(t));
        self.board.counting = self.counting();
        let Some(b) = self.board.open.and_then(|i| self.bars.get(i)) else { return };
        let (s, area, pal) = (b.scale, b.area, b.palette);
        let (w, ht) = (self.board.width(), self.board.height(&self.settings));
        let k = self.board_scale(b) / s;
        let i = self.board.open.unwrap_or(0);
        let long = if self.bars[i].edge.side() { ht } else { w } * k;
        let at = pixels(area, s, self.float(i, w * k, ht * k, if self.board.one.is_some() { self.board.spot - long / 2. } else { self.by_clock(i, long).0 }));
        self.board.at = at;
        let (p, set) = (&self.board, &self.settings);
        if let Err(e) = self.canvas.paint(p.window, at, SHADE, s * k, |c| p.draw(c, set, pal, ht, None)) { eprintln!("board: {e}"); }
        self.board.moving.clear();
        self.board.shot = if self.canvas.motion.awake_in(self.board.window.0 as isize) { self.canvas.shot().ok() } else { None };
    }
    /// A frame of something small moving on the board. Only those cards are drawn; the rest is a picture.
    fn move_board(&mut self, what: &[u32]) {
        self.board.touch(what);
        if self.board.one.is_some() || self.board.shot.is_none() || !self.canvas.motion.awake_in(self.board.window.0 as isize) { return self.draw_board() }
        let Some(b) = self.board.open.and_then(|i| self.bars.get(i)) else { return };
        let (s, pal, ht) = (self.board_scale(b), b.palette, self.board.height(&self.settings));
        let (p, set, r, e) = (&self.board, &self.settings, self.board.at, (SHADE * s).round() / s);
        let r = self.canvas.paint(p.window, r, SHADE, s, |c| {
            let Some(shot) = &p.shot else { return Ok(()) };
            c.piece(shot, rect(-e, -e, board::WIDTH + e * 2., ht + e * 2.), e, s);
            p.draw(c, set, pal, ht, Some(&p.moving))
        });
        if let Err(e) = r { eprintln!("board: {e}"); }
    }
    fn use_board(&mut self, hit: board::Hit, right: bool) {
        use board::Hit::*;
        match hit {
            Todo(i) if right => { self.settings.todos.remove(i); self.saved(); }
            Clock(i) if right => { self.settings.clocks.remove(i); self.saved(); }
            Event(i) if right => { self.settings.events.remove(i); self.saved(); }
            Line(i) if right => { let Some(Some(a)) = self.board.one.as_ref().and_then(|d| d.rows.get(i)).map(|r| r.act.clone()) else { return }; match a { details::Act::Countdown(n) => { self.settings.countdowns.remove(n); } details::Act::Habit(n) => { self.settings.habits.remove(n); } _ => return } self.saved(); }
            _ if right => return,
            Todo(i) => { self.settings.todos[i].done ^= true; self.saved(); }
            Keep(p) => { let Some(n) = self.board.name(p) else { return }; self.toggle_number(n) }
            Month(n) => self.board.month(n),
            Day(d) => self.board.day = d,
            Timer(m) => self.start_timer(Duration::from_secs(m as u64 * 60)),
            StopTimer => self.stop_timer(),
            Line(i) => { if let Some(a) = self.board.one.as_ref().and_then(|d| d.rows.get(i)?.act.clone()) { self.use_act(a); } return }
            Alerts => { self.close_board(); return press(&[VK_LWIN, VK_N]) }
            _ => return,
        }
        self.draw_board();
    }
    /// Shows a card in the bar, or takes it out.
    fn toggle_number(&mut self, name: String) {
        let b = &mut self.settings.bar;
        let more = !b.contains(&name);
        if let Some(i) = b.iter().position(|n| *n == name) { b.remove(i); } else { b.push(name); if b.len() > NUMBERS { b.remove(0); } }
        if b.last().is_some_and(|n| n == "screen time") && !self.settings.has("time") { self.choose(10); }
        let b = &self.settings.bar;
        if b.iter().any(|n| n == "world clock") && self.settings.clocks.is_empty() { self.tell(t("Search \u{201C}clock London\u{201D} to pick a place").into()); }
        if more && self.settings.city.is_empty() && self.settings.bar.last().is_some_and(|n| board::SKY.contains(&n.as_str())) { self.tell(t("Search \u{201C}weather Rome\u{201D} to pick a place").into()); }
        self.saved();
        self.read_bin();
        if more && self.bars.get(self.here()).is_some_and(|b| !b.covered && !self.settings.layout_on(&b.name).off[2] && self.numbers.len() > b.fit.numbers) { self.tell(t("Not everything fits in the bar on this screen").into()); }
    }
    fn saved(&mut self) {
        self.settings.save();
        let _ = self.feed.send(board::Cmd::Settings(self.settings.clone()));
        if self.read_numbers() { self.draw_all(Kind::Clock); }
    }

    // ---- Settings ----
    /// Puts the look on everything that is on the screen.
    fn restyle(&mut self) {
        self.canvas.look = self.settings.look.on(self.system);
        for b in &mut self.bars { b.palette = self.settings.look.wear(b.wall, self.system); }
        self.hang();
        for k in [Kind::Apps, Kind::Pill, Kind::Clock] { self.draw_all(k); }
        self.draw_setup();
        self.animate();
    }
    /// Reads your picture for the pill again when it is another one, or when the words on it changed between white and black.
    fn hang(&mut self) {
        let name = &self.settings.skin.picture;
        let pale = self.bars.first().is_some_and(|b| look::ink(look::dress(b.palette, &self.settings.skin).back) != WHITE);
        let blur = self.settings.skin.blur;
        if self.worn == (name.clone(), pale, blur) { return }
        self.worn = (name.clone(), pale, blur);
        let held = self.setup.slide == Some(setup::Slide::Blur); // then only one frame changes with the slider, and the rest follow when it is let go
        self.reel.clear();
        let _ = unsafe { KillTimer(Some(self.control), TIMER_REEL) };
        if !held && name.to_lowercase().ends_with(".gif") {
            // Its first frame shows at once below, the others take a moment to read.
            let (to, path, worn, wound) = (self.control.0 as usize, HSTRING::from(store::home().join("images").join(name).as_path()), self.worn.clone(), self.wound.clone());
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let Ok(mut v) = image::moving(&path, 320) else { return };
                for (i, _) in &mut v { skin::soften(&mut i.bgra, i.w as usize, blur); }
                let veil = skin::veil(v.iter().map(|f| &f.0.bgra[..]), worn.1);
                for (i, _) in &mut v { skin::dim(&mut i.bgra, veil, worn.1); *i = image::Image { w: i.w + 2, h: i.h + 2, bgra: skin::framed(&i.bgra, i.w as usize) }; }
                wound.lock().unwrap().push((worn, v));
                let _ = PostMessageW(Some(HWND(to as _)), MSG_REEL, WPARAM(0), LPARAM(0));
            });
        }
        self.picture = if name.is_empty() { None } else {
            let raw = self.raw.take().filter(|r| r.0 == *name).map(|r| r.1).map_or_else(|| image::from_file(&HSTRING::from(store::home().join("images").join(name).as_path()), 320), Ok);
            raw.and_then(|mut i| {
                if held { self.raw = Some((name.clone(), i.clone())); }
                let solid = i.bgra.chunks_exact(4).filter(|p| p[3] < 250).count() * 50 < (i.w * i.h) as usize;
                skin::soften(&mut i.bgra, i.w as usize, blur);
                let veil = skin::veil([&i.bgra[..]], pale);
                skin::dim(&mut i.bgra, veil, pale);
                self.canvas.bitmap(&image::Image { w: i.w + 2, h: i.h + 2, bgra: skin::framed(&i.bgra, i.w as usize) }).map(|b| (b, solid))
            }).ok()
        };
    }
    fn take_reel(&mut self) {
        let wound = std::mem::take(&mut *self.wound.lock().unwrap());
        for (worn, v) in wound {
            if worn == self.worn { self.reel = v.into_iter().map(|(i, ms)| (Rc::new(i), ms)).collect(); (self.turn, self.shown) = (0, 0); self.next_frame(); }
        }
    }
    /// Shows the next frame of a moving picture. It stands still while nobody can see the pill, while the screens are off, and while Windows saves energy or does not want things to move.
    fn next_frame(&mut self) {
        if self.reel.is_empty() || self.picture.is_none() { unsafe { let _ = KillTimer(Some(self.control), TIMER_REEL); } return }
        let mut wait = 1000;
        if self.canvas.motion.on && self.bars.iter().any(|b| !b.covered && !b.away) && !status::saving() && !DARK.load(SeqCst) {
            self.shown = self.turn;
            let frame = self.reel[self.turn].0.clone();
            (self.turn, wait) = image::after(&self.reel.iter().map(|f| f.1).collect::<Vec<_>>(), self.turn);
            let motif = (self.phase, if self.playing().is_some() { self.beat } else { 0. });
            for b in 0..self.bars.len() {
                let h = self.bars[b].islands[1];
                // Anything that moves draws the whole pill anyway, with this frame in it. One that is still coming back is not solid yet, so it cannot be shown without that.
                if self.bars[b].covered || self.bars[b].away || self.canvas.motion.at_in(h.0 as isize, AWAY, 0) > 0. { continue }
                if !self.canvas.next(h, &frame, self.sound, motif) && !self.canvas.motion.awake_but(h.0 as isize, LIGHT) { self.draw(b, Kind::Pill); }
            }
        }
        unsafe { SetTimer(Some(self.control), TIMER_REEL, wait, None); }
    }
    /// Windows' own window for choosing a file, which would hold up the bar if it did not have its own thread.
    fn ask_file(&self, what: Ask) {
        let (owner, to, picked) = (self.setup.window.0 as usize, self.control.0 as usize, self.picked.clone());
        let (set, others) = (self.settings.clone(), other_screens());
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let ask = || -> Result<std::path::PathBuf> {
                let (kind, ends) = match what { Ask::Copy | Ask::Restore => (h("Settings of Gumdrop"), w!("*.zip")), Ask::Share | Ask::Look => (h("Looks of Gumdrop"), w!("*.gumdrop")), _ => (h("Pictures"), w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.webp;*.ico")) };
                let d: IFileDialog = if matches!(what, Ask::Copy | Ask::Share) { CoCreateInstance::<_, IFileSaveDialog>(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?.cast()? } else { CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?.cast()? };
                d.SetFileTypes(&[Common::COMDLG_FILTERSPEC { pszName: PCWSTR(kind.as_ptr()), pszSpec: ends }])?;
                if what == Ask::Copy { d.SetDefaultExtension(w!("zip"))?; d.SetFileName(w!("Gumdrop.zip"))?; }
                if what == Ask::Share { d.SetDefaultExtension(w!("gumdrop"))?; d.SetFileName(&h("My look"))?; }
                d.Show((!matches!(what, Ask::Icon(_))).then_some(HWND(owner as _)))?;
                let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = p.to_string().unwrap_or_default().into();
                CoTaskMemFree(Some(p.0 as _));
                Ok(path)
            };
            if let Ok(p) = ask() {
                let read = match what { Ask::Copy => store::backup(&p).map(|_| None), Ask::Restore => store::restore(&p).map(Some), Ask::Share => store::share(&set, &others, &p).map(|_| None), Ask::Look => store::open_look(&p).map(Some), _ => Ok(None) };
                *picked.lock().unwrap() = Some((what, p, read)); let _ = PostMessageW(Some(HWND(to as _)), MSG_PICTURE, WPARAM(0), LPARAM(0)); }
        });
    }
    /// Uses the file that was chosen. A picture is copied, so the pill still has it when the file is moved.
    fn take_file(&mut self) {
        let Some((what, from, read)) = self.picked.lock().unwrap().take() else { return };
        match (&what, read) {
            (Ask::Copy | Ask::Restore, Err(e)) => { eprintln!("copy: {e}"); return self.tell(t(if what == Ask::Copy { "The copy could not be saved" } else { "That is not a copy of the settings" }).into()) }
            (Ask::Share | Ask::Look, Err(e)) => { eprintln!("look: {e}"); return self.tell(t(if what == Ask::Share { "The look could not be saved" } else { "That is not a look of Gumdrop" }).into()) }
            (Ask::Look, Ok(Some(new))) => return self.wear_look(new),
            (Ask::Copy | Ask::Share, _) => return self.tell(f("Saved {}", &[&stash::name(&from.to_string_lossy())])),
            (Ask::Restore, Ok(Some(new))) => return self.wear(new),
            _ => {}
        }
        if image::from_file(&HSTRING::from(from.as_path()), 32).is_err() { return self.tell(t("That picture can\u{2019}t be read").into()) }
        match store::keep_picture(&from) {
            Ok(name) if matches!(what, Ask::Icon(_)) => if let Ask::Icon(app) = what { self.wear_icon(&app, Some(name)) },
            Ok(name) => { self.settings.skin.picture = name; self.saved(); self.restyle(); }
            Err(e) => { eprintln!("picture: {e}"); self.tell(t("That picture can\u{2019}t be copied").into()) }
        }
    }
    /// Gives an app a picture of yours for its icon, or its own back.
    fn wear_icon(&mut self, app: &str, picture: Option<String>) {
        self.settings.faces.retain(|f| !spaces::same(&f.0, app));
        self.settings.faces.extend(picture.map(|p| (app.to_string(), p)));
        self.saved();
        self.icons.clear();
        self.draw_all(Kind::Apps);
    }
    /// Opens a look from a file, off this thread because it can hold a big picture.
    fn read_look(&self, p: std::path::PathBuf) {
        let (to, picked) = (self.control.0 as usize, self.picked.clone());
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let read = store::open_look(&p).map(Some);
            *picked.lock().unwrap() = Some((Ask::Look, p, read)); let _ = PostMessageW(Some(HWND(to as _)), MSG_PICTURE, WPARAM(0), LPARAM(0));
        });
    }
    /// The look from before is kept, and going back to it keeps this one, so nothing is lost.
    fn wear_look(&mut self, new: store::Settings) {
        let others = other_screens();
        if let Err(e) = store::share(&self.settings, &others, &store::undo()) { eprintln!("look: {e}"); return self.tell(t("The look could not be saved").into()) }
        self.setup.undo = true;
        self.settings.wear_look(new, &others);
        self.edge = self.settings.edge;
        self.saved();
        let _ = self.build();
        self.restyle();
        self.read_numbers();
        self.tell(t("New look  \u{2022}  The settings can undo it").into());
    }
    fn open_notes(&mut self) {
        let Some(b) = self.bars.get(self.here()) else { return };
        let back = b.palette.back;
        match pad::open(b.area, b.scale, setup::bytes(back), setup::bytes(look::ink(back))) { Ok(w) => focus(w), Err(e) => eprintln!("notes: {e}") }
    }
    /// Puts on settings from another time or PC. What Gumdrop remembers about this PC stays.
    fn wear(&mut self, new: store::Settings) {
        self.settings = store::Settings { saver: self.settings.saver, tried: std::mem::take(&mut self.settings.tried), brought: true, mended: true, silent: std::mem::take(&mut self.settings.silent), ..new };
        self.start_over();
        self.tell(t("Settings restored").into());
    }
    fn open_profile(&mut self, name: &str) {
        if !self.settings.open_profile(name, t("Before")) { return self.tell(t("That profile cannot be read").into()) }
        self.start_over();
        self.tell_with(name.into(), "\u{E748}");
    }
    /// Everything as the settings say, after many of them changed at once.
    fn start_over(&mut self) {
        self.look_at_files();
        self.edge = self.settings.edge;
        self.icons.clear();
        self.saved();
        clock::follow(&self.settings);
        self.speak();
        self.arm_second();
        let _ = self.build();
        self.restyle();
        self.read_numbers();
        self.read_bin();
        self.refresh();
    }
    /// Uses the language of the settings from now on.
    fn speak(&mut self) {
        if !words::follow(&self.settings) { return }
        self.canvas.forget_fonts();
        for (w, name) in [(self.search.window, h("Search")), (self.switcher.window, h("Switch window")), (self.panel.window, h("Quick controls")), (self.board.window, h("Board")), (self.setup.window, h("Gumdrop settings"))] { unsafe { let _ = SetWindowTextW(w, &name); } }
        let _ = self.build();
        self.read_numbers();
    }
    fn open_setup(&mut self) {
        if self.bars.is_empty() { return }
        if self.setup.open.is_some() { return focus(self.setup.window) }
        let b = self.here();
        self.setup.open = Some(b);
        self.come_all(); // a hidden bar could not show what changes
        self.setup.screens = screens().into_iter().map(|m| screen(m).0).collect();
        self.setup.programs = self.programs();
        self.setup.startup = startup::on();
        (self.setup.name, self.setup.undo) = (self.bars[b].name.clone(), store::undo().exists());
        self.setup.logo = std::env::current_exe().ok().and_then(|e| shell::icon(&format!("|{}", e.display()), 96)).and_then(|i| self.canvas.bitmap(&i).ok());
        let ht = self.setup.height(&self.settings);
        self.arrive(self.setup.window, (setup::WIDTH / 2., ht / 2.), 0.24, self.setup.pieces(&self.settings), self.bars[b].palette, App::draw_setup);
    }
    fn close_setup(&mut self) {
        if self.setup.open.is_none() { return }
        let ht = self.setup.height(&self.settings);
        self.leave(self.setup.window, (setup::WIDTH / 2., ht / 2.), App::draw_setup);
        self.setup.close();
        self.arm_away();
    }
    /// The bar whose colours and size it has. That screen may have lost its bar since.
    fn setup_bar(&self) -> Option<&Bar> { self.bars.get(self.setup.open?).or(self.bars.first()) }
    fn draw_setup(&mut self) {
        if self.busy(self.setup.window) { return }
        let Some(b) = self.setup_bar() else { return };
        let (s, area, pal, wall) = (b.scale, b.area, b.palette, b.wall);
        (self.setup.wall, self.setup.system) = (wall, self.system); self.setup.picture = self.picture.clone();
        self.canvas.motion.window = self.setup.window.0 as isize;
        let ht = self.canvas.motion.to(setup::TALL, 0, self.setup.height(&self.settings), FOLD);
        let (w, h) = ((setup::WIDTH * s) as i32, (ht * s) as i32);
        let (x, y) = *self.setup.at.get_or_insert(((area.left + area.right - w) / 2, (area.top + area.bottom - h) / 2));
        let (p, set) = (&self.setup, &self.settings);
        if let Err(e) = self.canvas.paint(p.window, RECT { left: x, top: y, right: x + w, bottom: y + h }, SHADE, s, |c| p.draw(c, set, pal, ht)) { eprintln!("settings: {e}"); }
    }
    fn use_setup(&mut self, hit: setup::Hit) {
        use setup::{Flip, Hit::*, Pick};
        let look = &mut self.settings.look;
        match hit {
            Close => return self.close_setup(),
            Pick(Pick::Page, i) => { self.setup.go(i); return self.draw_setup() }
            Look(i) => *look = look::Look { accent: look.accent, ..look::LOOKS[i].1 },
            Pick(Pick::Mode, i) => look.mode = look::MODES[i].0,
            // Your own starts from the colour that is there.
            Pick(Pick::Accent, i) => look.accent = match i { 0 => look::Accent::Wallpaper, 1 => look::Accent::Windows, _ if matches!(look.accent, look::Accent::Own(_)) => return, _ => setup::own(if look.accent == look::Accent::Windows { self.system.accent } else { self.setup.wall.accent }) },
            Slide(p, v) => { setup::set(&mut self.settings, p, v); self.restyle(); if self.setup.slide.is_none() { self.saved(); } return } // a drag is saved when it ends
            Skin(i) => { let s = &mut self.settings; skin::wear(&mut s.skin, &mut s.mine, i); }
            Pick(Pick::Pattern, i) => self.settings.skin.pattern = skin::PATTERNS[i].0,
            Pick(Pick::Colour, i) => { let from = self.setup.wall.accent; let k = &mut self.settings.skin; k.accent = (i == 1).then(|| k.accent.unwrap_or(setup::bytes(from))); }
            Pick(Pick::Ground, i) => { let from = self.setup.wall.accent; let k = &mut self.settings.skin; k.ground = (i == 1).then(|| k.ground.unwrap_or([(image::hsv(from[0], from[1], from[2]).0 * 359.) as u32, 40])); }
            Pick(Pick::Arrive, i) => { self.settings.skin.arrive = skin::ARRIVALS[i].0; self.signal(Default::default()); } // shows it at once
            Pick(Pick::Picture, 0) => return self.ask_file(Ask::Picture),
            Pick(Pick::Copy, i) => return self.ask_file(if i == 0 { Ask::Copy } else { Ask::Restore }),
            Pick(Pick::Share, 2) => return self.read_look(store::undo()),
            Pick(Pick::Share, i) => return self.ask_file(if i == 0 { Ask::Share } else { Ask::Look }),
            Pick(Pick::Update, _) => { if update::NEW.lock().unwrap().is_some() { self.update() } else if *update::LAST.lock().unwrap() != update::Look::Now { update::look(self.control, MSG_UPDATE) } return self.draw_setup() }
            Pick(Pick::Links, i) => return search::run(&search::Action::Open(if i == 0 { update::page(update::VERSION) } else { update::HOME.into() })),
            Pick(Pick::Help, i) => return search::run(&search::Action::Open(format!("{}{}", update::HOME, ["/issues/new", "/blob/main/LICENSE"][i]))),
            Pick(Pick::Picture, _) => self.settings.skin.picture.clear(),
            Pick(Pick::Fit, i) => self.settings.skin.fit = skin::FITS[i].0,
            Flip(Flip::Depth) => look.flat ^= true,
            Flip(Flip::Blur) => look.blur ^= true,
            Pick(Pick::Edge, i) => { let name = self.setup.name.clone(); self.stand(&name, store::EDGES[i].0) }
            Pick(Pick::Screen, i) => { let n = i.checked_sub(1).and_then(|i| self.setup.screens.get(i).cloned()); self.only_on(n.unwrap_or_default()) }
            Pick(Pick::Size, i) => self.resize(SIZES[i].0),
            Pick(Pick::Language, i) => { self.settings.language = words::LANGUAGES[i].0.into(); self.speak(); }
            Flip(Flip::Everywhere) => self.everywhere(),
            Flip(Flip::Startup) => { startup::set(!self.setup.startup); self.setup.startup = startup::on(); return self.draw_setup() } // Windows keeps this one
            Flip(Flip::Updates) => self.settings.toggle(update::OFF),
            Flip(Flip::Alone) => self.settings.toggle(update::ALONE),
            Flip(Flip::Choice(i)) => self.choose(i),
            Flip(Flip::Silent(i)) => { if let Some(app) = self.settings.silent.get(i).map(|s| s.app.clone()) { self.unsilence(|s| s.app == app); } return }
            Flip(Flip::Island(k)) => if let Some(b) = self.setup.open.filter(|b| *b < self.bars.len()) { self.show_island(b, k) },
            Flip(Flip::Brief(i)) => self.toggle_number(board::BRIEF[i].0.into()),
            Flip(Flip::Tray(i)) => if let Some(p) = self.setup.programs.get(i) { let p = p.0.clone(); self.keep_icon(p) },
            _ => return,
        }
        self.saved();
        self.restyle();
    }
    fn setup_key(&mut self, k: VIRTUAL_KEY) {
        let at = self.setup.key.and_then(|n| self.setup.parts(&self.settings).get(n).map(|p| p.0));
        let nudge = |by: f32| if let Some(setup::Hit::Slide(p, v)) = at { Some(setup::Hit::Slide(p, (v + by).clamp(0., 1.))) } else { None };
        let by = match k { VK_LEFT => -1, VK_RIGHT => 1, VK_UP => -1, VK_DOWN => 1, VK_TAB => if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { -1 } else { 1 }, _ => 0 };
        match k {
            VK_ESCAPE => return self.close_setup(),
            VK_RETURN | VK_SPACE => if let Some(h) = at { self.use_setup(h) },
            VK_LEFT | VK_RIGHT if nudge(0.).is_some() => if let Some(h) = nudge(by as f32 * 0.05) { self.use_setup(h) },
            _ if by != 0 => { self.setup.step(&self.settings, by); access::moved(self.setup.window, self.setup.key.unwrap_or(0)); }
            _ => return,
        }
        self.draw_setup();
    }
    /// Moves the bar of a screen, and with the main one also those that never got an edge of their own.
    fn stand(&mut self, screen: &str, e: Edge) { self.settings.stand(screen, e); self.edge = self.settings.edge; self.saved(); let _ = self.build(); self.read_numbers(); }
    fn only_on(&mut self, screen: String) { self.settings.screen = screen; self.saved(); let _ = self.build(); }
    fn resize(&mut self, size: u32) { self.settings.size = size; self.saved(); self.icons.clear(); let _ = self.build(); } // icons are read again, so they stay sharp
    fn everywhere(&mut self) { self.settings.everywhere ^= true; self.saved(); self.refresh(); }
    fn look_at_files(&self) { if !self.beside { peep::turn(self.settings.has("preview")); } }
    fn choose(&mut self, i: usize) { self.settings.toggle(CHOICES[i].0); self.saved(); clock::follow(&self.settings); self.arm_second(); if i == 9 { self.icons.clear(); } if i == 12 { self.look_at_files(); } if i == 10 { if let Some(mut u) = self.usage.take() { u.save(); } self.usage = self.settings.has("time").then(usage::Usage::new); self.read_numbers(); self.draw_all(Kind::Clock); } if matches!(i, 0 | 6) { let other = CHOICES[6 - i].0; if self.settings.has(CHOICES[i].0) && self.settings.has(other) { self.settings.toggle(other); self.saved(); } let _ = self.build(); } self.read_numbers(); self.read_bin(); self.draw_all(Kind::Clock); self.say(); self.refresh(); }
    /// Asks what is in the Recycle Bin. Off this thread, because it can be big.
    fn read_bin(&self) {
        if !self.settings.has("bin") && !self.settings.bar.iter().any(|b| b == "recycle bin") { return }
        let to = self.control.0 as usize;
        std::thread::spawn(move || unsafe {
            let mut i = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
            if SHQueryRecycleBinW(None, &mut i).is_ok() { let _ = PostMessageW(Some(HWND(to as _)), MSG_BINNED, WPARAM(i.i64NumItems as usize), LPARAM(i.i64Size as isize)); }
        });
    }
    fn keep_icon(&mut self, p: String) { let t = &mut self.settings.tray; if t.contains(&p) { t.retain(|t| *t != p) } else { t.push(p) } self.saved(); self.read_kept(); }

    // ---- Workspaces ----
    fn open_space(&mut self, name: &str) {
        let Some(s) = self.settings.spaces.iter().find(|s| s.name == name).cloned() else { return };
        let open: Vec<_> = self.windows.iter().map(|w| (w.hwnd, w.app.clone(), shell::title(w.hwnd))).collect();
        let (pairs, missing) = spaces::pair(&s.windows, &open);
        for (h, p) in pairs { spaces::place(h, p); }
        self.opening = missing.iter().map(|p| ((*p).clone(), Instant::now())).collect();
        // Off this thread, because starting an app can take a moment.
        let apps: Vec<String> = missing.iter().map(|p| p.app.clone()).collect();
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); } for a in apps { spaces::launch(&a, SW_SHOWNOACTIVATE); } });
    }
    /// Puts windows that just appeared where the workspace had them.
    fn settle(&mut self, now: &[shell::Window]) {
        self.opening.retain(|o| o.1.elapsed() < Duration::from_secs(60));
        if self.opening.is_empty() { return }
        for w in now.iter().filter(|n| !self.windows.iter().any(|w| w.hwnd == n.hwnd)) {
            if let Some(i) = self.opening.iter().position(|o| spaces::same(&o.0.app, &w.app)) { spaces::place(w.hwnd, &self.opening.remove(i).0); }
        }
    }

    // ---- Timer ----
    fn start_focus(&mut self, d: Duration) { self.start_timer(d); (self.focus, self.held_back) = (true, 0); self.say(); }
    fn start_timer(&mut self, d: Duration) { self.pomodoro = None; (self.focus, self.up) = (false, false); self.timer = Some(Instant::now() + d); self.timer_length = d.as_secs_f32(); self.rang = false; self.arm_tick(); self.say(); }
    /// Sends a light once around every pill, in its own colour unless another is given.
    fn signal(&mut self, colour: Option<[f32; 3]>) {
        if !self.canvas.motion.on { return }
        self.signal = colour;
        for b in &self.bars { self.canvas.motion.window = b.islands[1].0 as isize; self.canvas.motion.set(EDGE, 0, 0.); self.canvas.motion.to(EDGE, 0, 1., (1.5, 0.)); }
        self.animate();
    }
    fn shake(&mut self) { for b in &self.bars { self.canvas.motion.window = b.islands[1].0 as isize; self.canvas.motion.knock(SHAKE, 0, 220.); } }
    fn stop_timer(&mut self) {
        // A stopwatch ends with what it measured, which stays until the next thing happens.
        if let (true, Some(t)) = (self.up, self.timer) { let s = search::clock(self.left(t)); self.timer = None; self.tell_with(f("Stopwatch  \u{2022}  {}", &[&s]), "\u{E916}"); }
        self.pomodoro = None; (self.focus, self.up) = (false, false); self.timer = None; self.arm_tick(); self.say();
    }
    /// A stopwatch is a timer that counts from its start instead of to its end.
    fn start_watch(&mut self) { self.start_timer(Duration::ZERO); (self.up, self.timer_length) = (true, 60.); self.arm_tick(); self.say(); }
    fn record(&mut self, mic: bool) {
        if self.film.is_some() || self.bars.is_empty() { return }
        self.film = Some(film::Film::start(self.bars[self.here()].monitor, mic, self.control, MSG_FILM));
        self.arm_tick();
        self.say();
    }
    fn recorded(&mut self) {
        self.film = None;
        self.arm_tick();
        match film::DONE.lock().unwrap().take() {
            Some(Ok(p)) => { self.tell_with(t("Recording saved  \u{2022}  Click to open").into(), "\u{E714}"); self.reopen = Some(format!("|{}", p.display())); self.arm_note(8_000); }
            Some(Err(e)) => { self.tell_with(f("The recording failed: {}", &[&e]), "\u{E783}"); self.arm_note(5_000); }
            None => self.say(),
        }
    }
    /// Whole seconds left, rounded so a fresh ten minutes reads 10:00.
    fn left(&self, end: Instant) -> Duration { if self.up { return Duration::from_secs(end.elapsed().as_secs()) } Duration::from_secs_f32(end.saturating_duration_since(Instant::now()).as_secs_f32().round()) }
    /// Wakes each second while a countdown is on screen, else only when it ends.
    fn arm_tick(&self) {
        unsafe {
            let seen = self.bars.iter().any(|b| !b.covered);
            let Some(end) = self.timer else {
                match self.film.as_ref().filter(|_| seen) { Some(f) => { SetTimer(Some(self.control), TIMER_TICK, 1005 - f.since.elapsed().subsec_millis(), None); } None => { let _ = KillTimer(Some(self.control), TIMER_TICK); } }
                return
            };
            let ms = end.saturating_duration_since(Instant::now()).as_millis() as u32;
            if self.up { if seen { SetTimer(Some(self.control), TIMER_TICK, 1005 - end.elapsed().subsec_millis(), None); } else { let _ = KillTimer(Some(self.control), TIMER_TICK); } return }
            SetTimer(Some(self.control), TIMER_TICK, if seen { (ms + 500) % 1000 + 1 } else { ms + 1 }.min(ms + 1), None);
        }
    }
    fn tick(&mut self) {
        if !self.up && self.timer.is_some_and(|t| t <= Instant::now()) { self.timer = None; self.rang = true; self.shake(); self.signal(None); unsafe { let _ = MessageBeep(MB_ICONASTERISK); }
            if self.pomodoro.is_some() { self.next_part(); let rest = self.pomodoro.is_some_and(|p| p.1); self.tell_with(if rest { t("Time for a break") } else { t("Back to work") }.into(), if rest { panel::CUP } else { "\u{E7C1}" }); } }
        self.arm_tick();
        self.say();
        self.draw_board();
    }

    // ---- Search ----
    /// The monitor the mouse is on.
    fn here(&self) -> usize {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST); self.bars.iter().position(|b| b.monitor == m).unwrap_or(0) }
    }
    /// The name is typed in the search box, which has all that typing needs.
    fn name_folder(&mut self, f: u32) {
        if self.searching.is_some() { self.close_search(); }
        self.toggle_search();
        self.search.folder = f;
        let q = format!("name folder {}", self.named(f).map_or("", |n| n.as_str()));
        self.search.ask(&q);
        self.draw_search();
    }
    fn toggle_search(&mut self) {
        if self.searching.is_some() { self.close_search(); return }
        if self.bars.is_empty() { return }
        self.call(self.here());
        self.searching = Some(self.here());
        self.search.clips = self.clips();
        self.search.spaces = self.settings.spaces.iter().map(|s| s.name.clone()).collect();
        (self.search.profiles, self.search.profile) = (self.settings.profiles.iter().map(|p| p.0.clone()).collect(), self.settings.profile.clone());
        self.search.bar = self.settings.bar.clone();
        self.search.quiet = self.settings.has("quiet");
        self.search.filming = self.film.is_some();
        (self.search.awake, self.search.mic) = (self.panel.awake.is_some(), self.panel.status.mic);
        self.search.time = self.usage.as_ref().map(|u| ((0..7).map(|d| u.day(d)).collect(), u.apps().into_iter().map(|(a, s)| (self.app_name(&a), a, s)).collect()));
        self.search.pins = self.settings.apps.iter().take(12).cloned().collect();
        (self.search.sure, self.search.folder) = (false, 0);
        self.search.open();
        let (b, ht) = (self.searching.unwrap_or(0), self.search.height());
        // The most used window, so it is there almost at once.
        self.arrive(self.search.window, self.root(b, (search::WIDTH, ht), if self.bars[b].edge.side() { ht } else { search::WIDTH } / 2.), 0.13, vec![rect(0., 0., search::WIDTH, ht)], self.bars[b].palette, App::draw_search);
    }
    fn close_search(&mut self) {
        let Some(b) = self.searching else { return };
        let ht = self.search.height();
        self.leave(self.search.window, self.root(b, (search::WIDTH, ht), if self.bars[b].edge.side() { ht } else { search::WIDTH } / 2.), App::draw_search);
        self.searching = None;
        self.search.close();
    }
    fn draw_search(&mut self) {
        let Some(b) = self.searching.and_then(|i| self.bars.get(i)) else { return };
        if !self.canvas.hold { self.arriving = self.arriving.take().filter(|a| a.window != self.search.window); } // typing never waits for the way in
        self.canvas.motion.window = self.search.window.0 as isize;
        let (s, area, pal, ht) = (b.scale, b.area, b.palette, self.canvas.motion.to(TALL, 0, self.search.height(), motion::TOUCH));
        // In the middle, where its top stays when the list gets shorter.
        let v = if b.edge.side() { (area.bottom - area.top) as f32 / s * 0.2 } else { ((area.right - area.left) as f32 / s - search::WIDTH) / 2. };
        let at = pixels(area, s, self.float(self.searching.unwrap_or(0), search::WIDTH, ht, v));
        let q = &self.search;
        if let Err(e) = self.canvas.paint(q.window, at, SHADE, s, |c| q.draw(c, pal, ht)) { eprintln!("search: {e}"); }
        unsafe { let _ = PostMessageW(Some(self.control), MSG_ICON, WPARAM(0), LPARAM(0)); }
    }
    fn search_go(&mut self) {
        let Some(a) = self.search.found.get(self.search.at).map(|f| f.action.clone()) else { return };
        if let search::Action::Type(t) = a { self.search.ask(&words::begin(t)); return self.draw_search() }
        // Restarting and turning off cannot be taken back, so they are asked twice.
        if matches!(a, search::Action::Power(search::Power::SignOut | search::Power::Restart | search::Power::Off)) && !self.search.sure { self.search.sure = true; return self.draw_search() }
        self.close_search();
        self.act(&a);
    }
    /// Does what a line of the search or of a card says.
    fn act(&mut self, a: &search::Action) {
        match a {
            search::Action::Timer(d) => self.start_timer(*d),
            search::Action::Focus(d) => self.start_focus(*d),
            search::Action::StopTimer => self.stop_timer(),
            search::Action::Watch => self.start_watch(),
            search::Action::Film(mic) => self.record(*mic),
            search::Action::StopFilm => if let Some(f) = &self.film { f.stop() },
            search::Action::Note(n) if n.is_empty() => self.open_notes(),
            search::Action::Note(n) => { pad::add(n); self.tell_with(t("Added to your notes").into(), "\u{E70B}"); }
            search::Action::Todo(t) => { self.settings.todos.push(t.clone()); self.saved(); }
            search::Action::NameFolder(f, n) => { let v = &mut self.settings.folders; v.retain(|o| o.0 != *f); if !n.is_empty() { v.push((*f, n.clone())); } self.saved(); self.draw_all(Kind::Apps); }
            search::Action::Money(m) => { self.settings.money = m.clone(); if self.settings.bar.iter().any(|b| b == "currencies") { self.saved(); } else { self.toggle_number("currencies".into()); } }
            search::Action::News(l) => { self.settings.news = l.clone(); if l.is_empty() || self.settings.bar.iter().any(|b| b == "headlines") { self.saved(); } else { self.toggle_number("headlines".into()); } }
            search::Action::Weather(c) => { self.settings.city = c.clone(); self.saved(); }
            search::Action::Calendar(l) => { let c = &mut self.settings.calendars; if l.is_empty() { c.clear() } else if !c.contains(l) { c.push(l.clone()) } self.saved(); }
            search::Action::Clock(z) => { let c = &mut self.settings.clocks; if !c.contains(z) { c.insert(0, z.clone()); c.truncate(3); } self.saved(); }
            search::Action::SaveSpace(n) => {
                let windows = spaces::save(&self.windows);
                self.settings.spaces.retain(|s| !s.name.eq_ignore_ascii_case(n));
                self.settings.spaces.push(store::Space { name: n.clone(), windows });
                self.saved();
            }
            search::Action::DeleteSpace(n) => { self.settings.spaces.retain(|s| s.name != *n); self.saved(); }
            search::Action::OpenSpace(n) => self.open_space(n),
            search::Action::SaveProfile(n) => { self.settings.save_profile(n); self.saved(); self.tell(f("Profile {} saved", &[n])); }
            search::Action::DeleteProfile(n) => { self.settings.drop_profile(n); self.saved(); }
            search::Action::OpenProfile(n) => self.open_profile(n),
            search::Action::Setup => self.open_setup(),
            search::Action::Choose(i) => self.choose(*i),
            search::Action::Awake(m) => self.keep_awake(*m),
            search::Action::Colour => unsafe { SetTimer(Some(self.control), TIMER_PICK, 350, None); },
            search::Action::Microphone => self.toggle_microphone(),
            search::Action::Dark(d) => self.darken(*d),
            search::Action::Repo(r) => {
                let all = &mut self.settings.repos;
                if r.is_empty() { all.clear() } else if let Some(i) = all.iter().position(|o| o.eq_ignore_ascii_case(r)) { all.remove(i); } else { all.truncate(github::MOST - 1); all.insert(0, r.clone()); }
                // Shown as soon as there is one, and gone with the last.
                if all.is_empty() == self.settings.bar.iter().any(|b| b == "github") { self.toggle_number("github".into()) } else { self.saved() }
            }
            search::Action::Countdown(c) => self.count_down(c.clone()),
            search::Action::Follow(n, u) => self.follow_one(n, u),
            search::Action::Habit(n) => self.new_habit(n.clone()),
            // From a card, where the search is still closed.
            search::Action::Type(s) => { if self.searching.is_none() { self.toggle_search(); } self.search.ask(&words::begin(s)); self.draw_search(); }
            search::Action::Bar(n) => self.toggle_number(n.to_string()),
            search::Action::Launch(app) => match self.windows.iter().find(|w| spaces::same(&w.app, app)) { Some(w) => bring(w.hwnd), None => spaces::launch(app, SW_SHOWNORMAL) },
            search::Action::Event(title, at, all_day) => {
                self.add_event(title.clone(), *at, *all_day);
                self.tell(f("Added {}  \u{2022}  {}", &[&title, &ask::when(*at, *all_day)]));
            }
            _ => search::run(a),
        }
    }

    /// Pinned text first, then the rest, newest first.
    fn clips(&self) -> Vec<(clip::Copied, bool)> {
        let pins: Vec<_> = self.settings.pins.iter().map(|p| clip::Copied::Text(p.clone())).collect();
        pins.iter().map(|p| (p.clone(), true)).chain(self.history.iter().filter(|h| !pins.contains(h)).map(|h| (h.clone(), false))).collect()
    }
    fn pin(&mut self) {
        let t = match self.search.found.get(self.search.at).map(|f| f.action.clone()) {
            Some(search::Action::Copy(t)) => t,
            Some(search::Action::Open(a)) => { if let Some(id) = a.strip_prefix("shell:AppsFolder\\") { self.close_search(); self.toggle_pin(&spaces::key(id)); } return }
            Some(search::Action::Launch(app)) => { self.close_search(); return self.toggle_pin(&app) }
            _ => return,
        };
        if !self.search.clips.iter().any(|c| matches!(&c.0, clip::Copied::Text(o) if *o == t)) { return } // a sum's answer is not a copy
        let pins = &mut self.settings.pins;
        if let Some(i) = pins.iter().position(|p| *p == t) { pins.remove(i); } else { pins.insert(0, t); }
        self.saved();
        self.search.clips = self.clips();
        self.search.update();
        self.draw_search();
    }

    // ---- Colour picker ----
    /// Covers the screens with a window that nobody sees and that takes the click, so nothing below it is pressed.
    fn pick_colour(&mut self) {
        unsafe { let _ = KillTimer(Some(self.control), TIMER_PICK); }
        match picker::Picker::new() { Ok(p) => self.picker = Some(p), Err(e) => return eprintln!("colours: {e}") }
        let Some(r) = self.picker.as_ref().map(|p| p.all()) else { return };
        unsafe {
            let _ = SetLayeredWindowAttributes(self.glass, COLORREF(0), 1, LWA_ALPHA);
            let _ = SetWindowPos(self.glass, Some(HWND_TOPMOST), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW);
            focus(self.glass);
            let _ = ShowWindow(self.loupe, SW_SHOWNOACTIVATE);
        }
        self.draw_loupe();
    }
    fn draw_loupe(&mut self) {
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); }
        let (Some(k), b) = (&self.picker, &self.bars[self.here()]) else { return };
        let (s, area, pal) = (b.scale, b.area, b.palette);
        let size = ((picker::SIZE.0 * s) as i32, (picker::SIZE.1 * s) as i32);
        if let Err(e) = self.canvas.paint(self.loupe, picker::place(p, size, (24. * s) as i32, area), SHADE, s, |c| k.draw(c, pal, p)) { eprintln!("loupe: {e}"); }
    }
    /// Copies the colour under the mouse, or lets it be.
    fn end_picker(&mut self, copy: bool) {
        let Some(k) = self.picker.take() else { return };
        let mut p = POINT::default();
        unsafe { let _ = GetCursorPos(&mut p); let _ = ShowWindow(self.glass, SW_HIDE); let _ = ShowWindow(self.loupe, SW_HIDE); }
        let _ = self.canvas.resize(self.small.0, self.small.1);
        if let Some(c) = k.colour(p.x, p.y).filter(|_| copy) { let c = picker::hex(c); clip::copy(&c); self.tell_with(f("Copied {}", &[&c]), "\u{EF3C}"); }
    }

    // ---- Alt+Tab ----
    fn switch(&mut self, what: usize, c: u16) {
        if !self.switcher.open {
            if !matches!(what, keys::NEXT | keys::PREVIOUS) || self.bars.is_empty() { return }
            self.close_search();
            self.switcher.open(what == keys::PREVIOUS, &self.recent);
            if self.switcher.shown.is_empty() { self.switcher.close(); keys::SWITCHING.store(false, SeqCst); return }
        } else {
            let row = self.switcher.grid.columns as isize;
            match what {
                keys::NEXT => self.switcher.step(1),
                keys::PREVIOUS => self.switcher.step(-1),
                keys::UP => self.switcher.step(-row),
                keys::DOWN => self.switcher.step(row),
                keys::CHAR => self.switcher.typed(char::from_u32(c as u32)),
                keys::NUMBER if !self.switcher.query.is_empty() => self.switcher.typed(char::from_digit(c as u32, 10)),
                keys::NUMBER => { if c == 0 || c as usize > self.switcher.shown.len() { return } self.switcher.at = c as usize - 1; return self.end_switch(true) }
                keys::CLOSE => { if let Some(w) = self.switcher.chosen() { self.close_window(w); } return }
                keys::BACK => self.switcher.typed(None),
                keys::COMMIT => return self.end_switch(true),
                _ => return self.end_switch(false),
            }
        }
        let moved = matches!(what, keys::CHAR | keys::BACK | keys::NUMBER) || self.switcher.grid == Default::default();
        self.draw_switcher(moved);
    }
    fn draw_switcher(&mut self, moved: bool) {
        let b = &self.bars[self.here()];
        let (s, area, pal) = (b.scale, b.area, b.palette);
        let (w, h) = ((area.right - area.left) as f32 / s, (area.bottom - area.top) as f32 / s);
        if moved { self.switcher.layout(w * 0.9, h * 0.8); }
        let g = self.switcher.grid;
        let at = pixels(area, s, rect((w - g.w) / 2., (h - g.h) / 2., g.w, g.h));
        for i in 0..self.switcher.shown.len() { let key = self.switcher.shown[i].app.clone(); self.load_icon(key, s); }
        let (sw, icons) = (&self.switcher, &self.icons);
        let r = self.canvas.paint(sw.window, at, 0., s, |c| sw.draw(c, pal, icons));
        if let Err(e) = r { eprintln!("switcher: {e}"); }
        if moved { self.switcher.link(s); }
    }
    fn end_switch(&mut self, go: bool) {
        keys::SWITCHING.store(false, SeqCst);
        let to = self.switcher.chosen().filter(|_| go);
        unsafe { let _ = ShowWindow(self.switcher.window, SW_HIDE); }
        self.switcher.close();
        self.canvas.motion.forget(self.switcher.window.0 as isize);
        self.switcher.grid = Default::default();
        let _ = self.canvas.resize(self.small.0, self.small.1);
        if let Some(w) = to { unsafe { if IsIconic(w).as_bool() { let _ = ShowWindowAsync(w, SW_RESTORE); } } focus(w); }
    }
    fn load_icon(&mut self, key: String, s: f32) {
        if self.icons.contains_key(&key) { return }
        let px = ICON * s * if self.settings.has("grow") { 1. + BIGGER } else { 1. };
        // A picture that went missing leaves the app its own icon.
        let own = self.settings.face(&key).and_then(|f| image::from_file(&HSTRING::from(store::home().join("images").join(f).as_path()), px as u32).ok()).map(image::square);
        let own = own.or_else(|| image::from_file(&HSTRING::from(profiles::icon(&key)?.as_path()), px as u32).ok());
        let b = own.or_else(|| shell::icon(&key, px as i32)).and_then(|i| self.canvas.bitmap(&i).ok());
        self.icons.insert(key, b);
    }
}
/// One sign turning into another.
#[allow(clippy::too_many_arguments)]
pub fn icon(c: &mut Canvas, old: &str, k: f32, new: &str, r: Rect, size: f32, colour: [f32; 3], a: f32) -> Result<()> {
    let (f, mid) = (Font { size, icons: true, centre: true, bold: false }, ((r.left + r.right) / 2., (r.top + r.bottom) / 2.));
    if k < 0.5 { c.moved(1. - 0.4 * k, mid, (0., 0.), 1. - k * 2., |c| c.text(old, r, f, colour, a))?; }
    c.moved(0.6 + 0.4 * k, mid, (0., 0.), k, |c| c.text(new, r, f, colour, a))
}
/// Where the mouse is, in units, inside a window that has `edge` units of shadow.
fn local(l: LPARAM, scale: f32, edge: f32) -> (f32, f32) { ((l.0 as i16) as f32 / scale - edge, ((l.0 >> 16) as i16) as f32 / scale - edge) }
/// Turns a place on a monitor, in units, into pixels on the desktop.
fn pixels(area: RECT, s: f32, r: Rect) -> RECT {
    let (l, t) = (area.left + (r.left * s).round() as i32, area.top + (r.top * s).round() as i32);
    RECT { left: l, top: t, right: l + ((r.right - r.left) * s).round() as i32, bottom: t + ((r.bottom - r.top) * s).round() as i32 }
}
/// For screen readers. Nothing when the bar is in the middle of something.
pub fn parts(h: HWND) -> Vec<access::Part> { with(|a| if h == a.setup.window { a.setup_parts() } else { a.stops(h).into_iter().map(|(_, name, r)| access::Part { name, at: a.on_desktop(h, r) }).collect() }).unwrap_or_default() }
pub fn focused(h: HWND) -> Option<usize> { with(|a| if h == a.setup.window { a.setup.key } else { a.keyed.filter(|k| k.0 == h).map(|k| k.1) }).flatten() }
pub fn use_part(h: HWND, n: usize, click: bool) { with(|a| { if h == a.setup.window { a.setup.key_to(&a.settings, n); if let (true, Some(p)) = (click, a.setup.parts(&a.settings).get(n)) { a.use_setup(p.0) } return a.draw_setup() } allow(); if !click { a.key_to(h, n) } else if let Some(s) = a.stops(h).get(n) { a.use_stop(h, s.0) } }); }
/// Windows only lets the program with the latest input change the front window, so send an empty one first.
fn allow() { unsafe { SendInput(&[INPUT { r#type: INPUT_MOUSE, ..Default::default() }], size_of::<INPUT>() as i32); } }
fn focus(h: HWND) { allow(); unsafe { let _ = SetForegroundWindow(h); } }
fn bring(h: HWND) { unsafe { if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); } let _ = SetForegroundWindow(h); } }
fn appbar(h: HWND) -> APPBARDATA { APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() } }
pub fn press(keys: &[VIRTUAL_KEY]) {
    let k = |vk: &VIRTUAL_KEY, up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *vk, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } };
    let all: Vec<_> = keys.iter().map(|v| k(v, false)).chain(keys.iter().rev().map(|v| k(v, true))).collect();
    unsafe { SendInput(&all, size_of::<INPUT>() as i32); }
}
static BESIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The screens are off, so nothing has to move.
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Asks for a message when the mouse leaves. A test only sends messages, and the real mouse is somewhere else then.
fn tell_leave(h: HWND) { if !BESIDE.load(SeqCst) { unsafe { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } } }
enum Under { App(Item, Vec<HWND>), Folder(u32, Vec<String>), File(String), Start, Desks(desks::Desks), Bin(bool), Note(String, String), Nothing }
/// A name in a menu, not too long, and without a letter that Windows would take for a shortcut.
fn label(s: &str) -> String { let t: String = s.chars().take(48).collect(); format!("{}{}", t.replace('&', "&&").replace('\t', " "), if t.len() < s.len() { "\u{2026}" } else { "" }) }
/// Looks that are off until they are chosen, by the name they have in the settings file.
const CHOICES: [(&str, &str); 13] = [("hide", "Hide the bar until the mouse is at the edge"), ("group", "One icon for all windows of an app"), ("names", "Names next to the icons"), ("desktops", "Button for virtual desktops"), ("seconds", "Show seconds"), ("region", "Time and dates as in the Windows region settings"), ("maximised", "Hide the bar only while a window is maximised"), ("bin", "Recycle Bin"), ("quiet", "Do not disturb"), ("grow", "Icons grow under the mouse"), ("time", "Keep track of screen time"), ("rows", "Second row when the apps do not fit"), ("preview", "Look at a file with the Space key")];
const LOOK: usize = 4; // in place of the window that an agent sends along, which is never this number
const CHOICE: usize = 40;
const PLACE: usize = 60; // the edges
const FOLDER: usize = 2000; // what an app can share a folder with, or the apps in one
const SETUP: usize = 5000; // the saved profiles of the bar
const PROFILE: usize = 3000; // and up: the profiles of a browser
const SILENT: usize = 1500; // the silenced apps
const TRAY: usize = 1000; // the tray icons
const SCREEN: usize = 70; // every screen, then each of them
/// Runs something that has its own message loop, such as an open menu. Ours stands still then, so a timer draws the frames meanwhile.
fn meanwhile<R>(f: impl FnOnce() -> R) -> R {
    let control = with(|a| { a.busy = true; a.control });
    unsafe { if control.is_some() { SetTimer(control, TIMER_FRAME, USER_TIMER_MINIMUM, None); } }
    let r = f();
    with(|a| a.busy = false);
    unsafe { if control.is_some() { let _ = KillTimer(control, TIMER_FRAME); } }
    r
}
/// Right-click menu. It runs its own message loop, so nothing may be borrowed here.
fn menu(h: HWND, hit: Hit, p: POINT) {
    let (under, size, bar, on, (edge, only), everywhere) = with(|a| { a.held = None; a.close_peek(); (a.under(h, hit), a.settings.size(), a.settings.bar.clone(), a.settings.on.clone(), (a.find(h).map_or(a.edge, |f| a.bars[f.0].edge), a.settings.screen.clone()), (a.bars.len() > 1).then_some(a.settings.everywhere)) }).unwrap_or((Under::Nothing, 0, vec![], vec![], Default::default(), None));
    let Some((at, on_screen, own_layouts)) = with(|a| a.find(h).map(|f| (f.0, a.layout(f.0).clone(), a.bars.len() > 1 && !a.settings.layouts.is_empty()))).flatten() else { return };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let add = |m, n: usize, text: &str| { let _ = AppendMenuW(m, MF_STRING, n, &HSTRING::from(text)); };
        let line = |m| { let _ = AppendMenuW(m, MF_SEPARATOR, 0, None); };
        let icons = with(|a| a.programs()).unwrap_or_default();
        let choice = |m, i: usize| { let _ = AppendMenuW(m, if on.iter().any(|o| o == CHOICES[i].0) { MF_CHECKED } else { MF_STRING }, CHOICE + i, &words::h(CHOICES[i].1)); };
        let all: Vec<_> = screens().into_iter().map(screen).collect();
        let (mut lists, mut pids, mut links, mut others, mut profiles) = (vec![], vec![], vec![], vec![], vec![]);
        match &under {
            Under::App(i, windows) => {
                lists = jump::read(&i.app, windows.first().copied().unwrap_or_default());
                let mut n = LISTED;
                for g in &lists {
                    let sub = if g.title.is_empty() { m } else { CreatePopupMenu().unwrap_or(m) };
                    for i in &g.items { add(sub, n, &label(&i.name)); n += 1; }
                    if sub != m { let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, &HSTRING::from(label(&g.title))); }
                }
                if !lists.is_empty() { line(m); }
                add(m, 7, if windows.is_empty() { words::t("Open") } else { words::t("Open another window") });
                add(m, 8, words::t("Run as administrator"));
                add(m, 3, if i.pin.is_some() { words::t("Unpin from the bar") } else { words::t("Pin to the bar") });
                profiles = profiles::all(&i.app);
                if let (true, Ok(sub)) = (profiles.len() > 1, CreatePopupMenu()) {
                    for (n, p) in profiles.iter().enumerate() {
                        let pinned = with(|a| a.settings.apps.iter().any(|o| spaces::same(&o.app, &p.app))).unwrap_or(false);
                        let _ = AppendMenuW(sub, if pinned { MF_CHECKED } else { MF_STRING }, PROFILE + n, &HSTRING::from(label(&p.name)));
                    }
                    let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, &words::h("Buttons for its profiles"));
                }
                add(m, 36, words::t("Choose another icon\u{2026}"));
                if with(|a| a.settings.face(&i.app).is_some()).unwrap_or(false) { add(m, 37, words::t("Use its own icon")); }
                others = with(|a| a.partners(&i.app)).unwrap_or_default();
                if let (false, Ok(sub)) = (others.is_empty(), CreatePopupMenu()) {
                    for (n, o) in others.iter().enumerate() { add(sub, FOLDER + n, &label(&o.1)); }
                    let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, &words::h("Put in a folder with"));
                }
                if !windows.is_empty() {
                    line(m);
                    add(m, 9, if windows.len() > 1 { words::t("Close all windows") } else { words::t("Close window") });
                    pids = windows.iter().filter_map(|w| shell::killable(*w)).collect();
                    pids.sort();
                    pids.dedup();
                    if !pids.is_empty() { add(m, 15, words::t("End task")); }
                }
            }
            Under::Folder(_, apps) => {
                add(m, 19, words::t("Name the folder"));
                if let Ok(sub) = CreatePopupMenu() {
                    for (n, a) in apps.iter().enumerate() { add(sub, FOLDER + n, &label(&with(|s| s.app_name(a)).unwrap_or_default())); }
                    let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, &words::h("Take out of the folder"));
                }
                add(m, 14, words::t("Remove the folder, keep its apps"));
            }
            Under::File(p) if stash::text(p).is_some() => add(m, 5, words::t("Remove from the pill")),
            Under::File(_) => { add(m, 4, words::t("Show in its folder")); add(m, 5, words::t("Remove from the pill")); }
            Under::Start => {
                // The list Windows itself shows here, read from the same shortcuts.
                links = shell::winx();
                let mut n = LISTED;
                for (i, g) in links.iter().enumerate() { if i > 0 { line(m); } for l in g { add(m, n, &label(&l.0)); n += 1; } }
            }
            Under::Desks(d) => {
                for (i, n) in d.names.iter().enumerate() { let _ = AppendMenuW(m, if i == d.at { MF_CHECKED } else { MF_STRING }, LISTED + i, &HSTRING::from(label(n))); }
                line(m);
                add(m, 16, words::t("New desktop"));
                if d.names.len() > 1 { add(m, 17, words::t("Close this desktop")); }
            }
            Under::Bin(full) => { let _ = AppendMenuW(m, if *full { MF_STRING } else { MF_GRAYED }, 39, &words::h("Empty Recycle Bin")); }
            Under::Note(app, name) => {
                if !with(|a| a.silent(app)).unwrap_or(false) { add(m, 94, &label(&f("Silence {} for an hour", &[name]))); add(m, 95, &label(&f("Silence {} for good", &[name]))); }
                else { add(m, 96, &label(&f("Let {} speak again", &[name]))); }
            }
            Under::Nothing => {}
        }
        // The bar's own choices step aside for what was clicked.
        let own = if matches!(under, Under::Nothing) { m } else { line(m); let o = CreatePopupMenu().unwrap_or(m); let _ = AppendMenuW(m, MF_POPUP, o.0 as usize, w!("Gumdrop")); o };
        if let Ok(show) = CreatePopupMenu() {
            for (g, name) in board::GROUPS.iter().enumerate() {
                let Ok(sub) = CreatePopupMenu() else { continue };
                for (i, k) in board::briefs().filter(|b| b.1.3 == g) { let _ = AppendMenuW(sub, if bar.iter().any(|b| b == k.0) { MF_CHECKED } else { MF_STRING }, BRIEFS + i, &words::h(k.1)); }
                let _ = AppendMenuW(show, MF_POPUP, sub.0 as usize, &words::h(name));
            }
            let _ = AppendMenuW(own, MF_POPUP, show.0 as usize, &words::h("Show in the bar"));
        }
        if let Ok(sizes) = CreatePopupMenu() {
            for (i, (n, name)) in SIZES.iter().enumerate() { let _ = AppendMenuW(sizes, if *n == size { MF_CHECKED } else { MF_STRING }, 10 + i, &words::h(name)); }
            let _ = AppendMenuW(own, MF_POPUP, sizes.0 as usize, &words::h("Size"));
        }
        if let Ok(looks) = CreatePopupMenu() {
            for i in [1, 2, 11, 9, 3, 7] { choice(looks, i); }
            if let Some(on) = everywhere { let _ = AppendMenuW(looks, if on { MF_CHECKED } else { MF_STRING }, 6, &words::h("Show open apps on every screen")); }
            let _ = AppendMenuW(own, MF_POPUP, looks.0 as usize, &words::h("App icons"));
        }
        if let Ok(right) = CreatePopupMenu() {
            for i in 4..6 { choice(right, i); }
            if !icons.is_empty() { line(right); let _ = AppendMenuW(right, MF_GRAYED, 0, &words::h("Tray icons that stay in the bar")); }
            for (i, (program, tip, on)) in icons.iter().enumerate() { let _ = AppendMenuW(right, if *on { MF_CHECKED } else { MF_STRING }, TRAY + i, &HSTRING::from(label(if tip.is_empty() { program } else { tip }))); }
            let _ = AppendMenuW(own, MF_POPUP, right.0 as usize, &words::h("Clock and tray"));
        }
        if let Ok(here) = CreatePopupMenu() {
            let last = on_screen.shown().len() == 1;
            for (k, name) in setup::ISLANDS.iter().enumerate() { let _ = AppendMenuW(here, match on_screen.off[k] { true => MF_STRING, false if last => MF_CHECKED | MF_GRAYED, false => MF_CHECKED }, 90 + k, &words::h(name)); }
            if own_layouts { line(here); add(here, 93, words::t("Use this layout on every screen")); }
            let _ = AppendMenuW(own, MF_POPUP, here.0 as usize, &words::h("Show on this screen"));
        }
        if let Ok(place) = CreatePopupMenu() {
            for (i, name) in [&words::h("Bottom"), &words::h("Top"), &words::h("Left"), &words::h("Right")].into_iter().enumerate() { let _ = AppendMenuW(place, if i == edge as usize { MF_CHECKED } else { MF_STRING }, PLACE + i, name); }
            line(place);
            choice(place, 0);
            choice(place, 6);
            if on_screen.places != places::HOME { line(place); add(place, 58, words::t("Put the pills back in their places")); }
            if all.len() > 1 {
                line(place);
                let one = all.iter().any(|s| s.0 == only);
                let _ = AppendMenuW(place, if one { MF_STRING } else { MF_CHECKED }, SCREEN, &words::h("On every screen"));
                for (i, (n, r)) in all.iter().enumerate() { let _ = AppendMenuW(place, if *n == only { MF_CHECKED } else { MF_STRING }, SCREEN + 1 + i, &HSTRING::from(f("Only on screen {}, {} \u{D7} {}{}", &[&(i + 1), &(r.right - r.left), &(r.bottom - r.top), &(if (r.left, r.top) == (0, 0) { ", the main one" } else { "" })]))); }
            }
            let _ = AppendMenuW(own, MF_POPUP, place.0 as usize, &words::h("Position"));
        }
        let (setups, worn) = with(|a| (a.settings.profiles.iter().map(|p| p.0.clone()).collect::<Vec<_>>(), a.settings.profile.clone())).unwrap_or_default();
        if let Ok(all) = CreatePopupMenu() {
            for (i, n) in setups.iter().enumerate() { let _ = AppendMenuW(all, if *n == worn { MF_CHECKED } else { MF_STRING }, SETUP + i, &HSTRING::from(label(n))); }
            if !setups.is_empty() { line(all); }
            add(all, 57, words::t("Save this one\u{2026}"));
            let _ = AppendMenuW(own, MF_POPUP, all.0 as usize, &words::h("Profiles"));
        }
        choice(own, 8);
        let silent = with(|a| a.settings.silent.clone()).unwrap_or_default();
        if let (false, Ok(sub)) = (silent.is_empty(), CreatePopupMenu()) {
            for (i, s) in silent.iter().enumerate() { let _ = AppendMenuW(sub, MF_CHECKED, SILENT + i, &HSTRING::from(label(&setup::silence(s)))); }
            let _ = AppendMenuW(own, MF_POPUP, sub.0 as usize, &words::h("Silenced apps"));
        }
        add(own, 38, words::t("Notes"));
        if let Some(o) = &*update::NEW.lock().unwrap() { let _ = AppendMenuW(own, MF_STRING, 59, &HSTRING::from(f("Update to Gumdrop {}", &[&o.version]))); }
        add(own, 18, words::t("Settings"));
        add(own, 2, words::t("Quit and bring back the Windows taskbar"));
        let _ = SetForegroundWindow(h); // without this the menu stays open when you click elsewhere
        let pick = meanwhile(|| TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, None, h, None));
        let _ = DestroyMenu(m);
        match (pick.0, under) {
            (n, Under::App(..)) if n as usize >= PROFILE => { if let Some(p) = profiles.get(n as usize - PROFILE) { with(|a| a.toggle_pin(&p.app)); } }
            (n, Under::App(i, _)) if n as usize >= FOLDER => { if let Some(o) = others.get(n as usize - FOLDER) { with(|a| a.put_with(&i.app, &o.0)); } }
            (n, Under::Folder(_, apps)) if n as usize >= FOLDER => { if let Some(o) = apps.get(n as usize - FOLDER) { with(|a| a.part(std::slice::from_ref(o))); } }
            (19, Under::Folder(f, _)) => { with(|a| a.name_folder(f)); }
            (n @ 94..=95, Under::Note(app, name)) => { with(|a| a.silence(app, name, if n == 94 { 60 } else { 0 })); }
            (96, Under::Note(app, _)) => { with(|a| a.unsilence(|s| s.app.eq_ignore_ascii_case(&app))); }
            (n, _) if (SILENT..SILENT + silent.len()).contains(&(n as usize)) => { let app = &silent[n as usize - SILENT].app; with(|a| a.unsilence(|s| s.app == *app)); }
            (14, Under::Folder(_, apps)) => { with(|a| a.part(&apps)); }
            (3, Under::App(i, _)) => { with(|a| a.toggle_pin(&i.app)); }
            (n @ 7..=8, Under::App(i, _)) => { with(|a| a.start(h, &i, n == 8)); }
            (9, Under::App(_, windows)) => { with(|a| for w in windows { a.close_window(w); }); }
            (15, _) => if pids.into_iter().map(shell::end).filter(|r| r.is_err()).count() > 0 { with(|a| a.tell(t("Windows does not let me end that one").into())); },
            (4, Under::File(p)) => { ShellExecuteW(None, None, w!("explorer.exe"), &HSTRING::from(format!("/select,\"{p}\"")), None, SW_SHOWNORMAL); }
            (5, Under::File(p)) => { with(|a| a.unkeep(&p)); }
            (6, _) => { with(App::everywhere); }
            (39, Under::Bin(_)) => widgets::empty_bin(),
            (n, _) if (PLACE..PLACE + 4).contains(&(n as usize)) => { with(|a| { let name = a.find(h).map_or(String::new(), |f| a.bars[f.0].name.clone()); a.stand(&name, store::EDGES[n as usize - PLACE].0) }); }
            (n, _) if (SCREEN..=SCREEN + all.len()).contains(&(n as usize)) => { with(|a| a.only_on((n as usize - SCREEN).checked_sub(1).map(|i| all[i].0.clone()).unwrap_or_default())); }
            (n @ 10..=13, _) => { with(|a| a.resize(SIZES[n as usize - 10].0)); }
            (36, Under::App(i, _)) => { with(|a| a.ask_file(Ask::Icon(i.app))); }
            (37, Under::App(i, _)) => { with(|a| a.wear_icon(&i.app, None)); }
            (n, _) if (BRIEFS..BRIEFS + board::BRIEF.len()).contains(&(n as usize)) => { with(|a| if let Some(b) = board::BRIEF.get(n as usize - BRIEFS) { a.toggle_number(b.0.into()) }); }
            (n, _) if (CHOICE..CHOICE + CHOICES.len()).contains(&(n as usize)) => { with(|a| a.choose(n as usize - CHOICE)); }
            (n, _) if (SETUP..SETUP + setups.len()).contains(&(n as usize)) => { with(|a| a.open_profile(&setups[n as usize - SETUP])); }
            (57, _) => { with(|a| { if a.searching.is_none() { a.toggle_search(); } if a.searching.is_some() { a.search.ask(&words::begin("save profile ")); a.draw_search(); } }); }
            (n, _) if (TRAY..TRAY + icons.len()).contains(&(n as usize)) => { with(|a| a.keep_icon(icons[n as usize - TRAY].0.clone())); }
            (2, _) => PostQuitMessage(0),
            (18, _) => { with(App::open_setup); }
            (38, _) => { with(App::open_notes); }
            (59, _) => { with(App::update); }
            (58, _) => { with(|a| a.place_home(at)); }
            (n @ 90..=92, _) => { with(|a| a.show_island(at, n as usize - 90)); }
            (93, _) => { with(|a| a.same_everywhere(at)); }
            (16, _) => desks::add(),
            (17, _) => desks::close(),
            (n, Under::Desks(d)) if n as usize >= LISTED => desks::go(&d, n as usize - LISTED),
            (n, Under::Start) if n as usize >= LISTED => if let Some(l) = links.iter().flatten().nth(n as usize - LISTED) { ShellExecuteW(None, None, &HSTRING::from(l.1.as_path()), None, None, SW_SHOWNORMAL); },
            (n, Under::App(i, _)) if n as usize >= LISTED => if let Some(x) = lists.iter().flat_map(|g| &g.items).nth(n as usize - LISTED) { x.open(&i.app, h) },
            _ => {}
        }
    }
}

unsafe extern "system" fn island(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE => {
            tell_leave(h);
            with(|a| {
                if a.slide() { return }
                if let Some((b, _)) = a.find(h) { let at = local(l, a.bars[b].scale, LIP); a.aim(h, Some(at)); a.turn_card(b, h, at.0); }
                a.carry(l);
                a.drag_seek(h, l);
                if a.turning { a.turn(h, l); }
                let hit = if a.turning { Hit::Loud } else if a.seek.is_some() { Hit::Seek } else { a.hit(h, l) };
                a.hovered(h, hit)
            });
            if let Some(p) = with(|a| a.pulled(h, l)).flatten() { let _ = ReleaseCapture(); meanwhile(|| stash::carry(&p)); }
        }
        WM_MOUSELEAVE => { with(|a| { if let Some(c) = &mut a.card { c.mouse(None); } if a.seek.is_some() || a.turning { return } if a.day.typing.is_none() { a.set_open(None); } a.aim(h, None); a.hovered(HWND::default(), Hit::None) }); }
        WM_LBUTTONDOWN => { SetCapture(h); with(|a| a.press(h, l)); }
        WM_LBUTTONUP => {
            let click = with(|a| a.let_go(h, l)).unwrap_or(false);
            let _ = ReleaseCapture();
            tell_leave(h); // the song line can be let go outside
            let (shift, control) = (w.0 & MK_SHIFT.0 as usize != 0, w.0 & MK_CONTROL.0 as usize != 0);
            if click { with(|a| { let hit = a.hit(h, l); if matches!(hit, Hit::App(_)) && shift { a.start_at(h, hit, control) } else { a.click(h, hit) } }); }
        }
        WM_MBUTTONUP => { with(|a| { let hit = a.hit(h, l); a.start_at(h, hit, false) }); }
        WM_CHAR => { with(|a| a.typed(w.0 as u16)); }
        WM_KILLFOCUS => { with(|a| { if a.keyed.is_some_and(|k| k.0 == h) { a.keyed = None; a.hovered(HWND::default(), Hit::None); } }); with(|a| if a.day.typing.take().is_some() { if a.hover.0 != h { a.set_open(None); } a.draw_all(Kind::Pill); }); }
        // Another window took the mouse in the middle of a press.
        WM_CAPTURECHANGED => { with(|a| { a.put_down(); a.pressed = (HWND::default(), Hit::None); a.drag = None; a.seek = None; a.turning = false; a.held = None; a.draw_all(Kind::Apps); }); }
        WM_RBUTTONUP => { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); match with(|a| { let hit = a.hit(h, l); (hit, if let Hit::Tray(i) = hit { a.kept.get(i).map(|k| k.0.clone()) } else { None }) }) { Some((_, Some(icon))) => icon.right(), Some((hit, _)) => menu(h, hit, p), _ => {} } }
        WM_KEYDOWN => { if let Some((hit, p)) = with(|a| a.key(h, VIRTUAL_KEY(w.0 as u16))).flatten() { menu(h, hit, p) } }
        WM_GETOBJECT if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId => return access::answer(h, w, l),
        WM_MOUSEWHEEL => { with(|a| { let up = (w.0 >> 16) as i16 > 0; if a.find(h).is_some_and(|f| f.1 == Kind::Pill) { a.scroll(h, up) } else if a.hover == (h, Hit::Status) { a.louder(up) } else if a.hover == (h, Hit::Desks) { let at = a.desks.at; if let Some(to) = if up { at.checked_sub(1) } else { Some(at + 1) } { desks::go(&a.desks, to); } } }); }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        MSG_APPBAR if w.0 as u32 == ABN_FULLSCREENAPP => { with(App::refresh); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn control(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_COPYDATA && BESIDE.load(SeqCst) { let c = &*(l.0 as *const COPYDATASTRUCT); if c.dwData == 1 && !c.lpData.is_null() { let d = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize); with(|a| { tray::record(&mut a.tray.lock().unwrap(), d); }); with(App::read_kept); return LRESULT(1) } }
    // And a device that connects: its sign, its name and its battery, because a test has no Bluetooth.
    if m == WM_COPYDATA && BESIDE.load(SeqCst) { let c = &*(l.0 as *const COPYDATASTRUCT); if c.dwData == 2 && !c.lpData.is_null() {
        let s = String::from_utf8_lossy(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)).into_owned();
        let mut w = s.split('|');
        let (sign, name, battery) = (w.next().unwrap_or(""), w.next().unwrap_or("").to_string(), w.next().and_then(|b| b.parse().ok()));
        let each: airpods::Each = std::array::from_fn(|_| w.next().and_then(|b| b.parse().ok()));
        let Some(sign) = ["\u{E7F6}", "\u{E7F5}", "\u{E962}", "\u{E92E}", "\u{E7FC}", "\u{E8EA}"].into_iter().find(|s| *s == sign) else { return LRESULT(0) };
        with(|a| { { let mut s = a.status.lock().unwrap(); s.paired.known = true; s.paired.all.retain(|d| d.name != name); s.paired.all.push(blue::Device { id: name.clone(), name, sign, on: true, sound: false, battery, thing: Default::default(), each }); } a.told = None; a.status_changed(); let d = a.panel.status.paired.all.last().cloned(); if let (Some(d), true) = (d, a.told.is_none()) { a.present(&d); } });
        return LRESULT(1) } }
    // A look that was opened from its file.
    if m == WM_COPYDATA { let c = &*(l.0 as *const COPYDATASTRUCT); if c.dwData == LOOK && !c.lpData.is_null() {
        let p: Vec<u16> = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize).chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        with(|a| a.read_look(String::from_utf16_lossy(&p).into())); return LRESULT(1) } }
    // And a message from an app: its id, the title and the text.
    if m == WM_COPYDATA && BESIDE.load(SeqCst) { let c = &*(l.0 as *const COPYDATASTRUCT); if c.dwData == 3 && !c.lpData.is_null() {
        let s = String::from_utf8_lossy(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)).into_owned();
        let mut w = s.split('|').map(String::from);
        let (app, title, body) = (w.next().unwrap_or_default(), w.next().unwrap_or_default(), w.next().unwrap_or_default());
        with(|a| { let id = 1 + a.notes.len() as u32; let code = notes::code(&format!("{title} {body}")); a.inbox.lock().unwrap().push(Note { app, title, body, code, id, ..Default::default() }); a.receive(); });
        return LRESULT(1) } }
    if m == WM_COPYDATA { if let Some(mut n) = agent::heard(l) { with(|a| { // The agent's own short-lived program writes English.
        let asks = n.title.ends_with(" needs you");
        if let Some(name) = n.title.strip_suffix(" needs you") { n.title = f("{} needs you", &[&name]); } else if let Some(name) = n.title.strip_suffix(" is done") { n.title = f("{} is done", &[&name]); }
        a.inbox.lock().unwrap().push(n); a.receive(); if a.note == a.notes.len().checked_sub(1) { a.signal(asks.then_some(AMBER)); } }); } return LRESULT(1) }
    // The tests send these here, because next to a bar in use there is no tray of our own.
    if BESIDE.load(SeqCst) && tray::sign(m, w.0, l.0) { with(App::read_signs); return LRESULT(0) }
    if m == WM_POWERBROADCAST && w.0 as u32 == PBT_POWERSETTINGCHANGE { let s = &*(l.0 as *const windows::Win32::System::Power::POWERBROADCAST_SETTING); if s.PowerSetting == windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE { DARK.store(s.Data[0] == 0, SeqCst); }
        // Windows says how bright it is once at the start, which is no news. A monitor on a cable never tells.
        if s.PowerSetting == windows::Win32::System::SystemServices::GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS { let v = s.Data[0]; with(|a| if a.light.replace(v).is_some_and(|o| o != v) && a.panel.open.is_none() { a.mention(f("Brightness {}%", &[&v]), "\u{E706}") }); }
        return LRESULT(1) }
    if m == WM_ENDSESSION && w.0 != 0 && !BESIDE.load(SeqCst) { shell::give_back_at_shutdown(); return LRESULT(0) }
    if m == MSG_QUIT { let _ = EndMenu(); PostQuitMessage(0); return LRESULT(0) } // an open menu would keep it running
    // Outside of `with`, which skips this message when it comes while the bars are being built. The timer looks again once the screens have settled.
    if m == WM_DISPLAYCHANGE { SetTimer(Some(h), TIMER_SCREENS, 2000, None); }
    // Outside of `with`, because a menu runs until it is closed.
    if m == MSG_KEY { if let Some((h, hit, p)) = with(|a| { let m = a.asks_menu(w.0, l.0 as usize)?; a.call(a.find(m.0)?.0); Some(m) }).flatten() { focus(h); menu(h, hit, p); return LRESULT(0) } }
    with(|a| match m {
        WM_TIMER => match w.0 {
            TIMER_CLOCK => { a.count_time(GetForegroundWindow()); a.count_work(); if let Some(u) = &mut a.usage { u.minute(); } a.read_bin(); a.read_language(); a.read_numbers(); a.read_devices(); a.draw_all(Kind::Clock); if a.playing().is_none() { a.say(); } a.arm_clock(); a.draw_board(); a.update_alone(); let now = calendar::now(); a.unsilence(|s| s.until != 0 && s.until <= now); }
            // Goes on until they fit, so a build that failed is tried again.
            TIMER_SCREENS => if a.outdated() { let _ = a.build(); } else { let _ = KillTimer(Some(h), TIMER_SCREENS); },
            TIMER_LYRIC => { a.draw_all(Kind::Pill); a.arm_lyric(); }
            TIMER_HOVER => { let _ = KillTimer(Some(h), TIMER_HOVER); if a.quiet() && a.find(a.hover.0).is_some_and(|f| f.1 == Kind::Pill) { a.set_open(Some(a.hover.0)); } }
            TIMER_TICK => a.tick(),
            TIMER_UPDATE => { SetTimer(Some(h), TIMER_UPDATE, 6 * 3_600_000, None); if !a.settings.has(update::OFF) { update::look(h, MSG_UPDATE); } }
            // A login code counts down in steps of a second.
            TIMER_NOTE if a.note.is_some() && a.note_until.is_some_and(|t| t > Instant::now()) => a.draw_all(Kind::Pill),
            // A device stays while the mouse is on it, and so does the offer to open an app again.
            TIMER_NOTE if a.find(a.hover.0).is_some_and(|f| f.1 == Kind::Pill && (a.carded(f.0) || a.told.is_some() && a.reopen.is_some())) => a.arm_note(1_500),
            TIMER_NOTE => a.hush(),
            TIMER_CARD => if a.card.is_none() { let _ = KillTimer(Some(h), TIMER_CARD); } else if !a.moving && a.card.as_ref().is_some_and(card::Card::moved) { a.draw_all(Kind::Pill); },
            TIMER_CLIP => { let _ = KillTimer(Some(h), TIMER_CLIP); let to = h.0 as usize; if clip::remember(&mut a.history, calendar::now(), move || { let _ = PostMessageW(Some(HWND(to as _)), MSG_SHOT, WPARAM(0), LPARAM(0)); }).is_err() { SetTimer(Some(h), TIMER_CLIP, 250, None); } else if a.read_numbers() { a.draw_all(Kind::Clock); } }
            TIMER_SOUND => a.hear(),
            TIMER_LANGUAGE => { let _ = KillTimer(Some(h), TIMER_LANGUAGE); a.read_language(); }
            // Without a song nothing in the open pill changes by the second. A countdown has its own timer.
            TIMER_PROGRESS => if a.playing().is_some() { if let Some((b, k)) = a.open.and_then(|h| a.find(h)) { a.draw(b, k); } },
            TIMER_PEEK => a.open_peek(),
            TIMER_PICK => a.pick_colour(),
            TIMER_UNPEEK => a.close_peek(),
            TIMER_AWAY => a.leave_edge(),
            TIMER_SHUT => a.offer(),
            TIMER_CALLED => a.dismiss(),
            TIMER_AWAKE => a.keep_awake(None),
            TIMER_REEL => a.next_frame(),
            TIMER_JOIN => a.rested(),
            TIMER_BIN => { let _ = KillTimer(Some(h), TIMER_BIN); a.read_bin(); }
            TIMER_FRAME => if a.moving || a.canvas.motion.awake() { a.animate(); a.step(); },
            TIMER_SECOND => { a.draw_all(Kind::Clock); a.arm_second(); }
            _ => {}
        },
        WM_TIMECHANGE => { a.read_numbers(); a.draw_all(Kind::Clock); a.say(); a.arm_clock(); }
        MSG_MEDIA => a.media_changed(),
        MSG_STATUS => a.status_changed(),
        MSG_TRAY if w.0 == 1 => a.read_signs(),
        MSG_TRAY => { a.read_kept(); a.draw_panel(); }
        MSG_NOTE => a.receive(),
        MSG_UPDATE if w.0 == update::CLICKED || w.0 == update::READY => if w.0 == update::CLICKED || a.free() { a.replace() }, // someone may have come back while it was on its way
        MSG_UPDATE if w.0 == update::LOOKED => a.draw_setup(),
        MSG_UPDATE if w.0 == update::FAILED => a.tell(t("The update did not arrive").into()),
        MSG_UPDATE => {
            let Some(o) = update::NEW.lock().unwrap().clone() else { return };
            let body = if !update::installed() { t("Click to see it on GitHub") } else if a.settings.has(update::ALONE) && o.alone(&a.settings.tried) { t("Installs by itself later, or click") } else { t("Click to install it") };
            a.inbox.lock().unwrap().push(Note { title: f("Gumdrop {} is out", &[&o.version]), body: body.into(), sign: "\u{E896}", app: update::SENDER.into(), ..Default::default() });
            a.receive();
        }
        MSG_PICTURE => a.take_file(),
        MSG_REEL => a.take_reel(),
        MSG_DESKS => { let d = desks::read(); if d != a.desks { a.desks = d; a.draw_all(Kind::Apps); a.refresh(); } }
        MSG_BOARD => {
            if a.read_numbers() { a.draw_all(Kind::Clock); }
            if a.open.is_some() { { let d = a.board_data.lock().unwrap(); a.day.next(d.events(), calendar::now()); (a.day.weather, a.day.hours) = (d.weather().clone(), d.hours().to_vec()); } a.draw_all(Kind::Pill); }
            a.draw_board();
        }
        // Programs copy in several steps, so wait until they are done.
        WM_CLIPBOARDUPDATE => { SetTimer(Some(h), TIMER_CLIP, 80, None); }
        WM_POWERBROADCAST => a.draw_all(Kind::Clock),
        // Deleting many files says so for each of them.
        MSG_SHOT => { clip::collect(&mut a.history); a.say(); }
        MSG_USED => a.read_used(w.0 == 1),
        MSG_BIN => { SetTimer(Some(h), TIMER_BIN, 400, None); }
        MSG_BINNED => if a.bin != (w.0 as i64, l.0 as i64) { a.bin = (w.0 as i64, l.0 as i64); a.draw_all(Kind::Apps); a.say(); },
        MSG_FILM => a.recorded(),
        MSG_KEY if w.0 == keys::SEARCH => a.toggle_search(),
        // Now, and not in the hook, because there the key has not changed anything yet.
        MSG_KEY if w.0 == keys::CAPS => a.mention(if GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0 { t("Caps Lock is on") } else { t("Caps Lock is off") }.into(), "\u{E752}"),
        MSG_KEY if w.0 == keys::SOUND => match VIRTUAL_KEY(l.0 as u16) { VK_VOLUME_MUTE => a.use_panel(panel::Hit::Mute), k => a.louder(k == VK_VOLUME_UP) },
        MSG_KEY if (keys::PICK..=keys::MENU).contains(&w.0) => a.shortcut(w.0, l.0 as usize),
        MSG_KEY if w.0 == keys::LANGUAGE => a.arm_language(),
        MSG_KEY => a.switch(w.0, l.0 as u16),
        MSG_FOUND => if a.searching.is_some() { a.search.update(); a.draw_search(); },
        // One icon per message, so a key press can slip in between.
        MSG_ICON => if let Some(b) = a.searching.and_then(|i| a.bars.get(i)) { let s = b.scale; if a.search.load_icon(&a.canvas, s) { a.draw_search(); } },
        WM_DISPLAYCHANGE => { let _ = a.build(); }
        WM_SETTINGCHANGE if w.0 as u32 == SPI_SETDESKWALLPAPER.0 => {
            for b in &mut a.bars { b.wall = shell::palette(b.area); }
            a.restyle();
        }
        WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => { let now = look::system(); if now != a.system { a.system = now; a.restyle(); } let dark = look::dark(); if dark != a.panel.dark { a.panel.dark = dark; if a.read_numbers() { a.draw_all(Kind::Clock); } a.draw_panel(); } }
        _ if m == a.taskbar_created && tray::ASKED.swap(false, SeqCst) => {}
        _ if m == a.taskbar_created => { shell::hide_taskbar(); let _ = a.build(); } // Explorer restarted
        _ if m == a.shell_hook => {
            let (code, win) = (w.0 as u32 & 0x7FFF, HWND(l.0 as _));
            match (code, w.0 as u32 & 0x8000 != 0) {
                (6, true) => { if win != a.active && !a.flashing.contains(&win) { a.flashing.push(win); for b in 0..a.bars.len() { a.canvas.motion.window = a.bars[b].islands[0].0 as isize; for i in a.items(b).iter().filter(|i| i.windows.contains(&win)) { a.canvas.motion.knock(JUMP, i.id, 150.); } } a.draw_all(Kind::Apps); } }
                // A title change matters only for a window that had no title when it was created.
                (6, false) if a.windows.iter().any(|x| x.hwnd == win) => if a.settings.has("names") { a.draw_all(Kind::Apps) },
                (1 | 2 | 4 | 6 | 16 | 53 | 54, _) => a.refresh(), // 53 and 54: a window goes fullscreen and comes back
                _ => {}
            }
        }
        _ => {}
    });
    DefWindowProcW(h, m, w, l)
}

unsafe extern "system" fn search_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let row = |a: &App| a.searching.and_then(|i| { let (x, y) = local(l, a.bars.get(i)?.scale, SHADE); a.search.row(x, y) });
    let voice = |l: LPARAM| with(|a| a.searching.and_then(|i| a.bars.get(i)).is_some_and(|b| { let (x, y) = local(l, b.scale, SHADE); inside(&search::VOICE, x, y) })).unwrap_or(false);
    match m {
        WM_KEYDOWN => { with(|a| {
            match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => return a.close_search(),
                VK_RETURN => return a.search_go(),
                VK_DOWN => a.search.step(0, 1),
                VK_UP => a.search.step(0, -1),
                VK_TAB => a.search.step(1, 1),
                VK_LEFT => a.search.step(-1, 0),
                VK_RIGHT => a.search.step(1, 0),
                _ => return,
            }
            a.draw_search();
        }); }
        WM_CHAR if w.0 == 16 => { with(App::pin); } // Ctrl+P
        WM_MOUSEWHEEL => { with(|a| { a.search.wheel(if (w.0 >> 16) as i16 > 0 { -1 } else { 1 }); a.draw_search(); }); }
        WM_CHAR if !matches!(w.0, 9 | 13 | 27) => { with(|a| { a.search.typed(w.0 as u16); a.draw_search(); }); }
        WM_MOUSEMOVE => { let v = voice(l); with(|a| {
            if v != a.search.over { a.search.over = v; a.draw_search(); }
            if let Some(r) = row(a).filter(|r| *r != a.search.at) { a.search.at = r; a.search.sure = false; a.draw_search(); }
        }); }
        WM_LBUTTONUP => {
            if voice(l) { press(&[VK_LWIN, VK_H]); } // Windows' own voice typing, which writes where the keyboard does
            else { with(|a| if let Some(r) = row(a) { a.search.at = r; a.search_go(); }); }
        }
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => { with(App::close_search); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn panel_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hit = |a: &App| a.panel.open.and_then(|i| a.bars.get(i)).map_or(panel::Hit::None, |b| { let (x, y) = local(l, b.scale, SHADE); a.panel.hit(x, y) });
    let icon = || with(|a| match hit(a) { panel::Hit::Tray(i) => a.panel.icons.get(i).cloned(), _ => None }).flatten();
    match m {
        WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => { with(App::panel_back); }
        WM_CHAR if !matches!(w.0, 9 | 27) => { with(|a| a.panel_typed(w.0 as u16)); }
        WM_MOUSEWHEEL => { with(|a| if a.panel.page != panel::Page::Main { a.panel.wheel((w.0 >> 16) as i16 > 0); a.draw_panel(); }); }
        WM_MOUSEMOVE => {
            tell_leave(h);
            with(|a| { if let Some(b) = a.panel.open { let at = local(l, a.bars[b].scale, SHADE); a.aim(h, Some(at)); } let n = hit(a); if a.panel.drag != panel::Hit::None { a.use_panel(n) } else if n != a.panel.hover { a.panel.hover = n; a.draw_panel() } });
        }
        WM_MOUSELEAVE => { with(|a| { a.aim(h, None); a.panel.hover = panel::Hit::None; a.draw_panel(); }); }
        WM_LBUTTONDOWN => { with(|a| { let n = hit(a); if matches!(n, panel::Hit::Volume(_) | panel::Hit::Brightness(_) | panel::Hit::Level(..)) { a.panel.drag = n; SetCapture(h); a.use_panel(n); } else { a.panel.down = n; a.draw_panel(); } }); }
        WM_LBUTTONUP => {
            let down = with(|a| { let d = std::mem::replace(&mut a.panel.down, panel::Hit::None); a.draw_panel(); d });
            let dragged = with(|a| std::mem::replace(&mut a.panel.drag, panel::Hit::None)).is_some_and(|d| d != panel::Hit::None);
            if dragged { let _ = ReleaseCapture(); } else if let Some(i) = icon() { i.left() } else {
                // A row or an app's line counts only when it was also pressed, so a double click on the way in joins nothing and makes nothing loud.
                with(|a| { let n = hit(a); if !matches!(n, panel::Hit::Line(_) | panel::Hit::Close(_) | panel::Hit::Level(..)) || down == Some(n) { a.use_panel(n) } });
            }
        }
        WM_LBUTTONDBLCLK => if let Some(i) = icon() { i.double() },
        WM_RBUTTONUP => if let Some(i) = icon() { i.right() },
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => { with(App::close_panel); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn board_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hit = |a: &App| a.board.open.and_then(|i| a.bars.get(i)).map_or(board::Hit::None, |b| { let (x, y) = local(l, a.board_scale(b), SHADE); a.board.hit(&a.settings, x, y) });
    match m {
        WM_KEYDOWN => { with(|a| {
            match VIRTUAL_KEY(w.0 as u16) {
                VK_ESCAPE => return a.close_board(),
                VK_LEFT => a.board.go(-1),
                VK_RIGHT => a.board.go(1),
                VK_UP => a.board.go(-7),
                VK_DOWN => a.board.go(7),
                VK_PRIOR => a.board.month(-1),
                VK_NEXT => a.board.month(1),
                VK_HOME => a.board.today(),
                _ => return,
            }
            a.draw_board();
        }); }
        WM_MOUSEMOVE => {
            tell_leave(h);
            with(|a| { let n = hit(a); if n != a.board.hover { a.board.hover = n; a.draw_board() } });
        }
        WM_MOUSELEAVE => { with(|a| { a.board.hover = board::Hit::None; a.draw_board(); }); }
        WM_LBUTTONUP | WM_RBUTTONUP => { with(|a| { let n = hit(a); a.use_board(n, m == WM_RBUTTONUP) }); }
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => { with(App::close_board); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn setup_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let hit = |a: &App| a.setup_bar().map_or(setup::Hit::None, |b| { let (x, y) = local(l, b.scale, SHADE); a.setup.hit(&a.settings, x, y) });
    let mouse = || { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); p };
    match m {
        WM_KEYDOWN => { with(|a| a.setup_key(VIRTUAL_KEY(w.0 as u16))); }
        WM_MOUSEWHEEL => { with(|a| { a.setup.wheel(&a.settings, (w.0 >> 16) as i16 > 0); a.draw_setup(); }); }
        WM_MOUSEMOVE => {
            tell_leave(h);
            with(|a| {
                if let Some((x, y)) = a.setup.held {
                    let (p, e) = (mouse(), a.setup_bar().map_or(0, |b| (SHADE * b.scale).round() as i32));
                    a.setup.at = Some((p.x - x, p.y - y));
                    let _ = SetWindowPos(h, None, p.x - x - e, p.y - y - e, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    return
                }
                if let Some(s) = a.setup_bar().map(|b| b.scale) { a.aim(h, Some(local(l, s, SHADE))); }
                let n = hit(a);
                let was = std::mem::replace(&mut a.setup.hover, n);
                if a.setup.slide.is_some() { a.use_setup(n) } else if n != was { a.draw_setup() }
            });
        }
        WM_MOUSELEAVE => { with(|a| { a.aim(h, None); a.setup.hover = setup::Hit::None; a.draw_setup(); }); }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(h);
            with(|a| {
                let n = hit(a);
                a.setup.key = None;
                match n {
                    setup::Hit::Slide(p, _) => { a.setup.slide = Some(p); a.use_setup(n) }
                    setup::Hit::Drag => { let (p, at) = (mouse(), a.setup.at.unwrap_or_default()); a.setup.held = Some((p.x - at.0, p.y - at.1)); }
                    _ => a.setup.down = n,
                }
                a.draw_setup();
            });
        }
        WM_LBUTTONUP => {
            with(|a| { let (n, d) = (hit(a), std::mem::replace(&mut a.setup.down, setup::Hit::None)); if d == n && a.setup.slide.is_none() { a.use_setup(n); } a.draw_setup(); });
            let _ = ReleaseCapture();
        }
        // Also when another window took the mouse in the middle of a drag.
        WM_CAPTURECHANGED => { with(|a| { a.setup.held = None; a.setup.down = setup::Hit::None; if let Some(s) = a.setup.slide.take() { a.saved(); if s == setup::Slide::Blur { a.worn = Default::default(); a.hang(); a.draw_all(Kind::Pill); } } a.draw_setup(); }); }
        WM_GETOBJECT if l.0 as i32 == windows::Win32::UI::Accessibility::UiaRootObjectId => return access::answer(h, w, l),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn switcher_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = |a: &App| local(l, a.bars[a.here()].scale, 0.);
    match m {
        WM_MOUSEMOVE => { tell_leave(h); with(|a| {
            let (x, y) = at(a);
            let over = a.switcher.card_at(x, y).filter(|i| inside(&a.switcher.cross(*i), x, y));
            if over != a.switcher.over { a.switcher.over = over; a.draw_switcher(false); }
        }); }
        WM_MOUSELEAVE => { with(|a| if a.switcher.open && a.switcher.over.take().is_some() { a.draw_switcher(false); }); }
        WM_LBUTTONUP => { with(|a| {
            let (x, y) = at(a);
            let Some(i) = a.switcher.card_at(x, y) else { return };
            if inside(&a.switcher.cross(i), x, y) { a.close_window(a.switcher.shown[i].hwnd) } else { a.switcher.at = i; a.end_switch(true); }
        }); }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

unsafe extern "system" fn peek_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let at = |a: &App| { let s = a.peeking.and_then(|p| a.find(p.0)).map_or(1., |f| a.bars[f.0].scale); local(l, s, 0.) };
    match m {
        WM_MOUSEMOVE => {
            tell_leave(h);
            with(|a| {
                let _ = KillTimer(Some(a.control), TIMER_UNPEEK);
                let (x, y) = at(a);
                let card = a.peek.card_at(x, y);
                let over = card.filter(|i| inside(&a.peek.cross(*i), x, y));
                if (card.unwrap_or(usize::MAX), over) != (a.peek.at, a.peek.over) { (a.peek.at, a.peek.over) = (card.unwrap_or(usize::MAX), over); a.draw_peek(false); }
            });
        }
        WM_MOUSELEAVE => { with(|a| { (a.peek.at, a.peek.over) = (usize::MAX, None); a.draw_peek(false); SetTimer(Some(a.control), TIMER_UNPEEK, 260, None); }); }
        WM_LBUTTONUP | WM_MBUTTONUP => { with(|a| {
            let (x, y) = at(a);
            let Some(i) = a.peek.card_at(x, y) else { return };
            let to = a.peek.shown[i].hwnd;
            if m == WM_MBUTTONUP || inside(&a.peek.cross(i), x, y) { a.close_window(to) } else { a.close_peek(); bring(to); }
        }); }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

unsafe extern "system" fn edge_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE => { tell_leave(h); with(|a| if let Some(b) = a.bars.iter().position(|b| b.brink == h) { a.brink = Some(b); a.come(b); }); }
        WM_MOUSELEAVE => { with(|a| a.brink = None); }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn glass_box(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEMOVE => { with(App::draw_loupe); }
        WM_LBUTTONUP => { with(|a| a.end_picker(true)); }
        WM_KEYDOWN if w.0 as u16 == VK_RETURN.0 => { with(|a| a.end_picker(true)); }
        WM_KEYDOWN if w.0 as u16 == VK_ESCAPE.0 => { with(|a| a.end_picker(false)); }
        // One pixel at a time, which a hand on a mouse cannot do.
        WM_KEYDOWN => {
            let (x, y) = match VIRTUAL_KEY(w.0 as u16) { VK_LEFT => (-1, 0), VK_RIGHT => (1, 0), VK_UP => (0, -1), VK_DOWN => (0, 1), _ => return LRESULT(0) };
            let mut p = POINT::default();
            if GetCursorPos(&mut p).is_ok() { let _ = SetCursorPos(p.x + x, p.y + y); }
        }
        WM_RBUTTONUP => { with(|a| a.end_picker(false)); }
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => { with(|a| a.end_picker(false)); }
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "watch") { shell::watch(args[2].parse().unwrap(), args[3].parse().unwrap()); return Ok(()) }
    if args.get(1).is_some_and(|a| a == "agent") { agent::tell(&args[2..]); return Ok(()) }
    unsafe {
        // For the tests: runs next to a bar that is in use, and leaves the taskbar, the tray, the keys and the edge of the screen alone.
        let beside = args.iter().any(|a| a == "--beside");
        BESIDE.store(beside, SeqCst);
        let look = args.get(1).filter(|a| a.to_lowercase().ends_with(".gumdrop"));
        // Already running, also under its old name, Bar.
        if let (false, Ok(h)) = (beside, FindWindowW(w!("BarControl"), None)) {
            if let Some(p) = look { let p: Vec<u16> = p.encode_utf16().collect(); let d = COPYDATASTRUCT { dwData: LOOK, cbData: p.len() as u32 * 2, lpData: p.as_ptr() as _ }; SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as _), SMTO_ABORTIFHUNG, 1000, None); }
            return Ok(())
        }
        let hub_class = if beside { w!("BarBeside") } else { w!("BarControl") };
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        OleInitialize(None)?; // COM, and dropping files
        let inst = GetModuleHandleW(None)?;
        let cursor = LoadCursorW(None, IDC_ARROW)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(island), hInstance: inst.into(), hCursor: cursor, lpszClassName: w!("BarIsland"), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(control), hInstance: inst.into(), lpszClassName: hub_class, ..Default::default() });
        let hub = CreateWindowExW(Default::default(), hub_class, None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: inst.into(), lpszClassName: w!("BarGhost"), ..Default::default() });
        for (name, f) in [(w!("BarSearch"), search_box as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("BarSwitcher"), switcher_box), (w!("BarPeek"), peek_box), (w!("BarEdge"), edge_box), (w!("BarPanel"), panel_box), (w!("BarBoard"), board_box), (w!("BarSettings"), setup_box)] {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(f), hInstance: inst.into(), hCursor: cursor, style: CS_DBLCLKS, lpszClassName: name, ..Default::default() });
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(glass_box), hInstance: inst.into(), hCursor: LoadCursorW(None, IDC_CROSS)?, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), lpszClassName: w!("BarGlass"), ..Default::default() });
        let glass = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("BarGlass"), &h("Colour picker"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let loupe = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("BarGhost"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let search = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("BarSearch"), &h("Search"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let switch = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BarSwitcher"), &h("Switch window"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let peek = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BarPeek"), &h("Previews"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        for h in [switch, peek] { let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND as *const _ as _, 4); }
        let quick = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("BarPanel"), &h("Quick controls"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let wide = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("BarBoard"), &h("Board"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let options = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW, w!("BarSettings"), &h("Gumdrop settings"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let ghost = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("BarGhost"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(inst.into()), None)?;
        let mut settings = store::load();
        clock::follow(&settings);
        words::follow(&settings);
        startup::follow();
        // Tests have settings of their own, and must not depend on what is pinned on this PC.
        if !(settings.brought && settings.mended) && std::env::var_os("GUMDROP_HOME").is_none() {
            for (p, missed) in spaces::pinned() { if (missed || !settings.brought) && !settings.apps.iter().any(|a| spaces::same(&a.app, &p.app)) { settings.apps.push(p); } }
            if !settings.brought { startup::first(); settings.on.push(update::ALONE.into()); }
            (settings.brought, settings.mended) = (true, true);
            settings.save();
        }
        let inbox = notes::start(hub, MSG_NOTE);
        let (feed, board_data) = board::start(hub, MSG_BOARD, inbox.clone(), MSG_NOTE, settings.clone());
        let (control_status, status) = {
            let (inbox, to) = (inbox.clone(), hub.0 as usize);
            status::start(hub, MSG_STATUS, move |n| { inbox.lock().unwrap().push(n); let _ = PostMessageW(Some(HWND(to as _)), MSG_NOTE, WPARAM(0), LPARAM(0)); })
        };
        let (send, media) = media::start(hub, MSG_MEDIA);
        let mut motion = TRUE;
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut motion as *mut _ as _), Default::default());
        // Big enough for any island. Search and the switcher grow it while they are open.
        let mut canvas = Canvas::new((GetSystemMetrics(SM_CXVIRTUALSCREEN) / 2).max(1200), 420)?;
        canvas.motion.on = motion.as_bool() && !args.iter().any(|a| a == "--still");
        if !beside { shell::take_over_taskbar().map_err(|e| Error::new(E_FAIL, e.to_string()))?; }
        let canvas_size = canvas.size();
        let mut app = App { control: hub, canvas, bars: vec![], edge: if args.iter().any(|a| a == "--top") { Edge::Top } else { settings.edge }, alone: false, beside, desks: desks::read(), keyed: None, brink: None, calm: 0, peek: switcher::Switcher::peek(peek), peeking: None, windows: vec![], active: HWND::default(), recent: vec![], flashing: vec![],
            icons: HashMap::new(), media, send, track: None, cover: None, cover_colours: None, hover: (HWND::default(), Hit::None), stale: vec![], open: None, moving: false, last_frame: Instant::now(),
            small: canvas_size, search: search::Search::new(search, hub, MSG_FOUND), searching: None, switcher: switcher::Switcher::new(switch), timer: None, timer_length: 1., film: None, usage: settings.has("time").then(usage::Usage::new), pomodoro: None, up: false, rang: false,
            pressed: (HWND::default(), Hit::None), drag: None, slide: None, seek: None, turning: false, player: None, gone: vec![], names: Default::default(), signs: HashMap::new(), badges: HashMap::new(), arriving: None, leaving: None, ghost,
            language: Default::default(), panel: panel::Panel::new(quick), status, control_status, tray: if beside { Default::default() } else { tray::start(hub, MSG_TRAY) }, kept: vec![], inbox, notes: vec![], note: None, told: None, reopen: None, seen: HashMap::new(), shut: vec![], called: None, card: None, shown_device: 0, heard: None, drop_here: false, binning: false, busy: false, day: Default::default(), numbers: vec![], held: None,
            setup: setup::Setup::new(options), system: look::system(), picture: None, worn: Default::default(), raw: None, picked: Default::default(), reel: vec![], turn: 0, shown: 0, wound: Default::default(), settings, board: board::Board::new(wide), feed, board_data, history: vec![], used: vec![], light: None, bin: (0, 0), opening: vec![], focus: false, held_back: 0, picker: None, glass, loupe, worked: (0, Instant::now()), note_until: None, melted: None, drift: 0., phase: 1.2, beat: 0., signal: None, meter: None, sound: [0.; 4], loudest: 0., began: Instant::now(),
            shell_hook: RegisterWindowMessageW(w!("SHELLHOOK")), taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")) };
        app.canvas.look = app.settings.look.on(app.system);
        app.build()?;
        if !app.settings.skin.picture.is_empty() { app.hang(); app.draw_all(Kind::Pill); }
        // Known before the quick controls open, so they open at their full height.
        for b in &app.bars { let _ = app.control_status.send(status::Cmd::ReadBrightness(b.monitor.0 as isize)); }
        app.arm_clock();
        app.arm_second();
        APP.set(Some(app));
        let _ = RegisterShellHookWindow(hub);
        // The shell only tells about the window in front, but others can be minimized too.
        unsafe extern "system" fn parked(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { with(App::refresh); }
        windows::Win32::UI::Accessibility::SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, None, Some(parked), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        unsafe extern "system" fn raised(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) { with(|a| a.rise()); }
        windows::Win32::UI::Accessibility::SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(raised), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        with(|a| a.rise()); // one may have come forward since the islands were made
        let _ = AddClipboardFormatListener(hub);
        desks::watch(hub, MSG_DESKS);
        shell::watch_bin(hub, MSG_BIN);
        let to = hub.0 as usize;
        listen::watch(move |first| { let _ = PostMessageW(Some(HWND(to as _)), MSG_USED, WPARAM(first as usize), LPARAM(0)); });
        with(|a| { a.read_bin(); a.update_alone(); let now = calendar::now(); a.unsilence(|s| s.until != 0 && s.until <= now); if let Some(p) = look { a.read_look(p.into()); } });
        let _ = windows::Win32::System::Power::RegisterPowerSettingNotification(HANDLE(hub.0), &windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        with(|a| a.look_at_files());
        if !beside { keys::start(hub, MSG_KEY); SetTimer(Some(hub), TIMER_UPDATE, 60_000, None); } // not at once, so signing in stays quick
        let _ = windows::Win32::System::Power::RegisterPowerSettingNotification(HANDLE(hub.0), &windows::Win32::System::SystemServices::GUID_DEVICE_POWER_POLICY_VIDEO_BRIGHTNESS, DEVICE_NOTIFY_WINDOW_HANDLE);

        let mut m = MSG::default();
        loop {
            let moving = with(|a| { if a.canvas.motion.awake() { a.animate(); } a.moving }).unwrap_or(false);
            if moving {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { break } let _ = TranslateMessage(&m); DispatchMessageW(&m); }
                if m.message == WM_QUIT { break }
                with(App::step);
                let _ = DwmFlush(); // waits for the monitor's next frame
                // On a screen faster than 165 frames a second, half of them look the same and cost half as much. A dragged icon still follows every frame.
                if with(|a| a.last_frame.elapsed() < Duration::from_micros(6000) && a.drag.is_none() && a.slide.is_none()).unwrap_or(false) { let _ = DwmFlush(); }
            } else {
                if !GetMessageW(&mut m, None, 0, 0).as_bool() { break }
                let _ = TranslateMessage(&m); DispatchMessageW(&m);
            }
        }
        pad::close();
        with(|a| if let Some(u) = &mut a.usage { u.save(); });
        with(|a| if !a.beside { for b in &a.bars { SHAppBarMessage(ABM_REMOVE, &mut appbar(b.islands[0])); } });
        drop(APP.take()); // Direct2D crashes if it is freed while the process is already ending
    }
    Ok(()) // the watchdog restores the taskbar
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fullscreen_is_the_whole_monitor() {
        let m = RECT { left: -2560, top: 0, right: 0, bottom: 1440 };
        assert!(covers(&m, &m));
        assert!(!covers(&RECT { bottom: 1388, ..m }, &m));
    }
    #[test] fn pins_come_first() {
        let pin = |a: &str| store::Pin { app: a.into(), name: a.into(), folder: 0 };
        let (pins, windows) = ([pin("mail|"), pin("web|")], [("notes|", true), ("web|", true), ("mail|", false), ("web|", true)]);
        assert_eq!(arrange(&pins, &windows), [(Slot::Pin(0), Some(0)), (Slot::Win(1), Some(1)), (Slot::Win(3), Some(1)), (Slot::Win(0), None)]);
        assert!(pin_id("a") < 0 && pin_id("a") != pin_id("b"));
    }
    #[test] fn a_mark_tells_about_all_windows() {
        let m = |s: &[bool]| mark(s.iter().copied());
        assert_eq!((m(&[]), m(&[true, true]), m(&[true, false]), m(&[false, true])), (Mark::Closed, Mark::Small, Mark::Open, Mark::Open));
    }
    /// Writes the marks to target\\marks-*.bmp: in front, open, minimized, closed, and half-way to minimized.
    #[test] #[ignore] fn marks() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        for s in [1., 1.5] {
            let mut c = Canvas::new(600, 120).unwrap();
            c.hold = true;
            let pal = image::Palette::default();
            let b = c.bitmap(&shell::icon("|C:\\Windows\\explorer.exe", (ICON * s) as i32).unwrap()).unwrap();
            let w = SLOT * 5. + 8.;
            let at = RECT { left: 0, top: 0, right: (w * s) as i32, bottom: (HEIGHT * s) as i32 };
            c.paint(HWND::default(), at, LIP, s, |c| {
                c.plate(rect(0., 0., w, HEIGHT), HEIGHT / 2., LIP, pal)?;
                for (n, m) in [Mark::Open, Mark::Open, Mark::Small, Mark::Closed].into_iter().enumerate() {
                    let x = 4. + SLOT * n as f32;
                    c.picture(&b, rect(x + (SLOT - ICON) / 2., 10., ICON, ICON), 0., 1.)?;
                    draw_mark(c, n as isize, (x, 0.), m, n == 0, n == 1, pal.accent)?;
                }
                c.fill(rect(4. + 15., 35.5, 14., 2.5), 1.25, pal.accent, 1.)?;
                c.dot(4. + SLOT * 4.5, 36.75, 0.5, 1., pal.accent, 1.)
            }).unwrap();
            c.save(&format!("target\\marks-{s}.bmp"));
        }
    }
    fn item(name: bool) -> Item { Item { slot: Slot::Pin(0), id: 0, windows: vec![], app: String::new(), apps: vec![], pin: None, mark: Mark::Closed, name: name.then(String::new) } }
    #[test] fn icons_fit() {
        let all: Vec<Item> = (0..30).map(|i| item(i % 3 == 0)).collect();
        for w in [100., 400., 700.5, 1200.] { let n = fits(48., &all, w); assert!(seat(48., &all, n) + SLOT + 4. <= w && seat(48., &all, n + 1) + SLOT + 4. > w, "{w}"); }
        assert_eq!((fits(48., &all[..5], 9999.), fits(48., &all, 10.)), (5, 0));
        let few = vec![item(false); 3];
        assert_eq!((fits(48., &few, seat(48., &few, 3) + 4.), fits(48., &few, seat(48., &few, 3) + 3.)), (3, 1)); // the count needs a place too
    }
    #[test] fn second_row() {
        let turn = 48. + 3. * SLOT;
        assert_eq!([0, 2, 3, 5].map(|n| folded(turn, 48. + n as f32 * SLOT)), [(48., false), (48. + 2. * SLOT, false), (4., true), (4. + 2. * SLOT, true)]);
        assert_eq!(folded(f32::MAX, 900.), (900., false));
    }
    /// Real screens at the scales people use, with everything on: nothing reaches the pill, and what matters most stays.
    #[test] fn nothing_reaches_the_pill() {
        for (w, h) in [(800, 600), (1024, 768), (1280, 720), (1366, 768), (1920, 1080), (1080, 1920), (2560, 1440), (3440, 1440), (3840, 2160)] { for dpi in [96, 120, 144, 168, 192] { for size in SIZES.map(|s| s.0) {
            let s = scale(RECT { right: w, bottom: h, ..Default::default() }, dpi, size);
            let full = w as f32 / s;
            let (room, fixed) = ((full - OPEN.0) / 2. - GAP * 2., 14. + 3. * 24. + 90. + 28.); // a laptop's signs, and a clock with seconds
            assert!(full > LEAST.0 - 1. && h as f32 / s > LEAST.1 - 1. && fixed <= room, "{w}x{h} {dpi} {size}");
            let wide = [150.; NUMBERS];
            let f = fit(room, fixed, 50., 12, &wide);
            let long = fixed + if f.language { 50. } else { 0. } + if f.icons > 0 { 8. + f.icons as f32 * KEPT } else { 0. } + f.numbers as f32 * (150. + GAP);
            assert!(long <= room && (long + f.spare - room).abs() < 0.1, "{w}x{h} {dpi} {size}: {f:?}");
        } } }
        assert_eq!(fit(900., 200., 50., 2, &[100.; 3]), Fit { numbers: 3, icons: 2, language: true, spare: 900. - 250. - 60. - 318. });
        assert_eq!(fit(230., 200., 50., 2, &[100.; 3]), Fit { numbers: 0, icons: 0, language: false, spare: 30. });
    }
    #[test] fn folders() {
        let pins: Vec<_> = [("a", 1), ("b", 0), ("c", 1), ("d", 2), ("e", 0)].map(|(a, folder)| store::Pin { app: a.into(), name: a.into(), folder }).into();
        let places = vec![(Slot::Win(0), Some(0), vec![0]), (Slot::Pin(1), Some(1), vec![]), (Slot::Win(1), Some(2), vec![1, 2]), (Slot::Pin(3), Some(3), vec![]), (Slot::Win(3), None, vec![3])];
        assert_eq!(foldered(places, &pins), [(Slot::Folder(1), Some(0), vec![0, 1, 2]), (Slot::Pin(1), Some(1), vec![]), (Slot::Pin(3), Some(3), vec![]), (Slot::Win(3), None, vec![3])]);
        let order = |from, to| moved(&pins, from, to).into_iter().map(|p| p.app).collect::<String>();
        assert_eq!((order(0, 4), order(4, 0), order(1, 0), order(0, 1)), ("bdeac".into(), "eacbd".into(), "bacde".into(), "bacde".into()));
    }
    #[test] fn passing_and_stopping() {
        let seats = [0., 44., 88.];
        assert_eq!([10., 40., 50., 52., 90., 96.].map(|x| passed(&seats, 0, x)), [0, 0, 0, 1, 1, 2]);
        assert_eq!([88., 44., 38., 30., -7.].map(|x| passed(&seats, 2, x)), [2, 2, 2, 1, 0]);
    }
    #[test] fn one_place_for_an_app() {
        let w = [("a|", true), ("b|", true), ("a|", true)];
        let p = vec![(Slot::Pin(1), Some(1)), (Slot::Win(0), Some(0)), (Slot::Win(2), Some(0)), (Slot::Win(1), None)];
        assert_eq!(grouped(p, &w), [(Slot::Pin(1), Some(1), vec![]), (Slot::Win(0), Some(0), vec![0, 2]), (Slot::Win(1), None, vec![1])]);
    }
}
