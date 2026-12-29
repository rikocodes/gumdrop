//! AirPods and Beats say how full each side and the case are, but only over Bluetooth's open radio messages, the ones that make the card appear on an iPhone.
//! Nothing is sent: this listens for a few seconds. Other earbuds give Windows one number, or none.
use std::{collections::HashMap, sync::{Arc, Mutex}, time::{Duration, Instant}};
use windows::{core::*, Devices::Bluetooth::Advertisement::*, Foundation::TypedEventHandler, Storage::Streams::DataReader};

/// Left, right and case, in percent. None for a part that is not there.
pub type Each = [Option<u8>; 3];
const APPLE: u16 = 0x4C;
const LISTEN: Duration = Duration::from_secs(4);
const FRESH: Duration = Duration::from_secs(300);
/// Weaker ones lie on someone else's desk.
const NEAR: i16 = -75;

/// Reads one message: which model sent it, and how full it is. The numbers come in tens, so 100, 95, 85 and so on, as an iPhone rounds them.
/// Where they stand was found out by others (OpenPods, CAPod). Apple does not describe it.
fn read(b: &[u8]) -> Option<(u16, Each)> {
    if b.len() < 9 || b[..3] != [0x07, 0x19, 0x01] { return None }
    let full = |n: u8| match n { 10 => Some(100), 0..=9 => Some(n * 10 + 5), _ => None };
    // The side that talks comes first, so the two change places when the other one does.
    let (a, z) = (full(b[6] & 15), full(b[6] >> 4));
    let (left, right) = if b[5] & 0x20 == 0 { (z, a) } else { (a, z) };
    let each = [left, right, full(b[7] & 15)];
    each.iter().any(|e| e.is_some()).then_some((u16::from_le_bytes([b[3], b[4]]), each))
}
/// The clearest message of this model within a few seconds.
fn listen(model: u16) -> Result<Option<Each>> {
    let best: Arc<Mutex<Option<(i16, Each)>>> = Default::default();
    let (w, to) = (BluetoothLEAdvertisementWatcher::new()?, best.clone());
    w.AdvertisementFilter()?.Advertisement()?.ManufacturerData()?.Append(&BluetoothLEManufacturerData::Create(APPLE, &windows::Storage::Streams::Buffer::Create(0)?)?)?;
    w.Received(&TypedEventHandler::new(move |_, e: Ref<BluetoothLEAdvertisementReceivedEventArgs>| {
        let (e, mut best) = (e.ok()?, to.lock().unwrap());
        let near = e.RawSignalStrengthInDBm()?;
        for m in e.Advertisement()?.GetManufacturerDataByCompanyId(APPLE)? {
            let d = m.Data()?;
            let mut b = vec![0; d.Length()? as usize];
            DataReader::FromBuffer(&d)?.ReadBytes(&mut b)?;
            if let Some((_, each)) = read(&b).filter(|r| r.0 == model && near > NEAR) { if best.is_none_or(|o| near >= o.0) { *best = Some((near, each)); } }
        }
        Ok(())
    }))?;
    w.Start()?;
    std::thread::sleep(LISTEN);
    w.Stop()?;
    let b = *best.lock().unwrap();
    Ok(b.map(|b| b.1))
}
static HEARD: Mutex<Option<HashMap<u16, (Instant, Each)>>> = Mutex::new(None);
/// What was heard of this model in the last minutes, and whether it is time to listen again.
pub fn known(model: u16) -> (Each, bool) { HEARD.lock().unwrap().as_ref().and_then(|h| h.get(&model)).map_or(([None; 3], true), |(at, e)| (*e, at.elapsed() > FRESH)) }
/// Listens now. Slow, so it needs a thread of its own. Silence is remembered too, so nobody keeps listening for it.
pub fn hear(model: u16) -> Each {
    let e = listen(model).unwrap_or_else(|e| { eprintln!("earbuds: {e}"); None }).unwrap_or_default();
    HEARD.lock().unwrap().get_or_insert_default().insert(model, (Instant::now(), e));
    e
}
/// "Left 80%  •  Right 75%  •  Case 40%", or nothing.
pub fn says(e: &Each) -> String { NAMES.iter().zip(e).filter_map(|(n, e)| Some(format!("{} {}%", crate::words::t(n), (*e)?))).collect::<Vec<_>>().join("  \u{2022}  ") }
pub const NAMES: [&str; 3] = ["Left", "Right", "Case"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sides_and_case() {
        let m = |status, pods, case| read(&[7, 0x19, 1, 0x0E, 0x20, status, pods, case, 1, 0, 0]);
        assert_eq!(m(0x2B, 0x85, 0x14), Some((0x200E, [Some(55), Some(85), Some(45)])));
        assert_eq!(m(0x0B, 0x85, 0x14), Some((0x200E, [Some(85), Some(55), Some(45)]))); // the other side talks
        assert_eq!(m(0x2B, 0xFA, 0x0F), Some((0x200E, [Some(100), None, None]))); // one in the ear, the rest away
        assert_eq!((m(0x2B, 0xFF, 0x0F), read(&[0x10, 5, 1]), read(&[7, 0x19, 1])), (None, None, None));
    }
}
