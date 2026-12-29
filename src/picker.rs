//! The colour picker: the screens as they were a moment ago, and a loupe next to the mouse that names the colour under it.
use crate::{draw::*, image::Palette, words::t};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*}};

const ACROSS: i32 = 11; // pixels in the loupe
const DOT: f32 = 10.;
const PAD: f32 = 10.;
pub const SIZE: (f32, f32) = (ACROSS as f32 * DOT + PAD * 2., ACROSS as f32 * DOT + PAD * 2. + 40.);
const WHITE: [f32; 3] = [1.; 3];

/// What all screens showed, from `at` on, as blue, green, red and nothing.
pub struct Picker { at: (i32, i32), size: (i32, i32), dots: Vec<u8> }
impl Picker {
    pub fn new() -> Result<Self> {
        unsafe {
            let [x, y, w, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
            let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let screen = GetDC(None);
            let (to, mut bits) = (CreateCompatibleDC(Some(screen)), std::ptr::null_mut());
            let made = CreateDIBSection(Some(screen), &head, DIB_RGB_COLORS, &mut bits, None, 0);
            let r = made.and_then(|b| {
                let old = SelectObject(to, b.into());
                let done = BitBlt(to, 0, 0, w, h, Some(screen), x, y, SRCCOPY);
                let _ = GdiFlush();
                let dots = std::slice::from_raw_parts(bits as *const u8, w as usize * h as usize * 4).to_vec();
                SelectObject(to, old);
                let _ = DeleteObject(b.into());
                done.map(|_| Self { at: (x, y), size: (w, h), dots })
            });
            let _ = DeleteDC(to);
            ReleaseDC(None, screen);
            r
        }
    }
    /// The colour of one pixel of the desktop. None outside of it.
    pub fn colour(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let (x, y) = (x - self.at.0, y - self.at.1);
        if x < 0 || y < 0 || x >= self.size.0 || y >= self.size.1 { return None }
        let i = (y as usize * self.size.0 as usize + x as usize) * 4;
        Some([self.dots[i + 2], self.dots[i + 1], self.dots[i]])
    }
    pub fn all(&self) -> RECT { RECT { left: self.at.0, top: self.at.1, right: self.at.0 + self.size.0, bottom: self.at.1 + self.size.1 } }
    pub fn draw(&self, c: &mut Canvas, pal: Palette, p: POINT) -> Result<()> {
        c.plate(rect(0., 0., SIZE.0, SIZE.1), 18., crate::SHADE, pal)?;
        let (mid, shade) = (ACROSS / 2, |c: [u8; 3]| c.map(|v| v as f32 / 255.));
        for y in 0..ACROSS { for x in 0..ACROSS {
            if let Some(k) = self.colour(p.x + x - mid, p.y + y - mid) { c.fill(rect(PAD + x as f32 * DOT, PAD + y as f32 * DOT, DOT, DOT), 0., shade(k), 1.)?; }
        } }
        let at = PAD + mid as f32 * DOT;
        c.frame(rect(at - 1., at - 1., DOT + 2., DOT + 2.), 2., [0.; 3], 0.8)?;
        c.frame(rect(at, at, DOT, DOT), 1., [1.; 3], 1.)?;
        let Some(k) = self.colour(p.x, p.y) else { return Ok(()) };
        let y = PAD + ACROSS as f32 * DOT + 8.;
        c.fill(rect(PAD, y, 24., 24.), 7., shade(k), 1.)?;
        c.text(&hex(k), rect(PAD + 32., y - 4., SIZE.0 - 50., 18.), Font { bold: true, ..TEXT }, WHITE, 1.)?;
        c.text(t("Click copies"), rect(PAD + 32., y + 12., SIZE.0 - 50., 16.), Font { size: 11., ..TEXT }, WHITE, 0.65)
    }
}
pub fn hex(c: [u8; 3]) -> String { format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
/// Next to the mouse, on the side where there is room on this screen.
pub fn place(p: POINT, size: (i32, i32), gap: i32, screen: RECT) -> RECT {
    let one = |at: i32, long: i32, end: i32| if at + gap + long <= end { at + gap } else { at - gap - long };
    let (x, y) = (one(p.x, size.0, screen.right), one(p.y, size.1, screen.bottom));
    RECT { left: x, top: y, right: x + size.0, bottom: y + size.1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn names_and_places() {
        let p = Picker { at: (-2, 0), size: (2, 1), dots: vec![1, 2, 255, 0, 9, 8, 7, 0] };
        assert_eq!((p.colour(-2, 0).map(hex), p.colour(-1, 0), p.colour(0, 0), p.colour(-1, 1)), (Some("#FF0201".into()), Some([7, 8, 9]), None, None));
        let s = RECT { left: 0, top: 0, right: 1000, bottom: 800 };
        assert_eq!((place(POINT { x: 10, y: 10 }, (100, 100), 20, s).left, place(POINT { x: 950, y: 790 }, (100, 100), 20, s).top), (30, 670));
    }
}
