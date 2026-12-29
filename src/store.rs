//! What the app remembers, in one readable file: %APPDATA%\Gumdrop\settings.json.
use crate::{calendar::{civil, days, DAY}, places::{self, Layout}, look::{Accent, Look, MODES}, skin::{Skin, ARRIVALS, FITS, PATTERNS}};
use std::path::{Path, PathBuf};
use windows::{core::*, Data::Json::*};

/// The side of the screen the bar sits at.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Edge { #[default] Bottom, Top, Left, Right }
pub const EDGES: [(Edge, &str); 4] = [(Edge::Bottom, "bottom"), (Edge::Top, "top"), (Edge::Left, "left"), (Edge::Right, "right")];
impl Edge {
    fn named(s: &str) -> Self { EDGES.iter().find(|e| e.1 == s).map_or(Self::Bottom, |e| e.0) }
    fn name(self) -> &'static str { EDGES[self as usize].1 }
    /// Islands and icons stand under each other.
    pub fn side(self) -> bool { matches!(self, Self::Left | Self::Right) }
    /// The way out of the screen.
    pub fn out(self) -> (f32, f32) { [(0., 1.), (0., -1.), (-1., 0.), (1., 0.)][self as usize] }
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Settings {
    /// Two currencies, such as "EUR USD". Empty for the one of this PC.
    pub money: String,
    /// The feed the headlines come from, empty for the one of your language, and the minutes between two breaks, 0 for the usual.
    pub news: String, pub breaks: u32,
    /// The repositories on GitHub to follow, as "owner/name".
    pub repos: Vec<String>,
    pub city: String, pub calendars: Vec<String>, pub clocks: Vec<String>, pub todos: Vec<Todo>,
    pub pins: Vec<String>, pub spaces: Vec<Space>,
    /// The folders that were given a name, by their number.
    pub folders: Vec<(u32, String)>,
    /// Apps with an icon of your own, and its name in the images folder.
    pub faces: Vec<(String, String)>,
    /// Apps pinned to the bar, cards kept in the bar, events typed in search, files dropped on the pill.
    pub apps: Vec<Pin>, pub bar: Vec<String>, pub events: Vec<Typed>, /// Days that are counted down to, and websites that are watched.
    pub countdowns: Vec<Typed>, pub sites: Vec<String>, /// Shares and channels to follow.
    pub stocks: Vec<String>, pub channels: Vec<String>, /// The address at Gmail, none or one, and football clubs to follow.
    pub mail: Vec<String>, pub clubs: Vec<String>, pub habits: Vec<Habit>, /// The day that glasses were last counted on, and how many.
    pub water: (i64, u32), pub stash: Vec<String>,
    /// Where battery saver started before we turned it on. 0 when we did not.
    pub saver: u32,
    /// How big everything is drawn, in percent. 0 when never chosen.
    pub size: u32,
    /// The apps pinned to the Windows taskbar were brought over once. After that this list is its own.
    pub brought: bool,
    /// Those that versions up to 0.7.1 missed then were added too, once.
    pub mended: bool,
    /// Every open app is on the bar of every screen, not only on its own.
    pub everywhere: bool,
    /// The version that an update was last started for, until the pill has told about it.
    pub tried: String,
    pub edge: Edge,
    /// Screens beside the main one with an edge of their own, by the name Windows gives them.
    pub edges: Vec<(String, Edge)>,
    /// The islands of the main screen, and of every other one until something is changed there. Then it has its own, by the name Windows gives it.
    pub layout: Layout, pub layouts: Vec<(String, Layout)>,
    /// "en", "zh", "it" or "fr". Empty for the language of Windows.
    pub language: String,
    /// The only screen with a bar, by the name Windows gives it. Empty for all of them.
    pub screen: String,
    /// Programs whose tray icons are always in the bar.
    pub tray: Vec<String>,
    /// Choices that are off until you turn them on, by name. See `CHOICES` in main.rs.
    pub on: Vec<String>,
    pub silent: Vec<Silent>,
    pub look: Look,
    /// The style of the pill, and the last one you made yourself.
    pub skin: Skin, pub mine: Option<Skin>,
    /// Whole setups by name, each written like a settings file, and the one that is on now. What is changed goes into that one when another takes its place.
    pub profiles: Vec<(String, String)>, pub profile: String,
}
/// An app whose notifications wait in the list without a word, until this minute on the local clock, or for good with 0. `was` is what Windows had set for its own banner and sound, to put back.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Silent { pub app: String, pub name: String, pub until: i64, pub was: (Option<u32>, Option<String>) }
/// Pins with the same `folder` share one place in the bar, where the first of them is. 0 is none.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Pin { pub app: String, pub name: String, pub folder: u32 }
/// `last` is the day it was done last, and `run` how many days in a row that made.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Habit { pub name: String, pub last: i64, pub run: u32 }
/// `at` is in minutes since 1970 on the local clock.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Typed { pub title: String, pub at: i64, pub all_day: bool }
impl Typed {
    fn when(&self) -> String { let ((y, m, d), t) = (civil(self.at.div_euclid(DAY)), self.at.rem_euclid(DAY)); if self.all_day { format!("{y:04}-{m:02}-{d:02}") } else { format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", t / 60, t % 60) } }
    pub fn read(title: String, when: &str) -> Option<Self> {
        let n = |a: usize, b: usize| when.get(a..b)?.parse::<i64>().ok();
        let day = days(n(0, 4)?, n(5, 7)?, n(8, 10)?) * DAY;
        Some(match (n(11, 13), n(14, 16)) { (Some(h), Some(m)) => Self { title, at: day + h * 60 + m, all_day: false }, _ => Self { title, at: day, all_day: true } })
    }
}
/// `due` is a time like the one of an event, and whether it means the whole day.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Todo { pub text: String, pub done: bool, pub due: Option<(i64, bool)> }
impl Todo {
    /// When it asks for attention: on time, or at 9 in the morning of its day.
    pub fn alarm(&self) -> Option<i64> { self.due.filter(|_| !self.done).map(|(at, all_day)| at + if all_day { 9 * 60 } else { 0 }) }
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Space { pub name: String, pub windows: Vec<Placed> }
/// A window as it was saved. `show` is Windows' own number for normal, minimised or maximised.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Placed { pub app: String, pub title: String, pub show: u32, pub at: [i32; 4] }

/// Choices that are about you and not about the bar, so no profile changes them.
const OUTSIDE: [&str; 3] = ["quiet", "time", "preview"];

fn roaming() -> PathBuf { PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()) }
/// Tests point GUMDROP_HOME somewhere else, so they never touch the real settings.
pub fn home() -> PathBuf {
    std::env::var_os("GUMDROP_HOME").map(PathBuf::from).unwrap_or_else(|| roaming().join("Gumdrop"))
}
pub fn text(o: &JsonObject, k: &str) -> String { o.GetNamedString(&k.into()).map(|s| s.to_string()).unwrap_or_default() }
pub fn number(o: &JsonObject, k: &str) -> f64 { o.GetNamedNumber(&k.into()).unwrap_or_default() }
pub fn list(o: &JsonObject, k: &str) -> Vec<IJsonValue> { o.GetNamedArray(&k.into()).map(|a| a.into_iter().collect()).unwrap_or_default() }
fn strings(o: &JsonObject, k: &str) -> Vec<String> { list(o, k).iter().filter_map(|v| Some(v.GetString().ok()?.to_string())).collect() }
pub fn objects(o: &JsonObject, k: &str) -> Vec<JsonObject> { list(o, k).iter().filter_map(|v| v.GetObject().ok()).collect() }

/// The app was called Bar at first. Its settings are copied once, and the old folder stays as it was.
/// The settings file goes last, because once it is there nothing is copied again.
fn bring(old: &Path, new: &Path) -> std::io::Result<()> {
    if new.join("settings.json").exists() || !old.join("settings.json").exists() { return Ok(()) }
    std::fs::create_dir_all(new.join("widgets"))?;
    for f in std::fs::read_dir(old.join("widgets")).into_iter().flatten().flatten() { if f.path().is_file() { std::fs::copy(f.path(), new.join("widgets").join(f.file_name()))?; } }
    std::fs::copy(old.join("settings.json"), new.join("settings.new"))?;
    std::fs::rename(new.join("settings.new"), new.join("settings.json"))
}
/// Copies a picture into the images folder and gives its name there. Another file with the same name stays as it is.
pub fn keep_picture(from: &Path) -> std::io::Result<String> {
    let part = |p: Option<&std::ffi::OsStr>| p.map_or(String::new(), |p| p.to_string_lossy().into_owned());
    keep_bytes(&home(), &part(from.file_stem()), &part(from.extension()), &std::fs::read(from)?)
}
fn keep_bytes(home: &Path, stem: &str, end: &str, bytes: &[u8]) -> std::io::Result<String> {
    let dir = home.join("images");
    std::fs::create_dir_all(&dir)?;
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{end}") } else { format!("{stem} {n}.{end}") };
        match std::fs::read(dir.join(&name)) { Ok(old) if old == bytes => return Ok(name), Ok(_) => {} Err(_) => { std::fs::write(dir.join(&name), bytes)?; return Ok(name) } }
    }
    unreachable!()
}
/// The kinds of picture that the pill can wear.
pub const PICTURES: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "ico"];
/// The look from before one was opened, to go back to.
pub fn undo() -> PathBuf { home().join("before.gumdrop") }
/// Writes the colours, the style of the pill with its picture, and the layout of each screen. Nothing else, and no names of files or screens.
pub fn share(s: &Settings, others: &[String], to: &Path) -> std::io::Result<()> { std::fs::write(to, shared(s, others, &home())?) }
/// `others` are the screens beside the main one, which are only counted here.
fn shared(s: &Settings, others: &[String], home: &Path) -> std::io::Result<String> {
    let name = Path::new(&s.skin.picture);
    let end = name.extension().map(|e| e.to_string_lossy().to_lowercase()).filter(|e| PICTURES.contains(&e.as_str()));
    let (skin, picture) = match end { Some(e) => (Skin { picture: format!("picture.{e}"), ..s.skin.clone() }, coded(&std::fs::read(home.join("images").join(name))?)?), None => (Skin { picture: String::new(), ..s.skin.clone() }, String::new()) };
    let layouts: Vec<_> = others.iter().enumerate().map(|(i, n)| format!("\n    {{\"screen\": \"{}\", {}}}", i + 2, layout_json(s.layout_on(n)))).collect();
    Ok(format!("{{\n  \"gumdrop\": \"look\",\n  \"edge\": {},\n  {},\n  \"layouts\": [{}],\n  \"look\": {},\n  \"pill\": {},\n  \"picture\": \"{picture}\"\n}}\n", q(s.edge.name()), layout_json(&s.layout), layouts.join(","), look_json(&s.look), skin_json(&skin)))
}
/// Reads such a file, which can come from anyone. Only the look in it counts, and its picture is kept when it really is one.
pub fn open_look(from: &Path) -> std::io::Result<Settings> { looked(from, &home()) }
fn looked(from: &Path, home: &Path) -> std::io::Result<Settings> {
    let no = || std::io::Error::other("not a look");
    if std::fs::metadata(from)?.len() > 64 << 20 { return Err(no()) }
    let t = std::fs::read_to_string(from)?;
    let o = JsonObject::Parse(&t.as_str().into()).map_err(|_| no())?;
    if text(&o, "gumdrop") != "look" { return Err(no()) }
    let mut new = parse(&t).map_err(|_| no())?;
    let end = new.skin.picture.strip_prefix("picture.").filter(|e| PICTURES.contains(e)).map(String::from);
    new.skin.picture.clear();
    if let Some(e) = end {
        let bytes = decoded(&text(&o, "picture"))?;
        let trial = home.join(format!("opening.{e}"));
        std::fs::create_dir_all(home)?;
        std::fs::write(&trial, &bytes)?;
        let ok = crate::image::from_file(&HSTRING::from(trial.as_path()), 32).is_ok();
        let _ = std::fs::remove_file(&trial);
        if !ok { return Err(no()) }
        new.skin.picture = keep_bytes(home, "shared", &e, &bytes)?;
    }
    Ok(new)
}
fn coded(b: &[u8]) -> std::io::Result<String> {
    use windows::Win32::Security::Cryptography::*;
    let kind = CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_NOCRLF);
    let mut n = 0;
    unsafe {
        if !CryptBinaryToStringA(b, kind, None, &mut n).as_bool() { return Err(std::io::Error::last_os_error()) }
        let mut v = vec![0; n as usize];
        if !CryptBinaryToStringA(b, kind, Some(PSTR(v.as_mut_ptr())), &mut n).as_bool() { return Err(std::io::Error::last_os_error()) }
        v.truncate(n as usize);
        Ok(String::from_utf8_lossy(&v).into_owned())
    }
}
fn decoded(s: &str) -> std::io::Result<Vec<u8>> {
    use windows::Win32::Security::Cryptography::*;
    let mut n = 0;
    unsafe {
        CryptStringToBinaryA(s.as_bytes(), CRYPT_STRING_BASE64, None, &mut n, None, None)?;
        let mut v = vec![0; n as usize];
        CryptStringToBinaryA(s.as_bytes(), CRYPT_STRING_BASE64, Some(v.as_mut_ptr()), &mut n, None, None)?;
        v.truncate(n as usize);
        Ok(v)
    }
}
/// What a copy of the settings holds: the file, your pictures and your widgets.
const KEPT: [&str; 4] = ["settings.json", "images", "widgets", "notes.txt"];
/// Windows' own tar, which also reads and writes zip files.
fn tar(args: &[&std::ffi::OsStr]) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let exe = Path::new(&std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\tar.exe");
    let done = std::process::Command::new(exe).args(args).creation_flags(0x0800_0000).status()?; // no console window
    if done.success() { Ok(()) } else { Err(std::io::Error::other("tar could not do it")) }
}
/// Writes everything into one zip file.
pub fn backup(to: &Path) -> std::io::Result<()> { pack(&home(), to) }
fn pack(home: &Path, to: &Path) -> std::io::Result<()> {
    let mut args = vec!["-a".as_ref(), "-c".as_ref(), "-f".as_ref(), to.as_os_str(), "-C".as_ref(), home.as_os_str()];
    args.extend(KEPT.iter().filter(|k| home.join(k).exists()).map(|k| std::ffi::OsStr::new(*k)));
    tar(&args)
}
/// Reads such a file. The pictures and widgets are put in place, and the settings come back for the bar to wear.
/// What was there before stays in "before restore.zip".
pub fn restore(from: &Path) -> std::io::Result<Settings> { unpack(from, &home()) }
fn unpack(from: &Path, home: &Path) -> std::io::Result<Settings> {
    let dir = home.join("restoring");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    let read = || {
        tar(&["-x".as_ref(), "-f".as_ref(), from.as_os_str(), "-C".as_ref(), dir.as_os_str()])?;
        let new = parse(&std::fs::read_to_string(dir.join(KEPT[0]))?).map_err(|_| std::io::Error::other("not a settings file"))?;
        if home.join(KEPT[0]).exists() { pack(home, &home.join("before restore.zip"))?; }
        for part in &KEPT[1..3] {
            for f in std::fs::read_dir(dir.join(part)).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_file())) { std::fs::create_dir_all(home.join(part))?; std::fs::copy(f.path(), home.join(part).join(f.file_name()))?; }
        }
        if dir.join(KEPT[3]).exists() { std::fs::copy(dir.join(KEPT[3]), home.join(KEPT[3]))?; }
        Ok(new)
    };
    let new = read();
    let _ = std::fs::remove_dir_all(&dir);
    new
}
pub fn load() -> Settings {
    if std::env::var_os("GUMDROP_HOME").is_none() { if let Err(e) = bring(&roaming().join("Bar"), &home()) { eprintln!("settings: {e}"); } }
    let path = home().join("settings.json");
    let Ok(t) = std::fs::read_to_string(&path) else { return Settings::default() };
    parse(&t).unwrap_or_else(|_| {
        // Keep a file we cannot read, because the next save would replace it.
        let _ = std::fs::rename(&path, path.with_extension("broken.json"));
        Settings::default()
    })
}
/// Anything missing or wild gives the look the app comes with.
fn looks(o: &JsonObject) -> Look {
    let (d, accent) = (Look::default(), text(o, "accent"));
    let part = |k: &str, most: u32, d: u32| o.GetNamedNumber(&k.into()).map_or(d, |v| (v as u32).min(most));
    Look { mode: MODES.iter().find(|m| m.1 == text(o, "mode")).map_or(d.mode, |m| m.0), accent: if accent == "windows" { Accent::Windows } else { hex(&accent).map_or(Accent::default(), Accent::Own) },
        clear: part("clear", 100, d.clear), tint: part("tint", 100, d.tint), corners: part("corners", 100, d.corners), flat: o.GetNamedBoolean(h!("flat")).unwrap_or(d.flat), blur: o.GetNamedBoolean(h!("blur")).unwrap_or(d.blur) }
}
fn skin(o: &JsonObject) -> Skin {
    fn named<T: Copy + PartialEq>(all: &[(T, &str)], name: &str) -> T { all.iter().find(|p| p.1 == name).unwrap_or(&all[0]).0 }
    let d = Skin::default();
    let part = |k: &str, d: u32| o.GetNamedNumber(&k.into()).map_or(d, |v| (v as u32).min(100));
    let ground: Vec<u32> = list(o, "ground").iter().filter_map(|v| Some(v.GetNumber().ok()? as u32)).collect();
    Skin { pattern: named(&PATTERNS, &text(o, "pattern")), much: part("much", d.much), size: part("size", d.size), speed: part("speed", d.speed), accent: hex(&text(o, "accent")),
        ground: <[u32; 2]>::try_from(ground).ok().map(|[h, v]| [h % 360, v.min(100)]), arrive: named(&ARRIVALS, &text(o, "arrive")), picture: text(o, "picture"), show: part("show", d.show), fit: named(&FITS, &text(o, "fit")), blur: part("blur", d.blur), big: part("big", d.big), across: part("across", d.across), down: part("down", d.down) }
}
/// A file made by hand could leave out all three, and then nothing would be there to click.
fn layout(o: &JsonObject) -> Layout {
    let left = strings(o, "off");
    let off = places::NAMES.map(|n| left.iter().any(|l| l == n));
    Layout { places: places::read(&strings(o, "places")), off: if off == [true; 3] { [false; 3] } else { off } }
}
fn hex(s: &str) -> Option<[u8; 3]> { let n = u32::from_str_radix(s.strip_prefix('#').filter(|a| a.len() == 6)?, 16).ok()?.to_be_bytes(); Some([n[1], n[2], n[3]]) }
fn parse(t: &str) -> Result<Settings> {
    let o = JsonObject::Parse(&t.into())?;
    Ok(Settings {
        news: text(&o, "news"), breaks: number(&o, "breaks") as u32, repos: strings(&o, "repositories").iter().filter_map(|r| crate::github::named(r)).take(crate::github::MOST).collect(), city: text(&o, "city"), money: text(&o, "money"), language: text(&o, "language"), calendars: strings(&o, "calendars"), clocks: strings(&o, "clocks"), pins: strings(&o, "pins"),
        bar: strings(&o, "bar"), stash: strings(&o, "stash"), saver: number(&o, "saver") as u32, size: number(&o, "size") as u32, brought: o.GetNamedBoolean(h!("brought")).unwrap_or(false), mended: o.GetNamedBoolean(h!("mended")).unwrap_or(false), tried: text(&o, "tried"), everywhere: o.GetNamedBoolean(h!("everywhere")).unwrap_or(false), edge: Edge::named(&text(&o, "edge")), edges: objects(&o, "edges").iter().map(|e| (text(e, "screen"), Edge::named(&text(e, "edge")))).collect(), layout: layout(&o), layouts: objects(&o, "layouts").iter().map(|l| (text(l, "screen"), layout(l))).collect(), screen: text(&o, "screen"), on: strings(&o, "options"), tray: strings(&o, "tray"), look: o.GetNamedObject(h!("look")).map(|l| looks(&l)).unwrap_or_default(),
        skin: o.GetNamedObject(h!("pill")).map(|l| skin(&l)).unwrap_or_default(), mine: o.GetNamedObject(h!("mine")).ok().map(|l| skin(&l)),
        apps: objects(&o, "apps").iter().map(|a| Pin { app: text(a, "app"), name: text(a, "name"), folder: number(a, "folder") as u32 }).collect(),
        folders: objects(&o, "folders").iter().map(|f| (number(f, "id") as u32, text(f, "name"))).collect(),
        faces: objects(&o, "icons").iter().map(|f| (text(f, "app"), text(f, "picture"))).collect(),
        silent: objects(&o, "silent").iter().map(|s| Silent { app: text(s, "app"), name: text(s, "name"), until: number(s, "until") as i64, was: (s.GetNamedNumber(h!("banner")).ok().map(|n| n as u32), s.GetNamedString(h!("sound")).ok().map(|t| t.to_string())) }).collect(),
        events: objects(&o, "events").iter().filter_map(|e| Typed::read(text(e, "title"), &text(e, "at"))).collect(),
        countdowns: objects(&o, "countdowns").iter().filter_map(|e| Typed::read(text(e, "title"), &text(e, "at"))).collect(), sites: strings(&o, "websites").iter().filter_map(|s| crate::facts::site(s)).take(crate::facts::SITES).collect(),
        stocks: strings(&o, "stocks").iter().filter_map(|s| crate::accounts::symbol(s)).take(crate::accounts::FOLLOWED).collect(), channels: strings(&o, "channels").iter().filter_map(|s| crate::accounts::handle(s)).take(crate::accounts::FOLLOWED).collect(),
        mail: strings(&o, "gmail").iter().filter_map(|s| crate::mail::address(s)).take(1).collect(), clubs: strings(&o, "clubs").iter().filter_map(|s| crate::accounts::club(s)).take(crate::accounts::FOLLOWED).collect(),
        habits: objects(&o, "habits").iter().map(|h| Habit { name: text(h, "name"), last: number(h, "last") as i64, run: number(h, "run") as u32 }).collect(), water: (number(&o, "waterDay") as i64, number(&o, "water") as u32),
        todos: objects(&o, "todos").iter().map(|t| Todo { text: text(t, "text"), done: t.GetNamedBoolean(h!("done")).unwrap_or(false), due: Typed::read(String::new(), &text(t, "due")).map(|d| (d.at, d.all_day)) }).collect(),
        profile: text(&o, "profile"), profiles: objects(&o, "profiles").iter().map(|p| (text(p, "name"), text(p, "setup"))).collect(),
        spaces: objects(&o, "workspaces").iter().map(|s| Space { name: text(s, "name"), windows: objects(s, "windows").iter().map(|w| {
            let n: Vec<i32> = list(w, "at").iter().filter_map(|v| Some(v.GetNumber().ok()? as i32)).collect();
            Placed { app: text(w, "app"), title: text(w, "title"), show: number(w, "show") as u32, at: n.try_into().unwrap_or_default() }
        }).collect() }).collect(),
    })
}
pub fn q(s: &str) -> String { JsonValue::CreateStringValue(&s.into()).and_then(|v| v.Stringify()).map(|s| s.to_string()).unwrap_or_else(|_| "\"\"".into()) }
fn skin_json(k: &Skin) -> String {
    format!("{{\"pattern\": \"{}\", \"much\": {}, \"size\": {}, \"speed\": {}, \"accent\": \"{}\", \"ground\": {:?}, \"arrive\": \"{}\", \"picture\": {}, \"show\": {}, \"fit\": \"{}\", \"blur\": {}, \"big\": {}, \"across\": {}, \"down\": {}}}",
        PATTERNS[k.pattern as usize].1, k.much, k.size, k.speed, k.accent.map_or(String::new(), |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")), k.ground.map_or(vec![], |g| g.to_vec()), ARRIVALS[k.arrive as usize].1, q(&k.picture), k.show, FITS[k.fit as usize].1, k.blur, k.big, k.across, k.down)
}
fn look_json(l: &Look) -> String {
    let accent = match l.accent { Accent::Wallpaper => "wallpaper".into(), Accent::Windows => "windows".into(), Accent::Own([r, g, b]) => format!("#{r:02x}{g:02x}{b:02x}") };
    format!("{{\"mode\": \"{}\", \"accent\": \"{accent}\", \"clear\": {}, \"tint\": {}, \"corners\": {}, \"flat\": {}, \"blur\": {}}}", MODES[l.mode as usize].1, l.clear, l.tint, l.corners, l.flat, l.blur)
}
fn layout_json(l: &Layout) -> String {
    let all = |v: Vec<String>| v.iter().map(|s| q(s)).collect::<Vec<_>>().join(", ");
    format!("\"places\": [{}], \"off\": [{}]", all(places::write(&l.places)), all((0..3).filter(|k| l.off[*k]).map(|k| places::NAMES[k].into()).collect()))
}
impl Settings {
    /// The file can be edited by hand, so a wild number still gives a bar you can click.
    pub fn size(&self) -> u32 { if self.size == 0 { 100 } else { self.size.clamp(75, 200) } }
    pub fn has(&self, choice: &str) -> bool { self.on.iter().any(|o| o == choice) }
    pub fn toggle(&mut self, choice: &str) { if self.has(choice) { self.on.retain(|o| o != choice) } else { self.on.push(choice.into()) } }
    pub fn face(&self, app: &str) -> Option<&str> { self.faces.iter().find(|f| crate::spaces::same(&f.0, app)).map(|f| f.1.as_str()) }
    /// Puts on the look of such a file. Its first other screen goes to the first one of `others`, and so on. A screen without one is like the main one.
    pub fn wear_look(&mut self, new: Settings, others: &[String]) {
        (self.look, self.skin, self.edge, self.layout) = (new.look, new.skin, new.edge, new.layout);
        self.layouts = others.iter().cloned().zip(new.layouts.into_iter().map(|l| l.1)).filter(|l| l.1 != self.layout).collect();
    }
    /// How the bar is set up now: its apps, where everything is and how it looks. Not what you wrote, or what it knows about you.
    fn setup(&self) -> String {
        let on = self.on.iter().filter(|o| !OUTSIDE.contains(&o.as_str())).cloned().collect();
        let s = self.clone();
        Settings { apps: s.apps, folders: s.folders, faces: s.faces, bar: s.bar, on, size: s.size, everywhere: s.everywhere, edge: s.edge, edges: s.edges, layout: s.layout, layouts: s.layouts, screen: s.screen, tray: s.tray, look: s.look, skin: s.skin, ..Default::default() }.json()
    }
    /// Keeps the setup of now under this name, and goes on with it.
    pub fn save_profile(&mut self, name: &str) {
        let new = self.setup();
        match self.profiles.iter_mut().find(|p| p.0.eq_ignore_ascii_case(name)) { Some(p) => { p.1 = new; self.profile = p.0.clone(); } None => { self.profiles.push((name.into(), new)); self.profile = name.into(); } }
    }
    /// Puts on another setup. The one of now is kept first, under `spare` when it has no name yet.
    pub fn open_profile(&mut self, name: &str, spare: &str) -> bool {
        let Some((name, Ok(new))) = self.profiles.iter().find(|p| p.0 == name).map(|p| (p.0.clone(), parse(&p.1))) else { return false };
        if name == self.profile { return true }
        let old = if self.profiles.iter().any(|p| p.0 == self.profile) { self.profile.clone() } else { spare.into() };
        if old != name { self.save_profile(&old); }
        let on = new.on.into_iter().chain(self.on.iter().filter(|o| OUTSIDE.contains(&o.as_str())).cloned()).collect();
        *self = Settings { apps: new.apps, folders: new.folders, faces: new.faces, bar: new.bar, on, size: new.size, everywhere: new.everywhere, edge: new.edge, edges: new.edges, layout: new.layout, layouts: new.layouts, screen: new.screen, tray: new.tray, look: new.look, skin: new.skin, profile: name, ..std::mem::take(self) };
        true
    }
    pub fn drop_profile(&mut self, name: &str) { self.profiles.retain(|p| p.0 != name); if self.profile == name { self.profile.clear(); } }
    pub fn edge_on(&self, screen: &str) -> Edge { self.edges.iter().find(|e| e.0 == screen).map_or(self.edge, |e| e.1) }
    /// The same edge as the main screen means that it follows that one again.
    pub fn stand(&mut self, screen: &str, e: Edge) {
        self.edges.retain(|o| o.0 != screen);
        if screen.is_empty() { self.edge = e } else if e != self.edge { self.edges.push((screen.into(), e)) }
    }
    /// `screen` is empty for the main one.
    pub fn layout_on(&self, screen: &str) -> &Layout { self.layouts.iter().find(|l| l.0 == screen).map_or(&self.layout, |l| &l.1) }
    /// The same to change it, which gives that screen its own.
    pub fn layout_for(&mut self, screen: &str) -> &mut Layout {
        if screen.is_empty() { return &mut self.layout }
        let i = self.layouts.iter().position(|l| l.0 == screen).unwrap_or_else(|| { self.layouts.push((screen.into(), self.layout.clone())); self.layouts.len() - 1 });
        &mut self.layouts[i].1
    }
    pub fn save(&self) {
        let dir = home();
        let t = self.json();
        let new = dir.join("settings.new");
        // Written beside the old file first, so a crash never leaves half a file.
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&new, t)).and_then(|_| std::fs::rename(&new, dir.join("settings.json"))) { eprintln!("settings: {e}"); }
    }
    fn json(&self) -> String {
        let all = |v: &[String]| v.iter().map(|s| format!("\n    {}", q(s))).collect::<Vec<_>>().join(",");
        let todos: Vec<_> = self.todos.iter().map(|t| format!("\n    {{\"text\": {}, \"done\": {}{}}}", q(&t.text), t.done, t.due.map_or(String::new(), |(at, all_day)| format!(", \"due\": {}", q(&Typed { at, all_day, ..Default::default() }.when()))))).collect();
        let spaces: Vec<_> = self.spaces.iter().map(|s| {
            let w: Vec<_> = s.windows.iter().map(|w| format!("\n      {{\"app\": {}, \"title\": {}, \"show\": {}, \"at\": {:?}}}", q(&w.app), q(&w.title), w.show, w.at)).collect();
            format!("\n    {{\"name\": {}, \"windows\": [{}]}}", q(&s.name), w.join(","))
        }).collect();
        let apps: Vec<_> = self.apps.iter().map(|a| format!("\n    {{\"app\": {}, \"name\": {}{}}}", q(&a.app), q(&a.name), if a.folder > 0 { format!(", \"folder\": {}", a.folder) } else { String::new() })).collect();
        let folders: Vec<_> = self.folders.iter().map(|f| format!("\n    {{\"id\": {}, \"name\": {}}}", f.0, q(&f.1))).collect();
        let faces: Vec<_> = self.faces.iter().map(|f| format!("\n    {{\"app\": {}, \"picture\": {}}}", q(&f.0), q(&f.1))).collect();
        let dated = |v: &[Typed]| v.iter().map(|e| format!("\n    {{\"title\": {}, \"at\": {}}}", q(&e.title), q(&e.when()))).collect::<Vec<_>>();
        let events = dated(&self.events);
        let silent: Vec<_> = self.silent.iter().map(|s| format!("\n    {{\"app\": {}, \"name\": {}, \"until\": {}{}{}}}", q(&s.app), q(&s.name), s.until, s.was.0.map_or(String::new(), |b| format!(", \"banner\": {b}")), s.was.1.as_ref().map_or(String::new(), |t| format!(", \"sound\": {}", q(t))))).collect();
        let layouts: Vec<_> = self.layouts.iter().map(|(s, l)| format!("\n    {{\"screen\": {}, {}}}", q(s), layout_json(l))).collect();
        let edges: Vec<_> = self.edges.iter().map(|(s, e)| format!("\n    {{\"screen\": {}, \"edge\": {}}}", q(s), q(e.name()))).collect();
        let profiles: Vec<_> = self.profiles.iter().map(|(n, s)| format!("\n    {{\"name\": {}, \"setup\": {}}}", q(n), q(s))).collect();
        let mine = self.mine.as_ref().map_or(String::new(), |k| format!("\n  \"mine\": {},", skin_json(k))) + &format!("\n  \"countdowns\": [{}],\n  \"websites\": [{}],\n  \"stocks\": [{}],\n  \"channels\": [{}],", dated(&self.countdowns).join(","), all(&self.sites), all(&self.stocks), all(&self.channels))
            + &format!("\n  \"gmail\": [{}],\n  \"clubs\": [{}],\n  \"habits\": [{}],\n  \"waterDay\": {},\n  \"water\": {},", all(&self.mail), all(&self.clubs), self.habits.iter().map(|h| format!("\n    {{\"name\": {}, \"last\": {}, \"run\": {}}}", q(&h.name), h.last, h.run)).collect::<Vec<_>>().join(","), self.water.0, self.water.1);
        format!("{{\n  \"apps\": [{}],\n  \"folders\": [{}],\n  \"icons\": [{}],\n  \"bar\": [{}],\n  \"events\": [{}],\n  \"stash\": [{}],\n  \"silent\": [{}],\n  \"saver\": {},\n  \"size\": {},\n  \"brought\": {},\n  \"mended\": {},\n  \"everywhere\": {},\n  \"tried\": {},\n  \"edge\": {},\n  \"edges\": [{}],\n  {},\n  \"layouts\": [{}],\n  \"language\": {},\n  \"screen\": {},\n  \"options\": [{}],\n  \"tray\": [{}],\n  \"look\": {},\n  \"pill\": {},{mine}\n  \"news\": {},\n  \"breaks\": {},\n  \"repositories\": [{}],\n  \"city\": {},\n  \"money\": {},\n  \"calendars\": [{}],\n  \"clocks\": [{}],\n  \"todos\": [{}],\n  \"pins\": [{}],\n  \"workspaces\": [{}],\n  \"profile\": {},\n  \"profiles\": [{}]\n}}\n",
            apps.join(","), folders.join(","), faces.join(","), all(&self.bar), events.join(","), all(&self.stash), silent.join(","), self.saver, self.size, self.brought, self.mended, self.everywhere, q(&self.tried), q(self.edge.name()), edges.join(","), layout_json(&self.layout), layouts.join(","), q(&self.language), q(&self.screen), all(&self.on), all(&self.tray), look_json(&self.look), skin_json(&self.skin), q(&self.news), self.breaks, all(&self.repos), q(&self.city), q(&self.money), all(&self.calendars), all(&self.clocks), todos.join(","), all(&self.pins), spaces.join(","), q(&self.profile), profiles.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn settings_survive_the_new_name() {
        let d = std::env::temp_dir().join(format!("gumdrop-name-{}", std::process::id())); let (old, new) = (d.join("Bar"), d.join("Gumdrop"));
        bring(&old, &new).unwrap(); assert!(!new.exists());
        std::fs::create_dir_all(old.join("widgets")).unwrap();
        std::fs::write(old.join("settings.json"), "one").unwrap(); std::fs::write(old.join(r"widgets\a.json"), "w").unwrap();
        bring(&old, &new).unwrap();
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        assert_eq!((read(new.join("settings.json")), read(new.join(r"widgets\a.json")), read(old.join("settings.json"))), ("one".into(), "w".into(), "one".into()));
        std::fs::write(new.join("settings.json"), "two").unwrap(); bring(&old, &new).unwrap();
        assert_eq!(read(new.join("settings.json")), "two");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test] fn copies_and_restores() {
        let dir = std::env::temp_dir().join(format!("gumdrop-copy-{}", std::process::id()));
        let (old, new, zip) = (dir.join("old"), dir.join("new"), dir.join("copy \u{E9}.zip"));
        std::fs::create_dir_all(old.join("images")).unwrap();
        std::fs::create_dir_all(new.join("widgets")).unwrap();
        let set = Settings { city: "Rome".into(), ..Default::default() };
        std::fs::write(old.join("settings.json"), set.json()).unwrap();
        std::fs::write(old.join("images").join("a b.png"), "x").unwrap();
        std::fs::write(new.join("settings.json"), "{}").unwrap();
        std::fs::write(new.join("widgets").join("mine.json"), "y").unwrap();
        pack(&old, &zip).unwrap();
        assert_eq!(unpack(&zip, &new).unwrap(), set);
        assert!(new.join("images").join("a b.png").exists() && new.join("widgets").join("mine.json").exists() && new.join("before restore.zip").exists() && !new.join("restoring").exists());
        std::fs::write(&zip, "not a zip").unwrap();
        assert!(unpack(&zip, &new).is_err() && new.join("images").join("a b.png").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn profiles_keep_what_changed() {
        let pin = |n: &str| Pin { app: format!("|{n}"), name: n.into(), folder: 0 };
        let mut s = Settings { apps: vec![pin("mail \"a\"")], city: "Rome".into(), on: vec!["quiet".into(), "rows".into()], ..Default::default() };
        s.save_profile("Work");
        s.save_profile("Games");
        (s.apps, s.edge) = (vec![pin("chess")], Edge::Left);
        s.toggle("rows");
        let mut s = parse(&s.json()).unwrap(); // also over a restart
        assert!(s.open_profile("Work", "x") && !s.open_profile("none", "x"));
        assert_eq!((s.apps[0].name.as_str(), s.edge, s.has("rows"), s.has("quiet"), s.city.as_str(), s.profile.as_str()), ("mail \"a\"", Edge::Bottom, true, true, "Rome", "Work"));
        s.city = "Paris".into();
        s.open_profile("Games", "x");
        assert_eq!((s.apps[0].name.as_str(), s.edge, s.has("rows"), s.has("quiet"), s.city.as_str()), ("chess", Edge::Left, false, true, "Paris"));
        // One that lost its name is not lost itself.
        s.drop_profile("Games");
        s.open_profile("Work", "Before");
        assert_eq!(s.profiles.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Work", "Before"]);
    }
    #[test] fn shares_a_look() {
        let dir = std::env::temp_dir().join(format!("gumdrop-look-{}", std::process::id()));
        let (me, friend, file) = (dir.join("me"), dir.join("friend"), dir.join("a.gumdrop"));
        std::fs::create_dir_all(me.join("images")).unwrap();
        // The smallest picture there is: one red dot.
        let dot = decoded("Qk06AAAAAAAAADYAAAAoAAAAAQAAAAEAAAABABgAAAAAAAQAAAAAAAAAAAAAAAAAAAAAAAAAAAD/AA==").unwrap();
        std::fs::write(me.join("images").join("Rayane at home.BMP"), &dot).unwrap();
        let own = Layout { places: [(2, 0), (1, 5_000), (0, 9_000)], off: [true, false, false] };
        let mine = Settings { city: "Rome".into(), edge: Edge::Top, look: Look { clear: 40, accent: Accent::Own([1, 2, 3]), ..Default::default() }, skin: Skin { picture: "Rayane at home.BMP".into(), size: 70, ..crate::skin::ready()[1].1.clone() },
            layout: Layout { places: places::HOME, off: [false, false, true] }, layouts: vec![("B".into(), own.clone()), ("gone".into(), Layout::default())], ..Default::default() };
        let t = shared(&mine, &["A".into(), "B".into()], &me).unwrap();
        assert!(!t.contains("Rome") && !t.contains("Rayane") && !t.contains("\"B\""), "{t}");
        std::fs::write(&file, &t).unwrap();
        let mut new = Settings { city: "Paris".into(), layouts: vec![("X".into(), own.clone())], ..Default::default() };
        new.wear_look(looked(&file, &friend).unwrap(), &["X".into(), "Y".into(), "Z".into()]);
        assert_eq!((new.city.as_str(), new.edge, &new.look, &new.layout), ("Paris", Edge::Top, &mine.look, &mine.layout));
        assert_eq!((&new.skin, new.layouts.clone()), (&Skin { picture: "shared.bmp".into(), ..mine.skin.clone() }, vec![("Y".into(), own)]));
        assert_eq!(std::fs::read(friend.join("images").join("shared.bmp")).unwrap(), dot);
        // One screen, and a file that is something else, or has something else for a picture.
        new.wear_look(looked(&file, &friend).unwrap(), &[]);
        assert!(new.layouts.is_empty());
        for bad in ["{}".to_string(), "nonsense".into(), mine.json(), t.replace("Qk06", "AAAA"), t.replace("picture.bmp", "picture.png").replace("Qk06", "TVqQ")] { std::fs::write(&file, bad).unwrap(); assert!(looked(&file, &friend).is_err()); }
        std::fs::write(&file, t.replace("picture.bmp", "..\\\\..\\\\a.exe")).unwrap();
        assert_eq!(looked(&file, &friend).unwrap().skin.picture, "");
        assert_eq!((std::fs::read_dir(friend.join("images")).unwrap().count(), std::fs::read_dir(&friend).unwrap().count()), (1, 1));
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test] fn edges() {
        let mut s = Settings::default();
        s.stand("two", Edge::Left);
        assert_eq!((s.edge_on(""), s.edge_on("two"), s.edge_on("three")), (Edge::Bottom, Edge::Left, Edge::Bottom));
        s.stand("", Edge::Top);
        assert_eq!((s.edge_on(""), s.edge_on("two"), s.edge_on("three")), (Edge::Top, Edge::Left, Edge::Top));
        s.stand("two", Edge::Top);
        s.stand("", Edge::Right);
        assert_eq!((s.edge_on("two"), s.edges.len()), (Edge::Right, 0));
    }
    #[test] fn round_trip() {
        let s = Settings { news: "https://a/b?c=\"d\"".into(), breaks: 30, repos: vec!["a/b".into()], city: "Forlì \"x\"".into(), money: "CHF EUR".into(), calendars: vec!["https://a/b.ics".into()], clocks: vec!["Asia/Tokyo".into()], todos: vec![Todo { text: "a\nb\\".into(), done: true, due: None }, Todo { text: "Rent".into(), done: false, due: Some((days(2027, 1, 1) * DAY + 540, false)) }, Todo { text: "Cake".into(), done: false, due: Some((days(2027, 1, 2) * DAY, true)) }], profiles: vec![("One".into(), "{}".into())], profile: "One".into(), pins: vec!["é\u{1F600}".into()],
            spaces: vec![Space { name: "Work".into(), windows: vec![Placed { app: r"id|C:\a.exe".into(), title: "T".into(), show: 3, at: [-10, 0, 800, 600] }] }],
            apps: vec![Pin { app: r"id|C:\b.exe".into(), name: "B \"b\"".into(), folder: 2 }, Pin { app: "c|".into(), name: "C".into(), folder: 0 }], folders: vec![(2, "W \"x\"".into())], faces: vec![(r"|C:\b.exe".into(), "a b.png".into())], bar: vec!["memory".into()], stash: vec![r"C:\x y.pdf".into()], saver: 30, size: 115, brought: true, mended: true, everywhere: true, tried: "0.9.0".into(), edge: Edge::Left, edges: vec![(r"\\.\DISPLAY2".into(), Edge::Top)], layout: Layout { places: [(1, 0), (0, 6_250), (2, places::END)], off: [false, false, true] }, layouts: vec![(r"\\.\DISPLAY2".into(), Layout { off: [true, false, true], ..Default::default() })], language: "it".into(), screen: r"\\.\DISPLAY2".into(), on: vec!["group".into()], tray: vec!["a.exe".into()], look: Look { mode: crate::look::Mode::Light, accent: Accent::Own([1, 200, 255]), clear: 20, tint: 80, corners: 35, flat: true, blur: false },
            skin: Skin { size: 70, picture: "a \"b\".png".into(), fit: crate::skin::Fit::Right, blur: 30, big: 70, across: 0, down: 100, ..crate::skin::ready()[1].1.clone() }, mine: Some(Skin { speed: 0, ..crate::skin::ready()[2].1.clone() }),
            silent: vec![Silent { app: r"a\b.exe".into(), name: "A \"b\"".into(), until: 29_000_000, was: (Some(1), Some("ms-winsoundevent:x".into())) }, Silent { app: "c!App".into(), name: "C".into(), ..Default::default() }],
            events: vec![Typed { title: "Gym".into(), at: days(2027, 1, 1) * DAY + 7 * 60, all_day: false }, Typed { title: "Off".into(), at: days(2027, 1, 2) * DAY, all_day: true }], countdowns: vec![Typed { title: "Rome".into(), at: days(2027, 8, 12) * DAY, all_day: true }], sites: vec!["https://example.com".into()], stocks: vec!["BRK.B".into()], channels: vec!["YouTube".into()], mail: vec!["me@gmail.com".into()], clubs: vec!["Juventus".into()], habits: vec![Habit { name: "Read".into(), last: 20_000, run: 3 }], water: (20_000, 5) };
        assert_eq!(parse(&s.json()).unwrap(), s);
        assert_eq!(parse("{}").unwrap(), Settings::default());
        assert_eq!((Settings::default().size(), s.size(), Settings { size: 9000, ..s.clone() }.size()), (100, 115, 200));
        assert_eq!(parse(r##"{"look": {"mode": "loud", "accent": "#12", "clear": 900, "corners": -5}}"##).unwrap().look, Look { clear: 100, corners: 0, ..Default::default() });
        assert_eq!(parse(r##"{"pill": {"pattern": "loud", "much": 900, "speed": -5, "accent": "red", "ground": [720], "fit": 3}}"##).unwrap().skin, Skin { much: 100, speed: 0, ..Default::default() });
        assert_eq!(parse(r#"{"todos": [{"text": "a", "done": false, "due": "soon"}]}"#).unwrap().todos, [Todo { text: "a".into(), ..Default::default() }]);
        assert!(parse("{\"city\":").is_err());
    }
}
