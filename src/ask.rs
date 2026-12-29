//! Understands typed sums ("18% of 240") and timers ("timer 10 min", "focus 25") and events ("Gym Fri 7am").
use crate::{calendar::{civil, days, month_length, weekday, DAY}, store::Todo, words::{self, f, t}};
use std::time::Duration;

pub fn timer(q: &str) -> Option<Duration> {
    let q = q.trim().to_lowercase();
    let rest = q.strip_prefix("timer ").or_else(|| q.strip_prefix("focus ")).or_else(|| q.strip_suffix(" timer"))?;
    let (mut secs, mut number, mut unit) = (0f64, String::new(), String::new());
    let mut any = false;
    // The trailing space flushes the last number.
    for c in rest.chars().chain(" 0".chars()) {
        if c.is_ascii_digit() || c == '.' {
            if !unit.is_empty() || (c == '0' && number.ends_with(' ')) {
                let n: f64 = number.trim().parse().ok()?;
                secs += n * match unit.as_str() { "h" | "hr" | "hour" | "hours" | "ora" | "ore" | "heure" | "heures" | "\u{5C0F}\u{65F6}" => 3600., "" | "m" | "min" | "mins" | "minute" | "minutes" | "minuto" | "minuti" | "\u{5206}" | "\u{5206}\u{949F}" => 60., "s" | "sec" | "secs" | "second" | "seconds" | "secondo" | "secondi" | "seconde" | "secondes" | "\u{79D2}" | "\u{79D2}\u{949F}" => 1., _ => return None };
                (number, unit, any) = (String::new(), String::new(), true);
            }
            number.push(c);
        } else if c.is_whitespace() { if unit.is_empty() && !number.is_empty() && !number.ends_with(' ') { number.push(' '); } }
        else if number.is_empty() { return None } else { unit.push(c) }
    }
    (any && (1. ..=86_400.).contains(&secs)).then(|| Duration::from_secs_f64(secs))
}

/// Every unit: how it is written in the answer, how else it is typed, what it measures, and how many of the smallest it is.
const UNITS: &[(&str, &str, u8, f64)] = &[
    ("mm", "millimeter millimeters millimetre millimetres millimetri", 0, 0.001), ("cm", "centimeter centimeters centimetre centimetres centimetri \u{5398}\u{7C73}", 0, 0.01), ("m", "meter meters metre metres metro metri \u{7C73}", 0, 1.),
    ("km", "kilometer kilometers kilometre kilometres chilometri \u{516C}\u{91CC}", 0, 1000.), ("in", "inch inches pouce pouces pollice pollici \u{82F1}\u{5BF8} \"", 0, 0.0254), ("ft", "foot feet pied pieds piede piedi \u{82F1}\u{5C3A} '", 0, 0.3048),
    ("yd", "yard yards iarde", 0, 0.9144), ("mi", "mile miles mille milles miglio miglia \u{82F1}\u{91CC}", 0, 1609.344), ("nmi", "", 0, 1852.),
    ("mg", "", 1, 0.001), ("g", "gram grams gramme grammes grammi \u{514B}", 1, 1.), ("kg", "kilo kilos kilogram kilograms kilogrammes chili \u{516C}\u{65A4}", 1, 1000.), ("t", "ton tons tonne tonnes tonnellate \u{5428}", 1, 1e6),
    ("oz", "ounce ounces once \u{76CE}\u{53F8}", 1, 28.349523125), ("lb", "lbs pound pounds livre livres libbra libbre \u{78C5}", 1, 453.59237), ("st", "stone", 1, 6350.29318),
    ("ml", "milliliter milliliters millilitres millilitri", 2, 0.001), ("cl", "", 2, 0.01), ("dl", "", 2, 0.1), ("l", "liter liters litre litres litro litri \u{5347}", 2, 1.), ("tsp", "teaspoon teaspoons", 2, 0.00492892159375), ("tbsp", "tablespoon tablespoons", 2, 0.01478676478125),
    ("floz", "", 2, 0.0295735295625), ("cup", "cups", 2, 0.2365882365), ("pt", "pint pints", 2, 0.473176473), ("qt", "quart quarts", 2, 0.946352946), ("gal", "gallon gallons galloni \u{52A0}\u{4ED1}", 2, 3.785411784),
    ("km/h", "kmh kph", 3, 1.), ("mph", "", 3, 1.609344), ("m/s", "", 3, 3.6), ("kn", "knot knots n\u{153}uds nodi", 3, 1.852),
    ("m\u{B2}", "m2 sqm", 4, 1.), ("km\u{B2}", "km2", 4, 1e6), ("ha", "hectare hectares ettari", 4, 1e4), ("ft\u{B2}", "ft2 sqft", 4, 0.09290304), ("ac", "acre acres acri", 4, 4046.8564224),
    ("KB", "", 5, 1e3), ("MB", "", 5, 1e6), ("GB", "", 5, 1e9), ("TB", "", 5, 1e12), ("KiB", "", 5, 1024.), ("MiB", "", 5, 1048576.), ("GiB", "", 5, 1073741824.), ("TiB", "", 5, 1099511627776.),
    ("\u{B0}C", "c celsius \u{6444}\u{6C0F}\u{5EA6}", 9, 0.), ("\u{B0}F", "f fahrenheit \u{534E}\u{6C0F}\u{5EA6}", 9, 0.), ("K", "kelvin", 9, 0.),
];
/// "10 km in miles": the answer and its unit. Cups, pints and gallons are the American ones.
pub fn convert(q: &str) -> Option<(String, &'static str)> {
    let q = q.trim().to_lowercase();
    let n = q.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-')))?;
    let v: f64 = commas(&q[..n]).iter().collect::<String>().parse().ok()?;
    let w: Vec<&str> = q[n..].split_whitespace().collect();
    let unit = |t: &str| UNITS.iter().find(|u| u.0.to_lowercase() == t || u.1.split(' ').any(|n| n == t && !t.is_empty()));
    let (from, to) = match w[..] { [a, b] => (a, b), [a, "in" | "to" | "into" | "en" | "a" | "\u{E0}" | "=" | "\u{7B49}\u{4E8E}" | "\u{6362}\u{6210}", b] => (a, b), _ => return None };
    let (from, to) = (unit(from)?, unit(to)?);
    if from.2 != to.2 || from.0 == to.0 { return None }
    let r = if from.2 == 9 {
        let kelvin = match from.0 { "K" => v, "\u{B0}C" => v + 273.15, _ => (v - 32.) / 1.8 + 273.15 };
        match to.0 { "K" => kelvin, "\u{B0}C" => kelvin - 273.15, _ => (kelvin - 273.15) * 1.8 + 32. }
    } else { v * from.3 / to.3 };
    // Four figures that count, and never fewer than the whole number.
    let digits = if r == 0. { 0 } else { (3 - r.abs().log10().floor() as i32).clamp(0, 9) as usize };
    let s = format!("{r:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    Some((if s == "-0" { "0".into() } else { s }, to.0))
}

/// "Gym Fri 7am": the title, when it starts (minutes since 1970) and whether it takes the whole day. `now` is the local clock.
pub fn event(q: &str, now: i64) -> Option<(String, i64, bool)> {
    let q = words::spaced(q);
    let words: Vec<&str> = q.split_whitespace().collect();
    let low: Vec<String> = words.iter().map(|w| words::plain(&w.trim_end_matches(',').to_lowercase())).collect();
    let is = |i: usize, w: &str| low.get(i).is_some_and(|x| x == w);
    let today = now.div_euclid(DAY);
    let (mut title, mut day, mut time, mut sure) = (vec![], None, None, false);
    let mut i = 0;
    while i < low.len() {
        let joined = (is(i, "at") || is(i, "on")) as usize;
        let next = joined == 0 && is(i, "next");
        let at = i + joined + next as usize;
        // "vendredi prochain" has its "next" after the day.
        let later = low.iter().skip(at + 1).take(1).any(|w| w == "next");
        if day.is_none() {
            if let Some((d, n, full)) = low.get(at).and_then(|_| date(&low[at..], today, next || later)) { day = Some(d); sure |= full; i = at + n + (later && n == 1) as usize; continue }
        }
        if time.is_none() && !next {
            if let Some((t, n)) = low.get(at).and_then(|_| hour(&low[at..], is(i, "at"))) { time = Some(t); i = at + n; continue }
        }
        title.push(words[i]);
        i += 1;
    }
    if title.is_empty() || time.is_none() && !sure { return None }
    let start = match (day, time) {
        (Some((d, weekly)), Some(t)) => { let s = d * DAY + t; if weekly && s <= now { s + 7 * DAY } else { s } }
        (Some((d, _)), None) => d * DAY,
        (None, t) => { let s = today * DAY + t?; if s <= now { s + DAY } else { s } }
    };
    Some((title.join(" "), start, time.is_none()))
}
/// "pay rent friday 9am": a to-do, with a time when there is one in it.
pub fn todo(q: &str, now: i64) -> Todo {
    match event(q, now) { Some((text, at, all_day)) => Todo { text, done: false, due: Some((at, all_day)) }, None => Todo { text: q.into(), ..Default::default() } }
}
/// The end of a to-do's line, as short as it can be, and whether its time is over.
pub fn due(at: i64, all_day: bool, now: i64) -> (String, bool) {
    if now >= at + if all_day { DAY } else { 1 } { return (t("Late").into(), true) }
    let (day, (_, m, d)) = (at.div_euclid(DAY), civil(at.div_euclid(DAY)));
    let (ahead, time) = (day - now.div_euclid(DAY), if all_day { String::new() } else { crate::clock::at(at.rem_euclid(DAY)) });
    let name = match ahead { 0 if all_day => t("Today"), 0 => "", 1 => t("Tomorrow"), 2..=6 => &words::short_day(weekday(day) as usize), _ => return (words::day_month(d, m as usize - 1, true), false) };
    (format!("{name} {time}").trim().into(), false)
}
/// "Fri 1 January at 07:00".
pub fn when(at: i64, all_day: bool) -> String {
    let day = at.div_euclid(DAY);
    let (_, m, d) = civil(day);
    let date = words::full_date(weekday(day) as usize, d, m as usize - 1, true, false);
    if all_day { f("{}, all day", &[&date]) } else { f("{} at {}", &[&date, &crate::clock::at(at.rem_euclid(DAY))]) }
}
const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
/// A day at the start of `w`: which one (and whether it comes back every week), how many words it took, and whether it can only mean a day.
#[allow(clippy::type_complexity)]
fn date(w: &[String], today: i64, next: bool) -> Option<((i64, bool), usize, bool)> {
    let a = w[0].as_str();
    if a == "today" { return Some(((today, false), 1, true)) }
    if a == "tomorrow" { return Some(((today + 1, false), 1, true)) }
    if let Some(n) = DAYS.iter().position(|d| { a == *d || a.len() >= 3 && a.len() <= 5 && d.starts_with(a) }) {
        let ahead = (n as i64 - weekday(today)).rem_euclid(7);
        // "next Friday" is never the one in this week.
        let extra = if next && weekday(today) + ahead < 7 { 7 } else { 0 };
        return Some(((today + ahead + extra, extra == 0), 1, a.len() > 5 || next))
    }
    let month = |s: &str| MONTHS.iter().position(|m| s == *m || s.len() == 3 && m.starts_with(s) || s == "sept" && *m == "september").map(|m| m as i64 + 1);
    let number = |s: &str| s.trim_end_matches(|c: char| c.is_alphabetic()).parse::<i64>().ok().filter(|n| (1..=31).contains(n));
    let b = w.get(1)?;
    let (d, m) = number(a).zip(month(b)).or_else(|| number(b).zip(month(a)))?;
    let (y, ..) = civil(today);
    let y = if days(y, m, d) < today { y + 1 } else { y };
    (d <= month_length(y, m)).then(|| ((days(y, m, d), false), 2, true))
}
/// "7am", "7 am", "7:30pm", "19:00", "noon", and a bare "7" only after "at", where 1 to 6 mean the afternoon.
fn hour(w: &[String], bare: bool) -> Option<(i64, usize)> {
    let a = w[0].as_str();
    if a == "noon" { return Some((720, 1)) }
    let digits = a.trim_end_matches(|c: char| c.is_alphabetic());
    let (mut tail, mut n) = (&a[digits.len()..], 1);
    if tail.is_empty() && w.get(1).is_some_and(|x| x == "am" || x == "pm") { (tail, n) = (&w[1], 2); }
    let (h, m) = match digits.split_once(':') { Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?), Some(_) => return None, None => (digits.parse().ok()?, 0) };
    let h = match tail { "am" | "pm" if (1..=12).contains(&h) => h % 12 + if tail == "pm" { 12 } else { 0 }, "" if bare && !digits.contains(':') && (1..=6).contains(&h) => h + 12, "" if digits.contains(':') || bare => h, _ => return None };
    (h < 24 && m < 60).then_some((h * 60 + m, n))
}

/// Without spaces, and with a point before the decimals: "1,200" groups thousands, "1,5" is a decimal comma.
fn commas(q: &str) -> Vec<char> {
    let b: Vec<char> = q.chars().collect();
    b.iter().enumerate().filter_map(|(i, c)| match c {
        ',' => (b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count() != 3).then_some('.'),
        c => (!c.is_whitespace()).then_some(*c),
    }).collect()
}
/// The answer, or None when the text is not a complete sum.
pub fn sum(q: &str) -> Option<String> {
    let q = q.to_lowercase().replace(" of ", " * ").replace(['×', 'x'], "*").replace('÷', "/");
    let s = commas(&q);
    if !s.iter().skip(1).any(|c| "+-*/^%".contains(*c)) { return None }
    let mut p = Sum { s, i: 0 };
    let v = p.add()?.0;
    if p.i != p.s.len() || !v.is_finite() { return None }
    let digits = (11 - v.abs().max(1.).log10() as i32).clamp(0, 10) as usize;
    let t = format!("{v:.digits$}");
    let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
    Some(if t == "-0" { "0".into() } else { t.into() })
}
struct Sum { s: Vec<char>, i: usize }
/// A value, and whether it was written as a percentage.
type Value = Option<(f64, bool)>;
impl Sum {
    fn eat(&mut self, any: &str) -> Option<char> { let c = *self.s.get(self.i).filter(|c| any.contains(**c))?; self.i += 1; Some(c) }
    fn add(&mut self) -> Value {
        let mut a = self.mul()?;
        while let Some(o) = self.eat("+-") {
            let b = self.mul()?;
            let n = if b.1 && !a.1 { a.0 * b.0 } else { b.0 }; // "240 + 10%" adds a tenth of 240
            a = (if o == '+' { a.0 + n } else { a.0 - n }, a.1 && b.1);
        }
        Some(a)
    }
    fn mul(&mut self) -> Value {
        let mut a = self.sign()?;
        while let Some(o) = self.eat("*/") { let b = self.sign()?; a = (if o == '*' { a.0 * b.0 } else { a.0 / b.0 }, false); }
        Some(a)
    }
    fn sign(&mut self) -> Value {
        if self.eat("-").is_some() { let a = self.sign()?; return Some((-a.0, a.1)) }
        let a = self.atom()?;
        if self.eat("^").is_some() { return Some((a.0.powf(self.sign()?.0), false)) }
        Some(a)
    }
    fn atom(&mut self) -> Value {
        let v = if self.eat("(").is_some() { let v = self.add()?.0; self.eat(")")?; v } else {
            let from = self.i;
            while self.eat("0123456789.").is_some() {}
            self.s[from..self.i].iter().collect::<String>().parse().ok()?
        };
        Some(if self.eat("%").is_some() { (v / 100., true) } else { (v, false) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn converts() {
        for (q, a) in [("10 km in miles", "6.214 mi"), ("10km mi", "6.214 mi"), ("1,5 m to cm", "150 cm"), ("1,200 m in km", "1.2 km"), ("100 c in f", "212 \u{B0}F"), ("32 f to c", "0 \u{B0}C"), ("-40 c f", "-40 \u{B0}F"), ("2 gb in mb", "2000 MB"), ("123456 m in cm", "12345600 cm")] {
            assert_eq!(convert(q).map(|(n, u)| format!("{n} {u}")).as_deref(), Some(a), "{q}");
        }
        for q in ["10 km in kg", "10 km", "km in m", "10 km in km", "10 people in rome", "", "3 in 4"] { assert_eq!(convert(q), None, "{q}"); }
    }
    #[test] fn sums() {
        for (q, a) in [("18% of 240", "43.2"), ("240 × 18%", "43.2"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("-2^2", "-4"), ("2^-1", "0.5"), ("0.1+0.2", "0.3"),
            ("240 + 10%", "264"), ("1,200/4", "300"), ("1,5*2", "3"), ("10/4", "2.5"), ("3 x 7", "21"), ("5-5", "0"), ("2^40", "1099511627776")] {
            assert_eq!(sum(q).as_deref(), Some(a), "{q}");
        }
        for q in ["", "42", "-5", "2+", "hello", "1/0", "3 apples + 2", "xbox", "c++", "(1+2", "7-zip"] { assert_eq!(sum(q), None, "{q}"); }
    }
    #[test] fn timers() {
        for (q, s) in [("timer 10 min", 600), ("timer 5", 300), ("focus 25", 1500), ("timer 90s", 90), ("timer 1h 30m", 5400), ("10 min timer", 600), ("Timer 1.5 hours", 5400)] {
            assert_eq!(timer(q), Some(Duration::from_secs(s)), "{q}");
        }
        for q in ["timer", "timer ", "timer ten", "timer 5 bananas", "focus", "timer 0", "timer 48h"] { assert_eq!(timer(q), None, "{q}"); }
    }
    #[test] fn events() {
        let now = days(2026, 12, 25) * DAY + 12 * 60; // a Friday, at noon
        let at = |m, d, h: i64, min| days(if m == 12 { 2026 } else { 2027 }, m, d) * DAY + h * 60 + min;
        for (q, title, start) in [("Gym Fri 7am", "Gym", at(1, 1, 7, 0)), ("gym fri 7pm", "gym", at(12, 25, 19, 0)), ("Lunch with Ana tomorrow at 1", "Lunch with Ana", at(12, 26, 13, 0)), ("Call 15:30", "Call", at(12, 25, 15, 30)),
            ("call 9 am", "call", at(12, 26, 9, 0)), ("Dentist on 3 jan at 10:15", "Dentist", at(1, 3, 10, 15)), ("Dentist Jan 3, noon", "Dentist", at(1, 3, 12, 0)), ("Review next monday 9am", "Review", at(12, 28, 9, 0)), ("Review next fri 9pm", "Review", at(1, 1, 21, 0)), ("Review monday 9am", "Review", at(12, 28, 9, 0))] {
            assert_eq!(event(q, now), Some((title.into(), start, false)), "{q}");
        }
        assert_eq!(event("Holiday tomorrow", now), Some(("Holiday".into(), at(12, 26, 0, 0), true)));
        for (lang, q, title, start) in [(2, "Palestra ven 7:00", "Palestra", at(1, 1, 7, 0)), (2, "Dentista domani alle 15", "Dentista", at(12, 26, 15, 0)), (2, "Cena il 3 gennaio alle 20:30", "Cena", at(1, 3, 20, 30)), (2, "Riunione luned\u{EC} prossimo 9:00", "Riunione", at(12, 28, 9, 0)),
            (3, "Sport ven 7h", "Sport", at(1, 1, 7, 0)), (3, "Dentiste demain \u{E0} 15h30", "Dentiste", at(12, 26, 15, 30)), (3, "D\u{EE}ner le 1er f\u{E9}vrier \u{E0} 20h", "D\u{EE}ner", at(2, 1, 20, 0)), (3, "R\u{E9}union vendredi prochain 9h", "R\u{E9}union", at(1, 1, 9, 0)),
            (1, "\u{5468}\u{4E94}\u{65E9}\u{4E0A}7\u{70B9}\u{5065}\u{8EAB}", "\u{5065}\u{8EAB}", at(1, 1, 7, 0)), (1, "\u{660E}\u{5929}\u{4E0B}\u{5348}\u{4E09}\u{70B9}\u{534A} \u{7259}\u{533B}", "\u{7259}\u{533B}", at(12, 26, 15, 30)), (1, "1\u{6708}3\u{65E5}\u{665A}\u{4E0A}8\u{70B9}\u{5403}\u{996D}", "\u{5403}\u{996D}", at(1, 3, 20, 0))] {
            words::set(lang);
            assert_eq!(event(q, now), Some((title.into(), start, false)), "{q}");
        }
        assert_eq!(timer("timer 10\u{5206}\u{949F}"), Some(Duration::from_secs(600)));
        words::set(3);
        assert_eq!((due(at(1, 1, 9, 0), false, now).0, when(at(1, 1, 9, 0), false)), ("1 janv.".into(), "Ven 1 janvier \u{E0} 09:00".into()));
        assert_eq!(event("R\u{E9}union \u{E0} Paris", now), None);
        words::set(0);
        for q in ["fri 7am", "sat nav", "microsoft sun", "left 4 dead", "gym", "windows 11", "call 25:00", "x 31 feb", "7pm"] { assert_eq!(event(q, now), None, "{q}"); }
        assert_eq!((todo("pay rent friday 9am", now), todo("buy milk", now)), (Todo { text: "pay rent".into(), done: false, due: Some((at(1, 1, 9, 0), false)) }, Todo { text: "buy milk".into(), ..Default::default() }));
        for (when, all_day, text) in [(at(12, 25, 15, 0), false, "15:00"), (at(12, 25, 0, 0), true, "Today"), (at(12, 26, 9, 0), false, "Tomorrow 09:00"), (at(12, 28, 0, 0), true, "Mon"), (at(1, 1, 9, 0), false, "1 Jan"), (now, false, "09:00"), (now - 1, false, "Late"), (at(12, 24, 0, 0), true, "Late")] {
            if when != now { assert_eq!(due(when, all_day, now).0, text); } else { assert!(!due(when, all_day, now).1); }
        }
    }
}
