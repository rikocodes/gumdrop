//! Sound, brightness, network and radios. One thread that sleeps until Windows or a click wakes it.
use std::{collections::HashMap, mem::discriminant, sync::{mpsc::*, Arc, Mutex}};
use crate::{blue::{self, Blue, Paired}, mixer::{Mixer, Voice}, wifi::{Near, Network, News, Wlan}};
use windows::{core::*, Devices::Radios::*, Foundation::TypedEventHandler, Networking::Connectivity::*,
    Win32::{Devices::{Display::*, FunctionDiscovery::{PKEY_DeviceInterface_FriendlyName, PKEY_Device_DeviceDesc}}, Foundation::{PROPERTYKEY, *}, Graphics::Gdi::HMONITOR, Media::Audio::{Endpoints::*, *}, System::{Com::*, Power::*, SystemServices::{GUID_ENERGY_SAVER_BATTERY_THRESHOLD, GUID_ENERGY_SAVER_SUBGROUP}}, UI::WindowsAndMessaging::PostMessageW}};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Net { #[default] Off, Wired, Wifi }
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Status {
    /// 0 to 1, or None without a sound device.
    pub volume: Option<f32>, pub muted: bool,
    /// Whether every microphone is silent, or None without one, and whether the bar did that.
    pub mic: Option<bool>, pub hushed: bool,
    /// None when the PC has no such radio.
    pub wifi: Option<bool>, pub bluetooth: Option<bool>,
    pub net: Net, pub net_name: String,
    /// Per monitor, only for the ones that allow it.
    pub brightness: HashMap<isize, f32>,
    /// The battery level at which saving starts, or None on a desktop PC.
    pub saver: Option<u32>,
    /// Everything sound can come out of now, the apps that play and the networks seen when the list was last open.
    pub outputs: Vec<Output>, pub voices: Vec<Voice>, pub near: Near, pub paired: Paired,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Output { pub id: String, pub name: String, pub note: String, pub sign: &'static str, pub on: bool }
#[derive(Clone, PartialEq)] // no Debug: it can hold a password
pub enum Cmd { Sound, SoundDevice, Network, Radios, Volume(f32), Mute, Microphone(bool), Wifi, Bluetooth, ReadBrightness(isize), Brightness(isize, f32), Saver(u32),
    Output(String), Look(bool), Wlan(News), Join(Network, String), LookBlue(bool), Blue(blue::News), Connect(blue::Device, bool),
    /// The apps in the mixer: whether to look for them, and the level or silence of the one with this key.
    Voices(bool), Level(isize, f32), Quiet(isize, bool) }
pub type Shared = Arc<Mutex<Status>>;

/// `tell` hears about headphones that connect.
pub fn start(hub: HWND, msg: u32, tell: impl Fn(crate::notes::Note) + Clone + Send + Sync + 'static) -> (Sender<Cmd>, Shared) {
    let (tx, rx) = channel();
    let shared: Shared = Default::default();
    let (send, out, to) = (tx.clone(), shared.clone(), hub.0 as usize);
    std::thread::spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        run(rx, send, &out, tell, || unsafe { let _ = PostMessageW(Some(HWND(to as _)), msg, WPARAM(0), LPARAM(0)); });
    });
    (tx, shared)
}

fn run(rx: Receiver<Cmd>, tx: Sender<Cmd>, out: &Shared, tell: impl Fn(crate::notes::Note) + Clone + Send + Sync + 'static, changed: impl Fn()) {
    let mut s = Status::default();
    let devices: Option<IMMDeviceEnumerator> = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok() };
    let joined = move |id: String| {
        let tell = tell.clone();
        std::thread::spawn(move || { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } if let Some(n) = crate::phones::joined(&id) { tell(n) } });
    };
    // Windows keeps no reference of its own, so this must live as long as the thread. Freed early, the next sound device to come or go crashes the bar.
    let listener: IMMNotificationClient = Devices(tx.clone(), Box::new(joined)).into();
    if let Some(d) = &devices { unsafe { let _ = d.RegisterEndpointNotificationCallback(&listener); } }
    let heard: IAudioEndpointVolumeCallback = Heard(tx.clone()).into();
    let mut sound: Option<IAudioEndpointVolume> = None;
    let (mut mics, mut ours): (Vec<Mic>, Vec<String>) = (vec![], vec![]); // `ours` are the ones that the bar muted
    let (mut wlan, mut looking): (Option<Wlan>, bool) = (None, false);
    let (mut blue, mut looking_blue) = (Blue::new(tx.clone()), false);
    let mut mixer: Option<Mixer> = None; // only while its page is open
    let t = tx.clone();
    let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(move |_| { let _ = t.send(Cmd::Network); Ok(()) }));
    let radios: Vec<(RadioKind, Radio)> = (|| -> Result<_> {
        Radio::RequestAccessAsync()?.join()?;
        Ok(Radio::GetRadiosAsync()?.join()?.into_iter().filter_map(|r| Some((r.Kind().ok()?, r))).collect())
    })().unwrap_or_default();
    for (_, r) in &radios { let t = tx.clone(); let _ = r.StateChanged(&TypedEventHandler::new(move |_, _| { let _ = t.send(Cmd::Radios); Ok(()) })); }
    let radio = |k| radios.iter().find(|r| r.0 == k).map(|r| &r.1);
    let is_on = |k| radio(k).map(|r| r.State().is_ok_and(|s| s == RadioState::On));
    if radio(RadioKind::Bluetooth).is_some() { blue.look(); }
    for c in [Cmd::SoundDevice, Cmd::Network, Cmd::Radios] { let _ = tx.send(c); }

    loop {
        // Apps come and go, and change their own level. Once a second is enough for a page that is rarely open, and needs nothing from Windows that must be undone.
        let first = if mixer.is_some() { rx.recv_timeout(std::time::Duration::from_secs(1)) } else { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        if first == Err(RecvTimeoutError::Disconnected) { break }
        let batch: Vec<Cmd> = first.into_iter().chain(rx.try_iter()).collect();
        for (i, c) in batch.iter().enumerate() {
            // A dragged slider sends many values. Only the last one matters, and monitors are slow to obey.
            if matches!(c, Cmd::Volume(_) | Cmd::Brightness(..)) && batch[i + 1..].iter().any(|l| discriminant(l) == discriminant(c)) { continue }
            if matches!(c, Cmd::Level(k, _) if batch[i + 1..].iter().any(|l| matches!(l, Cmd::Level(n, _) if n == k))) { continue }
            match c.clone() {
                Cmd::SoundDevice => unsafe {
                    if let Some(v) = sound.take() { let _ = v.UnregisterControlChangeNotify(&heard); }
                    sound = devices.as_ref().and_then(|d| d.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()).and_then(|d| d.Activate(CLSCTX_ALL, None).ok());
                    if let Some(v) = &sound { let _ = v.RegisterControlChangeNotify(&heard); }
                    s.outputs = devices.as_ref().and_then(|d| outputs(d).ok()).unwrap_or_default();
                    for (_, m) in mics.drain(..) { let _ = m.UnregisterControlChangeNotify(&heard); }
                    mics = devices.as_ref().and_then(|d| microphones(d).ok()).unwrap_or_default();
                    for (_, m) in &mics { let _ = m.RegisterControlChangeNotify(&heard); }
                    // One that is plugged in while you are muted must not let you be heard.
                    if !ours.is_empty() { hush(&mics, &mut ours); }
                },
                Cmd::Output(id) => if let Some(d) = &devices { let _ = send_to(d, &id); },
                Cmd::Look(on) => {
                    looking = on;
                    if on { if wlan.is_none() { wlan = Wlan::open(tx.clone()); } if let Some(w) = &mut wlan { w.near.failed = None; w.scan(); } }
                }
                Cmd::Wlan(n) => if let Some(w) = &mut wlan { w.hear(n) },
                Cmd::Join(n, key) => if let Some(w) = &mut wlan { w.join(&n, &key) },
                Cmd::LookBlue(on) => { looking_blue = on; if on { blue.look(); } }
                Cmd::Blue(n) => blue.hear(n),
                Cmd::Connect(d, to) => blue.connect(d, to),
                Cmd::Volume(v) => if let Some(e) = &sound { unsafe { let _ = e.SetMasterVolumeLevelScalar(v.clamp(0., 1.), std::ptr::null()); let _ = e.SetMute(v <= 0., std::ptr::null()); } },
                Cmd::Mute => if let Some(e) = &sound { unsafe { let _ = e.SetMute(!e.GetMute().is_ok_and(|m| m.as_bool()), std::ptr::null()); } },
                Cmd::Microphone(true) => hush(&mics, &mut ours),
                Cmd::Microphone(false) => {
                    // One that you had muted elsewhere stays so, unless that is all there is.
                    let mine: Vec<_> = mics.iter().filter(|m| ours.contains(&m.0)).collect();
                    for (_, m) in if mine.is_empty() { mics.iter().collect() } else { mine } { unsafe { let _ = m.SetMute(false, std::ptr::null()); } }
                    ours.clear();
                }
                Cmd::Wifi | Cmd::Bluetooth => if let Some(r) = radio(if *c == Cmd::Wifi { RadioKind::WiFi } else { RadioKind::Bluetooth }) {
                    let to = if r.State().is_ok_and(|s| s == RadioState::On) { RadioState::Off } else { RadioState::On };
                    let _ = r.SetStateAsync(to).and_then(|a| a.join());
                },
                Cmd::ReadBrightness(m) => { match brightness(m, None) { Some(b) => s.brightness.insert(m, b), None => s.brightness.remove(&m) }; }
                Cmd::Brightness(m, v) => if let Some(b) = brightness(m, Some(v)) { s.brightness.insert(m, b); },
                Cmd::Network => { (s.net, s.net_name) = network(); }
                Cmd::Saver(v) => { saver(Some(v)); }
                Cmd::Radios => { if let Some(w) = wlan.as_mut().filter(|_| looking) { w.scan() } if looking_blue { blue.read() } }
                Cmd::Voices(on) => if on != mixer.is_some() { mixer = on.then(Mixer::default); },
                Cmd::Level(k, v) => if let Some(m) = &mixer { m.level(k, v) },
                Cmd::Quiet(k, on) => if let Some(m) = &mixer { m.mute(k, on) },
                Cmd::Sound => {}
            }
        }
        if let Some(w) = &mut wlan {
            if looking && batch.iter().any(|c| matches!(c, Cmd::Look(_) | Cmd::Wlan(_) | Cmd::Join(..) | Cmd::Network | Cmd::Radios)) { w.list(); }
            if s.near != w.near { s.near = w.near.clone(); }
        }
        if s.paired != blue.paired { s.paired = blue.paired.clone(); }
        if let (Some(m), Some(d)) = (&mut mixer, &devices) {
            // While a slider moves, the ones we have will do.
            if !batch.iter().any(|c| matches!(c, Cmd::Level(..) | Cmd::Quiet(..))) { m.read(d); }
            s.voices = m.voices();
        }
        s.volume = sound.as_ref().and_then(|e| unsafe { e.GetMasterVolumeLevelScalar().ok() });
        s.muted = sound.as_ref().is_some_and(|e| unsafe { e.GetMute().is_ok_and(|m| m.as_bool()) });
        s.mic = (!mics.is_empty()).then(|| mics.iter().all(|m| silent(&m.1)));
        if s.mic == Some(false) { ours.clear(); } // turned on again, here or elsewhere
        s.hushed = s.mic == Some(true) && !ours.is_empty();
        (s.wifi, s.bluetooth) = (is_on(RadioKind::WiFi), is_on(RadioKind::Bluetooth));
        s.saver = battery().and_then(|_| saver(None));
        if *out.lock().unwrap() != s { *out.lock().unwrap() = s.clone(); changed(); }
    }
}

type Mic = (String, IAudioEndpointVolume);
fn silent(m: &IAudioEndpointVolume) -> bool { unsafe { m.GetMute().is_ok_and(|m| m.as_bool()) } }
/// Every microphone, because an app can listen to another one than Windows does. Asking for their level does not open them.
fn microphones(all: &IMMDeviceEnumerator) -> Result<Vec<Mic>> {
    unsafe {
        let list = all.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        Ok((0..list.GetCount()?).filter_map(|i| { let d = list.Item(i).ok()?; Some((id(&d).ok()?, d.Activate(CLSCTX_ALL, None).ok()?)) }).collect())
    }
}
fn hush(mics: &[Mic], ours: &mut Vec<String>) {
    for (id, m) in mics.iter().filter(|m| !silent(&m.1)) { if unsafe { m.SetMute(true, std::ptr::null()) }.is_ok() { ours.push(id.clone()); } }
}
fn id(d: &IMMDevice) -> Result<String> { unsafe { let p = d.GetId()?; let s = p.to_string(); CoTaskMemFree(Some(p.0 as _)); Ok(s?) } }

/// The speakers, headphones and screens that can play now.
fn outputs(all: &IMMDeviceEnumerator) -> Result<Vec<Output>> {
    unsafe {
        let now = all.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| id(&d)).unwrap_or_default();
        let list = all.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        Ok((0..list.GetCount()?).filter_map(|i| (|| -> Result<Output> {
            let d = list.Item(i)?;
            let (id, s) = (id(&d)?, d.OpenPropertyStore(STGM_READ)?);
            let kind = s.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()).map(|k| EndpointFormFactor(k as i32));
            let sign = if [Some(Headphones), Some(Headset)].contains(&kind) { "\u{E7F6}" } else if kind == Some(DigitalAudioDisplayDevice) { "\u{E7F4}" } else { "\u{E7F5}" };
            Ok(Output { name: s.GetValue(&PKEY_Device_DeviceDesc)?.to_string(), note: s.GetValue(&PKEY_DeviceInterface_FriendlyName)?.to_string(), sign, on: id == now, id })
        })().ok()).collect())
    }
}
/// Makes a device the one sound comes out of. Calls follow it, unless they had a device of their own.
fn send_to(all: &IMMDeviceEnumerator, id: &str) -> Result<()> {
    unsafe {
        let now = |role| -> Result<String> { let p = all.GetDefaultAudioEndpoint(eRender, role)?.GetId()?; let s = p.to_string(); CoTaskMemFree(Some(p.0 as _)); Ok(s?) };
        let calls = now(eCommunications).ok() == now(eMultimedia).ok();
        let (p, id): (IPolicyConfig, _) = (CoCreateInstance(&GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9), None, CLSCTX_ALL)?, HSTRING::from(id));
        for role in [eConsole, eMultimedia].into_iter().chain(calls.then_some(eCommunications)) { p.set_default_endpoint(PCWSTR(id.as_ptr()), role).ok()?; }
        Ok(())
    }
}
// Windows has no public way to choose the output. This is what its own Settings page uses, and the same in every Windows since 7.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn a(&self) -> HRESULT; fn b(&self) -> HRESULT; fn c(&self) -> HRESULT; fn d(&self) -> HRESULT; fn e(&self) -> HRESULT;
    fn f(&self) -> HRESULT; fn g(&self) -> HRESULT; fn h(&self) -> HRESULT; fn i(&self) -> HRESULT; fn j(&self) -> HRESULT;
    fn set_default_endpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

fn network() -> (Net, String) {
    NetworkInformation::GetInternetConnectionProfile().and_then(|p| Ok((if p.IsWlanConnectionProfile()? { Net::Wifi } else { Net::Wired }, p.ProfileName()?.to_string()))).unwrap_or_default()
}

/// Reads or sets a monitor's own brightness over its cable. It is only ever called when the panel opens or a slider moves.
// shortcut: covers external monitors; laptop screens need the WMI brightness class, add it when there is a laptop to test on.
fn brightness(m: isize, set: Option<f32>) -> Option<f32> {
    unsafe {
        let h = HMONITOR(m as _);
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n).ok()?;
        let mut all = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(h, &mut all).ok()?;
        let (mut min, mut now, mut max) = (0, 0, 0);
        let p = all.first()?.hPhysicalMonitor;
        let mut r = (GetMonitorBrightness(p, &mut min, &mut now, &mut max) != 0 && max > min).then(|| (now.saturating_sub(min)) as f32 / (max - min) as f32);
        if let (Some(v), Some(_)) = (set, r) {
            if SetMonitorBrightness(p, min + ((max - min) as f32 * v.clamp(0., 1.)).round() as u32) != 0 { r = Some(v); }
        }
        let _ = DestroyPhysicalMonitors(&all);
        r
    }
}
/// Percent and whether it is plugged in, or None on a desktop PC.
pub fn battery() -> Option<(u8, bool)> {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p).ok()?; }
    (p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then_some((p.BatteryLifePercent, p.ACLineStatus == 1))
}

/// The seconds it still lasts, once Windows can tell.
pub fn lasts() -> Option<u64> { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p).ok()?; } (p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime as u64) }
/// Whether Windows is saving energy now.
pub fn saving() -> bool { let mut p = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut p).is_ok() && p.SystemStatusFlag == 1 } }

/// The battery level at which Windows starts saving, or a new one. 100 means always. It only matters while running on battery.
pub fn saver(set: Option<u32>) -> Option<u32> {
    let (group, key) = (Some(&GUID_ENERGY_SAVER_SUBGROUP as *const _), Some(&GUID_ENERGY_SAVER_BATTERY_THRESHOLD as *const _));
    unsafe {
        let mut plan = std::ptr::null_mut();
        PowerGetActiveScheme(None, &mut plan).ok().ok()?;
        if let Some(v) = set { PowerWriteDCValueIndex(None, plan, group, key, v); let _ = PowerSetActiveScheme(None, Some(plan)); }
        let mut v = 0;
        let r = PowerReadDCValueIndex(None, Some(plan), group, key, &mut v);
        let _ = LocalFree(Some(HLOCAL(plan as _)));
        (r == 0).then_some(v)
    }
}

#[implement(IAudioEndpointVolumeCallback)]
struct Heard(Sender<Cmd>);
impl IAudioEndpointVolumeCallback_Impl for Heard_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> { let _ = self.0.send(Cmd::Sound); Ok(()) }
}
#[implement(IMMNotificationClient)]
struct Devices(Sender<Cmd>, Box<dyn Fn(String) + Send + Sync>);
impl IMMNotificationClient_Impl for Devices_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, s: DEVICE_STATE) -> Result<()> { let _ = self.0.send(Cmd::SoundDevice); if s == DEVICE_STATE_ACTIVE { (self.1)(unsafe { id.to_string()? }); } Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> { let _ = self.0.send(Cmd::SoundDevice); Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Chooses the output that is already in use, so nothing is heard to change. cargo test choosing -- --ignored --nocapture
    #[test] #[ignore] fn choosing_an_output() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let d: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let before = outputs(&d).unwrap();
            for o in &before { println!("{:x} {} / {} {}", o.sign.chars().next().unwrap() as u32, o.name, o.note, if o.on { "(in use)" } else { "" }); }
            send_to(&d, &before.iter().find(|o| o.on).unwrap().id).unwrap();
            assert_eq!(before, outputs(&d).unwrap());
        }
    }
    /// Only reads. cargo test saver -- --ignored --nocapture
    #[test] #[ignore] fn saver_of_this_pc() { println!("battery: {:?}, saver starts at: {:?}", super::battery(), super::saver(None)); }
    /// Windows does not keep the listener for sound devices alive, so we must. cargo test listener -- --ignored
    #[test] #[ignore] fn sound_device_listener_stays_alive() {
        let ours = std::sync::Arc::new(());
        let seen = std::sync::Arc::downgrade(&ours);
        super::start(Default::default(), 0, move |_| { let _ = &ours; });
        std::thread::sleep(std::time::Duration::from_secs(3));
        assert!(seen.upgrade().is_some(), "freed, yet Windows still calls it");
    }
}
