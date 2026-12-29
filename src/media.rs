//! What is playing, from any app that tells Windows, plus synced lyrics from LRCLIB.
//! Runs on its own thread and only wakes for events, never on a timer.
use crate::image::{self, Image};
use std::{sync::{mpsc::*, Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Data::Json::JsonObject, Foundation::{TypedEventHandler, Uri}, Media::Control::*, Web::Http::HttpClient,
    Win32::{Foundation::*, System::{Com::*, SystemInformation::GetSystemTimeAsFileTime, WinRT::CreateStreamOverRandomAccessStream}, UI::WindowsAndMessaging::PostMessageW}};
type Manager = GlobalSystemMediaTransportControlsSessionManager;
type Session = GlobalSystemMediaTransportControlsSession;
type Status = GlobalSystemMediaTransportControlsSessionPlaybackStatus;

pub use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
pub type Lyrics = Vec<(u32, String)>;
#[derive(Clone)]
pub struct Track {
    pub title: String, pub artist: String, pub playing: bool, pub length: u32,
    pub cover: Option<Arc<Image>>, pub lyrics: Arc<Lyrics>,
    /// The app it comes from, by the id it gives Windows.
    pub app: String,
    /// What the player lets others change. Nothing for shuffle and repeat when it does not.
    pub seeks: bool, pub shuffle: Option<bool>, pub repeat: Option<Repeat>,
    /// Position in ms at a moment, when the player reports one.
    at: Option<(u32, Instant)>,
}
impl Track {
    pub fn position(&self) -> Option<u32> {
        self.at.map(|(ms, t)| if self.playing { ms + t.elapsed().as_millis() as u32 } else { ms })
    }
    pub fn jump(&mut self, ms: u32) { self.at = Some((ms, Instant::now())); }
    /// The line being sung, and how long until the next one.
    pub fn line(&self) -> (Option<&str>, Option<u32>) {
        let Some(now) = self.position() else { return (None, None) };
        let n = self.lyrics.partition_point(|l| l.0 <= now);
        (n.checked_sub(1).map(|i| self.lyrics[i].1.as_str()).filter(|s| !s.is_empty()), self.lyrics.get(n).map(|l| l.0 - now))
    }
}

pub enum Cmd { Session, Song, State, Lyrics(String, Lyrics), Toggle, Next, Previous, Seek(u32), Shuffle, Repeat }
pub type Shared = Arc<Mutex<Option<Track>>>;

/// Posts `msg` to `notify` whenever the shared track changes.
pub fn start(notify: HWND, msg: u32) -> (Sender<Cmd>, Shared) {
    let (tx, rx) = channel();
    let shared: Shared = Default::default();
    let (out, send, to) = (shared.clone(), tx.clone(), notify.0 as usize);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        if let Err(e) = run(rx, send, &out, || unsafe { let _ = PostMessageW(Some(HWND(to as _)), msg, WPARAM(0), LPARAM(0)); }) { eprintln!("media: {e}"); }
    });
    (tx, shared)
}

fn run(rx: Receiver<Cmd>, tx: Sender<Cmd>, out: &Shared, changed: impl Fn()) -> Result<()> {
    let mgr = Manager::RequestAsync()?.join()?;
    let s = tx.clone();
    mgr.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { let _ = s.send(Cmd::Session); Ok(()) }))?;
    let mut cur: Option<(Session, [i64; 3])> = None;
    let mut track: Option<Track> = None;
    let _ = tx.send(Cmd::Session);
    while let Ok(cmd) = rx.recv() {
        if let Cmd::Session = cmd {
            if let Some((s, t)) = cur.take() {
                let _ = s.RemoveMediaPropertiesChanged(t[0]);
                let _ = s.RemovePlaybackInfoChanged(t[1]);
                let _ = s.RemoveTimelinePropertiesChanged(t[2]);
            }
            if let Ok(s) = mgr.GetCurrentSession() {
                let (a, b, c) = (tx.clone(), tx.clone(), tx.clone());
                let t = [s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Cmd::Song); Ok(()) }))?,
                    s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Cmd::State); Ok(()) }))?,
                    s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = c.send(Cmd::State); Ok(()) }))?];
                cur = Some((s, t));
            }
        }
        let Some((s, _)) = &cur else { track = None; *out.lock().unwrap() = None; changed(); continue };
        match cmd {
            // The player answers with its own change event.
            Cmd::Toggle => { let _ = s.TryTogglePlayPauseAsync(); continue }
            Cmd::Next => { let _ = s.TrySkipNextAsync(); continue }
            Cmd::Previous => { let _ = s.TrySkipPreviousAsync(); continue }
            Cmd::Shuffle => { if let Some(on) = track.as_ref().and_then(|t| t.shuffle) { let _ = s.TryChangeShuffleActiveAsync(!on); } continue }
            Cmd::Repeat => { if let Some(r) = track.as_ref().and_then(|t| t.repeat) { let _ = s.TryChangeAutoRepeatModeAsync(after(r)); } continue }
            // Some players tell their new position late. When this one refuses, the old position is shown again.
            Cmd::Seek(ms) => { let went = s.TryChangePlaybackPositionAsync(ms as i64 * 10_000).and_then(|o| o.join()).unwrap_or(false); if let (true, Some(t)) = (went, &mut track) { t.jump(ms) } }
            Cmd::Lyrics(key, l) => match &mut track { Some(t) if song_key(t) == key => t.lyrics = Arc::new(l), _ => continue },
            Cmd::Session | Cmd::Song => {
                let new = song(s).ok();
                let same = matches!((&track, &new), (Some(a), Some(b)) if song_key(a) == song_key(b));
                let lyrics = track.take().filter(|_| same).map(|t| t.lyrics);
                track = new;
                if let Some(t) = &mut track {
                    timing(s, t);
                    match lyrics { Some(l) => t.lyrics = l, None if !t.artist.is_empty() => fetch(t, tx.clone()), None => {} }
                }
            }
            Cmd::State => if let Some(t) = &mut track { timing(s, t) },
        }
        *out.lock().unwrap() = track.clone();
        changed();
    }
    Ok(())
}
/// Off, everything, this song, and off again.
fn after(r: Repeat) -> Repeat { match r { Repeat::None => Repeat::List, Repeat::List => Repeat::Track, _ => Repeat::None } }
fn song_key(t: &Track) -> String { format!("{}\n{}", t.artist, t.title) }

fn song(s: &Session) -> Result<Track> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = p.Title()?.to_string();
    if title.is_empty() { return Err(E_FAIL.into()) }
    let cover = (|| -> Result<Image> {
        let stream = p.Thumbnail()?.OpenReadAsync()?.join()?;
        image::from_stream(&unsafe { CreateStreamOverRandomAccessStream::<_, IStream>(&stream)? }, 160)
    })();
    let app = s.SourceAppUserModelId().map_or(String::new(), |a| a.to_string());
    Ok(Track { app, title, artist: p.Artist()?.to_string(), playing: false, length: 0, seeks: false, shuffle: None, repeat: None, cover: cover.ok().map(Arc::new), lyrics: Default::default(), at: None })
}
fn timing(s: &Session, t: &mut Track) {
    let info = s.GetPlaybackInfo();
    t.playing = info.as_ref().is_ok_and(|p| p.PlaybackStatus().is_ok_and(|p| p == Status::Playing));
    let can = info.as_ref().ok().and_then(|p| p.Controls().ok());
    let (can, info) = (can.as_ref(), info.as_ref().ok());
    t.seeks = can.is_some_and(|c| c.IsPlaybackPositionEnabled().unwrap_or(false));
    t.shuffle = can.filter(|c| c.IsShuffleEnabled().unwrap_or(false)).map(|_| info.and_then(|p| p.IsShuffleActive().ok()?.Value().ok()).unwrap_or(false));
    t.repeat = can.filter(|c| c.IsRepeatEnabled().unwrap_or(false)).map(|_| info.and_then(|p| p.AutoRepeatMode().ok()?.Value().ok()).unwrap_or(Repeat::None));
    let Ok(l) = s.GetTimelineProperties() else { return };
    let ms = |d: Result<windows::Foundation::TimeSpan>| d.map_or(0, |d| (d.Duration / 10_000).max(0) as u32);
    t.length = ms(l.EndTime());
    let stamp = l.LastUpdatedTime().map_or(0, |d| d.UniversalTime);
    let f = unsafe { GetSystemTimeAsFileTime() };
    let age = (((f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64) - stamp) / 10_000;
    // Players that never report a position leave the stamp at year 1601.
    t.at = (t.length > 0 && age < 86_400_000).then(|| {
        let age = if t.playing { age.max(0) as u64 } else { 0 };
        (ms(l.Position()) + age as u32, Instant::now())
    });
}

fn fetch(t: &Track, tx: Sender<Cmd>) {
    let (key, artist, title, secs) = (song_key(t), t.artist.clone(), t.title.clone(), t.length / 1000);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let got = (|| -> Result<Lyrics> {
            let e = |s: &str| Uri::EscapeComponent(&HSTRING::from(s));
            let mut url = format!("https://lrclib.net/api/get?artist_name={}&track_name={}", e(&artist)?, e(&title)?);
            if secs > 0 { url += &format!("&duration={secs}"); }
            let body = HttpClient::new()?.GetStringAsync(&Uri::CreateUri(&HSTRING::from(url))?)?.join()?;
            Ok(parse(&JsonObject::Parse(&body)?.GetNamedString(h!("syncedLyrics"))?.to_string()))
        })();
        // No lyrics is normal, so an error here only means the title keeps showing.
        if let Ok(l) = got { let _ = tx.send(Cmd::Lyrics(key, l)); }
    });
}
/// Reads lines such as "[01:02.50] words".
fn parse(s: &str) -> Lyrics {
    s.lines().filter_map(|l| {
        let (stamp, words) = l.strip_prefix('[')?.split_once(']')?;
        let (m, sec) = stamp.split_once(':')?;
        let ms = Duration::from_secs(m.parse::<u64>().ok()? * 60) + Duration::try_from_secs_f32(sec.parse().ok()?).ok()?;
        Some((ms.as_millis() as u32, words.trim().to_string()))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lyrics() {
        let l = parse("[ar:Someone]\n[00:10.00] one\n[01:02.50] two\nnoise\n[01:05.00]");
        assert_eq!(l, vec![(10_000, "one".into()), (62_500, "two".into()), (65_000, "".into())]);
        let mut t = Track { app: "".into(), title: "".into(), artist: "".into(), playing: false, length: 1, seeks: false, shuffle: None, repeat: None, cover: None, lyrics: Arc::new(l), at: Some((5_000, Instant::now())) };
        assert_eq!(t.line(), (None, Some(5_000)));
        t.at = Some((62_500, Instant::now()));
        assert_eq!(t.line(), (Some("two"), Some(2_500)));
        t.at = Some((70_000, Instant::now()));
        assert_eq!(t.line(), (None, None));
        t.jump(10_500);
        assert_eq!(t.line(), (Some("one"), Some(52_000)));
    }
    #[test] fn repeat() { assert_eq!([Repeat::None, Repeat::List, Repeat::Track].map(after), [Repeat::List, Repeat::Track, Repeat::None]); }
}
