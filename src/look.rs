//! How everything looks: dark or light, which colour, and how see-through and round it is.
use crate::{image::{hsv, rgb, Palette}, motion::mix, skin::Skin};
use windows::{core::*, Win32::System::Registry::*};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Mode { #[default] Dark, Light, Windows }
pub const MODES: [(Mode, &str); 3] = [(Mode::Dark, "dark"), (Mode::Light, "light"), (Mode::Windows, "windows")];
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Accent { #[default] Wallpaper, Windows, Own([u8; 3]) }
/// `clear`, `tint` and `corners` are percentages. `blur` frosts what shows through the bar. At `tint` 0 the background is black or white, at 50 it leans to the accent, at 100 it is a colour itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub mode: Mode, pub accent: Accent, pub clear: u32, pub tint: u32, pub corners: u32, pub flat: bool, pub blur: bool }
impl Default for Look { fn default() -> Self { LOOKS[0].1 } }
pub const CLEAR: u32 = 60; // the most for windows that open: more, and their words get lost over a busy one
const fn look(mode: Mode, clear: u32, tint: u32, corners: u32, flat: bool) -> Look { Look { mode, accent: Accent::Wallpaper, clear, tint, corners, flat, blur: true } }
pub const LOOKS: [(&str, Look); 5] = [("Gumdrop", look(Mode::Dark, 0, 50, 100, false)), ("Glass", look(Mode::Dark, 45, 50, 100, false)), ("Paper", look(Mode::Light, 0, 30, 60, true)), ("Ink", look(Mode::Dark, 0, 0, 60, true)), ("Candy", look(Mode::Dark, 0, 100, 100, false))];

/// What Windows itself is set to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct System { pub light: bool, pub glass: bool, pub accent: [f32; 3] }
pub fn system() -> System {
    let read = |place, name| { let (mut v, mut n) = (0u32, 4u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, place, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) }.is_ok().then_some(v) };
    let c = read(w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor")).unwrap_or(0xFFD47800).to_le_bytes(); // red comes first
    let theme = |name| read(THEME, name);
    System { light: theme(w!("SystemUsesLightTheme")) == Some(1), glass: theme(w!("EnableTransparency")) != Some(0), accent: [c[0], c[1], c[2]].map(|c| c as f32 / 255.) }
}
/// Whether Windows and its apps are both dark. When only one of them is, that counts as light.
pub fn dark() -> bool { [w!("SystemUsesLightTheme"), w!("AppsUseLightTheme")].iter().all(|n| { let (mut v, mut s) = (1u32, 4u32); unsafe { RegGetValueW(HKEY_CURRENT_USER, THEME, *n, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut s)) }.is_ok() && v == 0 }) }
/// Makes Windows and its apps dark or light, as its own page does, and tells every program.
pub fn darken(dark: bool) {
    use windows::Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::*};
    let light = !dark as u32;
    unsafe {
        for n in [w!("SystemUsesLightTheme"), w!("AppsUseLightTheme")] { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, THEME, n, REG_DWORD.0, Some(&light as *const _ as _), 4); }
        let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("ImmersiveColorSet").0 as _));
    }
}
const THEME: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");

impl Look {
    /// Windows has a switch that turns see-through things off everywhere.
    pub fn on(self, system: System) -> Look { if system.glass { self } else { Look { clear: 0, ..self } } }
    /// The same choices, apart from the colour, which a ready-made look leaves alone.
    pub fn same(&self, o: &Look) -> bool { Look { accent: o.accent, blur: self.blur || self.clear == 0, ..*self } == *o }
    /// Turns the colours of a picture into the ones this look draws with.
    pub fn wear(&self, p: Palette, system: System) -> Palette {
        let light = match self.mode { Mode::Dark => false, Mode::Light => true, Mode::Windows => system.light };
        let from = match self.accent { Accent::Wallpaper => p.accent, Accent::Windows => system.accent, Accent::Own(c) => c.map(|c| c as f32 / 255.) };
        let ((h, s, v), t) = (hsv(from[0], from[1], from[2]), self.tint as f32 / 50.);
        if light {
            let back = rgb(h, s * 0.08 * t * t, 1. - 0.03 * t);
            // The colours of a picture are pale, made for a dark background.
            return Palette { back, accent: readable(rgb(h, if self.accent == Accent::Wallpaper { (s * 1.6).min(1.) } else { s }, v.min(0.85)), back) }
        }
        let more = (t - 1.).max(0.);
        let back = rgb(h, (s * (1. + 0.4 * more)).min(1.), 0.11 * t.min(1.) + 0.19 * more);
        Palette { back, accent: readable(from, back) }
    }
}
/// The pill's own colours, where its style has them.
pub fn dress(p: Palette, k: &Skin) -> Palette {
    let back = k.ground.map_or(p.back, |[h, v]| rgb(h as f32 / 360., 0.7, v as f32 / 100. * 0.34));
    let accent = k.accent.map_or(p.accent, |c| c.map(|c| c as f32 / 255.));
    Palette { back, accent: readable(accent, back) }
}
fn bright(c: [f32; 3]) -> f32 { let c = c.map(|c| c.max(0.).powf(2.2)); c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722 }
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 { let (a, b) = (bright(a) + 0.05, bright(b) + 0.05); a.max(b) / a.min(b) }
/// For words and signs on `back`.
pub fn ink(back: [f32; 3]) -> [f32; 3] { if bright(back) > 0.3 { [0.07, 0.07, 0.09] } else { [1.; 3] } }
/// Moves a colour to black or white, only as far as needed to read it.
fn readable(c: [f32; 3], back: [f32; 3]) -> [f32; 3] {
    let end = ink(back);
    (0..20).map(|i| i as f32 / 20.).map(|k| [0, 1, 2].map(|i| mix(c[i], end[i], k))).find(|c| contrast(*c, back) >= 4.5).unwrap_or(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SYSTEM: System = System { light: true, glass: true, accent: [0., 0.47, 0.83] };
    fn wall(h: f32, s: f32) -> Palette { Palette { back: rgb(h, s, 0.11), accent: rgb(h, s, 1.) } }
    #[test] fn the_first_look_changes_nothing() {
        for h in 0..24 { for s in [0., 0.3, 0.55] {
            let (p, w) = (wall(h as f32 / 24., s), Look::default().wear(wall(h as f32 / 24., s), SYSTEM));
            assert!(p.back.iter().chain(&p.accent).zip(w.back.iter().chain(&w.accent)).all(|(a, b)| (a - b).abs() < 0.09), "{p:?} {w:?}");
        } }
    }
    #[test] fn every_look_can_be_read() {
        for (name, l) in LOOKS { for mode in [Mode::Dark, Mode::Light] { for tint in [l.tint, 0, 100] { for accent in [Accent::Wallpaper, Accent::Windows, Accent::Own([0, 0, 90]), Accent::Own([255, 255, 0]), Accent::Own([255; 3])] { for h in 0..12 {
            let p = Look { mode, tint, accent, ..l }.wear(wall(h as f32 / 12., 0.55), SYSTEM);
            assert!(contrast(p.accent, p.back) >= 4.5 && contrast(ink(p.back), p.back) >= 7., "{name} {mode:?} {tint} {accent:?} {p:?}");
            for ground in [None, Some([h * 30, 0]), Some([h * 30, 100])] { for own in [None, Some([0, 0, 90]), Some([255, 214, 10])] {
                let p = dress(p, &Skin { ground, accent: own, ..Default::default() });
                assert!(contrast(p.accent, p.back) >= 4.5 && contrast(ink(p.back), p.back) >= 7., "{ground:?} {own:?} {p:?}");
            } }
        } } } } }
    }
}
