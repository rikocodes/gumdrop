//! What opens from a reading next to the clock: only that one thing, with everything that is known about it. It stands in the window of the board.
use crate::{board::{self, icons}, search::Action, draw::*, image::Palette, motion::{POP, TOUCH}, words::t};
use windows::core::Result;

pub const WIDTH: f32 = 320.;
const PAD: f32 = 16.;
const ROOM: f32 = WIDTH - PAD * 2.;
const GRAPH: f32 = 56.;
const LINK: f32 = 46.;
const WHITE: [f32; 3] = [1.; 3];
const TICK: u32 = 1; const HOVER: u32 = 2;

/// What a click on a line does. `Run` is anything the search can do too, and a countdown goes away with a right click.
#[derive(Clone, PartialEq, Debug)]
pub enum Act { Open(String), Breaks(u32), Run(Action), Plan(u128), Output(String), Bright(f32), Mute, Pomodoro, Countdown(usize), Habit(usize), Water(i32), Speed, Empty, Alerts, Key(&'static str), Forget(&'static str) }
/// A line: what it is, how much, more about it below, and how full it is. A to-do has its place in the list, and whether it is done.
/// A link has the width of the card for its name, on two lines if it needs them.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Row { pub name: String, pub text: String, pub note: String, pub part: Option<f32>, pub todo: Option<(usize, bool)>, pub act: Option<Act> }
impl Row {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self { Self { name: name.into(), text: text.into(), ..Default::default() } }
    fn tall(&self) -> f32 { if matches!(self.act, Some(Act::Open(_))) { return LINK } 28. + if self.note.is_empty() { 0. } else { 18. } + if self.part.is_some() { 10. } else { 0. } }
}
/// `name` is the one in the settings. `past` is drawn as bars from 0 to 1, with `under` below them.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Details { pub name: String, pub title: String, pub big: String, pub note: String, pub part: Option<f32>, pub past: Vec<f32>, pub under: Vec<String>, pub rows: Vec<Row> }

/// Where a full bar is nothing to look out for.
const CALM: [&str; 6] = ["day progress", "month progress", "year progress", "volume", "brightness", "pomodoro"];
impl Details {
    /// Where the note, the bar, the graph and the first row start, and the end of it all.
    fn tops(&self) -> [f32; 5] {
        let note = 38. + if self.big.is_empty() { 0. } else { 30. };
        let part = note + if self.note.is_empty() { 0. } else { 20. };
        let past = part + if self.part.is_some() { 14. } else { 0. };
        let rows = past + if self.past.is_empty() { 0. } else { GRAPH + 12. + if self.under.is_empty() { 0. } else { 18. } };
        [note, part, past, rows, rows + self.rows.iter().map(Row::tall).sum::<f32>() + 12.]
    }
    pub fn height(&self) -> f32 { self.tops()[4] }
    fn places(&self) -> impl Iterator<Item = (&Row, Rect)> { let mut y = self.tops()[3]; self.rows.iter().map(move |r| { let at = rect(PAD, y, ROOM, r.tall()); y = at.bottom; (r, at) }) }
    /// The to-do or the line under the mouse.
    pub fn hit(&self, x: f32, y: f32) -> board::Hit { self.places().enumerate().find(|p| inside(&p.1.1, x, y)).map_or(board::Hit::None, |(i, (r, _))| match r.todo { Some(t) => board::Hit::Todo(t.0), None if r.act.is_some() => board::Hit::Line(i), None => board::Hit::None }) }
    pub fn draw(&self, c: &mut Canvas, pal: Palette, hover: board::Hit) -> Result<()> {
        let ([note, part, past, ..], small) = (self.tops(), Font { size: 12., ..TEXT });
        c.plate(rect(0., 0., WIDTH, self.height()), 24., crate::SHADE, pal)?;
        c.text(&self.title, rect(PAD, 12., ROOM, 20.), Font { bold: true, ..TEXT }, WHITE, 0.8)?;
        if matches!(hover, board::Hit::Todo(_)) || matches!(hover, board::Hit::Line(i) if matches!(self.rows.get(i).map(|r| &r.act), Some(Some(Act::Countdown(_) | Act::Habit(_))))) { let s = t("Right-click removes"); let w = c.width(s, small); c.text(s, rect(WIDTH - PAD - w, 12., w + 4., 20.), small, WHITE, 0.6)?; }
        c.text(&self.big, rect(PAD, 34., ROOM, 32.), Font { size: 22., bold: true, ..TEXT }, WHITE, 1.)?;
        c.text(&self.note, rect(PAD, note, ROOM, 18.), small, WHITE, 0.65)?;
        let bar = |c: &mut Canvas, y: f32, k: f32| { c.fill(rect(PAD, y, ROOM, 5.), 2.5, WHITE, 0.15)?; c.fill(rect(PAD, y, (ROOM * k.clamp(0., 1.)).max(5.), 5.), 2.5, if k > 0.9 && !CALM.contains(&self.name.as_str()) { crate::AMBER } else { pal.accent }, 1.) };
        if let Some(k) = self.part { bar(c, part + 3., k)?; }
        let step = ROOM / self.past.len().max(1) as f32;
        for (i, v) in self.past.iter().enumerate() {
            let (tall, gap) = ((v.clamp(0., 1.) * GRAPH).max(2.), if self.under.is_empty() { 1.5 } else { 10. });
            c.fill(rect(PAD + i as f32 * step + gap / 2., past + 4. + GRAPH - tall, step - gap, tall), 2., pal.accent, 0.9)?;
            if let Some(s) = self.under.get(i) { c.text(s, rect(PAD + i as f32 * step, past + 6. + GRAPH, step, 18.), Font { size: 11., centre: true, ..TEXT }, WHITE, 0.6)?; }
        }
        let over = self.places().enumerate().find(|(i, p)| hover == board::Hit::Line(*i) || p.0.todo.is_some_and(|t| hover == board::Hit::Todo(t.0)));
        c.glow(HOVER, over.map(|(_, p)| rect(p.1.left - 6., p.1.top, ROOM + 12., if p.0.todo.is_some() { 28. } else { p.1.bottom - p.1.top })), 8., WHITE, 0.08)?;
        for (r, at) in self.places() {
            if let Some(Act::Open(_)) = r.act {
                let (a, b) = split(&r.name, |s| c.width(s, TEXT) <= ROOM);
                let top = at.top + if b.is_empty() { 13. } else { 4. };
                c.text(a, rect(PAD, top, ROOM + 2., 20.), TEXT, WHITE, 0.95)?;
                c.text(b, rect(PAD, top + 18., ROOM, 20.), TEXT, WHITE, 0.95)?;
                continue
            }
            let mut left = PAD;
            if let Some((i, done)) = r.todo {
                let (k, b) = (c.motion.to(TICK, i as isize, done as u8 as f32, if done { POP } else { TOUCH }), rect(PAD, at.top + 6., 16., 16.));
                c.fill(b, 5., WHITE, 0.16)?;
                if k > 0.02 { c.moved(k, (b.left + 8., b.top + 8.), (0., 0.), 1., |c| { c.fill(b, 5., pal.accent, 1.)?; c.text("\u{E73E}", b, icons(10.), pal.back, 1.) })?; }
                left += 26.;
            }
            let strong = Font { bold: r.todo.is_none(), ..TEXT };
            let w = c.width(&r.text, strong);
            c.text(&r.name, rect(left, at.top, WIDTH - PAD - left - w - 12., 28.), TEXT, WHITE, if r.todo.is_some_and(|t| t.1) { 0.45 } else { 0.9 })?;
            c.text(&r.text, rect(WIDTH - PAD - w, at.top, w + 4., 28.), strong, WHITE, 1.)?;
            c.text(&r.note, rect(PAD, at.top + 22., ROOM, 18.), small, WHITE, 0.6)?;
            if let Some(k) = r.part { bar(c, at.bottom - 9., k)?; }
        }
        Ok(())
    }
}

/// Breaks a line at the last space where the first part still fits.
fn split(s: &str, mut fits: impl FnMut(&str) -> bool) -> (&str, &str) {
    if fits(s) { return (s, "") }
    // Chinese has no spaces, and may break anywhere.
    let all: Vec<usize> = if s.contains(' ') { s.match_indices(' ').map(|m| m.0).collect() } else { s.char_indices().map(|m| m.0).collect() };
    let at = all.into_iter().rev().find(|i| fits(&s[..*i])).unwrap_or(0);
    (&s[..at], s[at..].trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn todo(i: usize) -> Row { Row { todo: Some((i, false)), ..Row::new("a", "") } }
    #[test] fn two_lines() {
        let at = |s: &'static str, n: usize| split(s, |p| p.chars().count() <= n);
        assert_eq!((at("one two three", 20), at("one two three", 8), at("\u{4E00}\u{4E8C}\u{4E09}", 2), at("unbreakable word", 3)), (("one two three", ""), ("one two", "three"), ("\u{4E00}\u{4E8C}", "\u{4E09}"), ("", "unbreakable word")));
        let d = Details { rows: vec![Row::new("a", ""), Row { act: Some(Act::Open("x".into())), ..Row::new("b", "") }], ..Default::default() };
        let all: Vec<_> = d.places().map(|p| p.1).collect();
        assert_eq!([0, 1].map(|i| d.hit(PAD + 5., all[i].top + 5.)), [board::Hit::None, board::Hit::Line(1)]);
    }
    #[test] fn finds_the_todo() {
        let d = Details { rows: vec![todo(4), Row { note: "n".into(), part: Some(0.5), ..Row::new("b", "") }, todo(7)], ..Default::default() };
        let all: Vec<_> = d.places().map(|p| p.1).collect();
        let hit = |i: usize| d.hit(PAD + 5., all[i].top + 5.);
        assert_eq!([hit(0), hit(1), hit(2), d.hit(PAD + 5., 5.)], [board::Hit::Todo(4), board::Hit::None, board::Hit::Todo(7), board::Hit::None]);
        assert_eq!((all[1].bottom - all[1].top, d.height()), (56., all[2].bottom + 12.));
    }
}
