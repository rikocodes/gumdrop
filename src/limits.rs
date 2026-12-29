//! How much of your Claude and Codex plans is used. Nothing is asked online: Claude Code hands its numbers to a status line
//! command, which is `gumdrop.exe agent limits`, the desktop app of Claude writes them down now and then, and Codex leaves its own in the notes it keeps of each session.
use crate::{details::Row, store::{self, number}, words::{f, t}};
use std::{io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}};
use windows::{core::*, Data::Json::JsonObject};

/// One limit: whose, how many minutes it runs, how much is used in percent, when it starts over, and when that was known, in seconds since 1970 (0 when not kept).
/// `exact` is false when it can also start over sooner.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit { pub who: &'static str, pub minutes: i64, pub used: f64, pub until: i64, pub at: i64, pub exact: bool }

fn path() -> PathBuf { store::home().join("claude limits.json") }
fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// "5h" or "7d".
pub fn span(minutes: i64) -> String { if minutes >= 1440 { format!("{}d", (minutes + 720) / 1440) } else { format!("{}h", (minutes + 30) / 60) } }

/// Every limit in a line. Numbers of Claude older than 20 minutes get their time, since the desktop app can stop writing them for hours.
pub fn told(v: &[Limit], local: i64) -> String {
    v.iter().enumerate().map(|(i, l)| {
        let (first, last) = (i == 0 || v[i - 1].who != l.who, v.get(i + 1).is_none_or(|n| n.who != l.who));
        let then = local - (now() - l.at) / 60;
        let day = if then.div_euclid(1440) == local.div_euclid(1440) { String::new() } else { format!("{} ", crate::words::short_day(crate::calendar::weekday(then.div_euclid(1440)) as usize)) };
        format!("{}{} {:.0}%{}", if first { format!("{} ", l.who) } else { String::new() }, span(l.minutes), l.used, if last && l.at > 0 && local - then > 20 { format!("  ({day}{})", crate::clock::at(then.rem_euclid(1440))) } else { String::new() })
    }).collect::<Vec<_>>().join("  ")
}

/// When a limit starts over, and when old numbers of Claude are from, for the card that opens from the reading.
pub fn details(v: &[Limit], local: i64) -> (String, Vec<Row>) {
    let when = |s: i64| crate::ask::due(local + (s - now()).div_euclid(60), false, local).0;
    let rows = v.iter().map(|l| {
        let span = if l.minutes >= 1440 { f("{} days", &[&((l.minutes + 720) / 1440)]) } else { f("{} hours", &[&((l.minutes + 30) / 60)]) };
        let note = if l.until <= now() + 60 { t("Has started over since").into() } else if l.exact { f("Starts over {}", &[&when(l.until)]) } else { f("Starts over {} at the latest", &[&when(l.until)]) };
        Row { note, part: Some((l.used / 100.) as f32), ..Row::new(format!("{}  \u{2022}  {span}", l.who), format!("{:.0}%", l.used)) }
    }).collect();
    let old = v.iter().map(|l| l.at).find(|a| *a > 0 && now() - a > 20 * 60).map(|a| {
        let then = local - (now() - a) / 60;
        let day = if then.div_euclid(1440) == local.div_euclid(1440) { String::new() } else { format!("{} ", crate::words::short_day(crate::calendar::weekday(then.div_euclid(1440)) as usize)) };
        f("Claude as of {}", &[&format!("{day}{}", crate::clock::at(then.rem_euclid(1440)))])
    });
    (old.unwrap_or_default(), rows)
}

fn claude(json: &str, at: i64) -> Vec<Limit> {
    let Ok(o) = JsonObject::Parse(&json.into()).and_then(|o| o.GetNamedObject(h!("rate_limits"))) else { return vec![] };
    [("five_hour", 300), ("seven_day", 10080)].iter().filter_map(|(k, minutes)| { let l = o.GetNamedObject(&HSTRING::from(*k)).ok()?; Some(Limit { who: "Claude", minutes: *minutes, used: number(&l, "used_percentage"), until: number(&l, "resets_at") as i64, at, exact: true }) }).collect()
}
/// The last numbers that the desktop app of Claude wrote down. It runs no status line.
fn desktop(json: &str) -> Option<Vec<Limit>> {
    let last = store::list(&JsonObject::Parse(&json.into()).ok()?, "samples").last()?.GetObject().ok()?;
    let (at, used) = (number(&last, "t") as i64 / 1000, last.GetNamedObject(h!("u")).ok()?);
    // shortcut: it does not say when a limit starts over, so this is the latest it can be. Upgrade when the app writes that down.
    Some([("fh", 300), ("sd", 10080)].iter().filter_map(|(k, minutes)| Some(Limit { who: "Claude", minutes: *minutes, used: used.GetNamedNumber(&HSTRING::from(*k)).ok()?, until: at + minutes * 60, at, exact: false })).collect())
}
/// The newer of what the status line and the desktop app left. The app from the Store may have its folder inside its package.
fn last_claude(kept: &Path, folders: &[PathBuf]) -> Vec<Limit> {
    let line = || { let at = std::fs::metadata(kept).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(); Some(claude(&std::fs::read_to_string(kept).ok()?, at as i64)) };
    let app = folders.iter().filter_map(|f| desktop(&std::fs::read_to_string(f.join("Claude").join("plan-usage-history.json")).ok()?));
    app.chain(line()).max_by_key(|v| v.first().map_or(0, |l| l.at)).unwrap_or_default()
}
/// One line of a session of Codex.
fn codex(line: &str) -> Vec<Limit> {
    let Ok(o) = JsonObject::Parse(&line.into()).and_then(|o| o.GetNamedObject(h!("payload"))).and_then(|o| o.GetNamedObject(h!("rate_limits"))) else { return vec![] };
    ["primary", "secondary"].iter().filter_map(|k| { let l = o.GetNamedObject(&HSTRING::from(*k)).ok()?; Some(Limit { who: "Codex", minutes: number(&l, "window_minutes") as i64, used: number(&l, "used_percent"), until: number(&l, "resets_at") as i64, at: 0, exact: true }) }).collect()
}
/// What Claude Code runs as its status line: keeps the numbers for the bar, and shows them there too.
pub fn keep(json: &str) {
    let v = claude(json, 0);
    if v.is_empty() { return }
    let new = path().with_extension("new");
    let _ = std::fs::create_dir_all(store::home()).and_then(|_| std::fs::write(&new, json)).and_then(|_| std::fs::rename(&new, path()));
    println!("{}", v.iter().map(|l| format!("{} {:.0}%", span(l.minutes), l.used)).collect::<Vec<_>>().join("  \u{2022}  "));
}
/// The newest folder or file in `p`, by name: Codex names them by year, month, day and time.
fn newest(p: &Path) -> Vec<PathBuf> { let mut v: Vec<_> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).collect(); v.sort(); v.reverse(); v }
/// The numbers at the end of the last sessions.
fn last_codex(home: &Path) -> Vec<Limit> {
    let days = newest(&home.join("sessions")).into_iter().flat_map(|y| newest(&y)).flat_map(|m| newest(&m)).take(7);
    // shortcut: the five newest sessions and the last 256 KB of each. Older numbers have mostly started over anyway.
    for f in days.flat_map(|d| newest(&d)).take(5) {
        let read = || -> std::io::Result<String> {
            let mut f = std::fs::File::open(&f)?;
            let long = f.metadata()?.len();
            f.seek(SeekFrom::Start(long.saturating_sub(1 << 18)))?;
            let mut b = vec![];
            f.read_to_end(&mut b)?;
            Ok(String::from_utf8_lossy(&b).into_owned())
        };
        let v = read().ok().and_then(|t| t.lines().rev().filter(|l| l.contains("\"rate_limits\"")).map(codex).find(|v| !v.is_empty()));
        if let Some(v) = v { return v }
    }
    vec![]
}
/// Every limit that is known. One that has started over since counts as unused.
pub fn all() -> Vec<Limit> {
    let folder = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_default());
    let mut v = last_claude(&path(), &[folder("APPDATA"), folder("LOCALAPPDATA").join(r"Packages\AnthropicPBC.Claude_fnn82j28hfe8t\LocalCache\Roaming")]);
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(Path::new(&std::env::var_os("USERPROFILE")?).join(".codex")));
    v.extend(home.map_or(vec![], |h| last_codex(&h)));
    let now = now();
    for l in &mut v { if l.until < now { l.used = 0.; } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_the_desktop_app() {
        let dir = std::env::temp_dir().join(format!("gumdrop claude {}", std::process::id()));
        std::fs::create_dir_all(dir.join("Claude")).unwrap();
        let (kept, app) = (dir.join("limits.json"), dir.join("Claude").join("plan-usage-history.json"));
        let ask = || last_claude(&kept, &[dir.join("none"), dir.clone()]).iter().map(|l| (l.minutes, l.used, l.until)).collect::<Vec<_>>();
        assert_eq!(ask(), []);
        std::fs::write(&app, r#"{"version":2,"samples":[{"t":1000,"u":{"fh":1,"sd":2}},{"t":2000000,"org":"x","u":{"fh":17,"sd":22}}]}"#).unwrap();
        assert_eq!(ask(), [(300, 17., 20000), (10080, 22., 606800)]);
        // The status line is newer, until the app writes again.
        std::fs::write(&kept, r#"{"rate_limits":{"five_hour":{"used_percentage":40,"resets_at":9}}}"#).unwrap();
        assert_eq!(ask(), [(300, 40., 9)]);
        std::fs::write(&app, r#"{"samples":[{"t":99999999999000,"u":{"fh":41}}]}"#).unwrap();
        assert_eq!(ask()[0].1, 41.);
        for bad in ["", "{}", r#"{"samples":[]}"#, r#"{"samples":[1]}"#] { assert!(desktop(bad).is_none()); }
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test] fn tells_the_time_of_old_numbers() {
        let l = |who, minutes, ago: i64| Limit { who, minutes, used: 27., until: 0, at: if ago < 0 { 0 } else { now() - ago * 60 }, exact: true };
        let noon = 20000 * 1440 + 720; // a Friday
        assert_eq!(told(&[l("Claude", 300, 5), l("Claude", 10080, 5), l("Codex", 300, -1)], noon), "Claude 5h 27%  7d 27%  Codex 5h 27%");
        let hour = |m| crate::clock::at(m);
        assert_eq!(told(&[l("Claude", 300, 60), l("Claude", 10080, 60), l("Codex", 300, -1)], noon), format!("Claude 5h 27%  7d 27%  ({})  Codex 5h 27%", hour(660)));
        assert_eq!(told(&[l("Claude", 10080, 1440)], noon), format!("Claude 7d 27%  (Thu {})", hour(720)));
    }
    #[test] fn says_when_it_starts_over() {
        let (noon, hour) = (20000 * 1440 + 720, |m| crate::clock::at(m));
        let l = |minutes, ahead: i64, exact, ago: i64| Limit { who: "Claude", minutes, used: 27., until: now() + ahead * 60 + 30, at: now() - ago * 60, exact };
        let (note, rows) = details(&[l(300, 90, true, 60), l(10080, 1440, false, 60), l(300, -5, true, 60)], noon);
        assert_eq!(note, format!("Claude as of {}", hour(660)));
        assert_eq!(rows.iter().map(|r| r.note.clone()).collect::<Vec<_>>(), [format!("Starts over {}", hour(810)), format!("Starts over Tomorrow {} at the latest", hour(720)), "Has started over since".into()]);
        assert_eq!((rows[1].name.as_str(), rows[1].text.as_str(), rows[1].part), ("Claude  \u{2022}  7 days", "27%", Some(0.27)));
        assert_eq!(details(&[l(300, 90, true, 5)], noon).0, "");
    }
    #[test] fn reads_both() {
        let v = claude(r#"{"model":{},"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1738425600},"spend_limit":{}}}"#, 7);
        assert_eq!(v, [Limit { who: "Claude", minutes: 300, used: 23.5, until: 1738425600, at: 7, exact: true }]);
        let dir = std::env::temp_dir().join(format!("gumdrop codex {}", std::process::id()));
        let day = dir.join("sessions").join("2026").join("01").join("02");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("rollout-1.jsonl"), "{\"payload\":{\"type\":\"token_count\",\"rate_limits\":{\"primary\":{\"used_percent\":12.0,\"window_minutes\":299,\"resets_at\":5},\"secondary\":null}}}\nx\n").unwrap();
        std::fs::write(day.join("rollout-2.jsonl"), "{\"payload\":{\"rate_limits\":{\"primary\":null}}}").unwrap();
        assert_eq!(last_codex(&dir), [Limit { who: "Codex", minutes: 299, used: 12., until: 5, at: 0, exact: true }]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((span(299), span(10080), claude("{}", 0)), ("5h".into(), "7d".into(), vec![]));
    }
}
