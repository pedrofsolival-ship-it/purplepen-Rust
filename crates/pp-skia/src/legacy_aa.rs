//! The anti-aliasing of small paths in Skia m119 (the Skia of SkiaSharp 3.119 that the C# code uses), for decision
//! D28 (2026-11-20).
//!
//! Skia m119 fills an anti-aliased path with the analytic scan converter only when the path is a rectangle or has
//! few points for its size (`ShouldUseAAA` of `SkScan_AntiPath.cpp`: fewer points than half the larger side of its
//! bounds less 10); every other path is filled by the supersampling scan converter (4 by 4 samples per pixel, so
//! coverages in steps of 16/255). The Skia of `skia-safe` 0.157 (m157) always fills with the analytic converter.
//! For a large drawing the two agree within the comparison rules, but a 22 by 22 toolbox icon of a description
//! symbol, quantized to the OCAD icon palette, differs (measured: the C# icons are supersampled, every edge value a
//! multiple of 16 less one step of the blending, while the m157 values are exact coverages).
//!
//! This module reproduces the drawing of an anti-aliased path by m119, step by step (each step was measured
//! against the 24 by 24 icons of all 363 symbols of both standards drawn by the C# code with SkiaSharp 3.119.4,
//! and against the stroke outlines that SkiaSharp returns, `SKPaint.GetFillPath`):
//!
//! 1. **Stroke outline** ([`stroke_path`]): the stroker of m157 subdivides the offset curves of small strokes less
//!    than m119; for paths with curves the body is stroked by the stroker of `tiny-skia` (a port of an earlier
//!    `SkStroke`, which subdivides as m119) and the round caps of m119 are added as conics. Lines and conics
//!    (circles) keep the stroker of m157, which strokes them as m119.
//! 2. **Choice of the scan converter** ([`uses_analytic_aa`]): `ShouldUseAAA` of m119.
//! 3. **Supersampled coverage** ([`supersampled_coverage`]): the edges of the device path as the supersampling
//!    edge builder of m119 sees them (curves chopped at their y extrema and replaced by the line segments that
//!    `SkQuadraticEdge` and `SkCubicEdge` walk with the shift 2), filled without anti-aliasing at 4 times the
//!    resolution by `tiny-skia` (a port of the same scan converter); the spans of each sample row are accumulated
//!    as the `MaskSuperBlitter` of m119 does (the blitter for paths whose bounds fit in 32 by 32 pixels, as every
//!    icon path does). The analytic coverage of the other paths is that of m157 ([`analytic_coverage`]).
//! 4. **Blending** ([`blend_coverage`]): the integer arithmetic of the 32-bit blitter of m119.
//!
//! Hairline strokes (at most one pixel wide) are drawn by m157 as before; their pixels differ from m119 by at most
//! 1/255 (measured: 50 pixels of 16 icons), which never changes the OCAD icon palette index.

use skia_safe as sk;

/// `SHIFT` of `SkScan_AntiPath.cpp`: 4 by 4 samples per pixel.
const SHIFT: i32 = 2;
/// `SCALE`.
const SCALE: i32 = 1 << SHIFT;
/// `MASK`.
const MASK: i32 = SCALE - 1;

/// `ShouldUseAAA` of Skia m119 (with `gSkUseAnalyticAA` true and `gSkForceAnalyticAA` false): whether the device
/// path is filled by the analytic scan converter (`true`) or by supersampling (`false`).
pub(crate) fn uses_analytic_aa(device_path: &sk::Path, may_be_rect: bool) -> bool {
    if may_be_rect && device_path.is_rect().is_some() {
        return true;
    }
    let bounds = device_path.bounds();
    (device_path.count_points() as f32) < bounds.width().max(bounds.height()) / 2.0 - 10.0
}

/// `SkDrawTreatAsHairline` for an anti-aliased stroke: the stroke width mapped by the matrix is at most one pixel
/// in both directions (`fast_len`), or the width is 0. Such strokes are drawn as hairlines by both Skia versions.
pub(crate) fn treat_as_hairline(stroke_width: f32, matrix: &sk::Matrix) -> bool {
    if stroke_width == 0.0 {
        return true;
    }
    let fast_len = |v: sk::Vector| {
        let (mut x, mut y) = (v.x.abs(), v.y.abs());
        if x < y {
            std::mem::swap(&mut x, &mut y);
        }
        x + y / 2.0
    };
    let d0 = matrix.map_vector((stroke_width, 0.0));
    let d1 = matrix.map_vector((0.0, stroke_width));
    fast_len(d0) <= 1.0 && fast_len(d1) <= 1.0
}

/// `SkConic::computeQuadPOW2(tol)`: the power of two of the number of quads that approximate a conic.
fn conic_quad_pow2(p0: sk::Point, p1: sk::Point, p2: sk::Point, w: f32, tol: f32) -> usize {
    let a = w - 1.0;
    let k = a / (4.0 * (2.0 + a));
    let x = k * (p0.x - 2.0 * p1.x + p2.x);
    let y = k * (p0.y - 2.0 * p1.y + p2.y);
    let mut error = (x * x + y * y).sqrt();
    let mut pow2 = 0;
    // `kMaxConicToQuadPOW2`.
    while pow2 < 5 {
        if error <= tol {
            break;
        }
        error *= 0.25;
        pow2 += 1;
    }
    pow2
}

/// `SkFDot6Round`.
fn fdot6_round(v: i32) -> i32 {
    (v + 32) >> 6
}

/// `SkLeftShift`: a left shift without overflow checks.
fn left_shift(v: i32, s: i32) -> i32 {
    ((v as u32) << s) as i32
}

/// `diff_to_shift` of `SkEdge.cpp`, with the supersampling shift.
fn diff_to_shift(dx: i32, dy: i32, shift_aa: i32) -> i32 {
    let (dx, dy) = (dx.abs(), dy.abs());
    // `cheap_distance`: max + min / 2.
    let dist = if dx > dy { dx + (dy >> 1) } else { dy + (dx >> 1) };
    let dist = (dist + (1 << (2 + shift_aa))) >> (3 + shift_aa);
    (32 - dist.leading_zeros() as i32) >> 1
}

/// `cubic_delta_from_line` of `SkEdge.cpp`.
fn cubic_delta_from_line(a: i32, b: i32, c: i32, d: i32) -> i32 {
    let one_third = ((a * 8 - b * 15 + 6 * c + d) * 19) >> 9;
    let two_third = ((a + 6 * b - c * 15 + d * 8) * 19) >> 9;
    one_third.abs().max(two_third.abs())
}

/// `MAX_COEFF_SHIFT` of `SkEdge.cpp`.
const MAX_COEFF_SHIFT: i32 = 6;

/// A point of a device path in the 26.6 fixed point of the supersampled edges (`SkFDot6`, truncated as
/// `int(x * (1 << (shift + 6)))`).
fn to_fdot6(p: sk::Point) -> (i32, i32) {
    let scale = (1 << (SHIFT + 6)) as f32;
    ((p.x * scale) as i32, (p.y * scale) as i32)
}

/// The points (26.6, supersampled) of the line segments that `SkQuadraticEdge` walks for a y-monotonic quad
/// (`setQuadraticWithoutUpdate` and `updateQuadratic`, each 16.16 point shifted down by 10 as `updateLine`
/// does), in the direction of the path; `None` for a quad of zero height (no edge).
fn quad_segments(pts: [sk::Point; 3]) -> Option<Vec<(i32, i32)>> {
    let (mut x0, mut y0) = to_fdot6(pts[0]);
    let (x1, y1) = to_fdot6(pts[1]);
    let (mut x2, mut y2) = to_fdot6(pts[2]);
    let reversed = y0 > y2;
    if reversed {
        std::mem::swap(&mut x0, &mut x2);
        std::mem::swap(&mut y0, &mut y2);
    }
    if fdot6_round(y0) == fdot6_round(y2) {
        return None;
    }
    let dx = (left_shift(x1, 1) - x0 - x2) >> 2;
    let dy = (left_shift(y1, 1) - y0 - y2) >> 2;
    let mut shift = diff_to_shift(dx, dy, SHIFT);
    if shift == 0 {
        shift = 1;
    } else if shift > MAX_COEFF_SHIFT {
        shift = MAX_COEFF_SHIFT;
    }
    let count = 1 << shift;
    let curve_shift = shift - 1;
    let coefficients = |v0: i32, v1: i32, v2: i32| {
        let a = left_shift(v0 - v1 - v1 + v2, 16 - 6 - 1);
        let b = left_shift(v1 - v0, 10);
        (left_shift(v0, 10), b + (a >> shift), a >> (shift - 1))
    };
    let (mut qx, mut qdx, qddx) = coefficients(x0, x1, x2);
    let (mut qy, mut qdy, qddy) = coefficients(y0, y1, y2);
    let mut points = vec![(qx >> 10, qy >> 10)];
    for _ in 1..count {
        qx += qdx >> curve_shift;
        qdx += qddx;
        qy += qdy >> curve_shift;
        qdy += qddy;
        points.push((qx >> 10, qy >> 10));
    }
    points.push((x2, y2));
    if reversed {
        points.reverse();
    }
    Some(points)
}

/// The points of the line segments that `SkCubicEdge` walks for a y-monotonic cubic (`setCubicWithoutUpdate`
/// and `updateCubic`, with the pin of each y to the previous one), as [`quad_segments`].
fn cubic_segments(pts: [sk::Point; 4]) -> Option<Vec<(i32, i32)>> {
    let (mut x0, mut y0) = to_fdot6(pts[0]);
    let (mut x1, mut y1) = to_fdot6(pts[1]);
    let (mut x2, mut y2) = to_fdot6(pts[2]);
    let (mut x3, mut y3) = to_fdot6(pts[3]);
    let reversed = y0 > y3;
    if reversed {
        std::mem::swap(&mut x0, &mut x3);
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y0, &mut y3);
        std::mem::swap(&mut y1, &mut y2);
    }
    if fdot6_round(y0) == fdot6_round(y3) {
        return None;
    }
    let dx = cubic_delta_from_line(x0, x1, x2, x3);
    let dy = cubic_delta_from_line(y0, y1, y2, y3);
    let shift = (diff_to_shift(dx, dy, 2) + 1).min(MAX_COEFF_SHIFT);
    let mut up_shift = 6;
    let mut down_shift = shift + up_shift - 10;
    if down_shift < 0 {
        down_shift = 0;
        up_shift = 10 - shift;
    }
    let coefficients = |v0: i32, v1: i32, v2: i32, v3: i32| {
        let b = left_shift(3 * (v1 - v0), up_shift);
        let c = left_shift(3 * (v0 - v1 - v1 + v2), up_shift);
        let d = left_shift(v3 + 3 * (v1 - v2) - v0, up_shift);
        (
            left_shift(v0, 10),
            b + (c >> shift) + (d >> (2 * shift)),
            2 * c + ((3 * d) >> (shift - 1)),
            (3 * d) >> (shift - 1),
        )
    };
    let (mut cx, mut cdx, mut cddx, cdddx) = coefficients(x0, x1, x2, x3);
    let (mut cy, mut cdy, mut cddy, cdddy) = coefficients(y0, y1, y2, y3);
    let mut points = vec![(cx >> 10, cy >> 10)];
    let count = 1 << shift;
    for i in 1..=count {
        let (new_x, mut new_y) = if i < count {
            let nx = cx + (cdx >> down_shift);
            cdx += cddx >> shift;
            cddx += cdddx;
            let ny = cy + (cdy >> down_shift);
            cdy += cddy >> shift;
            cddy += cdddy;
            (nx, ny)
        } else {
            (left_shift(x3, 10), left_shift(y3, 10))
        };
        if new_y < cy {
            new_y = cy;
        }
        cx = new_x;
        cy = new_y;
        points.push((cx >> 10, cy >> 10));
    }
    if reversed {
        points.reverse();
    }
    Some(points)
}

/// `valid_unit_divide` of `SkGeometry.cpp`: `numer / denom` when it is strictly between 0 and 1.
fn valid_unit_divide(mut numer: f32, mut denom: f32) -> Option<f32> {
    if numer < 0.0 {
        numer = -numer;
        denom = -denom;
    }
    if denom == 0.0 || numer == 0.0 || numer >= denom {
        return None;
    }
    let r = numer / denom;
    (r.is_finite() && r != 0.0).then_some(r)
}

/// `a + (b - a) * t`, the interpolation of the chops of `SkGeometry.cpp`.
fn mix(a: sk::Point, b: sk::Point, t: f32) -> sk::Point {
    sk::Point::new((b.x - a.x) * t + a.x, (b.y - a.y) * t + a.y)
}

/// `SkChopQuadAtYExtrema`: the y-monotonic quads of a quad.
fn chop_quad_at_y_extrema(src: [sk::Point; 3]) -> Vec<[sk::Point; 3]> {
    let (a, mut b, c) = (src[0].y, src[1].y, src[2].y);
    let (ab, mut bc) = (a - b, b - c);
    if ab < 0.0 {
        bc = -bc;
    }
    if ab == 0.0 || bc < 0.0 {
        if let Some(t) = valid_unit_divide(a - b, a - b - b + c) {
            let p01 = mix(src[0], src[1], t);
            let p12 = mix(src[1], src[2], t);
            let mut mid = mix(p01, p12, t);
            let (mut q1, mut q2) = (p01, p12);
            // `flatten_double_quad_extrema`.
            q1.y = mid.y;
            q2.y = mid.y;
            mid.y = q1.y;
            return vec![[src[0], q1, mid], [mid, q2, src[2]]];
        }
        b = if (a - b).abs() < (b - c).abs() { a } else { c };
    }
    vec![[sk::Point::new(src[0].x, a), sk::Point::new(src[1].x, b), sk::Point::new(src[2].x, c)]]
}

/// `SkFindUnitQuadRoots`: the roots of `A t^2 + B t + C` strictly between 0 and 1, in order.
fn find_unit_quad_roots(a: f32, b: f32, c: f32) -> Vec<f32> {
    if a == 0.0 {
        return valid_unit_divide(-c, b).into_iter().collect();
    }
    let dr = f64::from(b) * f64::from(b) - 4.0 * f64::from(a) * f64::from(c);
    if dr < 0.0 {
        return Vec::new();
    }
    let r = dr.sqrt() as f32;
    if !r.is_finite() {
        return Vec::new();
    }
    let q = if b < 0.0 { -(b - r) / 2.0 } else { -(b + r) / 2.0 };
    let mut roots: Vec<f32> = valid_unit_divide(q, a).into_iter().chain(valid_unit_divide(c, q)).collect();
    if roots.len() == 2 {
        if roots[0] > roots[1] {
            roots.swap(0, 1);
        } else if roots[0] == roots[1] {
            roots.pop();
        }
    }
    roots
}

/// `SkChopCubicAt(src, dst, t)`: the two halves of a cubic.
fn chop_cubic_at(src: [sk::Point; 4], t: f32) -> [sk::Point; 7] {
    let ab = mix(src[0], src[1], t);
    let bc = mix(src[1], src[2], t);
    let cd = mix(src[2], src[3], t);
    let abc = mix(ab, bc, t);
    let bcd = mix(bc, cd, t);
    let abcd = mix(abc, bcd, t);
    [src[0], ab, abc, abcd, bcd, cd, src[3]]
}

/// `SkChopCubicAt(src, dst, t0, t1)`: the three parts of a cubic, chopped at once at two values.
fn chop_cubic_at2(src: [sk::Point; 4], t0: f32, t1: f32) -> [sk::Point; 10] {
    let both = |t: f32| {
        let ab = mix(src[0], src[1], t);
        let bc = mix(src[1], src[2], t);
        let cd = mix(src[2], src[3], t);
        let abc = mix(ab, bc, t);
        let bcd = mix(bc, cd, t);
        (ab, bc, cd, abc, bcd, mix(abc, bcd, t))
    };
    let (ab0, _, _, abc0, bcd0, abcd0) = both(t0);
    let (_, _, cd1, abc1, bcd1, abcd1) = both(t1);
    // `middle = mix(abc, bcd, shuffle(T))`: the lanes of t0 mixed with t1 and the lanes of t1 with t0.
    let middle_lo = mix(abc0, bcd0, t1);
    let middle_hi = mix(abc1, bcd1, t0);
    [src[0], ab0, abc0, abcd0, middle_lo, middle_hi, abcd1, bcd1, cd1, src[3]]
}

/// `SkChopCubicAtYExtrema`: the y-monotonic cubics of a cubic, with their extrema made flat.
fn chop_cubic_at_y_extrema(src: [sk::Point; 4]) -> Vec<[sk::Point; 4]> {
    let (a, b, c, d) = (src[0].y, src[1].y, src[2].y, src[3].y);
    // `SkFindCubicExtrema`.
    let roots = find_unit_quad_roots(d - a + 3.0 * (b - c), 2.0 * (a - b - b + c), b - a);
    let mut dst: Vec<sk::Point> = match roots.as_slice() {
        [] => return vec![src],
        [t] => chop_cubic_at(src, *t).to_vec(),
        [t0, t1, ..] => chop_cubic_at2(src, *t0, *t1).to_vec(),
    };
    // `flatten_double_cubic_extrema`.
    for k in 0..roots.len() {
        let i = 3 * k;
        dst[i + 2].y = dst[i + 3].y;
        dst[i + 4].y = dst[i + 3].y;
    }
    dst.windows(4).step_by(3).map(|w| [w[0], w[1], w[2], w[3]]).collect()
}

/// The device path as a `tiny-skia` path for a fill without anti-aliasing at the supersampled resolution, built
/// as the supersampling edge builder of Skia m119 sees it (`SkEdgeBuilder` with the shift 2): lines with their
/// points scaled by 4; quads and cubics chopped at their y extrema and replaced by the line segments that their
/// edges walk (the subdivision of `SkQuadraticEdge` and `SkCubicEdge` depends on the supersampling shift, so a
/// curve filled at 4 times the size would be subdivided differently); conics replaced by quads first
/// (`SkAutoConicToQuads`, tolerance 1/4 pixel). `None` for an inverse fill type or a path that cannot be built.
fn to_tiny_path(path: &sk::Path) -> Option<(tiny_skia::Path, tiny_skia::FillRule)> {
    let rule = match path.fill_type() {
        sk::PathFillType::Winding => tiny_skia::FillRule::Winding,
        sk::PathFillType::EvenOdd => tiny_skia::FillRule::EvenOdd,
        _ => return None,
    };
    let scale = SCALE as f32;
    let points = path.points();
    let weights = path.conic_weights();
    let (mut ip, mut iw) = (0usize, 0usize);
    let mut last = sk::Point::new(0.0, 0.0);
    let mut b = tiny_skia::PathBuilder::new();
    let segments = |b: &mut tiny_skia::PathBuilder, list: Option<Vec<(i32, i32)>>, end: sk::Point| match list {
        Some(list) => {
            for (x, y) in list {
                b.line_to(x as f32 / 64.0, y as f32 / 64.0);
            }
        }
        None => b.line_to(end.x * scale, end.y * scale),
    };
    let quad = |b: &mut tiny_skia::PathBuilder, q: [sk::Point; 3]| {
        for mono in chop_quad_at_y_extrema(q) {
            segments(b, quad_segments(mono), mono[2]);
        }
    };
    for verb in path.verbs() {
        match verb {
            sk::PathVerb::Move => {
                let p = *points.get(ip)?;
                b.move_to(p.x * scale, p.y * scale);
                last = p;
                ip += 1;
            }
            sk::PathVerb::Line => {
                let p = *points.get(ip)?;
                b.line_to(p.x * scale, p.y * scale);
                last = p;
                ip += 1;
            }
            sk::PathVerb::Quad => {
                let (p1, p2) = (*points.get(ip)?, *points.get(ip + 1)?);
                quad(&mut b, [last, p1, p2]);
                last = p2;
                ip += 2;
            }
            sk::PathVerb::Conic => {
                let (p1, p2) = (*points.get(ip)?, *points.get(ip + 1)?);
                let w = *weights.get(iw)?;
                let pow2 = conic_quad_pow2(last, p1, p2, w, 0.25);
                let mut quads = vec![sk::Point::new(0.0, 0.0); 1 + 2 * (1 << pow2)];
                let count = sk::Path::convert_conic_to_quads(last, p1, p2, w, &mut quads, pow2)?;
                for q in 0..count {
                    quad(&mut b, [quads[2 * q], quads[1 + 2 * q], quads[2 + 2 * q]]);
                }
                last = p2;
                ip += 2;
                iw += 1;
            }
            sk::PathVerb::Cubic => {
                let (p1, p2, p3) = (*points.get(ip)?, *points.get(ip + 1)?, *points.get(ip + 2)?);
                for mono in chop_cubic_at_y_extrema([last, p1, p2, p3]) {
                    segments(&mut b, cubic_segments(mono), mono[3]);
                }
                last = p3;
                ip += 3;
            }
            sk::PathVerb::Close => b.close(),
        }
    }
    b.finish().map(|p| (p, rule))
}

/// The coverage mask (one byte per pixel, row by row) of a device path filled with supersampling as Skia m119
/// does, on a device of `width` by `height` pixels; `None` when nothing is covered or the path cannot be
/// converted.
pub(crate) fn supersampled_coverage(device_path: &sk::Path, width: i32, height: i32) -> Option<Vec<u8>> {
    if width <= 0 || height <= 0 {
        return None;
    }
    let (super_w, super_h) = (width * SCALE, height * SCALE);
    // The spans of the supersampled fill: the path scaled by the number of samples, filled without
    // anti-aliasing.
    let (path, rule) = to_tiny_path(device_path)?;
    let mut samples = tiny_skia::Mask::new(super_w as u32, super_h as u32)?;
    samples.fill_path(&path, rule, false, tiny_skia::Transform::identity());
    let data = samples.data();

    // `MaskSuperBlitter::blitH` for each span of each sample row, with `add_aa_span` (sums of 256 become 255).
    let mut mask = vec![0u8; (width * height) as usize];
    let add = |alpha: &mut u8, value: i32| {
        let tmp = i32::from(*alpha) + value;
        *alpha = (tmp - (tmp >> 8)) as u8;
    };
    // `coverage_to_partial_alpha`.
    let partial = |aa: i32| aa << (8 - 2 * SHIFT);
    let mut any = false;
    for y in 0..super_h {
        let row = &data[(y * super_w) as usize..((y + 1) * super_w) as usize];
        let iy = y >> SHIFT;
        let max_value = (1 << (8 - SHIFT)) - (((y & MASK) + 1) >> SHIFT);
        let mut x = 0;
        while x < super_w {
            if row[x as usize] == 0 {
                x += 1;
                continue;
            }
            let start = x;
            while x < super_w && row[x as usize] != 0 {
                x += 1;
            }
            let stop = x;
            any = true;
            let out = &mut mask[(iy * width) as usize..((iy + 1) * width) as usize];
            let mut fb = start & MASK;
            let fe = stop & MASK;
            let n = (stop >> SHIFT) - (start >> SHIFT) - 1;
            let first = (start >> SHIFT) as usize;
            if n < 0 {
                add(&mut out[first], partial(fe - fb));
            } else {
                fb = SCALE - fb;
                add(&mut out[first], partial(fb));
                for i in 0..n as usize {
                    add(&mut out[first + 1 + i], max_value);
                }
                if fe != 0 {
                    add(&mut out[first + 1 + n as usize], partial(fe));
                }
            }
        }
    }
    any.then_some(mask)
}

/// Blends a color through a coverage mask into premultiplied RGBA pixels, inside a clip rectangle, as the 32-bit
/// blitter of Skia m119 does (`SkARGB32_Blitter::blitAntiH` and `SkBlitRow::Color32`): full coverage of an
/// opaque color stores it; otherwise the color is scaled by the coverage (`SkAlphaMulQ(color, aa + 1)`) and the
/// pixel becomes that color plus `(pixel * (256 - alpha)) >> 8`, `alpha` being the scaled alpha.
pub(crate) fn blend_coverage(pixels: &mut [u8], width: i32, coverage: &[u8], clip: sk::IRect, color: sk::Color) {
    let alpha = u32::from(color.a());
    // `SkPreMultiplyARGB`: `SkMulDiv255Round`.
    let premul = |c: u8| {
        let prod = u32::from(c) * alpha + 128;
        (prod + (prod >> 8)) >> 8
    };
    let pm = [premul(color.r()), premul(color.g()), premul(color.b()), alpha];
    if alpha == 0 {
        return;
    }
    let height = (coverage.len() / width.max(1) as usize) as i32;
    for y in clip.top.max(0)..clip.bottom.min(height) {
        for x in clip.left.max(0)..clip.right.min(width) {
            let index = (y * width + x) as usize;
            let aa = u32::from(coverage[index]);
            if aa == 0 {
                continue;
            }
            let pixel = &mut pixels[index * 4..index * 4 + 4];
            if alpha & aa == 255 {
                for (p, c) in pixel.iter_mut().zip(pm) {
                    *p = c as u8;
                }
                continue;
            }
            let scale = aa + 1;
            let sc = pm.map(|c| (c * scale) >> 8);
            match sc[3] {
                0 => {}
                255 => {
                    for (p, c) in pixel.iter_mut().zip(sc) {
                        *p = c as u8;
                    }
                }
                sa => {
                    // `SkAlphaMulQ(pixel, SkAlpha255To256(255 - alpha))` plus the scaled color (the formula that the
                    // C# icons show, e.g. 63 covered at 191/255 gives 15).
                    let scale = 256 - sa;
                    for (p, c) in pixel.iter_mut().zip(sc) {
                        *p = (c + ((u32::from(*p) * scale) >> 8)) as u8;
                    }
                }
            }
        }
    }
}

/// The coverage mask of a device path filled by the analytic scan converter of Skia (m157, the converter that
/// m119 also uses for rectangles and paths with few points for their size), on a device of `width` by `height`
/// pixels; `None` when nothing is covered.
pub(crate) fn analytic_coverage(device_path: &sk::Path, width: i32, height: i32) -> Option<Vec<u8>> {
    let info = sk::ImageInfo::new((width, height), sk::ColorType::Alpha8, sk::AlphaType::Premul, None);
    let mut surface = sk::surfaces::raster(&info, None, None)?;
    let canvas = surface.canvas();
    canvas.clear(sk::Color::TRANSPARENT);
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(sk::Color::BLACK);
    canvas.draw_path(device_path, &paint);
    let row_bytes = info.min_row_bytes();
    let mut mask = vec![0u8; info.compute_byte_size(row_bytes)];
    if !surface.read_pixels(&info, &mut mask, row_bytes, (0, 0)) {
        return None;
    }
    mask.iter().any(|&a| a != 0).then_some(mask)
}

/// `set_normal_unitnormal` of `SkStroke.cpp`: the normal (rotated counterclockwise, length `radius`) of a vector
/// scaled by the resolution scale, normalized in double precision as `SkPoint::setNormalize`; `None` for a zero
/// vector.
fn stroke_normal(v: sk::Vector, res_scale: f32, radius: f32) -> Option<sk::Vector> {
    let (x, y) = (f64::from(v.x * res_scale), f64::from(v.y * res_scale));
    let mag = (x * x + y * y).sqrt();
    if mag == 0.0 || !mag.is_finite() {
        return None;
    }
    let scale = 1.0 / mag;
    let (ux, uy) = ((x * scale) as f32, (y * scale) as f32);
    // `RotateCCW`: (x, y) becomes (y, -x).
    Some(sk::Vector::new(uy * radius, -ux * radius))
}

/// The tangent vectors at the start and at the end of a segment, as the stroker of Skia m119 takes them (the
/// first and last control points that differ from the end points: `CheckCubicLinear` and `setCubicEndNormal`).
fn segment_tangents(p: &[sk::Point]) -> Option<(sk::Vector, sk::Vector)> {
    let first = *p.first()?;
    let last = *p.last()?;
    let start = p[1..].iter().map(|q| *q - first).find(|v| v.x != 0.0 || v.y != 0.0)?;
    let end = p[..p.len() - 1].iter().rev().map(|q| last - *q).find(|v| v.x != 0.0 || v.y != 0.0)?;
    Some((start, end))
}

/// The round cap of Skia m119 (`RoundCapper`) as a closed contour: from `pivot + normal`, two conics of weight
/// `sqrt(2) / 2` around to `pivot - normal`, closed along the diameter. The stroke body ends there with a butt
/// cap, so the union is the outline that m119 builds as one contour (same winding).
fn add_round_cap(b: &mut sk::PathBuilder, pivot: sk::Point, normal: sk::Vector) {
    // `RotateCW`: (x, y) becomes (-y, x).
    let parallel = sk::Vector::new(-normal.y, normal.x);
    let center = pivot + parallel;
    b.move_to(pivot + normal);
    b.conic_to(center + normal, center, std::f32::consts::FRAC_1_SQRT_2);
    b.conic_to(center - normal, pivot - normal, std::f32::consts::FRAC_1_SQRT_2);
    b.close();
}

/// An open contour being read by [`stroke_path`]: its first point and tangent, its last point and tangent.
type OpenContour = (sk::Point, Option<sk::Vector>, sk::Point, Option<sk::Vector>);

/// The fill path (local coordinates) of the stroke of a path with curves, as the stroker of Skia m119 builds it.
/// The stroker of m157 subdivides the offset curves of these small strokes less than m119 (measured on the
/// stroke of symbol 3.4 at the icon scale 0.12: m119 two quads for the first cubic, m157 one), while the
/// stroker of `tiny-skia` (a port of an earlier `SkStroke`) subdivides as m119 but has no conics, so its round
/// caps are quads: the body is stroked by `tiny-skia` with butt caps and the round caps of m119 are added as
/// conic contours. `None` (the caller then uses the stroker of m157) for a path without curves (m157 strokes
/// lines as m119), with conics, with round joins (conics in m119), or that `tiny-skia` cannot stroke.
pub(crate) fn stroke_path(path: &sk::Path, paint: &sk::Paint, matrix: &sk::Matrix) -> Option<sk::Path> {
    let verbs = path.verbs();
    let has_curves = verbs.iter().any(|v| matches!(v, sk::PathVerb::Quad | sk::PathVerb::Cubic));
    if paint.style() != sk::PaintStyle::Stroke
        || !has_curves
        || verbs.contains(&sk::PathVerb::Conic)
        || paint.stroke_join() == sk::PaintJoin::Round
    {
        return None;
    }
    let round_caps = paint.stroke_cap() == sk::PaintCap::Round;
    let radius = paint.stroke_width() / 2.0;
    let transform = tiny_skia::Transform::from_row(
        matrix.scale_x(),
        matrix.skew_y(),
        matrix.skew_x(),
        matrix.scale_y(),
        matrix.translate_x(),
        matrix.translate_y(),
    );
    let res_scale = tiny_skia::PathStroker::compute_resolution_scale(&transform);

    let mut b = tiny_skia::PathBuilder::new();
    let mut caps = sk::PathBuilder::new();
    let points = path.points();
    let mut ip = 0usize;
    let mut contour: Option<OpenContour> = None;
    let finish = |contour: &mut Option<OpenContour>, caps: &mut sk::PathBuilder| {
        if let Some((first, Some(t0), last, Some(t1))) = contour.take()
            && let (Some(n0), Some(n1)) = (stroke_normal(t0, res_scale, radius), stroke_normal(t1, res_scale, radius))
        {
            // The start cap is around the first point on the side opposite to the direction (`-fFirstNormal`).
            add_round_cap(caps, first, -n0);
            add_round_cap(caps, last, n1);
        }
    };
    for verb in verbs {
        let n = match verb {
            sk::PathVerb::Move | sk::PathVerb::Line => 1,
            sk::PathVerb::Quad => 2,
            sk::PathVerb::Cubic => 3,
            sk::PathVerb::Close | sk::PathVerb::Conic => 0,
        };
        let seg = points.get(ip..ip + n)?;
        match verb {
            sk::PathVerb::Move => {
                finish(&mut contour, &mut caps);
                b.move_to(seg[0].x, seg[0].y);
                contour = Some((seg[0], None, seg[0], None));
            }
            sk::PathVerb::Close => {
                b.close();
                contour = None;
            }
            _ => {
                let prev = *points.get(ip.checked_sub(1)?)?;
                match verb {
                    sk::PathVerb::Line => b.line_to(seg[0].x, seg[0].y),
                    sk::PathVerb::Quad => b.quad_to(seg[0].x, seg[0].y, seg[1].x, seg[1].y),
                    _ => b.cubic_to(seg[0].x, seg[0].y, seg[1].x, seg[1].y, seg[2].x, seg[2].y),
                }
                let mut all = vec![prev];
                all.extend_from_slice(seg);
                if let (Some(c), Some((t0, t1))) = (contour.as_mut(), segment_tangents(&all)) {
                    if c.1.is_none() {
                        c.1 = Some(t0);
                    }
                    c.2 = all[all.len() - 1];
                    c.3 = Some(t1);
                }
            }
        }
        ip += n;
    }
    finish(&mut contour, &mut caps);

    let local = b.finish()?;
    let stroke = tiny_skia::Stroke {
        width: paint.stroke_width(),
        miter_limit: paint.stroke_miter(),
        line_cap: match paint.stroke_cap() {
            sk::PaintCap::Butt | sk::PaintCap::Round => tiny_skia::LineCap::Butt,
            sk::PaintCap::Square => tiny_skia::LineCap::Square,
        },
        line_join: match paint.stroke_join() {
            sk::PaintJoin::Miter => tiny_skia::LineJoin::Miter,
            sk::PaintJoin::Round => tiny_skia::LineJoin::Round,
            sk::PaintJoin::Bevel => tiny_skia::LineJoin::Bevel,
        },
        dash: None,
    };
    let stroked = tiny_skia::PathStroker::new().stroke(&local, &stroke, res_scale)?;
    let mut out = sk::PathBuilder::new();
    for segment in stroked.segments() {
        match segment {
            tiny_skia::PathSegment::MoveTo(p) => {
                out.move_to((p.x, p.y));
            }
            tiny_skia::PathSegment::LineTo(p) => {
                out.line_to((p.x, p.y));
            }
            tiny_skia::PathSegment::QuadTo(p1, p2) => {
                out.quad_to((p1.x, p1.y), (p2.x, p2.y));
            }
            tiny_skia::PathSegment::CubicTo(p1, p2, p3) => {
                out.cubic_to((p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
            }
            tiny_skia::PathSegment::Close => {
                out.close();
            }
        }
    }
    if round_caps {
        out.add_path(&caps.detach(), sk::path::AddPathMode::Append);
    }
    Some(out.detach())
}
