//! One shared canvas for every island. It is drawn only when something changed, then handed to Windows.
use crate::{frost::{Frost, Pane}, image::{Image, Palette}, look::{self, Look}, motion::{mix, Motion, TOUCH, GLIDE}, shade::{self, Field, Pixels, Shape}, skin::{self, Arrive, Motif}};
use std::{collections::HashMap, rc::Rc};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Gdi::*}, UI::WindowsAndMessaging::*}};
pub use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
pub use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F as Rect;

pub struct Canvas {
    dc: HDC, bitmap: HBITMAP, size: SIZE,
    pub rt: ID2D1DCRenderTarget, write: IDWriteFactory, fonts: Vec<(Font, IDWriteTextFormat)>, laid: HashMap<String, Vec<(Font, f32, f32, IDWriteTextLayout)>>, wide: HashMap<String, Vec<(Font, f32)>>, // words as they were laid out before, because that costs more than drawing them
    bits: *mut u8, pub after: Option<Light>, unlit: Vec<Unlit>, layers: Vec<Layers>, ground: Option<Ground>, stood: Vec<(HWND, Key)>, up: Option<(Rc<Image>, ID2D1Bitmap)>, rims: Vec<(Rect, f32, [[f32; 3]; 2])>, view: (f32, f32, f32), alpha: f32, // zoom, x and y, and how solid things are drawn
    pub motion: Motion, pub hold: bool, pub shadow: bool, pub fade: f32, pub last: (RECT, f32), // `hold` draws without showing
    pub look: Look, ink: [f32; 3], pub round: f32, pub clear: f32, blur: f32, bare: f32, pub open: f32, // what white stands for on the plate that is being drawn, how round and see-through the look is, from 0 to 1, how frosted that is, how much words need a shadow because of it, and how far the pill is open
    frost: Frost, pub panes: Vec<Pane>, // where the last picture has glass
}
/// What the shaders add to a finished picture: a pattern, clouds of colour with their strength, how far an arrival has come and what it looks like, and sound bars at a place. In units.
pub struct Light { pub outline: (Rect, f32), pub spare: (Rect, f32), pub field: Option<Field>, pub strength: f32, pub run: Option<(f32, [f32; 3])>, pub bars: Option<(f32, f32, [f32; 3])>, pub sound: [f32; 4], pub motif: Option<Motif>, pub arrive: Arrive }
/// The picture before that, so clouds and bars can move without drawing a single word again.
struct Unlit { window: HWND, at: RECT, outline: Shape, spare: Shape, scale: f32, edge: f32, bars: Option<(f32, f32, [f32; 3])>, sound: [f32; 4], motif: Option<Motif>, field: Option<Field>, strength: f32, light: bool, rims: Vec<(Rect, f32, [[f32; 3]; 2])>, bytes: Vec<u8> }
/// The plate of a window that stands still, so words can change without drawing it again. With a moving picture on it, also how that lies there and the words over it.
struct Layers { window: HWND, at: RECT, key: Key, under: Vec<u8>, moving: Option<(skin::Weave, Vec<u8>)> }
/// What a plate looks like. Another one has to be drawn.
#[derive(Clone, PartialEq)]
struct Key { size: (i32, i32), scale: f32, place: [f32; 4], radius: f32, look: (f32, f32, bool, f32), pal: Palette, skin: skin::Skin, picture: usize, of: (u32, u32) }
/// What the words that are being drawn will lie on: something kept, or something new that is kept from now on.
enum Ground { Kept(Option<Rc<Image>>), New { key: Key, under: Vec<u8>, moving: Option<(Rc<Image>, bool)> } }
#[derive(Clone, Copy, PartialEq)]
pub struct Font { pub size: f32, pub bold: bool, pub icons: bool, pub centre: bool }
const WHITE: [f32; 3] = [1.; 3];
/// White that stays white in a light look, for what lies on a colour of its own.
pub const PEARL: [f32; 3] = [0.999; 3];
pub const TEXT: Font = Font { size: 13., bold: false, icons: false, centre: false };

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { left: x, top: y, right: x + w, bottom: y + h } }
pub fn inside(r: &Rect, x: f32, y: f32) -> bool { x >= r.left && x < r.right && y >= r.top && y < r.bottom }

impl Canvas {
    pub fn new(w: i32, h: i32) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let (bitmap, bits) = surface(dc, w, h)?;
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let rt = d2d.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                // Software drawing: the islands are small, and a graphics device would cost more memory than the whole app.
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, ..Default::default() })?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self { dc, bitmap, size: SIZE { cx: w, cy: h }, rt, write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, fonts: vec![], laid: HashMap::new(), wide: HashMap::new(), bits, after: None, unlit: vec![], layers: vec![], ground: None, stood: vec![], up: None, rims: vec![], view: (1., 0., 0.), alpha: 1., motion: Default::default(), hold: false, shadow: false, fade: 1., last: Default::default(), look: Default::default(), ink: WHITE, round: 1., clear: 0., blur: 1., bare: 0., open: 0., frost: Default::default(), panes: vec![] })
        }
    }
    /// Changes how big the canvas is. It grows by itself when a window needs more room.
    pub fn resize(&mut self, w: i32, h: i32) -> Result<()> {
        if (w, h) == (self.size.cx, self.size.cy) { return Ok(()) }
        unsafe {
            let (b, bits) = surface(self.dc, w, h)?;
            let _ = DeleteObject(self.bitmap.into());
            (self.bitmap, self.bits) = (b, bits);
        }
        self.size = SIZE { cx: w, cy: h };
        Ok(())
    }
    pub fn size(&self) -> (i32, i32) { (self.size.cx, self.size.cy) }
    /// Draws in units of 1/96 inch and shows the result as window `h` at `r` (pixels), with `edge` units around it for the shadow.
    pub fn paint(&mut self, h: HWND, r: RECT, edge: f32, scale: f32, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let e = (edge * scale).round() as i32;
        let r = RECT { left: r.left - e, top: r.top - e, right: r.right + e, bottom: r.bottom + e };
        self.motion.window = h.0 as isize;
        self.last = (r, scale);
        self.round = self.motion.to(ROUND, 0, self.look.corners as f32 / 100., GLIDE).clamp(0., 1.);
        // Only the bar itself can be all clear. Windows that open, and the open pill, hold more words, so they stay frosted and never lose their ground.
        let open = if edge == crate::LIP { self.open.clamp(0., 1.) } else { 1. };
        self.clear = self.motion.to(CLEAR, 0, self.look.clear as f32 / 100., GLIDE).clamp(0., mix(1., look::CLEAR as f32 / 100., open));
        self.blur = if self.look.blur { 1. } else { open };
        self.bare = mix((self.clear / 0.4).min(1.), self.thin(), self.blur);
        let size = SIZE { cx: r.right - r.left, cy: r.bottom - r.top };
        self.resize(self.size.cx.max(size.cx), self.size.cy.max(size.cy))?;
        unsafe {
            self.rt.BindDC(self.dc, &RECT { left: 0, top: 0, right: size.cx, bottom: size.cy })?;
            self.rt.SetDpi(96. * scale, 96. * scale);
            self.rt.BeginDraw();
            self.panes.clear();
            self.shadow = false;
            (self.ground, self.rims) = (None, vec![]);
            self.rt.Clear(Some(&D2D1_COLOR_F::default()));
            self.look((1., e as f32 / scale, e as f32 / scale));
            let drawn = f(self);
            self.look((1., 0., 0.));
            self.rt.EndDraw(None, None)?;
            let after = self.after.take();
            drawn?;
            self.unlit.retain(|u| u.window != h);
            let ground = self.ground.take();
            let mut kept = self.layers.iter().position(|l| l.window == h).map(|n| self.layers.swap_remove(n));
            match ground {
                None => {}
                Some(Ground::Kept(frame)) => if let Some(mut l) = kept.take() { l.at = r; self.finish(&mut l, frame); self.layers.push(l); }
                Some(Ground::New { key, under, moving }) => {
                    let mut l = Layers { window: h, at: r, key, under, moving: None };
                    if let Some((frame, solid)) = moving {
                        let over = self.copy(r);
                        l.moving = Some((self.weave(&l.key, &frame, solid, r, e as f32 / scale)?, over));
                        self.put(&l, &frame);
                    } else { self.finish(&mut l, None); }
                    self.layers.push(l);
                }
            }
            // Over a picture the words have a shadow of their own.
            if self.bare > 0.01 && !self.shadow {
                let (panes, pale, k) = (self.panes.clone(), self.ink != WHITE, self.bare);
                let mut p = self.pixels(r);
                for a in panes { shade::halo(&mut p, Shape { l: a.x, t: a.y, r: a.x + a.w, b: a.y + a.h, radius: a.radius }, scale, k, pale); }
            }
            self.shine(h, r, scale, e as f32, after);
            if self.hold { return Ok(()) }
            // A window with live thumbnails cannot be see-through, so it gets a plain copy.
            if !WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32).contains(WS_EX_LAYERED) {
                SetWindowPos(h, Some(HWND_TOPMOST), r.left, r.top, size.cx, size.cy, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
                let to = GetDC(Some(h));
                let done = BitBlt(to, 0, 0, size.cx, size.cy, Some(self.dc), 0, 0, SRCCOPY);
                ReleaseDC(Some(h), to);
                return done
            }
            self.show(h, r)?;
            let fade = self.fade;
            self.frost.set(h, &self.panes.iter().filter(|_| self.blur > 0.01).map(|p| Pane { a: p.a * fade * self.blur, ..*p }).collect::<Vec<_>>());
            Ok(())
        }
    }
    /// How far past the point where a plate still carries its words, from 0 to 1.
    fn thin(&self) -> f32 { let most = look::CLEAR as f32 / 100.; ((self.clear - most) / (1. - most)).max(0.) }
    /// The blur behind a plate. It ends just inside the rim, so none of it sticks out.
    fn pane(&mut self, r: Rect, radius: f32) {
        let ((zoom, x, y), s) = (self.view, self.last.1);
        let k = zoom * s;
        let p = Pane { x: r.left * k + x * s + 0.5, y: r.top * k + y * s + 0.5, w: (r.right - r.left) * k - 1., h: (r.bottom - r.top) * k - 1., radius: radius * k - 0.5, a: self.alpha };
        if self.clear > 0.004 && !self.panes.contains(&p) { self.panes.push(p); }
    }
    /// The same for a picture of a whole window, whose corner is `edge` units outside.
    pub fn panes(&mut self, all: &[Pane], edge: f32) {
        let s = self.last.1;
        for p in all { self.pane(rect(p.x / s - edge, p.y / s - edge, p.w / s, p.h / s), p.radius / s); }
    }
    unsafe fn show(&self, h: HWND, r: RECT) -> Result<()> {
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (self.fade * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        UpdateLayeredWindow(h, None, Some(&POINT { x: r.left, y: r.top }), Some(&SIZE { cx: r.right - r.left, cy: r.bottom - r.top }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA)
    }
    /// The canvas as plain bytes, once Windows has finished drawing into it.
    fn pixels(&mut self, r: RECT) -> Pixels<'_> {
        let stride = self.size.cx as usize * 4;
        unsafe { let _ = GdiFlush(); Pixels { bytes: std::slice::from_raw_parts_mut(self.bits, stride * self.size.cy as usize), stride, w: (r.right - r.left) as usize, h: (r.bottom - r.top) as usize } }
    }
    fn shine(&mut self, window: HWND, at: RECT, scale: f32, edge: f32, l: Option<Light>) {
        let rims: Vec<_> = std::mem::take(&mut self.rims).into_iter().filter(|_| self.motion.at(LIGHT, 2) > 0.01 || self.motion.awake_id(window.0 as isize, LIGHT)).collect();
        if l.is_none() && rims.is_empty() { return }
        let l = l.unwrap_or(Light { outline: Default::default(), spare: Default::default(), field: None, strength: 0., run: None, bars: None, sound: [0.; 4], motif: None, arrive: Arrive::Light });
        let shape = |(r, radius): (Rect, f32)| Shape { l: r.left * scale + edge, t: r.top * scale + edge, r: r.right * scale + edge, b: r.bottom * scale + edge, radius: radius * scale };
        let (outline, spare) = (shape(l.outline), shape(l.spare));
        let bars = l.bars.map(|(x, y, c)| (x * scale + edge, y * scale + edge, c));
        let light = self.ink != WHITE;
        let mut p = self.pixels(at);
        let keep = l.field.is_some() || bars.is_some() || l.motif.is_some() || !rims.is_empty();
        let bytes = if keep { whole(&p) } else { vec![] };
        if let Some(m) = l.motif { skin::pattern(&mut p, outline, spare, scale, m, light); }
        if let Some(f) = &l.field { shade::glow(&mut p, outline, spare, f, l.strength, light); }
        if let Some((x, y, c)) = bars { shade::bars(&mut p, scale, (x, y), l.sound, c); }
        if let Some((at, c)) = l.run { if l.arrive == Arrive::Light { shade::edge(&mut p, outline, scale, at, c); } else { skin::arrival(&mut p, outline, scale, l.arrive, at, c); } }
        let u = Unlit { window, at, outline, spare, scale, edge, bars, sound: l.sound, motif: l.motif, field: l.field, strength: l.strength, light, rims, bytes };
        self.lit(&u);
        if keep { self.unlit.push(u); }
    }
    /// Moves the pattern, the clouds or the bars on in a window that is otherwise at rest. `motif` is how far the pattern has come and how loud it is. False when it has to be drawn instead.
    pub fn relight(&mut self, window: HWND, field: Option<(Field, f32)>, sound: [f32; 4], motif: (f32, f32)) -> bool {
        let Some(u) = self.unlit.iter_mut().find(|u| u.window == window) else { return false };
        u.sound = sound;
        if let Some(m) = &mut u.motif { (m.phase, m.beat) = motif; }
        if let Some((f, strength)) = field { (u.field, u.strength) = (Some(f), strength); }
        self.again(window)
    }
    /// Shows a window again in which only the light of the mouse moved, or what `relight` moved. False when it has to be drawn instead.
    pub fn again(&mut self, window: HWND) -> bool {
        let Some(n) = self.unlit.iter().position(|u| u.window == window) else { return false };
        let u = self.unlit.swap_remove(n);
        // The canvas may have shrunk since, after another window closed.
        if self.resize(self.size.cx.max(u.at.right - u.at.left), self.size.cy.max(u.at.bottom - u.at.top)).is_err() { return false }
        let mut p = self.pixels(u.at);
        for (to, from) in p.bytes.chunks_exact_mut(p.stride).zip(u.bytes.chunks_exact(p.w * 4)) { to[..from.len()].copy_from_slice(from); }
        if let Some(m) = u.motif { skin::pattern(&mut p, u.outline, u.spare, u.scale, m, u.light); }
        if let Some(f) = &u.field { shade::glow(&mut p, u.outline, u.spare, f, u.strength, u.light); }
        if let Some((x, y, c)) = u.bars { shade::bars(&mut p, u.scale, (x, y), u.sound, c); }
        self.lit(&u);
        let r = unsafe { self.show(window, u.at) };
        self.unlit.push(u);
        r.is_ok()
    }
    /// The light of the mouse on the rims.
    fn lit(&mut self, u: &Unlit) {
        let [x, y, lit] = [0, 1, 2].map(|n| self.motion.at_in(u.window.0 as isize, LIGHT, n));
        if lit <= 0.01 { return }
        let edge = u.edge;
        let mut p = self.pixels(u.at);
        for (r, radius, colours) in &u.rims { shade::rim(&mut p, Shape { l: r.left, t: r.top, r: r.right, b: r.bottom, radius: *radius }, u.scale, (x * u.scale + edge, y * u.scale + edge), (90. * u.scale, 60. * u.scale), *colours, 0.85 * lit); }
    }
    /// A plate that words and buttons lie on, with your picture on it: a `frame` when it moves. While it stands still it is drawn only once.
    pub fn ground(&mut self, r: Rect, radius: f32, edge: f32, pal: Palette, picture: Option<&(ID2D1Bitmap, bool)>, frame: Option<Rc<Image>>, skin: &skin::Skin) -> Result<()> {
        let (window, (at, scale)) = (HWND(self.motion.window as _), self.last);
        let key = Key { size: (at.right - at.left, at.bottom - at.top), scale, place: [r.left, r.top, r.right, r.bottom], radius, look: (self.round, self.clear, self.look.flat, self.blur), pal, skin: skin.clone(),
            picture: if frame.is_some() { 1 } else { picture.map_or(0, |p| p.0.as_raw() as usize) }, of: frame.as_ref().map_or((0, 0), |f| (f.w, f.h)) };
        if self.layers.iter().any(|l| l.window == window && l.key == key) {
            // As if the plate had been drawn.
            self.on(pal);
            self.pane(r, radius * self.round);
            self.rim(r, radius * self.round, pal);
            self.shadow = picture.is_some();
            self.wipe();
            self.ground = Some(Ground::Kept(frame));
            return Ok(())
        }
        // One that is still changing is not worth keeping.
        let still = self.stood.iter().any(|s| s.0 == window && s.1 == key);
        self.stood.retain(|s| s.0 != window);
        self.plate(r, radius, edge, pal)?;
        let mut moving = None;
        if let Some(p) = picture {
            self.shadow = true;
            match frame {
                Some(f) if still => moving = Some((f, p.1)),
                Some(f) => {
                    if !self.up.as_ref().is_some_and(|u| Rc::ptr_eq(&u.0, &f)) { let b = self.bitmap(&f)?; self.up = Some((f, b)); }
                    if let Some((_, b)) = self.up.clone() { self.backdrop(&(b, p.1), inner(r), radius - 1., skin)?; }
                }
                None => self.backdrop(p, inner(r), radius - 1., skin)?,
            }
        }
        if still {
            unsafe { self.rt.EndDraw(None, None)?; }
            let under = self.copy(at);
            unsafe { self.rt.BeginDraw(); }
            self.wipe();
            self.ground = Some(Ground::New { key: key.clone(), under, moving });
        }
        self.stood.push((window, key));
        Ok(())
    }
    /// Puts what lies under the words behind them, and what they are over a moving picture aside.
    fn finish(&mut self, l: &mut Layers, frame: Option<Rc<Image>>) {
        let Some(frame) = frame else { return skin::lay(&mut self.pixels(l.at), &l.under) };
        let over = self.copy(l.at);
        if let Some(m) = &mut l.moving { m.1 = over; }
        self.put(l, &frame);
    }
    fn put(&mut self, l: &Layers, frame: &Image) -> bool { l.moving.as_ref().is_some_and(|(w, over)| w.put(&mut self.pixels(l.at), &l.under, over, (frame.w, frame.h), &frame.bgra)) }
    /// Puts the next frame of your picture between what lies under and over it, in a window that is otherwise at rest. False when it has to be drawn instead.
    pub fn next(&mut self, window: HWND, frame: &Image, sound: [f32; 4], motif: (f32, f32)) -> bool {
        let Some(n) = self.layers.iter().position(|l| l.window == window && l.moving.is_some()) else { return false };
        let l = self.layers.swap_remove(n);
        let at = l.at;
        if self.resize(self.size.cx.max(at.right - at.left), self.size.cy.max(at.bottom - at.top)).is_err() || !self.put(&l, frame) { return false }
        self.layers.push(l);
        let Some(n) = self.unlit.iter().position(|u| u.window == window) else { return unsafe { self.show(window, at).is_ok() } };
        // The pattern, the sound bars and the light of the mouse go on top of the new frame.
        self.unlit[n].bytes = self.copy(at);
        self.relight(window, None, sound, motif)
    }
    fn copy(&mut self, at: RECT) -> Vec<u8> { whole(&self.pixels(at)) }
    /// How a moving picture lies on the plate `k`. `edge` is in units.
    fn weave(&mut self, k: &Key, frame: &Image, solid: bool, at: RECT, edge: f32) -> Result<skin::Weave> {
        let [left, top, right, bottom] = k.place;
        let (of, place) = ((frame.w, frame.h), inner(Rect { left, top, right, bottom }));
        let white = self.bitmap(&Image { w: of.0, h: of.1, bgra: vec![255; (of.0 * of.1 * 4) as usize] })?;
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&D2D1_COLOR_F::default()));
            self.look((1., edge, edge));
            let drawn = self.backdrop(&(white, solid), place, k.radius - 1., &k.skin);
            self.look((1., 0., 0.));
            self.rt.EndDraw(None, None)?;
            drawn?;
        }
        let mask = self.copy(at);
        let (zoom, x, y, _) = k.skin.place((of.0 as f32, of.1 as f32), (place.right - place.left, place.bottom - place.top), solid);
        Ok(skin::Weave::new(&mask, (at.right - at.left) as usize, of, [place.left + x, place.top + y].map(|from| (-(edge + from) / zoom, 1. / (k.scale * zoom)))))
    }
    /// Lets go of what was kept for windows that are gone.
    pub fn forget(&mut self) { self.unlit.clear(); self.layers.clear(); self.stood.clear(); self.up = None; }
    pub fn forget_one(&mut self, window: HWND) { self.unlit.retain(|u| u.window != window); }
    pub fn bitmap(&self, i: &Image) -> Result<ID2D1Bitmap> {
        let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
        unsafe { self.rt.CreateBitmap(D2D_SIZE_U { width: i.w, height: i.h }, Some(i.bgra.as_ptr() as _), i.w * 4, &p) }
    }
    /// Everything on a plate is white, or the amber that asks for attention. On a light plate both are dark.
    fn on_plate(&self, c: [f32; 3]) -> [f32; 3] { if self.ink == WHITE { c } else if c == WHITE { self.ink } else if c == crate::AMBER { [0.70, 0.35, 0.] } else { c } }
    fn brush(&self, c: [f32; 3], a: f32) -> Result<ID2D1SolidColorBrush> {
        let c = self.on_plate(c);
        unsafe { self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: a * self.alpha }, None) }
    }
    /// Corners follow the look. Small things that are all round, such as dots and knobs, stay so.
    fn corner(&self, r: &Rect, radius: f32) -> f32 { let side = (r.right - r.left).min(r.bottom - r.top); if side <= 32. && radius * 2. >= side - 1. { radius } else { radius * self.round } }
    pub fn fill(&self, r: Rect, radius: f32, c: [f32; 3], a: f32) -> Result<()> {
        self.shape(r, self.corner(&r, radius), c, a)
    }
    /// The same with exactly this radius, whatever the look.
    pub fn shape(&self, r: Rect, radius: f32, c: [f32; 3], a: f32) -> Result<()> {
        unsafe { self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &self.brush(c, a)?); }
        Ok(())
    }
    /// Only the outline.
    pub fn frame(&self, r: Rect, radius: f32, c: [f32; 3], a: f32) -> Result<()> {
        let radius = self.corner(&r, radius);
        unsafe { self.rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &self.brush(c, a)?, 2., None); }
        Ok(())
    }
    /// A dot that is solid at `hollow` 0 and a thin ring at 1.
    pub fn dot(&self, x: f32, y: f32, hollow: f32, size: f32, c: [f32; 3], a: f32) -> Result<()> {
        let hollow = hollow.clamp(0., 1.);
        let r = (2.25 + 0.75 * hollow) * size;
        let line = r + (1.2 - r) * hollow;
        unsafe { self.rt.DrawEllipse(&D2D1_ELLIPSE { point: point(x, y), radiusX: r - line / 2., radiusY: r - line / 2. }, &self.brush(c, a)?, line, None); }
        Ok(())
    }
    /// Centre-crops the picture into `r` with rounded corners.
    pub fn picture(&self, b: &ID2D1Bitmap, r: Rect, radius: f32, a: f32) -> Result<()> {
        let (a, radius) = (a * self.alpha, self.corner(&r, radius));
        unsafe {
            let s = b.GetSize();
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let k = (w / s.width).max(h / s.height);
            if radius == 0. { self.rt.DrawBitmap(b, Some(&r), a, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); return Ok(()) }
            let fit = windows_numerics(k, r.left - (s.width * k - w) / 2., r.top - (s.height * k - h) / 2.);
            let brush = self.rt.CreateBitmapBrush(b, None, Some(&D2D1_BRUSH_PROPERTIES { opacity: a, transform: fit }))?;
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &brush);
        }
        Ok(())
    }
    /// A picture of your own on the plate `r`, where the style puts it. A `solid` one fades out where it ends on the plate.
    pub fn backdrop(&mut self, (b, solid): &(ID2D1Bitmap, bool), r: Rect, radius: f32, skin: &skin::Skin) -> Result<()> {
        self.shadow = true;
        let radius = radius * self.round;
        let (s, w) = (unsafe { b.GetSize() }, r.right - r.left);
        let (k, x, y, (from, to)) = skin.place((s.width, s.height), (w, r.bottom - r.top), *solid);
        unsafe {
            // One that is drawn much smaller than it is would get jagged edges otherwise.
            let mode = D2D1_BITMAP_BRUSH_PROPERTIES1 { interpolationMode: if k < 0.5 { D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR } else { D2D1_INTERPOLATION_MODE_LINEAR }, ..Default::default() };
            let brush = self.rt.cast::<ID2D1DeviceContext>()?.CreateBitmapBrush(b, Some(&mode), Some(&D2D1_BRUSH_PROPERTIES { opacity: skin.show as f32 / 100. * self.alpha, transform: windows_numerics(k, r.left + x, r.top + y) }))?;
            let (left, right) = (from > 0.5, to < w - 0.5);
            let fade = *solid && (left || right);
            if fade {
                let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: point(r.left + from, 0.), endPoint: point(r.left + to, 0.) };
                let soft = (w * 0.42 / (to - from)).min(if left && right { 0.45 } else { 0.7 });
                let mask = self.rt.CreateLinearGradientBrush(&ends, None, &self.stops(&[(0., WHITE, !left as u8 as f32), (soft, WHITE, 1.), (1. - soft, WHITE, 1.), (1., WHITE, !right as u8 as f32)][if left { 0 } else { 2 }..if right { 4 } else { 2 }])?)?;
                let layer = D2D1_LAYER_PARAMETERS { contentBounds: r, geometricMask: Default::default(), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: windows_numerics(1., 0., 0.), opacity: 1., opacityBrush: std::mem::ManuallyDrop::new(Some(mask.cast()?)), layerOptions: D2D1_LAYER_OPTIONS_NONE };
                self.rt.PushLayer(&layer, None);
                drop(std::mem::ManuallyDrop::into_inner(layer.opacityBrush));
            }
            self.rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius }, &brush);
            if fade { self.rt.PopLayer(); }
        }
        Ok(())
    }
    /// They depend on the language.
    pub fn forget_fonts(&mut self) { self.fonts.clear(); self.laid.clear(); self.wide.clear(); }
    fn format(&mut self, f: Font) -> Result<IDWriteTextFormat> {
        if let Some((_, t)) = self.fonts.iter().find(|x| x.0 == f) { return Ok(t.clone()) }
        unsafe {
            let family = if f.icons { w!("Segoe Fluent Icons") } else if f.size >= 18. { w!("Segoe UI Variable Display") } else { w!("Segoe UI Variable Text") };
            let t = self.write.CreateTextFormat(family, None, if f.bold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, f.size, &HSTRING::from(crate::words::locale()))?;
            t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if f.centre { t.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?; }
            t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &self.write.CreateEllipsisTrimmingSign(&t)?)?;
            self.fonts.push((f, t.clone()));
            Ok(t)
        }
    }
    /// Words in a room of this size. The same ones are laid out only once.
    fn lay(&mut self, s: &str, f: Font, w: f32, h: f32) -> Result<IDWriteTextLayout> {
        if let Some(l) = self.laid.get(s).and_then(|v| v.iter().find(|l| (l.0, l.1, l.2) == (f, w, h))) { return Ok(l.3.clone()) }
        let t = self.format(f)?;
        let l = unsafe { self.write.CreateTextLayout(&s.encode_utf16().collect::<Vec<u16>>(), &t, w, h)? };
        // Words that change or grow leave old ones behind.
        if self.laid.values().map(Vec::len).sum::<usize>() >= 300 { self.laid.clear(); }
        self.laid.entry(s.into()).or_default().push((f, w, h, l.clone()));
        Ok(l)
    }
    pub fn text(&mut self, s: &str, r: Rect, f: Font, c: [f32; 3], a: f32) -> Result<()> {
        // On a picture the words are less grey and get a thin shadow, so they stay readable without darkening the picture much.
        let on = self.shadow && c == WHITE;
        let a = if on { a.max(0.).sqrt() } else if c == WHITE { mix(a, a.max(0.).powf(0.25), self.bare) } else { a };
        let (l, b) = (self.lay(s, f, (r.right - r.left).max(0.), (r.bottom - r.top).max(0.))?, self.brush(c, a)?);
        if on {
            let v = if self.ink == WHITE { 0. } else { 1. };
            let under = unsafe { self.rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: v, g: v, b: v, a: a * self.alpha * 0.8 }, None)? };
            unsafe { self.rt.DrawTextLayout(point(r.left, r.top + 1.), &l, &under, D2D1_DRAW_TEXT_OPTIONS_CLIP); }
        }
        unsafe { self.rt.DrawTextLayout(point(r.left, r.top), &l, &b, D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT); }
        Ok(())
    }
    pub fn width(&mut self, s: &str, f: Font) -> f32 {
        if let Some(w) = self.wide.get(s).and_then(|v| v.iter().find(|w| w.0 == f)) { return w.1 }
        let Ok(t) = self.format(f) else { return 0. };
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { if let Ok(l) = self.write.CreateTextLayout(&s.encode_utf16().collect::<Vec<u16>>(), &t, 2000., 100.) { let _ = l.GetMetrics(&mut m); } }
        let w = m.widthIncludingTrailingWhitespace.ceil();
        if self.wide.len() >= 500 { self.wide.clear(); }
        self.wide.entry(s.into()).or_default().push((f, w));
        w
    }

    fn look(&mut self, v: (f32, f32, f32)) { self.view = v; unsafe { self.rt.SetTransform(&windows_numerics(v.0, v.1, v.2)); } }
    /// Draws `f` zoomed by `k` around `about`, moved by `by`, and `a` solid.
    pub fn moved<R>(&mut self, k: f32, about: (f32, f32), by: (f32, f32), a: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        let (view, alpha) = (self.view, self.alpha);
        let (zoom, x, y) = view;
        self.look((zoom * k, zoom * (about.0 - k * about.0 + by.0) + x, zoom * (about.1 - k * about.1 + by.1) + y));
        self.alpha *= a.clamp(0., 1.);
        let r = f(self);
        self.alpha = alpha;
        self.look(view);
        r
    }
    /// Draws `f` out of focus by about `radius` units. It is drawn several times over, so only for something small that is on its way.
    pub fn soft(&mut self, radius: f32, mut f: impl FnMut(&mut Self) -> Result<()>) -> Result<()> {
        if radius < 0.4 || !self.motion.on { return f(self) }
        for i in 0..12 {
            let (turn, far) = (i as f32 * 2.4, radius * ((i as f32 + 0.5) / 12.).sqrt());
            self.moved(1., (0., 0.), (turn.cos() * far, turn.sin() * far), 0.15, &mut f)?;
        }
        Ok(())
    }
    pub fn clip<R>(&mut self, r: Rect, f: impl FnOnce(&mut Self) -> R) -> R {
        unsafe { self.rt.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED); }
        let v = f(self);
        unsafe { self.rt.PopAxisAlignedClip(); }
        v
    }
    fn stops(&self, v: &[(f32, [f32; 3], f32)]) -> Result<ID2D1GradientStopCollection> {
        let v: Vec<_> = v.iter().map(|(p, c, a)| D2D1_GRADIENT_STOP { position: *p, color: D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: a * self.alpha } }).collect();
        unsafe { self.rt.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) }
    }
    /// Words from here on lie on this background.
    pub fn on(&mut self, pal: Palette) { self.ink = look::ink(pal.back); }
    /// Makes what was drawn there see-through again.
    pub fn wipe(&self) { unsafe { self.rt.Clear(Some(&D2D1_COLOR_F::default())); } }
    /// What everything sits on: lit from above, with a soft shadow of `edge` units and a rim that catches light near the mouse.
    pub fn plate(&mut self, r: Rect, radius: f32, edge: f32, pal: Palette) -> Result<()> {
        self.on(pal);
        let (radius, light, flat) = (radius * self.round, self.ink != WHITE, self.look.flat);
        // Clear glass without frost loses its shadow and rim too, until only what lies on it is left.
        let edges = mix(1. - self.thin(), 1., self.blur);
        let dark = if flat || light { 0.18 } else { 0.30 } * edges;
        let round = |r: Rect, k: f32| D2D1_ROUNDED_RECT { rect: Rect { left: r.left - k, top: r.top - k, right: r.right + k, bottom: r.bottom + k }, radiusX: radius + k, radiusY: radius + k };
        let drop = edge * 0.2;
        let below = Rect { top: r.top + drop, bottom: r.bottom + drop, ..r };
        let reach = edge - drop;
        self.pane(r, radius);
        self.rim(r, radius, pal);
        unsafe {
            self.rt.FillRoundedRectangle(&round(below, 0.), &self.brush([0.; 3], dark * (1. - self.clear))?);
            // Rings instead of a blur: only the outline costs anything.
            for i in 0..reach as i32 { let k = 1. - (i as f32 + 0.5) / reach; self.rt.DrawRoundedRectangle(&round(below, i as f32 + 0.5), &self.brush([0.; 3], dark * k * k)?, 1., None); }
            let line = |a: &ID2D1GradientStopCollection| self.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: point(0., r.top), endPoint: point(0., r.bottom) }, None, a);
            self.rt.FillRoundedRectangle(&round(r, 0.), &line(&self.stops(&[(0., pal.back.map(|c| c + if flat || light { 0. } else { 0.045 }), 1. - self.clear), (1., pal.back, 1. - self.clear)])?)?);
            let rim = round(r, -0.5);
            self.rt.DrawRoundedRectangle(&rim, &line(&self.stops(&if light { [(0., [0.; 3], 0.06), (0.5, [0.; 3], 0.08), (1., [0.; 3], 0.14)] } else { [(0., WHITE, 0.20 + 0.25 * self.clear), (0.5, WHITE, 0.07 + 0.15 * self.clear), (1., WHITE, 0.05 + 0.15 * self.clear)] }.map(|(at, c, a)| (at, c, a * edges)))?)?, 1., None);
        }
        Ok(())
    }
    /// Remembers a rim that the light of the mouse falls on, in pixels.
    fn rim(&mut self, r: Rect, radius: f32, pal: Palette) {
        if self.look.flat || self.alpha < 0.99 { return }
        let ((zoom, x, y), s) = (self.view, self.last.1);
        let (k, first) = (zoom * s, if self.ink != WHITE { pal.accent } else { pal.accent.map(|c| mix(c, 1., 0.35)) });
        self.rims.push((Rect { left: r.left * k + x * s, top: r.top * k + y * s, right: r.right * k + x * s, bottom: r.bottom * k + y * s }, radius * k, [first, pal.accent]));
    }
    /// Moves the light on the rim of `window` to the mouse, or puts it out.
    pub fn light(&mut self, window: HWND, at: Option<(f32, f32)>) {
        self.motion.window = window.0 as isize;
        if let Some((x, y)) = at {
            if self.motion.at(LIGHT, 2) < 0.05 { self.motion.set(LIGHT, 0, x); self.motion.set(LIGHT, 1, y); }
            self.motion.to(LIGHT, 0, x, TOUCH);
            self.motion.to(LIGHT, 1, y, TOUCH);
        }
        self.motion.from(LIGHT, 2, 0., at.is_some() as u8 as f32, GLIDE);
    }
    /// One highlight that glides from item to item, and fades where it stands when there is none.
    pub fn glow(&mut self, id: u32, at: Option<Rect>, radius: f32, c: [f32; 3], a: f32) -> Result<()> {
        let was = self.motion.at(id, 4);
        let k = self.motion.from(id, 4, 0., at.is_some() as u8 as f32, TOUCH);
        if let Some(r) = at { for (i, v) in [r.left, r.top, r.right, r.bottom].into_iter().enumerate() { if was < 0.05 { self.motion.set(id, i as isize, v); } self.motion.to(id, i as isize, v, GLIDE); } }
        if k < 0.01 { return Ok(()) }
        let [l, t, r, b] = [0, 1, 2, 3].map(|i| self.motion.at(id, i));
        self.fill(Rect { left: l, top: t, right: r, bottom: b }, radius, c, a * k)
    }
    /// Text that rolls to its new value. When only some digits changed, only those roll.
    pub fn roll(&mut self, id: u32, s: &str, r: Rect, f: Font, c: [f32; 3], a: f32) -> Result<()> {
        let (old, k) = self.motion.swap(id, 0, s);
        if k >= 1. { return self.text(s, r, f, c, a) }
        let (away, near) = (-9. * k, 9. * (1. - k));
        self.clip(r, |c2| {
            let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), s.chars().collect());
            if o.len() != n.len() || !f.centre || !n.iter().any(|c| c.is_ascii_digit()) || o.iter().zip(&n).filter(|(a, b)| a != b).any(|(a, b)| !a.is_ascii_digit() || !b.is_ascii_digit()) {
                c2.moved(1., (0., 0.), (0., away * 0.5), 1. - k * 1.8, |c2| c2.soft(k * 5., |c2| c2.text(&old, r, f, c, a)))?;
                return c2.moved(1., (0., 0.), (0., near * 0.5), k * 1.6 - 0.6, |c2| c2.soft((1. - k) * 5., |c2| c2.text(s, r, f, c, a)))
            }
            let left = (r.left + r.right - c2.width(s, f)) / 2.;
            let mut done = String::new();
            for (o, n) in o.iter().zip(&n) {
                let x = left + if done.is_empty() { 0. } else { c2.width(&done, f) };
                let (cell, plain) = (rect(x, r.top, 40., r.bottom - r.top), Font { centre: false, ..f });
                if o == n { c2.text(&n.to_string(), cell, plain, c, a)?; } else {
                    c2.moved(1., (0., 0.), (0., away), 1. - k * 1.6, |c2| c2.text(&o.to_string(), cell, plain, c, a))?;
                    c2.moved(1., (0., 0.), (0., near), k, |c2| c2.text(&n.to_string(), cell, plain, c, a))?;
                }
                done.push(*n);
            }
            Ok(())
        })
    }
    /// A circle that empties clockwise.
    pub fn ring(&self, x: f32, y: f32, radius: f32, left: f32, c: [f32; 3]) -> Result<()> {
        unsafe {
            self.rt.DrawEllipse(&D2D1_ELLIPSE { point: point(x, y), radiusX: radius, radiusY: radius }, &self.brush([1.; 3], 0.16)?, 2.5, None);
            let left = left.clamp(0., 0.999);
            if left <= 0. { return Ok(()) }
            let path = self.rt.GetFactory()?.CreatePathGeometry()?;
            let s = path.Open()?;
            let end = -std::f32::consts::FRAC_PI_2 - left * std::f32::consts::TAU;
            s.BeginFigure(point(x, y - radius), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT { point: point(x + radius * end.cos(), y + radius * end.sin()), size: D2D_SIZE_F { width: radius, height: radius }, rotationAngle: 0.,
                sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, arcSize: if left > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            s.Close()?;
            self.rt.DrawGeometry(&path, &self.brush(c, 1.)?, 2.5, None);
        }
        Ok(())
    }
    /// A copy of what was drawn last, so a window can move without drawing its contents again.
    pub fn shot(&self) -> Result<ID2D1Bitmap> {
        let r = self.last.0;
        let p = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. };
        unsafe { let _ = GdiFlush(); self.rt.CreateBitmap(D2D_SIZE_U { width: (r.right - r.left) as u32, height: (r.bottom - r.top) as u32 }, Some(self.bits as _), self.size.cx as u32 * 4, &p) }
    }
    /// Writes what was drawn last to a picture file.
    #[cfg(test)] pub fn save(&mut self, path: &str) {
        let p = self.pixels(self.last.0);
        let mut f = [b"BM".as_slice(), &[0; 8], &54u32.to_le_bytes(), &40u32.to_le_bytes(), &(p.w as i32).to_le_bytes(), &(-(p.h as i32)).to_le_bytes(), &[1, 0, 32, 0], &[0; 24]].concat();
        for row in p.bytes.chunks_exact(p.stride).take(p.h) { f.extend_from_slice(&row[..p.w * 4]); }
        std::fs::write(path, f).unwrap();
    }
    /// Puts the part of a shot that was at `r` back at `r`.
    pub fn piece(&self, b: &ID2D1Bitmap, r: Rect, edge: f32, s: f32) {
        let from = Rect { left: (r.left + edge) * s, top: (r.top + edge) * s, right: (r.right + edge) * s, bottom: (r.bottom + edge) * s };
        unsafe { self.rt.DrawBitmap(b, Some(&r), self.alpha, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&from)); }
    }
}
pub const LIGHT: u32 = 1000; const ROUND: u32 = 1001; const CLEAR: u32 = 1002;
/// The place for a picture on a plate, just inside its rim.
fn inner(r: Rect) -> Rect { Rect { left: r.left + 1., top: r.top + 1., right: r.right - 1., bottom: r.bottom - 1. } }
/// A finished window as rows without gaps.
fn whole(p: &Pixels) -> Vec<u8> {
    let mut v = Vec::with_capacity(p.w * p.h * 4);
    for row in p.bytes.chunks_exact(p.stride).take(p.h) { v.extend_from_slice(&row[..p.w * 4]); }
    v
}
fn point(x: f32, y: f32) -> windows_numerics::Vector2 { windows_numerics::Vector2 { X: x, Y: y } }
unsafe fn surface(dc: HDC, w: i32, h: i32) -> Result<(HBITMAP, *mut u8)> {
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let b = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
    SelectObject(dc, b.into());
    Ok((b, bits as _))
}
impl Drop for Canvas {
    fn drop(&mut self) { unsafe { let _ = DeleteDC(self.dc); let _ = DeleteObject(self.bitmap.into()); } }
}
fn windows_numerics(k: f32, x: f32, y: f32) -> windows_numerics::Matrix3x2 { windows_numerics::Matrix3x2 { M11: k, M12: 0., M21: 0., M22: k, M31: x, M32: y } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_picture_moves_on_after_the_canvas_shrank() {
        let mut c = Canvas::new(400, 52).unwrap();
        c.hold = true;
        let motif = skin::Skin { pattern: skin::Pattern::Dots, ..Default::default() }.motif([1.; 3], 1., 1.);
        let r = rect(6., 6., 380., 600.);
        c.paint(HWND::default(), RECT { left: 0, top: 0, right: 392, bottom: 612 }, 0., 1., |c| { c.after = Some(Light { outline: (r, 22.), spare: (rect(16., 60., 104., 104.), 14.), field: None, strength: 0.3, run: None, bars: None, sound: [0.; 4], motif, arrive: Arrive::Light }); Ok(()) }).unwrap();
        c.resize(400, 52).unwrap(); // as when the search closes
        c.relight(HWND::default(), Some((shade::flow(&[[90., 40., 100.]; shade::CELLS * shade::CELLS], 1.), 0.3)), [0.; 4], (2., 1.));
        assert_eq!(c.size(), (400, 612));
    }
    #[test] fn a_frame_put_in_between_looks_like_a_drawn_one() {
        let mut c = Canvas::new(400, 52).unwrap();
        c.hold = true;
        let [one, two] = [20u8, 140].map(|v| Rc::new(Image { w: 42, h: 22, bgra: skin::framed(&(0..800).flat_map(|n| [v, (n % 40 * 6) as u8, 90, 255]).collect::<Vec<u8>>(), 40) }));
        for scale in [1., 1.5] {
            let at = RECT { left: 0, top: 0, right: (300. * scale) as i32, bottom: (40. * scale) as i32 };
            let draw = |c: &mut Canvas, words: &str, p: &Rc<Image>| {
                let still = (c.bitmap(p).unwrap(), true);
                c.paint(HWND::default(), at, 6., scale, |c| {
                    let r = rect(0., 0., 300., 40.);
                    c.ground(r, 20., 6., Palette::default(), Some(&still), Some(p.clone()), &skin::Skin { show: 80, big: 30, ..Default::default() })?;
                    c.text(words, r, TEXT, [1.; 3], 0.9)
                }).unwrap();
                c.copy(c.last.0)
            };
            let near = |a: &[u8], b: &[u8]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 6);
            // The first time nothing is kept yet, the second time the plate is, and from the third time on it is used.
            let mut fresh = |words: &str, p: &Rc<Image>| { c.forget(); draw(&mut c, words, p) };
            let (first, second, other) = (fresh("Some words", &one), fresh("Some words", &two), fresh("Others", &two));
            assert!(!near(&first, &second) && !near(&second, &other));
            c.forget();
            for _ in 0..3 { assert!(near(&first, &draw(&mut c, "Some words", &one))); }
            assert_eq!(c.layers.len(), 1);
            c.next(HWND::default(), &two, [0.; 4], (0., 0.)); // there is no window to show it in
            let at = c.last.0;
            assert!(near(&second, &c.copy(at)));
            assert!(near(&other, &draw(&mut c, "Others", &two)));
        }
        // Without a picture.
        let plain = |c: &mut Canvas, words: &str| { c.paint(HWND::default(), RECT { left: 0, top: 0, right: 300, bottom: 40 }, 6., 1., |c| { c.ground(rect(0., 0., 300., 40.), 20., 6., Palette::default(), None, None, &Default::default())?; c.text(words, rect(20., 0., 200., 40.), TEXT, [1.; 3], 0.9) }).unwrap(); let at = c.last.0; c.copy(at) };
        c.forget();
        let want = plain(&mut c, "Others");
        for _ in 0..2 { plain(&mut c, "Some words"); }
        assert!(plain(&mut c, "Others").iter().zip(&want).all(|(a, b)| a.abs_diff(*b) <= 3));
    }
    /// Prints what one frame of a GIF costs. Run it with: cargo test --release frame_of_a_gif -- --ignored --nocapture
    #[test] #[ignore] fn costs_of_a_frame_of_a_gif() {
        let mut c = Canvas::new(1200, 900).unwrap();
        c.hold = true;
        let mine = Rc::new(Image { w: 570, h: 320, bgra: (0..570 * 320u32).flat_map(|n| [(n % 251) as u8, (n / 570 % 255) as u8, 90, 255]).collect() });
        let drawn = (c.bitmap(&mine).unwrap(), true);
        for (name, w, h, words) in [("closed", 300., 40., 1), ("open", 380., 500., 30)] {
            for scale in [1., 1.5] {
                let mut draw = |keep: bool, next: bool| {
                    let t = std::time::Instant::now();
                    for _ in 0..200 {
                        if next { c.next(HWND::default(), &mine, [0.; 4], (0., 0.)); continue }
                        if !keep { c.forget(); }
                        c.paint(HWND::default(), RECT { left: 0, top: 0, right: (w * scale) as i32, bottom: (h * scale) as i32 }, 6., scale, |c| {
                            c.ground(rect(0., 0., w, h), 20., 6., Palette::default(), Some(&drawn), Some(mine.clone()), &skin::Skin { show: 100, ..Default::default() })?;
                            for i in 0..words { c.text("Some words", rect(20., i as f32 * 16., 200., 40.), TEXT, [1.; 3], 0.9)?; }
                            Ok(())
                        }).unwrap();
                    }
                    t.elapsed().as_secs_f32() * 5.
                };
                println!("{name} pill at {scale}: drawn {:.3} ms, only other words {:.3} ms, only the next frame {:.3} ms", draw(false, false), draw(true, false), draw(false, true));
            }
        }
    }
    /// Prints what each part of a frame costs. Run it with: cargo test --release costs -- --ignored --nocapture
    #[test] #[ignore] fn costs() {
        let mut c = Canvas::new(1200, 900).unwrap();
        c.hold = true;
        let pal = Palette::default();
        let glow = c.bitmap(&Image { w: 32, h: 32, bgra: vec![90; 32 * 32 * 4] }).unwrap();
        let mut time = |name: &str, w: i32, h: i32, f: &dyn Fn(&mut Canvas) -> Result<()>| {
            let t = std::time::Instant::now();
            for _ in 0..200 { c.paint(HWND::default(), RECT { left: 0, top: 0, right: w, bottom: h }, 0., 1., |c| f(c)).unwrap(); }
            println!("{name}: {:.3} ms", t.elapsed().as_secs_f32() * 5.);
        };
        time("empty island", 400, 52, &|_| Ok(()));
        time("island plate", 400, 52, &|c| c.plate(rect(6., 6., 388., 40.), 20., 6., pal));
        time("20 fills", 400, 52, &|c| { for i in 0..20 { c.fill(rect(i as f32 * 19., 6., 18., 40.), 8., [1.; 3], 0.1)?; } Ok(()) });
        time("10 words", 400, 52, &|c| { for i in 0..10 { c.text("Some words", rect(i as f32 * 38., 6., 80., 40.), TEXT, [1.; 3], 1.)?; } Ok(()) });
        time("10 widths", 400, 52, &|c| { for _ in 0..10 { c.width("Some words", TEXT); } Ok(()) });
        time("ring", 400, 52, &|c| c.ring(20., 20., 7., 0.6, [1.; 3]));
        time("empty panel", 392, 612, &|_| Ok(()));
        time("panel plate", 392, 612, &|c| c.plate(rect(6., 6., 380., 600.), 28., 6., pal));
        time("panel glow", 392, 612, &|c| c.picture(&glow, rect(7., 7., 378., 598.), 27., 0.26));
        time("panel glow, square", 392, 612, &|c| c.picture(&glow, rect(7., 7., 378., 598.), 0., 0.26));
        time("panel, one flat fill", 392, 612, &|c| c.fill(rect(7., 7., 378., 598.), 27., [1.; 3], 0.1));
        time("40 words", 392, 612, &|c| { for i in 0..40 { c.text("Some words", rect(20., 6. + i as f32 * 14., 200., 20.), TEXT, [1.; 3], 1.)?; } Ok(()) });
        let n = std::cell::Cell::new(0.);
        time("40 words on the move", 392, 612, &|c| { n.set(n.get() + 0.137); c.moved(1., (0., 0.), (0., n.get() % 9.), 1., |c| { for i in 0..40 { c.text("Some words", rect(20., 6. + i as f32 * 14., 200., 20.), TEXT, [1.; 3], 1.)?; } Ok(()) }) });
        time("panel plate, lit by the mouse", 392, 612, &|c| { c.motion.window = 0; c.motion.set(LIGHT, 2, 1.); c.motion.set(LIGHT, 0, 60.); c.motion.set(LIGHT, 1, 590.); let r = c.plate(rect(6., 6., 380., 600.), 28., 6., pal); c.motion.set(LIGHT, 2, 0.); r });
        let field = || Some(shade::flow(&[[90., 40., 100.]; shade::CELLS * shade::CELLS], 1.));
        let light = |r: Rect, field, run| Light { outline: (r, 22.), spare: (rect(16., 60., 104., 104.), 14.), field, strength: 0.3, run, bars: None, sound: [0.; 4], motif: None, arrive: Arrive::Light };
        time("panel with drifting colours", 392, 612, &|c| { c.after = Some(light(rect(6., 6., 380., 600.), field(), None)); Ok(()) });
        time("island with a light around it", 400, 52, &|c| { c.after = Some(light(rect(6., 6., 388., 40.), None, Some((0.4, [1.; 3])))); Ok(()) });
        for (kind, name) in skin::PATTERNS.into_iter().skip(1) {
            let motif = skin::Skin { pattern: kind, ..Default::default() }.motif([1., 0.8, 0.], 1., 0.8);
            time(&format!("island with {name}"), 400, 52, &|c| { c.after = Some(Light { motif, ..light(rect(6., 6., 388., 40.), None, None) }); Ok(()) });
            time(&format!("panel with {name}"), 392, 612, &|c| { c.after = Some(Light { motif, ..light(rect(6., 6., 380., 600.), None, None) }); Ok(()) });
        }
        time("cover", 392, 612, &|c| c.picture(&glow, rect(16., 60., 104., 104.), 14., 1.));
        time("blurred line", 392, 612, &|c| c.soft(5., |c| c.text("Some words that are longer", rect(20., 6., 300., 20.), TEXT, [1.; 3], 1.)));
        time("empty board", 744, 640, &|_| Ok(()));
        time("board plate", 744, 640, &|c| c.plate(rect(22., 22., 700., 596.), 24., 22., pal));
        time("flat board", 744, 640, &|c| c.fill(rect(22., 22., 700., 596.), 24., [0.1; 3], 1.));
        let shot = std::cell::OnceCell::new();
        time("board from a picture", 744, 640, &|c| { let b = shot.get_or_init(|| c.shot().unwrap()); c.piece(b, rect(0., 0., 744., 640.), 0., 1.); Ok(()) });
    }
}
