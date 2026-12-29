//! The moon of any moment, worked out here without asking anyone.
use crate::calendar::{days, DAY};

pub const NAMES: [&str; 8] = ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"];
/// From one new moon to the next, in minutes.
const ROUND: f64 = 29.530_588_853 * DAY as f64;
/// How far it is, from 0 at a new moon to 1 at the next.
// shortcut: the middle length of a round, so it can be up to 14 hours off. Add the sun's pull when someone needs the hour.
fn far(now: i64) -> f64 { ((now - (days(2000, 1, 6) * DAY + 18 * 60 + 14)) as f64 / ROUND).rem_euclid(1.) }
/// Which of the names it has, and how much of it is lit, from 0 to 1.
pub fn phase(now: i64) -> (usize, f64) { let k = far(now); ((k * 8. + 0.5) as usize % 8, (1. - (k * std::f64::consts::TAU).cos()) / 2.) }
pub fn picture(phase: usize) -> char { char::from_u32(0x1F311 + phase as u32).unwrap_or(' ') }
/// When the next full moon and the next new moon are.
pub fn next(now: i64) -> [i64; 2] { let k = far(now); [(0.5 - k).rem_euclid(1.), 1. - k].map(|part| now + (part * ROUND) as i64) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn known_moons() {
        let at = |y, m, d| days(y, m, d) * DAY + 12 * 60;
        // The eclipses of 12 August 2026 (sun, so a new moon) and 3 March 2026 (moon, so a full one).
        assert_eq!((phase(at(2026, 8, 12)).0, phase(at(2026, 3, 3)).0), (0, 4));
        assert!(phase(at(2026, 8, 12)).1 < 0.02 && phase(at(2026, 3, 3)).1 > 0.98);
        let [full, new] = next(at(2026, 8, 20));
        assert!((full - at(2026, 8, 28)).abs() < DAY && (new - at(2026, 9, 11)).abs() < DAY, "{} {}", full, new);
        assert_eq!((picture(0), picture(4)), ('\u{1F311}', '\u{1F315}'));
    }
}
