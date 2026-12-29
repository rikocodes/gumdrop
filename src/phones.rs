//! Says which Bluetooth headphones just connected, and how full their battery is.
use crate::words::{f, t};
use crate::notes::Note;
use std::{sync::Mutex, time::{Duration, Instant}};
use windows::{core::*, Win32::{Devices::{DeviceAndDriverInstallation::*, FunctionDiscovery::*, Properties::*}, Foundation::*, Media::Audio::*, System::Com::*}};

// Windows has no public name for this one. Its own Settings page reads the same value.
const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };

fn property<const N: usize>(node: u32, key: &DEVPROPKEY) -> Option<[u8; N]> {
    let (mut kind, mut b, mut n) = (DEVPROPTYPE(0), [0u8; N], N as u32);
    let r = unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(b.as_mut_ptr()), &mut n, 0) };
    (r == CR_SUCCESS && n as usize == N).then_some(b)
}
/// The model in the address of something Apple made: "BTHENUM\{...}_VID&0001004c_PID&200e\...".
fn apple(id: &str) -> Option<u16> { let id = id.to_ascii_uppercase(); u16::from_str_radix(id.split_once("VID&0001004C_PID&")?.1.get(..4)?, 16).ok() }
/// Every Bluetooth part Windows knows: the device it belongs to, its battery in percent, and the model if Apple made it.
pub fn parts() -> Vec<(GUID, Option<u8>, Option<u16>)> {
    let mut v = vec![];
    for kind in [w!("BTHENUM"), w!("BTHLE"), w!("BTHLEDevice"), w!("BTHHFENUM")] {
        unsafe {
            let mut n = 0;
            if CM_Get_Device_ID_List_SizeW(&mut n, kind, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS || n == 0 { continue }
            let mut b = vec![0u16; n as usize];
            if CM_Get_Device_ID_ListW(kind, &mut b, CM_GETIDLIST_FILTER_ENUMERATOR) != CR_SUCCESS { continue }
            for id in b.split(|c| *c == 0).filter(|s| !s.is_empty()) {
                let model = apple(&String::from_utf16_lossy(id));
                let id: Vec<u16> = id.iter().copied().chain([0]).collect();
                let mut node = 0;
                if CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS { continue }
                if let Some(g) = property::<16>(node, &DEVPKEY_Device_ContainerId) { v.push((std::mem::transmute::<[u8; 16], GUID>(g), property::<1>(node, &BATTERY).map(|b| b[0]), model)); }
            }
        }
    }
    v
}
/// Which physical thing a sound device is part of.
pub fn thing(d: &IMMDevice) -> Result<GUID> {
    unsafe {
        let mut v = d.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_ContainerId)?;
        let p = v.Anonymous.Anonymous.Anonymous.puuid;
        let g = if v.vt() == windows::Win32::System::Variant::VT_CLSID && !p.is_null() { Some(*p) } else { None };
        let _ = StructuredStorage::PropVariantClear(&mut v);
        g.ok_or(E_FAIL.into())
    }
}
/// The name of a sound device, which physical thing it is part of, and its sign.
fn device(id: &str) -> Result<(String, GUID, &'static str)> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let d = all.GetDevice(&HSTRING::from(id))?;
        if d.cast::<IMMEndpoint>()?.GetDataFlow()? != eRender { return Err(E_FAIL.into()) }
        let s = d.OpenPropertyStore(STGM_READ)?;
        let speaker = s.GetValue(&PKEY_AudioEndpoint_FormFactor).ok().and_then(|v| u32::try_from(&v).ok()) == Some(Speakers.0 as u32);
        Ok((s.GetValue(&PKEY_DeviceInterface_FriendlyName)?.to_string(), thing(&d)?, if speaker { "\u{E7F5}" } else { "\u{E7F6}" }))
    }
}
static LAST: Mutex<Option<(GUID, Instant)>> = Mutex::new(None);
/// Call when a sound device became usable. Slow, so it needs a thread of its own.
pub fn joined(id: &str) -> Option<Note> {
    let (name, thing, sign) = device(id).ok()?;
    let all = parts();
    if !all.iter().any(|p| p.0 == thing) { return None } // not Bluetooth
    let model = all.iter().filter(|p| p.0 == thing).find_map(|p| p.2);
    {
        // One headset shows up as several sound devices.
        let mut l = LAST.lock().unwrap();
        if l.is_some_and(|l| l.0 == thing && l.1.elapsed() < Duration::from_secs(30)) { return None }
        *l = Some((thing, Instant::now()));
    }
    // The battery is reported a moment after the sound.
    let mut full = None;
    for _ in 0..4 { std::thread::sleep(Duration::from_millis(1200)); full = parts().iter().filter(|p| p.0 == thing).find_map(|p| p.1); if full.is_some() { break } }
    let buds = sign == "\u{E7F6}" && crate::model::buds(&name);
    let each = model.map_or([None; 3], crate::airpods::hear);
    let full = full.or(each[0].into_iter().chain(each[1]).min());
    Some(Note { title: name, body: full.map_or(t("connected").into(), |b| f("{}% battery", &[&b])), sign, buds, battery: full, each, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn made_by_apple() { assert_eq!((apple(r"BTHENUM\{0000110b-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&200e\7&1"), apple(r"BTHENUM\{0000110b}_VID&00010075_PID&A013\7&1")), (Some(0x200E), None)); }
    /// Prints counts and percentages only, no names: cargo test phones -- --ignored --nocapture
    #[test] #[ignore] fn reads_this_pc() {
        let p = parts();
        println!("{} Bluetooth parts, batteries: {:?}", p.len(), p.iter().filter_map(|p| p.1).collect::<Vec<_>>());
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).unwrap();
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let c = all.EnumAudioEndpoints(eRender, DEVICE_STATE(15)).unwrap();
            for i in 0..c.GetCount().unwrap() {
                let d = c.Item(i).unwrap();
                match device(&d.GetId().unwrap().to_string().unwrap()) {
                    Ok((name, g, _)) => println!("sound device, state {}, name {} letters, Bluetooth {}, battery {:?}", d.GetState().unwrap().0, name.len(), p.iter().any(|p| p.0 == g), p.iter().filter(|p| p.0 == g).find_map(|p| p.1)),
                    Err(e) => println!("sound device not read: {e}"),
                }
            }
        }
    }
}
