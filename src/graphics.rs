//! How busy the graphics card is and how warm, from the same place as the Task Manager.
use std::time::Instant;
use windows::{Wdk::Graphics::Direct3D::*, Win32::Foundation::LUID};

/// One card: how long each of its engines had worked when we last looked.
struct Card { handle: u32, id: LUID, worked: Vec<i64> }
pub struct Graphics { cards: Vec<Card>, at: Instant }

impl Graphics {
    pub fn new() -> Self {
        let mut all = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut e = D3DKMT_ENUMADAPTERS2 { NumAdapters: 16, pAdapters: all.as_mut_ptr() };
        let n = if unsafe { D3DKMTEnumAdapters2(&mut e) }.is_ok() { e.NumAdapters as usize } else { 0 };
        let mut g = Self { cards: all[..n.min(16)].iter().map(|a| Card { handle: a.hAdapter, id: a.AdapterLuid, worked: vec![] }).collect(), at: Instant::now() };
        for c in &mut g.cards {
            let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_ADAPTER, AdapterLuid: c.id, ..Default::default() };
            let engines = unsafe { if D3DKMTQueryStatistics(&mut q).is_ok() { q.QueryResult.AdapterInformation.NodeCount } else { 0 } };
            c.worked = (0..engines).map(|n| worked(c.id, n)).collect();
        }
        g
    }
    /// The part of its time that the busiest engine worked since the last look, and how warm its card is in degrees.
    pub fn look(&mut self) -> (f32, Option<f32>) {
        let passed = self.at.elapsed().as_nanos().max(1) as f32 / 100.;
        self.at = Instant::now();
        let mut best = (0., None);
        for c in &mut self.cards {
            for (n, old) in c.worked.iter_mut().enumerate() {
                let now = worked(c.id, n as u32);
                let k = ((now - *old) as f32 / passed).clamp(0., 1.);
                *old = now;
                if k > best.0 { best = (k, Some(c.handle)); }
            }
        }
        // Only a card that works is asked, so a sleeping one stays asleep.
        (best.0, best.1.and_then(warmth))
    }
}
impl Drop for Graphics { fn drop(&mut self) { for c in &self.cards { unsafe { let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: c.handle }); } } } }

/// In steps of 100 nanoseconds.
fn worked(id: LUID, engine: u32) -> i64 {
    let mut q = D3DKMT_QUERYSTATISTICS { Type: D3DKMT_QUERYSTATISTICS_NODE, AdapterLuid: id, ..Default::default() };
    q.Anonymous.QueryNode.NodeId = engine;
    unsafe { if D3DKMTQueryStatistics(&mut q).is_ok() { q.QueryResult.NodeInformation.GlobalInformation.RunningTime } else { 0 } }
}
/// Not every driver tells.
fn warmth(handle: u32) -> Option<f32> {
    let mut p = D3DKMT_ADAPTER_PERFDATA::default();
    let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: handle, Type: KMTQAITYPE_ADAPTERPERFDATA, pPrivateDriverData: &mut p as *mut _ as _, PrivateDriverDataSize: size_of_val(&p) as u32 };
    (unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok() && p.Temperature > 0).then_some(p.Temperature as f32 / 10.)
}

#[cfg(test)]
mod tests {
    /// cargo test card_here -- --ignored --nocapture
    #[test] #[ignore] fn card_here() {
        let mut g = super::Graphics::new();
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let t = std::time::Instant::now();
            println!("{:?} in {:?}, {} cards", g.look(), t.elapsed(), g.cards.len());
        }
    }
}
