//! The Alt+Tab window: a live card for every open window, narrowed down by typing. The previews above an icon are the same cards.
use crate::words::t;
use crate::{draw::*, image::Palette, shell::{self, Window}};
use std::collections::HashMap;
use windows::{core::*, Win32::{Foundation::*, Graphics::Dwm::*}};

const CARD: (f32, f32) = (240., 172.); // at full size
const TITLE: f32 = 32.;
const GAP: f32 = 10.;
const TOP: f32 = 44.; // the line that shows what was typed
const WHITE: [f32; 3] = [1.; 3];

pub struct Switcher { pub window: HWND, pub open: bool, pub query: String, all: Vec<Window>, pub shown: Vec<Window>, pub at: usize, thumbs: Vec<isize>, pub grid: Grid, peek: bool, pub over: Option<usize> }
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Grid { pub columns: usize, k: f32, top: f32, pub w: f32, pub h: f32 }

/// The biggest cards that fit in `w` by `h`, with `top` above them.
fn grid(n: usize, w: f32, h: f32, top: f32) -> Grid {
    let n = n.max(1);
    let mut k = 1.;
    loop {
        let (cw, ch) = (CARD.0 * k, CARD.1 * k);
        let columns = (((w - GAP) / (cw + GAP)) as usize).clamp(1, n);
        let g = Grid { columns, k, top, w: (columns as f32 * (cw + GAP) + GAP).max(if top == TOP { 360. } else { 0. }), h: top + n.div_ceil(columns) as f32 * (ch + GAP) + GAP };
        if g.h <= h || k < 0.3 { return g }
        k -= 0.05;
    }
}
impl Grid {
    fn card(&self, i: usize) -> Rect {
        let (w, h) = (CARD.0 * self.k, CARD.1 * self.k);
        rect(GAP + (i % self.columns) as f32 * (w + GAP), self.top + (i / self.columns) as f32 * (h + GAP), w, h)
    }
}

impl Switcher {
    pub fn new(window: HWND) -> Self { Self { window, open: false, query: String::new(), all: vec![], shown: vec![], at: 0, thumbs: vec![], grid: Default::default(), peek: false, over: None } }
    /// The previews above an icon: only these windows, and nothing to type.
    pub fn peek(window: HWND) -> Self { Self { peek: true, ..Self::new(window) } }
    pub fn show(&mut self, windows: Vec<Window>) { self.shown = windows; self.open = true; self.at = usize::MAX; }
    /// Leaves out the windows that are gone. True when there were any.
    pub fn prune(&mut self, there: &[Window]) -> bool {
        let n = self.shown.len();
        self.all.retain(|w| there.iter().any(|t| t.hwnd == w.hwnd));
        self.shown.retain(|w| there.iter().any(|t| t.hwnd == w.hwnd));
        self.at = self.at.min(self.shown.len().saturating_sub(1));
        self.shown.len() < n
    }
    pub fn cross(&self, i: usize) -> Rect { let r = self.grid.card(i); rect(r.right - 30., r.top + 3., 26., 26.) }
    pub fn open(&mut self, back: bool, recent: &[HWND]) {
        self.all = shell::windows();
        // Last used first. Windows' own order puts always-on-top windows ahead of the one in front.
        self.all.sort_by_key(|w| recent.iter().position(|r| *r == w.hwnd).unwrap_or(usize::MAX));
        self.query.clear();
        self.shown = self.all.clone();
        self.open = true;
        self.at = 0;
        self.step(if back { -1 } else { 1 });
    }
    pub fn close(&mut self) { self.clear(); self.open = false; self.over = None; self.all.clear(); self.shown.clear(); }
    fn clear(&mut self) { for t in self.thumbs.drain(..) { unsafe { let _ = DwmUnregisterThumbnail(t); } } }
    pub fn step(&mut self, by: isize) { if !self.shown.is_empty() { self.at = (self.at as isize + by).rem_euclid(self.shown.len() as isize) as usize; } }
    pub fn typed(&mut self, c: Option<char>) {
        match c { Some(c) => self.query.push(c), None => { self.query.pop(); } }
        let q = self.query.trim().to_lowercase();
        let hit = |w: &&Window| { let exe = w.app.rsplit('\\').next().unwrap_or(""); q.is_empty() || crate::search::rank(&shell::title(w.hwnd), &q).or(crate::search::rank(exe, &q)).is_some() };
        self.shown = self.all.iter().filter(hit).cloned().collect();
        // The window in front is the one place you are not switching to.
        self.at = (q.is_empty() && self.shown.len() > 1) as usize;
    }
    pub fn chosen(&self) -> Option<HWND> { self.shown.get(self.at).map(|w| w.hwnd) }
    pub fn layout(&mut self, w: f32, h: f32) { self.grid = grid(self.shown.len(), w, h, if self.peek { GAP } else { TOP }); }
    pub fn card_at(&self, x: f32, y: f32) -> Option<usize> { (0..self.shown.len()).find(|i| inside(&self.grid.card(*i), x, y)) }

    pub fn draw(&self, c: &mut Canvas, pal: Palette, icons: &HashMap<String, Option<ID2D1Bitmap>>) -> Result<()> {
        c.on(pal);
        c.fill(rect(0., 0., self.grid.w, self.grid.h), 0., pal.back, 1.)?;
        if !self.peek {
            let said = if self.query.is_empty() { t("Type to find a window") } else { &self.query };
            c.text(said, rect(GAP + 8., 0., self.grid.w - 2. * GAP - 16., TOP), Font { size: 14., ..TEXT }, WHITE, if self.query.is_empty() { 0.55 } else { 1. })?;
            if self.shown.is_empty() { c.text(t("No window matches"), rect(GAP + 8., TOP, 300., 60.), TEXT, WHITE, 0.8)?; }
        }
        // The frame glides behind the cards, so it shows only in the gaps between them.
        c.glow(1, (self.at < self.shown.len()).then(|| { let r = self.grid.card(self.at); rect(r.left - 3., r.top - 3., r.right - r.left + 6., r.bottom - r.top + 6.) }), 15., pal.accent, 1.)?;
        for (i, w) in self.shown.iter().enumerate() {
            let r = self.grid.card(i);
            c.fill(r, 12., pal.back, 1.)?;
            let on = c.motion.to(2, w.hwnd.0 as isize, (i == self.at) as u8 as f32, crate::motion::TOUCH);
            c.fill(r, 12., WHITE, 0.06 + 0.08 * on)?;
            if let Some(Some(b)) = icons.get(&w.app) {
                c.picture(b, rect(r.left + 9., r.top + 8., 16., 16.), 0., 1.)?;
                // Under the live picture, so it only shows for a window that has none.
                c.picture(b, rect((r.left + r.right) / 2. - 18., r.top + TITLE + (r.bottom - r.top - TITLE) / 2. - 22., 36., 36.), 0., 0.9)?;
            }
            c.text(&shell::title(w.hwnd), rect(r.left + 32., r.top, r.right - r.left - if self.peek { 66. } else { 40. }, TITLE), Font { size: 12., ..TEXT }, WHITE, 0.95)?;
            let (cross, over) = (self.cross(i), c.motion.to(3, w.hwnd.0 as isize, (self.over == Some(i)) as u8 as f32, crate::motion::TOUCH));
            c.fill(cross, 8., [0.90, 0.25, 0.25], 0.9 * over)?;
            c.text("\u{E8BB}", cross, Font { size: 9., icons: true, centre: true, bold: false }, WHITE, 0.35 + 0.35 * on + 0.3 * over)?;
            // The key that goes there. While something is typed, numbers are part of it.
            if !self.peek && self.query.is_empty() && i < 9 { c.text(&(i + 1).to_string(), rect(cross.left - 14., r.top, 14., TITLE), Font { size: 11., centre: true, bold: true, ..TEXT }, WHITE, 0.45 + 0.35 * on)?; }
        }
        Ok(())
    }
    /// Asks Windows to show each window live inside its card. Of a minimised one it kept the last picture.
    pub fn link(&mut self, scale: f32) {
        self.clear();
        for (i, w) in self.shown.iter().enumerate() {
            unsafe {
                let Ok(t) = DwmRegisterThumbnail(self.window, w.hwnd) else { continue };
                self.thumbs.push(t);
                // A window that was never drawn has no more than a title bar to show.
                let Some(s) = DwmQueryThumbnailSourceSize(t).ok().filter(|s| s.cy > 60) else { continue };
                let r = self.grid.card(i);
                let (bw, bh) = (r.right - r.left - 16., r.bottom - r.top - TITLE - 8.);
                let k = (bw / s.cx.max(1) as f32).min(bh / s.cy.max(1) as f32);
                let (tw, th) = (s.cx as f32 * k, s.cy as f32 * k);
                let (x, y) = (r.left + 8. + (bw - tw) / 2., r.top + TITLE + (bh - th) / 2.);
                let to = RECT { left: (x * scale) as i32, top: (y * scale) as i32, right: ((x + tw) * scale) as i32, bottom: ((y + th) * scale) as i32 };
                let _ = DwmUpdateThumbnailProperties(t, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE, rcDestination: to, fVisible: TRUE, ..Default::default() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cards_fit() {
        for n in [1, 2, 5, 9, 24, 40] {
            let g = grid(n, 1800., 1000., TOP);
            assert!(g.w <= 1800. && g.h <= 1000., "{n}: {g:?}");
            let last = g.card(n - 1);
            assert!(last.right <= g.w && last.bottom <= g.h, "{n}");
        }
        assert_eq!(grid(3, 1800., 1000., TOP).k, 1.);
        assert!(grid(1, 1800., 1000., GAP).w < 270.);
    }
}
