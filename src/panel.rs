//! The quick controls that open from the right-hand island, with pages for Wi-Fi networks, Bluetooth devices, sound with a mixer for the apps, and keyboard languages.
use crate::words::{f, t};
use crate::{draw::*, icon as sign, image::Palette, lang::Layout, mixer::Voice, motion::{FOLD, GLIDE, POP, TOUCH}, status::{Net, Status}, tray::Icon, wifi::{self, Lock}};
use std::collections::HashMap;
use windows::{core::Result, Win32::Foundation::HWND};

pub const WIDTH: f32 = 328.;
const PAD: f32 = 12.;
// Names for the things that move.
const HOVER: u32 = 1; const PRESS: u32 = 2; const ON: u32 = 3; const SIGN: u32 = 4; const NOTE: u32 = 10; const FILL: u32 = 5; const KNOB: u32 = 6; const TIP: u32 = 7;
pub const TALL: u32 = 8; const SLIDE: u32 = 9; const ROW: u32 = 20; const SEEN: u32 = 21; const LIT: u32 = 22; const SCROLL: u32 = 23; const OVER: u32 = 24; const SAYS: u32 = 25; const END: u32 = 26; const SWITCH: u32 = 27; const ASK: u32 = 28; const QUIET: u32 = 29; const NEAR: u32 = 30;
const TILE: f32 = 56.;
const SMALL: f32 = 54.; // the four buttons that open a page of Windows
/// Windows has no public way to change these, so each opens the page that does.
pub const PAGES: [(&str, &str, &str); 4] = [("\u{E709}", "Airplane", "ms-settings:network-airplanemode"), ("\u{E793}", "Night light", "ms-settings:nightlight"), ("\u{EC15}", "Cast", "ms-settings-connectabledevices:devicediscovery"), ("\u{E776}", "Accessibility", "ms-settings:easeofaccess")];
const SLIDER: f32 = 44.;
const CELL: f32 = 38.;
const PER_ROW: usize = 8;
const HEAD: f32 = 54.; // above a list
const LINE: f32 = 50.;
const CROSS: f32 = 42.; // the end of a row that closes its app
const FIELD: f32 = 46.; // the password, under its network
const TITLE: f32 = 30.; // above the apps in the mixer
const WHITE: [f32; 3] = [1.; 3];
pub const CUP: &str = "\u{EC32}"; // coffee, for a PC that stays awake

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Network, Bluetooth, Saver, Awake(usize), Dark, Mute, Volume(f32), Brightness(f32), Tray(usize), Outputs, Page(usize), Back, Switch, Line(usize), Close(usize), Reveal, Join, Level(isize, f32), Quiet(isize), None }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Main, Networks, Devices, Outputs, Languages, Apps }
/// An app that has no room in the bar: a window, or a pinned app that is closed.
pub struct More { pub id: isize, pub window: HWND, pub app: String, pub name: String, pub note: String, pub on: bool, pub picture: Option<ID2D1Bitmap> }
/// One row of a list. `key` names it for the things that move.
struct Line { key: isize, sign: &'static str, name: String, note: String, end: &'static str, on: bool }
pub struct Panel {
    pub window: HWND, pub open: Option<usize>, pub hover: Hit, pub drag: Hit, pub down: Hit, pub status: Status, pub icons: Vec<Icon>, pub monitor: isize,
    pub page: Page, last: Page, top: f32, // the list slides away while the main page is back already
    pub ask: Option<String>, pub typed: String, pub shown: bool, // the network that wants a password
    pub dark: bool, pub awake: Option<Option<i64>>, // the PC stays awake, until this minute or until you turn it off
    pub languages: Vec<Layout>, pub language: isize, pub more: Vec<More>, pub folder: isize, pub title: String, pub front: HWND, // the window that had the keyboard before this one
    pub faces: HashMap<isize, ID2D1Bitmap>, // the icons of the apps in the mixer
    pictures: HashMap<usize, ID2D1Bitmap>, // by address of the icon's image
}
fn track() -> (f32, f32) { (PAD + 44., WIDTH - PAD - 44.) }
/// The line of an app in the mixer.
fn groove() -> (f32, f32) { (PAD + 52., WIDTH - PAD - 14.) }
fn arrow(y: f32) -> Rect { rect(WIDTH - PAD - 30., y + 6., 30., SLIDER - 12.) }
fn switch() -> Rect { rect(WIDTH - PAD - 48., PAD + 6., 40., 22.) }
fn back() -> Rect { rect(PAD - 2., PAD, 34., 34.) }

impl Panel {
    pub fn new(window: HWND) -> Self { Self { window, open: None, hover: Hit::None, drag: Hit::None, down: Hit::None, status: Default::default(), icons: vec![], monitor: 0, page: Page::Main, last: Page::Outputs, top: 0., ask: None, typed: String::new(), shown: false, dark: crate::look::dark(), awake: None, languages: vec![], language: 0, more: vec![], title: String::new(), folder: 0, front: HWND::default(), faces: HashMap::new(), pictures: HashMap::new() } }
    pub fn close(&mut self) { self.open = None; self.hover = Hit::None; self.drag = Hit::None; self.icons.clear(); self.pictures.clear(); self.faces.clear(); self.more.clear(); self.folder = 0; self.go(Page::Main); }
    pub fn go(&mut self, p: Page) { self.page = p; if p != Page::Main { self.last = p; self.top = 0.; } self.ask(None); self.hover = Hit::None; }
    pub fn ask(&mut self, name: Option<String>) {
        (self.ask, self.shown) = (name, false);
        self.typed.clear();
        // The password box comes into view with its network.
        if let Some(i) = self.asked() { self.top = self.top().max(self.line_top(i) + LINE + FIELD - self.view()); }
    }
    fn rows(&self) -> (f32, f32, f32) {
        let sound = self.small() + SMALL + 6.;
        let bright = sound + SLIDER;
        (sound, bright, bright + if self.status.brightness.contains_key(&self.monitor) { SLIDER } else { 0. } + 6.)
    }
    /// What the list shows. Rows that only explain something come when there is nothing to choose from.
    fn lines(&self) -> Vec<Line> {
        let s = &self.status;
        let key = |t: &str, n: isize| { use std::hash::*; let mut h = std::hash::DefaultHasher::new(); t.hash(&mut h); (h.finish() >> 4) as isize * 4 + n };
        if self.last == Page::Outputs {
            if s.outputs.is_empty() { return vec![Line { key: 0, sign: "\u{E74F}", name: t("No sound device").into(), note: t("Connect speakers or headphones").into(), end: "", on: false }] }
            return s.outputs.iter().map(|o| Line { key: key(&o.id, 0), sign: o.sign, name: o.name.clone(), note: o.note.clone(), end: if o.on { "\u{E73E}" } else { "" }, on: o.on }).collect()
        }
        if self.last == Page::Languages {
            return self.languages.iter().map(|l| { let on = l.id == self.language; Line { key: l.id, sign: "\u{E765}", name: l.name.clone(), note: l.keys.clone(), end: if on { "\u{E73E}" } else { "" }, on } }).collect()
        }
        if self.last == Page::Apps { return self.more.iter().map(|m| Line { key: m.id, sign: "\u{E737}", name: m.name.clone(), note: m.note.clone(), end: "", on: m.on }).collect() }
        let n = &s.near;
        let hover = if let Hit::Line(i) = self.hover { i } else { usize::MAX };
        let say = |key, sign, name: &str, note: &str| vec![Line { key, sign, name: name.into(), note: note.into(), end: "", on: false }];
        if self.last == Page::Devices {
            if s.bluetooth != Some(true) { return say(5, "\u{E702}", t("Bluetooth is off"), t("Turn it on to see your devices")) }
            let b = &s.paired;
            return b.all.iter().enumerate().map(|(i, d)| Line {
                key: key(&d.id, 0), sign: d.sign, name: d.name.clone(), on: d.on, end: if d.on { "\u{E73E}" } else { "" },
                note: match &b.busy {
                    Some((id, to)) if *id == d.id => if *to { t("Connecting") } else { t("Disconnecting") }.into(),
                    _ if b.failed.as_ref() == Some(&d.id) => if d.on { t("Could not disconnect") } else { t("Could not connect. Is it on and nearby?") }.into(),
                    _ if d.on && d.sound && hover == i => t("Click to disconnect").into(),
                    _ if d.on => d.battery.map_or(t("Connected").into(), |b| f("Connected, {}% battery", &[&b])),
                    _ => if d.sound { t("Paired") } else { t("Connects by itself when you use it") }.into(),
                },
            }).chain(say(6, "\u{E710}", t("Pair a new device"), if b.known { t("Opens Windows settings") } else { t("Looking for your devices") })).collect()
        }
        if s.wifi != Some(true) { return say(1, "\u{E701}", t("Wi-Fi is off"), t("Turn it on to see networks")) }
        if n.blocked { return say(2, "\u{E81D}", t("Windows hides the networks"), t("Click to allow location for apps")) }
        if n.all.is_empty() { return if n.looking { say(3, "\u{E721}", t("Looking for networks"), t("This takes a few seconds")) } else { say(4, "\u{E701}", t("No networks found"), t("Open this page again to look again")) } }
        n.all.iter().map(|w| Line {
            key: key(&w.name, w.lock as isize), sign: ["\u{E872}", "\u{E873}", "\u{E874}", "\u{E701}"][w.bars.min(3)], name: w.name.clone(), on: w.on,
            note: if n.joining.as_ref() == Some(&w.name) { t("Connecting") } else if n.failed.as_ref() == Some(&w.name) { if w.profile.is_some() { t("Could not connect. Click for settings") } else if w.lock == Lock::Password { t("Could not connect. Check the password") } else { t("Could not connect") } }
                else if w.on { t("Connected") } else if w.profile.is_some() { t("Saved") } else { match w.lock { Lock::Open => t("Open, others can read along"), Lock::Password => t("Needs a password"), Lock::Other => t("Set up in Windows settings") } }.into(),
            end: if w.on { "\u{E73E}" } else if w.lock == Lock::Open { "" } else { "\u{E72E}" },
        }).collect()
    }
    fn asked(&self) -> Option<usize> { if self.last != Page::Networks || self.status.wifi != Some(true) { return None } let a = self.ask.as_ref()?; self.status.near.all.iter().position(|n| n.name == *a && n.lock == Lock::Password) }
    /// Where a row starts, before scrolling, and how long the whole list is.
    fn line_top(&self, i: usize) -> f32 { i as f32 * LINE + if self.asked().is_some_and(|a| a < i) { FIELD } else { 0. } }
    fn length(&self) -> f32 { let n = self.voices().len(); self.voice_top(n) - if n == 0 { TITLE } else { 0. } }
    /// The apps in the mixer, below the outputs.
    fn voices(&self) -> &[Voice] { if self.last == Page::Outputs { &self.status.voices } else { &[] } }
    fn voice_top(&self, i: usize) -> f32 { self.line_top(self.lines().len()) + TITLE + i as f32 * LINE }
    /// The most a list shows at once. The sound page holds two lists.
    fn view(&self) -> f32 { LINE * if self.last == Page::Outputs { 8. } else { 6. } }
    fn top(&self) -> f32 { self.top.min(self.length() - self.view()).max(0.) }
    pub fn wheel(&mut self, up: bool) { self.top = self.top() + if up { -LINE } else { LINE }; self.top = self.top(); }
    fn field(&self, i: usize) -> Rect { rect(PAD + 48., HEAD + self.line_top(i) + LINE - self.top(), WIDTH - PAD * 2. - 48. - 44., 34.) }
    fn list_hit(&self, x: f32, y: f32) -> Hit {
        if inside(&back(), x, y) { return Hit::Back }
        if matches!(self.page, Page::Networks | Page::Devices) && inside(&switch(), x, y) { return Hit::Switch }
        if !inside(&rect(PAD, HEAD, WIDTH - PAD * 2., self.length().min(self.view())), x, y) { return Hit::None }
        if let Some(i) = self.asked() {
            let f = self.field(i);
            if y >= f.top && y < f.top + FIELD { return if x >= f.right { Hit::Join } else if x >= f.right - 34. { Hit::Reveal } else { Hit::None } }
        }
        let at = y - HEAD + self.top();
        if let Some((i, v)) = self.voices().iter().enumerate().find(|(i, _)| at >= self.voice_top(*i) && at < self.voice_top(*i) + LINE) {
            let (a, b) = groove();
            // Beside the name a click does nothing, so nothing gets loud by accident.
            return if x < a - 8. { Hit::Quiet(v.key) } else if at >= self.voice_top(i) + 22. { Hit::Level(v.key, ((x - a) / (b - a)).clamp(0., 1.)) } else { Hit::None }
        }
        let i = (0..self.lines().len()).find(|i| at >= self.line_top(*i) && at < self.line_top(*i) + LINE);
        i.map_or(Hit::None, |i| if x >= WIDTH - PAD - CROSS && self.closes(i) { Hit::Close(i) } else { Hit::Line(i) })
    }
    /// Whether a row has a cross: an app that is open and has no room in the bar.
    fn closes(&self, i: usize) -> bool { self.last == Page::Apps && self.more.get(i).is_some_and(|m| !m.window.is_invalid()) }
    pub fn height(&self) -> f32 { if self.page == Page::Main { self.main_height() } else { HEAD + self.length().min(self.view()) + 10. } }
    fn main_height(&self) -> f32 { let tray = self.rows().2; if self.icons.is_empty() { tray + 6. } else { tray + self.icons.len().div_ceil(PER_ROW) as f32 * CELL + 30. } }
    fn cell(&self, i: usize) -> Rect { rect(PAD + (i % PER_ROW) as f32 * CELL, self.rows().2 + (i / PER_ROW) as f32 * CELL, CELL, CELL) }
    fn tiles() -> [Rect; 2] { let w = (WIDTH - PAD * 2. - 8.) / 2.; [rect(PAD, PAD, w, TILE), rect(PAD + w + 8., PAD, w, TILE)] }

    fn small(&self) -> f32 { self.dark_tile().bottom + 8. }
    fn dark_tile(&self) -> Rect { let r = self.awake_tile(); rect(r.left, r.bottom + 8., r.right - r.left, TILE) }
    fn awake_tile(&self) -> Rect { rect(PAD, PAD + (TILE + 8.) * if self.status.saver.is_some() { 2. } else { 1. }, WIDTH - PAD * 2., TILE) }
    /// For an hour, or until you turn it off.
    fn spans(&self) -> [Rect; 2] { let r = self.awake_tile(); [rect(r.right - 152., r.top + 14., 58., 28.), rect(r.right - 88., r.top + 14., 78., 28.)] }
    fn page(&self, i: usize) -> Rect { let w = (WIDTH - PAD * 2. - 24.) / 4.; rect(PAD + i as f32 * (w + 8.), self.small(), w, SMALL) }
    /// Only on a PC with a battery.
    fn saver(&self) -> Option<(Rect, bool)> { self.status.saver.map(|s| (rect(PAD, PAD + TILE + 8., WIDTH - PAD * 2., TILE), s >= 100)) }

    /// The parts that come in one after another.
    pub fn pieces(&self, h: f32) -> Vec<Rect> {
        if self.page != Page::Main { return vec![rect(PAD, PAD, WIDTH - PAD * 2., h - PAD - 4.)] }
        let ([a, b], (sound, bright, tray)) = (Self::tiles(), self.rows());
        let row = |y: f32, end: f32| rect(PAD, y, WIDTH - PAD * 2., end - y);
        [a, b, self.saver().map_or(rect(0., 0., 0., 0.), |s| s.0), self.awake_tile(), self.dark_tile(), row(self.small(), sound), row(sound, bright), row(bright, tray), row(tray, h - 4.)].into_iter().filter(|r| r.bottom - r.top > 1.).collect()
    }
    pub fn hit(&self, x: f32, y: f32) -> Hit {
        let (a, b) = track();
        let v = ((x - a) / (b - a)).clamp(0., 1.);
        // While dragging, the mouse may wander off the line.
        match self.drag { Hit::Volume(_) => return Hit::Volume(v), Hit::Brightness(_) => return Hit::Brightness(v), Hit::Level(k, _) => { let (a, b) = groove(); return Hit::Level(k, ((x - a) / (b - a)).clamp(0., 1.)) } _ => {} }
        if self.page != Page::Main { return self.list_hit(x, y) }
        let (sound, bright, tray) = self.rows();
        let [n, bt] = Self::tiles();
        if inside(&n, x, y) { return Hit::Network }
        if inside(&bt, x, y) && self.status.bluetooth.is_some() { return Hit::Bluetooth }
        if self.saver().is_some_and(|s| inside(&s.0, x, y)) { return Hit::Saver }
        if let Some(i) = self.spans().iter().position(|r| inside(r, x, y)) { return Hit::Awake(i + 1) }
        if inside(&self.awake_tile(), x, y) { return Hit::Awake(0) }
        if inside(&self.dark_tile(), x, y) { return Hit::Dark }
        if let Some(i) = (0..PAGES.len()).find(|i| inside(&self.page(*i), x, y)) { return Hit::Page(i) }
        if y >= sound && y < bright && self.status.volume.is_some() { return if x < a - 8. { Hit::Mute } else if x > b + 9. { Hit::Outputs } else { Hit::Volume(v) } }
        if y >= bright && y < tray - 6. && x >= a - 8. && x <= b + 9. { return Hit::Brightness(v) }
        (0..self.icons.len()).find(|i| inside(&self.cell(*i), x, y)).map_or(Hit::None, Hit::Tray)
    }
    pub fn load(&mut self, c: &Canvas) {
        let now: Vec<_> = self.icons.iter().filter_map(|i| i.image.clone()).collect();
        let key = |i: &std::sync::Arc<crate::image::Image>| std::sync::Arc::as_ptr(i) as usize;
        self.pictures.retain(|k, _| now.iter().any(|i| key(i) == *k));
        for i in &now { if !self.pictures.contains_key(&key(i)) { if let Ok(b) = c.bitmap(i) { self.pictures.insert(key(i), b); } } }
    }
    pub fn draw(&self, c: &mut Canvas, pal: Palette, h: f32) -> Result<()> {
        c.plate(rect(0., 0., WIDTH, h), 24., crate::SHADE, pal)?;
        // The list comes in from the right while the main page leaves to the left.
        let k = c.motion.to(SLIDE, 0, (self.page != Page::Main) as u8 as f32, FOLD).clamp(0., 1.);
        c.clip(rect(0., 0., WIDTH, h), |c| {
            if k < 1. { c.moved(1., (0., 0.), (-48. * k, 0.), 1. - k * 1.7, |c| self.draw_main(c, pal))?; }
            if k > 0. { c.moved(1., (0., 0.), (48. * (1. - k), 0.), k * 1.7 - 0.7, |c| self.draw_list(c, pal))?; }
            Ok(())
        })
    }
    fn draw_list(&self, c: &mut Canvas, pal: Palette) -> Result<()> {
        let (lines, asked, top) = (self.lines(), self.asked(), self.top());
        let over = c.motion.to(OVER, 0, (self.hover == Hit::Back) as u8 as f32, TOUCH);
        c.fill(back(), 12., WHITE, 0.12 * over)?;
        c.text("\u{E72B}", back(), Font { size: 13., icons: true, centre: true, bold: false }, WHITE, 0.9)?;
        c.text(match self.last { Page::Networks => t("Wi-Fi"), Page::Devices => t("Bluetooth"), Page::Languages => t("Keyboard"), Page::Apps => if self.folder == 0 { t("More apps") } else { &self.title }, _ => t("Sound") }, rect(PAD + 40., PAD, 180., 34.), Font { size: 14., bold: true, ..TEXT }, WHITE, 1.)?;
        if matches!(self.last, Page::Networks | Page::Devices) {
            let (r, on) = (switch(), if self.last == Page::Networks { self.status.wifi } else { self.status.bluetooth } == Some(true));
            let k = c.motion.to(SWITCH, 0, on as u8 as f32, GLIDE);
            let near = c.motion.to(OVER, 1, (self.hover == Hit::Switch) as u8 as f32, TOUCH);
            toggle(c, pal, r, k, near)?;
        }
        c.clip(rect(0., HEAD, WIDTH, self.length().min(self.view())), |c| {
            let open = c.motion.to(ASK, 1, asked.is_some() as u8 as f32, FOLD);
            let slid = c.motion.to(SCROLL, 0, top, GLIDE);
            let at = match self.hover { Hit::Line(i) | Hit::Close(i) if i < lines.len() => Some(rect(PAD, HEAD + self.line_top(i) - top, WIDTH - PAD * 2., LINE)), _ => None };
            c.glow(HOVER + 200, at, 12., WHITE, 0.09)?;
            for (i, l) in lines.iter().enumerate() {
                let y = self.line_top(i);
                let y = HEAD + c.motion.from(ROW, l.key, y + 12., y, GLIDE) - slid;
                let seen = c.motion.from(SEEN, l.key, 0., 1., FOLD);
                let lit = c.motion.to(LIT, l.key, l.on as u8 as f32, GLIDE).clamp(0., 1.);
                let down = self.down == Hit::Line(i);
                let k = c.motion.to(PRESS, l.key, if down { 0.97 } else { 1. }, if down { TOUCH } else { POP });
                if y + LINE < HEAD || y > HEAD + self.view() { continue }
                c.moved(k, (WIDTH / 2., y + LINE / 2.), (0., 0.), seen, |c| {
                    let round = rect(PAD + 8., y + 10., 30., 30.);
                    let own = if self.last == Page::Apps { self.more.get(i).and_then(|m| m.picture.as_ref()) } else { None };
                    if own.is_none() { c.fill(round, 15., WHITE, 0.08 * (1. - lit))?; c.fill(round, 15., pal.accent, 0.95 * lit)?; }
                    if let Some(b) = own { c.picture(b, rect(PAD + 11., y + 13., 24., 24.), 0., 1.)? } else { c.text(l.sign, round, Font { size: 14., icons: true, centre: true, bold: false }, if lit > 0.5 { pal.back } else { WHITE }, 0.95)? }
                    let w = WIDTH - PAD * 2. - 48. - 34.;
                    c.text(&l.name, rect(PAD + 48., y + 6., w, 20.), Font { bold: l.on, ..TEXT }, WHITE, 1.)?;
                    let (old, turn) = c.motion.swap(SAYS, l.key, &l.note);
                    let small = |c: &mut Canvas, t: &str, a: f32| c.text(t, rect(PAD + 48., y + 24., w, 20.), Font { size: 12., ..TEXT }, WHITE, 0.62 * a);
                    if turn < 1. { small(c, &old, 1. - turn)?; }
                    small(c, &l.note, turn)?;
                    if self.closes(i) {
                        let (over, down) = (c.motion.to(NEAR, l.key, (self.hover == Hit::Close(i)) as u8 as f32, TOUCH), self.down == Hit::Close(i));
                        let k = c.motion.to(PRESS, l.key ^ 1 << 62, if down { 0.86 } else { 1. }, if down { TOUCH } else { POP });
                        let r = rect(WIDTH - PAD - 36., y + 11., 28., 28.);
                        return c.moved(k, (r.left + 14., r.top + 14.), (0., 0.), 1., |c| { c.fill(r, 14., WHITE, 0.14 * over)?; c.text("\u{E711}", r, Font { size: 11., icons: true, centre: true, bold: false }, WHITE, 0.55 + 0.4 * over) })
                    }
                    let (old, turn) = c.motion.swap(END, l.key, l.end);
                    sign(c, &old, turn, l.end, rect(WIDTH - PAD - 36., y, 28., LINE), 13., WHITE, if l.on { 0.95 } else { 0.5 })
                })?;
                if asked == Some(i) { c.moved(1., (0., 0.), (0., 0.), open * 2. - 1., |c| self.draw_field(c, pal, y + LINE))?; } // once the rows below have made room
            }
            if !self.voices().is_empty() { c.text(t("Volume of apps"), rect(PAD + 8., HEAD + self.voice_top(0) - TITLE + 6. - slid, 200., 20.), Font { size: 12., bold: true, ..TEXT }, WHITE, 0.62)?; }
            for (i, v) in self.voices().iter().enumerate() {
                let y = self.voice_top(i);
                let y = HEAD + c.motion.from(ROW, v.key, y + 12., y, GLIDE) - slid;
                let seen = c.motion.from(SEEN, v.key, 0., 1., FOLD);
                if y + LINE < HEAD || y > HEAD + self.view() { continue }
                c.moved(1., (0., 0.), (0., 0.), seen, |c| self.draw_voice(c, pal, v, y))?;
            }
            // Where you are in a list that is longer than the panel.
            let all = self.length();
            let view = self.view();
            if all > view { c.fill(rect(WIDTH - 7., HEAD + slid / all * view, 3., view / all * view), 1.5, WHITE, 0.22)?; }
            Ok(())
        })
    }
    /// An app in the mixer. Its icon turns into a speaker under the mouse and stays one while the app is silent.
    fn draw_voice(&self, c: &mut Canvas, pal: Palette, v: &Voice, y: f32) -> Result<()> {
        let (round, over, down) = (rect(PAD + 8., y + 10., 30., 30.), self.hover == Hit::Quiet(v.key), self.down == Hit::Quiet(v.key));
        let quiet = c.motion.to(QUIET, v.key, if v.muted || over { 1. } else { 0. }, TOUCH).clamp(0., 1.);
        let k = c.motion.to(PRESS, v.key, if down { 0.88 } else { 1. }, if down { TOUCH } else { POP });
        c.moved(k, (round.left + 15., round.top + 15.), (0., 0.), 1., |c| {
            let face = self.faces.get(&v.key);
            c.fill(round, 15., WHITE, if face.is_some() { 0.10 * quiet } else { 0.08 + 0.05 * quiet })?;
            let own = Font { size: 14., icons: true, centre: true, bold: false };
            match face { Some(b) => c.picture(b, rect(PAD + 11., y + 13., 24., 24.), 0., 1. - 0.8 * quiet)?, None => c.text(if v.app.is_empty() { "\u{E770}" } else { "\u{E737}" }, round, own, WHITE, 0.95 * (1. - quiet))? }
            c.text(if v.muted { "\u{E74F}" } else { "\u{E767}" }, round, own, WHITE, quiet)
        })?;
        let (a, b) = groove();
        c.text(&v.name, rect(a - 4., y + 4., b - a - 40., 20.), TEXT, WHITE, if v.muted { 0.6 } else { 1. })?;
        let says = if v.muted { t("Muted").into() } else { format!("{:.0}%", v.volume * 100.) };
        let w = c.width(&says, Font { size: 12., ..TEXT });
        c.text(&says, rect(b + 6. - w, y + 4., w + 6., 20.), Font { size: 12., ..TEXT }, WHITE, 0.62)?;
        let (hover, drag) = (matches!(self.hover, Hit::Level(k, _) if k == v.key), matches!(self.drag, Hit::Level(k, _) if k == v.key));
        let near = c.motion.to(KNOB, v.key, if drag { 1.6 } else if hover { 1. } else { 0. }, GLIDE);
        let at = c.motion.to(FILL, v.key, if v.muted { 0. } else { v.volume }, if drag { (0.05, 0.) } else { GLIDE }).clamp(0., 1.);
        line(c, pal, (a, b), y + 35., at, near)
    }
    fn draw_field(&self, c: &mut Canvas, pal: Palette, y: f32) -> Result<()> {
        let f = rect(PAD + 48., y, WIDTH - PAD * 2. - 48. - 44., 34.);
        c.fill(f, 10., WHITE, 0.10)?;
        let mut t = if self.shown { self.typed.clone() } else { "\u{2022}".repeat(self.typed.chars().count()) };
        let room = f.right - f.left - 50.;
        while c.width(&t, TEXT) > room { t.remove(0); } // the end is where you type
        let x = f.left + 12.;
        if t.is_empty() { c.text(crate::words::t("Password"), rect(x + 4., y, room, 34.), TEXT, WHITE, 0.45)?; } else { c.text(&t, rect(x, y, room + 4., 34.), TEXT, WHITE, 1.)?; }
        let end = x + if t.is_empty() { 0. } else { c.width(&t, TEXT) + 1. };
        c.fill(rect(end, y + 9., 1.5, 16.), 0.75, pal.accent, 1.)?;
        let eye = c.motion.to(OVER, 2, if self.hover == Hit::Reveal || self.shown { 1. } else { 0. }, TOUCH);
        c.text("\u{E7B3}", rect(f.right - 34., y, 34., 34.), Font { size: 14., icons: true, centre: true, bold: false }, WHITE, 0.5 + 0.45 * eye)?;
        let ready = c.motion.to(ASK, 0, wifi::good_key(&self.typed) as u8 as f32, GLIDE).clamp(0., 1.);
        let k = c.motion.to(PRESS, 1, if self.down == Hit::Join { 0.88 } else { 1. }, if self.down == Hit::Join { TOUCH } else { POP });
        let go = rect(f.right + 8., y, 34., 34.);
        c.moved(k, (go.left + 17., y + 17.), (0., 0.), 1., |c| {
            c.fill(go, 10., WHITE, 0.10 * (1. - ready))?;
            c.fill(go, 10., pal.accent, ready)?;
            c.text("\u{E72A}", go, Font { size: 13., icons: true, centre: true, bold: false }, if ready > 0.5 { pal.back } else { WHITE }, 0.5 + 0.5 * ready)
        })
    }
    fn draw_main(&self, c: &mut Canvas, pal: Palette) -> Result<()> {
        let (s, h) = (&self.status, self.main_height());
        let [n, bt] = Self::tiles();
        let (glyph, name, note, on) = network(s);
        tile(c, pal, 0, n, glyph, name, note, on, (self.hover == Hit::Network, self.down == Hit::Network))?;
        if s.wifi.is_some() { c.text("\u{E76C}", rect(n.right - 22., n.top, 14., TILE), Font { size: 9., icons: true, centre: true, bold: false }, WHITE, 0.6)?; }
        if s.bluetooth.is_some() { c.text("\u{E76C}", rect(bt.right - 22., bt.top, 14., TILE), Font { size: 9., icons: true, centre: true, bold: false }, WHITE, 0.6)?; }
        match s.bluetooth {
            Some(on) => tile(c, pal, 1, bt, "\u{E702}", t("Bluetooth"), if on { t("On") } else { t("Off") }, on, (self.hover == Hit::Bluetooth, self.down == Hit::Bluetooth))?,
            None => tile(c, pal, 1, bt, "\u{E702}", t("Bluetooth"), t("Not on this PC"), false, (false, false))?,
        }
        if let Some((r, on)) = self.saver() { tile(c, pal, 2, r, "\u{E863}", t("Battery saver"), if on { t("On, whenever it runs on battery") } else { t("Off") }, on, (self.hover == Hit::Saver, self.down == Hit::Saver))?; }
        let note = match self.awake { None => t("Off").into(), Some(None) => t("On").into(), Some(Some(end)) => f("Until {}", &[&crate::clock::at(end.rem_euclid(crate::calendar::DAY))]) };
        tile(c, pal, 3, self.awake_tile(), CUP, t("Keep awake"), &note, self.awake.is_some(), (self.hover == Hit::Awake(0), self.down == Hit::Awake(0)))?;
        for (i, (r, name)) in self.spans().into_iter().zip([t("1 hour"), t("No limit")]).enumerate() {
            let on = c.motion.to(ON, 10 + i as isize, self.awake.is_some_and(|a| a.is_none() == (i == 1)) as u8 as f32, TOUCH).clamp(0., 1.);
            let over = c.motion.to(OVER, 20 + i as isize, (self.hover == Hit::Awake(i + 1)) as u8 as f32, TOUCH);
            c.fill(r, 9., WHITE, (0.10 + 0.08 * over) * (1. - on))?;
            c.fill(r, 9., pal.accent, 0.95 * on)?;
            c.text(name, r, Font { size: 12., centre: true, ..TEXT }, if on > 0.5 { pal.back } else { WHITE }, 0.95)?;
        }
        tile(c, pal, 4, self.dark_tile(), "\u{E708}", t("Dark mode"), if self.dark { t("On") } else { t("Off") }, self.dark, (self.hover == Hit::Dark, self.down == Hit::Dark))?;
        for (i, (g, name, _)) in PAGES.iter().enumerate() {
            let (r, down) = (self.page(i), self.down == Hit::Page(i));
            let over = c.motion.to(OVER, 10 + i as isize, (self.hover == Hit::Page(i)) as u8 as f32, TOUCH);
            let k = c.motion.to(PRESS, 50 + i as isize, if down { 0.94 } else { 1. }, if down { TOUCH } else { POP });
            c.moved(k, ((r.left + r.right) / 2., (r.top + r.bottom) / 2.), (0., 0.), 1., |c| {
                c.fill(r, 12., WHITE, 0.065 + 0.05 * over)?;
                c.text(g, rect(r.left, r.top + 7., r.right - r.left, 22.), Font { size: 15., icons: true, centre: true, bold: false }, WHITE, 0.9)?;
                c.text(t(name), rect(r.left, r.top + 30., r.right - r.left, 18.), Font { size: 11., centre: true, ..TEXT }, WHITE, 0.7)
            })?;
        }
        let (sound, bright, _) = self.rows();
        if let Some(v) = s.volume { slider(c, pal, 0, sound, speaker(s), if s.muted { 0. } else { v }, (self.hover == Hit::Mute, matches!(self.hover, Hit::Volume(_)), matches!(self.drag, Hit::Volume(_))))?; }
        if s.volume.is_some() {
            let (r, over) = (arrow(sound), c.motion.to(OVER, 3, (self.hover == Hit::Outputs) as u8 as f32, TOUCH));
            c.fill(r, 12., WHITE, 0.12 * over)?;
            c.text("\u{E76C}", r, Font { size: 11., icons: true, centre: true, bold: false }, WHITE, 0.6 + 0.4 * over)?;
        } else { c.text(t("No sound device"), rect(PAD + 8., sound, WIDTH, SLIDER), TEXT, WHITE, 0.6)?; }
        if let Some(b) = s.brightness.get(&self.monitor) { slider(c, pal, 1, bright, "\u{E706}", *b, (false, matches!(self.hover, Hit::Brightness(_)), matches!(self.drag, Hit::Brightness(_))))?; }
        c.glow(HOVER, match self.hover { Hit::Tray(i) if i < self.icons.len() => Some(self.cell(i)), _ => None }, 10., WHITE, 0.12)?;
        for (i, t) in self.icons.iter().enumerate() {
            let r = self.cell(i);
            let down = self.down == Hit::Tray(i);
            let k = c.motion.to(PRESS, 10 + i as isize, if down { 0.84 } else { 1. }, if down { TOUCH } else { POP });
            if let Some(b) = t.image.as_ref().and_then(|p| self.pictures.get(&(std::sync::Arc::as_ptr(p) as usize))) { c.moved(k, (r.left + 19., r.top + 19.), (0., 0.), 1., |c| c.picture(b, rect(r.left + 9., r.top + 9., 20., 20.), 0., 1.))?; }
        }
        if !self.icons.is_empty() {
            let tip = match self.hover { Hit::Tray(i) => self.icons.get(i).map_or("", |t| t.tip.lines().next().unwrap_or("")), _ => "" };
            c.roll(TIP, tip, rect(PAD + 4., h - 32., WIDTH - PAD * 2. - 8., 26.), Font { size: 12., centre: true, ..TEXT }, WHITE, 0.75)?;
        }
        Ok(())
    }
}
pub fn speaker(s: &Status) -> &'static str { loud(s.volume, s.muted) }
pub fn loud(volume: Option<f32>, muted: bool) -> &'static str {
    match volume { None => "\u{E74F}", _ if muted => "\u{E74F}", Some(v) if v < 0.01 => "\u{E992}", Some(v) if v < 0.34 => "\u{E993}", Some(v) if v < 0.67 => "\u{E994}", _ => "\u{E995}" }
}
pub fn net_glyph(n: Net) -> &'static str { match n { Net::Wifi => "\u{E701}", Net::Wired => "\u{E839}", Net::Off => "\u{F384}" } }
fn network(s: &Status) -> (&'static str, &'static str, &str, bool) {
    match (s.net, s.wifi) {
        (Net::Wired, _) => (net_glyph(Net::Wired), t("Ethernet"), &s.net_name, true),
        (_, Some(false)) => ("\u{E701}", t("Wi-Fi"), t("Off"), false),
        (Net::Wifi, _) => ("\u{E701}", t("Wi-Fi"), &s.net_name, true),
        (Net::Off, w) => (net_glyph(Net::Off), if w.is_some() { t("Wi-Fi") } else { t("Network") }, t("Not connected"), false),
    }
}
#[allow(clippy::too_many_arguments)]
fn tile(c: &mut Canvas, pal: Palette, n: isize, r: Rect, glyph: &str, name: &str, note: &str, on: bool, (hover, down): (bool, bool)) -> Result<()> {
    let k = c.motion.to(PRESS, n, if down { 0.96 } else { 1. }, if down { TOUCH } else { POP });
    let lit = c.motion.to(ON, n, on as u8 as f32, GLIDE).clamp(0., 1.);
    let over = c.motion.to(HOVER + 100, n, hover as u8 as f32, TOUCH);
    c.moved(k, ((r.left + r.right) / 2., (r.top + r.bottom) / 2.), (0., 0.), 1., |c| {
        c.fill(r, 12., WHITE, 0.065 + 0.05 * over)?;
        // Turning on spreads out from the sign.
        if lit > 0.01 { let w = r.right - r.left; c.fill(rect(r.left, r.top, (w * lit).max(24.), TILE), 12., pal.accent, 0.24 * lit)?; }
        let round = rect(r.left + 10., r.top + 13., 30., 30.);
        c.fill(round, 15., pal.accent, 0.95 * lit)?;
        let (old, turn) = c.motion.swap(SIGN, n, glyph);
        sign(c, &old, turn, glyph, round, 15., if lit > 0.5 { pal.back } else { WHITE }, if on { 1. } else { 0.75 })?;
        let w = r.right - r.left - match n { 0 | 1 => 74., 3 => 206., _ => 56. }; // beside what is at the end
        c.text(name, rect(r.left + 50., r.top + 9., w, 20.), Font { bold: true, ..TEXT }, WHITE, 1.)?;
        c.roll(NOTE + n as u32, note, rect(r.left + 50., r.top + 27., w, 20.), Font { size: 12., ..TEXT }, WHITE, 0.62)
    })
}
fn slider(c: &mut Canvas, pal: Palette, n: isize, y: f32, glyph: &str, v: f32, (sound, hover, drag): (bool, bool, bool)) -> Result<()> {
    let ((a, b), mid) = (track(), y + SLIDER / 2.);
    let k = c.motion.to(PRESS, 100 + n, sound as u8 as f32, TOUCH);
    c.fill(rect(PAD, mid - 16., 34., 32.), 12., WHITE, 0.12 * k)?;
    let (old, turn) = c.motion.swap(SIGN, 100 + n, glyph);
    sign(c, &old, turn, glyph, rect(PAD, y, 34., SLIDER), 17., WHITE, 0.92)?;
    // The line thickens when the mouse is near and the knob grows when it is held.
    let near = c.motion.to(KNOB, n, if drag { 1.6 } else if hover { 1. } else { 0. }, GLIDE);
    let v = c.motion.to(FILL, n, v, if drag { (0.05, 0.) } else { GLIDE }).clamp(0., 1.);
    line(c, pal, (a, b), mid, v, near)
}
/// A line to drag along, from `a` to `b`, that is at `v`.
pub fn line(c: &mut Canvas, pal: Palette, (a, b): (f32, f32), mid: f32, v: f32, near: f32) -> Result<()> {
    let (thick, knob, x) = (5. + near * 1.6, 7. + near * 1.4, a + (b - a) * v);
    c.fill(rect(a, mid - thick / 2., b - a, thick), thick / 2., WHITE, 0.14)?;
    c.fill(rect(a, mid - thick / 2., x - a, thick), thick / 2., pal.accent, 1.)?;
    c.fill(rect(x - knob - 1., mid - knob, knob * 2. + 2., knob * 2. + 2.), knob + 1., [0.; 3], 0.25)?;
    c.fill(rect(x - knob, mid - knob, knob * 2., knob * 2.), knob, PEARL, 1.)
}
/// A switch, 40 by 22, that is on when `k` is 1.
pub fn toggle(c: &mut Canvas, pal: Palette, r: Rect, k: f32, near: f32) -> Result<()> {
    c.fill(r, 11., WHITE, 0.16 + 0.05 * near)?;
    c.fill(r, 11., pal.accent, k.clamp(0., 1.))?;
    let (size, x) = (7. + near, r.left + 11. + 18. * k);
    c.fill(rect(x - size, r.top + 11. - size, size * 2., size * 2.), size, if k > 0.5 { pal.back } else { PEARL }, 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hits() {
        let mut p = Panel::new(HWND::default());
        p.status.volume = Some(0.5);
        let (a, b) = track();
        let y = p.rows().0 + SLIDER / 2.;
        assert_eq!(p.hit((a + b) / 2., y), Hit::Volume(0.5));
        assert_eq!(p.hit(PAD + 5., y), Hit::Mute);
        assert_eq!(p.hit(WIDTH - PAD - 10., y), Hit::Outputs);
        assert_eq!(p.hit(WIDTH - 20., 20.), Hit::None); // no Bluetooth radio
        p.status.saver = Some(20);
        assert_eq!((p.hit(PAD + 5., PAD + TILE + 12.), p.hit(PAD + 5., y + TILE + 8.)), (Hit::Saver, Hit::Mute));
        assert_eq!((p.hit(PAD + 5., p.small() + 5.), p.hit(WIDTH - PAD - 5., p.small() + 5.)), (Hit::Page(0), Hit::Page(3)));
        let r = p.awake_tile();
        assert_eq!([r.left + 5., r.right - 120., r.right - 20.].map(|x| p.hit(x, r.top + 20.)), [0, 1, 2].map(Hit::Awake));
        assert_eq!(p.hit(PAD + 5., p.small() - 12.), Hit::Dark);
        p.drag = Hit::Volume(0.5);
        assert_eq!(p.hit(9999., -50.), Hit::Volume(1.));
    }
    #[test] fn only_open_apps_have_a_cross() {
        let mut p = Panel::new(HWND::default());
        p.go(Page::Apps);
        p.more = [1, 0].map(|w| More { id: w, window: HWND(w as _), app: String::new(), name: String::new(), note: String::new(), on: false, picture: None }).into();
        let (x, y) = (WIDTH - PAD - 20., HEAD + 10.);
        assert_eq!([p.hit(x, y), p.hit(x - CROSS, y), p.hit(x, y + LINE)], [Hit::Close(0), Hit::Line(0), Hit::Line(1)]);
    }
    fn example(networks: usize) -> Panel {
        use crate::{status::Output, wifi::tests::fake};
        let mut p = Panel::new(HWND::default());
        let s = &mut p.status;
        (s.volume, s.wifi, s.bluetooth, s.net, s.net_name) = (Some(0.6), Some(true), Some(false), Net::Wifi, "Home".into());
        s.outputs = [("Speakers", "Realtek(R) Audio", "\u{E7F5}", true), ("Headphones", "WH-1000XM5", "\u{E7F6}", false), ("LG ULTRAGEAR", "NVIDIA High Definition Audio", "\u{E7F4}", false)].map(|(n, d, sign, on)| Output { id: n.into(), name: n.into(), note: d.into(), sign, on }).into();
        s.near.all = [("Home", 3, Lock::Password, true, true), ("Office", 2, Lock::Password, true, false), ("Neighbours upstairs with a very long name", 2, Lock::Password, false, false), ("Cafe", 1, Lock::Open, false, false), ("University", 1, Lock::Other, false, false), ("TP-Link", 0, Lock::Password, false, false), ("Printer", 0, Lock::Password, false, false), ("Last", 0, Lock::Password, false, false)].map(|(n, b, l, saved, on)| fake(n, b, l, saved, on))[..networks].into();
        p.languages = vec![crate::lang::tests::fake(1, "ENG", "US", "English (United States)", "US"), crate::lang::tests::fake(2, "FRA", "FR", "French (France)", "French (Legacy, AZERTY)")];
        p.language = 1;
        p
    }
    fn voices(n: usize) -> Vec<Voice> {
        let all = [("Discord", 0.8, false), ("Google Chrome", 1., false), ("Spotify", 0.35, false), ("A game with a very long name that does not fit", 0.6, true), ("Steam", 0.5, false), ("Teams", 0., false), ("VLC", 0.2, false), ("Zoom", 0.9, false), ("System sounds", 0.4, false)];
        all[..n].iter().enumerate().map(|(i, (name, volume, muted))| Voice { key: i as isize, app: if *name == "System sounds" { String::new() } else { format!("|{name}.exe") }, name: (*name).into(), volume: *volume, muted: *muted }).collect()
    }
    #[test] fn lists() {
        let mut p = example(8);
        p.go(Page::Networks);
        let row = |i: f32| HEAD + LINE * (i + 0.5);
        assert_eq!((p.height(), p.hit(80., row(2.)), p.hit(80., row(7.))), (HEAD + p.view() + 10., Hit::Line(2), Hit::None));
        for _ in 0..9 { p.wheel(false); }
        assert_eq!((p.hit(80., row(5.)), p.hit(80., row(0.))), (Hit::Line(7), Hit::Line(2)));
        p.go(Page::Networks);
        p.top = 999.;
        // Asking for the last one's password brings the box into view.
        p.ask(Some("Last".into()));
        let f = p.field(7);
        assert!(f.bottom <= HEAD + p.view(), "{f:?}");
        assert_eq!((p.hit(f.right + 10., f.top + 5.), p.hit(f.right - 5., f.top + 5.), p.hit(80., f.top - 5.)), (Hit::Join, Hit::Reveal, Hit::Line(7)));
        // A network that goes away takes its box with it.
        p.status.near.all.pop();
        assert_eq!((p.asked(), p.hit(80., row(5.))), (None, Hit::Line(6)));
        p.go(Page::Outputs);
        assert_eq!((p.height(), p.hit(80., row(1.)), p.hit(switch().left + 5., switch().top + 5.)), (HEAD + LINE * 3. + 10., Hit::Line(1), Hit::None));
        // The apps come below the outputs, each with an icon that silences it and a line.
        p.status.voices = voices(9);
        let ((a, b), y) = (groove(), HEAD + p.voice_top(1));
        assert_eq!((p.height(), p.voice_top(0), p.hit(80., row(1.))), (HEAD + p.view() + 10., LINE * 3. + TITLE, Hit::Line(1)));
        assert_eq!((p.hit(PAD + 10., y + 5.), p.hit((a + b) / 2., y + 35.), p.hit((a + b) / 2., y + 10.), p.hit(80., y - LINE - 5.)), (Hit::Quiet(1), Hit::Level(1, 0.5), Hit::None, Hit::None));
        // A held one stays held, wherever the mouse goes and whichever apps come.
        p.drag = Hit::Level(1, 0.5);
        p.status.voices.remove(0);
        assert_eq!(p.hit(9999., -50.), Hit::Level(1, 1.));
        p.drag = Hit::None;
        for _ in 0..19 { p.wheel(false); }
        assert_eq!(p.hit(PAD + 10., HEAD + p.view() - 5.), Hit::Quiet(8));
        p.go(Page::Languages);
        assert_eq!((p.height(), p.hit(80., row(1.)), p.hit(switch().left + 5., switch().top + 5.)), (HEAD + LINE * 2. + 10., Hit::Line(1), Hit::None));
    }
    /// Draws every page into pictures, without a window: cargo test pictures -- --ignored, then look in target\snap
    #[test] #[ignore] fn pictures() {
        let mut c = Canvas::new(1200, 900).unwrap();
        c.hold = true;
        let mut take = |name: &str, p: &Panel| {
            let (w, h) = ((WIDTH * 2.) as i32, (p.height() * 2.) as i32);
            c.motion.forget(0);
            c.paint(HWND::default(), windows::Win32::Foundation::RECT { left: 0, top: 0, right: w, bottom: h }, crate::SHADE, 2., |c| p.draw(c, Palette::default(), p.height())).unwrap();
            c.save(&format!("target\\snap\\{name}.bmp"));
        };
        let mut p = example(8);
        take("page-main", &p); p.awake = Some(Some(940)); p.hover = Hit::Awake(2); take("page-awake", &p); p.awake = Some(None);
        p.go(Page::Outputs); p.hover = Hit::Line(1); take("page-outputs", &p);
        p.status.voices = voices(4); p.status.voices.extend(voices(9).pop()); p.hover = Hit::Level(2, 0.35); take("page-mixer", &p); p.hover = Hit::Quiet(1); take("page-mixer-hover", &p);
        p.go(Page::Languages); take("page-languages", &p);
        p.go(Page::Networks); take("page-networks", &p);
        p.status.near.joining = Some("Office".into()); p.status.near.failed = Some("Neighbours upstairs with a very long name".into());
        p.ask(Some("Neighbours upstairs with a very long name".into())); p.typed = "correct horse".into(); take("page-password", &p);
        p.typed.push_str(" battery staple and more"); p.shown = true; take("page-password-shown", &p);
        p.ask(None); p.status.near.blocked = true; take("page-blocked", &p);
        p.status.wifi = Some(false); take("page-off", &p);
        use crate::blue::tests::fake;
        p.status.bluetooth = Some(true); p.status.paired.known = true;
        p.status.paired.all = vec![fake("WH-1000XM5", "\u{E7F6}", true, true, Some(80)), fake("JBL Flip 6", "\u{E7F5}", false, true, None), fake("MX Master 3", "\u{E962}", false, false, None)];
        p.go(Page::Devices); take("page-bluetooth", &p);
        assert_eq!(p.lines().len(), 4);
        p.status.paired.busy = Some(("JBL Flip 6".into(), true)); p.hover = Hit::Line(0); take("page-bluetooth-busy", &p);
        p.status.bluetooth = Some(false); take("page-bluetooth-off", &p);
    }
}
