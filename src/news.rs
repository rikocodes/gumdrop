//! Headlines from a news feed: the one of a big broadcaster in your language, or any other you type. Only titles and links are read, and a click opens the site.
use crate::{board, words};
use windows::{core::*, Data::Xml::Dom::*};

pub const MOST: usize = 7;
/// A title and the address it leads to.
pub type Headline = (String, String);
/// In the order of the languages in words.rs.
const FEEDS: [&str; 4] = ["https://feeds.bbci.co.uk/news/world/rss.xml", "https://feeds.bbci.co.uk/zhongwen/simp/rss.xml", "https://www.ansa.it/sito/ansait_rss.xml", "https://www.francetvinfo.fr/titres.rss"];
pub fn feed(own: &str) -> String { if own.is_empty() { FEEDS[words::lang()].into() } else { own.into() } }
/// Who it is from: "bbci.co.uk" for "https://feeds.bbci.co.uk/news/rss.xml".
pub fn source(feed: &str) -> &str { let h = feed.split("://").nth(1).unwrap_or(feed).split('/').next().unwrap_or(feed); ["www.", "feeds.", "rss."].iter().find_map(|p| h.strip_prefix(p)).unwrap_or(h) }
pub fn read(feed: &str) -> Result<Vec<Headline>> { parse(&String::from_utf8_lossy(&board::fetch(feed)?)) }
/// RSS has an item with a link in it, Atom an entry with the link as an attribute.
fn parse(t: &str) -> Result<Vec<Headline>> {
    let d = XmlDocument::new()?;
    d.LoadXml(&t.trim_start_matches('\u{FEFF}').trim_start().into())?; // refuses a DTD, so a feed cannot make it read anything else
    let mut all = d.GetElementsByTagName(h!("item"))?;
    if all.Length()? == 0 { all = d.GetElementsByTagName(h!("entry"))?; }
    Ok(all.into_iter().filter_map(|n| {
        let e: XmlElement = n.cast().ok()?;
        let one = |k: &HSTRING| e.GetElementsByTagName(k).ok()?.Item(0).ok();
        let title = one(h!("title"))?.InnerText().ok()?.to_string().split_whitespace().collect::<Vec<_>>().join(" ");
        let link = one(h!("link"))?;
        let to = link.InnerText().ok().map(|s| s.to_string().trim().to_string()).filter(|s| !s.is_empty()).or_else(|| Some(link.cast::<XmlElement>().ok()?.GetAttribute(h!("href")).ok()?.to_string()))?;
        // Whatever stands here is opened on a click, so it has to be a page.
        (!title.is_empty() && (to.starts_with("https://") || to.starts_with("http://"))).then_some((title, to))
    }).take(MOST).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn both_kinds() {
        let rss = "\u{FEFF}<?xml version=\"1.0\"?><rss><channel><title>No</title><item><title><![CDATA[A & B]]></title><link>https://a/1</link></item><item><title>L&#x2019;eau\n monte</title><link> http://a/2 </link></item><item><title>Bad</title><link>file:///C:/x.exe</link></item></channel></rss>";
        assert_eq!(parse(rss).unwrap(), [("A & B".into(), "https://a/1".into()), ("L\u{2019}eau monte".into(), "http://a/2".to_string())]);
        assert_eq!(parse("<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><title>C</title><link href=\"https://a/3\"/></entry></feed>").unwrap(), [("C".into(), "https://a/3".to_string())]);
        assert!(parse("<html><p>").is_err() && parse("<!DOCTYPE a [<!ENTITY x SYSTEM \"file:///C:/Windows/win.ini\">]><a>&x;</a>").map_or(true, |v| v.is_empty()));
        assert_eq!((source(FEEDS[0]), source(FEEDS[3]), source("odd")), ("bbci.co.uk", "francetvinfo.fr", "odd"));
    }
    /// Asks the real feeds: cargo test every_feed -- --ignored
    #[test] #[ignore] fn every_feed() { for f in FEEDS { let v = read(f).unwrap(); println!("{} {:?}", source(f), v[0]); assert_eq!(v.len(), MOST, "{f}"); } }
}
