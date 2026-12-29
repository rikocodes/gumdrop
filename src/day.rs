//! What the pill shows when you rest on it: what is next, what is left to do, and the files you kept.
use crate::words::{self, f, t};
use crate::{board::{self, due_at_end, Card}, clock, calendar::{civil, weekday, Event, DAY}, draw::*, image::Palette, motion::{ease_out, FOLD, GLIDE, POP, TOUCH}, notes::Note, stash, store::{Settings, Todo}};
use std::collections::HashMap;
use windows::core::Result;

const PAD: f32 = 12.;
const LINE: f32 = 28.;
const CELL: f32 = 44.;
const PER_ROW: usize = 8;
const MOST: usize = 3; // events, and to-dos
const NOTES: usize = 6;
const GAP: f32 = 8.;
const TILE: f32 = 54.;
const WEEK: f32 = 50.;
pub const HEAD: f32 = 50.; // the greeting and the clock
const QUICK: [u32; 3] = [5, 15, 30]; // minutes
const WHITE: [f32; 3] = [1.; 3];
pub const MUTED: &str = "\u{F781}"; // a microphone with a line through it
// Names for the things that move. The pill's own end at 24.
const HOVER: u32 = 30; const TICK: u32 = 31; const STRIKE: u32 = 32; const RISE: u32 = 33; const TIP: u32 = 34; const CLOCK: u32 = 35; const CHIP: u32 = 36; const CHOSEN: u32 = 37; const TYPE: u32 = 38; const SAYS: u32 = 40; const CROSS: u32 = 44;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Row { Head, Hours, Timer(u32), Stop, Focus, Mic, Notes, Layouts, WeekDay(i64), Event(usize), More, Empty, Add, Dismiss(usize), Note(usize), Clear, Todo(usize), File(usize), Tip, Back(u8) }
impl Row { pub fn clicks(self) -> bool { !matches!(self, Row::Head | Row::Hours | Row::Event(_) | Row::More | Row::Empty | Row::Tip | Row::Back(_)) } }
/// Read once when the pill opens, so a to-do that is ticked does not jump away from under the mouse.
#[derive(Default)]
pub struct Day {
    events: Vec<(String, String)>, more: usize, dots: [usize; 7], todos: Vec<usize>, pub weather: Card,
    /// The next hours of weather: the minute since 1970 there, a small picture and the degrees.
    pub hours: Vec<board::Hour>,
    /// The day picked in the week, the first day of that week, and today.
    pub day: i64, week: i64, today: i64,
    /// The list of messages instead of the calendar, and what is being typed.
    pub list: bool, pub typing: Option<String>,
}
/// What the rows depend on besides the day itself. `song` is where the music ends, or 0.
#[derive(Clone, Copy, Default)]
pub struct Shape { pub files: usize, pub song: f32, pub notes: usize, pub counting: bool, pub focus: bool, pub mic: bool, pub tight: bool }
/// Everything drawing needs. `left` is the countdown and how much of it is left, from 1 to 0.
pub struct View<'a> { pub set: &'a Settings, pub pal: Palette, pub icons: &'a HashMap<String, Option<ID2D1Bitmap>>, pub notes: &'a [Note], pub open: f32, pub hover: Option<Row>, pub now: i64, pub left: Option<(String, f32)>, pub focus: bool, pub counting: &'static str, pub used: &'a str, pub muted: bool }
impl Day {
    pub fn new(events: &[Event], s: &Settings, now: i64) -> Self {
        let today = now.div_euclid(DAY);
        let mut d = Self { day: today, today, week: today - weekday(today), ..Default::default() };
        d.left(s);
        d.next(events, now);
        d
    }
    pub fn left(&mut self, s: &Settings) { self.todos = (0..s.todos.len()).filter(|i| !s.todos[*i].done).take(MOST).collect(); }
    /// Today shows the next few events of the coming days, any other day its own.
    pub fn next(&mut self, events: &[Event], now: i64) {
        let (today, day) = (now.div_euclid(DAY), self.day);
        let on = |e: &Event, d: i64| e.start < (d + 1) * DAY && e.end > d * DAY;
        self.today = today;
        self.dots = std::array::from_fn(|i| events.iter().filter(|e| on(e, self.week + i as i64)).count());
        let shown: Vec<&Event> = events.iter().filter(|e| if day == today { e.end > now && e.start < (today + 7) * DAY } else { on(e, day) }).collect();
        self.more = shown.iter().filter(|e| on(e, day)).count().saturating_sub(MOST);
        self.events = shown.into_iter().take(MOST).map(|e| {
            let start = e.start.div_euclid(DAY);
            let name = words::short_day(weekday(start) as usize);
            let time = clock::at(e.start.rem_euclid(DAY));
            let when = if day != today { if start < day && e.end < (day + 1) * DAY { f("to {}", &[&clock::at(e.end.rem_euclid(DAY))]) } else if e.all_day || start < day { t("All day").into() } else { time } }
                else { match (e.all_day, start <= today) { (true, true) => t("Today").into(), (true, false) => name.into(), _ if e.start <= now => t("Now").into(), (_, true) => time, _ => format!("{name} {time}") } };
            (when, e.title.clone())
        }).collect();
    }
    /// Where everything goes in a pill `w` wide, and how tall that is. Things to click come before what they lie on.
    pub fn rows(&self, s: Shape, w: f32) -> (Vec<(Row, Rect)>, f32) {
        let wide = w - PAD * 2.;
        let (half, mut v, mut y) = ((wide - GAP) / 2., vec![(Row::Head, rect(PAD, 8., wide, HEAD - 8.))], if s.song > 0. { s.song } else { HEAD + 4. });
        let right = PAD + half + GAP;
        if !s.tight && !self.hours.is_empty() { v.push((Row::Hours, rect(PAD, y, wide, TILE))); y += TILE + GAP; }
        if s.mic { v.push((Row::Mic, rect(PAD, y, wide, TILE))); y += TILE + GAP; }
        let (counting, focus) = (s.counting && !s.focus, s.counting && s.focus);
        if !counting { v.extend(QUICK.iter().enumerate().map(|(i, m)| (Row::Timer(*m), rect(PAD + 10. + i as f32 * 52., y + 26., 48., 22.)))); }
        v.push((if counting { Row::Stop } else { Row::Back(0) }, rect(PAD, y, half, TILE)));
        v.push((if focus { Row::Stop } else { Row::Focus }, rect(right, y, half, TILE)));
        y += TILE + GAP;
        if !s.tight {
            v.push((Row::Notes, rect(PAD, y, half, TILE)));
            v.push((Row::Layouts, rect(right, y, half, TILE)));
            y += TILE + GAP;
        }
        let (top, x, inner) = (y, PAD + 6., wide - 12.);
        y += 6.;
        if self.list {
            for i in 0..s.notes.min(NOTES) { v.push((Row::Dismiss(i), rect(x + inner - 32., y, 32., 32.))); v.push((Row::Note(i), rect(x, y, inner, 32.))); y += 32.; }
            if s.notes == 0 { v.push((Row::Empty, rect(x, y, inner, 32.))); y += 32.; } else { v.push((Row::Clear, rect(x, y + 4., inner, 28.))); y += 32.; }
        } else {
            if !s.tight {
                v.extend((0..7).map(|i| (Row::WeekDay(self.week + i as i64), rect(x + i as f32 * inner / 7., y, inner / 7., WEEK))));
                y += WEEK + 4.;
            }
            for i in 0..self.events.len() { v.push((Row::Event(i), rect(x, y, inner, LINE))); y += LINE; }
            if self.events.is_empty() { v.push((Row::Empty, rect(x, y, inner, LINE))); y += LINE; }
            if self.more > 0 { v.push((Row::More, rect(x, y, inner, 20.))); y += 20.; }
            v.push((Row::Add, rect(x, y + 4., inner, 30.)));
            y += 34.;
        }
        y += 6.;
        v.push((Row::Back(1), rect(PAD, top, wide, y - top)));
        if !self.todos.is_empty() { y += 6.; }
        for i in &self.todos { v.push((Row::Todo(*i), rect(PAD, y, wide, LINE))); y += LINE; }
        if s.files > 0 {
            y += 6.;
            let side = (wide - CELL * PER_ROW as f32) / 2.;
            v.extend((0..s.files).map(|i| (Row::File(i), rect(PAD + side + (i % PER_ROW) as f32 * CELL, y + (i / PER_ROW) as f32 * CELL, CELL, CELL))));
            y += s.files.div_ceil(PER_ROW) as f32 * CELL;
            v.push((Row::Tip, rect(PAD, y, wide, 20.)));
            y += 20.;
        }
        (v, y + if s.files > 0 { 8. } else { PAD })
    }
    pub fn draw(&self, c: &mut Canvas, v: &View, rows: &[(Row, Rect)]) -> Result<()> {
        let shown = |r: &Row| matches!(r, Row::Back(_) | Row::Hours | Row::Stop | Row::Focus | Row::Mic | Row::Notes | Row::Layouts);
        // Each line follows the one before it, but a long list does not keep you waiting.
        let come = |r: &Rect| { let n = (r.top / 60.).min(7.); let a = ease_out((v.open - 0.22 - n * 0.055) / 0.38); (a, 10. * (1. - a)) };
        for (row, r) in rows.iter().filter(|r| shown(&r.0)) {
            let (a, by) = come(r);
            if a > 0. { c.moved(1., (0., 0.), (0., by), a, |c| c.fill(*r, 12., WHITE, if *row == Row::Back(1) { 0.05 } else { 0.075 }))?; }
        }
        let over = rows.iter().find(|r| Some(r.0) == v.hover).map(|r| r.1);
        c.glow(HOVER, over, if over.is_some_and(|r| r.bottom - r.top > 40. && r.right - r.left > 100.) { 12. } else { 9. }, WHITE, 0.09)?;
        for (row, r) in rows {
            let (a, by) = come(r);
            if a > 0. { c.moved(1., (0., 0.), (0., by), a, |c| self.row(c, v, *row, *r))?; }
        }
        Ok(())
    }
    /// A small sign and a name, with what it says below.
    fn tile(c: &mut Canvas, r: Rect, sign: &str, name: &str, side: &str, says: Option<(u32, &str, f32)>, accent: [f32; 3]) -> Result<()> {
        let small = Font { size: 12., ..TEXT };
        c.text(sign, rect(r.left + 10., r.top + 5., 16., 20.), Font { size: 12., icons: true, centre: true, bold: false }, accent, 0.95)?;
        c.text(name, rect(r.left + 32., r.top + 5., r.right - r.left - 40., 20.), small, WHITE, 0.7)?;
        let w = c.width(side, small);
        c.text(side, rect(r.right - w - 12., r.top + 5., w + 4., 20.), small, WHITE, 0.5)?;
        if let Some((id, t, a)) = says { c.roll(id, t, rect(r.left + 12., r.top + 25., r.right - r.left - 22., 22.), Font { bold: true, ..TEXT }, WHITE, a)?; }
        Ok(())
    }
    fn row(&self, c: &mut Canvas, v: &View, row: Row, r: Rect) -> Result<()> {
        let (small, w, pal, s) = (Font { size: 12., ..TEXT }, r.right - r.left, v.pal, v.set);
        let centre = Font { centre: true, ..small };
        match row {
            Row::Head => {
                let (minute, (_, m, d)) = (v.now.rem_euclid(DAY), civil(self.today));
                let hello = match minute / 60 { 5..=11 => t("Good morning"), 12..=17 => t("Good afternoon"), _ => t("Good evening") };
                c.text(hello, rect(r.left + 6., r.top, w - 110., 22.), Font { size: 15., bold: true, ..TEXT }, WHITE, 1.)?;
                let mut says = words::full_date(weekday(self.today) as usize, d, m as usize - 1, true, false);
                if !self.weather.text.is_empty() { says += &format!("  \u{2022}  {}", self.weather.text); }
                if !v.used.is_empty() { says = v.used.into(); }
                c.text(&says, rect(r.left + 6., r.top + 20., w - 110., 18.), small, WHITE, 0.65)?;
                let now = clock::at(minute);
                let long = now.chars().count() > 5; // with AM or PM
                c.roll(CLOCK, &now, rect(r.right - 104., r.top, 104., 38.), Font { size: if long { 20. } else { 28. }, bold: true, icons: false, centre: true }, WHITE, 1.)
            }
            Row::Hours => {
                let one = w / self.hours.len().max(1) as f32;
                for (i, (at, sky, warm)) in self.hours.iter().enumerate() {
                    let x = r.left + i as f32 * one;
                    c.text(&clock::at(at.rem_euclid(DAY)), rect(x, r.top + 7., one, 16.), Font { size: 11., ..centre }, WHITE, 0.6)?;
                    c.text(&format!("{sky} {warm}\u{B0}"), rect(x, r.top + 24., one, 22.), Font { bold: true, centre: true, ..TEXT }, WHITE, 1.)?;
                }
                Ok(())
            }
            Row::Back(0) => Self::tile(c, r, "\u{E916}", t("Timer"), t("min"), None, pal.accent),
            Row::Back(_) => Ok(()),
            Row::Timer(m) => {
                let on = c.motion.to(CHIP, m as isize, (v.hover == Some(row)) as u8 as f32, TOUCH);
                c.fill(r, 7., pal.accent, 0.16 + 0.22 * on)?;
                c.text(&m.to_string(), r, Font { bold: true, ..centre }, WHITE, 0.95)
            }
            Row::Stop => {
                let Some((left, k)) = &v.left else { return Ok(()) };
                Self::tile(c, r, if v.focus { "\u{E708}" } else { "\u{E916}" }, v.counting, if v.hover == Some(row) { t("Stop") } else { "" }, None, pal.accent)?;
                c.ring(r.left + 20., r.top + 36., 7., *k, pal.accent)?;
                c.text(left, rect(r.left + 36., r.top + 25., w - 44., 22.), Font { bold: true, ..TEXT }, WHITE, 1.)
            }
            Row::Focus => Self::tile(c, r, "\u{E708}", t("Focus"), "", Some((SAYS, t("Start 25 minutes"), 0.95)), pal.accent),
            Row::Mic => Self::tile(c, r, if v.muted { MUTED } else { "\u{E720}" }, t("Microphone"), if v.muted { t("Muted") } else { "" }, Some((SAYS + 3, if v.muted { t("Unmute") } else { t("Mute it in every app") }, 0.95)), pal.accent),
            Row::Notes => {
                let n = v.notes.len();
                Self::tile(c, r, if self.list { "\u{E787}" } else { "\u{EA8F}" }, if self.list { t("Calendar") } else { t("Notifications") }, &if n > 0 && !self.list { n.to_string() } else { String::new() },
                    Some((SAYS + 1, if self.list { t("Back to the week") } else { v.notes.last().map_or(t("Nothing new"), |n| &n.title) }, 0.95)), pal.accent)
            }
            Row::Layouts => Self::tile(c, r, "\u{E737}", t("Workspaces"), &if s.spaces.is_empty() { String::new() } else { s.spaces.len().to_string() }, Some((SAYS + 2, if s.spaces.is_empty() { t("Save these windows") } else { t("Open or save") }, 0.95)), pal.accent),
            Row::WeekDay(day) => {
                let (mid, on) = ((r.left + r.right) / 2., day == self.today);
                let k = c.motion.to(CHOSEN, day as isize, (day == self.day) as u8 as f32, GLIDE);
                if k > 0.02 { c.moved(0.8 + 0.2 * k, (mid, r.top + 25.), (0., 0.), k, |c| c.fill(rect(r.left + 3., r.top + 1., w - 6., WEEK - 2.), 10., WHITE, 0.10))?; }
                c.text(&words::short_day(weekday(day) as usize), rect(r.left, r.top + 3., w, 14.), Font { size: 11., ..centre }, WHITE, 0.55)?;
                if on { c.fill(rect(mid - 11., r.top + 18., 22., 22.), 11., pal.accent, 1.)?; }
                c.text(&civil(day).2.to_string(), rect(r.left, r.top + 18., w, 22.), Font { bold: true, ..centre }, if on { pal.back } else { WHITE }, if day < self.today { 0.5 } else { 1. })?;
                let n = self.dots[(day - self.week).clamp(0, 6) as usize].min(3);
                for i in 0..n { c.fill(rect(mid - n as f32 * 2.5 + i as f32 * 5. + 1., r.top + 43., 3., 3.), 1.5, pal.accent, 0.9)?; }
                Ok(())
            }
            Row::Event(i) => {
                let Some((when, title)) = self.events.get(i) else { return Ok(()) };
                c.fill(rect(r.left + 6., r.top + 6., 3., 16.), 1.5, pal.accent, 1.)?;
                c.text(when, rect(r.left + 18., r.top, 66., LINE), small, WHITE, 0.7)?;
                c.text(title, rect(r.left + 86., r.top, w - 92., LINE), TEXT, WHITE, 1.)
            }
            Row::More => c.text(&f("{} more", &[&self.more]), rect(r.left + 18., r.top, w, 20.), small, WHITE, 0.55),
            Row::Empty => c.text(if self.list { t("No messages") } else { t("Nothing planned") }, rect(r.left + 6., r.top, w - 6., r.bottom - r.top), small, WHITE, 0.55),
            Row::Add => {
                let on = c.motion.to(TYPE, 0, self.typing.is_some() as u8 as f32, TOUCH);
                c.fill(r, 9., WHITE, 0.05 + 0.05 * on)?;
                let typed = self.typing.as_deref().unwrap_or("");
                if typed.is_empty() { c.text(t("Add: \u{201C}Dentist 3pm\u{201D}, or something to do"), rect(r.left + 12. + 6. * on, r.top, w - 26., 30.), small, WHITE, 0.45)?; }
                // A long text keeps its end in view, where you are typing.
                let end = c.width(typed, TEXT);
                let shift = (end - (w - 28.)).max(0.);
                c.clip(rect(r.left + 10., r.top, w - 18., 30.), |c| c.text(typed, rect(r.left + 12. - shift, r.top, end + 8., 30.), TEXT, WHITE, 1.))?;
                if on > 0.05 { c.fill(rect(r.left + 12. + end - shift, r.top + 7., 1.5, 16.), 0.5, pal.accent, on)?; }
                Ok(())
            }
            Row::Note(i) => {
                let Some(n) = v.notes.iter().rev().nth(i) else { return Ok(()) };
                c.text(if n.sign.is_empty() { "\u{EA8F}" } else { n.sign }, rect(r.left + 6., r.top, 18., 32.), Font { size: 12., icons: true, centre: true, bold: false }, pal.accent, 0.95)?;
                let bold = Font { bold: true, ..TEXT };
                let at = c.width(&n.title, bold).min(w * 0.45);
                c.text(&n.title, rect(r.left + 32., r.top, at + 4., 32.), bold, WHITE, 1.)?;
                c.text(&n.body, rect(r.left + 42. + at, r.top, w - 76. - at, 32.), small, WHITE, 0.65)
            }
            Row::Dismiss(i) => {
                let k = c.motion.to(CROSS, i as isize, matches!(v.hover, Some(Row::Note(j) | Row::Dismiss(j)) if i == j) as u8 as f32, TOUCH);
                c.text("\u{E711}", r, Font { size: 10., icons: true, centre: true, bold: false }, WHITE, if v.hover == Some(row) { 1. } else { 0.6 } * k)
            }
            Row::Clear => c.text(t("Clear all"), r, centre, WHITE, if v.hover == Some(row) { 1. } else { 0.7 }),
            Row::Todo(i) => {
                let Some(Todo { text: t, done, due }) = s.todos.get(i) else { return Ok(()) };
                let (n, b) = (i as isize, rect(r.left + 6., r.top + 6., 16., 16.));
                let k = c.motion.to(TICK, n, *done as u8 as f32, if *done { POP } else { TOUCH });
                c.fill(b, 5., WHITE, 0.16)?;
                if k > 0.02 { c.moved(k, (b.left + 8., b.top + 8.), (0., 0.), 1., |c| { c.fill(b, 5., pal.accent, 1.)?; c.text("\u{E73E}", b, Font { size: 10., icons: true, centre: true, bold: false }, pal.back, 1.) })?; }
                let line = c.motion.to(STRIKE, n, *done as u8 as f32, FOLD);
                let room = w - 40. - due_at_end(c, *due, *done, &r)?;
                c.text(t, rect(r.left + 34., r.top, room, LINE), TEXT, WHITE, 1. - 0.55 * line)?;
                if line > 0.01 { let w = c.width(t, TEXT).min(room); c.fill(rect(r.left + 34., r.top + 14., w * line, 1.), 0.5, WHITE, 0.45)?; }
                Ok(())
            }
            Row::File(i) => {
                let Some(p) = s.stash.get(i) else { return Ok(()) };
                let up = c.motion.to(RISE, i as isize, (v.hover == Some(row)) as u8 as f32, GLIDE);
                let r = rect(r.left + 8., r.top + 8. - up * 2., 28., 28.);
                match v.icons.get(&format!("|{p}")) { Some(Some(b)) => c.picture(b, r, 0., 1.), _ => c.text(if stash::text(p).is_some() { "\u{E8E9}" } else { "\u{E7C3}" }, r, Font { size: 20., icons: true, centre: true, bold: false }, WHITE, 0.9) }
            }
            Row::Tip => {
                let tip = match v.hover { Some(Row::File(i)) => s.stash.get(i).map_or(String::new(), |p| stash::name(p)), _ => count(s.stash.len()) };
                c.roll(TIP, &tip, r, centre, WHITE, 0.65)
            }
        }
    }
}
pub fn count(n: usize) -> String { if n == 1 { t("1 thing kept").into() } else { f("{} things kept", &[&n]) } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::days;
    #[test] fn what_is_next() {
        let today = days(2026, 12, 25) * DAY;
        let e = |start: i64, long: i64, t: &str| Event { start: today + start, end: today + start + long, title: t.into(), all_day: long == DAY };
        let all = [e(0, DAY, "Holiday"), e(8 * 60, 60, "over"), e(11 * 60 + 30, 60, "Call"), e(15 * 60, 60, "Gym"), e(DAY + 60, 60, "Late")];
        let mut d = Day::new(&all, &Settings { todos: vec![Todo { done: true, ..Default::default() }, Todo::default()], ..Default::default() }, today + 720);
        assert_eq!(d.events, [("Today".into(), "Holiday".into()), ("Now".into(), "Call".into()), ("15:00".into(), "Gym".into())]);
        assert_eq!(d.todos, [1]);
        d.next(&all[4..], today + 720);
        assert_eq!(d.events, [("Sat 01:00".into(), "Late".into())]);
    }
    #[test] fn another_day_of_the_week() {
        let today = days(2026, 12, 25) * DAY;
        let e = |start: i64, long: i64, t: &str| Event { start: today + start, end: today + start + long, title: t.into(), all_day: long == DAY };
        let all = [e(600, 60, "Call"), e(DAY, DAY, "Boxing day"), e(DAY + 600, 60, "Walk"), e(DAY + 700, 60, "Lunch"), e(DAY + 900, 60, "Film")];
        let mut d = Day::new(&all, &Settings::default(), today);
        assert_eq!((d.dots, d.more), ([0, 0, 0, 0, 1, 4, 0], 0));
        d.day += 1;
        d.next(&all, today);
        assert_eq!((d.events[0].clone(), d.events[1].clone(), d.more), (("All day".into(), "Boxing day".into()), ("10:00".into(), "Walk".into()), 1));
    }
    /// Prints what opening the panel costs, frame by frame. Run it with: cargo test --release opening -- --ignored --nocapture
    #[test] #[ignore] fn opening_costs() {
        let set = Settings { todos: ["Buy milk", "Send the invoice"].map(|t| Todo { text: t.into(), ..Default::default() }).to_vec(), ..Default::default() };
        let today = days(2026, 12, 25) * DAY;
        let all: Vec<Event> = (1..4).map(|i| Event { start: today + DAY + i * 90, end: today + DAY + i * 90 + 60, title: "Dentist".into(), all_day: false }).collect();
        let d = Day::new(&all, &set, today + 700);
        let (rows, h) = d.rows(Shape { song: 172., ..Default::default() }, 380.);
        let icons = HashMap::new();
        for (name, sized) in [("canvas grows", false), ("canvas ready", true)] {
            let mut c = Canvas::new(1200, 60).unwrap();
            (c.hold, c.motion.on) = (true, true);
            if sized { c.resize(1200, 700).unwrap(); }
            for (part, from, to) in [("coming in", 0, 60), ("settling", 60, 140)] {
                let t = std::time::Instant::now();
                for i in from..to {
                    let open = (i as f32 / 60.).min(1.);
                    let v = View { set: &set, pal: Palette::default(), icons: &icons, notes: &[], open, hover: None, now: today + 700, left: None, focus: false, counting: "", used: "", muted: false };
                    c.motion.step(1. / 179.);
                    c.paint(windows::Win32::Foundation::HWND::default(), windows::Win32::Foundation::RECT { left: 0, top: 0, right: 380, bottom: 44 + ((h - 44.) * open) as i32 }, 6., 1., |c| if open > 0.2 { d.draw(c, &v, &rows) } else { Ok(()) }).unwrap();
                }
                println!("{name}, {part}: {:.2} ms a frame", t.elapsed().as_secs_f32() * 1000. / (to - from) as f32);
            }
        }
    }
    /// Draws the open pill, the board and the search into target\snap. GUMDROP_LANG=1, 2 or 3 does it in Chinese, Italian or French.
    #[test] #[ignore] fn pictures() {
        use windows::Win32::Foundation::{HWND, RECT};
        let mut c = Canvas::new(1800, 1800).unwrap();
        c.hold = true;
        let (now, lang) = (days(2026, 12, 25) * DAY + 700, words::lang());
        let set = Settings { todos: vec![Todo { text: "Buy milk".into(), ..Default::default() }, Todo { text: "Rent".into(), due: Some((now + DAY, false)), ..Default::default() }], ..Default::default() };
        let all: Vec<Event> = (0..3).map(|i| Event { start: now + i * DAY, end: now + i * DAY + 60, title: "Dentist".into(), all_day: i == 1 }).collect();
        let mut save = |name: &str, w: f32, h: f32, draw: &mut dyn FnMut(&mut Canvas) -> Result<()>| { c.motion = Default::default(); c.paint(HWND::default(), RECT { left: 0, top: 0, right: (w * 1.5) as i32, bottom: (h * 1.5) as i32 }, crate::SHADE, 1.5, |c| { c.plate(rect(0., 0., w, h), 24., crate::SHADE, Palette::default())?; draw(c) }).unwrap(); c.save(&format!("target\\snap\\{name}-{lang}.bmp")); };
        let icons = HashMap::new();
        for list in [false, true] {
            let mut d = Day::new(&all, &set, now);
            d.list = list;
            d.hours = (0..4).map(|i| (now + 60 * i, "\u{26C5}".into(), 12 - i as i32 * 5)).collect();
            let (rows, h) = d.rows(Shape { files: 2, mic: true, ..Default::default() }, 380.);
            save(if list { "pill-notes" } else { "pill" }, 380., h, &mut |c| d.draw(c, &View { set: &set, pal: Palette::default(), icons: &icons, notes: &[], open: 1., hover: None, now, left: None, focus: false, counting: "", used: "", muted: list }, &rows));
        }
        let mut b = crate::board::Board::new(HWND::default());
        b.day = now / DAY;
        let h = b.height(&set);
        save("board", crate::board::WIDTH, h, &mut |c| b.draw(c, &set, Palette::default(), h, None));
        let mut s = crate::search::Search::new(HWND::default(), HWND::default(), 0);
        for (i, q) in ["", "?", "timer 10 min", "bluetooth", "bar p"].iter().enumerate() {
            s.ask(q);
            let h = s.height();
            save(&format!("search{i}"), crate::search::WIDTH, h, &mut |c| s.draw(c, Palette::default(), h));
        }
    }
    #[test] fn nothing_overlaps() {
        let mut d = Day { events: vec![Default::default(); 2], todos: vec![0], hours: vec![Default::default(); 4], ..Default::default() };
        for (files, song, list, counting) in [(0, 0., false, false), (9, 0., true, false), (16, 172., false, true), (1, 172., true, true)] {
            d.list = list;
            for tight in [false, true] {
                let (v, h) = d.rows(Shape { files, song, notes: 3, counting, focus: false, mic: counting, tight }, 380.);
                let v: Vec<_> = v.into_iter().filter(|r| !matches!(r.0, Row::Back(_))).collect();
                for (i, a) in v.iter().enumerate() { if let Row::Dismiss(n) = a.0 { assert_eq!((v[i + 1].0, v[i + 1].1.top), (Row::Note(n), a.1.top)); continue } assert!(a.1.bottom <= h && a.1.right <= 380. && (a.0 == Row::Head || a.1.top >= song)); for b in &v[i + 1..] { assert!(!(a.1.left < b.1.right - 0.01 && b.1.left < a.1.right - 0.01 && a.1.top < b.1.bottom && b.1.top < a.1.bottom), "{a:?} {b:?}"); } }
            }
        }
    }
}
