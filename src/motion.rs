//! Everything that moves. Values are springs, so a change of mind half-way carries on from the current place and speed.
use std::collections::HashMap;

/// How a value moves: the seconds it seems to take, and how much it bounces (0 is not at all).
pub type Feel = (f32, f32);
pub const TOUCH: Feel = (0.14, 0.); // hover and press
pub const GLIDE: Feel = (0.26, 0.14); // a highlight or an icon finding its place
pub const GROW: Feel = (0.40, 0.22); // the pill opening
pub const FOLD: Feel = (0.24, 0.); // and closing, which is faster and never bounces
pub const POP: Feel = (0.34, 0.45); // something arriving or let go
pub const TINT: Feel = (0.55, 0.);
pub const HOP: Feel = (0.36, 0.62); // a knock that dies out

type Key = (isize, u32, isize); // window, what, which
#[derive(Clone, Copy, Default)]
struct Spring { v: f32, speed: f32, to: f32, feel: Feel }
impl Spring {
    fn still(&self) -> bool { self.v == self.to && self.speed == 0. }
    /// The exact answer for a damped spring, so a slow frame cannot make it explode.
    fn step(&mut self, dt: f32) {
        let (w, z) = (std::f32::consts::TAU / self.feel.0, 1. - self.feel.1);
        let (x, a) = (self.v - self.to, z * w);
        let fade = (-a * dt).exp();
        if z < 1. {
            let d = w * (1. - z * z).sqrt();
            let (b, (sin, cos)) = ((self.speed + a * x) / d, (d * dt).sin_cos());
            self.v = self.to + fade * (x * cos + b * sin);
            self.speed = fade * (d * (b * cos - x * sin) - a * (x * cos + b * sin));
        } else {
            let b = self.speed + w * x;
            self.v = self.to + (x + b * dt) * fade;
            self.speed = (self.speed - w * b * dt) * fade;
        }
        let near = if self.to.abs() > 2. || self.v.abs() > 2. { 0.05 } else { 0.004 };
        if (self.v - self.to).abs() < near && self.speed.abs() < near * w { self.v = self.to; self.speed = 0.; }
    }
}

/// Drawing code asks for values by name. Asking for a new target starts the movement.
#[derive(Default)]
pub struct Motion { pub on: bool, pub window: isize, springs: HashMap<Key, Spring>, texts: HashMap<Key, (String, String)> }
impl Motion {
    pub fn to(&mut self, id: u32, n: isize, to: f32, feel: Feel) -> f32 { self.from(id, n, to, to, feel) }
    /// The same, but something seen for the first time starts at `start`.
    pub fn from(&mut self, id: u32, n: isize, start: f32, to: f32, feel: Feel) -> f32 {
        let on = self.on;
        let s = self.springs.entry((self.window, id, n)).or_insert(Spring { v: start, to: start, ..Default::default() });
        (s.to, s.feel) = (to, feel);
        if !on { (s.v, s.speed) = (to, 0.); }
        s.v
    }
    /// Puts a value somewhere at once.
    pub fn set(&mut self, id: u32, n: isize, v: f32) { self.springs.insert((self.window, id, n), Spring { v, to: v, speed: 0., feel: TOUCH }); }
    /// Knocks a value that rests at zero, for a hop or a shake.
    pub fn knock(&mut self, id: u32, n: isize, speed: f32) { if self.on { self.springs.insert((self.window, id, n), Spring { v: 0., to: 0., speed, feel: HOP }); } }
    pub fn at(&self, id: u32, n: isize) -> f32 { self.at_in(self.window, id, n) }
    pub fn at_in(&self, window: isize, id: u32, n: isize) -> f32 { self.springs.get(&(window, id, n)).map_or(0., |s| s.v) }
    pub fn colour(&mut self, id: u32, c: [f32; 3]) -> [f32; 3] { [0, 1, 2].map(|i| self.to(id, i as isize, c[i], TINT)) }
    /// The text shown before this one, and how far the change has come.
    pub fn swap(&mut self, id: u32, n: isize, s: &str) -> (String, f32) {
        let t = self.texts.entry((self.window, id, n)).or_insert_with(|| (String::new(), s.into()));
        if t.1 != s { t.0 = std::mem::replace(&mut t.1, s.into()); self.springs.insert((self.window, id, n), Spring { v: 0., to: 1., speed: 0., feel: FOLD }); }
        let old = t.0.clone();
        (old, self.from(id, n, 1., 1., FOLD).clamp(0., 1.))
    }
    pub fn awake(&self) -> bool { self.springs.values().any(|s| !s.still()) }
    pub fn awake_in(&self, window: isize) -> bool { self.springs.iter().any(|(k, s)| k.0 == window && !s.still()) }
    pub fn awake_id(&self, window: isize, id: u32) -> bool { self.springs.iter().any(|(k, s)| k.0 == window && k.1 == id && !s.still()) }
    /// The same without one thing.
    pub fn awake_but(&self, window: isize, id: u32) -> bool { self.springs.iter().any(|(k, s)| k.0 == window && k.1 != id && !s.still()) }
    /// Moves everything on and names what to draw again: the window, and what moved in it.
    pub fn step(&mut self, dt: f32) -> Vec<(isize, Vec<u32>)> {
        let mut v: Vec<(isize, Vec<u32>)> = vec![];
        for (k, s) in self.springs.iter_mut().filter(|s| !s.1.still()) { s.step(dt); match v.iter_mut().find(|w| w.0 == k.0) { Some(w) => w.1.push(k.1), None => v.push((k.0, vec![k.1])) } }
        v
    }
    pub fn forget(&mut self, window: isize) { self.springs.retain(|k, _| k.0 != window); self.texts.retain(|k, _| k.0 != window); }
    pub fn drop_item(&mut self, n: isize) { self.springs.retain(|k, _| k.2 != n); }
}
pub fn ease_out(p: f32) -> f32 { 1. - (1. - p.clamp(0., 1.)).powi(4) }
pub fn mix(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }

#[cfg(test)]
mod tests {
    use super::*;
    fn run(feel: Feel, dt: f32) -> (f32, f32) { // seconds until still, highest point
        let mut s = Spring { v: 0., speed: 0., to: 100., feel };
        let (mut t, mut top) = (0., 0f32);
        while !s.still() { s.step(dt); t += dt; top = top.max(s.v); assert!(t < 3., "{feel:?} never rests"); }
        (t, top)
    }
    #[test] fn springs_settle_the_same_at_any_frame_rate() {
        for f in [TOUCH, GLIDE, GROW, FOLD, POP, TINT, HOP] { let (a, b) = (run(f, 1. / 240.), run(f, 1. / 20.)); assert!(a.0 < 1.6 && (a.0 - b.0).abs() < 0.3, "{f:?} {a:?} {b:?}"); }
    }
    #[test] fn only_bouncy_ones_overshoot() { assert!(run(FOLD, 0.01).1 <= 100. && run(GROW, 0.001).1 > 100. && run(GROW, 0.001).1 < 105.); }
    #[test] fn turning_back_keeps_its_speed() {
        let mut m = Motion { on: true, ..Default::default() };
        m.to(1, 0, 0., GLIDE); m.to(1, 0, 100., GLIDE);
        m.step(0.05);
        let v = m.to(1, 0, 0., GLIDE);
        m.step(0.002);
        assert!(m.at(1, 0) > v); // still travelling before it turns
    }
    #[test] fn off_means_instant() { let mut m = Motion::default(); m.to(1, 0, 0., POP); assert_eq!((m.to(1, 0, 9., POP), m.awake()), (9., false)); }
}
