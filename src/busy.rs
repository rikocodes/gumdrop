//! Which apps use the most processor and memory. One question to Windows tells it for every program at once, so none of them is opened for it.
use std::{collections::HashMap, time::Instant};
use windows::{Wdk::System::SystemInformation::*, Win32::{Foundation::*, System::{SystemInformation::*, WindowsProgramming::SYSTEM_PROCESS_INFORMATION}}};

/// An app with all its processes together: its name, how much of the processor it uses, from 0 to 1, and its memory in bytes.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct App { pub name: String, pub cpu: f32, pub memory: u64 }
/// A process: its number, the name of its file, its time on the processor so far and its own memory.
type Process = (u32, String, u64, u64);
#[derive(Default)]
pub struct Busy { last: Option<(Instant, HashMap<u32, u64>)>, names: HashMap<String, String> }

fn processes() -> Vec<Process> {
    let (mut b, mut n) = (vec![0u64; 256 << 10], 0u32); // u64, so what Windows writes there is aligned. Two megabytes, so Windows need not be asked twice, and what it leaves empty costs nothing
    loop {
        let r = unsafe { NtQuerySystemInformation(SystemProcessInformation, b.as_mut_ptr() as _, (b.len() * 8) as u32, &mut n) };
        if r == STATUS_INFO_LENGTH_MISMATCH && b.len() < 8 << 20 { b.resize(n as usize / 8 * 5 / 4 + 1024, 0); continue }
        if r.is_err() { return vec![] }
        break
    }
    let (mut v, mut at) = (vec![], 0usize);
    loop {
        let p = unsafe { &*((b.as_ptr() as *const u8).add(at) as *const SYSTEM_PROCESS_INFORMATION) };
        // What the header file calls reserved: the memory only this process has, and further on its user and kernel time. Task Manager reads the same.
        let n = |i: usize| u64::from_le_bytes(std::array::from_fn(|k| p.Reserved1[i + k]));
        let name = if p.ImageName.Buffer.is_null() { String::new() } else { String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p.ImageName.Buffer.0, p.ImageName.Length as usize / 2) }) };
        // The first one is the processor doing nothing.
        if p.UniqueProcessId.0 as usize != 0 { v.push((p.UniqueProcessId.0 as usize as u32, name, n(32) + n(40), n(0))); }
        if p.NextEntryOffset == 0 { return v }
        at += p.NextEntryOffset as usize;
    }
}
/// Adds up the processes of each app. `share` turns time on the processor into a part of it.
fn group(now: &[Process], before: &HashMap<u32, u64>, share: f64) -> Vec<(App, u32)> {
    let mut all: HashMap<String, (App, u32)> = HashMap::new();
    for (pid, name, time, memory) in now {
        let a = all.entry(name.to_lowercase()).or_insert_with(|| (App { name: name.clone(), ..Default::default() }, *pid));
        // One that just started, or that got the number of one that ended, has no time before.
        a.0.cpu += before.get(pid).map_or(0., |b| time.saturating_sub(*b) as f64 * share) as f32;
        a.0.memory += memory;
    }
    all.into_values().collect()
}
/// The three that use the most processor, then the three that use the most memory and are not among them.
fn top(mut all: Vec<(App, u32)>) -> Vec<(App, u32)> {
    all.sort_by(|a, b| b.0.cpu.total_cmp(&a.0.cpu).then(b.0.memory.cmp(&a.0.memory)));
    let mut rest = all.split_off(all.len().min(3));
    rest.sort_by_key(|a| std::cmp::Reverse(a.0.memory));
    all.extend(rest.into_iter().take(3));
    all
}
impl Busy {
    /// Empty the first time, because there is nothing to compare with yet.
    pub fn look(&mut self) -> Vec<App> {
        let now = processes();
        let old = self.last.replace((Instant::now(), now.iter().map(|p| (p.0, p.2)).collect()));
        let Some((at, before)) = old else { return vec![] };
        let mut s = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut s); }
        let share = 1. / (at.elapsed().as_secs_f64().max(0.1) * 1e7 * s.dwNumberOfProcessors.max(1) as f64); // the times are in tenths of a millionth of a second
        top(group(&now, &before, share)).into_iter().map(|(a, pid)| {
            let name = self.names.entry(a.name.clone()).or_insert_with(|| match crate::shell::program_of(pid) { p if p.is_empty() => a.name.trim_end_matches(".exe").into(), p => crate::mixer::name(&format!("|{p}")) });
            App { name: name.clone(), ..a }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn adds_up_and_picks() {
        let p = |i, n: &str, t, m| (i, n.to_string(), t, m);
        let now = [p(1, "a.exe", 30, 5), p(2, "A.exe", 20, 5), p(3, "b.exe", 100, 1), p(4, "c.exe", 7, 90), p(5, "d.exe", 0, 80), p(6, "e.exe", 0, 70), p(7, "f.exe", 0, 60), p(8, "g.exe", 0, 50)];
        let v = top(group(&now, &HashMap::from([(1, 10), (2, 10), (4, 5), (5, 0), (6, 9)]), 0.01));
        assert_eq!(v.iter().map(|a| (a.0.name.as_str(), a.0.memory)).collect::<Vec<_>>(), [("a.exe", 10), ("c.exe", 90), ("d.exe", 80), ("e.exe", 70), ("f.exe", 60), ("g.exe", 50)]);
        assert!((v[0].0.cpu - 0.3).abs() < 1e-6);
    }
    #[test] fn finds_itself() {
        let mut b = Busy::default();
        assert!(b.look().is_empty());
        let t = Instant::now();
        while t.elapsed().as_millis() < 300 {}
        let v = b.look();
        assert!(v.len() == 6 && v.iter().any(|a| a.cpu > 0.) && v.iter().all(|a| a.cpu <= 1.05 && a.memory > 0 && !a.name.is_empty()), "{v:?}");
        let me = processes().into_iter().find(|p| p.0 == std::process::id()).unwrap();
        // The loop above kept one processor busy, or a little less when others wanted it too.
        let mut s = SYSTEM_INFO::default();
        unsafe { GetSystemInfo(&mut s); }

        let part = v.iter().map(|a| a.cpu).fold(0., f32::max) * s.dwNumberOfProcessors as f32;
        assert!(part > 0.5, "{part} {v:?}");
        assert!(me.2 > 1_000_000 && me.3 > 1 << 20, "{me:?}"); // a tenth of a second and a megabyte at least
    }
}
