//! The pill's own style: a pattern that moves with the music, its colours, what happens when something arrives, and a picture of your own.
use crate::words::t;
use crate::shade::{Pixels, Shape};
use std::f32::consts::{PI, SQRT_2};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Pattern { #[default] None, Dots, Threads, Stripes }
pub const PATTERNS: [(Pattern, &str); 4] = [(Pattern::None, "none"), (Pattern::Dots, "dots"), (Pattern::Threads, "threads"), (Pattern::Stripes, "stripes")];
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Arrive { #[default] Light, Static, Rings }
pub const ARRIVALS: [(Arrive, &str); 3] = [(Arrive::Light, "light"), (Arrive::Static, "static"), (Arrive::Rings, "rings")];
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Fit { #[default] Fill, Left, Right }
pub const FITS: [(Fit, &str); 3] = [(Fit::Fill, "fill"), (Fit::Left, "left"), (Fit::Right, "right")];

/// `much`, `size`, `speed` and `show` are percentages; `size`, `speed`, `big`, `across` and `down` are normal at 50. Without a colour of its own the pill follows the bar.
/// `ground` is a hue in degrees and how light it is, in percent. `picture` is a file in the images folder.
#[derive(Clone, PartialEq, Debug)]
pub struct Skin { pub pattern: Pattern, pub much: u32, pub size: u32, pub speed: u32, pub accent: Option<[u8; 3]>, pub ground: Option<[u32; 2]>, pub arrive: Arrive, pub picture: String, pub show: u32, pub fit: Fit, pub blur: u32, pub big: u32, pub across: u32, pub down: u32 }
impl Default for Skin { fn default() -> Self { Self { pattern: Pattern::None, much: 80, size: 50, speed: 50, accent: None, ground: None, arrive: Arrive::Light, picture: String::new(), show: 60, fit: Fit::Fill, blur: 0, big: 50, across: 50, down: 50 } } }
pub fn ready() -> [(&'static str, Skin); 3] {
    [(t("Plain"), Skin::default()),
     (t("Channel"), Skin { pattern: Pattern::Dots, much: 90, accent: Some([255, 214, 10]), ground: Some([240, 15]), arrive: Arrive::Static, ..Skin::default() }),
     (t("Resonance"), Skin { pattern: Pattern::Threads, accent: Some([217, 189, 122]), ground: Some([210, 12]), arrive: Arrive::Rings, ..Skin::default() })]
}
/// Puts on a ready-made style, or your own for any other number. What you made yourself is kept in `mine`.
pub fn wear(now: &mut Skin, mine: &mut Option<Skin>, i: usize) {
    let all = ready();
    if !all.iter().any(|s| s.1 == *now) { *mine = Some(now.clone()); }
    if let Some(s) = all.get(i).map(|s| s.1.clone()).or_else(|| mine.clone()) { *now = s; }
}
impl Skin {
    /// How a picture of `pw` by `ph` lies on a plate of `w` by `h`: its scale, its corner, and between which two places across it shows. A `solid` one always covers the whole height.
    pub fn place(&self, (pw, ph): (f32, f32), (w, h): (f32, f32), solid: bool) -> (f32, f32, f32, (f32, f32)) {
        let normal = match (self.fit, solid) { (Fit::Fill, _) => (w / pw).max(h / ph), (_, true) => (w * 0.6 / pw).max(h / ph), _ => (h / ph).min(w * 0.6 / pw) };
        let least = if solid { h / ph } else if self.fit == Fit::Fill { (h / ph).min(w / pw) } else { normal * 0.4 };
        let z = self.big as f32 / 50.;
        let k = if z < 1. { least + (normal - least) * z } else { normal * (z * 2. - 1.) };
        let (spare, low) = (w - pw * k, h - ph * k);
        let (x, y) = (match self.fit { Fit::Fill => spare / 2., Fit::Left => 0., Fit::Right => spare }, if solid || self.fit == Fit::Fill { low / 2. } else { low });
        // Half the plate to each side, or as far as there is more of the picture to see.
        let slide = |from: f32, spare: f32, room: f32, at: u32| { let t = at as f32 / 50. - 1.; from + (if t < 0. { spare.min(0.).min(from - room) } else { spare.max(0.).max(from + room) } - from) * t.abs() };
        let (nx, ny) = (slide(x, spare, w / 2., self.across), slide(y, low, if solid { 0. } else { h / 2. }, self.down));
        let ends = (nx, nx + pw * k);
        (k, nx, ny, match self.fit { Fit::Left if solid => (ends.0, ends.1.min(nx - x + w * 0.6)), Fit::Right if solid => (ends.0.max(nx - x + w * 0.4), ends.1), _ => ends })
    }
    pub fn patterned(&self) -> bool { self.pattern != Pattern::None && self.much > 0 }
    pub fn moves(&self) -> bool { self.patterned() && self.speed > 0 }
    /// Nothing else glows behind the words then.
    pub fn busy(&self) -> bool { self.patterned() || !self.picture.is_empty() }
    /// `beat` is how loud it is now, from 0 to 1, and `phase` how far the pattern has come.
    pub fn motif(&self, colour: [f32; 3], phase: f32, beat: f32) -> Option<Motif> { self.patterned().then(|| Motif { pattern: self.pattern, much: self.much as f32 / 100., zoom: 2f32.powf((self.size as f32 - 50.) / 50.), colour, phase, beat }) }
}
/// A pattern at a moment.
#[derive(Clone, Copy)]
pub struct Motif { pub pattern: Pattern, pub much: f32, pub zoom: f32, pub colour: [f32; 3], pub phase: f32, pub beat: f32 }

fn smooth(a: f32, b: f32, v: f32) -> f32 { let v = ((v - a) / (b - a)).clamp(0., 1.); v * v * (3. - 2. * v) }
fn hash(x: i32, y: i32) -> f32 { let n = x.wrapping_mul(374761393).wrapping_add(y.wrapping_mul(668265263)); let n = (n ^ (n as u32 >> 13) as i32).wrapping_mul(1274126177); (n ^ (n as u32 >> 16) as i32) as u32 as f32 / u32::MAX as f32 }

/// Where the pattern may fall: inside the outline, and not on the cover.
struct Room { s: Shape, spare: Shape }
impl Room {
    fn at(&self, x: f32, y: f32) -> f32 {
        let (s, c) = (&self.s, &self.spare);
        let calm = |s: &Shape| (x > s.l + 1. && x < s.r - 1. && y > s.t + s.radius && y < s.b - s.radius) || (y > s.t + 1. && y < s.b - 1. && x > s.l + s.radius && x < s.r - s.radius);
        let k = if calm(s) { 1. } else { (0.5 - s.far(x, y)).clamp(0., 1.) };
        if x < c.l - 1. || x > c.r + 1. || y < c.t - 1. || y > c.b + 1. { k } else { k * (0.5 + c.far(x, y)).clamp(0., 1.) }
    }
}
/// Adds light on a dark plate and takes it away on a `pale` one, so white or black words stay as they are.
fn tint(px: &mut [u8], c: [f32; 3], v: f32, pale: bool) {
    for i in 0..3 { let was = px[i] as f32; px[i] = (if pale { was * (1. - v * (1. - c[2 - i])) } else { was + v * c[2 - i] * (255. - was) } + 0.5) as u8; }
    px[3] = (px[3] as f32 + v * (255. - px[3] as f32) + 0.5) as u8;
}
fn cover(px: &mut [u8], c: [f32; 3], v: f32) {
    for i in 0..4 { let to = if i == 3 { 255. } else { c[2 - i] * 255. }; px[i] = (px[i] as f32 + (to - px[i] as f32) * v + 0.5) as u8; }
}
const TALL: f32 = 60.; // a pill higher than this is open
const SEAM: f32 = 170.; // between the song and what is below it in the open pill

pub fn pattern(p: &mut Pixels, s: Shape, spare: Shape, scale: f32, m: Motif, pale: bool) {
    let room = Room { s, spare };
    let (w, h, open) = (s.r - s.l, s.b - s.t, s.b - s.t > TALL * scale);
    let power = (0.4 + 0.6 * m.beat) * m.much;
    let (top, bottom) = (s.t.max(0.) as usize, (s.b.ceil() as usize).min(p.h));
    // Strongest at the far end, where the fewest words are.
    let (across, down): (Vec<f32>, _) = ((0..p.w).map(|x| smooth(0.5, 1.06, (x as f32 + 0.5 - s.l) / w)).collect(), |y: f32| if open { 0.25 + 0.75 * smooth(0.15, 0.6, (y - s.t) / h) } else { 1. });
    // The open pill has words everywhere, so there the pattern stays faint enough to read them.
    let strong = if open { 0.32 } else { 0.95 };
    let stride = p.stride;
    match m.pattern {
        Pattern::None => {}
        Pattern::Dots => {
            // Every second row starts half a step later, as on a printed page.
            let gap = 5. * scale * m.zoom;
            let step = gap / SQRT_2;
            for row in 0..(h / step) as i32 + 2 {
                let (y, k) = (s.t + row as f32 * step, down(s.t + row as f32 * step));
                let mut x = s.l + w * 0.5 + if row % 2 == 0 { 0. } else { step };
                while x < s.r + gap {
                    let wave = 0.85 + 0.15 * (m.phase * 2.4 - (x - s.l) / (26. * scale) + (y - s.t) / (40. * scale)).sin();
                    let r = gap * 0.45 * power * wave * k * across[(x.max(0.) as usize).min(p.w - 1)];
                    if r > 0.05 {
                        for py in (y - r - 0.5).max(top as f32) as usize..((y + r + 1.5).max(0.) as usize).min(bottom) { for px in (x - r - 0.5).max(0.) as usize..((x + r + 1.5).max(0.) as usize).min(p.w) {
                            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                            let v = (r + 0.5 - (fx - x).hypot(fy - y)).min(1.).min(2. * r) * strong;
                            if v > 0. { tint(&mut p.bytes[py * stride + px * 4..][..4], m.colour, v * room.at(fx, fy), pale); }
                        } }
                    }
                    x += step * 2.;
                }
            }
        }
        Pattern::Threads => {
            const N: usize = 5;
            let (middle, reach) = if open { (s.t + SEAM * scale, 18. * scale) } else { (s.t + h / 2., (h * 0.31).min(14. * scale)) };
            let (bend, swing) = (1. / (scale * m.zoom), reach * (0.5 + 0.5 * m.beat));
            let line = |x: f32, j: usize| { let (u, j) = ((x - s.l) * bend, j as f32); middle + swing * (PI * ((x - s.l) / w).clamp(0., 1.)).sin() * ((u * 0.045 + m.phase * 2.1 + j * 0.42).sin() * 0.6 + (u * 0.093 - m.phase * 2.9 + j * 0.7).sin() * 0.4) * (1. - j * 0.13) };
            let mut now: [f32; N] = std::array::from_fn(|j| line(s.l.max(0.).floor() + 0.5, j));
            for px in s.l.max(0.) as usize..(s.r.ceil() as usize).min(p.w) {
                let x = px as f32 + 0.5;
                let side = ((x - s.l) / w - 0.5).abs() * 2.;
                let strong = m.much * if open { 0.5 } else { 0.14 + 0.8 * smooth(0.4, 0.9, side) };
                for (j, y) in now.iter_mut().enumerate() {
                    let next = line(x + 1., j);
                    let lean = 1. / (1. + (next - *y) * (next - *y)).sqrt();
                    let far = 4. * scale / lean;
                    for py in (*y - far).max(top as f32) as usize..((*y + far).max(0.) as usize + 1).min(bottom) {
                        let d = (py as f32 + 0.5 - *y).abs() * lean / scale;
                        let v = ((1.05 - d).clamp(0., 1.) + 0.16 * (1. - d / 4.).max(0.)).min(1.) * strong * (1. - j as f32 * 0.15);
                        if v > 0.004 { tint(&mut p.bytes[py * stride + px * 4..][..4], m.colour, v * room.at(x, py as f32 + 0.5), pale); }
                    }
                    *y = next;
                }
            }
        }
        Pattern::Stripes => {
            let wide = 14. * scale * m.zoom;
            for py in top..bottom {
                let (fy, k) = (py as f32 + 0.5, down(py as f32 + 0.5) * power * strong * 0.63);
                let first = (s.l + w * 0.5).max(0.) as usize;
                let mut at = ((first as f32 - 0.5 + fy) / wide - m.phase).rem_euclid(1.);
                for (px, a) in across.iter().enumerate().take((s.r.ceil() as usize).min(p.w)).skip(first) {
                    let fx = px as f32 + 0.5;
                    at += 1. / wide;
                    if at >= 1. { at -= 1.; }
                    // Half of each turn is a stripe, with edges one pixel soft.
                    let v = ((0.25 - (at - 0.5).abs()) * wide / SQRT_2 + 0.5).clamp(0., 1.) * a * k;
                    if v > 0.004 { tint(&mut p.bytes[py * stride + px * 4..][..4], m.colour, v * room.at(fx, fy), pale); }
                }
            }
        }
    }
}

/// What happens when something arrives. `at` goes from 0 to 1.
pub fn arrival(p: &mut Pixels, s: Shape, scale: f32, how: Arrive, at: f32, colour: [f32; 3]) {
    let room = Room { s, spare: Shape { l: -9., t: -9., r: -9., b: -9., radius: 0. } };
    let (w, h) = (s.r - s.l, s.b - s.t);
    let (noise, moment) = (1. - smooth(0.18, 0.38, at), (at * 40.) as i32);
    let wipe = |from, to| smooth(from, to, at) * (w + h / 2. + 40. * scale) - 20. * scale;
    let (front, back) = (wipe(0.3, 0.65), wipe(0.5, 0.95));
    for py in s.t.max(0.) as usize..(s.b.ceil() as usize).min(p.h) { for px in s.l.max(0.) as usize..(s.r.ceil() as usize).min(p.w) {
        let (x, y) = (px as f32 + 0.5 - s.l, py as f32 + 0.5 - s.t);
        let to = &mut p.bytes[py * p.stride + px * 4..][..4];
        match how {
            Arrive::Light => return,
            Arrive::Static => {
                let k = || room.at(x + s.l, y + s.t);
                if noise > 0.01 { let n = hash((x / scale / 2.) as i32 + moment * 31, (y / scale / 2.) as i32 + moment * 17) * 0.92; cover(to, [n; 3], noise * 0.9 * k()); }
                // A shutter with a striped front edge.
                let z = x + y * 0.5;
                if z < front && z > back { let dark = z > front - 26. * scale && ((x + y) / scale).rem_euclid(24.) < 12.; cover(to, if dark { [0.03, 0.03, 0.04] } else { colour }, k()); }
            }
            Arrive::Rings => {
                let e = (x - w / 2.).hypot((y - h / 2.) * 1.4);
                let v: f32 = (0..3).map(|j| { let r = (at * 1.25 - j as f32 * 0.13) * w * 0.75; if r > 0. { (1. - (e - r).abs() / (3.2 * scale)).max(0.) * (1. - at) * (1. - j as f32 * 0.25) } else { 0. } }).sum();
                if v > 0.004 { cover(to, colour.map(|c| c + (1. - c) * 0.5), v.min(1.) * room.at(x + s.l, y + s.t)); }
            }
        }
    } }
}

/// How far a picture of your own, or all frames of one, must go towards black for white words with a shadow on it to be read, or towards white on a `pale` plate. It is one amount for all of it, so its colours stay what they are.
pub fn veil<'a>(frames: impl IntoIterator<Item = &'a [u8]>, pale: bool) -> f32 {
    const MOST: f32 = 150.;
    let mut count = [0u32; 256];
    for px in frames.into_iter().flat_map(|f| f.chunks_exact(4)).filter(|p| p[3] > 31) {
        let lum = (px[0] as f32 * 0.11 + px[1] as f32 * 0.59 + px[2] as f32 * 0.3) * 255. / px[3] as f32;
        count[if pale { 255. - lum } else { lum }.clamp(0., 255.) as usize] += 1;
    }
    // A few bright specks do not darken the rest.
    let (few, mut seen) = (count.iter().sum::<u32>() / 100, 0);
    let top = (0..256).rev().find(|n| { seen += count[*n]; seen > few }).unwrap_or(0) as f32;
    1. - (if pale { MOST * 0.8 } else { MOST } / top.max(1.)).min(1.)
}
/// Lays that over a picture in premultiplied BGRA.
pub fn dim(bgra: &mut [u8], veil: f32, pale: bool) {
    for px in bgra.chunks_exact_mut(4) { let to = if pale { px[3] as f32 } else { 0. }; for v in &mut px[..3] { *v = (*v as f32 + (to - *v as f32) * veil + 0.5) as u8; } }
}
/// Blurs a picture in premultiplied BGRA, `much` in percent.
pub fn soften(bgra: &mut Vec<u8>, w: usize, much: u32) {
    let h = bgra.len() / 4 / w.max(1);
    if much == 0 || h == 0 { return }
    let r = ((w.min(h) as f32 * 0.12 * (much as f32 / 100.).powf(1.5)).round() as usize).max(1);
    // The average of the pixels around each one, three times, looks like a real blur. Each round also turns the picture on its side, so rows and columns are the same work.
    let (mut w, mut h) = (w, h);
    for _ in 0..6 {
        let mut to = vec![0; bgra.len()];
        for (y, row) in bgra.chunks_exact(w * 4).enumerate() { for c in 0..4 {
            let at = |x: isize| row[x.clamp(0, w as isize - 1) as usize * 4 + c] as u32;
            let mut sum: u32 = (-(r as isize)..=r as isize).map(at).sum();
            for x in 0..w { to[(x * h + y) * 4 + c] = ((sum + r as u32) / (2 * r as u32 + 1)) as u8; sum = sum + at((x + r + 1) as isize) - at(x as isize - r as isize); }
        } }
        *bgra = to;
        (w, h) = (h, w);
    }
}
/// The same picture with a clear line around it, so it ends where it ends when it does not fill the pill.
pub fn framed(bgra: &[u8], w: usize) -> Vec<u8> {
    let wide = (w + 2) * 4;
    let mut v = Vec::with_capacity(wide * (bgra.len() / (w * 4) + 2)); // no more than it needs, because every frame of a GIF is kept
    v.resize(wide, 0);
    for row in bgra.chunks_exact(w * 4) { v.extend([0; 4]); v.extend(row); v.extend([0; 4]); }
    v.resize(v.len() + wide, 0);
    v
}
/// How a moving picture lies in a finished window: how much of it shows at each spot, and where each column and row looks in it.
pub struct Weave { show: Vec<u8>, columns: Vec<(u32, u32)>, rows: Vec<(u32, u32)>, turn: Vec<u16>, of: (u32, u32), halves: u32 }
impl Weave {
    /// `mask` holds in its alpha how solid a white picture came out there. `at` tells for a pixel which place of a picture of the size `of` it shows, as a start and a step for both ways.
    /// One that is drawn much smaller than it is gets halved first, or its edges would be jagged.
    pub fn new(mask: &[u8], w: usize, of: (u32, u32), at: [(f32, f32); 2]) -> Self {
        let h = mask.len() / 4 / w.max(1);
        // The first of the two pixels it lies between, and how far it is to the second, in 256ths.
        let look = |n: usize, (from, step): (f32, f32), most: u32| -> Vec<(u32, u32)> { (0..n).map(|i| { let v = (from + step * (i as f32 + 0.5) - 0.5).clamp(0., most as f32 - 1.); let a = (v as u32).min(most.saturating_sub(2)); (a, ((v - a as f32) * 256.).round() as u32) }).collect() };
        let halves = (0..8).find(|n| at[0].1 / (1 << n) as f32 <= 2. || of.0.min(of.1) >> n < 8).unwrap_or(8);
        let at = at.map(|(from, step)| (from / (1 << halves) as f32, step / (1 << halves) as f32));
        let columns = look(w, at[0], of.0 >> halves);
        let mut show = vec![0; mask.len()];
        for (v, p) in show.chunks_exact_mut(4).zip(mask.chunks_exact(4)) { v.fill(p[3]); }
        Self { turn: columns.iter().flat_map(|c| [c.1 as u16; 4]).collect(), show, columns, rows: look(h, at[1], of.1 >> halves), of, halves }
    }
    /// Puts a picture between what lies `under` and `over` it, both in premultiplied BGRA. False when it is not the size this was made for.
    pub fn put(&self, p: &mut Pixels, under: &[u8], over: &[u8], (w, h): (u32, u32), bgra: &[u8]) -> bool {
        let line = self.columns.len() * 4;
        if (w, h) != self.of || w < 2 || h < 2 || p.w * 4 != line || p.h != self.rows.len() { return false }
        let mut small = std::borrow::Cow::Borrowed(bgra);
        for n in 0..self.halves { small = half(&small, (w >> n) as usize, (h >> n) as usize).into(); }
        let (w, bgra) = (w >> self.halves, &small[..]);
        let (first, last) = (self.columns[0].0 as usize, self.columns[self.columns.len() - 1].0 as usize + 2);
        let (mut mixed, mut row, mut next, mut left) = (vec![0u8; (last - first) * 4], vec![0u8; line], vec![0u8; line], vec![0u8; line]);
        // Plain loops over slices of one length, so the processor does sixteen bytes at once.
        for (y, (a, k)) in self.rows.iter().enumerate() {
            let a = (*a as usize * w as usize + first) * 4;
            let (one, two, k) = (&bgra[a..][..mixed.len()], &bgra[a + w as usize * 4..][..mixed.len()], *k as u16);
            for ((m, a), b) in mixed.iter_mut().zip(one).zip(two) { *m = ((*a as u16 * (256 - k) + *b as u16 * k + 128) >> 8) as u8; }
            for ((r, n), (a, _)) in row.chunks_exact_mut(4).zip(next.chunks_exact_mut(4)).zip(&self.columns) { let p = &mixed[(*a as usize - first) * 4..][..8]; r.copy_from_slice(&p[..4]); n.copy_from_slice(&p[4..]); }
            for ((r, n), (s, t)) in row.iter_mut().zip(&next).zip(self.show[y * line..][..line].iter().zip(&self.turn)) { *r = part(((*r as u16 * (256 - t) + *n as u16 * t + 128) >> 8) as u8, *s); }
            lay_row(&mut row, &under[y * line..][..line], &mut left);
            let to = &mut p.bytes[y * p.stride..][..line];
            to.copy_from_slice(&over[y * line..][..line]);
            lay_row(to, &row, &mut left);
        }
        true
    }
}
fn part(a: u8, b: u8) -> u8 { let v = a as u16 * b as u16 + 128; ((v + (v >> 8)) >> 8) as u8 }
/// Puts `under` behind what is in `row`. `left` is room for how much of it still shows.
fn lay_row(row: &mut [u8], under: &[u8], left: &mut [u8]) {
    for (l, r) in left.chunks_exact_mut(4).zip(row.chunks_exact(4)) { l.copy_from_slice(&(255 - r[3] as u32).wrapping_mul(0x1010101).to_le_bytes()); }
    for ((r, l), u) in row.iter_mut().zip(left).zip(under) { *r = r.saturating_add(part(*u, *l)); }
}
/// The same for a whole window.
pub fn lay(p: &mut Pixels, under: &[u8]) {
    let line = p.w * 4;
    let mut left = vec![0; line];
    for (row, under) in p.bytes.chunks_exact_mut(p.stride).zip(under.chunks_exact(line)).take(p.h) { lay_row(&mut row[..line], under, &mut left); }
}
/// A picture at half its size, each pixel the average of four.
fn half(bgra: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut v = vec![0; (w / 2) * (h / 2) * 4];
    for (to, two) in v.chunks_exact_mut(w / 2 * 4).zip(bgra.chunks_exact(w * 8)) {
        let (a, b) = two.split_at(w * 4);
        for ((t, a), b) in to.chunks_exact_mut(4).zip(a.chunks_exact(8)).zip(b.chunks_exact(8)) { for c in 0..4 { t[c] = ((a[c] as u16 + a[c + 4] as u16 + b[c] as u16 + b[c + 4] as u16 + 2) / 4) as u8; } }
    }
    v
}
/// A small pill in this style, for the settings window.
pub fn sample(k: &Skin, w: usize, h: usize, scale: f32, back: [f32; 3], accent: [f32; 3], round: f32, pale: bool) -> Vec<u8> {
    let s = Shape { l: 0., t: 0., r: w as f32, b: h as f32, radius: h as f32 / 2. * round };
    let mut bytes: Vec<u8> = (0..w * h).flat_map(|n| { let a = (0.5 - s.far((n % w) as f32 + 0.5, (n / w) as f32 + 0.5)).clamp(0., 1.) * 255.; [(back[2] * a) as u8, (back[1] * a) as u8, (back[0] * a) as u8, a as u8] }).collect();
    if let Some(m) = k.motif(accent, 1.2, 0.8) { pattern(&mut Pixels { bytes: &mut bytes, stride: w * 4, w, h }, s, Shape { l: -9., t: -9., r: -9., b: -9., radius: 0. }, scale, m, pale); }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: usize = 320;
    const NONE: Shape = Shape { l: -9., t: -9., r: -9., b: -9., radius: 0. };
    fn pill(tall: f32) -> Shape { Shape { l: 10., t: 10., r: 310., b: 10. + tall, radius: 22. } }
    fn sheet(h: usize, v: u8) -> Vec<u8> { [v, v, v, 255].repeat(W * h) }
    fn motif(pattern: Pattern) -> Motif { Skin { pattern, much: 100, ..Default::default() }.motif([1., 0.8, 0.], 1., 1.).unwrap() }
    const ALL: [Pattern; 3] = [Pattern::Dots, Pattern::Threads, Pattern::Stripes];
    #[test] fn patterns_stay_inside_and_leave_words_and_the_cover_alone() {
        for kind in ALL { for tall in [44., 440.] { for pale in [false, true] {
            let (h, plate) = (tall as usize + 20, if pale { 245 } else { 12 });
            let spare = Shape { l: 250., t: 12., r: 290., b: 52., radius: 0. };
            let mut b = sheet(h, plate);
            pattern(&mut Pixels { bytes: &mut b, stride: W * 4, w: W, h }, pill(tall), spare, 1., motif(kind), pale);
            let same = |x: usize, y: usize| b[(y * W + x) * 4..][..4] == [plate, plate, plate, 255];
            assert!((0..W * h).any(|n| !same(n % W, n / W)), "{kind:?} {tall}: nothing drawn");
            for y in 0..h { for x in 0..W { if pill(tall).far(x as f32 + 0.5, y as f32 + 0.5) > 1. || (252..288).contains(&x) && (14..50).contains(&y) { assert!(same(x, y), "{kind:?} {tall} at {x},{y}"); } } }
            let mut words = sheet(h, if pale { 0 } else { 255 });
            pattern(&mut Pixels { bytes: &mut words, stride: W * 4, w: W, h }, pill(tall), NONE, 1., motif(kind), pale);
            assert!(words.chunks_exact(4).all(|p| p[0] == if pale { 0 } else { 255 }), "{kind:?} {pale}");
        } } }
    }
    #[test] fn sizes_and_odd_places_never_reach_past_the_picture() {
        for pattern_ in ALL { for size in [0, 50, 100] { for scale in [0.75, 1., 2.5] { for s in [pill(44.), Shape { l: -5., t: -5., r: 330., b: 90., radius: 0. }, Shape { l: 0., t: 0., r: 44., b: 44., radius: 22. }] {
            let m = Skin { pattern: pattern_, much: 100, size, ..Default::default() }.motif([1.; 3], 123.4, 1.).unwrap();
            pattern(&mut Pixels { bytes: &mut sheet(64, 0), stride: W * 4, w: W, h: 64 }, s, NONE, scale, m, false);
        } } } }
    }
    #[test] fn an_arrival_ends_where_it_began() {
        for how in [Arrive::Static, Arrive::Rings] {
            let run = |at: f32| { let mut b = sheet(64, 40); arrival(&mut Pixels { bytes: &mut b, stride: W * 4, w: W, h: 64 }, pill(44.), 1., how, at, [1., 0.8, 0.]); b };
            assert!(run(0.35) != sheet(64, 40) && run(1.) == sheet(64, 40), "{how:?}");
            assert_eq!(run(0.35)[..4], [40, 40, 40, 255]);
        }
    }
    #[test] fn your_own_style_is_kept() {
        let (mut now, mut mine) = (Skin { size: 70, ..ready()[1].1.clone() }, None);
        let own = now.clone();
        wear(&mut now, &mut mine, 2);
        assert_eq!((&now, &mine), (&ready()[2].1, &Some(own.clone())));
        wear(&mut now, &mut mine, 0);
        wear(&mut now, &mut mine, 3);
        assert_eq!(now, own);
    }
    #[test] fn a_picture_goes_where_it_is_put() {
        let plate = (300., 44.);
        let at = |k: Skin, solid| k.place((200., 100.), plate, solid);
        let fill = Skin::default();
        // Normal: over the whole plate, the middle of it.
        assert_eq!(at(fill.clone(), true), (1.5, 0., -53., (0., 300.)));
        assert_eq!(at(Skin { down: 0, ..fill.clone() }, true).2, -106.);
        assert_eq!(at(Skin { down: 100, ..fill.clone() }, true).2, 0.);
        assert_eq!(at(Skin { across: 100, ..fill.clone() }, true).3, (150., 450.));
        assert_eq!(at(Skin { big: 100, across: 0, ..fill.clone() }, true).3, (-600., 300.));
        // The smallest shows all of its height, and can stand at either end.
        let small = at(Skin { big: 0, across: 0, ..fill.clone() }, true);
        assert_eq!((small.0, small.2), (0.44, 0.));
        for (fit, ends) in [(Fit::Left, (0., 180.)), (Fit::Right, (120., 300.))] { let e = at(Skin { fit, ..fill.clone() }, true).3; assert!((e.0 - ends.0).abs() < 0.01 && (e.1 - ends.1).abs() < 0.01, "{e:?}"); }
        // Never a gap above or below a solid one, whatever the sliders say and however the pill is shaped.
        for big in [0, 30, 50, 100] { for down in [0, 50, 100] { for fit in [Fit::Fill, Fit::Left, Fit::Right] { for (w, h) in [plate, (380., 440.)] { for (pw, ph) in [(200., 100.), (50., 300.)] {
            let (k, _, y, _) = Skin { big, down, fit, ..fill.clone() }.place((pw, ph), (w, h), true);
            assert!(y < 0.01 && y + ph * k > h - 0.01, "{big} {down} {fit:?} {w} {pw}: {y} {k}");
        } } } } }
    }
    #[test] fn a_blur_spreads_and_keeps_the_light() {
        let (w, h) = (40, 30);
        let mut b = vec![0u8; w * h * 4];
        for y in 0..h { for x in 20..w { b[(y * w + x) * 4..][..4].copy_from_slice(&[200, 100, 50, 255]); } }
        let was = b.clone();
        soften(&mut b, w, 0);
        assert_eq!(b, was);
        soften(&mut b, w, 100);
        let px = |x: usize, y: usize| b[(y * w + x) * 4];
        assert!(px(17, 15) > 10 && px(22, 15) < 190 && px(0, 0) < 3 && px(39, 29) > 197, "{} {} {} {}", px(17, 15), px(22, 15), px(0, 0), px(39, 29));
        assert!((0..h).all(|y| px(20, y) == px(20, 0)), "nothing changes down the picture");
        assert!(b.chunks_exact(4).all(|p| p[..3].iter().all(|v| *v <= p[3])));
        soften(&mut vec![9; 4], 1, 50);
    }
    #[test] fn a_picture_is_woven_in_between() {
        let picture: Vec<u8> = (0..20 * 10 * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 13 % 251) as u8 }).collect();
        let put = |over: u8, shown: u8, step: f32| {
            let v = Weave::new(&[shown; 800], 20, (20, 10), [(0., step), (0., step)]);
            let (mut b, under, over) = (vec![0; 800], [9, 9, 9, 255].repeat(200), [over; 800]);
            assert!(v.put(&mut Pixels { bytes: &mut b, stride: 80, w: 20, h: 10 }, &under, &over, (20, 10), &picture));
            assert!(!v.put(&mut Pixels { bytes: &mut b, stride: 80, w: 20, h: 10 }, &under, &over, (10, 20), &picture));
            b
        };
        assert_eq!(put(0, 255, 1.), picture);
        assert_eq!(put(0, 0, 1.), [9, 9, 9, 255].repeat(200));
        assert_eq!(put(255, 255, 1.), [255; 800]);
        assert!(put(0, 255, 0.5) != picture && put(0, 255, 9.).len() == 800); // larger, and past its end
        // Stripes of one pixel become grey instead of flickering when they are drawn at a quarter of their size.
        let stripes: Vec<u8> = (0..80 * 40).flat_map(|n| { let v = if n % 2 == 0 { 0 } else { 200 }; [v, v, v, 255] }).collect();
        let v = Weave::new(&[255; 800], 20, (80, 40), [(0., 4.), (0., 4.)]);
        let mut b = vec![0; 800];
        assert!(v.put(&mut Pixels { bytes: &mut b, stride: 80, w: 20, h: 10 }, &[0; 800], &[0; 800], (80, 40), &stripes));
        assert_eq!(b, [100, 100, 100, 255].repeat(200));
    }
    #[test] fn a_frame_is_one_clear_pixel() {
        let v = framed(&[9; 2 * 3 * 4], 2);
        assert_eq!(v.len(), 4 * 5 * 4);
        assert!(v.chunks(4).enumerate().all(|(n, p)| (p[0] == 9) == ((1..3).contains(&(n % 4)) && (1..4).contains(&(n / 4)))));
    }
    #[test] fn a_picture_keeps_its_own_colours() {
        // White, yellow, blue and grey, each many times over, and one frame that is darker than the other.
        let (bright, dark) = ([[255u8, 255, 255, 255], [0, 220, 255, 255], [255, 0, 0, 255], [90, 90, 90, 255]].concat().repeat(50), [40u8, 20, 10, 255].repeat(200));
        let k = veil([&bright[..], &dark[..]], false);
        let mut b = bright.clone();
        dim(&mut b, k, false);
        assert!(b.iter().zip(&bright).enumerate().all(|(n, (now, was))| n % 4 == 3 || (*now as f32 - *was as f32 * (1. - k)).abs() < 1.), "all of it by the same amount");
        assert_eq!(veil([&dark[..]], false), 0.);
        assert_eq!(veil([&[0u8; 8][..]], true), 0.);
    }
    #[test] fn words_can_be_read_on_any_picture() {
        for pale in [false, true] { for c in [[255u8, 255, 255, 255], [0, 0, 0, 255], [0, 255, 255, 255], [60, 60, 60, 60], [0; 4]] {
            let mut p = c.to_vec();
            let k = veil([&p[..]], pale);
            dim(&mut p, k, pale);
            let lum = |p: &[u8]| (p[0] as f32 * 0.11 + p[1] as f32 * 0.59 + p[2] as f32 * 0.3) / (p[3] as f32 / 255.);
            assert_eq!(p[3], c[3]);
            assert!(p[..3].iter().all(|v| *v <= p[3]), "stays premultiplied: {p:?}");
            if c[3] > 0 { assert!(if pale { lum(&p) > 134. } else { lum(&p) < 153. }, "{c:?} {p:?}"); }
        } }
    }
}
