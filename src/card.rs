//! The card earbuds get in the pill when they connect: a small model of them that turns, their name and how full they are.
use crate::{draw::*, image::Palette, model::Model, motion::{self, POP}, words::t, AMBER, WHITE};
use std::time::Instant;
use windows::{core::Result, Win32::Graphics::Direct2D::ID2D1Bitmap};

pub const SIZE: (f32, f32) = (326., 124.);
/// Turns once around in this many seconds, which is drawn at every frame. Then it only sways.
const ARRIVES: f32 = 1.7;
const THING: f32 = 116.;
const SCALE: u32 = 63; const COUNT: u32 = 64; // names for the things that move, next to those in main.rs

/// A new one grows and counts again, also when another is still there.
pub fn start(m: &mut motion::Motion) { m.set(SCALE, 0, 0.6); m.set(COUNT, 0, 0.); }

/// The model as it was drawn last: how big, how far turned, in which colour, and when.
struct Drawn { picture: ID2D1Bitmap, px: u32, turn: f32, accent: [f32; 3], at: f32 }
pub struct Card { name: String, battery: Option<u8>, each: crate::airpods::Each, model: Model, since: Instant, turned: f32, mouse: Option<f32>, drawn: Option<Drawn> }
impl Card {
    pub fn new(name: String, battery: Option<u8>, each: crate::airpods::Each) -> Self { Self { model: Model::new(&name), name, battery, each, since: Instant::now(), turned: 0., mouse: None, drawn: None } }
    pub fn arrives(&self) -> bool { self.since.elapsed().as_secs_f32() < ARRIVES }
    fn turn(&self) -> f32 { self.turned + spin(self.since.elapsed().as_secs_f32()) }
    /// It has turned so far since the last picture that its edge is half a pixel further.
    pub fn moved(&self) -> bool { self.drawn.as_ref().is_none_or(|d| (self.turn() - d.turn).abs() * d.px as f32 > 1.) }
    /// The mouse over the card turns the thing. None when it left.
    pub fn mouse(&mut self, x: Option<f32>) { if let (Some(a), Some(b)) = (self.mouse, x) { self.turned += (b - a) * 0.014; } self.mouse = x; }
    /// `there` goes from 0 to 1 while the pill grows, `r` is the pill and `wide` how wide it will be.
    pub fn draw(&mut self, c: &mut Canvas, pal: Palette, r: (f32, f32), wide: f32, on_top: bool, there: f32) -> Result<()> {
        let (x, y) = ((r.0 - wide) / 2., if on_top { 0. } else { r.1 - SIZE.1 });
        let (turn, now) = (if c.motion.on { self.turn() } else { self.turned }, self.since.elapsed().as_secs_f32());
        let px = (THING * c.last.1).round() as u32;
        // A fast screen shows the pill more often than anyone sees the thing turn, so it keeps its picture for every other frame.
        let picture = match &self.drawn {
            Some(d) if d.px == px && d.accent == pal.accent && ((turn - d.turn).abs() * px as f32 <= 1. || (0. ..0.0125).contains(&(now - d.at))) => d.picture.clone(),
            _ => { let picture = c.bitmap(&self.model.draw(px, turn, pal.accent))?; self.drawn = Some(Drawn { picture: picture.clone(), px, turn, accent: pal.accent, at: now }); picture }
        };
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
            let colour = |full: u8| if full <= 20 { AMBER } else { pal.accent };
            if self.each.iter().any(|e| e.is_some()) {
                // Three columns: a name, how full, and a bar. A part that is not there keeps its place.
                let (one, grown) = ((long - 20.) / 3., k / (full.max(1) as f32 / 100.));
                return line(c, 2., &mut |c| {
                    for (i, (name, full)) in crate::airpods::NAMES.iter().zip(self.each).enumerate() {
                        let (x, part) = (left + i as f32 * (one + 10.), full.unwrap_or(0) as f32 / 100. * grown.min(1.));
                        c.text(t(name), rect(x, y + 60., one, 16.), Font { size: 11., ..TEXT }, WHITE, 0.62)?;
                        c.text(&full.map_or("\u{2014}".into(), |_| format!("{:.0}%", part * 100.)), rect(x, y + 74., one, 20.), Font { size: 14., bold: true, ..TEXT }, WHITE, if full.is_some() { 1. } else { 0.4 })?;
                        c.fill(rect(x, y + 98., one, 5.), 2.5, WHITE, 0.14)?;
                        if let Some(full) = full { c.fill(rect(x, y + 98., (one * part).max(5.), 5.), 2.5, colour(full), 1.)?; }
                    }
                    Ok(())
                })
            }
            line(c, 2., &mut |c| {
                c.text(&format!("{:.0}%", k * 100.), rect(left, y + 60., long, 32.), Font { size: 24., bold: true, ..TEXT }, WHITE, 1.)?;
                c.fill(rect(left, y + 97., long, 6.), 3., WHITE, 0.14)?;
                c.fill(rect(left, y + 97., (long * k).max(6.), 6.), 3., colour(full), 1.)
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
        let mut c = Card::new("a".into(), None, [None; 3]);
        for x in [Some(10.), Some(20.), None, Some(90.)] { c.mouse(x); }
        assert!((c.turned - 0.14).abs() < 1e-4); // coming back from elsewhere does not turn it
    }
    /// What a frame of the whole card costs on a screen of 60 and one of 144 pictures a second, and a picture of it at 200%.
    #[test] #[ignore] fn card_cost() {
        use windows::Win32::Foundation::{HWND, RECT};
        let mut c = Canvas::new(400, 52).unwrap();
        c.hold = true; c.motion.on = true;
        let pal = Palette { back: [0.08, 0.09, 0.12], accent: [0.35, 0.6, 1.] };
        for scale in [1., 1.5, 2.] { for rate in [60, 144] {
            let at = RECT { left: 0, top: 0, right: (SIZE.0 * scale) as i32, bottom: (SIZE.1 * scale) as i32 };
            let mut card = Card::new("My earbuds".into(), Some(64), [None; 3]);
            start(&mut c.motion);
            let (n, mut sum) = ((ARRIVES * rate as f32) as u32, 0.);
            for i in 0..n {
                card.since = Instant::now() - std::time::Duration::from_secs(1) * i / rate;
                let t = Instant::now();
                c.motion.step(1. / rate as f32);
                c.paint(HWND::default(), at, 6., scale, |c| { c.ground(rect(0., 0., SIZE.0, SIZE.1), 28., 6., pal, None, None, &Default::default())?; card.draw(c, pal, SIZE, SIZE.0, false, 1.) }).unwrap();
                sum += t.elapsed().as_secs_f64() * 1000.;
            }
            println!("{}% at {rate} Hz: {:.2} ms a frame, {:.1}% of one core", scale * 100., sum / n as f64, sum / ARRIVES as f64 / 10.);
        } }
        // Both kinds from all around.
        for name in ["My earbuds", "AirPods Pro"] { for n in 0..6 {
            let mut card = Card::new(name.into(), Some(64), if n % 2 == 1 { [Some(65), Some(15), Some(100)] } else { [None; 3] });
            card.turned = n as f32 * std::f32::consts::TAU / 6. - spin(3.); card.since = Instant::now() - std::time::Duration::from_secs(3);
            c.motion.set(SCALE, 0, 1.); c.motion.set(COUNT, 0, 0.64);
            let at = RECT { left: 0, top: 0, right: (SIZE.0 * 2.) as i32, bottom: (SIZE.1 * 2.) as i32 };
            c.paint(HWND::default(), at, 6., 2., |c| { c.ground(rect(0., 0., SIZE.0, SIZE.1), 28., 6., pal, None, None, &Default::default())?; card.draw(c, pal, SIZE, SIZE.0, false, 1.) }).unwrap();
            c.save(&format!("target\\snap\\turn-{}-{n}.bmp", &name[..2]));
        } }
    }
}
