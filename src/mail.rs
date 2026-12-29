//! Unread mail at Gmail, over IMAP and an app password. The mailbox is opened with EXAMINE, which cannot change anything, so what is looked at here stays unread.
use crate::accounts::Trouble;
use std::{sync::{mpsc, Mutex}, time::Duration};
use windows::{core::*, Networking::{HostName, Sockets::*}, Storage::Streams::*, Win32::Globalization::{MultiByteToWideChar, MULTI_BYTE_TO_WIDE_CHAR_FLAGS}};

/// The newest ones that are read. `link` opens the mail in the browser.
const NEW: usize = 6;
const MOST: usize = 4 << 20;
#[derive(Clone, Debug, PartialEq)]
pub struct Letter { pub from: String, pub subject: String, pub link: String }
/// What Google refused last. It is not tried again, because an address that keeps failing gets locked.
static BARRED: Mutex<String> = Mutex::new(String::new());

/// An address out of what was typed. It goes into a command, so only plain ones.
pub fn address(typed: &str) -> Option<String> {
    let s = typed.trim();
    let (name, host) = s.split_once('@')?;
    (s.len() <= 200 && !name.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"@.-_+".contains(&c)) && !host.contains('@')).then(|| s.to_string())
}
/// Google shows such a password as four groups of four letters.
pub fn password(t: &str) -> bool { let v: Vec<_> = t.split_whitespace().collect(); v.len() == 4 && v.iter().all(|g| g.len() == 4 && g.bytes().all(|c| c.is_ascii_lowercase())) }

struct Line { socket: StreamSocket, read: DataReader, write: DataWriter, n: u32 }
impl Line {
    fn new() -> Result<Self> {
        let socket = StreamSocket::new()?;
        socket.ConnectWithProtectionLevelAsync(&HostName::CreateHostName(h!("imap.gmail.com"))?, h!("993"), SocketProtectionLevel::Tls12)?.join()?;
        let (read, write) = (DataReader::CreateDataReader(&socket.InputStream()?)?, DataWriter::CreateDataWriter(&socket.OutputStream()?)?);
        read.SetInputStreamOptions(InputStreamOptions::Partial)?;
        Ok(Self { socket, read, write, n: 0 })
    }
    /// Everything up to the answer to this command, and whether that was OK.
    fn ask(&mut self, what: &str) -> Result<(Vec<u8>, String)> {
        self.n += 1;
        let tag = format!("a{} ", self.n);
        self.write.WriteBytes(format!("{tag}{what}\r\n").as_bytes())?;
        self.write.StoreAsync()?.join()?;
        let mut all = vec![];
        loop {
            let n = self.read.LoadAsync(16_384)?.join()?;
            if n == 0 || all.len() > MOST { return Err(Error::empty()) }
            let mut part = vec![0; n as usize];
            self.read.ReadBytes(&mut part)?;
            all.extend(part);
            if let Some(end) = lines(&all).into_iter().find_map(|(l, _)| l.strip_prefix(tag.as_str()).map(|s| s.to_string())) { return Ok((all, end)) }
        }
    }
}
/// The whole lines of an answer, each with the text that it announces by its length. Such a text is not read as lines, so no mail can pretend to be an answer.
fn lines(mut b: &[u8]) -> Vec<(String, &[u8])> {
    let mut v = vec![];
    while let Some(i) = b.windows(2).position(|w| w == b"\r\n") {
        let l = String::from_utf8_lossy(&b[..i]).into_owned();
        b = &b[i + 2..];
        let n = l.strip_suffix('}').and_then(|l| l.rsplit_once('{')).and_then(|l| l.1.parse::<usize>().ok()).unwrap_or(0);
        if n > b.len() { break }
        v.push((l, &b[..n]));
        b = &b[n..];
    }
    v
}
/// How many are unread in the inbox, and the newest of them.
pub fn unread(address: &str, password: &str) -> std::result::Result<(usize, Vec<Letter>), Trouble> {
    let (pass, off) = (password.split_whitespace().collect::<String>(), |_| Trouble::Offline);
    let who = format!("{address} {pass}");
    if *BARRED.lock().unwrap() == who { return Err(Trouble::Refused) }
    let mut l = Line::new().map_err(off)?;
    // A connection that hangs is cut, which ends whatever waits for it.
    let (done, wait) = mpsc::channel::<()>();
    let s = l.socket.clone();
    std::thread::spawn(move || { let _ = wait.recv_timeout(Duration::from_secs(40)); let _ = s.Close(); });
    let r = (|| {
        let (_, end) = l.ask(&format!("LOGIN \"{address}\" \"{pass}\"")).map_err(off)?;
        // It says NO as well when it has a bad day.
        if !end.starts_with("OK") { if end.contains("UNAVAILABLE") || end.contains("Too many") { return Err(Trouble::Offline) } *BARRED.lock().unwrap() = who; return Err(Trouble::Refused) }
        let mut ok = |what: &str| match l.ask(what) { Ok((all, end)) if end.starts_with("OK") => Ok(all), _ => Err(Trouble::Offline) };
        ok("EXAMINE INBOX")?;
        let all = found(&ok("SEARCH UNSEEN")?);
        let new: Vec<_> = all.iter().rev().take(NEW).map(|n| n.to_string()).collect();
        let v = if new.is_empty() { vec![] } else { letters(&ok(&format!("FETCH {} (X-GM-THRID BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])", new.join(",")))?) };
        let _ = ok("LOGOUT");
        Ok((all.len(), v))
    })();
    drop(done);
    r
}
fn found(b: &[u8]) -> Vec<u32> { let mut v: Vec<u32> = lines(b).iter().filter_map(|l| l.0.strip_prefix("* SEARCH")).flat_map(|l| l.split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<_>>()).collect(); v.sort(); v }
fn letters(b: &[u8]) -> Vec<Letter> {
    let mut v: Vec<(u32, Letter)> = lines(b).iter().filter(|l| l.0.contains(" FETCH ")).filter_map(|(l, head)| {
        let n = l.strip_prefix("* ")?.split(' ').next()?.parse().ok()?;
        let talk: u64 = l.split_once("X-GM-THRID ")?.1.split([' ', ')']).next()?.parse().ok()?;
        // A long line goes on in the next one, after a space.
        let head = String::from_utf8_lossy(head).replace("\r\n ", " ").replace("\r\n\t", " ");
        let get = |k: &str| head.lines().find_map(|l| l.get(..k.len()).filter(|s| s.eq_ignore_ascii_case(k)).map(|_| words(l[k.len()..].trim()))).unwrap_or_default();
        Some((n, Letter { from: name(&get("From:")), subject: get("Subject:"), link: format!("https://mail.google.com/mail/#inbox/{talk:x}") }))
    }).collect();
    v.sort_by_key(|l| std::cmp::Reverse(l.0));
    v.into_iter().map(|l| l.1).collect()
}
/// Who it is from: the name, or the address when there is none.
fn name(from: &str) -> String {
    let (n, a) = from.rsplit_once('<').unwrap_or(("", from));
    let n = n.trim().trim_matches('"').replace("\\\"", "\"");
    if n.is_empty() { a.trim_end_matches('>').trim().into() } else { n }
}
/// Mail writes letters beyond English as =?charset?B?...?= or =?charset?Q?...?=. The space between two of those is not a space.
fn words(mut s: &str) -> String {
    let mut out = String::new();
    let mut last = false;
    while let Some(i) = s.find("=?") {
        let mut p = s[i + 2..].splitn(4, '?');
        let (Some(set), Some(kind), Some(text), Some(rest)) = (p.next(), p.next(), p.next(), p.next()) else { break };
        let Some(rest) = rest.strip_prefix('=') else { out.push_str(&s[..i + 2]); s = &s[i + 2..]; last = false; continue };
        if !last || !s[..i].trim().is_empty() { out.push_str(&s[..i]); }
        out.push_str(&letters_of(set, &if kind.eq_ignore_ascii_case("b") { base64(text) } else { quoted(text) }));
        (s, last) = (rest, true);
    }
    out + s
}
fn quoted(t: &str) -> Vec<u8> {
    let (b, mut v, mut i) = (t.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) { (b'=', Some(c)) => { v.push(c); i += 2 } (b'_', _) => v.push(b' '), (c, _) => v.push(c) }
        i += 1;
    }
    v
}
fn base64(t: &str) -> Vec<u8> {
    let (mut v, mut bits, mut n) = (vec![], 0u32, 0);
    for c in t.bytes() {
        let k = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        (bits, n) = (bits << 6 | k as u32, n + 6);
        if n >= 8 { n -= 8; v.push((bits >> n) as u8); }
    }
    v
}
fn letters_of(set: &str, b: &[u8]) -> String {
    let set = set.to_ascii_lowercase();
    let page = match set.as_str() { "gb2312" | "gbk" | "gb18030" => 936, "big5" => 950, "iso-2022-jp" => 50220, "shift_jis" => 932, "euc-kr" | "ks_c_5601-1987" => 949, "koi8-r" => 20866, s => match (s.strip_prefix("iso-8859-"), s.strip_prefix("windows-")) { (Some(n), _) => 28590 + n.parse().unwrap_or(1), (_, Some(n)) => n.parse().unwrap_or(1252), _ => return String::from_utf8_lossy(b).into_owned() } };
    let mut w = vec![0u16; b.len() * 2];
    let n = unsafe { MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w)) };
    if n > 0 { String::from_utf16_lossy(&w[..n as usize]) } else { String::from_utf8_lossy(b).into_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn mail() {
        assert_eq!([" me.too+x@gmail.com ", "me", "me@gmail", "a\"b@gmail.com", "a b@gmail.com", "a@b@c.com", "@gmail.com"].map(address), [Some("me.too+x@gmail.com".into()), None, None, None, None, None, None]);
        assert!(password("abcd efgh ijkl mnop") && password("abcd\u{A0}efgh\u{A0}ijkl\u{A0}mnop") && !password("abcdefghijklmnop") && !password("this is not one"));
        assert_eq!(["=?UTF-8?B?Q2lhbyDwn5GL?= =?utf-8?q?_a=C3=A8?= x", "=?ISO-8859-1?Q?Caf=E9?=", "=?gb2312?B?xOO6ww==?=", "plain =? odd", "=?utf-8?q?open"].map(words), ["Ciao \u{1F44B} a\u{E8} x", "Caf\u{E9}", "\u{4F60}\u{597D}", "plain =? odd", "=?utf-8?q?open"]);
        assert_eq!(["\"Doe, Jane\" <j@x.com>", "<j@x.com>", "j@x.com"].map(name), ["Doe, Jane", "j@x.com", "j@x.com"]);
        assert_eq!(found(b"* SEARCH 9 2 14\r\na3 OK SEARCH completed\r\n"), [2, 9, 14]);
        assert!(found(b"* SEARCH\r\na3 OK\r\n").is_empty());
        // A subject that looks like the end of the answer is only a subject.
        let (one, two) = ("From: \"A\" <a@x.com>\r\nSubject: long\r\n one\r\n\r\n", "Subject: x\r\na4 NO mean\r\nFrom: b@x.com\r\n\r\n");
        let all = format!("* 2 FETCH (X-GM-THRID 1266894439832287888 BODY[HEADER.FIELDS (FROM SUBJECT)] {{{}}}\r\n{one})\r\n* 9 FETCH (X-GM-THRID 255 BODY[HEADER.FIELDS (FROM SUBJECT)] {{{}}}\r\n{two})\r\na4 OK Success\r\n", one.len(), two.len());
        let l = |f: &str, s: &str, k: &str| Letter { from: f.into(), subject: s.into(), link: format!("https://mail.google.com/mail/#inbox/{k}") };
        assert_eq!(letters(all.as_bytes()), [l("b@x.com", "x", "ff"), l("A", "long one", "1194e6f4ea2ea290")].map(|x| if x.from == "A" { Letter { link: format!("https://mail.google.com/mail/#inbox/{:x}", 1266894439832287888u64), ..x } } else { x }));
        assert_eq!(lines(all.as_bytes()).iter().filter(|l| l.0.starts_with("a4 ")).count(), 1);
        assert!(lines(&all.as_bytes()[..90]).is_empty(), "half an answer has no lines yet");
    }
}
