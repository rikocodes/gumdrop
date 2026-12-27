//! The card a Bluetooth device gets in the pill when it connects: a small model of it that turns, its name and how full it is.
use crate::{draw::*, image::Palette, model::{Kind, Model}, motion::{self, POP}, words::t, AMBER, WHITE};
use std::time::Instant;
use windows::core::Result;

pub const SIZE: (f32, f32) = (326., 124.);
/// Turns once around in this many seconds, which is drawn at every frame. Then it only sways.
const ARRIVES: f32 = 1.7;
const THING: f32 = 116.;
const SCALE: u32 = 63; const COUNT: u32 = 64; // names for the things that move, next to those in main.rs

/// A new one grows and counts again, also when another is still there.
pub fn start(m: &mut motion::Motion) { m.set(SCALE, 0, 0.6); m.set(COUNT, 0, 0.); }

pub struct Card { name: String, battery: Option<u8>, model: Model, since: Instant, turned: f32, mouse: Option<f32> }
impl Card {
    pub fn new(kind: Kind, name: String, battery: Option<u8>) -> Self { Self { name, battery, model: Model::new(kind), since: Instant::now(), turned: 0., mouse: None } }
    pub fn arrives(&self) -> bool { self.since.elapsed().as_secs_f32() < ARRIVES }
    /// The mouse over the card turns the thing. None when it left.
    pub fn mouse(&mut self, x: Option<f32>) { if let (Some(a), Some(b)) = (self.mouse, x) { self.turned += (b - a) * 0.014; } self.mouse = x; }
    /// `there` goes from 0 to 1 while the pill grows, `r` is the pill and `wide` how wide it will be.
    pub fn draw(&mut self, c: &mut Canvas, pal: Palette, r: (f32, f32), wide: f32, on_top: bool, there: f32) -> Result<()> {
        let (x, y) = ((r.0 - wide) / 2., if on_top { 0. } else { r.1 - SIZE.1 });
        let turn = self.turned + if c.motion.on { spin(self.since.elapsed().as_secs_f32()) } else { 0. };
        let px = (THING * c.last.1).round() as u32;
        let picture = c.bitmap(&self.model.draw(px, turn, pal.accent))?;
        let grown = c.motion.from(SCALE, 0, 0.6, 1., POP);
        let step = |n: f32| motion::ease_out((there - 0.3 - n * 0.12) / 0.4);
        c.clip(rect(0., 0., r.0, r.1), |c| {
            c.moved(grown, (x + 8. + THING / 2., y + SIZE.1 / 2.), (0., 0.), (there * 2. - 0.4).clamp(0., 1.), |c| c.picture(&picture, rect(x + 8., y + (SIZE.1 - THING) / 2., THING, THING), 0., 1.))?;
            let (left, long) = (x + 134., wide - 134. - 22.);
            let down = if self.battery.is_some() { y + 17. } else { y + 40. };
            let line = |c: &mut Canvas, n: f32, f: &mut dyn FnMut(&mut Canvas) -> Result<()>| { let a = step(n); if a <= 0. { return Ok(()) } c.moved(1., (0., 0.), (14. * (1. - a), 0.), a, |c| f(c)) };
            line(c, 0., &mut |c| c.text(&self.name, rect(left, down, long, 22.), Font { size: 15., bold: true, ..TEXT }, WHITE, 1.))?;
            line(c, 1., &mut |c| c.text(t("Connected"), rect(left, down + 20., long, 20.), TEXT, WHITE, 0.62))?;
            let Some(full) = self.battery else { return Ok(()) };
            let k = c.motion.from(COUNT, 0, 0., full as f32 / 100., (0.9, 0.)).clamp(0., 1.);
            let colour = if full <= 20 { AMBER } else { pal.accent };
            line(c, 2., &mut |c| {
                c.text(&format!("{:.0}%", k * 100.), rect(left, y + 60., long, 32.), Font { size: 24., bold: true, ..TEXT }, WHITE, 1.)?;
                c.fill(rect(left, y + 97., long, 6.), 3., WHITE, 0.14)?;
                c.fill(rect(left, y + 97., (long * k).max(6.), 6.), 3., colour, 1.)
            })
        })
    }
}
/// How far it is turned `s` seconds after it came.
fn spin(s: f32) -> f32 {
    let (left, sway) = ((1. - s / ARRIVES).max(0.), (s - ARRIVES * 0.7).max(0.));
    -5.6 * left.powi(3) + 0.22 * (sway * 1.1).sin() * sway.min(1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn turns_and_comes_to_rest() {
        assert!(spin(0.) < -5. && spin(ARRIVES).abs() < 0.2);
        assert!((0..600).map(|i| i as f32 / 60.).all(|s| s < 1.2 || (spin(s + 1. / 60.) - spin(s)).abs() < 0.02)); // no jump from one frame to the next
        let mut c = Card::new(Kind::Mouse, "a".into(), None);
        for x in [Some(10.), Some(20.), None, Some(90.)] { c.mouse(x); }
        assert!((c.turned - 0.14).abs() < 1e-4); // coming back from elsewhere does not turn it
    }
    /// What one frame of the whole card costs, and a picture of each device at 200%.
    #[test] #[ignore] fn card_cost() {
        use windows::Win32::Foundation::{HWND, RECT};
        let all = [(Kind::Headphones, "Studio headphones", Some(80)), (Kind::Buds, "My earbuds", Some(64)), (Kind::Speaker, "Kitchen speaker", Some(100)), (Kind::Mouse, "A mouse with quite a long name", Some(15)), (Kind::Keyboard, "Keyboard", Some(42)), (Kind::Gamepad, "Wireless Controller", Some(55)), (Kind::Phone, "Phone", None)];
        let mut c = Canvas::new(400, 52).unwrap();
        c.hold = true; c.motion.on = true;
        let pal = Palette { back: [0.08, 0.09, 0.12], accent: [0.35, 0.6, 1.] };
        for scale in [1., 1.5, 2.] {
            let at = RECT { left: 0, top: 0, right: (SIZE.0 * scale) as i32, bottom: (SIZE.1 * scale) as i32 };
            for (kind, name, full) in all {
                let mut card = Card::new(kind, name.into(), full);
                start(&mut c.motion);
                let frame = |c: &mut Canvas, card: &mut Card| { c.motion.step(0.016); c.paint(HWND::default(), at, 6., scale, |c| { c.ground(rect(0., 0., SIZE.0, SIZE.1), 28., 6., pal, None, None, &Default::default())?; card.draw(c, pal, SIZE, SIZE.0, false, 1.) }).unwrap() };
                let mut v: Vec<f64> = (0..120).map(|i| { card.since = Instant::now() - std::time::Duration::from_millis(16 * i); let t = Instant::now(); frame(&mut c, &mut card); t.elapsed().as_secs_f64() * 1000. }).collect();
                v.sort_by(f64::total_cmp);
                println!("{kind:?} at {}%: {:.2} ms a frame, slowest of 20 {:.2} ms", scale * 100., v[60], v[114]);
                if scale == 2. { card.since = Instant::now() - std::time::Duration::from_millis(1900); frame(&mut c, &mut card); c.save(&format!("target\\snap\\card-{kind:?}.bmp")); }
            }
        }
    }
}
