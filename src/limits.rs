//! How much of your Claude and Codex plans is used. Nothing is asked online: Claude Code hands its numbers to a status line
//! command, which is `gumdrop.exe agent limits`, and Codex leaves its own in the notes it keeps of each session.
use crate::store::{self, number};
use std::{io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}};
use windows::{core::*, Data::Json::JsonObject};

/// One limit: whose, how many minutes it runs, how much is used in percent, and when it starts over, in seconds since 1970.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit { pub who: &'static str, pub minutes: i64, pub used: f64, pub until: i64 }

fn path() -> PathBuf { store::home().join("claude limits.json") }
fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// "5h" or "7d".
pub fn span(minutes: i64) -> String { if minutes >= 1440 { format!("{}d", (minutes + 720) / 1440) } else { format!("{}h", (minutes + 30) / 60) } }

fn claude(json: &str) -> Vec<Limit> {
    let Ok(o) = JsonObject::Parse(&json.into()).and_then(|o| o.GetNamedObject(h!("rate_limits"))) else { return vec![] };
    [("five_hour", 300), ("seven_day", 10080)].iter().filter_map(|(k, minutes)| { let l = o.GetNamedObject(&HSTRING::from(*k)).ok()?; Some(Limit { who: "Claude", minutes: *minutes, used: number(&l, "used_percentage"), until: number(&l, "resets_at") as i64 }) }).collect()
}
/// One line of a session of Codex.
fn codex(line: &str) -> Vec<Limit> {
    let Ok(o) = JsonObject::Parse(&line.into()).and_then(|o| o.GetNamedObject(h!("payload"))).and_then(|o| o.GetNamedObject(h!("rate_limits"))) else { return vec![] };
    ["primary", "secondary"].iter().filter_map(|k| { let l = o.GetNamedObject(&HSTRING::from(*k)).ok()?; Some(Limit { who: "Codex", minutes: number(&l, "window_minutes") as i64, used: number(&l, "used_percent"), until: number(&l, "resets_at") as i64 }) }).collect()
}
/// What Claude Code runs as its status line: keeps the numbers for the bar, and shows them there too.
pub fn keep(json: &str) {
    let v = claude(json);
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
    let mut v = std::fs::read_to_string(path()).map_or(vec![], |t| claude(&t));
    let home = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| Some(Path::new(&std::env::var_os("USERPROFILE")?).join(".codex")));
    v.extend(home.map_or(vec![], |h| last_codex(&h)));
    let now = now();
    for l in &mut v { if l.until < now { l.used = 0.; } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn reads_both() {
        let v = claude(r#"{"model":{},"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":1738425600},"spend_limit":{}}}"#);
        assert_eq!(v, [Limit { who: "Claude", minutes: 300, used: 23.5, until: 1738425600 }]);
        let dir = std::env::temp_dir().join(format!("gumdrop codex {}", std::process::id()));
        let day = dir.join("sessions").join("2026").join("01").join("02");
        std::fs::create_dir_all(&day).unwrap();
        std::fs::write(day.join("rollout-1.jsonl"), "{\"payload\":{\"type\":\"token_count\",\"rate_limits\":{\"primary\":{\"used_percent\":12.0,\"window_minutes\":299,\"resets_at\":5},\"secondary\":null}}}\nx\n").unwrap();
        std::fs::write(day.join("rollout-2.jsonl"), "{\"payload\":{\"rate_limits\":{\"primary\":null}}}").unwrap();
        assert_eq!(last_codex(&dir), [Limit { who: "Codex", minutes: 299, used: 12., until: 5 }]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((span(299), span(10080), claude("{}")), ("5h".into(), "7d".into(), vec![]));
    }
}
