//! Image decoding (WIC) and the colours taken from a wallpaper.
use crate::shade::{Cells, CELLS};
use windows::{core::{w, Interface, Result, HSTRING, PCWSTR}, Win32::{Foundation::{E_FAIL, GENERIC_READ}, Graphics::Imaging::*, System::Com::{StructuredStorage::PROPVARIANT, *}, UI::Shell::SHCreateMemStream}};

#[derive(Clone)]
pub struct Image { pub w: u32, pub h: u32, pub bgra: Vec<u8> }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette { pub back: [f32; 3], pub accent: [f32; 3] }
impl Default for Palette {
    fn default() -> Self { palette_for(0.6, 0.5) }
}

/// Decodes to premultiplied BGRA with the shorter side at `side` pixels.
unsafe fn decode(f: &IWICImagingFactory, d: &IWICBitmapDecoder, side: u32) -> Result<Image> {
    // An icon file holds the same picture in several sizes.
    let mut best = (0, d.GetFrame(0)?);
    if d.GetContainerFormat()? == GUID_ContainerFormatIco { for i in 0..d.GetFrameCount()? { let (f, mut w, mut h) = (d.GetFrame(i)?, 0, 0); f.GetSize(&mut w, &mut h)?; if w > best.0 { best = (w, f); } } }
    shrink(f, &best.1.cast()?, side)
}
/// The whole picture in the middle of a square, with nothing around it.
pub fn square(i: Image) -> Image {
    if i.w == i.h { return i }
    let side = i.w.max(i.h);
    let (x, y, line) = (((side - i.w) / 2) as usize, ((side - i.h) / 2) as usize, i.w as usize * 4);
    let mut bgra = vec![0; (side * side * 4) as usize];
    for (n, row) in i.bgra.chunks_exact(line).enumerate() { let at = ((y + n) * side as usize + x) * 4; bgra[at..at + line].copy_from_slice(row); }
    Image { w: side, h: side, bgra }
}
unsafe fn shrink(f: &IWICImagingFactory, from: &IWICBitmapSource, side: u32) -> Result<Image> {
    let (mut w, mut h) = (0, 0);
    from.GetSize(&mut w, &mut h)?;
    // A very long and thin picture would need more memory than the whole app.
    let k = (side as f32 / w.min(h).max(1) as f32).min(side as f32 * 8. / w.max(h).max(1) as f32);
    let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
    let scaler = f.CreateBitmapScaler()?;
    scaler.Initialize(from, w, h, WICBitmapInterpolationModeFant)?;
    raw(f, &scaler)
}
unsafe fn raw(f: &IWICImagingFactory, from: &IWICBitmapSource) -> Result<Image> {
    let (mut w, mut h) = (0, 0);
    from.GetSize(&mut w, &mut h)?;
    let conv = f.CreateFormatConverter()?;
    conv.Initialize(from, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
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
/// The first frame of a picture file that is in memory. One that would unpack to something huge is refused.
unsafe fn unpack(f: &IWICImagingFactory, file: &[u8]) -> Result<IWICBitmapSource> {
    let s = SHCreateMemStream(Some(file)).ok_or(E_FAIL)?;
    let p: IWICBitmapSource = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?.cast()?;
    let (mut w, mut h) = (0, 0);
    p.GetSize(&mut w, &mut h)?;
    if w as u64 * h as u64 > 50_000_000 { return Err(E_FAIL.into()) }
    Ok(p)
}
pub fn whole(file: &[u8]) -> Result<Image> { unsafe { let f = factory()?; raw(&f, &unpack(&f, file)?) } }
/// Its size, and a small copy that is `side` pixels at its longest.
pub fn glance(file: &[u8], side: u32) -> Result<(u32, u32, Image)> {
    unsafe {
        let (f, mut w, mut h) = (factory()?, 0, 0);
        let p = unpack(&f, file)?;
        p.GetSize(&mut w, &mut h)?;
        Ok((w, h, shrink(&f, &p, (side * w.min(h) / w.max(h).max(1)).max(1))?))
    }
}
pub fn png(file: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let f = factory()?;
        let (from, to) = (unpack(&f, file)?, SHCreateMemStream(None).ok_or(E_FAIL)?);
        let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&to, WICBitmapEncoderNoCache)?;
        let mut page = None;
        e.CreateNewFrame(&mut page, std::ptr::null_mut())?;
        let page = page.ok_or(E_FAIL)?;
        page.Initialize(None)?;
        page.WriteSource(&from, std::ptr::null())?;
        page.Commit()?;
        e.Commit()?;
        let mut n = 0;
        to.Seek(0, STREAM_SEEK_END, Some(&mut n))?;
        to.Seek(0, STREAM_SEEK_SET, None)?;
        let mut b = vec![0; n as usize];
        to.Read(b.as_mut_ptr() as _, n as u32, None).ok()?;
        Ok(b)
    }
}
/// Every frame of a GIF and the milliseconds it stays, or nothing for any other picture. A long one gets fewer and smaller frames, so it never takes more than about 32 MB.
pub fn moving(path: &HSTRING, side: u32) -> Result<Vec<(Image, u32)>> {
    const ROOM: f32 = 32e6;
    const MOST: u32 = 240;
    unsafe {
        let f = factory()?;
        let d = f.CreateDecoderFromFilename(path, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let count = d.GetFrameCount()?;
        if d.GetContainerFormat()? != GUID_ContainerFormatGif || count < 2 { return Ok(vec![]) }
        let part = |m: &IWICMetadataQueryReader, name: PCWSTR| { let mut v = PROPVARIANT::default(); m.GetMetadataByName(name, &mut v).ok()?; u32::try_from(&v).ok() };
        let all = d.GetMetadataQueryReader()?;
        let (w, h) = (part(&all, w!("/logscrdesc/Width")).unwrap_or(0) as usize, part(&all, w!("/logscrdesc/Height")).unwrap_or(0) as usize);
        if w * h == 0 || w * h > 1 << 24 { return Err(E_FAIL.into()) }
        let every = count.div_ceil(MOST);
        let short = w.min(h) as f32;
        let side = (short * (ROOM / (w * h * 4) as f32 / count.div_ceil(every) as f32).sqrt()).max(8.).min(short).min(side as f32) as u32;
        let (mut sheet, mut v): (_, Vec<(Image, u32)>) = (vec![0u8; w * h * 4], vec![]);
        for n in 0..count {
            // A frame only holds what changes, and says what becomes of it afterwards.
            let frame = d.GetFrame(n)?;
            let m = frame.GetMetadataQueryReader()?;
            let [x, y, after, wait] = [w!("/imgdesc/Left"), w!("/imgdesc/Top"), w!("/grctlext/Disposal"), w!("/grctlext/Delay")].map(|k| part(&m, k).unwrap_or(0));
            let (mut fw, mut fh) = (0, 0);
            frame.GetSize(&mut fw, &mut fh)?;
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
            let mut px = vec![0; fw as usize * fh as usize * 4];
            conv.CopyPixels(std::ptr::null(), fw * 4, &mut px)?;
            let before = (after == 3).then(|| sheet.clone());
            lay(&mut sheet, w, (x as usize, y as usize), &px, fw as usize, false);
            // Like browsers do it: one that asks for no time at all gets a tenth of a second.
            let wait = if wait < 2 { 100 } else { wait * 10 };
            if n % every == 0 { v.push((shrink(&f, &f.CreateBitmapFromMemory(w as u32, h as u32, &GUID_WICPixelFormat32bppPBGRA, w as u32 * 4, &sheet)?.cast()?, side)?, wait)) } else if let Some(l) = v.last_mut() { l.1 += wait }
            if let Some(b) = before { sheet = b } else if after == 2 { lay(&mut sheet, w, (x as usize, y as usize), &px, fw as usize, true) }
        }
        Ok(v)
    }
}
/// Puts one frame on the sheet, except where it is clear, or wipes the place where it was.
fn lay(sheet: &mut [u8], w: usize, (x, y): (usize, usize), px: &[u8], fw: usize, wipe: bool) {
    for (to, from) in sheet.chunks_exact_mut(w * 4).skip(y).zip(px.chunks_exact(fw * 4)) { for (a, b) in to.chunks_exact_mut(4).skip(x).zip(from.chunks_exact(4)) { if wipe { a.fill(0) } else if b[3] > 0 { a.copy_from_slice(b) } } }
}
/// How long frame `at` stays, and which one follows. The ones that would go by faster than twenty a second are left out.
pub fn after(waits: &[u32], at: usize) -> (usize, u32) {
    let (mut n, mut ms) = (at, 0);
    while ms < 50 { ms += waits[n]; n = (n + 1) % waits.len(); }
    (n, ms)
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
    #[test] fn squares() { let i = super::square(super::Image { w: 1, h: 3, bgra: vec![9; 12] }); assert_eq!((i.w, i.h, i.bgra.iter().filter(|b| **b == 9).count(), i.bgra[4]), (3, 3, 12, 9)); }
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
    /// A red square, then a green dot in its corner that goes again, then a blue one.
    #[test] fn a_gif_plays_as_it_should() {
        let mut g = b"GIF89a\x04\0\x04\0\xF1\0\0\xFF\0\0\0\xFF\0\0\0\xFF\0\0\0".to_vec();
        for (colour, side, at, after, wait) in [(0u8, 4u8, 0u8, 1u8, 7u8), (1, 1, 3, 2, 0), (2, 1, 0, 1, 20)] {
            g.extend([0x21, 0xF9, 4, after << 2, wait, 0, 0, 0, 0x2C, at, 0, at, 0, side, 0, side, 0, 0, 2]);
            // Each pixel by itself, with a fresh start in front, so every code is three bits long.
            let codes = (0..side as u32 * side as u32).flat_map(|_| [4, colour as u32]).chain([5]);
            let (mut bits, mut n, mut data) = (0u32, 0, vec![]);
            for c in codes { bits |= c << n; n += 3; while n >= 8 { data.push(bits as u8); bits >>= 8; n -= 8; } }
            if n > 0 { data.push(bits as u8); }
            g.push(data.len() as u8); g.extend(data); g.push(0);
        }
        g.push(0x3B);
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let p = std::env::temp_dir().join(format!("gumdrop-{}.gif", std::process::id()));
        std::fs::write(&p, &g).unwrap();
        let v = moving(&HSTRING::from(p.as_path()), 320);
        std::fs::remove_file(&p).unwrap();
        let v = v.unwrap();
        assert_eq!(v.iter().map(|f| f.1).collect::<Vec<_>>(), [70, 100, 200]);
        let px = |f: usize, x: usize, y: usize| <[u8; 4]>::try_from(&v[f].0.bgra[(y * 4 + x) * 4..][..4]).unwrap();
        let (red, green, blue) = ([0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255]);
        assert_eq!((v[0].0.w, px(0, 0, 0), px(0, 3, 3)), (4, red, red));
        assert_eq!((px(1, 0, 0), px(1, 3, 3)), (red, green));
        assert_eq!((px(2, 0, 0), px(2, 3, 3), px(2, 2, 2)), (blue, [0; 4], red));
    }
    #[test] fn fast_frames_are_left_out() {
        assert_eq!(after(&[100, 70], 1), (0, 70));
        assert_eq!(after(&[20; 5], 0), (3, 60));
        assert_eq!(after(&[20; 2], 1), (0, 60));
    }
    #[test] fn grey_wallpaper_stays_neutral() {
        let p = palette(&solid(128, 128, 128));
        assert_eq!(p.accent, [1., 1., 1.]);
    }
}
