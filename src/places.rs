//! Where the three islands stand along the edge of the screen. You drag them, and they still never touch each other or leave the screen.
use crate::GAP;

/// The islands in their order along the edge: which one, and how far it is, from 0 at the start of the edge to `END`.
/// That way one at an end stays at that end and one in the middle stays there, however long it gets and whatever the screen.
pub type Places = [(usize, u32); 3];
pub const NAMES: [&str; 3] = ["apps", "pill", "clock"];
pub const END: u32 = 10_000;
pub const HOME: Places = [(0, 0), (1, END / 2), (2, END)];
/// What one screen shows: where its islands stand, and which of them are left out there.
#[derive(Clone, PartialEq, Debug)]
pub struct Layout { pub places: Places, pub off: [bool; 3] }
impl Default for Layout { fn default() -> Self { Self { places: HOME, off: [false; 3] } } }
impl Layout {
    pub fn shown(&self) -> Vec<(usize, u32)> { self.places.iter().copied().filter(|p| !self.off[p.0]).collect() }
    /// Takes new places for the ones that are shown. The others keep their turn.
    pub fn put(&mut self, shown: Vec<(usize, u32)>) { let mut v = shown.into_iter(); for p in self.places.iter_mut().filter(|p| !self.off[p.0]) { if let Some(n) = v.next() { *p = n; } } }
    /// Shows an island or leaves it out. The last one stays, or nothing could bring the others back.
    pub fn flip(&mut self, k: usize) -> bool { let ok = self.off[k] || self.shown().len() > 1; if ok { self.off[k] ^= true; } ok }
}
/// Both ends and the middle. An island let go close to one is put there, and makes room for one that you put somewhere else.
const SPOTS: [u32; 3] = [0, END / 2, END];

/// Where an island that is `long` starts when nothing is in its way.
pub fn alone(at: u32, long: f32, full: f32) -> f32 { GAP + at as f32 / END as f32 * (full - GAP * 2. - long) }
pub fn of(p: &[(usize, u32)], k: usize) -> u32 { p.iter().find(|p| p.0 == k).map_or(0, |p| p.1) }
/// Where each island starts, as near to its own place as the others allow.
pub fn settle(p: &[(usize, u32)], long: [f32; 3], full: f32) -> [f32; 3] {
    let mut before = [0.; 3]; // what stands before each of them
    let mut sum = 0.;
    // Islands that are in each other's way move together, by their weight.
    let mut heaps: Vec<(f32, f32, usize)> = vec![];
    for (n, &(k, at)) in p.iter().enumerate() {
        before[n] = sum;
        heaps.push((alone(at, long[k], full) - sum, if SPOTS.contains(&at) { 1. } else { 100. }, 1));
        sum += long[k] + GAP;
        while let [.., a, b] = heaps[..] { if a.0 <= b.0 { break } heaps.truncate(heaps.len() - 2); heaps.push(((a.0 * a.1 + b.0 * b.1) / (a.1 + b.1), a.1 + b.1, a.2 + b.2)); }
    }
    let last = (full - sum).max(GAP);
    let mut x = [0.; 3];
    for (n, v) in heaps.iter().flat_map(|h| std::iter::repeat_n(h.0, h.2)).enumerate() { x[p[n].0] = v.clamp(GAP, last) + before[n]; }
    x
}
/// The place of an island that starts at `x`.
pub fn mark(x: f32, long: f32, full: f32) -> u32 {
    SPOTS.into_iter().find(|s| (alone(*s, long, full) - x).abs() < 14.).unwrap_or(((x - GAP) / (full - GAP * 2. - long).max(1.) * END as f32).clamp(0., END as f32) as u32)
}
/// Puts island `k` at `at`, in the order that moves the least. The carried one counts twice, so a long one can pass a short one at the end.
pub fn carry(p: &[(usize, u32)], k: usize, at: u32, long: [f32; 3], full: f32) -> Vec<(usize, u32)> {
    let rest: Vec<_> = p.iter().copied().filter(|p| p.0 != k).collect();
    let now = p.iter().position(|p| p.0 == k).unwrap_or(0);
    let put = |n: usize| { let mut v = rest.clone(); v.insert(n, (k, at)); v };
    let cost = |p: &Vec<(usize, u32)>| { let x = settle(p, long, full); p.iter().map(|&(i, at)| (x[i] - alone(at, long[i], full)).abs() * long[i] * if i == k { 2. } else { 1. }).sum::<f32>() };
    std::iter::once(now).chain(0..=rest.len()).map(put).min_by(|a, b| cost(a).total_cmp(&cost(b))).unwrap_or(p.to_vec())
}
/// In the settings: a name and a number for each. Anything else gives the places the app comes with.
pub fn read(v: &[String]) -> Places {
    let one = |s: &String| { let (name, at) = s.split_once(' ')?; Some((NAMES.iter().position(|n| *n == name)?, at.parse::<u32>().ok()?.min(END))) };
    let p: Vec<_> = v.iter().filter_map(one).collect();
    match p[..] { [a, b, c] if a.0 != b.0 && b.0 != c.0 && a.0 != c.0 => [a, b, c], _ => HOME }
}
pub fn write(p: &Places) -> Vec<String> { p.iter().map(|p| format!("{} {}", NAMES[p.0], p.1)).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    const PILL: f32 = 380.;
    #[test] fn home_is_where_they_always_were() {
        assert_eq!(settle(&HOME, [600., PILL, 300.], 1920.), [6., 770., 1614.]);
        let most = (880. - PILL) / 2. - GAP * 2.;
        for (x, want) in settle(&HOME, [most, PILL, most], 880.).into_iter().zip([6., 250., 636.]) { assert!((x - want).abs() < 0.01); }
    }
    /// Any places, on any screen, with islands from short to as long as they may be.
    #[test] fn never_touch_and_never_leave() {
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] { for n in 0..216 {
            let at = |d: usize| (n / d % 6) as u32 * 2_000 + if d == 6 { 1_000 } else { 0 };
            let p = [(order[0], at(1)), (order[1], at(6).min(END)), (order[2], at(36))];
            for full in [880., 1280., 1920., 3440.] { let most = (full - PILL) / 2. - GAP * 2.; for long in [[most, PILL, most], [100., PILL, 200.], [most, PILL, 120.], [90., PILL, most]] {
                let x = settle(&p, long, full);
                let mut end = 0.;
                for (k, _) in p { assert!(x[k] >= end + GAP - 0.01, "{p:?} {full} {long:?}: {x:?}"); end = x[k] + long[k]; }
                assert!(end <= full - GAP + 0.01, "{p:?} {full} {long:?}: {x:?}");
            } }
        } }
    }
    /// Every island can be carried to both ends and back home, also a long one past a short one.
    #[test] fn carried_anywhere() {
        for full in [880., 1920., 3440.] { let most = (full - PILL) / 2. - GAP * 2.; for long in [[most, PILL, most], [100., PILL, most], [most, PILL, 150.]] { for k in 0..3 {
            let to = |p: &[(usize, u32)], at| carry(p, k, at, long, full);
            let (first, last) = (to(&HOME, 0), to(&HOME, END));
            assert_eq!((first[0].0, last[2].0), (k, k), "{k} {full} {long:?}");
            assert!((settle(&first, long, full)[k] - GAP).abs() < 0.01 && (settle(&last, long, full)[k] + long[k] + GAP - full).abs() < 0.01);
        } } }
        let long = [600., PILL, 300.];
        let p = carry(&HOME, 1, 0, long, 1920.);
        assert_eq!((settle(&p, long, 1920.), carry(&p, 1, END / 2, long, 1920.)), ([392., 6., 1614.], HOME.to_vec()));
        // One that is only nudged against its neighbour stays on its side.
        assert_eq!(carry(&HOME, 1, mark(560., PILL, 1920.), long, 1920.)[0].0, 0);
        // And one that was put down somewhere pushes the pill, which was not.
        let p = carry(&HOME, 0, mark(300., 600., 1920.), long, 1920.);
        let x = settle(&p, long, 1920.);
        assert!(p[0].0 == 0 && (x[0] - 300.).abs() < 3. && (x[1] - 906.).abs() < 3., "{p:?} {x:?}");
    }
    /// One that is left out takes no room and does not push the others, and it comes back where it was.
    #[test] fn left_out() {
        let mut l = Layout::default();
        assert!(l.flip(1));
        let long = [900., PILL, 700.];
        assert_eq!(settle(&l.shown(), long, 1920.), [6., 0., 1214.]);
        l.put(carry(&l.shown(), 0, END, long, 1920.));
        assert_eq!((l.places, settle(&l.shown(), long, 1920.)), ([(2, END), (1, END / 2), (0, END)], [1014., 0., 308.]));
        assert!(l.flip(0) && !l.flip(2) && l.off == [true, true, false], "the last one stays");
        assert_eq!(settle(&l.shown(), long, 1920.)[2], 1214.);
        assert!(l.flip(1) && l.shown() == [(2, END), (1, END / 2)]);
    }
    #[test] fn snaps_and_reads() {
        assert_eq!([0., 15., 650., 900., 1310.].map(|x| mark(x, 600., 1920.)), [0, 0, END / 2, 6_834, END]);
        let p = [(1, 0), (2, 6_250), (0, END)];
        assert_eq!((read(&write(&p)), read(&["pill 5".into()]), read(&["pill 5".into(), "pill 5".into(), "apps 1".into()])), (p, HOME, HOME));
    }
}
