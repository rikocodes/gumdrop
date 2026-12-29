//! How public repositories on GitHub are doing. No account and no key, so private ones stay out of reach.
use crate::{board, store, words::f};
use windows::{core::*, Data::Json::*};

pub const MOST: usize = 5; // GitHub answers 60 questions an hour without an account
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Repo { pub name: String, pub stars: u64, pub open: u64 }
impl Repo { pub fn says(&self) -> String { f("{}  \u{2022}  {} stars, {} open issues and pull requests", &[&self.name, &count(self.stars), &self.open]) } }
/// "owner/name" out of that or a link to it.
pub fn named(t: &str) -> Option<String> {
    let t = t.trim().trim_start_matches("https://").trim_start_matches("www.").trim_start_matches("github.com/");
    let mut p = t.split('/');
    let (a, b) = (p.next()?, p.next()?.trim_end_matches(".git"));
    let fine = |s: &str, more: &str| !s.is_empty() && s.len() <= 100 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    (fine(a, "-") && fine(b, "-_.")).then(|| format!("{a}/{b}"))
}
pub fn count(n: u64) -> String { match n { 0..=999 => n.to_string(), 1000..=99_949 => format!("{:.1}k", n as f64 / 1000.), _ => format!("{}k", n / 1000) } }
pub fn read(name: &str) -> Result<Repo> { parse(&String::from_utf8_lossy(&board::fetch(&format!("https://api.github.com/repos/{name}"))?)) }
fn parse(t: &str) -> Result<Repo> { let o = JsonObject::Parse(&t.into())?; Ok(Repo { name: o.GetNamedString(h!("full_name"))?.to_string(), stars: store::number(&o, "stargazers_count") as u64, open: store::number(&o, "open_issues_count") as u64 }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names_and_answers() {
        assert_eq!([" rikocodes/gumdrop ", "https://github.com/a-b/c.d.git", "https://www.github.com/a/b/issues", "gumdrop", "a/b?x=1", "a/..", ""].map(named), [Some("rikocodes/gumdrop".into()), Some("a-b/c.d".into()), Some("a/b".into()), None, None, None, None]);
        assert_eq!([7, 1234, 99_990, 250_000].map(count), ["7", "1.2k", "99k", "250k"]);
        assert_eq!(parse("{\"full_name\":\"a/b\",\"stargazers_count\":1234,\"open_issues_count\":5}").unwrap().says(), "a/b  \u{2022}  1.2k stars, 5 open issues and pull requests");
        assert!(parse("{\"message\":\"Not Found\"}").is_err());
    }
    /// Asks GitHub: cargo test real_repo -- --ignored
    #[test] #[ignore] fn real_repo() { let r = read("rust-lang/rust").unwrap(); assert!(r.stars > 50_000, "{r:?}"); }
}
