//! The wallpaper browser. The pictures are the ones the people of Wikimedia Commons chose as their best. All of them are free to use, and who made each one is always shown.
use crate::{board::{fetch, short}, draw::*, image::{self, Image, Palette}, motion::FOLD, store, words::{f, t}};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex}, time::Duration};
use windows::{core::*, Data::Json::JsonObject, Foundation::Uri, Win32::{Foundation::*, Graphics::Direct2D::ID2D1Bitmap, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}}};

pub const WIDTH: f32 = 760.;
pub const HEIGHT: f32 = 536.;
const PAD: f32 = 18.;
const GAP: f32 = 10.;
const CELL: (f32, f32) = ((WIDTH - PAD * 2. - GAP * 3.) / 4., 110.);
const PAGE: usize = 12;
const MANY: usize = 50; // the most the library tells about in one answer
const GLOW: u32 = 1;
const WHITE: [f32; 3] = [1.; 3];
/// What a button says, and its category on Wikimedia Commons.
pub const KINDS: [(&str, &str); 8] = [("Landscapes", "Featured pictures of landscapes"), ("Mountains", "Featured pictures of mountains"), ("Cities", "Featured pictures of cityscapes"), ("Buildings", "Featured pictures of buildings"),
    ("Flowers", "Featured pictures of flowers"), ("Birds", "Featured pictures of birds in flight"), ("Evening", "Featured pictures of twilights"), ("Space", "Featured pictures from NASA")];

#[derive(Clone, Debug, PartialEq, Default)]
struct Pic { name: String, by: String, licence: String, page: String, small: String, /// The best size first, then what to try when it cannot be had.
    big: Vec<String> }
impl Pic { fn credit(&self) -> String { format!("{}  \u{2022}  {}  \u{2022}  {}", short(&self.name, 46), short(&self.by, 34), self.licence) } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit { None, Field, Close, Surprise, Back, Kind(usize), Picture(usize), Credit }
/// What the threads found. `turn` goes up with every new question, so an old answer is thrown away.
#[derive(Default)]
struct State { turn: u64, titles: Vec<String>, at: usize, /// How many pictures are wanted, and how many small ones were fetched.
    need: usize, seen: usize, pics: Vec<Pic>, small: HashMap<usize, Image>, loading: bool, hanging: bool, trouble: Option<&'static str>, /// What it hung last.
    hung: Option<Pic>, old: bool }
pub struct Walls { pub window: HWND, pub open: Option<usize>, hub: usize, msg: u32, query: String, kind: Option<usize>, page: usize, pub hover: Hit, pub key: Option<usize>, shots: HashMap<usize, ID2D1Bitmap>, state: Arc<Mutex<State>> }

impl Walls {
    /// `msg` is posted to `hub` when there is something new to show.
    pub fn new(window: HWND, hub: HWND, msg: u32) -> Self { Self { window, open: None, hub: hub.0 as usize, msg, query: String::new(), kind: Some(0), page: 0, hover: Hit::None, key: None, shots: HashMap::new(), state: Default::default() } }
    pub fn show(&mut self, bar: usize) {
        self.open = Some(bar);
        { let mut s = self.state.lock().unwrap(); (s.old, s.hung) = (folder().join("old.txt").exists(), hung()); }
        self.ask();
    }
    /// The pictures are let go, so a closed browser costs no memory.
    pub fn close(&mut self) {
        let turn = self.state.lock().unwrap().turn + 1;
        (self.open, self.hover, self.key) = (None, Hit::None, None);
        self.shots.clear();
        let mut s = self.state.lock().unwrap();
        *s = State { turn, hanging: s.hanging, ..Default::default() };
    }
    /// Starts over with what is typed, or with the category.
    fn ask(&mut self) {
        (self.page, self.key) = (0, None);
        self.shots.clear();
        { let mut s = self.state.lock().unwrap(); s.turn += 1; (s.at, s.seen, s.loading, s.trouble) = (0, 0, false, None); s.titles.clear(); s.pics.clear(); s.small.clear(); }
        self.load();
    }
    fn tell(&self) -> impl Fn() + Clone + Send + 'static { let (to, msg) = (self.hub, self.msg); move || unsafe { let _ = PostMessageW(Some(HWND(to as _)), msg, WPARAM(0), LPARAM(0)); } }
    fn load(&self) {
        let turn = { let mut s = self.state.lock().unwrap(); s.need = (self.page + 2) * PAGE; if s.loading { return } s.loading = true; s.turn };
        let (state, tell, query, kind) = (self.state.clone(), self.tell(), self.query.trim().to_string(), self.kind);
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let r = more(&state, turn, &query, kind, &tell);
            let mut s = state.lock().unwrap();
            if s.turn != turn { return }
            s.loading = false;
            s.trouble = match r { Err(_) => Some("The picture library does not answer. Try again in a moment"), Ok(()) if s.pics.is_empty() => Some("No pictures found. English words find the most"), _ => None };
            drop(s);
            tell();
        });
    }
    /// Hangs picture `n`, or any at all.
    fn hang(&self, n: Option<usize>) {
        let pic = { let mut s = self.state.lock().unwrap(); if s.hanging { return } let p = n.and_then(|n| s.pics.get(n).cloned()); if n.is_some() && p.is_none() { return } s.hanging = true; s.trouble = None; p };
        let (state, tell) = (self.state.clone(), self.tell());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let r = pic.map_or_else(any, Ok).and_then(|p| hang(&p).map(|_| p));
            let mut s = state.lock().unwrap();
            s.hanging = false;
            match r { Ok(p) => (s.hung, s.old) = (Some(p), folder().join("old.txt").exists()), Err(e) => { eprintln!("wallpaper: {e}"); s.trouble = Some("That picture could not be fetched. Try again or pick another"); } }
            drop(s);
            tell();
        });
    }
    fn back(&self) {
        let (state, tell) = (self.state.clone(), self.tell());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let r = put_back();
            let mut s = state.lock().unwrap();
            match r { Ok(()) => (s.hung, s.old) = (None, false), Err(e) => { eprintln!("old wallpaper: {e}"); s.trouble = Some("The old wallpaper is not there any more"); } }
            drop(s);
            tell();
        });
    }
    /// Takes over the small pictures that arrived.
    pub fn update(&mut self, c: &Canvas) {
        let all: Vec<_> = self.state.lock().unwrap().small.drain().collect();
        if self.open.is_none() { return }
        for (i, p) in all { if let Ok(b) = c.bitmap(&p) { self.shots.insert(i, b); } }
    }
    /// Gives back a page to open.
    pub fn use_it(&mut self, hit: Hit) -> Option<String> {
        match hit {
            Hit::Kind(i) => { (self.kind, self.query) = (Some(i), String::new()); self.ask(); }
            Hit::Picture(i) => self.hang(Some(i)),
            Hit::Surprise => self.hang(None),
            Hit::Back => self.back(),
            Hit::Credit => return self.state.lock().unwrap().hung.as_ref().map(|p| p.page.clone()),
            _ => {}
        }
        None
    }
    /// Enter: what the keyboard is on, or else the words that were typed.
    pub fn enter(&mut self) -> Option<Hit> {
        if let Some(h) = self.key.and_then(|k| Some(self.parts().get(k)?.0)).filter(|h| *h != Hit::Field) { return Some(h) }
        if !self.query.trim().is_empty() { self.kind = None; self.ask(); }
        None
    }
    pub fn typed(&mut self, c: u16) {
        self.key = None;
        match c { 8 => { self.query.pop(); } c if c >= 32 && c != 127 && self.query.chars().count() < 60 => self.query.extend(char::from_u32(c as u32)), _ => {} }
    }
    pub fn wheel(&mut self, up: bool) {
        let n = self.state.lock().unwrap().pics.len();
        if up { self.page = self.page.saturating_sub(1) } else if n > (self.page + 1) * PAGE { self.page += 1; }
        // The next page is fetched while this one is looked at.
        if !up { self.load(); }
    }
    /// Moves the keyboard. Up and down go a row of pictures further.
    pub fn step(&mut self, x: isize, y: isize) {
        let all = self.parts();
        let on = self.key.is_some_and(|k| matches!(all[k.min(all.len() - 1)].0, Hit::Picture(_)));
        let by = x + y * if on { 4 } else { 1 };
        self.key = Some(self.key.map_or(if by > 0 { 1 } else { all.len() - 1 }, |k| (k as isize + by).rem_euclid(all.len() as isize) as usize));
    }
    /// Everything that can be clicked, with what it is called and where it is.
    pub fn parts(&self) -> Vec<(Hit, String, Rect)> {
        let s = self.state.lock().unwrap();
        let mut v = vec![(Hit::Field, format!("{} {}", t("Search pictures"), self.query), rect(PAD, 52., 300., 34.)), (Hit::Surprise, t("Surprise me").into(), rect(PAD + 310., 52., 160., 34.))];
        if s.old { v.push((Hit::Back, t("Put the old one back").into(), rect(PAD + 480., 52., WIDTH - PAD * 2. - 480., 34.))); }
        let one = (WIDTH - PAD * 2. - 6. * (KINDS.len() - 1) as f32) / KINDS.len() as f32;
        v.extend(KINDS.iter().enumerate().map(|(i, k)| (Hit::Kind(i), format!("{}{}", t(k.0), if self.kind == Some(i) { t(", chosen") } else { "" }), rect(PAD + i as f32 * (one + 6.), 98., one, 28.))));
        v.extend(s.pics.iter().enumerate().skip(self.page * PAGE).take(PAGE).map(|(i, p)| { let n = i % PAGE; (Hit::Picture(i), p.credit(), rect(PAD + (n % 4) as f32 * (CELL.0 + GAP), 140. + (n / 4) as f32 * (CELL.1 + GAP), CELL.0, CELL.1)) }));
        if let Some(p) = &s.hung { v.push((Hit::Credit, f("On your desktop: {}", &[&p.credit()]), rect(PAD, HEIGHT - 38., WIDTH - PAD * 2., 26.))); }
        v.push((Hit::Close, t("Close").into(), rect(WIDTH - 46., 12., 30., 30.)));
        v
    }
    pub fn hit(&self, x: f32, y: f32) -> Hit { self.parts().iter().find(|p| inside(&p.2, x, y)).map_or(Hit::None, |p| p.0) }
    pub fn draw(&self, c: &mut Canvas, pal: Palette) -> Result<()> {
        let small = Font { size: 12., centre: true, ..TEXT };
        c.plate(rect(0., 0., WIDTH, HEIGHT), 24., crate::SHADE, pal)?;
        c.text(t("Wallpapers"), rect(PAD + 4., 12., 400., 30.), Font { size: 14., bold: true, ..TEXT }, WHITE, 1.)?;
        let parts = self.parts();
        let s = self.state.lock().unwrap();
        for (h, _, r) in &parts {
            let over = if self.hover == *h { 0.08 } else { 0. };
            match *h {
                Hit::Field => {
                    c.fill(*r, 10., WHITE, 0.08 + over / 2.)?;
                    c.text("\u{E721}", rect(r.left + 10., r.top, 20., 34.), Font { size: 13., icons: true, ..TEXT }, pal.accent, 1.)?;
                    let at = rect(r.left + 36., r.top, r.right - r.left - 46., 34.);
                    if self.query.is_empty() { c.text(t("Search pictures"), rect(at.left + 6., at.top, at.right - at.left - 6., 34.), TEXT, WHITE, 0.5)?; }
                    // The end is what you are typing, so that is what stays in sight.
                    let wide = c.width(&self.query, TEXT);
                    let room = at.right - at.left - 4.;
                    c.clip(at, |c| c.text(&self.query, rect(at.left - (wide - room).max(0.), at.top, wide + 8., 34.), TEXT, WHITE, 1.))?;
                    c.fill(rect(at.left + wide.min(room) + 1., r.top + 9., 1.5, 16.), 0.7, pal.accent, 1.)?;
                }
                Hit::Close => { c.fill(*r, 10., WHITE, over * 1.5)?; c.text("\u{E711}", *r, Font { size: 11., icons: true, centre: true, bold: false }, WHITE, 0.8)?; }
                Hit::Surprise | Hit::Back => { c.fill(*r, 10., WHITE, 0.08 + over)?; c.text(if *h == Hit::Back { t("Put the old one back") } else { t("Surprise me") }, *r, small, WHITE, 0.95)?; }
                Hit::Kind(i) => {
                    let on = self.kind == Some(i);
                    c.fill(*r, 9., if on { pal.accent } else { WHITE }, if on { 0.35 } else { over })?;
                    c.text(t(KINDS[i].0), *r, small, WHITE, if on { 1. } else { 0.7 })?;
                }
                Hit::Picture(i) => {
                    c.fill(*r, 10., WHITE, 0.06)?;
                    if let Some(b) = self.shots.get(&i) { let k = c.motion.from(GLOW, i as isize, 0., 1., FOLD); c.picture(b, *r, 10., k)?; }
                    if self.hover == *h { c.frame(rect(r.left - 1., r.top - 1., CELL.0 + 2., CELL.1 + 2.), 11., pal.accent, 1.)?; }
                }
                _ => {}
            }
        }
        if let Some((_, _, r)) = self.key.and_then(|k| parts.get(k)) { c.frame(rect(r.left - 2., r.top - 2., r.right - r.left + 4., r.bottom - r.top + 4.), 11., WHITE, 0.9)?; }
        if s.pics.is_empty() && s.loading { c.text(t("Looking for pictures\u{2026}"), rect(PAD, 140., WIDTH - PAD * 2., 350.), small, WHITE, 0.6)?; }
        let low = rect(PAD + 4., HEIGHT - 38., WIDTH - PAD * 2. - 8., 26.);
        let under = match self.hover { Hit::Picture(i) => s.pics.get(i).map(|p| p.credit()), _ => None };
        let line = match (&under, s.trouble, &s.hung) {
            _ if s.hanging => t("Getting the picture\u{2026}").into(),
            (Some(l), ..) => l.clone(),
            (_, Some(l), _) => t(l).into(),
            (.., Some(p)) => f("On your desktop: {}", &[&p.credit()]),
            _ => t("Free pictures from Wikimedia Commons").into(),
        };
        c.text(&line, low, Font { size: 12., ..TEXT }, WHITE, if self.hover == Hit::Credit { 1. } else { 0.7 })
    }
}

/// Fetches until there are the pictures that were asked for, or no more of them. Scrolling asks for more while it runs.
fn more(state: &Mutex<State>, turn: u64, query: &str, kind: Option<usize>, tell: &(impl Fn() + Sync)) -> Result<()> {
    if state.lock().unwrap().titles.is_empty() {
        let v = match kind { Some(k) => shuffle(category(KINDS[k].1)?), None => search(query)? };
        let mut s = state.lock().unwrap();
        if s.turn != turn { return Ok(()) }
        s.titles = v;
    }
    loop {
        let some = { let mut s = state.lock().unwrap(); if s.turn != turn { return Ok(()) } if s.pics.len() >= s.need || s.at >= s.titles.len() { vec![] } else { let a = s.at; s.at = (a + MANY).min(s.titles.len()); s.titles[a..s.at].to_vec() } };
        if !some.is_empty() {
            let pics = details(&some)?;
            let mut s = state.lock().unwrap();
            if s.turn != turn { return Ok(()) }
            s.pics.extend(pics);
            drop(s);
            tell();
        }
        // Three at a time, as the library asks.
        std::thread::scope(|all| for _ in 0..3 { all.spawn(|| {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            loop {
                let (i, from) = { let mut s = state.lock().unwrap(); if s.turn != turn || s.seen >= s.need.min(s.pics.len()) { return } s.seen += 1; (s.seen - 1, s.pics[s.seen - 1].small.clone()) };
                if let Ok((.., small)) = fetch(&from).and_then(|b| image::glance(&b, 330)) { let mut s = state.lock().unwrap(); if s.turn != turn { return } s.small.insert(i, small); drop(s); tell(); }
            }
        }); });
        // Decided together with letting go, so a page asked for just now is not forgotten.
        let mut s = state.lock().unwrap();
        if s.turn != turn { return Ok(()) }
        if s.seen >= s.need.min(s.pics.len()) && (s.pics.len() >= s.need || s.at >= s.titles.len()) { s.loading = false; return Ok(()) }
    }
}
/// The library is often too busy for a moment, and answers someone without a name only about ten times a minute. So it is asked again, later each time, for about a minute.
fn ask(url: &str) -> Result<JsonObject> {
    let mut n = 0u64;
    loop {
        match fetch(url).and_then(|b| JsonObject::Parse(&HSTRING::from(&*String::from_utf8_lossy(&b)))) {
            Ok(o) if !o.HasKey(h!("error"))? => return Ok(o),
            r if n == 6 => return r.and(Err(E_FAIL.into())),
            _ => { n += 1; std::thread::sleep(Duration::from_secs(1 << (n - 1))); }
        }
    }
}
fn quoted(s: &str) -> Result<String> { Ok(Uri::EscapeComponent(&s.into())?.to_string()) }
const API: &str = "https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2";
fn objects(o: &JsonObject, k: &str) -> Vec<JsonObject> { store::list(o, k).iter().filter_map(|v| v.GetObject().ok()).collect() }
/// Asked only once for each, because it hardly ever changes.
fn category(name: &str) -> Result<Vec<String>> {
    static KNOWN: Mutex<Vec<(String, Vec<String>)>> = Mutex::new(vec![]);
    if let Some(k) = KNOWN.lock().unwrap().iter().find(|k| k.0 == name) { return Ok(k.1.clone()) }
    let o = ask(&format!("{API}&list=categorymembers&cmtype=file&cmlimit=500&cmprop=title&cmtitle={}", quoted(&format!("Category:{name}"))?))?;
    let v: Vec<_> = objects(&o.GetNamedObject(h!("query"))?, "categorymembers").iter().map(|m| store::text(m, "title")).collect();
    KNOWN.lock().unwrap().push((name.into(), v.clone()));
    Ok(v)
}
/// Only among the featured ones. The others are mostly not made to hang on a desktop.
fn search(q: &str) -> Result<Vec<String>> {
    let o = ask(&format!("https://commons.wikimedia.org/w/rest.php/v1/search/page?limit=100&q={}", quoted(&format!("{q} incategory:\"Featured pictures on Wikimedia Commons\""))?))?;
    Ok(objects(&o, "pages").iter().map(|m| store::text(m, "key").replace('_', " ")).filter(|k| k.starts_with("File:")).collect())
}
fn details(titles: &[String]) -> Result<Vec<Pic>> {
    let o = ask(&format!("{API}&prop=imageinfo&iiprop=url%7Csize%7Cmime%7Cextmetadata&iiurlwidth=500&iiextmetadatafilter=Artist%7CLicenseShortName&titles={}", quoted(&titles.join("|"))?))?;
    Ok(objects(&o.GetNamedObject(h!("query"))?, "pages").iter().filter_map(read).collect())
}
/// None for one that is too small, too tall or no photo.
fn read(page: &JsonObject) -> Option<Pic> {
    let i = objects(page, "imageinfo").into_iter().next()?;
    let (w, h) = (store::number(&i, "width"), store::number(&i, "height"));
    if w < 1920. || w < h * 1.3 || w > h * 3. || !["image/jpeg", "image/png"].contains(&store::text(&i, "mime").as_str()) { return None }
    let bare = |k: &str| Some(store::text(&i, k).split('?').next()?.to_string()).filter(|u| u.starts_with("https://"));
    let (small, whole) = (bare("thumburl")?, bare("url")?);
    let at = |n: u32| (w > n as f64).then(|| small.replacen("/500px-", &format!("/{n}px-"), 1));
    let meta = i.GetNamedObject(h!("extmetadata")).ok();
    let said = |k: &str| meta.as_ref().and_then(|m| Some(plain(&store::text(&m.GetNamedObject(&k.into()).ok()?, "value")))).unwrap_or_default();
    let name = store::text(page, "title");
    let name = name.strip_prefix("File:").unwrap_or(&name);
    let by = said("Artist");
    Some(Pic { name: name.rsplit_once('.').map_or(name, |n| n.0).into(), by: if by.is_empty() { t("Unknown author").into() } else { by }, licence: said("LicenseShortName"), page: store::text(&i, "descriptionurl"), big: [at(3840), Some(whole), at(1920)].into_iter().flatten().collect(), small })
}
/// The words of a piece of a web page.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() { match c { '<' => tag = true, '>' if tag => { tag = false; out.push(' '); } c if !tag => out.push(c), _ => {} } }
    for (a, b) in [("&nbsp;", " "), ("&#160;", " "), ("&quot;", "\""), ("&#039;", "'"), ("&#39;", "'"), ("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")] { out = out.replace(a, b); }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Another order every time, so the same category is worth opening twice.
fn shuffle(mut v: Vec<String>) -> Vec<String> {
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    for i in (1..v.len()).rev() { x ^= x << 13; x ^= x >> 7; x ^= x << 17; v.swap(i, (x % (i as u64 + 1)) as usize); }
    v
}
fn any() -> Result<Pic> {
    let kinds = shuffle(KINDS.iter().map(|k| k.1.to_string()).collect());
    let all = shuffle(category(&kinds[0])?);
    for some in all.chunks(MANY).take(3) { if let Some(p) = details(some)?.into_iter().next() { return Ok(p) } }
    Err(E_FAIL.into())
}

// ---- The desktop ----
/// Where the picture on the desktop is, with who made it, and what hung there before.
fn stamp() -> u128 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) }
fn folder() -> PathBuf { store::home().join("wallpapers") }
fn hung() -> Option<Pic> {
    let t = std::fs::read_to_string(folder().join("now.txt")).ok()?;
    let l: Vec<_> = t.lines().map(String::from).collect();
    let [name, by, licence, page] = <[String; 4]>::try_from(l).ok()?;
    page.starts_with("https://").then(|| Pic { name, by, licence, page, ..Default::default() })
}
fn hang(p: &Pic) -> Result<()> {
    let Some((b, kind)) = p.big.iter().find_map(|u| { let b = fetch(u).ok()?; image::glance(&b, 16).ok()?; Some((b, if u.to_lowercase().ends_with(".png") { "png" } else { "jpg" })) }) else { return Err(E_FAIL.into()) };
    let dir = folder();
    std::fs::create_dir_all(&dir)?;
    // Another name each time, or Windows would think it is the same picture.
    let to = dir.join(format!("now-{}.{kind}", stamp()));
    std::fs::write(&to, b)?;
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        remember(&d, &dir)?;
        d.SetWallpaper(None, &HSTRING::from(to.as_path()))?;
        let _ = d.SetPosition(DWPOS_FILL);
    }
    std::fs::write(dir.join("now.txt"), [&p.name, &p.by, &p.licence, &p.page].map(|s| s.replace(['\n', '\r'], " ")).join("\n"))?;
    sweep(&dir, "now-", Some(&to));
    Ok(())
}
fn sweep(dir: &Path, start: &str, but: Option<&Path>) { for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with(start) && but != Some(&e.path()) { let _ = std::fs::remove_file(e.path()); } } }
unsafe fn said(p: Result<PWSTR>) -> String { match p { Ok(p) => { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } Err(_) => String::new() } }
/// Writes down what hangs on each screen, unless that is one of ours. A copy is kept too, because Windows writes over its own.
// shortcut: Windows Spotlight and a theme come back as the picture they showed, not as something that changes; no public way is known to switch Spotlight on.
unsafe fn remember(d: &IDesktopWallpaper, dir: &Path) -> Result<()> {
    let list = dir.join("old.txt");
    let ours = |p: &str| Path::new(p).starts_with(dir);
    let mut lines = vec![format!("place\t{}\t", d.GetPosition().map_or(DWPOS_FILL.0, |p| p.0))];
    if d.GetStatus().is_ok_and(|s| s.0 & DSS_SLIDESHOW.0 != 0) {
        let all = d.GetSlideshow()?;
        for i in 0..all.GetCount()? { lines.push(format!("slides\t{}\t", said(all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)))); }
    } else {
        for i in 0..d.GetMonitorDevicePathCount()? {
            let screen = said(d.GetMonitorDevicePathAt(i));
            let p = said(d.GetWallpaper(&HSTRING::from(screen.as_str())));
            if ours(&p) { if list.exists() { return Ok(()) } continue }
            let copy = dir.join(format!("old-{}-{i}.{}", stamp(), Path::new(&p).extension().map_or("jpg".into(), |e| e.to_string_lossy())));
            let kept = !p.is_empty() && std::fs::copy(&p, &copy).is_ok();
            lines.push(format!("{screen}\t{p}\t{}", if kept { copy.display().to_string() } else { String::new() }));
        }
    }
    let new: Vec<_> = lines.iter().filter_map(|l| l.rsplit_once('\t').map(|x| PathBuf::from(x.1))).collect();
    std::fs::write(&list, lines.join("\n"))?;
    // Copies from an earlier time are of no use any more.
    for e in std::fs::read_dir(dir)?.flatten() { if e.file_name().to_string_lossy().starts_with("old-") && !new.contains(&e.path()) { let _ = std::fs::remove_file(e.path()); } }
    Ok(())
}
fn put_back() -> Result<()> {
    let dir = folder();
    let t = std::fs::read_to_string(dir.join("old.txt"))?;
    let lines: Vec<Vec<&str>> = t.lines().map(|l| l.split('\t').collect()).filter(|l: &Vec<&str>| l.len() == 3).collect();
    unsafe {
        let d: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let slides: Vec<_> = lines.iter().filter(|l| l[0] == "slides").filter_map(|l| id_of(l[1])).collect();
        let mut done = 0;
        if !slides.is_empty() {
            let all = SHCreateShellItemArrayFromIDLists(&slides.iter().map(|p| *p as *const _).collect::<Vec<_>>());
            for p in slides { CoTaskMemFree(Some(p as _)); }
            d.SetSlideshow(&all?)?;
            done = 1;
        } else {
            for l in lines.iter().filter(|l| l[0] != "place") {
                // Its own place first. What Windows made itself has been written over by now, so there the copy counts.
                let from = if !l[1].contains("\\Microsoft\\Windows\\Themes\\") && Path::new(l[1]).exists() { l[1] } else { l[2] };
                // Nothing there before means a plain colour.
                if l[1].is_empty() { if SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w!("").0 as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE).is_ok() { done += 1; } continue }
                if Path::new(from).exists() && d.SetWallpaper(&HSTRING::from(l[0]), &HSTRING::from(from)).is_ok() { done += 1; }
            }
        }
        if done == 0 { return Err(ERROR_FILE_NOT_FOUND.into()) }
        if let Some(p) = lines.iter().find(|l| l[0] == "place").and_then(|l| l[1].parse().ok()) { let _ = d.SetPosition(DESKTOP_WALLPAPER_POSITION(p)); }
    }
    // The copies stay, because one of them may hang there now. The next time they are cleared.
    let _ = std::fs::remove_file(dir.join("old.txt"));
    let _ = std::fs::remove_file(dir.join("now.txt"));
    sweep(&dir, "now-", None);
    Ok(())
}
unsafe fn id_of(p: &str) -> Option<*mut Common::ITEMIDLIST> { let mut id = std::ptr::null_mut(); SHParseDisplayName(&HSTRING::from(p), None, &mut id, 0, None).ok()?; (!id.is_null()).then_some(id) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_a_picture() {
        let page = |w: u32, h: u32, mime: &str| JsonObject::Parse(&format!(r#"{{"title":"File:A lake.jpg","imageinfo":[{{"width":{w},"height":{h},"mime":"{mime}","url":"https://u/a.jpg?x=1","thumburl":"https://t/thumb/a.jpg/500px-a.jpg?x=1","descriptionurl":"https://c/File:A","extmetadata":{{"Artist":{{"value":"<a href=\"//x\">Ann &amp; Bo</a>"}},"LicenseShortName":{{"value":"CC BY 4.0"}}}}}}]}}"#).into()).unwrap();
        let p = read(&page(5000, 3000, "image/jpeg")).unwrap();
        assert_eq!((p.name.as_str(), p.by.as_str(), p.licence.as_str(), p.small.as_str()), ("A lake", "Ann & Bo", "CC BY 4.0", "https://t/thumb/a.jpg/500px-a.jpg"));
        assert_eq!(p.big, ["https://t/thumb/a.jpg/3840px-a.jpg", "https://u/a.jpg", "https://t/thumb/a.jpg/1920px-a.jpg"]);
        assert_eq!(read(&page(1920, 1080, "image/jpeg")).unwrap().big, ["https://u/a.jpg"]);
        assert!(read(&page(1600, 900, "image/jpeg")).is_none() && read(&page(3000, 4000, "image/jpeg")).is_none() && read(&page(5000, 3000, "image/svg+xml")).is_none());
    }
    /// Saves pictures of it in every language: cargo test wall_pictures -- --ignored
    #[test] #[ignore] fn wall_pictures() {
        let (mut c, was) = (Canvas::new(1400, 1000).unwrap(), crate::words::lang());
        c.hold = true;
        let mut w = Walls::new(HWND::default(), HWND::default(), 0);
        *w.state.lock().unwrap() = State { old: true, hung: Some(Pic { name: "A lake".into(), by: "Ann".into(), licence: "CC BY 4.0".into(), ..Default::default() }), pics: vec![Pic::default(); 12], ..Default::default() };
        w.hover = Hit::Kind(3);
        for l in 0..4 {
            crate::words::set(l);
            c.motion = Default::default();
            c.paint(HWND::default(), RECT { left: 0, top: 0, right: (WIDTH * 1.5) as i32, bottom: (HEIGHT * 1.5) as i32 }, crate::SHADE, 1.5, |c| w.draw(c, Palette::default())).unwrap();
            c.save(&format!("target\\snap\\walls-{l}.bmp"));
        }
        crate::words::set(was);
    }
    #[test] fn shuffles_all() { let v: Vec<String> = (0..50).map(|n| n.to_string()).collect(); let mut s = shuffle(v.clone()); assert_ne!(s, v); s.sort_by_key(|n| n.parse::<u32>().unwrap()); assert_eq!(s, v); }
    /// Asks the real library, and hangs nothing: cargo test wikimedia -- --ignored
    #[test] #[ignore] fn wikimedia() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        for k in KINDS { let all = shuffle(category(k.1).unwrap()); let p = details(&all[..all.len().min(MANY)]).unwrap(); println!("{} {} {} {:?}", k.0, all.len(), p.len(), p.first().map(|p| p.credit())); assert!(p.len() > 2, "{}", k.0); }
        for q in ["mountain lake", "montagna"] { let all = search(q).unwrap(); let p = details(&all[..all.len().min(MANY)]).unwrap(); println!("{q} {} {} {:?}", all.len(), p.len(), p.first().map(|p| p.credit())); assert!(!p.is_empty()); }
        let p = any().unwrap();
        let b = p.big.iter().find_map(|u| fetch(u).ok()).unwrap();
        let (w, h, _) = image::glance(&b, 16).unwrap();
        println!("{} {w}x{h}, {} kB", p.credit(), b.len() / 1024);
        assert!(w >= 1920);
    }
}
