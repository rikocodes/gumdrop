//! Pixel shaders, worked out on the processor for the few pixels they touch. A graphics device would cost more memory than the whole app.

/// A finished window picture in premultiplied BGRA. `stride` is how many bytes one row takes.
pub struct Pixels<'a> { pub bytes: &'a mut [u8], pub stride: usize, pub w: usize, pub h: usize }
/// Where the light falls, in pixels: left, top, right, bottom and the corner radius.
#[derive(Clone, Copy)]
pub struct Shape { pub l: f32, pub t: f32, pub r: f32, pub b: f32, pub radius: f32 }
impl Shape {
    /// How far a point is outside the outline. Inside is negative.
    pub fn far(&self, x: f32, y: f32) -> f32 {
        let (cx, cy) = ((self.l + self.r) / 2., (self.t + self.b) / 2.);
        let (qx, qy) = ((x - cx).abs() - (self.r - cx - self.radius), (y - cy).abs() - (self.b - cy - self.radius));
        qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - self.radius
    }
    fn length(&self) -> f32 { 2. * (self.r - self.l + self.b - self.t) - (8. - std::f32::consts::TAU) * self.radius }
    /// How far along the outline a point is, clockwise from the middle of the left side.
    fn along(&self, x: f32, y: f32) -> f32 {
        use std::f32::consts::FRAC_PI_2;
        let (w, h, turn) = (self.r - self.l - 2. * self.radius, self.b - self.t - 2. * self.radius, FRAC_PI_2 * self.radius);
        let (x, y) = (x - self.l - self.radius, y - self.t - self.radius);
        // Corners, clockwise from the top left. `side` is where that corner's bend starts.
        let bend = |dx: f32, dy: f32| dy.max(0.).atan2(dx.max(0.001)) * self.radius;
        let s = if x < 0. && y < 0. { h / 2. + bend(-x, -y) }
            else if x > w && y < 0. { h / 2. + turn + w + turn - bend(x - w, -y) }
            else if x > w && y > h { h / 2. + turn * 2. + w + h + bend(x - w, y - h) }
            else if x < 0. && y > h { h / 2. + turn * 4. + w * 2. + h - bend(-x, y - h) }
            else if y < h / 2. && y < x.min(w - x) { h / 2. + turn + x }
            else if h - y < x.min(w - x) { h / 2. + turn * 3. + w + h + w - x }
            else if x > w / 2. { h / 2. + turn * 2. + w + y }
            else if y <= h / 2. { h / 2. - y } else { self.length() - (y - h / 2.) };
        s.clamp(0., self.length())
    }
}

pub const CELLS: usize = 4;
const SIDE: usize = 32;
/// The colours of a cover, coarse, where they are on it. Blue, green, red from 0 to 255.
pub type Cells = [[f32; 3]; CELLS * CELLS];
pub type Field = Vec<[f32; 3]>;

/// The clouds of colour at a moment. Each spot looks up a place that waves push around twice, so the colours fold into each other like ink.
pub fn flow(cells: &Cells, t: f32) -> Field {
    let place = |v: f32| { let v = v.clamp(0., 1.) * (CELLS - 1) as f32; let a = (v as usize).min(CELLS - 2); let k = v - a as f32; (a, k * k * (3. - 2. * k)) };
    (0..SIDE * SIDE).map(|n| {
        let (x, y) = ((n % SIDE) as f32 / (SIDE - 1) as f32, (n / SIDE) as f32 / (SIDE - 1) as f32);
        let (u, v) = (x + 0.20 * (y * 4.1 + t).sin(), y + 0.20 * (x * 3.7 - t * 0.8).cos());
        let (u, v) = (u + 0.16 * (v * 5.3 - t * 0.6).sin(), v + 0.16 * (u * 4.7 + t * 0.7).cos());
        let ((ax, kx), (ay, ky)) = (place(u), place(v));
        [0, 1, 2].map(|c| {
            let row = |y: usize| cells[y * CELLS + ax][c] * (1. - kx) + cells[y * CELLS + ax + 1][c] * kx;
            row(ay) * (1. - ky) + row(ay + 1) * ky
        })
    }).collect()
}
/// Adds the clouds as light, so dark places glow and white words stay as they are. On a `pale` plate they take light away instead, so dark words stay. Nothing falls on `spare`, the cover itself.
pub fn glow(p: &mut Pixels, s: Shape, spare: Shape, field: &[[f32; 3]], strength: f32, pale: bool) {
    let turned: Field;
    // Taking away what a colour lacks leaves that colour.
    let field = if pale { turned = field.iter().map(|c| { let most = c[0].max(c[1]).max(c[2]); c.map(|v| most - v) }).collect(); &turned } else { field };
    let (left, right) = (s.l.floor().max(0.) as usize, (s.r.ceil() as usize).min(p.w));
    let at = |v: f32, from: f32, to: f32| { let v = ((v + 0.5 - from) / (to - from)).clamp(0., 1.) * (SIDE - 1) as f32; let a = (v as usize).min(SIDE - 2); (a, v - a as f32) };
    let columns: Vec<(usize, f32)> = (left..right).map(|x| at(x as f32, s.l, s.r)).collect();
    // Without these small steps, added in 256ths, a dark and slow gradient shows bands.
    const DITHER: [[u16; 4]; 4] = [[8, 136, 40, 168], [200, 72, 232, 104], [56, 184, 24, 152], [248, 120, 216, 88]];
    let (mut soft, mut light) = (vec![0u16; columns.len() * 4], vec![0u16; columns.len() * 4]);
    let (first, last) = (s.t.floor().max(0.) as usize, (s.b.ceil() as usize).min(p.h));
    let column = |x: f32| (x - left as f32).clamp(0., columns.len() as f32) as usize;
    for y in first..last {
        // The clouds are so soft that four rows can share one line of light.
        if (y - first) % 4 == 0 {
            let (a, k) = at(y as f32, s.t, s.b);
            let line: [[f32; 3]; SIDE] = std::array::from_fn(|x| [0, 1, 2].map(|c| (field[a * SIDE + x][c] * (1. - k) + field[(a + 1) * SIDE + x][c] * k) * strength * 256.));
            for (v, (a, k)) in soft.chunks_exact_mut(4).zip(&columns) { for c in 0..3 { v[c] = (line[*a][c] + (line[*a + 1][c] - line[*a][c]) * k) as u16; } }
        }
        light.copy_from_slice(&soft);
        let fy = y as f32 + 0.5;
        let mut dim = |from: usize, to: usize, k: &dyn Fn(f32) -> f32| for i in from..to { let k = k((left + i) as f32 + 0.5).clamp(0., 1.); for v in &mut light[i * 4..i * 4 + 3] { *v = (*v as f32 * k) as u16; } };
        let bend = if fy < s.t + s.radius + 1. || fy > s.b - s.radius - 1. { s.radius + 1. } else { 1. };
        dim(0, column(s.l + bend), &|x| 0.5 - s.far(x, fy));
        dim(column(s.r - bend), columns.len(), &|x| 0.5 - s.far(x, fy));
        if fy > spare.t - 1. && fy < spare.b + 1. { dim(column(spare.l - 1.), column(spare.r + 1.), &|x| 0.5 + spare.far(x, fy)); }
        let steps: [u16; 16] = std::array::from_fn(|i| DITHER[y & 3][i / 4]);
        let row = &mut p.bytes[y * p.stride + left * 4..y * p.stride + right * 4];
        // Whole numbers in groups of four pixels, which the processor adds at once.
        let add = |(px, v): (&mut [u8], &[u16])| for ((px, v), step) in px.iter_mut().zip(v).zip(&steps) { *px += (((*v as u32 * ((255 - *px as u16) * 257) as u32 >> 16) as u16 + step) >> 8) as u8; };
        let take = |(px, v): (&mut [u8], &[u16])| for ((px, v), step) in px.iter_mut().zip(v).zip(&steps) { *px -= (((*v as u32 * (*px as u16 * 257) as u32 >> 16) as u16 + step) >> 8) as u8; };
        let whole = columns.len() / 4 * 16;
        let (a, b) = row.split_at_mut(whole);
        if pale { a.chunks_exact_mut(16).zip(light[..whole].chunks_exact(16)).for_each(take); take((b, &light[whole..])); }
        else { a.chunks_exact_mut(16).zip(light[..whole].chunks_exact(16)).for_each(add); add((b, &light[whole..])); }
    }
}

/// A light that runs once around the outline: a bright head, a tail, and a glow that fades to both sides. `at` goes from 0 to 1.
pub fn edge(p: &mut Pixels, s: Shape, scale: f32, at: f32, colour: [f32; 3]) {
    const REACH: f32 = 14.;
    let (length, power) = (s.length(), (at * 12.).min(1.) * ((1. - at) * 2.5).min(1.));
    if power < 0.01 { return }
    let (head, reach) = (at * length, REACH * scale);
    let (left, right) = ((s.l - reach).max(0.) as usize, ((s.r + reach) as usize).min(p.w));
    let (near, far) = ((s.l + reach) as usize, (s.r - reach).max(0.) as usize);
    for y in (s.t - reach).max(0.) as usize..((s.b + reach) as usize).min(p.h) {
        let fy = y as f32 + 0.5;
        let middle = fy > s.t + reach && fy < s.b - reach;
        let mut x = left;
        while x < right {
            if middle && x >= near && x < far { x = far; }
            let fx = x as f32 + 0.5;
            let d = s.far(fx, fy) / scale;
            // The window ends a few units outside the outline, so the glow has to be gone by then.
            let side = if d.abs() < REACH { (-d * d * 1.1).exp() + 0.55 * (-d.abs() / 3.6).exp() * (1. - d / 6.).clamp(0., 1.) } else { 0. };
            if side > 0.004 {
                let behind = head - s.along(fx, fy);
                let bright = if behind >= 0. { 0.16 + 0.84 * (-behind / (length * 0.26)).exp() } else { (-(behind / (8. * scale)).powi(2)).exp() };
                let hot = (1. - behind.abs() / (length * 0.06)).clamp(0., 1.) * 0.6;
                let v = (side * bright * power).min(1.);
                let px = &mut p.bytes[y * p.stride + x * 4..][..4];
                for c in 0..3 { let was = px[c] as f32; let to = colour[2 - c] + (1. - colour[2 - c]) * hot; px[c] = (was + v * to * (255. - was) + 0.5) as u8; }
                px[3] = (px[3] as f32 + v * (255. - px[3] as f32) + 0.5) as u8;
            }
            x += 1;
        }
    }
}
/// The rim of a plate where it catches the light of the mouse: a line just inside the outline, brightest at `at` and gone `reach` away from there. It goes from the first colour to the second.
pub fn rim(p: &mut Pixels, s: Shape, scale: f32, at: (f32, f32), reach: (f32, f32), colours: [[f32; 3]; 2], strength: f32) {
    let within = |a: f32, b: f32, most: usize| a.floor().max(0.) as usize..(b.ceil().max(0.) as usize).min(most);
    let bend = s.radius + 2.;
    for y in within(s.t.max(at.1 - reach.1), s.b.min(at.1 + reach.1), p.h) {
        let (fy, all) = (y as f32 + 0.5, within(s.l.max(at.0 - reach.0), s.r.min(at.0 + reach.0), p.w));
        let row = &mut p.bytes[y * p.stride..][..p.w * 4];
        // Away from the corners only the two sides are on the line.
        let sides = if fy > s.t + bend && fy < s.b - bend { [all.start..all.end.min((s.l + scale + 2.) as usize), all.start.max((s.r - scale - 2.).max(0.) as usize)..all.end] } else { [all, 0..0] };
        for x in sides.into_iter().flatten() {
            let fx = x as f32 + 0.5;
            let on = (scale / 2. + 0.5 - (s.far(fx, fy) + scale / 2.).abs()).clamp(0., 1.);
            if on == 0. { continue }
            let far = ((fx - at.0) / reach.0).hypot((fy - at.1) / reach.1);
            if far >= 1. { continue }
            let a = on * strength * (1. - far);
            let px = &mut row[x * 4..x * 4 + 4];
            for c in 0..3 { let v = colours[0][2 - c] + (colours[1][2 - c] - colours[0][2 - c]) * far; px[c] = (px[c] as f32 * (1. - a) + v * 255. * a + 0.5) as u8; }
            px[3] = (px[3] as f32 * (1. - a) + 255. * a + 0.5) as u8;
        }
    }
}

/// Four thin bars as high as the sound, from the left and middle at `x`, `y`.
pub fn bars(p: &mut Pixels, scale: f32, (x, y): (f32, f32), sound: [f32; 4], colour: [f32; 3]) {
    for (i, v) in sound.iter().enumerate() {
        let (l, half) = (x + i as f32 * 4.5 * scale, (3. + 13. * v) / 2. * scale);
        let bar = Shape { l, t: y - half, r: l + 2.5 * scale, b: y + half, radius: 1.25 * scale };
        for py in (bar.t.max(0.) as usize)..(bar.b.ceil() as usize).min(p.h) { for px in (l.max(0.) as usize)..(bar.r.ceil() as usize).min(p.w) {
            let k = (0.5 - bar.far(px as f32 + 0.5, py as f32 + 0.5)).clamp(0., 1.) * 0.9;
            let to = &mut p.bytes[py * p.stride + px * 4..][..4];
            for c in 0..4 { let full = if c == 3 { 255. } else { colour[2 - c] * 255. }; to[c] = (to[c] as f32 + (full - to[c] as f32) * k + 0.5) as u8; }
        } }
    }
}

/// A soft shadow under the words and icons in `s`, for a plate too clear to carry them. White ones get a dark one, and dark ones on a `pale` plate a white one. `k` is how strong it is, from 0 to 1.
pub fn halo(p: &mut Pixels, s: Shape, scale: f32, k: f32, pale: bool) {
    let (left, top) = (s.l.ceil().max(0.) as usize, s.t.ceil().max(0.) as usize);
    let (w, h) = ((s.r.max(0.) as usize).min(p.w).saturating_sub(left), (s.b.max(0.) as usize).min(p.h).saturating_sub(top));
    if w == 0 || h == 0 { return }
    // Where a row starts and ends, `by` pixels inside the round corners.
    let span = |y: usize, by: f32| {
        let (at, r) = ((top + y) as f32 + 0.5, s.radius);
        if at < s.t + by || at > s.b - by { return 0..0 }
        let d = (s.t + r - at).max(at - s.b + r).max(0.).min(r);
        let x = r - (r * r - d * d).sqrt() + by;
        ((s.l + x).ceil() as usize).saturating_sub(left).min(w)..((s.r - x).max(0.) as usize).saturating_sub(left).min(w)
    };
    // What is much brighter, or darker, than the plate. The rim and the light under the mouse are not.
    let mut mask = vec![0u8; w * h];
    for y in 0..h {
        let from = (top + y) * p.stride + left * 4;
        for x in span(y, 2. * scale) { let c = &p.bytes[from + x * 4..][..4]; let light = ((c[0] as u16 + c[1] as u16 * 2 + c[2] as u16) / 4) as u8; mask[y * w + x] = if pale { c[3].saturating_sub(light) } else { light }.saturating_sub(64); }
    }
    let reach = (1.8 * scale).round().max(1.) as usize;
    let mut other = vec![0u8; w * h];
    for _ in 0..2 { smear(&mask, &mut other, (w, h), (1, w), reach); smear(&other, &mut mask, (h, w), (w, 1), reach); }
    let full = (k * 0.85 * 256.) as u32;
    for y in 0..h {
        let from = (top + y) * p.stride + left * 4;
        for x in span(y, 0.) {
            let m = mask[y * w + x] as u32;
            if m == 0 { continue }
            let c = &mut p.bytes[from + x * 4..][..4];
            let more = (((255 - c[3] as u32) * (m * 9).min(255) * full) / (255 * 256)) as u8;
            c[3] += more;
            if pale { for v in &mut c[..3] { *v = v.saturating_add(more); } }
        }
    }
}
/// Averages `2 * reach + 1` neighbours along lines of `n` bytes that are `step` apart. There are `lines` of them, `next` apart.
fn smear(from: &[u8], to: &mut [u8], (n, lines): (usize, usize), (step, next): (usize, usize), reach: usize) {
    let part = 65536 / (2 * reach as u32 + 1);
    for l in 0..lines {
        let at = |i: usize| l * next + i * step;
        let mut sum: u32 = (0..reach.min(n)).map(|i| from[at(i)] as u32).sum();
        for i in 0..n {
            if i + reach < n { sum += from[at(i + reach)] as u32; }
            to[at(i)] = ((sum * part) >> 16) as u8;
            if i >= reach { sum -= from[at(i - reach)] as u32; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_halo_lies_around_words_only() {
        let mut v = sheet(320, 64, [0, 0, 0, 2]);
        for x in 150..154 { for y in 24..40 { v[(y * 320 + x) * 4..][..4].copy_from_slice(&[255; 4]); } }
        for x in 200..230 { for y in 14..50 { v[(y * 320 + x) * 4..][..4].copy_from_slice(&[30; 4]); } } // the light under the mouse
        let was = v.clone();
        halo(&mut Pixels { bytes: &mut v, stride: 1280, w: 320, h: 64 }, PILL, 1., 1., false);
        let at = |x: usize, y: usize| &v[(y * 320 + x) * 4..][..4];
        assert!(at(151, 30) == [255; 4] && at(148, 30)[3] > 100 && at(148, 30)[..3] == [0; 3], "{:?}", at(148, 30));
        assert!(at(148, 30)[3] > at(146, 30)[3] && at(142, 30)[3] == 2, "it is soft and ends");
        assert_eq!((at(215, 30), at(12, 12)), (&was[(30 * 320 + 215) * 4..][..4], &was[..4]));
    }
    const PILL: Shape = Shape { l: 10., t: 10., r: 310., b: 54., radius: 22. };
    const NONE: Shape = Shape { l: 100., t: 20., r: 120., b: 40., radius: 4. };
    fn sheet(w: usize, h: usize, v: [u8; 4]) -> Vec<u8> { v.repeat(w * h) }
    #[test] fn colours_drift_but_never_leave_the_cover() {
        let cells: Cells = std::array::from_fn(|n| if n % CELLS < 2 { [200., 0., 0.] } else { [0., 0., 100.] });
        let (a, b) = (flow(&cells, 0.), flow(&cells, 2.));
        assert!(a != b && a == flow(&cells, 0.));
        assert!(a.iter().chain(&b).all(|c| c[0] <= 200.1 && c[1] == 0. && c[2] <= 100.1 && c[0] / 200. + c[2] / 100. > 0.99));
    }
    #[test] fn glow_stays_inside_and_leaves_white_alone() {
        let field = vec![[100., 100., 100.]; SIDE * SIDE];
        let mut dark = sheet(320, 64, [0, 0, 0, 255]);
        glow(&mut Pixels { bytes: &mut dark, stride: 320 * 4, w: 320, h: 64 }, PILL, NONE, &field, 0.5, false);
        let at = |x: usize, y: usize| dark[(y * 320 + x) * 4];
        assert!(at(160, 32) >= 49 && at(5, 32) == 0 && at(11, 11) == 0 && at(110, 30) == 0, "{} {} {}", at(160, 32), at(5, 32), at(11, 11));
        let mut white = sheet(320, 64, [255; 4]);
        glow(&mut Pixels { bytes: &mut white, stride: 320 * 4, w: 320, h: 64 }, PILL, NONE, &field, 0.5, false);
        assert!(white.iter().all(|v| *v == 255));
        // On a light plate a red cover leaves red, and black words stay black.
        let red = vec![[0., 0., 100.]; SIDE * SIDE];
        glow(&mut Pixels { bytes: &mut white, stride: 320 * 4, w: 320, h: 64 }, PILL, NONE, &red, 0.5, true);
        let at = &white[(32 * 320 + 160) * 4..][..4];
        assert!(at[0] < 210 && at[1] < 210 && at[2] == 255 && at[3] == 255 && white[..4] == [255; 4], "{at:?}");
        let mut words = sheet(320, 64, [0, 0, 0, 255]);
        glow(&mut Pixels { bytes: &mut words, stride: 320 * 4, w: 320, h: 64 }, PILL, NONE, &red, 0.5, true);
        assert!(words.chunks_exact(4).all(|v| *v == [0, 0, 0, 255]));
    }
    #[test] fn the_outline_is_measured_without_jumps() {
        for s in [PILL, Shape { l: 6., t: 6., r: 398., b: 618., radius: 28. }] {
            // Walks the outline by angle in every corner and by place on every side.
            let (w, h, q) = (s.r - s.l - 2. * s.radius, s.b - s.t - 2. * s.radius, std::f32::consts::FRAC_PI_2 * s.radius);
            let spot = |d: f32| -> (f32, f32) {
                let turn = |a: f32| (a / s.radius).sin_cos();
                let (l, t, r, b) = (s.l + s.radius, s.t + s.radius, s.r - s.radius, s.b - s.radius);
                let mut d = d;
                if d < h / 2. { return (s.l, t + h / 2. - d) } d -= h / 2.;
                if d < q { let (y, x) = turn(d); return (l - x * s.radius, t - y * s.radius) } d -= q;
                if d < w { return (l + d, s.t) } d -= w;
                if d < q { let (x, y) = turn(d); return (r + x * s.radius, t - y * s.radius) } d -= q;
                if d < h { return (s.r, t + d) } d -= h;
                if d < q { let (y, x) = turn(d); return (r + x * s.radius, b + y * s.radius) } d -= q;
                if d < w { return (r - d, s.b) } d -= w;
                if d < q { let (x, y) = turn(d); return (l - x * s.radius, b + y * s.radius) } d -= q;
                (s.l, b - d)
            };
            for i in 1..400 { let d = s.length() * i as f32 / 400.; let (x, y) = spot(d); assert!((s.along(x, y) - d).abs() < 0.5 && s.far(x, y).abs() < 0.05, "{d}: {} at {x},{y}", s.along(x, y)); }
        }
    }
    #[test] fn the_rim_is_lit_only_near_the_mouse() {
        let s = Shape { l: 10., t: 10., r: 310., b: 210., radius: 20. };
        let mut b = sheet(320, 220, [0; 4]);
        rim(&mut Pixels { bytes: &mut b, stride: 1280, w: 320, h: 220 }, s, 1., (12., 100.), (90., 60.), [[1.; 3]; 2], 0.8);
        let at = |x: usize, y: usize| b[(y * 320 + x) * 4 + 3];
        assert!(at(10, 100) > 180 && at(10, 130) > 60 && at(10, 130) < at(10, 100));
        assert_eq!([at(9, 100), at(12, 100), at(60, 100), at(309, 100), at(10, 180)], [0; 5]);
    }
    #[test] fn bars_are_as_high_as_the_sound() {
        let mut b = sheet(40, 40, [0, 0, 0, 255]);
        bars(&mut Pixels { bytes: &mut b, stride: 160, w: 40, h: 40 }, 2., (4., 20.), [0., 1., 0., 1.], [1.; 3]);
        let lit = |x: usize| (0..40).filter(|y| b[(y * 40 + x) * 4] > 100).count();
        assert_eq!((lit(6), lit(15), lit(10)), (6, 32, 0));
    }
    #[test] fn the_light_runs_once_and_goes_out() {
        let lit = |at: f32| { let mut b = sheet(320, 64, [0; 4]); edge(&mut Pixels { bytes: &mut b, stride: 320 * 4, w: 320, h: 64 }, PILL, 1., at, [1.; 3]); b };
        let bright = |b: &[u8], x: usize, y: usize| b[(y * 320 + x) * 4 + 3];
        let half = lit(0.5);
        assert!(bright(&half, 309, 32) > 100 && bright(&half, 160, 53) == 0 && bright(&half, 160, 32) == 0);
        assert!(half.chunks_exact(4).all(|p| p[0] <= p[3]), "stays premultiplied");
        assert!(lit(0.).iter().chain(&lit(1.)).all(|v| *v == 0));
    }
}
