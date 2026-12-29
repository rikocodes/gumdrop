//! The Bluetooth devices paired with this PC, and connecting the ones that play sound. Windows is only asked while the list is on screen.
use crate::{airpods, phones, status::Cmd};
use std::{sync::mpsc::Sender, time::Duration};
use windows::{core::*, Devices::Enumeration::*, Foundation::{IPropertyValue, TypedEventHandler}, Win32::{Media::{Audio::*, KernelStreaming::*}, System::Com::*}};

/// `sound` marks the ones Windows can connect on request. Mice, keyboards and phones connect by themselves.
#[derive(Clone, PartialEq, Debug)]
pub struct Device { pub id: String, pub name: String, pub sign: &'static str, pub on: bool, pub sound: bool, pub battery: Option<u8>, pub thing: GUID,
    /// Each side and the case, for the few that tell.
    pub each: airpods::Each }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Paired { pub all: Vec<Device>, pub known: bool, /// The device that is changing, and whether it should end up connected.
    pub busy: Option<(String, bool)>, pub failed: Option<String> }
#[derive(Clone, PartialEq)]
pub enum News { Changed, Found(Vec<Device>), Late(u32) }

const PROTOCOLS: &str = "(System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" OR System.Devices.Aep.ProtocolId:=\"{bb7bb05e-5972-42b5-94fc-76eaa7084d49}\") AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True";
const CONNECTED: &str = "System.Devices.Aep.IsConnected";
const THING: &str = "System.Devices.Aep.ContainerId";
const CATEGORY: &str = "System.Devices.Aep.Category";
fn wanted() -> windows_collections::IIterable<HSTRING> { [CONNECTED, THING, CATEGORY].map(HSTRING::from).to_vec().into() }

pub struct Blue { tell: Sender<Cmd>, watcher: Option<DeviceWatcher>, reading: bool, again: bool, tries: u32, pub paired: Paired }
impl Blue {
    pub fn new(tell: Sender<Cmd>) -> Self { Self { tell, watcher: None, reading: false, again: false, tries: 0, paired: Default::default() } }
    /// Reads the devices, and from then on hears when one comes or goes.
    pub fn look(&mut self) {
        self.paired.failed = None;
        if self.watcher.is_none() { self.watcher = self.watch().ok(); }
        self.read();
    }
    fn watch(&self) -> Result<DeviceWatcher> {
        let w = DeviceInformation::CreateWatcherWithKindAqsFilterAndAdditionalProperties(&HSTRING::from(PROTOCOLS), &wanted(), DeviceInformationKind::AssociationEndpoint)?;
        let t = [0; 3].map(|_| self.tell.clone());
        let [a, b, c] = t;
        w.Added(&TypedEventHandler::new(move |_, _| { let _ = a.send(Cmd::Blue(News::Changed)); Ok(()) }))?;
        // Signal strength and the like come here too, and are nothing to wake up for.
        w.Updated(&TypedEventHandler::new(move |_, u: Ref<DeviceInformationUpdate>| { if u.ok()?.Properties()?.HasKey(&HSTRING::from(CONNECTED))? { let _ = b.send(Cmd::Blue(News::Changed)); } Ok(()) }))?;
        w.Removed(&TypedEventHandler::new(move |_, _| { let _ = c.send(Cmd::Blue(News::Changed)); Ok(()) }))?;
        w.Start()?;
        Ok(w)
    }
    /// Asking takes a moment, so it has a thread of its own. News that comes meanwhile leads to one more look.
    pub fn read(&mut self) {
        if self.reading { self.again = true; return }
        self.reading = true;
        let t = self.tell.clone();
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let (all, ask) = paired().unwrap_or_default();
            let _ = t.send(Cmd::Blue(News::Found(all)));
            for m in &ask { airpods::hear(*m); }
            if !ask.is_empty() { let _ = t.send(Cmd::Blue(News::Changed)); }
        });
    }
    pub fn hear(&mut self, n: News) {
        match n {
            News::Changed => if self.watcher.is_some() { self.read() },
            News::Found(all) => {
                self.paired.all = all;
                self.paired.known = true;
                if let Some((id, to)) = &self.paired.busy { if self.paired.all.iter().any(|d| d.id == *id && d.on == *to) { self.paired.busy = None; } }
                self.reading = false;
                if std::mem::take(&mut self.again) { self.read(); }
            }
            News::Late(n) => if n == self.tries { if let Some((id, _)) = self.paired.busy.take() { self.paired.failed = Some(id); } },
        }
    }
    pub fn connect(&mut self, d: Device, to: bool) {
        self.tries += 1;
        self.paired.failed = None;
        self.paired.busy = Some((d.id, to));
        let (t, n) = (self.tell.clone(), self.tries);
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            // Windows says yes at once and connects afterwards, so only time tells that it did not work.
            if ask(d.thing, to).is_ok_and(|n| n > 0) { std::thread::sleep(Duration::from_secs(5)); let _ = t.send(Cmd::Blue(News::Changed)); std::thread::sleep(Duration::from_secs(10)); }
            let _ = t.send(Cmd::Blue(News::Late(n)));
        });
    }
}
/// Every sound device, plugged in or not, with the physical thing it belongs to.
fn sounds(all: &IMMDeviceEnumerator) -> Result<Vec<(IMMDevice, GUID)>> {
    unsafe { let c = all.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATEMASK_ALL))?; Ok((0..c.GetCount()?).filter_map(|i| { let d = c.Item(i).ok()?; let g = phones::thing(&d).ok()?; Some((d, g)) }).collect()) }
}
/// All of them, and the connected models that are to be listened to.
fn paired() -> Result<(Vec<Device>, Vec<u16>)> {
    let found = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(&HSTRING::from(PROTOCOLS), &wanted(), DeviceInformationKind::AssociationEndpoint)?.join()?;
    let sounds = sounds(&unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?).unwrap_or_default();
    let parts = phones::parts();
    let (mut v, mut ask): (Vec<Device>, Vec<u16>) = (vec![], vec![]);
    for d in found {
        let p = d.Properties()?;
        let get = |k: &str| p.Lookup(&HSTRING::from(k)).and_then(|v| v.cast::<IPropertyValue>());
        let on = get(CONNECTED).and_then(|v| v.GetBoolean()).unwrap_or(false);
        let thing = get(THING).and_then(|v| v.GetGuid()).unwrap_or_default();
        // Some devices have two radios and come up twice.
        if let Some(o) = v.iter_mut().find(|o| o.thing == thing && thing != GUID::zeroed()) { o.on |= on; continue }
        let mut kinds = Array::<HSTRING>::new();
        let _ = get(CATEGORY).and_then(|v| v.GetStringArray(&mut kinds));
        let sound = sounds.iter().any(|s| s.1 == thing);
        let kinds = kinds.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(" ");
        let mut each = [None; 3];
        if let Some(m) = parts.iter().filter(|p| p.0 == thing && on && sound).find_map(|p| p.2) { let (e, old) = airpods::known(m); each = e; if old { ask.push(m); } }
        let battery = parts.iter().filter(|p| p.0 == thing).find_map(|p| p.1).or(each[0].into_iter().chain(each[1]).min());
        v.push(Device { id: d.Id()?.to_string(), name: d.Name()?.to_string(), sign: sign(&kinds, sound), on, sound, battery, thing, each });
    }
    v.retain(|d| !d.name.trim().is_empty());
    v.sort_by_key(|d| (!d.on, d.name.to_lowercase()));
    Ok((v, ask))
}
/// What to say when a device came or went, with its sign. Mice and keyboards do that all day to save their battery.
/// Headphones that come are announced with their battery, in phones.rs.
pub fn news<'a>(old: &Paired, new: &'a Paired) -> Option<&'a Device> {
    if !old.known { return None }
    new.all.iter().filter(|d| !["\u{E962}", "\u{E92E}"].contains(&d.sign) && !(d.on && d.sound)).find(|d| old.all.iter().any(|o| o.id == d.id && o.on != d.on))
}
impl Device {
    /// Its name and how it is, for the pill.
    pub fn says(&self) -> String { format!("{}  \u{2022}  {}", self.name, match self.battery { _ if !self.on => crate::words::t("disconnected").into(), Some(b) => crate::words::f("{}% battery", &[&b]), None => crate::words::t("connected").to_string() }) }
}
impl Paired {
    /// The connected ones that tell how full they are, the emptiest first.
    pub fn charged(&self) -> Vec<&Device> { let mut v: Vec<_> = self.all.iter().filter(|d| d.on && d.battery.is_some()).collect(); v.sort_by_key(|d| d.battery); v }
}
fn sign(kinds: &str, sound: bool) -> &'static str {
    [("Speaker", "\u{E7F5}"), ("Head", "\u{E7F6}"), ("Mouse", "\u{E962}"), ("Keyboard", "\u{E92E}"), ("Game", "\u{E7FC}"), ("Phone", "\u{E8EA}")].iter().find(|k| kinds.contains(k.0)).map_or(if sound { "\u{E7F6}" } else { "\u{E702}" }, |k| k.1)
}
/// Asks the sound driver of a Bluetooth device to connect or disconnect. Says how many of its parts took the request.
fn ask(thing: GUID, to: bool) -> Result<usize> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let what = if to { KSPROPERTY_ONESHOT_RECONNECT } else { KSPROPERTY_ONESHOT_DISCONNECT };
        let p = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: KSPROPSETID_BtAudio, Id: what.0 as u32, Flags: KSPROPERTY_TYPE_GET } } };
        Ok(sounds(&all)?.iter().filter(|s| s.1 == thing).filter(|(d, _)| (|| -> Result<()> {
            let id = d.Activate::<IDeviceTopology>(CLSCTX_ALL, None)?.GetConnector(0)?.GetDeviceIdConnectedTo()?;
            let driver = all.GetDevice(PCWSTR(id.0));
            CoTaskMemFree(Some(id.0 as _));
            let mut n = 0;
            driver?.Activate::<IKsControl>(CLSCTX_ALL, None)?.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n)
        })().is_ok()).count())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn fake(name: &str, sign: &'static str, on: bool, sound: bool, battery: Option<u8>) -> Device { Device { id: name.into(), name: name.into(), sign, on, sound, battery, thing: GUID::zeroed(), each: [None; 3] } }
    #[test] fn a_request_ends_when_it_worked_or_took_too_long() {
        let mut b = Blue::new(std::sync::mpsc::channel().0);
        let d = |on| vec![fake("a", "", on, true, None)];
        b.tries = 2; b.paired.busy = Some(("a".into(), true));
        b.hear(News::Found(d(false))); b.hear(News::Late(1)); // an older request
        assert!(b.paired.busy.is_some());
        b.hear(News::Found(d(true))); b.hear(News::Late(2));
        assert_eq!((b.paired.busy.clone(), b.paired.failed.clone()), (None, None));
        b.paired.busy = Some(("a".into(), false)); b.hear(News::Late(2));
        assert_eq!((b.paired.busy, b.paired.failed), (None, Some("a".into())));
    }
    #[test] fn signs() { assert_eq!((sign("Audio.Headphone", true), sign("Input.Mouse", false), sign("", true), sign("", false)), ("\u{E7F6}", "\u{E962}", "\u{E7F6}", "\u{E702}")); }
    #[test] fn the_emptiest_first() {
        let p = Paired { all: vec![fake("Buds", "", true, true, Some(80)), fake("Off", "", false, false, Some(5)), fake("Mouse", "", true, false, Some(15)), fake("Pad", "", true, false, None)], known: true, ..Default::default() };
        assert_eq!(p.charged().iter().map(|d| d.says()).collect::<Vec<_>>(), ["Mouse  \u{2022}  15% battery", "Buds  \u{2022}  80% battery"]);
    }
    #[test] fn comes_and_goes() {
        let d = |id: &str, sign, on, sound| fake(id, sign, on, sound, None);
        let p = |all: Vec<Device>| Paired { all, known: true, ..Default::default() };
        let (pad, off) = (p(vec![d("Pad", "\u{E7FC}", true, false)]), p(vec![d("Pad", "\u{E7FC}", false, false)]));
        let news = |a: &Paired, b: &Paired| news(a, b).map(Device::says);
        assert_eq!((news(&off, &pad), news(&pad, &off)), (Some("Pad  \u{2022}  connected".into()), Some("Pad  \u{2022}  disconnected".into())));
        assert_eq!((news(&Paired::default(), &pad), news(&pad, &pad), news(&p(vec![]), &pad)), (None, None, None));
        let two = |on| p(vec![d("Mouse", "\u{E962}", on, false), d("Buds", "\u{E7F6}", on, true)]);
        assert_eq!((news(&two(false), &two(true)), news(&two(true), &two(false))), (None, Some("Buds  \u{2022}  disconnected".into())));
    }
    /// Only reads, and prints no names: cargo test paired_here -- --ignored --nocapture
    #[test] #[ignore] fn paired_here() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let v = paired().unwrap().0;
        println!("{} paired, read in {:?}", v.len(), t.elapsed());
        for d in &v { println!("name {} letters, sign {:x}, connected {}, sound {}, battery {:?}", d.name.len(), d.sign.chars().next().unwrap() as u32, d.on, d.sound, d.battery); }
        let (tx, rx) = std::sync::mpsc::channel();
        let mut b = Blue::new(tx);
        b.look();
        println!("watching: {}", b.watcher.is_some());
        while let Ok(Cmd::Blue(n)) = rx.recv_timeout(Duration::from_secs(3)) { b.hear(n); }
        assert_eq!(v.len(), b.paired.all.len());
    }
}
