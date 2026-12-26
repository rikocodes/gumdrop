//! Image decoding (WIC) and the colours taken from a wallpaper.
use crate::shade::{Cells, CELLS};
use windows::{core::{Result, HSTRING}, Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*}};

pub struct Image { pub w: u32, pub h: u32, pub bgra: Vec<u8> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette { pub back: [f32; 3], pub accent: [f32; 3] }
impl Default for Palette {
    fn default() -> Self { palette_for(0.6, 0.5) }
}

/// Decodes to premultiplied BGRA with the shorter side at `side` pixels.
unsafe fn decode(f: &IWICImagingFactory, d: &IWICBitmapDecoder, side: u32) -> Result<Image> {
    let frame = d.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    frame.GetSize(&mut w, &mut h)?;
    // A very long and thin picture would need more memory than the whole app.
    let k = (side as f32 / w.min(h).max(1) as f32).min(side as f32 * 8. / w.max(h).max(1) as f32);
    let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
    let scaler = f.CreateBitmapScaler()?;
    scaler.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
    let conv = f.CreateFormatConverter()?;
    conv.Initialize(&scaler, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut bgra = vec![0; (w * h * 4) as usize];
    conv.CopyPixels(std::ptr::null(), w * 4, &mut bgra)?;
    Ok(Image { w, h, bgra })
}
fn factory() -> Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }

pub fn from_file(path: &HSTRING, side: u32) -> Result<Image> {
    unsafe {
        let f = factory()?;
        decode(&f, &f.CreateDecoderFromFilename(path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?, side)
    }
}
pub fn from_stream(s: &IStream, side: u32) -> Result<Image> {
    unsafe {
        let f = factory()?;
        decode(&f, &f.CreateDecoderFromStream(s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?, side)
    }
}

/// The picture melted into a few soft spots of colour, which the open pill lets drift behind its words.
pub fn melt(i: &Image) -> Cells {
    let (w, h) = (i.w as usize, i.h as usize);
    std::array::from_fn(|n| {
        let (cx, cy) = (n % CELLS, n / CELLS);
        let (mut sum, mut count) = ([0f32; 3], 0.);
        for y in cy * h / CELLS..((cy + 1) * h / CELLS).max(cy * h / CELLS + 1).min(h) { for x in cx * w / CELLS..((cx + 1) * w / CELLS).max(cx * w / CELLS + 1).min(w) { for c in 0..3 { sum[c] += i.bgra[(y * w + x) * 4 + c] as f32; } count += 1.; } }
        let v = sum.map(|c| c / f32::max(count, 1.));
        // A light cover would turn the panel grey and its words hard to read, so no part of the glow is brighter than this.
        let k = (110. / (v[0] * 0.11 + v[1] * 0.59 + v[2] * 0.3).max(1.)).min(1.);
        v.map(|c| c * k)
    })
}

/// Picks the hue that covers the most colourful area, then fixes lightness so white text stays readable.
pub fn palette(i: &Image) -> Palette {
    let mut hues = [0f32; 24];
    for p in i.bgra.chunks_exact(4) {
        let (h, s, v) = hsv(p[2] as f32 / 255., p[1] as f32 / 255., p[0] as f32 / 255.);
        hues[(h * 24.) as usize % 24] += s * s * v;
    }
    let (best, weight) = hues.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    let vivid = (weight / (i.w * i.h) as f32 * 8.).min(1.);
    palette_for((best as f32 + 0.5) / 24., vivid * 0.55)
}
fn palette_for(hue: f32, sat: f32) -> Palette { Palette { back: rgb(hue, sat, 0.11), accent: rgb(hue, sat, 1.0) } }

pub fn hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    if d == 0. { return (0., 0., max) }
    let h = if max == r { (g - b) / d } else if max == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
    ((h / 6.).rem_euclid(1.), d / max, max)
}
pub fn rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    [5., 3., 1.].map(|n: f32| { let k = (n + h * 6.) % 6.; v - v * s * k.min(4. - k).clamp(0., 1.) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn solid(b: u8, g: u8, r: u8) -> Image { Image { w: 4, h: 4, bgra: [b, g, r, 255].repeat(16) } }
    #[test] fn blue_wallpaper_gives_blue_accent_on_dark() {
        let p = palette(&solid(220, 60, 20));
        assert!(p.accent[2] > p.accent[0] && p.accent[2] > p.accent[1]);
        assert!(p.back.iter().all(|c| *c < 0.12));
    }
    #[test] fn melting_keeps_the_colours_where_they_are() {
        let half = Image { w: 8, h: 8, bgra: (0..64).flat_map(|n| if n % 8 < 4 { [200, 0, 0, 255] } else { [0, 0, 200, 255] }).collect() };
        let m = melt(&half);
        assert_eq!((m[0], m[CELLS - 1]), ([200., 0., 0.], [0., 0., 200.]));
        assert!(melt(&solid(255, 255, 255)).iter().flatten().all(|c| *c < 112.));
    }
    #[test] fn grey_wallpaper_stays_neutral() {
        let p = palette(&solid(128, 128, 128));
        assert_eq!(p.accent, [1., 1., 1.]);
    }
}
