//! Draws a device as a small solid thing that turns. The shapes and their light come from models\make.py; the drawing runs on the processor, like everything in the bar.
use crate::image::Image;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Headphones, Buds, Speaker, Mouse, Keyboard, Gamepad, Phone }
use Kind::*;
impl Kind {
    /// What a Bluetooth device looks like, from the sign the lists show for it. Windows does not tell earbuds from headphones, but their names often do.
    pub fn of(sign: &str, name: &str) -> Option<Self> {
        let name = name.to_lowercase();
        Some(match sign {
            "\u{E7F6}" => if ["bud", "pod", "ear", "airdot", "freeclip", "tws"].iter().any(|w| name.contains(w)) && !["over-ear", "on-ear"].iter().any(|w| name.contains(w)) { Buds } else { Headphones },
            "\u{E7F5}" => Speaker, "\u{E962}" => Mouse, "\u{E92E}" => Keyboard, "\u{E7FC}" => Gamepad, "\u{E8EA}" => Phone, _ => return None,
        })
    }
    fn bytes(self) -> &'static [u8] {
        match self { Headphones => include_bytes!("models/headphones.bin"), Buds => include_bytes!("models/buds.bin"), Speaker => include_bytes!("models/speaker.bin"), Mouse => include_bytes!("models/mouse.bin"), Keyboard => include_bytes!("models/keyboard.bin"), Gamepad => include_bytes!("models/gamepad.bin"), Phone => include_bytes!("models/phone.bin") }
    }
    /// How it stands when it comes to rest: turned, and tipped towards you, in radians.
    fn pose(self) -> (f32, f32) { match self { Headphones => (0.55, 0.16), Buds => (0.35, 0.20), Speaker => (0.50, 0.20), Mouse => (0.60, 0.62), Keyboard => (0.42, 0.72), Gamepad => (0.35, 0.80), Phone => (0.50, 0.12) } }
}
const LIGHTS: &[u8] = include_bytes!("models/lights.bin"); // four pictures of a ball, one for each material
const BALL: usize = 64;
const GLOW: u8 = 4; // the material that has the accent colour instead
const FAR: f32 = 4.4; // from the eye to the middle, where the thing is 1 from its middle to its furthest corner
const FINE: usize = 2; // samples across a pixel

struct Point { at: [f32; 3], out: [f32; 3], open: f32, of: u8 }
/// A point on the screen: where, how near, where its light is in the picture of the ball, and how much of it arrives.
#[derive(Clone, Copy, Default)]
struct Spot { x: f32, y: f32, near: f32, u: f32, v: f32, open: f32 }
pub struct Model { points: Vec<Point>, faces: Vec<[u16; 3]>, pose: (f32, f32), low: f32, spots: Vec<Spot>, near: Vec<f32>, fine: Vec<[u8; 4]> }
impl Model {
    pub fn new(kind: Kind) -> Self {
        let b = kind.bytes();
        let n = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let (points, faces) = (n(0) as usize, n(2) as usize);
        let end = 4 + points * 12;
        let points: Vec<Point> = b[4..end].chunks_exact(12).map(|p| Point { at: [0, 2, 4].map(|i| i16::from_le_bytes([p[i], p[i + 1]]) as f32 / 32767.), out: [6, 7, 8].map(|i| p[i] as i8 as f32 / 127.), open: p[9] as f32 / 255., of: p[10] }).collect();
        let low = points.iter().fold(0f32, |a, p| a.min(p.at[1]));
        Self { points, faces: (0..faces).map(|f| [0, 2, 4].map(|i| n(end + f * 6 + i))).collect(), pose: kind.pose(), low, spots: vec![], near: vec![], fine: vec![] }
    }
    /// A picture of `size` pixels, turned by `turn` from how it rests.
    pub fn draw(&mut self, size: u32, turn: f32, accent: [f32; 3]) -> Image {
        let (size, wide) = (size as usize, size as usize * FINE);
        let ((ys, yc), (ps, pc)) = ((self.pose.0 + turn).sin_cos(), self.pose.1.sin_cos());
        let spin = |p: [f32; 3]| { let (x, z) = (p[0] * yc + p[2] * ys, p[2] * yc - p[0] * ys); [x, p[1] * pc - z * ps, z * pc + p[1] * ps] };
        let (half, zoom) = (wide as f32 / 2., wide as f32 / 2. * (FAR * FAR - 1.).sqrt() * 0.97);
        self.spots.clear();
        self.spots.extend(self.points.iter().map(|p| {
            let (at, out) = (spin(p.at), spin(p.out));
            let near = 1. / (FAR - at[2]);
            let (x, y) = (at[0] * near, at[1] * near);
            // The ball was seen from far away, and this from close by, so a flat side is not one flat colour.
            let (u, v) = (out[0] - x * out[2] * 1.6, out[1] - y * out[2] * 1.6);
            let k = 0.97 / (u * u + v * v).sqrt().max(0.97);
            Spot { x: half + x * zoom, y: half - y * zoom, near, u: (u * k * 0.5 + 0.5) * (BALL - 1) as f32, v: (0.5 - v * k * 0.5) * (BALL - 1) as f32, open: 0.22 + 0.78 * p.open }
        }));
        self.near.clear(); self.near.resize(wide * wide, 0.);
        self.fine.clear(); self.fine.resize(wide * wide, [0; 4]);
        for f in &self.faces {
            let [a, b, c] = f.map(|i| self.spots[i as usize]);
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area >= -1e-3 { continue } // seen from behind
            let of = self.points[f[0] as usize].of;
            let light = if of < GLOW { &LIGHTS[of as usize * BALL * BALL * 3..][..BALL * BALL * 3] } else { &[] };
            let (l, r) = ((a.x.min(b.x).min(c.x) - 0.5).ceil().max(0.) as usize, ((a.x.max(b.x).max(c.x) - 0.5).floor() + 1.).clamp(0., wide as f32) as usize);
            let (t, d) = ((a.y.min(b.y).min(c.y) - 0.5).ceil().max(0.) as usize, ((a.y.max(b.y).max(c.y) - 0.5).floor() + 1.).clamp(0., wide as f32) as usize);
            let k = 1. / area;
            // How much of `b` and of `c` there is at a place, and how that changes one step to the right.
            let (sb, sc) = ((c.y - a.y) * k, -(b.y - a.y) * k);
            let mix = |f: fn(&Spot) -> f32, wb: f32, wc: f32| { let v = f(&a); v + (f(&b) - v) * wb + (f(&c) - v) * wc };
            for y in t..d {
                let (dx, dy) = (l as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y);
                let (mut wb, mut wc) = ((dx * (c.y - a.y) - dy * (c.x - a.x)) * k, (dy * (b.x - a.x) - dx * (b.y - a.y)) * k);
                for i in y * wide + l..y * wide + r {
                    if wb >= 0. && wc >= 0. && wb + wc <= 1. {
                        let near = mix(|s| s.near, wb, wc);
                        if near > self.near[i] {
                            self.near[i] = near;
                            let open = mix(|s| s.open, wb, wc);
                            let c = if of < GLOW { sample(light, mix(|s| s.u, wb, wc), mix(|s| s.v, wb, wc)) } else { accent.map(|c| (c * 0.85 + 0.15) * 255.) };
                            let c = c.map(|c| (c * open) as u8);
                            self.fine[i] = [c[2], c[1], c[0], 255];
                        }
                    }
                    wb += sb; wc += sc;
                }
            }
        }
        let mut out = Image { w: size as u32, h: size as u32, bgra: vec![0; size * size * 4] };
        self.shadow(&mut out, (ys, yc), (ps, pc));
        for y in 0..size { for x in 0..size {
            let mut sum = [0u32; 4];
            for j in 0..FINE { for p in &self.fine[(y * FINE + j) * wide + x * FINE..][..FINE] { for n in 0..4 { sum[n] += p[n] as u32; } } }
            if sum[3] == 0 { continue }
            let all = (FINE * FINE) as u32;
            let p = &mut out.bgra[(y * size + x) * 4..][..4];
            let under = 255 - sum[3] / all;
            for n in 0..4 { p[n] = (sum[n] / all + p[n] as u32 * under / 255) as u8; }
        } }
        out
    }
    /// A soft shadow on the ground it floats above, as wide as the thing is from here.
    fn shadow(&self, out: &mut Image, (ys, yc): (f32, f32), (ps, pc): (f32, f32)) {
        let size = out.w as f32;
        let (mut wide, mut deep) = (0f32, 0f32);
        for p in self.points.iter().step_by(7) { wide = wide.max((p.at[0] * yc + p.at[2] * ys).abs()); deep = deep.max((p.at[2] * yc - p.at[0] * ys).abs()); }
        let low = self.low - 0.10;
        let zoom = size / 2. * (FAR * FAR - 1.).sqrt() * 0.97 / (FAR - low * ps);
        let (cy, rx, ry) = (size / 2. - low * pc * zoom, wide * zoom * 1.05, (deep * ps * zoom).max(size * 0.045) * 1.1);
        for y in (cy - ry).max(0.) as usize..((cy + ry) as usize + 1).min(out.h as usize) { for x in 0..out.w as usize {
            let (a, b) = ((x as f32 + 0.5 - size / 2.) / rx, (y as f32 + 0.5 - cy) / ry);
            let k = (1. - a * a - b * b).max(0.);
            out.bgra[(y * out.w as usize + x) * 4 + 3] = (k * k * 105.) as u8;
        } }
    }
}
/// The colour between four points of the picture of the ball.
#[inline] fn sample(light: &[u8], u: f32, v: f32) -> [f32; 3] {
    let (x, y) = ((u as usize).min(BALL - 2), (v as usize).min(BALL - 2));
    let (fx, fy) = (u - x as f32, v - y as f32);
    let i = (y * BALL + x) * 3;
    let (a, b) = (&light[i..i + 6], &light[i + BALL * 3..i + BALL * 3 + 6]);
    [0, 1, 2].map(|n| { let (t, d) = (a[n] as f32 + (a[n + 3] as f32 - a[n] as f32) * fx, b[n] as f32 + (b[n + 3] as f32 - b[n] as f32) * fx); t + (d - t) * fy })
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Kind; 7] = [Headphones, Buds, Speaker, Mouse, Keyboard, Gamepad, Phone];
    #[test] fn whole_and_inside_the_picture() {
        for k in ALL {
            let mut m = Model::new(k);
            assert!(m.faces.iter().flatten().all(|i| (*i as usize) < m.points.len()) && m.points.iter().all(|p| p.of <= GLOW), "{k:?}");
            for t in 0..12 {
                let i = m.draw(96, t as f32 * 0.5236, [1., 0., 0.]);
                let solid = i.bgra.chunks_exact(4).filter(|p| p[3] == 255).count();
                assert!(solid > 96 * 96 / 20, "{k:?} {t}: {solid}");
                assert!((0..96).all(|n| [n * 4 + 3, (n * 96) * 4 + 3, (n * 96 + 95) * 4 + 3].iter().all(|p| i.bgra[*p] < 255)), "{k:?} {t} is cut off");
            }
        }
    }
    #[test] fn kinds() {
        let of = |s, n| Kind::of(s, n);
        assert_eq!((of("\u{E7F6}", "Galaxy Buds2"), of("\u{E7F6}", "WH-1000XM5"), of("\u{E7F6}", "Over-Ear 700"), of("\u{E962}", ""), of("\u{E702}", "x")), (Some(Buds), Some(Headphones), Some(Headphones), Some(Mouse), None));
    }
    /// What one picture costs, and all of them side by side in target\models.bmp: cargo test --release model_cost -- --ignored --nocapture
    #[test] #[ignore] fn model_cost() {
        let size = 224;
        let (w, h) = (size * 7, size * 4);
        let mut all = vec![0u8; w * h * 4];
        for p in all.chunks_exact_mut(4) { p.copy_from_slice(&[44, 34, 30, 255]); }
        for (n, k) in ALL.into_iter().enumerate() {
            let t = std::time::Instant::now();
            let mut m = Model::new(k);
            let load = t.elapsed();
            for px in [112, 168, 224] {
                let mut v: Vec<f64> = (0..200).map(|i| { let t = std::time::Instant::now(); std::hint::black_box(m.draw(px, i as f32 * 0.0314, [0.3, 0.6, 1.])); t.elapsed().as_secs_f64() * 1000. }).collect();
                v.sort_by(f64::total_cmp);
                println!("{k:?} {px} px: {:.2} ms, slowest of 20 {:.2} ms (loads in {load:?})", v[100], v[190]);
            }
            for r in 0..4 {
                let i = m.draw(size as u32, r as f32 * 1.57, [0.3, 0.6, 1.]);
                for y in 0..size { for x in 0..size { let (s, d) = ((y * size + x) * 4, ((r * size + y) * w + n * size + x) * 4); let a = 255 - i.bgra[s + 3] as u32; for c in 0..3 { all[d + c] = (i.bgra[s + c] as u32 + all[d + c] as u32 * a / 255) as u8; } } }
            }
        }
        let mut f = vec![0x42, 0x4D]; f.extend((54 + all.len() as u32).to_le_bytes()); f.extend([0; 4]); f.extend(54u32.to_le_bytes()); f.extend(40u32.to_le_bytes()); f.extend((w as i32).to_le_bytes()); f.extend((-(h as i32)).to_le_bytes()); f.extend([1, 0, 32, 0]); f.extend([0; 24]); f.extend(&all);
        std::fs::write("target\\models.bmp", f).unwrap();
    }
}
