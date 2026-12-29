//! The language of Gumdrop: its texts, how days and months are written, and what can be typed in the search.
use std::{collections::HashMap, fmt::Display, sync::OnceLock};
use windows::{core::HSTRING, Win32::Globalization::GetUserDefaultUILanguage};

/// The id in the settings and the name of each language, in its own words. "" follows Windows.
pub const LANGUAGES: [(&str, &str); 5] = [("", "Windows"), ("en", "English"), ("zh", "\u{4E2D}\u{6587}"), ("it", "Italiano"), ("fr", "Fran\u{E7}ais")];
const TABLE: &str = include_str!("words.txt");
/// What starts a command in the search, in English and then in each other language.
const COMMANDS: [(&str, [&str; 3]); 35] = [
    ("record", ["\u{5F55}\u{5C4F}", "registra", "filmer"]),
    ("save profile", ["\u{4FDD}\u{5B58}\u{914D}\u{7F6E}", "salva profilo", "enregistrer profil"]), ("delete profile", ["\u{5220}\u{9664}\u{914D}\u{7F6E}", "elimina profilo", "supprimer profil"]), ("profile", ["\u{914D}\u{7F6E}", "profilo", "profil"]),
    ("headlines", ["\u{65B0}\u{95FB}", "notizie", "actualit\u{E9}s"]), ("colour picker", ["\u{53D6}\u{8272}\u{5668}", "contagocce", "pipette"]),
    ("countdown", ["\u{5012}\u{6570}", "conto alla rovescia", "compte \u{E0} rebours"]), ("website", ["\u{7F51}\u{7AD9}", "sito", "site"]), ("stock", ["\u{80A1}\u{7968}", "azione", "action"]), ("youtube", ["youtube", "youtube", "youtube"]),
    ("gmail", ["gmail", "gmail", "gmail"]), ("football", ["\u{8DB3}\u{7403}", "calcio", "football"]), ("habit", ["\u{4E60}\u{60EF}", "abitudine", "habitude"]),
    ("currency", ["\u{8D27}\u{5E01}", "valuta", "devise"]),
    ("screen time", ["\u{5C4F}\u{5E55}\u{65F6}\u{95F4}", "tempo di utilizzo", "temps d\u{2019}\u{E9}cran"]),
    ("screenshot", ["\u{622A}\u{56FE}", "schermata", "capture"]),
    ("stopwatch", ["\u{79D2}\u{8868}", "cronometro", "chronom\u{E8}tre"]), ("note", ["\u{7B14}\u{8BB0}", "nota", "note"]),
    ("clip", ["\u{526A}\u{8D34}\u{677F}", "appunti", "presse-papiers"]), ("todo", ["\u{5F85}\u{529E}", "da fare", "\u{E0} faire"]), ("weather", ["\u{5929}\u{6C14}", "meteo", "m\u{E9}t\u{E9}o"]),
    ("calendar", ["\u{65E5}\u{5386}", "calendario", "calendrier"]), ("clock", ["\u{65F6}\u{949F}", "orologio", "horloge"]), ("apps", ["\u{5E94}\u{7528}", "app", "applis"]),
    ("recent", ["\u{6700}\u{8FD1}", "recenti", "r\u{E9}cents"]), ("bar", ["\u{4EFB}\u{52A1}\u{680F}", "barra", "barre"]), ("name folder", ["\u{547D}\u{540D}\u{6587}\u{4EF6}\u{5939}", "nomina cartella", "nommer dossier"]),
    ("save workspace", ["\u{4FDD}\u{5B58}\u{5DE5}\u{4F5C}\u{533A}", "salva spazio", "enregistrer espace"]), ("delete workspace", ["\u{5220}\u{9664}\u{5DE5}\u{4F5C}\u{533A}", "elimina spazio", "supprimer espace"]),
    ("workspace", ["\u{5DE5}\u{4F5C}\u{533A}", "spazio", "espace"]), ("stop timer", ["\u{505C}\u{6B62}\u{8BA1}\u{65F6}", "ferma timer", "arr\u{EA}ter minuteur"]), ("timer", ["\u{8BA1}\u{65F6}", "timer", "minuteur"]),
    ("focus", ["\u{4E13}\u{6CE8}", "focus", "focus"]), ("help", ["\u{5E2E}\u{52A9}", "aiuto", "aide"]), ("off", ["\u{5173}\u{95ED}", "no", "non"]),
];
const DAYS: [[&str; 7]; 4] = [["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"], ["\u{661F}\u{671F}\u{4E00}", "\u{661F}\u{671F}\u{4E8C}", "\u{661F}\u{671F}\u{4E09}", "\u{661F}\u{671F}\u{56DB}", "\u{661F}\u{671F}\u{4E94}", "\u{661F}\u{671F}\u{516D}", "\u{661F}\u{671F}\u{65E5}"],
    ["Luned\u{EC}", "Marted\u{EC}", "Mercoled\u{EC}", "Gioved\u{EC}", "Venerd\u{EC}", "Sabato", "Domenica"], ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"]];
const MONTHS: [[&str; 12]; 4] = [["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"], ["1\u{6708}", "2\u{6708}", "3\u{6708}", "4\u{6708}", "5\u{6708}", "6\u{6708}", "7\u{6708}", "8\u{6708}", "9\u{6708}", "10\u{6708}", "11\u{6708}", "12\u{6708}"],
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"], ["janvier", "f\u{E9}vrier", "mars", "avril", "mai", "juin", "juillet", "ao\u{FB}t", "septembre", "octobre", "novembre", "d\u{E9}cembre"]];
const FRENCH: [&str; 12] = ["janv.", "f\u{E9}vr.", "mars", "avr.", "mai", "juin", "juil.", "ao\u{FB}t", "sept.", "oct.", "nov.", "d\u{E9}c."];

// The place of the language in the tables. Tests run side by side, so there each has its own.
#[cfg(not(test))] static LANG: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(not(test))] pub fn lang() -> usize { LANG.load(std::sync::atomic::Ordering::Relaxed) }
#[cfg(not(test))] fn set(n: usize) { LANG.store(n, std::sync::atomic::Ordering::Relaxed); }
#[cfg(test)] thread_local! { static LANG: std::cell::Cell<usize> = std::cell::Cell::new(std::env::var("GUMDROP_LANG").ok().and_then(|l| l.parse().ok()).unwrap_or(0)); } // for pictures of the windows in another language
#[cfg(test)] pub fn lang() -> usize { LANG.get() }
#[cfg(test)] pub fn set(n: usize) { LANG.set(n); }

/// Follows the setting, and tells whether that changed the language.
pub fn follow(s: &crate::store::Settings) -> bool {
    let old = lang();
    set(match s.language.as_str() { "en" => 0, "zh" => 1, "it" => 2, "fr" => 3, _ => match unsafe { GetUserDefaultUILanguage() } & 0x3FF { 0x04 => 1, 0x10 => 2, 0x0C => 3, _ => 0 } });
    lang() != old
}
/// The language as the letter shapes need it: Chinese and Japanese share characters that they draw differently.
pub fn locale() -> &'static str { ["en-us", "zh-cn", "it-it", "fr-fr"][lang()] }

fn table() -> &'static HashMap<&'static str, [&'static str; 3]> {
    static T: OnceLock<HashMap<&'static str, [&'static str; 3]>> = OnceLock::new();
    T.get_or_init(|| TABLE.lines().filter(|l| !l.starts_with('#')).filter_map(|l| { let mut p = l.split(" | "); Some((p.next()?, [p.next()?, p.next()?, p.next()?])) }).collect())
}
fn find<'a>(s: &'a str) -> &'a str { match lang() { 0 => s, n => table().get(s).map_or(s, |w| w[n - 1]) } }
/// A text of Gumdrop in the chosen language.
pub fn t(s: &'static str) -> &'static str { find(s) }
/// The same for menus and window names.
pub fn h(s: &'static str) -> HSTRING { HSTRING::from(find(s)) }
/// A text with places to fill: {} takes the next value, {1} the one with that number.
pub fn f(s: &'static str, with: &[&dyn Display]) -> String {
    let (mut out, mut rest, mut next) = (String::new(), find(s), 0);
    while let Some((a, b)) = rest.split_once('{') {
        let (n, b) = b.split_once('}').unwrap_or(("", b));
        out += a;
        let n = n.parse().unwrap_or_else(|_| { next += 1; next - 1 });
        if let Some(v) = with.get(n) { out += &v.to_string(); }
        rest = b;
    }
    out + rest
}

/// 0 is Monday.
pub fn day(n: usize) -> &'static str { DAYS[lang()][n] }
pub fn short_day(n: usize) -> String { match lang() { 1 => format!("\u{5468}{}", day(n).chars().last().unwrap_or_default()), _ => day(n).chars().take(3).collect() } }
pub fn day_letter(n: usize) -> String { let d = day(n); if lang() == 1 { d.chars().last() } else { d.chars().next() }.into_iter().collect() }
/// 0 is January.
pub fn month(n: usize) -> &'static str { MONTHS[lang()][n] }
/// "25 December", "25 Dec".
pub fn day_month(d: impl Display, m: usize, short: bool) -> String {
    match lang() { 1 => format!("{}{d}\u{65E5}", month(m)), 3 if short => format!("{d} {}", FRENCH[m]), _ if short => format!("{d} {}", month(m).chars().take(3).collect::<String>()), _ => format!("{d} {}", month(m)) }
}
/// "Friday 25 December", "Fri 25 December", "Fri 25 Dec".
pub fn full_date(weekday: usize, d: impl Display, m: usize, short_name: bool, short: bool) -> String {
    let (w, d) = (if short_name { short_day(weekday) } else { day(weekday).into() }, day_month(d, m, short));
    if lang() == 1 { format!("{d} {w}") } else { format!("{w} {d}") }
}
/// The name over a month in the calendar.
pub fn month_year(m: usize, y: impl Display) -> String {
    let n = month(m);
    if lang() == 1 { format!("{y}\u{5E74}{n}") } else { format!("{}{} {y}", n[..1].to_uppercase(), &n[1..]) }
}

/// Small letters without accents, so "meteo" also finds "météo".
pub fn fold(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).map(|c| match c { '\u{E0}'..='\u{E5}' => 'a', '\u{E7}' => 'c', '\u{E8}'..='\u{EB}' => 'e', '\u{EC}'..='\u{EF}' => 'i', '\u{F2}'..='\u{F6}' => 'o', '\u{F9}'..='\u{FC}' => 'u', '\u{2019}' => '\'', c => c }).collect()
}
/// The word for a command as people type it in this language.
pub fn command(english: &str) -> &str { match lang() { 0 => english, n => COMMANDS.iter().find(|c| c.0 == english).map_or(english, |c| c.1[n - 1]) } }
/// A command to go on typing after: "weather " is "meteo " in Italian.
pub fn begin(english: &str) -> String { match english.trim_end() { "" => String::new(), c => format!("{} ", command(c)) } }
/// What was typed, with a command of this language at its start turned into the English one, and so is an "off" after it.
pub fn typed(q: &str) -> String {
    if lang() == 0 { return q.into() }
    let low = fold(q);
    // Folding keeps one letter for one letter, so the rest of the text is found by counting.
    if low.chars().count() != q.chars().count() { return q.into() }
    let hit = COMMANDS.iter().filter_map(|c| {
        let w = fold(command(c.0));
        let rest = low.strip_prefix(&w)?;
        (rest.is_empty() || rest.starts_with(' ') || lang() == 1).then(|| (w.chars().count(), c.0))
    }).max();
    let off = |r: &str| fold(r) == fold(command("off"));
    let Some((n, english)) = hit else { return q.into() };
    let rest: String = q.chars().skip(n).collect();
    match rest.trim_start() { "" => english.into(), r => format!("{english} {}", if off(r) { "off" } else { r }) }
}

/// A word of a date or a time as English, for the parser of events. The rest stays.
pub fn plain(w: &str) -> String {
    if !matches!(lang(), 2 | 3) { return w.into() }
    let w = fold(w);
    // "15h30" and "15h"
    if let Some((a, b)) = w.split_once('h').filter(|(a, b)| !a.is_empty() && [a, b].iter().all(|x| x.len() <= 2 && x.chars().all(|c| c.is_ascii_digit())) && b.len() != 1) { return format!("{a}:{}", if b.is_empty() { "00" } else { b }) }
    let english = if lang() == 2 { match w.as_str() { "oggi" => "today", "domani" => "tomorrow", "alle" | "all'" | "ore" => "at", "il" => "on", "prossimo" | "prossima" => "next", "mezzogiorno" => "noon", _ => "" } }
        else { match w.as_str() { "aujourd'hui" => "today", "demain" => "tomorrow", "a" => "at", "le" => "on", "prochain" | "prochaine" => "next", "midi" => "noon", "1er" => "1", _ => "" } };
    if !english.is_empty() { return english.into() }
    // Three letters are enough, but "mar" is a month in both languages and a day too, so it stays a month.
    let short = w.trim_end_matches('.');
    let place = |names: &[&str], long: usize| names.iter().position(|n| { let n = fold(n); short == n || short != "mar" && short.len() >= 3 && short.len() <= long && n.starts_with(short) });
    if let Some(i) = place(&DAYS[lang()], 3) { return if short.len() > 3 { DAYS[0][i].to_lowercase() } else { DAYS[0][i][..3].to_lowercase() } }
    if let Some(i) = place(&MONTHS[lang()], 5) { return MONTHS[0][i].to_lowercase() }
    w
}
/// Chinese has no spaces between words, so its days and times are written out as English words before the parser sees them.
pub fn spaced(q: &str) -> String {
    if lang() != 1 { return q.into() }
    let c: Vec<char> = q.chars().collect();
    let starts = |i: usize, w: &str| c[i..].iter().copied().take(w.chars().count()).eq(w.chars());
    let first = |i: usize, all: &[&str]| all.iter().find(|w| starts(i, w)).map(|w| w.chars().count());
    let (mut out, mut i) = (String::new(), 0);
    while i < c.len() {
        if let Some(n) = first(i, &["\u{4ECA}\u{5929}", "\u{4ECA}\u{65E5}"]) { out += " today "; i += n; continue }
        if let Some(n) = first(i, &["\u{660E}\u{5929}", "\u{660E}\u{65E5}"]) { out += " tomorrow "; i += n; continue }
        // 下周五, 星期五
        let next = starts(i, "\u{4E0B}") as usize;
        if let Some(n) = first(i + next, &["\u{661F}\u{671F}", "\u{5468}", "\u{793C}\u{62DC}"]) {
            if let Some(d) = c.get(i + next + n).and_then(|d| "\u{4E00}\u{4E8C}\u{4E09}\u{56DB}\u{4E94}\u{516D}\u{65E5}\u{5929}".chars().position(|x| x == *d)) { out += &format!(" {}{} ", if next == 1 { "next " } else { "" }, DAYS[0][d.min(6)].to_lowercase()); i += next + n + 1; continue }
        }
        let part = first(i, &["\u{4E0A}\u{5348}", "\u{65E9}\u{4E0A}", "\u{51CC}\u{6668}"]).map(|n| (n, 0)).or(first(i, &["\u{4E0B}\u{5348}", "\u{665A}\u{4E0A}", "\u{4E2D}\u{5348}"]).map(|n| (n, 12)));
        let at = i + part.map_or(0, |p| p.0);
        if let Some((a, n)) = number(&c[at..]) {
            let sign = c.get(at + n);
            // 12月25日
            if let (None, Some('\u{6708}'), Some((d, m))) = (part, sign, c.get(at + n + 1..).and_then(number)) {
                if (1..=12).contains(&a) { i = at + n + 1 + m; i += matches!(c.get(i), Some('\u{65E5}' | '\u{53F7}')) as usize; out += &format!(" {d} {} ", MONTHS[0][a as usize - 1].to_lowercase()); continue }
            }
            // 下午3点半, 3点20分, 下午3:20
            if matches!(sign, Some('\u{70B9}' | ':' | '\u{FF1A}')) && (part.is_some() || sign == Some(&'\u{70B9}')) {
                let mut to = at + n + 1;
                let m = if c.get(to) == Some(&'\u{534A}') { to += 1; 30 } else if let Some((m, n)) = c.get(to..).and_then(number) { to += n; m } else { 0 };
                to += matches!(c.get(to), Some('\u{5206}' | '\u{949F}')) as usize;
                let h = match part { Some((_, 12)) if a < 11 => a + 12, None if (1..=6).contains(&a) => a + 12, _ => a };
                out += &format!(" {h}:{m:02} ");
                i = to;
                continue
            }
        }
        if starts(i, "\u{4E2D}\u{5348}") { out += " noon "; i += 2; continue }
        out.push(c[i]);
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// 12 or 十二 at the start, and how many characters it takes.
fn number(c: &[char]) -> Option<(i64, usize)> {
    let n = c.iter().take_while(|c| c.is_ascii_digit()).count();
    if n > 0 { return (n <= 2).then(|| (c[..n].iter().collect::<String>().parse().unwrap_or(0), n)) }
    let one = |c: Option<&char>| c.and_then(|c| "\u{4E00}\u{4E8C}\u{4E09}\u{56DB}\u{4E94}\u{516D}\u{4E03}\u{516B}\u{4E5D}".chars().position(|x| x == *c)).map(|n| n as i64 + 1).or(c.filter(|c| **c == '\u{4E24}').map(|_| 2));
    let ten = |i: usize| c.get(i) == Some(&'\u{5341}');
    match (one(c.first()), ten(0), ten(1)) {
        (_, true, _) => Some(one(c.get(1)).map_or((10, 1), |n| (10 + n, 2))),
        (Some(a), _, true) => Some(one(c.get(2)).map_or((a * 10, 2), |n| (a * 10 + n, 3))),
        (Some(a), ..) => Some((a, 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every text that the code shows is in the table, in every language and with the same places to fill.
    #[test] fn everything_is_translated() {
        let mut missing = vec![];
        for e in std::fs::read_dir("src").unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs") && !e.path().ends_with("words.rs")) {
            let code = std::fs::read_to_string(e.path()).unwrap();
            for call in ["t(\"", "f(\"", "h(\""] {
                for (i, _) in code.match_indices(call).filter(|(i, _)| !code[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')) {
                    let s = &code[i + 3..];
                    let mut s = s[..s.char_indices().find(|(n, c)| *c == '"' && !s[..*n].ends_with('\\')).unwrap().0].to_string();
                    while let Some((a, b)) = s.clone().split_once("\\u{") { let (n, b) = b.split_once('}').unwrap(); s = format!("{a}{}{b}", char::from_u32(u32::from_str_radix(n, 16).unwrap()).unwrap()); }
                    if !table().contains_key(s.as_str()) { missing.push(s); }
                }
            }
        }
        let tables = crate::CHOICES.iter().map(|c| c.1).chain(crate::SIZES.map(|s| s.1)).chain(crate::board::BRIEF.map(|b| b.1).into_iter().chain(crate::board::GROUPS).chain(crate::accounts::RIGHTS).chain(["Running", "Paused", "In trouble", "Changing"]).chain(crate::facts::HEALTH).chain(crate::board::POLLEN).chain(crate::facts::WINDS).chain(crate::facts::SUN).chain(["Day", "Week", "Month", "Year"])).chain(crate::setup::PAGES).chain(crate::board::AIR).chain(crate::moon::NAMES).chain(["Dark mode", "Light mode"]).chain(crate::airpods::NAMES).chain(crate::setup::ISLANDS).chain(crate::look::LOOKS.iter().map(|l| l.0).filter(|n| *n != "Gumdrop"))
            .chain(crate::panel::PAGES.iter().map(|p| p.1)).chain(crate::search::HELP.iter().flat_map(|h| [h.0, h.1])).chain(crate::search::SETTINGS.iter().flat_map(|s| [s.0, s.1]).filter(|s| !s.is_empty()));
        for s in tables { if !table().contains_key(s) { missing.push(s.into()); } }
        assert!(missing.is_empty(), "{missing:#?}");
        let lines = TABLE.lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(table().len(), lines, "a line is there twice or is not complete");
        for (k, w) in table() { for x in w { assert!(!x.is_empty() && x.matches('{').count() == k.matches('{').count(), "{k}: {x}"); } }
    }
    #[test] fn fills_and_dates() {
        assert_eq!((f("Volume {}%", &[&40]), full_date(4, 25, 11, true, true), day_letter(4)), ("Volume 40%".into(), "Fri 25 Dec".into(), "F".into()));
        set(1);
        assert_eq!((f("Volume {}%", &[&40]), full_date(4, 25, 11, false, false), short_day(4), day_letter(4), month_year(11, 2026)), ("\u{97F3}\u{91CF} 40%".into(), "12\u{6708}25\u{65E5} \u{661F}\u{671F}\u{4E94}".into(), "\u{5468}\u{4E94}".into(), "\u{4E94}".into(), "2026\u{5E74}12\u{6708}".into()));
        set(3);
        assert_eq!((full_date(4, 25, 6, true, true), month_year(1, 2026)), ("Ven 25 juil.".into(), "F\u{E9}vrier 2026".into()));
    }
    #[test] fn commands() {
        assert_eq!(typed("meteo Roma"), "meteo Roma");
        set(2);
        assert_eq!((typed("Meteo Roma"), typed("meteo no"), typed("da fare Pane"), typed("applicazioni")), ("weather Roma".into(), "weather off".into(), "todo Pane".into(), "applicazioni".into()));
        set(3);
        assert_eq!((typed("meteo Rome"), typed("\u{E0} faire du pain"), typed("arr\u{EA}ter minuteur")), ("weather Rome".into(), "todo du pain".into(), "stop timer".into()));
        set(1);
        assert_eq!((typed("\u{5929}\u{6C14}\u{7F57}\u{9A6C}"), typed("\u{8BA1}\u{65F6}10\u{5206}\u{949F}")), ("weather \u{7F57}\u{9A6C}".into(), "timer 10\u{5206}\u{949F}".into()));
    }
}
