//! The settings window. The bar itself shows what a choice does, so nothing here asks for an OK.
use crate::{board, calendar::DAY, clock, draw::*, image::{hsv, rgb, Image, Palette}, look::{self, Accent, Look, System, LOOKS}, motion::{FOLD, GLIDE, POP, TOUCH}, panel::{line, toggle}, skin::{self, Skin}, store::{Settings, Silent}, update, words::{f, t, LANGUAGES}};
use windows::{core::Result, Win32::Foundation::HWND};

pub const WIDTH: f32 = 548.;
const PAD: f32 = 16.;
const HEAD: f32 = 60.; // the pages, above what scrolls
const VIEW: f32 = 480.;
const LEFT: f32 = 172.; // where the controls start, after their names
const WHITE: [f32; 3] = [1.; 3];
/// The islands, in the order of `places::NAMES`.
pub const ISLANDS: [&str; 3] = ["Apps", "Pill", "Clock and tray"];
pub const PAGES: [&str; 6] = ["Looks", "Pill", "Bar", "Clock, tray", "Widgets", "About"];
const TILES: usize = 3; // widgets in a line
const SMALL: Font = Font { size: 12., ..TEXT };
// Names for the things that move.
pub const TALL: u32 = 1; const SCROLL: u32 = 2; const OVER: u32 = 4; const PRESS: u32 = 5; const ON: u32 = 6; const FILL: u32 = 7; const NEAR: u32 = 8; const SEEN: u32 = 9; const RING: u32 = 10; const PICKED: u32 = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick { Page, Mode, Accent, Edge, Screen, Size, Pattern, Colour, Ground, Arrive, Picture, Fit, Language, Copy, Share, Update, Links, Help }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slide { Hue, Strength, Clear, Tint, Corners, Much, Zoom, Speed, OwnHue, OwnStrength, GroundHue, GroundLight, Show, Blur, Big, Across, Down }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flip { Depth, Blur, Everywhere, Startup, Updates, Alone, Choice(usize), Brief(usize), Tray(usize), Island(usize), Silent(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { Close, Look(usize), Skin(usize), Pick(Pick, usize), Slide(Slide, f32), Flip(Flip), Drag, None }
enum Row { Head(&'static str), About(String), Looks, Skins, Pick(Pick, &'static str, Vec<String>, usize), Slide(Slide, &'static str), Flip(Flip, String, &'static str, bool), Tiles(Vec<(usize, bool)>) }
impl Row { fn tall(&self) -> f32 { match self { Row::Head(_) => 34., Row::About(_) => 72., Row::Looks | Row::Skins => 112., Row::Pick(..) => 46., Row::Tiles(_) => 44., Row::Flip(_, _, note, _) if !note.is_empty() => 52., _ => 42. } } }

pub struct Setup {
    pub window: HWND, pub open: Option<usize>, pub at: Option<(i32, i32)>, // its corner on the desktop, once it was moved
    page: usize, top: f32, pub hover: Hit, pub down: Hit, pub slide: Option<Slide>, pub held: Option<(i32, i32)>, // the slider or the place on the window that follows the mouse
    pub key: Option<usize>, // the part that has the keyboard, once a key was used
    pub screens: Vec<String>, pub programs: Vec<(String, String, bool)>, pub wall: Palette, pub system: System,
    pub startup: bool, // it opens when you sign in, as Windows had it when this window opened
    pub picture: Option<(ID2D1Bitmap, bool)>, // your own, in the pill
    pub logo: Option<ID2D1Bitmap>,
    pub name: String, // the screen it opened on, as `Settings::layout_on` wants it
    pub undo: bool, // there is a look from before the one that was opened
}
/// The part of a row of choices that belongs to one of them.
fn share(r: Rect, n: usize, i: usize) -> Rect { let w = (r.right - r.left) / n as f32; rect(r.left + i as f32 * w, r.top, w, r.bottom - r.top) }
fn pages() -> Rect { rect(PAD + 84., 15., 396., 30.) }
fn tile(y: f32, i: usize) -> Rect { let w = (WIDTH - PAD * 2. + 8.) / TILES as f32; rect(PAD + i as f32 * w, y + 3., w - 8., 38.) }
fn close() -> Rect { rect(WIDTH - PAD - 30., 15., 30., 30.) }
fn controls(y: f32) -> Rect { rect(LEFT, y + 8., WIDTH - PAD - LEFT, 30.) }
const TRACK: (f32, f32) = (LEFT + 8., WIDTH - PAD - 54.);
fn card(y: f32, i: usize) -> Rect { let w = (WIDTH - PAD * 2. - 32.) / 5.; rect(PAD + i as f32 * (w + 8.), y + 4., w, 66.) }

/// Where a slider stands, from 0 to 1.
fn part(set: &Settings, s: Slide) -> f32 {
    let (l, k) = (&set.look, &set.skin);
    let shade = |c: Option<[u8; 3]>, n: usize| c.map_or(0., |c| { let c = c.map(|c| c as f32 / 255.); let c = hsv(c[0], c[1], c[2]); [c.0, c.1][n] });
    let own = |n| shade(if let Accent::Own(c) = l.accent { Some(c) } else { None }, n);
    match s { Slide::Hue => own(0), Slide::Strength => own(1), Slide::Clear => l.clear as f32 / 100., Slide::Tint => l.tint as f32 / 100., Slide::Corners => l.corners as f32 / 100.,
        Slide::Much => k.much as f32 / 100., Slide::Zoom => k.size as f32 / 100., Slide::Speed => k.speed as f32 / 100., Slide::Show => k.show as f32 / 100., Slide::Blur => k.blur as f32 / 100., Slide::Big => k.big as f32 / 100., Slide::Across => k.across as f32 / 100., Slide::Down => k.down as f32 / 100., Slide::OwnHue => shade(k.accent, 0), Slide::OwnStrength => shade(k.accent, 1),
        Slide::GroundHue => k.ground.map_or(0., |g| g[0] as f32 / 359.), Slide::GroundLight => k.ground.map_or(0., |g| g[1] as f32 / 100.) }
}
pub fn bytes(c: [f32; 3]) -> [u8; 3] { c.map(|c| (c * 255.).round() as u8) }
pub fn own(c: [f32; 3]) -> Accent { Accent::Own(bytes(c)) }
/// Moves a slider to `v`.
pub fn set(set: &mut Settings, s: Slide, v: f32) {
    let now = |s| part(set, s);
    let (hue, strong, own_hue, own_strong) = (now(Slide::Hue), now(Slide::Strength).max(0.1), now(Slide::OwnHue), now(Slide::OwnStrength).max(0.1));
    let (l, k) = (&mut set.look, &mut set.skin);
    let (v, whole) = (v.clamp(0., 1.), |most: u32| (v.clamp(0., 1.) * most as f32).round() as u32);
    match s {
        // Never quite grey, or the colour itself would be forgotten.
        Slide::Hue => l.accent = own(rgb(v * 0.997, strong, 1.)),
        Slide::Strength => l.accent = own(rgb(hue, v.max(0.1), 1.)),
        Slide::Clear => l.clear = whole(100), Slide::Tint => l.tint = whole(100), Slide::Corners => l.corners = whole(100),
        Slide::Much => k.much = whole(100), Slide::Zoom => k.size = whole(100), Slide::Speed => k.speed = whole(100), Slide::Show => k.show = whole(100), Slide::Blur => k.blur = whole(100), Slide::Big => k.big = whole(100), Slide::Across => k.across = whole(100), Slide::Down => k.down = whole(100),
        Slide::OwnHue => k.accent = Some(bytes(rgb(v * 0.997, own_strong, 1.))), Slide::OwnStrength => k.accent = Some(bytes(rgb(own_hue, v.max(0.1), 1.))),
        Slide::GroundHue => k.ground = Some([whole(359), k.ground.map_or(0, |g| g[1])]), Slide::GroundLight => k.ground = Some([k.ground.map_or(0, |g| g[0]), whole(100)]),
    }
}

impl Setup {
    pub fn new(window: HWND) -> Self { Self { window, open: None, at: None, page: 0, top: 0., hover: Hit::None, down: Hit::None, slide: None, held: None, key: None, screens: vec![], programs: vec![], wall: Default::default(), system: look::system(), startup: false, picture: None, logo: None, name: String::new(), undo: false } }
    pub fn close(&mut self) { *self = Self { page: self.page, picture: self.picture.take(), system: self.system, ..Self::new(self.window) }; }
    pub fn go(&mut self, page: usize) { (self.page, self.top) = (page, 0.); }
    fn rows(&self, s: &Settings) -> Vec<(f32, Row)> {
        let words = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let choice = |i: usize, note| Row::Flip(Flip::Choice(i), t(crate::CHOICES[i].1).into(), note, s.has(crate::CHOICES[i].0));
        let l = &s.look;
        let v = match self.page {
            0 => {
                let mut v = vec![Row::Looks, Row::Pick(Pick::Mode, t("Brightness"), words(&[t("Dark"), t("Light"), t("Like Windows")]), l.mode as usize),
                    Row::Pick(Pick::Accent, t("Colour"), words(&[t("Wallpaper"), "Windows", t("My own")]), match l.accent { Accent::Wallpaper => 0, Accent::Windows => 1, Accent::Own(_) => 2 })];
                if matches!(l.accent, Accent::Own(_)) { v.extend([Row::Slide(Slide::Hue, t("My colour")), Row::Slide(Slide::Strength, t("How strong"))]); }
                v.extend([Row::Slide(Slide::Tint, t("Background tint")), Row::Slide(Slide::Clear, t("Transparency"))]);
                if l.clear > 0 { v.push(Row::Flip(Flip::Blur, t("Frosted glass").into(), t("Blurs what is behind the bar. Windows that open always are"), l.blur)); }
                v.extend([Row::Slide(Slide::Corners, t("Round corners")), Row::Flip(Flip::Depth, t("Depth and glow").into(), t("Deeper shadows, and the colours of the song in the pill"), !l.flat)]);
                let mut share = words(&[t("Save\u{2026}"), t("Open\u{2026}")]);
                if self.undo { share.push(t("Undo").into()); }
                v.push(Row::Pick(Pick::Share, t("Share your look"), share, usize::MAX));
                v
            }
            1 => {
                let k = &s.skin;
                let mut v = vec![Row::Skins, Row::Pick(Pick::Pattern, t("Pattern"), words(&[t("None"), t("Dots"), t("Threads"), t("Stripes")]), k.pattern as usize)];
                if k.pattern != skin::Pattern::None { v.extend([Row::Slide(Slide::Much, t("Pattern strength")), Row::Slide(Slide::Zoom, t("Pattern size")), Row::Slide(Slide::Speed, t("Pattern speed"))]); }
                v.push(Row::Pick(Pick::Colour, t("Colour"), words(&[t("Like the bar"), t("My own")]), k.accent.is_some() as usize));
                if k.accent.is_some() { v.extend([Row::Slide(Slide::OwnHue, t("My colour")), Row::Slide(Slide::OwnStrength, t("How strong"))]); }
                v.push(Row::Pick(Pick::Ground, t("Background"), words(&[t("Like the bar"), t("My own")]), k.ground.is_some() as usize));
                if k.ground.is_some() { v.extend([Row::Slide(Slide::GroundHue, t("Background colour")), Row::Slide(Slide::GroundLight, t("Brightness"))]); }
                v.push(Row::Pick(Pick::Arrive, t("When news arrives"), words(&[t("Light"), t("Static"), t("Rings")]), k.arrive as usize));
                let some = !k.picture.is_empty();
                v.push(Row::Pick(Pick::Picture, t("My picture"), vec![if some { k.picture.clone() } else { t("Choose\u{2026}").into() }, t("None").into()], !some as usize));
                if some { v.extend([Row::Slide(Slide::Show, t("Picture strength")), Row::Pick(Pick::Fit, t("Picture place"), words(&[t("Fill"), t("Left"), t("Right")]), k.fit as usize), Row::Slide(Slide::Big, t("Picture size")), Row::Slide(Slide::Across, t("Left and right")), Row::Slide(Slide::Down, t("Up and down")), Row::Slide(Slide::Blur, t("Picture blur"))]); }
                v
            }
            2 => {
                let mut v = vec![Row::Pick(Pick::Edge, if self.name.is_empty() { t("Edge of the screen") } else { t("Edge of this screen") }, words(&[t("Bottom"), t("Top"), t("Left"), t("Right")]), s.edge_on(&self.name) as usize)];
                if self.screens.len() > 1 { v.push(Row::Pick(Pick::Screen, t("Screens"), std::iter::once(t("All").into()).chain((1..=self.screens.len()).map(|n| n.to_string())).collect(), self.screens.iter().position(|n| *n == s.screen).map_or(0, |n| n + 1))); }
                v.push(Row::Pick(Pick::Size, t("Size"), crate::SIZES.iter().map(|s| t(s.1).into()).collect(), crate::SIZES.iter().position(|n| n.0 == s.size()).unwrap_or(usize::MAX)));
                v.extend([0, 6, 1, 2, 11, 9, 3, 7].map(|i| choice(i, "")));
                if self.screens.len() > 1 { v.push(Row::Flip(Flip::Everywhere, t("All open apps on every screen").into(), "", s.everywhere)); }
                v.push(Row::Pick(Pick::Language, t("Language"), words(&LANGUAGES.map(|l| l.1)), LANGUAGES.iter().position(|l| l.0 == s.language).unwrap_or(0)));
                v.push(Row::Pick(Pick::Copy, t("All settings"), words(&[t("Save a copy\u{2026}"), t("Restore\u{2026}")]), usize::MAX));
                v.push(Row::Flip(Flip::Startup, t("Start with Windows").into(), t("Gumdrop opens by itself when you sign in"), self.startup));
                v.push(Row::Flip(Flip::Updates, t("Look for updates").into(), t("Asks GitHub a few times a day"), !s.has(update::OFF)));
                if update::installed() && !s.has(update::OFF) { v.push(Row::Flip(Flip::Alone, t("Install updates by itself").into(), t("A day after they come out, while nobody uses the PC"), s.has(update::ALONE))); }
                let off = s.layout_on(&self.name).off;
                v.push(Row::Head(t("Show on this screen")));
                v.extend((0..3).map(|k| Row::Flip(Flip::Island(k), t(ISLANDS[k]).into(), "", !off[k])));
                v
            }
            4 => {
                let all: Vec<_> = board::briefs().map(|(i, k)| (i, k.3, s.bar.iter().any(|n| n == k.0))).collect();
                board::GROUPS.iter().enumerate().flat_map(|(g, name)| {
                    let own: Vec<_> = all.iter().filter(|w| w.1 == g).map(|w| (w.0, w.2)).collect();
                    std::iter::once(Row::Head(t(name))).chain(own.chunks(TILES).map(|c| Row::Tiles(c.to_vec())).collect::<Vec<_>>())
                }).collect()
            }
            5 => {
                let (new, last) = (update::NEW.lock().unwrap().clone(), *update::LAST.lock().unwrap());
                let state = match (&new, last) { (_, update::Look::Now) => t("Looking for a newer version\u{2026}").into(), (Some(o), _) => f("Gumdrop {} is out", &[&o.version]), (_, update::Look::Done) => t("This is the newest version").into(), (_, update::Look::Failed) => t("GitHub did not answer").into(), _ => t("Not looked for a newer version yet").into() };
                vec![Row::About(state), Row::Pick(Pick::Update, t("Updates"), words(&[if new.is_none() { t("Check now") } else if update::installed() { t("Install now") } else { t("See it on GitHub") }]), usize::MAX),
                    Row::Pick(Pick::Links, t("More"), words(&[t("What\u{2019}s new"), "GitHub"]), usize::MAX), Row::Pick(Pick::Help, t("Help"), words(&[t("Report a problem"), t("Licence")]), usize::MAX)]
            }
            _ => {
                let mut v = vec![choice(8, t("Messages go to the list without a word")), choice(10, t("How long you use each app. It stays on this PC")), choice(12, t("In Explorer and on the desktop. The arrow keys go to the next file, Space or Esc closes it")), choice(4, ""), choice(5, "")];
                if !s.silent.is_empty() { v.push(Row::Head(t("Silenced apps"))); }
                v.extend(s.silent.iter().enumerate().map(|(i, a)| Row::Flip(Flip::Silent(i), silence(a), "", true)));
                if !self.programs.is_empty() { v.push(Row::Head(t("Tray icons that stay in the bar"))); }
                v.extend(self.programs.iter().enumerate().map(|(i, p)| Row::Flip(Flip::Tray(i), if p.1.is_empty() { p.0.clone() } else { p.1.clone() }, "", s.tray.contains(&p.0))));
                v
            }
        };
        let mut y = 0.;
        v.into_iter().map(|r| { let at = y; y += r.tall(); (at, r) }).collect()
    }
    fn length(&self, s: &Settings) -> f32 { self.rows(s).last().map_or(0., |r| r.0 + r.1.tall()) }
    pub fn height(&self, s: &Settings) -> f32 { HEAD + self.length(s).min(VIEW) + 12. }
    fn top(&self, s: &Settings) -> f32 { self.top.min(self.length(s) - VIEW).max(0.) }
    pub fn wheel(&mut self, s: &Settings, up: bool) { self.top = self.top(s) + if up { -60. } else { 60. }; self.top = self.top(s); }
    /// Everything that can be clicked, in order, with what it is called and where it is.
    pub fn parts(&self, s: &Settings) -> Vec<(Hit, String, Rect)> {
        let said = |on: bool| if on { t(", on") } else { t(", off") };
        let mut v: Vec<_> = PAGES.iter().enumerate().map(|(i, p)| (Hit::Pick(Pick::Page, i), format!("{}{}", f("{}, page", &[&t(p)]), if i == self.page { t(", chosen") } else { "" }), share(pages(), PAGES.len(), i))).collect();
        v.push((Hit::Close, t("Close").into(), close()));
        for (y, row) in self.rows(s) {
            let y = HEAD + y - self.top(s);
            match &row {
                Row::Head(_) => {}
                Row::About(state) => v.push((Hit::None, format!("Gumdrop {}, {state}", update::VERSION), rect(PAD - 8., y, WIDTH - PAD * 2. + 16., row.tall()))), // nothing to click, but a screen reader finds it
                Row::Looks => v.extend(LOOKS.iter().enumerate().map(|(i, (n, l))| (Hit::Look(i), format!("{}{}", f("{}, look", &[&t(n)]), if l.same(&s.look) { t(", chosen") } else { "" }), { let c = card(y, i); rect(c.left, c.top, c.right - c.left, 92.) }))),
                Row::Skins => v.extend(skins(s).iter().enumerate().map(|(i, (n, _, on))| (Hit::Skin(i), format!("{}{}", f("{}, pill style", &[n]), if *on { t(", chosen") } else { "" }), { let c = card(y, i); rect(c.left, c.top, c.right - c.left, 92.) }))),
                Row::Pick(p, name, all, on) => v.extend(all.iter().enumerate().map(|(i, one)| (Hit::Pick(*p, i), format!("{name}, {one}{}", if i == *on { t(", chosen") } else { "" }), share(controls(y), all.len(), i)))),
                Row::Slide(p, name) => { let k = part(s, *p); v.push((Hit::Slide(*p, k), format!("{name}, {}", says(k)), rect(TRACK.0 - 10., y, TRACK.1 - TRACK.0 + 20., row.tall()))) }
                Row::Tiles(all) => v.extend(all.iter().enumerate().map(|(n, (i, on))| (Hit::Flip(Flip::Brief(*i)), format!("{}{}", t(board::BRIEF[*i].1), said(*on)), tile(y, n)))),
                Row::Flip(p, name, _, on) => v.push((Hit::Flip(*p), format!("{name}{}", said(*on)), rect(PAD - 8., y, WIDTH - PAD * 2. + 16., row.tall()))),
            }
        }
        v
    }
    pub fn hit(&self, s: &Settings, x: f32, y: f32) -> Hit {
        let at = ((x - TRACK.0) / (TRACK.1 - TRACK.0)).clamp(0., 1.);
        if let Some(p) = self.slide { return Hit::Slide(p, at) } // while dragging, the mouse may wander off the line
        let scrolled = (HEAD..HEAD + self.length(s).min(VIEW)).contains(&y);
        match self.parts(s).iter().enumerate().find(|(i, p)| inside(&p.2, x, y) && (*i <= PAGES.len() || scrolled)).map(|p| p.1.0) { Some(Hit::Slide(p, _)) => Hit::Slide(p, at), Some(h) => h, None if y < HEAD => Hit::Drag, None => Hit::None }
    }
    /// Moves the keyboard by `by` parts and brings that part into view.
    pub fn step(&mut self, s: &Settings, by: isize) { let n = self.parts(s).len() as isize; self.key_to(s, self.key.map_or(if by > 0 { 0 } else { n - 1 }, |k| (k as isize + by).rem_euclid(n)) as usize); }
    pub fn key_to(&mut self, s: &Settings, n: usize) {
        let Some((_, _, r)) = self.parts(s).into_iter().nth(n) else { return };
        self.key = Some(n);
        if n <= PAGES.len() { return } // the pages and the cross never scroll
        let (from, to) = (r.top - HEAD + self.top(s), r.bottom - HEAD + self.top(s));
        self.top = self.top(s).clamp((to - VIEW).max(0.), from);
    }
    pub fn pieces(&self, s: &Settings) -> Vec<Rect> {
        let end = HEAD + self.length(s).min(VIEW);
        std::iter::once(rect(0., 0., WIDTH, HEAD)).chain(self.rows(s).iter().filter(|r| HEAD + r.0 < end).map(|r| rect(0., HEAD + r.0, WIDTH, r.1.tall().min(end - HEAD - r.0)))).collect()
    }

    pub fn draw(&self, c: &mut Canvas, s: &Settings, pal: Palette, h: f32) -> Result<()> {
        c.plate(rect(0., 0., WIDTH, h), 24., crate::SHADE, pal)?;
        c.text(t("Settings"), rect(PAD + 4., 15., 80., 30.), Font { size: 14., bold: true, ..TEXT }, WHITE, 1.)?;
        self.choices(c, pal, Pick::Page, &PAGES.map(t), self.page, pages())?;
        let over = c.motion.to(OVER, 0, (self.hover == Hit::Close) as u8 as f32, TOUCH);
        c.fill(close(), 10., WHITE, 0.12 * over)?;
        c.text("\u{E711}", close(), Font { size: 11., icons: true, centre: true, bold: false }, WHITE, 0.7 + 0.3 * over)?;
        let (top, all) = (self.top(s), self.length(s));
        let seen = c.motion.from(SEEN, self.page as isize, 0., 1., FOLD);
        for i in (0..PAGES.len()).filter(|i| *i != self.page) { c.motion.set(SEEN, i as isize, 0.); }
        c.clip(rect(0., HEAD, WIDTH, h - HEAD - 8.), |c| {
            let slid = c.motion.to(SCROLL, self.page as isize, top, GLIDE);
            c.moved(1., (0., 0.), (0., 10. * (1. - seen) + top - slid), seen, |c| {
                for (y, row) in self.rows(s) {
                    let y = HEAD + y - top;
                    if y + row.tall() + 60. < HEAD || y > h + 60. { continue }
                    self.row(c, s, pal, y, &row)?;
                }
                self.ring(c, s, self.key.filter(|k| *k > PAGES.len()))?;
                Ok::<(), windows::core::Error>(())
            })?;
            if all > VIEW { c.fill(rect(WIDTH - 7., HEAD + slid / all * VIEW, 3., VIEW / all * VIEW), 1.5, WHITE, 0.22)?; }
            Ok::<(), windows::core::Error>(())
        })?;
        self.ring(c, s, self.key.filter(|k| *k <= PAGES.len()))
    }
    /// Shows where the keyboard is.
    fn ring(&self, c: &mut Canvas, s: &Settings, key: Option<usize>) -> Result<()> {
        let Some((_, _, r)) = key.and_then(|k| self.parts(s).into_iter().nth(k)) else { return Ok(()) };
        c.frame(rect(r.left + 1., r.top + 1., r.right - r.left - 2., r.bottom - r.top - 2.), 10., WHITE, 0.8)
    }
    /// A few words in a row, with a light that glides to the chosen one.
    fn choices(&self, c: &mut Canvas, pal: Palette, p: Pick, all: &[&str], on: usize, r: Rect) -> Result<()> {
        c.fill(r, 10., WHITE, 0.07)?;
        let inset = |r: Rect| rect(r.left + 3., r.top + 3., r.right - r.left - 6., r.bottom - r.top - 6.);
        // Placed from the top of its row, or it would chase the page while that scrolls.
        let flat = rect(r.left, 0., r.right - r.left, r.bottom - r.top);
        c.moved(1., (0., 0.), (0., r.top), 1., |c| c.glow(PICKED + p as u32, (on < all.len()).then(|| inset(share(flat, all.len(), on))), 8., pal.accent, 1.))?;
        for (i, t) in all.iter().enumerate() {
            let near = c.motion.to(OVER, 100 + p as isize * 20 + i as isize, (self.hover == Hit::Pick(p, i)) as u8 as f32, TOUCH);
            c.text(t, share(r, all.len(), i), Font { centre: true, ..SMALL }, if i == on { pal.back } else { WHITE }, if i == on { 1. } else { 0.75 + 0.25 * near })?;
        }
        Ok(())
    }
    /// Something ready-made to choose, with its name under it.
    #[allow(clippy::too_many_arguments)]
    fn card(&self, c: &mut Canvas, pal: Palette, y: f32, i: usize, hit: Hit, name: &str, on: bool, draw: impl FnOnce(&mut Canvas, Rect) -> Result<()>) -> Result<()> {
        let (r, down, n) = (card(y, i), self.down == hit, i as isize + if matches!(hit, Hit::Skin(_)) { 20 } else { 0 });
        let up = c.motion.to(OVER, 10 + n, (self.hover == hit) as u8 as f32, GLIDE);
        let k = c.motion.to(PRESS, n, if down { 0.95 } else { 1. }, if down { TOUCH } else { POP });
        c.moved(k * (1. + 0.03 * up), ((r.left + r.right) / 2., (r.top + r.bottom) / 2.), (0., 0.), 1., |c| draw(c, r))?;
        let ring = c.motion.to(RING, n, on as u8 as f32, GLIDE).clamp(0., 1.);
        if ring > 0.02 { c.frame(rect(r.left - 2., r.top - 2., r.right - r.left + 4., r.bottom - r.top + 4.), 13., pal.accent, ring)?; }
        c.text(name, rect(r.left, r.bottom + 4., r.right - r.left, 20.), Font { centre: true, bold: on, ..SMALL }, WHITE, if on { 1. } else { 0.75 })
    }
    fn row(&self, c: &mut Canvas, s: &Settings, pal: Palette, y: f32, row: &Row) -> Result<()> {
        let name = |c: &mut Canvas, t: &str, h: f32| c.text(t, rect(PAD + 4., y, LEFT - PAD - 8., h), TEXT, WHITE, 0.95);
        match row {
            Row::Head(t) => c.text(t, rect(PAD + 4., y + 8., WIDTH, 24.), Font { bold: true, ..SMALL }, WHITE, 0.65),
            Row::About(state) => {
                if let Some(b) = &self.logo { c.picture(b, rect(PAD + 4., y + 10., 48., 48.), 0., 1.)?; }
                c.text(&format!("Gumdrop {}", update::VERSION), rect(PAD + 66., y + 10., WIDTH - PAD * 2. - 70., 26.), Font { size: 16., bold: true, ..TEXT }, WHITE, 1.)?;
                c.text(state, rect(PAD + 66., y + 35., WIDTH - PAD * 2. - 70., 20.), SMALL, WHITE, 0.65)
            }
            Row::Looks => {
                let on = LOOKS.iter().position(|l| l.1.same(&s.look));
                for (i, (n, l)) in LOOKS.iter().enumerate() { self.card(c, pal, y, i, Hit::Look(i), t(n), on == Some(i), |c, r| sample(c, &Look { accent: s.look.accent, ..*l }, self.wall, self.system, r))?; }
                Ok(())
            }
            Row::Skins => {
                let bar = s.look.wear(self.wall, self.system);
                for (i, (t, k, on)) in skins(s).iter().enumerate() { let own = self.picture.as_ref().filter(|_| k.picture == s.skin.picture && !k.picture.is_empty()); self.card(c, pal, y, i, Hit::Skin(i), t, *on, |c, r| pill(c, k, own, look::dress(bar, k), self.wall, r))?; }
                Ok(())
            }
            Row::Pick(p, t, all, on) => { name(c, t, row.tall())?; self.choices(c, pal, *p, &all.iter().map(|s| s.as_str()).collect::<Vec<_>>(), *on, controls(y)) }
            Row::Slide(p, t) => {
                name(c, t, row.tall())?;
                let (n, v, mid, held) = (*p as isize, part(s, *p), y + row.tall() / 2., self.slide == Some(*p));
                let near = c.motion.to(NEAR, n, if held { 1.6 } else if matches!(self.hover, Hit::Slide(o, _) if o == *p) { 1. } else { 0. }, GLIDE);
                let v = c.motion.to(FILL, n, v, if held { (0.05, 0.) } else { GLIDE }).clamp(0., 1.);
                if matches!(p, Slide::Hue | Slide::OwnHue | Slide::GroundHue) {
                    let w = (TRACK.1 - TRACK.0) / 48.;
                    for x in [TRACK.0, TRACK.1] { c.fill(rect(x - 4., mid - 4., 8., 8.), 4., rgb(0., 0.75, 0.95), 1.)?; }
                    for i in 0..48 { let x = TRACK.0 + i as f32 * w; c.fill(rect(x, mid - 4., w + 0.5, 8.), 0., rgb(i as f32 / 48., 0.75, 0.95), 1.)?; }
                    let (x, k) = (TRACK.0 + (TRACK.1 - TRACK.0) * v, 9. + near);
                    c.fill(rect(x - k - 1., mid - k - 1., k * 2. + 2., k * 2. + 2.), k + 1., [0.; 3], 0.25)?;
                    c.fill(rect(x - k, mid - k, k * 2., k * 2.), k, PEARL, 1.)?;
                    c.fill(rect(x - k + 3., mid - k + 3., k * 2. - 6., k * 2. - 6.), k - 3., rgb(v, 0.85, 0.95), 1.)?;
                    return Ok(())
                }
                line(c, pal, TRACK, mid, v, near)?;
                c.text(&says(part(s, *p)), rect(TRACK.1 + 16., y, 44., row.tall()), SMALL, WHITE, 0.65)
            }
            Row::Tiles(all) => {
                for (n, (i, on)) in all.iter().enumerate() {
                    let (r, k, id) = (tile(y, n), &board::BRIEF[*i], 400 + *i as isize);
                    let (near, lit) = (c.motion.to(NEAR, 1000 + id, (self.hover == Hit::Flip(Flip::Brief(*i))) as u8 as f32, TOUCH), c.motion.to(ON, id, *on as u8 as f32, GLIDE).clamp(0., 1.));
                    c.fill(r, 11., WHITE, 0.055 + 0.05 * near)?;
                    if lit > 0.02 { c.fill(r, 11., pal.accent, 0.2 * lit)?; c.frame(r, 11., pal.accent, lit)?; }
                    c.text(board::mark(k), rect(r.left + 8., r.top, 20., 38.), Font { size: 14., icons: true, centre: true, bold: false }, if *on { pal.accent } else { WHITE }, 0.7 + 0.3 * lit)?;
                    c.text(t(k.1), rect(r.left + 35., r.top, r.right - r.left - 41., 38.), SMALL, WHITE, 0.85 + 0.15 * lit)?;
                }
                Ok(())
            }
            Row::Flip(p, t, note, on) => {
                let n = match p { Flip::Depth => 0, Flip::Everywhere => 1, Flip::Startup => 2, Flip::Updates => 3, Flip::Blur => 4, Flip::Alone => 5, Flip::Island(i) => 6 + i, Flip::Silent(i) => 200 + i, Flip::Choice(i) => 10 + i, Flip::Brief(i) => 400 + i, Flip::Tray(i) => 100 + i } as isize;
                let near = c.motion.to(NEAR, 1000 + n, (self.hover == Hit::Flip(*p)) as u8 as f32, TOUCH);
                c.fill(rect(PAD - 8., y + 1., WIDTH - PAD * 2. + 16., row.tall() - 2.), 12., WHITE, 0.05 * near)?;
                let (first, w) = (if note.is_empty() { row.tall() } else { 32. }, WIDTH - PAD * 2. - 64.);
                c.text(t, rect(PAD + 4., y, w, first), TEXT, WHITE, 0.95)?;
                c.text(note, rect(PAD + 4., y + 24., w, 20.), SMALL, WHITE, 0.6)?;
                let k = c.motion.to(ON, n, *on as u8 as f32, GLIDE);
                toggle(c, pal, rect(WIDTH - PAD - 44., y + row.tall() / 2. - 11., 40., 22.), k, near)
            }
        }
    }
}
/// A silenced app, and until when.
pub fn silence(a: &Silent) -> String { if a.until == 0 { a.name.clone() } else { f("{}, until {}", &[&a.name, &clock::at(a.until.rem_euclid(DAY))]) } }
fn says(v: f32) -> String { format!("{:.0}%", v * 100.) }
/// The styles to choose from, and whether each is the one that is on. Your own is there once you changed something.
fn skins(s: &Settings) -> Vec<(&'static str, Skin, bool)> {
    let mut v: Vec<_> = skin::ready().into_iter().map(|(n, k)| { let on = k == s.skin; (n, k, on) }).collect();
    let own = !v.iter().any(|k| k.2);
    if let Some(k) = if own { Some(s.skin.clone()) } else { s.mine.clone() } { v.push((t("Yours"), k, own)); }
    v
}
/// The left end of a pill in that style, cut off by the card.
fn pill(c: &mut Canvas, k: &Skin, own: Option<&(ID2D1Bitmap, bool)>, p: Palette, wall: Palette, r: Rect) -> Result<()> {
    let (h, s, _) = hsv(wall.accent[0], wall.accent[1], wall.accent[2]);
    c.fill(r, 11., rgb(h, s * 0.9, 0.62), 1.)?;
    let (at, scale) = (rect(r.left + 6., r.top + 20., r.right - r.left - 12., 26.), c.last.1);
    let (w, t) = ((((at.right - at.left) * scale) as u32).max(1), (26. * scale) as u32);
    let (pale, round) = (look::ink(p.back) != WHITE, c.round);
    let b = c.bitmap(&Image { w, h: t, bgra: skin::sample(k, w as usize, t as usize, scale * 0.6, p.back, p.accent, round, pale) })?;
    c.picture(&b, at, 0., 1.)?;
    if let Some(b) = own { c.backdrop(b, at, 13., k)?; c.shadow = false; }
    c.fill(rect(at.left + 9., at.top + 11.5, 26., 3.), 1.5, if pale { look::ink(p.back) } else { PEARL }, 0.9)
}
/// A small desktop with a bar in that look.
fn sample(c: &mut Canvas, l: &Look, wall: Palette, system: System, r: Rect) -> Result<()> {
    let p = l.wear(wall, system);
    let ink = if look::ink(p.back) == WHITE { PEARL } else { look::ink(p.back) };
    let (h, s, _) = hsv(wall.accent[0], wall.accent[1], wall.accent[2]);
    c.fill(r, 11., rgb(h, s * 0.9, 0.62), 1.)?;
    c.shape(rect(r.left + 14., r.top + 6., 52., 52.), 26., rgb((h + 0.08) % 1., s, 0.85), 0.35)?;
    let island = |c: &mut Canvas, x: f32, y: f32, w: f32, h: f32| -> Result<()> {
        let round = h.min(16.) / 2. * l.corners as f32 / 100.;
        if !l.flat { c.shape(rect(x - 1., y, w + 2., h + 2.), round + 1., [0.; 3], 0.22)?; }
        if l.clear > 0 { c.shape(rect(x - 0.5, y - 0.5, w + 1., h + 1.), round + 0.5, PEARL, 0.3)?; }
        c.shape(rect(x, y, w, h), round, p.back, 1. - l.clear as f32 / 100.)
    };
    let (x, y, w) = (r.left + 6., r.bottom - 20., r.right - r.left - 12.);
    island(c, x + w - 34., r.top + 9., 34., 30.)?;
    for (i, a) in [0.9, 0.5].into_iter().enumerate() { c.fill(rect(x + w - 28., r.top + 16. + i as f32 * 8., 22. - i as f32 * 8., 3.), 1.5, if i == 0 { p.accent } else { ink }, a)?; }
    for (at, wide) in [(0., 26.), (30., w - 48.), (w - 14., 14.)] { island(c, x + at, y, wide, 14.)?; }
    for i in 0..2 { c.fill(rect(x + 6. + i as f32 * 8., y + 4., 6., 6.), 3., if i == 0 { p.accent } else { ink }, 0.9)?; }
    c.fill(rect(x + 35., y + 5.5, (w - 58.).max(3.), 3.), 1.5, ink, 0.8)?;
    c.fill(rect(x + w - 9.5, y + 4.5, 5., 5.), 2.5, ink, 0.8)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn everything_can_be_reached() {
        let (mut p, mut s) = (Setup::new(HWND::default()), Settings::default());
        p.screens = vec!["a".into(), "b".into()];
        p.programs = (0..12).map(|i| (format!("{i}.exe"), String::new(), false)).collect();
        s.look.accent = Accent::Own([200, 40, 40]);
        s.skin = Skin { accent: Some([200, 40, 40]), ground: Some([90, 40]), picture: "a.png".into(), ..skin::ready()[1].1.clone() };
        for page in 0..PAGES.len() {
            p.go(page);
            assert_eq!(p.hit(&s, 60., 10.), Hit::Drag);
            for n in 0..p.parts(&s).len() {
                p.key_to(&s, n);
                let (hit, name, r) = p.parts(&s).into_iter().nth(n).unwrap();
                let at = p.hit(&s, (r.left + r.right) / 2., (r.top + r.bottom) / 2.);
                assert!(at == hit || matches!((at, hit), (Hit::Slide(a, _), Hit::Slide(b, _)) if a == b), "{name}: {at:?}");
                assert!(r.left >= 0. && r.right <= WIDTH && r.bottom <= p.height(&s), "{name}");
            }
        }
    }
    #[test] fn sliders_stay_where_they_are_put() {
        let mut l = Settings { look: Look { accent: Accent::Own([255, 0, 0]), ..Default::default() }, skin: Skin { accent: Some([255, 0, 0]), ground: Some([0, 50]), ..Default::default() }, ..Default::default() };
        for p in [Slide::Strength, Slide::Hue, Slide::Clear, Slide::Tint, Slide::Corners, Slide::Much, Slide::Zoom, Slide::Speed, Slide::Show, Slide::Blur, Slide::Big, Slide::Across, Slide::Down, Slide::OwnStrength, Slide::OwnHue, Slide::GroundHue, Slide::GroundLight] { set(&mut l, p, 0.4); assert!((part(&l, p) - 0.4).abs() < 0.011, "{p:?}"); }
        set(&mut l, Slide::Strength, 0.);
        assert!((part(&l, Slide::Hue) - 0.4).abs() < 0.03, "grey forgets the colour");
    }
    #[test] fn scrolling_moves_only_the_page() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let (mut c, mut p, mut s) = (Canvas::new(1000, 1200).unwrap(), Setup::new(HWND::default()), Settings::default());
        s.skin = Skin { accent: Some([200, 40, 40]), ground: Some([90, 40]), picture: "a.png".into(), ..skin::ready()[1].1.clone() }; // makes the page long enough
        (c.hold, c.motion.on) = (true, true);
        p.go(1);
        let (pal, h) = (s.look.wear(p.wall, p.system), p.height(&s));
        // Down and up once first, because a highlight fades in the first time its row is seen.
        for (n, up) in [false, true, false, true].into_iter().flat_map(|up| [up; 12]).enumerate() {
            let mut show = |p: &Setup| { c.paint(HWND::default(), windows::Win32::Foundation::RECT { left: 0, top: 0, right: WIDTH as i32, bottom: h as i32 }, crate::SHADE, 1., |c| p.draw(c, &s, pal, h)).unwrap(); c.motion.step(0.02) };
            while !show(&p).is_empty() {}
            p.wheel(&s, up);
            for (_, what) in show(&p) { assert!(n < 24 || what.iter().all(|w| *w == SCROLL), "{what:?} moved too"); }
            assert!(p.top(&s) > 0. || up, "the page is too short to scroll");
        }
    }
    /// Writes every page in every look to target\setup-*.bmp.
    #[test] #[ignore] fn pictures() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let mut c = Canvas::new(1000, 1200).unwrap();
        c.hold = true;
        let (mut p, mut s) = (Setup::new(HWND::default()), Settings::default());
        p.screens = vec!["a".into(), "b".into()];
        p.programs = vec![("a.exe".into(), "An app".into(), true)];
        for (name, l) in LOOKS { for page in 0..PAGES.len() {
            s.look = Look { accent: if page == 0 && l.tint == 100 { Accent::Own([255, 90, 160]) } else { Accent::Wallpaper }, ..l };
            s.skin = skin::ready()[LOOKS.iter().position(|o| o.0 == name).unwrap_or(0) % 3].1.clone();
            c.look = s.look;
            p.go(page);
            c.motion = Default::default();
            let (pal, h) = (s.look.wear(p.wall, p.system), p.height(&s));
            c.paint(HWND::default(), windows::Win32::Foundation::RECT { left: 0, top: 0, right: (WIDTH * 1.5) as i32, bottom: (h * 1.5) as i32 }, crate::SHADE, 1.5, |c| p.draw(c, &s, pal, h)).unwrap();
            c.save(&format!("target\\setup-{name}-{page}.bmp"));
        } }
    }
}
