//! Test support: `BitmapTestUtil.CompareBitmapBaseline` (`Testing/TestUtil.Skia`) and `RenderingUtil`
//! (`Map_Skia.Tests`) over the Rust back end, for the tests of this crate and for the C# tests ported later.
//!
//! # Comparison rule
//!
//! The C# tests compare with tolerance 0. Here a comparison passes when the fraction of pixels that differ by
//! more than [`THRESHOLD`] (16/255) in any channel (alpha included) is at most [`MAX_FRACTION`] (0.5 %), the
//! rule of phase 3: the Skia of the C# code (m119) and of `skia-safe` 0.157 (m157) are not bit-identical. Every
//! comparison also reports the fraction of pixels that differ at all and the largest channel difference
//! ([`DiffStats`]). The `max_pixel_diff` parameters of the C# helpers are kept for the ported calls but do not
//! change the rule.
//!
//! **Decision D21 (approved 2026-11-17).** A rendering drawn *with* anti-aliasing may also pass with up to
//! [`MAX_FRACTION_ANTIALIASED`] (2 %) of its pixels more than 16/255 off, provided there is no displacement:
//! among the 9 integer shifts (dx, dy in -1..=1) of the new picture against the baseline, the best alignment
//! (smallest sum of absolute channel differences, [`best_shift`]) must be (0, 0). Skia m119 and m157 rasterize
//! anti-aliased edges differently with the same geometry (measured on `samplemap_region60mm_300dpi.png`: 1.06 %,
//! best shift (0, 0)). Whether a rendering is anti-aliased comes from how it was drawn, never from a test name:
//! the `anti_alias` argument of [`render_bitmap`], [`render_and_compare`], [`verify_test_file`] and their
//! `measure_*` forms, or the explicit `anti_aliased` parameter of the direct comparisons
//! ([`measure_bitmap_baseline`], [`compare_bitmap_baseline_with`]). Extension of D21 (approved 2026-11-17, P2):
//! a map rendering that created pattern brushes also counts as anti-aliased, because `Skia_BrushTarget` always
//! draws its pattern with anti-aliasing, even in a map drawn without it ([`has_anti_aliased_content`], counted
//! by [`render_bitmap_counted`] in [`measure_render`] and [`measure_test_file_outside_text`]). Every other
//! rendering keeps the 0.5 % rule ([`Comparison::passed`], [`Comparison::rule`]). The report line of every
//! comparison names the rule and the best shift.
//!
//! # Differences outside the text (check of the `text: batch 11` ignores)
//!
//! Before batch 11b the text objects of a map drew nothing, and the tests that needed them were ignored as
//! `text: batch 11`; the measurement that justified those ignores is kept as a diagnostic tool (and as the check
//! of the tests that remain ignored). [`measure_test_file_outside_text`] renders a test
//! descriptor with the text calls skipped ([`TextSkippingTarget`], test only), and counts the differing pixels
//! outside the pixel bounds of the text objects ([`text_pixel_bounds`]: text, line text, layout text, layout
//! bitmaps and numbered rectangle cells, transformed to pixels and grown by [`TEXT_BOUNDS_GROWTH_PX`]). A test
//! may be ignored as `text: batch 11` only when that outside fraction passes the rule that applies to it.
//!
//! Colors are compared as straight (unpremultiplied) RGBA, as `SKBitmap.GetPixel`; baselines are decoded by
//! Skia as `SKBitmap.Decode` (so a baseline with a `.png` name that is really a JPEG decodes as in C#), and the
//! platform-specific baselines of `TestUtil.GetSpecificFileName` (`name-64bit.png`, `name-netcore.png`) are
//! preferred, as in C#.
//!
//! # Errors instead of assertions
//!
//! The helpers return a [`TestResult`]: `Err` with a message (including the measured fractions) where the C#
//! helper fails an assertion, so a test does `rendering_test(...).unwrap()` or `?`. The `measure_*` functions
//! measure without judging.
//!
//! # OCAD round trip (batch 12a)
//!
//! `VerifyTestFile` can save the map to OCAD files of several versions, read them back and compare again.
//! [`verify_test_file`] does it with `OcadExport` (in memory, versions `min..=max`, each written from the map read
//! from the previous one, as in C#) and lists the versions in [`VerifyReport::ocad_roundtrip_versions`].

use crate::bitmap::{SkiaBitmap, SkiaBitmapGraphicsLoader, decode_bitmap};
use crate::file_loader::SkiaFileLoader;
use crate::graphics_target::{SkiaBitmapGraphicsTarget, SkiaGraphicsTarget};
use crate::text::SkiaTextMetrics;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::{PointF, RectangleF, SizeF};
use pp_graphics::graphics_target::{
    BitmapGraphicsTarget, BitmapScaling, BlendMode, BrushTarget, GraphicsBitmap, GraphicsKey, GraphicsPathPart,
    GraphicsResult, GraphicsTarget, TextEffects,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::Matrix;
use pp_graphics::recording_graphics_target::RecordingGraphicsTarget;
use pp_map::map::{FileLoader, Map, RenderOptions, RenderTemplateOption};
use pp_map::ocad::io::{MapFileFormat, MapFileFormatKind, read_file, read_file_bytes, write_to_bytes};
use pp_map::sym_def::{RectangleSymDef, SymDefHandle};
use pp_map::symbol::{ImageBitmapSymbol, ImageTextSymbol, LineTextSymbol, RectangleSymbol, TextSymbol};
use skia_safe as sk;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Channel difference above which a pixel counts against the rule (16 of 255).
pub const THRESHOLD: u8 = 16;

/// Largest accepted fraction of pixels above [`THRESHOLD`] (0.5 %).
pub const MAX_FRACTION: f64 = 0.005;

/// Largest accepted fraction of pixels above [`THRESHOLD`] for a rendering drawn with anti-aliasing whose best
/// alignment against the baseline is (0, 0) (2 %, decision D21).
pub const MAX_FRACTION_ANTIALIASED: f64 = 0.02;

/// The 9 integer shifts (dx, dy) tried by [`best_shift`]; (0, 0) is the fifth.
const SHIFTS: [(i32, i32); 9] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The result of a test helper: `Err` with a message where the C# helper fails an assertion.
pub type TestResult<T> = Result<T, String>;

/// Converts any displayable error to the message of a [`TestResult`].
fn msg<E: std::fmt::Display>(context: &str) -> impl FnOnce(E) -> String + '_ {
    move |e| format!("{context}: {e}")
}

/// A picture as straight RGBA bytes, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// Pixel differences between a picture and its baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiffStats {
    /// Number of pixels compared.
    pub pixels: u64,
    /// Pixels with a difference above 0 in any channel.
    pub over_0: u64,
    /// Pixels with a difference above [`THRESHOLD`] in any channel.
    pub over_16: u64,
    /// Largest difference of any channel.
    pub max_diff: u8,
}

impl DiffStats {
    /// Fraction of pixels that differ at all.
    pub fn fraction_over_0(&self) -> f64 {
        self.over_0 as f64 / self.pixels.max(1) as f64
    }

    /// Fraction of pixels that differ by more than [`THRESHOLD`].
    pub fn fraction_over_16(&self) -> f64 {
        self.over_16 as f64 / self.pixels.max(1) as f64
    }

    /// Whether the picture passes the rule of phase 3.
    pub fn within_tolerance(&self) -> bool {
        self.fraction_over_16() <= MAX_FRACTION
    }
}

/// The rule that applies to a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The rule of phase 3: at most [`MAX_FRACTION`] (0.5 %) above [`THRESHOLD`].
    Base,
    /// Decision D21, for renderings drawn with anti-aliasing: the base rule, or at most
    /// [`MAX_FRACTION_ANTIALIASED`] (2 %) above [`THRESHOLD`] with the best alignment at (0, 0).
    D21,
}

/// One comparison with a baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// What was compared (test file, lightened, recorded...).
    pub label: String,
    /// The baseline file actually used.
    pub baseline: PathBuf,
    /// The measured differences.
    pub stats: DiffStats,
    /// Whether the picture has anti-aliased content (the `anti_alias` argument of the drawing or pattern
    /// brushes created, see [`has_anti_aliased_content`], or the explicit parameter of a direct comparison);
    /// selects [`Rule::D21`].
    pub anti_aliased: bool,
    /// The best integer alignment (dx, dy) of the new picture against the baseline ([`best_shift`]).
    pub best_shift: (i32, i32),
    /// Pixels left out of the counts (the text bounds of [`measure_test_file_outside_text`]); 0 for a comparison
    /// of the whole picture. The fractions keep the whole picture as denominator.
    pub excluded_pixels: u64,
}

impl Comparison {
    /// The rule that applies: [`Rule::D21`] for an anti-aliased rendering, [`Rule::Base`] otherwise.
    pub fn rule(&self) -> Rule {
        if self.anti_aliased { Rule::D21 } else { Rule::Base }
    }

    /// Whether the comparison passes its rule: at most 0.5 % above 16/255, or, for an anti-aliased rendering
    /// (decision D21), at most 2 % with the best alignment at (0, 0).
    pub fn passed(&self) -> bool {
        let fraction = self.stats.fraction_over_16();
        fraction <= MAX_FRACTION
            || (self.rule() == Rule::D21 && fraction <= MAX_FRACTION_ANTIALIASED && self.best_shift == (0, 0))
    }

    /// One line for logs and reports: label, baseline, fractions in percent, maximum difference, best shift,
    /// excluded pixels (when any), the rule that applied and the verdict.
    pub fn line(&self) -> String {
        let rule = match self.rule() {
            Rule::Base => "rule 0.5 %".to_string(),
            Rule::D21 => "rule D21 (anti-aliased: 0.5 %, or 2 % with best shift (0,0))".to_string(),
        };
        let excluded = if self.excluded_pixels > 0 {
            format!(
                " | excluded {} px ({:.2} %)",
                self.excluded_pixels,
                self.excluded_pixels as f64 * 100.0 / self.stats.pixels.max(1) as f64
            )
        } else {
            String::new()
        };
        format!(
            "{} | {} | >0 {:.4} % | >16 {:.4} % | max {} | best shift ({},{}){} | {} | {}",
            self.label,
            self.baseline.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            self.stats.fraction_over_0() * 100.0,
            self.stats.fraction_over_16() * 100.0,
            self.stats.max_diff,
            self.best_shift.0,
            self.best_shift.1,
            excluded,
            rule,
            if self.passed() { "ok" } else { "FAIL" }
        )
    }

    /// `Ok(self)` when the comparison passes, else an error with its line (the `Assert.Fail` of C#).
    pub fn check(self) -> TestResult<Comparison> {
        if self.passed() { Ok(self) } else { Err(format!("Bitmap compare against baseline failed: {}", self.line())) }
    }
}

/// The folder of the reference files of the migration (`reference` at the root of the repository; not included,
/// see `docs/TESTES-EXCLUIDOS.md`).
pub fn reference_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference")
}

/// The `TestFiles` folder of the phase 3 corpus.
pub fn test_files_dir() -> PathBuf {
    reference_dir().join("corpus-fase3/TestFiles")
}

/// `TestUtil.GetTestFile`: a file of the `TestFiles` folder; backslashes of the C# names are accepted.
pub fn get_test_file(relative: &str) -> PathBuf {
    test_files_dir().join(relative.replace('\\', "/"))
}

/// The suffixes of `TestUtil.GetSpecificFileName` for a 64-bit .NET Core process.
const SPECIFIC_SUFFIXES: [&str; 2] = ["64bit", "netcore"];

/// `TestUtil.GetSpecificFileName(path, throwOnNotFound: false)`: the file itself or a variant `name-suffix.ext`
/// whose suffixes are among `64bit` and `netcore` (no duplicates); `None` when there is none, an error when
/// there are several.
pub fn get_specific_file_name(path: &Path) -> TestResult<Option<PathBuf>> {
    let dir = path.parent().ok_or_else(|| format!("no directory in {}", path.display()))?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase());
    if stem.contains('-') {
        return Err(format!("File name cannot contain '-': {}", path.display()));
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(None);
    };
    let mut matches = Vec::new();
    for entry in entries.flatten() {
        let candidate = entry.path();
        if candidate.extension().map(|s| s.to_string_lossy().to_lowercase()) != ext {
            continue;
        }
        let name = candidate.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        if name.eq_ignore_ascii_case(&stem) {
            matches.push(candidate);
            continue;
        }
        let prefix = format!("{stem}-");
        if name.len() > prefix.len() && name[..prefix.len()].eq_ignore_ascii_case(&prefix) {
            let mut used: Vec<String> = Vec::new();
            let valid = name[prefix.len()..].split('-').all(|suffix| {
                let lower = suffix.to_lowercase();
                let ok = SPECIFIC_SUFFIXES.contains(&lower.as_str()) && !used.contains(&lower);
                used.push(lower);
                ok
            });
            if valid {
                matches.push(candidate);
            }
        }
    }
    match matches.len() {
        0 => Ok(None),
        1 => Ok(matches.pop()),
        _ => Err(format!("Multiple matching files found for '{}': {matches:?}", path.display())),
    }
}

/// The straight RGBA pixels of an image.
pub fn image_to_rgba(image: &sk::Image) -> TestResult<Picture> {
    let (width, height) = (image.width(), image.height());
    let info = sk::ImageInfo::new((width, height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
    let row_bytes = info.min_row_bytes();
    let mut rgba = vec![0u8; info.compute_byte_size(row_bytes)];
    if image.read_pixels(&info, &mut rgba, row_bytes, (0, 0), sk::image::CachingHint::Allow) {
        Ok(Picture { width, height, rgba })
    } else {
        Err("cannot read the pixels of the image".to_string())
    }
}

/// `SKBitmap.Decode(file)` as straight RGBA.
pub fn decode_file(path: &Path) -> TestResult<Picture> {
    let bytes = std::fs::read(path).map_err(msg(&path.display().to_string()))?;
    let image = decode_bitmap(&bytes).ok_or_else(|| format!("Unable to decode bitmap file '{}'.", path.display()))?;
    image_to_rgba(&image)
}

/// Compares two pictures of the same size channel by channel; a size difference is an error (C# returns a
/// difference bitmap, so the comparison fails).
pub fn diff(picture: &Picture, baseline: &Picture) -> TestResult<DiffStats> {
    diff_excluding(picture, baseline, None)
}

/// An error when two pictures differ in size.
fn check_same_size(picture: &Picture, baseline: &Picture) -> TestResult<()> {
    if (picture.width, picture.height) != (baseline.width, baseline.height) {
        return Err(format!(
            "size {}x{} differs from the baseline {}x{}",
            picture.width, picture.height, baseline.width, baseline.height
        ));
    }
    Ok(())
}

/// [`diff`] that leaves out the pixels marked in `excluded` (one flag per pixel, row by row) from the counts of
/// differing pixels; [`DiffStats::pixels`] stays the number of pixels of the whole picture, so the fractions are
/// fractions of the whole picture.
pub fn diff_excluding(picture: &Picture, baseline: &Picture, excluded: Option<&[bool]>) -> TestResult<DiffStats> {
    check_same_size(picture, baseline)?;
    let mut stats = DiffStats::default();
    for (i, (a, b)) in picture.rgba.as_chunks::<4>().0.iter().zip(baseline.rgba.as_chunks::<4>().0).enumerate() {
        stats.pixels += 1;
        if excluded.is_some_and(|m| m.get(i).copied().unwrap_or(false)) {
            continue;
        }
        let worst = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        stats.over_0 += u64::from(worst > 0);
        stats.over_16 += u64::from(worst > THRESHOLD);
        stats.max_diff = stats.max_diff.max(worst);
    }
    Ok(stats)
}

/// The displacement check of decision D21: the integer shift (dx, dy), each in -1..=1, of the new picture
/// against the baseline that gives the smallest sum of absolute channel differences (RGBA).
///
/// Window: every baseline pixel at least one pixel away from the border (so the 9 shifts compare the same
/// baseline pixels: the full picture but its outer ring of one pixel), without the pixels marked in `excluded`.
/// For a shift (dx, dy) the baseline pixel (x, y) is compared with the new pixel (x + dx, y + dy). On a tie (0, 0)
/// wins, so a picture that is not displaced is never reported as displaced; pictures smaller than 3 x 3 give
/// (0, 0).
pub fn best_shift(picture: &Picture, baseline: &Picture, excluded: Option<&[bool]>) -> TestResult<(i32, i32)> {
    check_same_size(picture, baseline)?;
    let (w, h) = (picture.width.max(0) as usize, picture.height.max(0) as usize);
    if w < 3 || h < 3 {
        return Ok((0, 0));
    }
    let offsets: Vec<isize> = SHIFTS.iter().map(|&(dx, dy)| (dy as isize * w as isize + dx as isize) * 4).collect();
    let mut sums = [0u64; 9];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            if excluded.is_some_and(|m| m.get(i).copied().unwrap_or(false)) {
                continue;
            }
            let base = &baseline.rgba[i * 4..i * 4 + 4];
            for (sum, offset) in sums.iter_mut().zip(&offsets) {
                let j = (i * 4).wrapping_add_signed(*offset);
                let new = &picture.rgba[j..j + 4];
                *sum += base.iter().zip(new).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
            }
        }
    }
    let mut best = (0, 0);
    let mut best_sum = sums[4];
    for (shift, sum) in SHIFTS.iter().zip(sums) {
        if sum < best_sum {
            best = *shift;
            best_sum = sum;
        }
    }
    Ok(best)
}

/// Measures a picture against a decoded baseline: the differences (without the `excluded` pixels) and the best
/// shift over the same pixels, with the rule of `anti_aliased` ([`Comparison`]). Printed, and dumped when it
/// fails (`PP_SKIA_DUMP_DIR`).
pub fn compare_pictures(
    picture: &Picture,
    expected: &Picture,
    baseline: PathBuf,
    label: &str,
    anti_aliased: bool,
    excluded: Option<&[bool]>,
) -> TestResult<Comparison> {
    let stats =
        diff_excluding(picture, expected, excluded).map_err(|e| format!("{label}: {} : {e}", baseline.display()))?;
    let best_shift = best_shift(picture, expected, excluded)?;
    let excluded_pixels = excluded.map_or(0, |m| m.iter().filter(|&&e| e).count() as u64);
    let comparison =
        Comparison { label: label.to_string(), baseline, stats, anti_aliased, best_shift, excluded_pixels };
    println!("[pp-skia compare] {}", comparison.line());
    if !comparison.passed() || std::env::var_os("PP_SKIA_DUMP_ALL").is_some() {
        dump_failure(&comparison, picture, expected, excluded);
    }
    Ok(comparison)
}

/// The baseline file that the C# comparison uses: the platform-specific variant when there is one.
pub fn resolve_baseline(baseline_file: &Path) -> TestResult<PathBuf> {
    Ok(get_specific_file_name(baseline_file)?.unwrap_or_else(|| baseline_file.to_path_buf()))
}

/// The decoded baseline of a file (the platform variant when there is one) and its path.
fn load_baseline(baseline_file: &Path) -> TestResult<(PathBuf, Picture)> {
    let baseline = resolve_baseline(baseline_file)?;
    if !baseline.is_file() {
        return Err(format!("Bitmap compare against baseline file '{}' failed: no such file", baseline.display()));
    }
    let expected = decode_file(&baseline)?;
    Ok((baseline, expected))
}

/// Measures an image against a baseline file without judging (the measuring part of `CompareBitmapBaseline`).
/// `anti_aliased` says whether the image was drawn with anti-aliasing (decision D21). The comparison is printed.
pub fn measure_bitmap_baseline(
    image: &sk::Image,
    baseline_file: &Path,
    label: &str,
    anti_aliased: bool,
) -> TestResult<Comparison> {
    let (baseline, expected) = load_baseline(baseline_file)?;
    let picture = image_to_rgba(image)?;
    compare_pictures(&picture, &expected, baseline, label, anti_aliased, None)
}

/// [`measure_bitmap_baseline`] that leaves out the pixels of some rectangles (for example [`text_pixel_bounds`])
/// from the counts and from the shift check.
pub fn measure_bitmap_baseline_excluding(
    image: &sk::Image,
    baseline_file: &Path,
    label: &str,
    anti_aliased: bool,
    excluded: &[PixelRect],
) -> TestResult<Comparison> {
    let (baseline, expected) = load_baseline(baseline_file)?;
    let picture = image_to_rgba(image)?;
    let mask = pixel_mask(picture.width, picture.height, excluded);
    compare_pictures(&picture, &expected, baseline, label, anti_aliased, Some(&mask))
}

/// When the environment variable `PP_SKIA_DUMP_DIR` names a folder, writes the new picture of a failed
/// comparison (of every comparison when `PP_SKIA_DUMP_ALL` is set too) and a difference picture there (the
/// `_tempnew.png` that C# hands to VisualDiff): `<label>_new.png` and `<label>_diff.png` (light pink where equal
/// within the threshold, light gray where excluded, the new pixel where different).
fn dump_failure(comparison: &Comparison, picture: &Picture, expected: &Picture, excluded: Option<&[bool]>) {
    let Some(dir) = std::env::var_os("PP_SKIA_DUMP_DIR") else {
        return;
    };
    let name: String =
        comparison.label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect();
    let mut diff_rgba = picture.rgba.clone();
    for (i, (d, b)) in diff_rgba.as_chunks_mut::<4>().0.iter_mut().zip(expected.rgba.as_chunks::<4>().0).enumerate() {
        let worst = d.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
        if excluded.is_some_and(|m| m.get(i).copied().unwrap_or(false)) {
            d.copy_from_slice(&[210, 210, 210, 255]);
        } else if worst <= THRESHOLD {
            d.copy_from_slice(&[255, 182, 193, 255]);
        }
    }
    for (suffix, rgba) in [("new", &picture.rgba), ("diff", &diff_rgba)] {
        let info =
            sk::ImageInfo::new((picture.width, picture.height), sk::ColorType::RGBA8888, sk::AlphaType::Unpremul, None);
        let mut pixels = rgba.clone();
        let row_bytes = info.min_row_bytes();
        let Some(pixmap) = sk::Pixmap::new(&info, &mut pixels, row_bytes) else { continue };
        let mut png = Vec::new();
        if sk::png_encoder::encode(&pixmap, &mut png, &sk::png_encoder::Options::default()) {
            let _ = std::fs::write(Path::new(&dir).join(format!("{name}_{suffix}.png")), png);
        }
    }
}

/// `BitmapTestUtil.CompareBitmapBaseline(SKBitmap, baselineFile, maxPixelDifference)` with the rule of phase 3
/// (the base rule: the helper does not know how the image was drawn; see [`compare_bitmap_baseline_with`]).
pub fn compare_bitmap_baseline(
    image: &sk::Image,
    baseline_file: &Path,
    max_pixel_difference: i32,
) -> TestResult<Comparison> {
    compare_bitmap_baseline_with(image, baseline_file, max_pixel_difference, false)
}

/// [`compare_bitmap_baseline`] for an image whose drawing mode the caller states: `anti_aliased` = true applies
/// decision D21.
pub fn compare_bitmap_baseline_with(
    image: &sk::Image,
    baseline_file: &Path,
    _max_pixel_difference: i32,
    anti_aliased: bool,
) -> TestResult<Comparison> {
    let label = baseline_file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    measure_bitmap_baseline(image, baseline_file, &label, anti_aliased)?.check()
}

/// `BitmapTestUtil.CompareBitmapBaseline(string bitmapNew, baselineFile, maxPixelDifference)`: a file decoded by
/// Skia against a baseline.
pub fn compare_bitmap_file_baseline(
    bitmap_new: &Path,
    baseline_file: &Path,
    max_pixel_difference: i32,
) -> TestResult<Comparison> {
    let bytes = std::fs::read(bitmap_new).map_err(msg(&bitmap_new.display().to_string()))?;
    let image =
        decode_bitmap(&bytes).ok_or_else(|| format!("Unable to decode bitmap file '{}'.", bitmap_new.display()))?;
    compare_bitmap_baseline(&image, baseline_file, max_pixel_difference)
}

/// `BitmapTestUtil.CheckBitmapsBase`: the baseline `<name>_baseline.png` of the `TestFiles` folder.
pub fn check_bitmaps_base(
    image: &sk::Image,
    baseline_file_base_name: &str,
    max_pixel_difference: i32,
) -> TestResult<Comparison> {
    let baseline = get_test_file(&format!("{baseline_file_base_name}_baseline.png"));
    compare_bitmap_baseline(image, &baseline, max_pixel_difference)
}

/// `RenderingUtil.GetTransform`: maps the drawing rectangle onto the bitmap (y up when inverted).
pub fn get_transform(bitmap_width: i32, bitmap_height: i32, rectangle: RectangleF, inverted: bool) -> Matrix {
    crate::graphics_target::bitmap_transform(bitmap_width, bitmap_height, rectangle, inverted)
}

/// The drawing part of `RenderingUtil.RenderingTest`: a white N32 premultiplied bitmap `width` pixels wide (the
/// height follows the rectangle, rounded up), a [`SkiaGraphicsTarget`] on its canvas with the default color
/// converter, the transform of [`get_transform`], then `draw`.
pub fn render_to_image(
    width: i32,
    drawing_rectangle: RectangleF,
    inverted: bool,
    draw: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) -> TestResult<sk::Image> {
    render_to_image_skia(width, drawing_rectangle, inverted, |target| draw(target))
}

/// [`render_to_image`] with the concrete [`SkiaGraphicsTarget`], for the C# tests that cast the target to
/// `Skia_GraphicsTarget` and draw on its `Canvas` ([`SkiaGraphicsTarget::canvas`]).
pub fn render_to_image_skia(
    width: i32,
    drawing_rectangle: RectangleF,
    inverted: bool,
    draw: impl FnOnce(&mut SkiaGraphicsTarget<'_>) -> GraphicsResult<()>,
) -> TestResult<sk::Image> {
    let height = (f64::from(width as f32 * drawing_rectangle.height / drawing_rectangle.width)).ceil() as i32;
    let mut surface = sk::surfaces::raster_n32_premul((width, height))
        .ok_or_else(|| format!("cannot create a surface of {width} x {height}"))?;
    {
        let canvas = surface.canvas();
        canvas.clear(sk::Color::WHITE);
        let mut target = SkiaGraphicsTarget::new(canvas, None, 1.0);
        target
            .push_transform(&get_transform(width, height, drawing_rectangle, inverted))
            .map_err(msg("push_transform"))?;
        draw(&mut target).map_err(msg("drawing"))?;
    }
    Ok(surface.image_snapshot())
}

/// `RenderingUtil.RenderingTest`: renders with [`render_to_image`] and compares with the baseline.
pub fn rendering_test(
    width: i32,
    drawing_rectangle: RectangleF,
    inverted: bool,
    png_file_name: &Path,
    draw: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) -> TestResult<Comparison> {
    let image = render_to_image(width, drawing_rectangle, inverted, draw)?;
    compare_bitmap_baseline(&image, png_file_name, 0)
}

/// [`rendering_test`] with the concrete [`SkiaGraphicsTarget`] ([`render_to_image_skia`]).
pub fn rendering_test_skia(
    width: i32,
    drawing_rectangle: RectangleF,
    inverted: bool,
    png_file_name: &Path,
    draw: impl FnOnce(&mut SkiaGraphicsTarget<'_>) -> GraphicsResult<()>,
) -> TestResult<Comparison> {
    let image = render_to_image_skia(width, drawing_rectangle, inverted, draw)?;
    compare_bitmap_baseline(&image, png_file_name, 0)
}

/// The fonts bundled with Purple Pen (`assets/fonts` of the repository, copied from the C# sources; the same files as the
/// `fonts` folder of `Map_Skia.Tests`): the Roboto and TeX Gyre Pagella files that the tests register.
pub fn purple_pen_fonts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts")
}

/// A file of [`purple_pen_fonts_dir`] (`FontPath` of the C# tests).
pub fn font_path(file_name: &str) -> PathBuf {
    purple_pen_fonts_dir().join(file_name)
}

/// The static constructor of `Map_Skia.Tests/RenderingTests.cs`: registers the eight Roboto files (regular, bold,
/// italic, bold italic; normal and condensed width) as the family "Roboto" with
/// [`crate::text::SkiaFontManager::add_font_file`]. Registering twice changes nothing.
pub fn register_rendering_test_fonts() -> TestResult<()> {
    use crate::text::{FaceStyle, SkiaFontManager};
    use sk::font_style::Slant;
    let files = [
        (400, 5, Slant::Upright, "Roboto-Regular.ttf"),
        (700, 5, Slant::Upright, "Roboto-Bold.ttf"),
        (400, 5, Slant::Italic, "Roboto-Italic.ttf"),
        (700, 5, Slant::Italic, "Roboto-BoldItalic.ttf"),
        (400, 3, Slant::Upright, "RobotoCondensed-Regular.ttf"),
        (700, 3, Slant::Upright, "RobotoCondensed-Bold.ttf"),
        (400, 3, Slant::Italic, "RobotoCondensed-Italic.ttf"),
        (700, 3, Slant::Italic, "RobotoCondensed-BoldItalic.ttf"),
    ];
    for (weight, width, slant, file) in files {
        SkiaFontManager::add_font_file("Roboto", FaceStyle::new(weight, width, slant), &font_path(file))
            .map_err(msg("AddFontFile"))?;
    }
    Ok(())
}

/// `RenderingUtil.RecordingRenderingTest`: draws into a [`RecordingGraphicsTarget`] (bitmaps decoded by
/// [`SkiaBitmapGraphicsLoader`]), then plays the recording back twice into two bitmaps, each compared with the
/// baseline.
pub fn recording_rendering_test(
    width: i32,
    drawing_rectangle: RectangleF,
    inverted: bool,
    png_file_name: &Path,
    draw: impl FnOnce(&mut dyn GraphicsTarget) -> GraphicsResult<()>,
) -> TestResult<Vec<Comparison>> {
    let mut recorder = RecordingGraphicsTarget::new(Arc::new(SkiaBitmapGraphicsLoader));
    draw(&mut recorder).map_err(msg("recording"))?;
    recorder.end_recording().map_err(msg("end_recording"))?;
    let mut comparisons = Vec::new();
    for _ in 0..2 {
        comparisons.push(rendering_test(width, drawing_rectangle, inverted, png_file_name, |g| recorder.playback(g))?);
    }
    Ok(comparisons)
}

/// A map read from a file with the Skia text metrics and a [`SkiaFileLoader`] for its directory
/// (`new Map(new Skia_TextMetrics(), new Skia_FileLoader(directory))` and `InputOutput.ReadFile`).
pub fn load_map(map_file: &Path) -> TestResult<Map> {
    let directory = map_file.parent().map(|d| d.to_string_lossy().into_owned());
    let loader: Arc<dyn FileLoader> = Arc::new(SkiaFileLoader::new(directory.as_deref()));
    let mut map = Map::with_file_loader(Arc::new(SkiaTextMetrics), Some(loader));
    read_file(&map_file.to_string_lossy(), &mut map)
        .map_err(|e| format!("cannot read {}: {e:?}", map_file.display()))?;
    Ok(map)
}

/// `RenderingUtil.RenderBitmap`: draws a map area on an opaque white bitmap of a size (y up), with pattern
/// bitmaps, templates, overprinting, anti-aliasing and intensity as given; with `use_recording` the map is drawn
/// into a [`RecordingGraphicsTarget`] that is played back onto the bitmap.
#[allow(clippy::too_many_arguments)]
pub fn render_bitmap(
    map: &Map,
    bitmap_size: (i32, i32),
    map_area: RectangleF,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    anti_alias: bool,
    intensity: f32,
    use_recording: bool,
) -> TestResult<SkiaBitmap> {
    render_bitmap_with(
        map,
        bitmap_size,
        map_area,
        render_options,
        RenderFlags { use_pattern_bitmaps, use_overprinting, anti_alias, use_recording, skip_text: false },
        intensity,
    )
}

/// The drawing flags of [`render_bitmap_with`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RenderFlags {
    /// Pattern bitmaps (`RenderOptions.usePatternBitmaps`).
    pub use_pattern_bitmaps: bool,
    /// Overprinting blended (`RenderOptions.blendOverprintedColors`).
    pub use_overprinting: bool,
    /// Anti-aliasing (`PushAntiAliasing`); selects decision D21 for the comparison.
    pub anti_alias: bool,
    /// Draw into a [`RecordingGraphicsTarget`] played back onto the bitmap.
    pub use_recording: bool,
    /// Test only: draw through a [`TextSkippingTarget`], so that the text calls are no-ops (used by
    /// [`measure_test_file_outside_text`]; never by a comparison with the whole baseline).
    pub skip_text: bool,
}

/// [`render_bitmap`] with its flags in a [`RenderFlags`], including the test-only `skip_text`.
pub fn render_bitmap_with(
    map: &Map,
    bitmap_size: (i32, i32),
    map_area: RectangleF,
    render_options: &RenderOptions,
    flags: RenderFlags,
    intensity: f32,
) -> TestResult<SkiaBitmap> {
    render_bitmap_counted(map, bitmap_size, map_area, render_options, flags, intensity).map(|(bitmap, _)| bitmap)
}

/// Whether a rendering has anti-aliased content for the comparison rule (decision D21 and its extension of
/// 2026-11-17): the map was drawn with anti-aliasing, or it created pattern brushes, which `Skia_BrushTarget`
/// always draws anti-aliased.
pub fn has_anti_aliased_content(anti_alias: bool, pattern_brushes: usize) -> bool {
    anti_alias || pattern_brushes > 0
}

/// [`render_bitmap_with`] that also gives the number of pattern brushes the drawing created (for
/// [`has_anti_aliased_content`]).
pub fn render_bitmap_counted(
    map: &Map,
    bitmap_size: (i32, i32),
    map_area: RectangleF,
    render_options: &RenderOptions,
    flags: RenderFlags,
    intensity: f32,
) -> TestResult<(SkiaBitmap, usize)> {
    let RenderFlags { use_pattern_bitmaps, use_overprinting, anti_alias, use_recording, skip_text } = flags;
    let (width, height) = bitmap_size;
    let mut target = SkiaBitmapGraphicsTarget::new(
        width,
        height,
        false,
        Some(CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0)),
        map_area,
        true,
        None,
        intensity,
    )
    .map_err(msg("bitmap target"))?;
    let mut render_opts = *render_options;
    render_opts.use_pattern_bitmaps = use_pattern_bitmaps;
    render_opts.render_templates = RenderTemplateOption::MapAndTemplates;
    render_opts.blend_overprinted_colors = use_overprinting;
    render_opts.min_resolution = map_area.width / width as f32;

    // Every call goes through a TextSkippingTarget, which counts the pattern brushes (and skips text only when
    // `skip_text`); it forwards all the other calls unchanged.
    let draw = |g: &mut dyn GraphicsTarget| -> TestResult<usize> {
        let mut wrapper = if skip_text { TextSkippingTarget::new(g) } else { TextSkippingTarget::forwarding(g) };
        wrapper.push_anti_aliasing(anti_alias).map_err(msg("push_anti_aliasing"))?;
        map.draw(&mut wrapper, map_area, &render_opts, None).map_err(msg("drawing the map"))?;
        Ok(wrapper.pattern_brushes())
    };
    let pattern_brushes = if use_recording {
        let mut recorder = RecordingGraphicsTarget::with_intensity(Arc::new(SkiaBitmapGraphicsLoader), intensity);
        let count = draw(&mut recorder)?;
        recorder.end_recording().map_err(msg("end_recording"))?;
        recorder.playback(&mut target).map_err(msg("playback"))?;
        count
    } else {
        draw(&mut target)?
    };
    let bitmap = target.finish_bitmap().map_err(msg("finish_bitmap"))?;
    bitmap
        .as_any()
        .and_then(|any| any.downcast_ref::<SkiaBitmap>())
        .cloned()
        .map(|b| (b, pattern_brushes))
        .ok_or_else(|| "finish_bitmap did not return a SkiaBitmap".to_string())
}

/// The content of a rendering test descriptor (`.txt`): the map, the baseline, the map area and the bitmap size.
#[derive(Debug, Clone, PartialEq)]
pub struct TestFileDescriptor {
    /// The map file, absolute.
    pub map_file: PathBuf,
    /// The baseline file, absolute.
    pub png_file: PathBuf,
    /// The area of the map (left, top, width, height; the descriptor gives left, bottom, right, top with y up).
    pub map_area: RectangleF,
    /// The bitmap size in pixels.
    pub size: (i32, i32),
}

/// Reads a rendering test descriptor (the first part of `RenderingUtil.VerifyTestFile`).
pub fn read_test_file(filename: &Path) -> TestResult<TestFileDescriptor> {
    let text = std::fs::read_to_string(filename).map_err(msg(&filename.display().to_string()))?;
    let text = text.trim_start_matches('\u{FEFF}');
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let line =
        |i: usize| lines.get(i).copied().ok_or_else(|| format!("{}: missing line {}", filename.display(), i + 1));
    let numbers = |s: &str| -> TestResult<Vec<f32>> {
        s.split(',').map(|v| v.trim().parse::<f32>().map_err(|e| format!("bad number {v}: {e}"))).collect()
    };
    let directory = filename.parent().unwrap_or(Path::new("."));
    let area = numbers(line(2)?)?;
    let size = numbers(line(3)?)?;
    if area.len() != 4 || size.len() != 2 {
        return Err(format!("{}: bad area or size", filename.display()));
    }
    let (left, bottom, right, top) = (area[0], area[1], area[2], area[3]);
    Ok(TestFileDescriptor {
        map_file: directory.join(line(0)?),
        png_file: directory.join(line(1)?),
        map_area: RectangleF::new(left, top, right - left, bottom - top),
        size: (size[0] as i32, size[1] as i32),
    })
}

/// What [`verify_test_file`] measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VerifyReport {
    /// Every comparison made, in order (normal, recorded, lightened, lightened recorded).
    pub comparisons: Vec<Comparison>,
    /// True when the OCAD round trip was asked for and skipped; since batch 12a it is always false (kept so that
    /// the callers can state that nothing was skipped).
    pub ocad_roundtrip_skipped: bool,
    /// The OCAD versions that were written, read back and compared (empty when no round trip was asked for).
    pub ocad_roundtrip_versions: Vec<i32>,
}

impl VerifyReport {
    /// Whether every comparison passes.
    pub fn passed(&self) -> bool {
        self.comparisons.iter().all(Comparison::passed)
    }
}

/// Renders and measures without judging (`RenderAndCompare` without the assertions): the direct rendering and,
/// when asked, the rendering through a recording. Each comparison carries `anti_alias` (decision D21).
#[allow(clippy::too_many_arguments)]
pub fn measure_render(
    map: &Map,
    size: (i32, i32),
    map_area: RectangleF,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    anti_alias: bool,
    intensity: f32,
    png_file_name: &Path,
    also_test_recording: bool,
    label: &str,
) -> TestResult<Vec<Comparison>> {
    let mut comparisons = Vec::new();
    let recordings: &[bool] = if also_test_recording { &[false, true] } else { &[false] };
    for &recording in recordings {
        let flags = RenderFlags {
            use_pattern_bitmaps,
            use_overprinting,
            anti_alias,
            use_recording: recording,
            skip_text: false,
        };
        let (bitmap, pattern_brushes) = render_bitmap_counted(map, size, map_area, render_options, flags, intensity)?;
        let label = if recording { format!("{label} (recorded)") } else { label.to_string() };
        let image = bitmap.image().map_err(msg("image"))?;
        let anti_aliased = has_anti_aliased_content(anti_alias, pattern_brushes);
        comparisons.push(measure_bitmap_baseline(&image, png_file_name, &label, anti_aliased)?);
    }
    Ok(comparisons)
}

/// `RenderingUtil.RenderAndCompare`: renders and compares, first directly, then through a recording when asked.
#[allow(clippy::too_many_arguments)]
pub fn render_and_compare(
    map: &Map,
    size: (i32, i32),
    map_area: RectangleF,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    anti_alias: bool,
    intensity: f32,
    png_file_name: &Path,
    _max_pixel_diff: i32,
    also_test_recording: bool,
) -> TestResult<Vec<Comparison>> {
    let label = png_file_name.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let comparisons = measure_render(
        map,
        size,
        map_area,
        render_options,
        use_pattern_bitmaps,
        use_overprinting,
        anti_alias,
        intensity,
        png_file_name,
        also_test_recording,
        &label,
    )?;
    comparisons.into_iter().map(Comparison::check).collect()
}

/// Measures a rendering test descriptor without judging: the normal rendering, the lightened one (intensity 0.4,
/// baseline `<png>_light.png`) when asked, each also through a recording when asked. The OCAD round trip is
/// batch 12 (see the module documentation).
#[allow(clippy::too_many_arguments)]
pub fn measure_test_file(
    filename: &Path,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    test_lightened_color: bool,
    roundtrip_to_ocad_file: bool,
    anti_alias: bool,
    min_ocad_version: i32,
    max_ocad_version: i32,
    also_test_recording: bool,
) -> TestResult<VerifyReport> {
    let descriptor = read_test_file(filename)?;
    let map = load_map(&descriptor.map_file)?;
    let name = filename.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut report = VerifyReport::default();
    report.comparisons.extend(measure_render(
        &map,
        descriptor.size,
        descriptor.map_area,
        render_options,
        use_pattern_bitmaps,
        use_overprinting,
        anti_alias,
        1.0,
        &descriptor.png_file,
        also_test_recording,
        &name,
    )?);
    if test_lightened_color {
        let stem = descriptor.png_file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        let light = descriptor.png_file.with_file_name(format!("{stem}_light.png"));
        report.comparisons.extend(measure_render(
            &map,
            descriptor.size,
            descriptor.map_area,
            render_options,
            use_pattern_bitmaps,
            use_overprinting,
            anti_alias,
            0.4,
            &light,
            also_test_recording,
            &format!("{name} (light)"),
        )?);
    }
    if roundtrip_to_ocad_file {
        // The map is written as each OCAD version, read back and compared with the same baseline. As in C#, each
        // version writes the map read from the previous one (`map = new Map(...)` in the loop). Deviation from
        // C#: the OCAD file is kept in memory (C# writes `<map>_temp.ocd` next to the test files and deletes it).
        let mut current = map;
        let ocad_name = descriptor
            .map_file
            .with_file_name(format!(
                "{}_temp.ocd",
                descriptor.map_file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned())
            ))
            .to_string_lossy()
            .into_owned();
        let rendering_dir = get_test_file("rendering");
        for version in min_ocad_version..=max_ocad_version {
            let bytes = write_to_bytes(&current, &ocad_name, MapFileFormat::new(MapFileFormatKind::Ocad, version))
                .map_err(|e| format!("{name}: cannot write OCAD {version}: {e:?}"))?;
            let loader: Arc<dyn FileLoader> = Arc::new(SkiaFileLoader::new(Some(&rendering_dir.to_string_lossy())));
            let mut reread = Map::with_file_loader(Arc::new(SkiaTextMetrics), Some(loader));
            read_file_bytes(&bytes, &ocad_name, &mut reread)
                .map_err(|e| format!("{name}: cannot read back OCAD {version}: {e:?}"))?;
            report.comparisons.extend(measure_render(
                &reread,
                descriptor.size,
                descriptor.map_area,
                render_options,
                use_pattern_bitmaps,
                use_overprinting,
                anti_alias,
                1.0,
                &descriptor.png_file,
                false,
                &format!("{name} (OCAD {version})"),
            )?);
            report.ocad_roundtrip_versions.push(version);
            current = reread;
        }
    }
    Ok(report)
}

/// `RenderingUtil.VerifyTestFile`: measures with [`measure_test_file`] and fails when any comparison is outside
/// the rule. Returns the report (with the skipped OCAD round trip flagged).
#[allow(clippy::too_many_arguments)]
pub fn verify_test_file(
    filename: &Path,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    test_lightened_color: bool,
    roundtrip_to_ocad_file: bool,
    anti_alias: bool,
    min_ocad_version: i32,
    max_ocad_version: i32,
    _max_pixel_diff: i32,
    also_test_recording: bool,
) -> TestResult<VerifyReport> {
    let report = measure_test_file(
        filename,
        render_options,
        use_pattern_bitmaps,
        use_overprinting,
        test_lightened_color,
        roundtrip_to_ocad_file,
        anti_alias,
        min_ocad_version,
        max_ocad_version,
        also_test_recording,
    )?;
    let failures: Vec<String> = report.comparisons.iter().filter(|c| !c.passed()).map(Comparison::line).collect();
    if failures.is_empty() {
        Ok(report)
    } else {
        Err(format!("Rendering test {} did not compare correctly: {}", filename.display(), failures.join("; ")))
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Differences outside the text (the check of the `text: batch 11` ignores)
// ---------------------------------------------------------------------------------------------------------------

/// Pixels added on every side of the pixel bounds of a text object (3 px).
pub const TEXT_BOUNDS_GROWTH_PX: i32 = 3;

/// A margin added on every side of the estimated box of a text, as a fraction of its em height: covers italic
/// overhang, kerning and the vertical adjustments of `GetOcadTopAdjustment` that need the text metrics (25 %).
const TEXT_MARGIN_EM: f32 = 0.25;

/// A rectangle of pixels: columns `left..right`, rows `top..bottom` (right and bottom exclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    /// First column.
    pub left: i32,
    /// First row.
    pub top: i32,
    /// Column after the last one.
    pub right: i32,
    /// Row after the last one.
    pub bottom: i32,
}

/// One flag per pixel of a `width` x `height` picture, true inside any of the rectangles.
pub fn pixel_mask(width: i32, height: i32, rects: &[PixelRect]) -> Vec<bool> {
    let (w, h) = (width.max(0), height.max(0));
    let mut mask = vec![false; (w as usize) * (h as usize)];
    for r in rects {
        for y in r.top.clamp(0, h)..r.bottom.clamp(0, h) {
            let row = y as usize * w as usize;
            for x in r.left.clamp(0, w)..r.right.clamp(0, w) {
                mask[row + x as usize] = true;
            }
        }
    }
    mask
}

/// The size used to measure text with Skia (the result is scaled to the em height): large enough to avoid the
/// rounding of small sizes.
const MEASURE_SIZE: f32 = 100.0;

/// The measures of a font for the bounds of the cell numbers of rectangle symbols, from Skia's system fonts. Without any font the measures fall back on 0.6 em per character, ascent 0.95 em, descent 0.25 em.
struct TextMeasure {
    /// The font at [`MEASURE_SIZE`].
    font: Option<sk::Font>,
    /// The em height in map units.
    em: f32,
}

impl TextMeasure {
    /// The font of a family and effects (the default typeface when the family is missing) at an em height.
    fn new(family: &str, effects: TextEffects, em: f32) -> TextMeasure {
        let style = crate::text::font_style(effects);
        let manager = sk::FontMgr::new();
        let typeface = manager.match_family_style(family, style).or_else(|| manager.legacy_make_typeface(None, style));
        let font = typeface.map(|t| {
            let mut font = sk::Font::from_typeface(t, MEASURE_SIZE);
            font.set_linear_metrics(true);
            font.set_subpixel(true);
            font.set_hinting(sk::FontHinting::None);
            font
        });
        TextMeasure { font, em: if em.is_finite() { em.max(0.0) } else { 0.0 } }
    }

    /// Map units per unit of the measuring font.
    fn scale(&self) -> f32 {
        self.em / MEASURE_SIZE
    }

    /// The advance width of a string.
    fn width(&self, text: &str) -> f32 {
        match &self.font {
            Some(font) => font.measure_str(text, None).0 * self.scale(),
            None => 0.6 * self.em * text.chars().count() as f32,
        }
    }

    /// The metrics at the em height: (ascent, descent, cap height, line spacing), all positive.
    fn metrics(&self) -> (f32, f32, f32, f32) {
        match &self.font {
            Some(font) => {
                let (spacing, m) = font.metrics();
                let s = self.scale();
                let cap = if m.cap_height > 0.0 { m.cap_height * s } else { 0.7 * self.em };
                (m.ascent.abs() * s, m.descent.abs() * s, cap, spacing * s)
            }
            None => (0.95 * self.em, 0.25 * self.em, 0.7 * self.em, 1.2 * self.em),
        }
    }
}

/// The four corners (map coordinates) of a bounding box grown by `grow` on every side.
fn grown_box_quad(bounds: RectangleF, grow: f32) -> [PointF; 4] {
    let (l, t) = (bounds.left() - grow, bounds.top() - grow);
    let (r, b) = (bounds.right() + grow, bounds.bottom() + grow);
    [PointF::new(l, t), PointF::new(r, t), PointF::new(r, b), PointF::new(l, b)]
}

/// The quadrilateral (map coordinates) of a text or bitmap symbol: its bounding box, which covers the text with the
/// framing and the underline since batch 11b (the bitmap rectangle for a bitmap), grown by 0.25 em for italic
/// overhang and the glyphs that leave the ascent and descent; `None` for other symbols.
fn text_symbol_quad(symbol: &dyn std::any::Any, bounds: RectangleF) -> Option<[PointF; 4]> {
    let em = if let Some(t) = symbol.downcast_ref::<TextSymbol>() {
        t.text_def().font_em_height()
    } else if let Some(t) = symbol.downcast_ref::<LineTextSymbol>() {
        t.text_def().font_em_height()
    } else if let Some(t) = symbol.downcast_ref::<ImageTextSymbol>() {
        t.font_size()
    } else if symbol.downcast_ref::<ImageBitmapSymbol>().is_some() {
        0.0
    } else {
        return None;
    };
    Some(grown_box_quad(bounds, TEXT_MARGIN_EM * em.abs()))
}

/// The quadrilaterals (map coordinates) of the cell numbers of a rectangle symbol with a numbered grid, placed as
/// `RectangleSymDef.DrawGridText` places them (Arial bold of the text size, flipped).
fn rectangle_text_quads(def: &RectangleSymDef, symbol: &RectangleSymbol) -> Vec<[PointF; 4]> {
    let size = symbol.size();
    if (def.grid_flags() & 3) != 3 || def.line_color().is_none() || size.width <= 0.0 || size.height <= 0.0 {
        return Vec::new();
    }
    let cx_cells = (f64::from(size.width / def.cell_width()).round_ties_even() as i32).max(1);
    let cy_cells = (f64::from(size.height / def.cell_height()).round_ties_even() as i32).max(1);
    let (width, height) = (size.width / cx_cells as f32, size.height / cy_cells as f32);
    let text_size = def.text_size();
    let m = TextMeasure::new("Arial", TextEffects::BOLD, text_size);
    let (ascent, descent, _, _) = m.metrics();
    let mut matrix = Matrix::new();
    matrix.translate(symbol.location().x, symbol.location().y);
    matrix.rotate(symbol.rotation());
    let mut quads = Vec::new();
    for y in 0..cy_cells {
        for x in 0..cx_cells {
            let cell_num =
                if (def.grid_flags() & 4) != 0 { y * cx_cells + x + 1 } else { (cy_cells - 1 - y) * cx_cells + x + 1 };
            let text = if cell_num > cx_cells * cy_cells - def.unnumbered_cells() {
                def.unnumbered_text().unwrap_or_default().to_string()
            } else {
                cell_num.to_string()
            };
            let left = x as f32 * width + text_size * 0.28;
            let top = (y + 1) as f32 * height - text_size * 0.17;
            let margin = TEXT_MARGIN_EM * text_size;
            let (l, r) = (left - margin, left + m.width(&text) + margin);
            let (b, t) = (top - ascent - descent - margin, top + margin);
            quads.push([(l, b), (r, b), (r, t), (l, t)].map(|(px, py)| matrix.transform_point(PointF::new(px, py))));
        }
    }
    quads
}

/// The quadrilaterals (map coordinates) of every visible text object of a map: text and line text symbols, layout
/// texts and bitmaps (their bounding boxes grown by 0.25 em), and the numbered cells of rectangle symbols (their
/// sizes estimated with Skia's system fonts, [`TextMeasure`], with a margin of 0.25 em).
pub fn text_object_quads(map: &Map) -> Vec<[PointF; 4]> {
    let mut quads = Vec::new();
    for symbol in map.all_symbols() {
        if !symbol.is_visible() {
            continue;
        }
        let Some(any) = symbol.as_any() else { continue };
        if let Some(quad) = text_symbol_quad(any, symbol.bounding_box()) {
            quads.push(quad);
        } else if let Some(rectangle) = any.downcast_ref::<RectangleSymbol>()
            && let SymDefHandle::Rectangle(def) = symbol.definition()
        {
            quads.extend(rectangle_text_quads(&def, rectangle));
        }
    }
    quads
}

/// The pixel bounds of the text objects of a map ([`text_object_quads`]) on a picture of `size` drawn with a map
/// to pixel `transform`, each grown by [`TEXT_BOUNDS_GROWTH_PX`] and clipped to the picture.
pub fn text_pixel_bounds_with_transform(map: &Map, size: (i32, i32), transform: &Matrix) -> Vec<PixelRect> {
    text_object_quads(map)
        .into_iter()
        .filter_map(|quad| {
            let points = quad.map(|p| transform.transform_point(p));
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in points {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
            }
            if !(min_x.is_finite() && min_y.is_finite() && max_x.is_finite() && max_y.is_finite()) {
                return None;
            }
            let g = TEXT_BOUNDS_GROWTH_PX;
            let rect = PixelRect {
                left: (min_x.floor() as i32 - g).max(0),
                top: (min_y.floor() as i32 - g).max(0),
                right: (max_x.ceil() as i32 + g).min(size.0),
                bottom: (max_y.ceil() as i32 + g).min(size.1),
            };
            (rect.left < rect.right && rect.top < rect.bottom).then_some(rect)
        })
        .collect()
}

/// [`text_pixel_bounds_with_transform`] for the bitmaps of [`render_bitmap`] (`map_area` on `size`, y up).
pub fn text_pixel_bounds(map: &Map, size: (i32, i32), map_area: RectangleF) -> Vec<PixelRect> {
    text_pixel_bounds_with_transform(map, size, &get_transform(size.0, size.1, map_area, true))
}

/// What [`measure_test_file_outside_text`] measured.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OutsideTextReport {
    /// Every comparison outside the text bounds, in the order of [`measure_test_file`].
    pub comparisons: Vec<Comparison>,
    /// The number of text bounds left out.
    pub text_bounds: usize,
}

impl OutsideTextReport {
    /// Whether every comparison passes its rule outside the text.
    pub fn passed(&self) -> bool {
        self.comparisons.iter().all(Comparison::passed)
    }
}

/// The check of the `text: batch 11` ignores: renders a test descriptor as [`measure_test_file`] does (normal,
/// lightened when asked, each also through a recording when asked) but with the text calls skipped
/// ([`RenderFlags::skip_text`]), and measures each picture against its baseline outside the
/// [`text_pixel_bounds`]. The fractions are of the whole picture; the rule is the one of the rendering
/// (decision D21 when `anti_alias`), with the shift computed outside the text bounds too.
#[allow(clippy::too_many_arguments)]
pub fn measure_test_file_outside_text(
    filename: &Path,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    test_lightened_color: bool,
    anti_alias: bool,
    also_test_recording: bool,
) -> TestResult<OutsideTextReport> {
    let descriptor = read_test_file(filename)?;
    let map = load_map(&descriptor.map_file)?;
    let name = filename.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let bounds = text_pixel_bounds(&map, descriptor.size, descriptor.map_area);
    let mask = pixel_mask(descriptor.size.0, descriptor.size.1, &bounds);
    let mut report = OutsideTextReport { comparisons: Vec::new(), text_bounds: bounds.len() };
    let mut runs = vec![(1.0f32, descriptor.png_file.clone(), name.clone())];
    if test_lightened_color {
        let stem = descriptor.png_file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        runs.push((0.4, descriptor.png_file.with_file_name(format!("{stem}_light.png")), format!("{name} (light)")));
    }
    let recordings: &[bool] = if also_test_recording { &[false, true] } else { &[false] };
    for (intensity, png, label) in runs {
        let (baseline, expected) = load_baseline(&png)?;
        for &use_recording in recordings {
            let flags =
                RenderFlags { use_pattern_bitmaps, use_overprinting, anti_alias, use_recording, skip_text: true };
            let (bitmap, pattern_brushes) =
                render_bitmap_counted(&map, descriptor.size, descriptor.map_area, render_options, flags, intensity)?;
            let picture = image_to_rgba(&bitmap.image().map_err(msg("image"))?)?;
            let label = format!("{label}{} (outside text)", if use_recording { " (recorded)" } else { "" });
            report.comparisons.push(compare_pictures(
                &picture,
                &expected,
                baseline.clone(),
                &label,
                has_anti_aliased_content(anti_alias, pattern_brushes),
                Some(&mask),
            )?);
        }
    }
    Ok(report)
}

/// [`measure_test_file_outside_text`] that fails when a comparison is outside its rule.
#[allow(clippy::too_many_arguments)]
pub fn verify_test_file_outside_text(
    filename: &Path,
    render_options: &RenderOptions,
    use_pattern_bitmaps: bool,
    use_overprinting: bool,
    test_lightened_color: bool,
    anti_alias: bool,
    also_test_recording: bool,
) -> TestResult<OutsideTextReport> {
    let report = measure_test_file_outside_text(
        filename,
        render_options,
        use_pattern_bitmaps,
        use_overprinting,
        test_lightened_color,
        anti_alias,
        also_test_recording,
    )?;
    let failures: Vec<String> = report.comparisons.iter().filter(|c| !c.passed()).map(Comparison::line).collect();
    if failures.is_empty() {
        Ok(report)
    } else {
        Err(format!("{} differs outside the text: {}", filename.display(), failures.join("; ")))
    }
}

/// Test only: a [`GraphicsTarget`] that passes every call to another target and counts the pattern brushes
/// created (decision D21, extension of 2026-11-17: `Skia_BrushTarget` always draws its pattern anti-aliased, so a
/// rendering that uses pattern brushes has anti-aliased content even when the map is drawn without
/// anti-aliasing). Built with [`TextSkippingTarget::new`], the text calls do nothing (`create_font` only
/// remembers the key, so that `has_font` answers as after a real creation): this lets the maps whose drawing
/// calls the text API (the cell numbers of rectangle symbols) be drawn before batch 11, so that
/// [`measure_test_file_outside_text`] can measure the rest of the picture; that form is never used for a
/// comparison with the whole baseline. Built with [`TextSkippingTarget::forwarding`], text is passed on too.
pub struct TextSkippingTarget<'a> {
    /// The target that draws.
    inner: &'a mut dyn GraphicsTarget,
    /// The keys of the fonts "created" (only when skipping text).
    fonts: HashSet<GraphicsKey>,
    /// Whether the text calls are skipped.
    skip_text: bool,
    /// The number of pattern brushes created through this target.
    pattern_brushes: usize,
    /// The number of `push_anti_aliasing(true)` calls through this target.
    anti_alias_pushes: usize,
}

impl<'a> TextSkippingTarget<'a> {
    /// Wraps a target, skipping the text calls.
    pub fn new(inner: &'a mut dyn GraphicsTarget) -> TextSkippingTarget<'a> {
        TextSkippingTarget { inner, fonts: HashSet::new(), skip_text: true, pattern_brushes: 0, anti_alias_pushes: 0 }
    }

    /// Wraps a target, passing on every call (text included); only counts the pattern brushes.
    pub fn forwarding(inner: &'a mut dyn GraphicsTarget) -> TextSkippingTarget<'a> {
        TextSkippingTarget { inner, fonts: HashSet::new(), skip_text: false, pattern_brushes: 0, anti_alias_pushes: 0 }
    }

    /// The number of pattern brushes created through this target.
    pub fn pattern_brushes(&self) -> usize {
        self.pattern_brushes
    }

    /// The number of `push_anti_aliasing(true)` calls through this target (batch 14: a drawing that turns
    /// anti-aliasing on has anti-aliased content, decision D21).
    pub fn anti_alias_pushes(&self) -> usize {
        self.anti_alias_pushes
    }
}

impl GraphicsTarget for TextSkippingTarget<'_> {
    fn intensity(&self) -> f32 {
        self.inner.intensity()
    }
    fn set_intensity(&mut self, value: f32) -> GraphicsResult<()> {
        self.inner.set_intensity(value)
    }
    fn push_transform(&mut self, matrix: &Matrix) -> GraphicsResult<()> {
        self.inner.push_transform(matrix)
    }
    fn pop_transform(&mut self) -> GraphicsResult<()> {
        self.inner.pop_transform()
    }
    fn push_clip_path(&mut self, path_key: GraphicsKey) -> GraphicsResult<()> {
        self.inner.push_clip_path(path_key)
    }
    fn push_clip_rect(&mut self, rectangle: RectangleF) -> GraphicsResult<()> {
        self.inner.push_clip_rect(rectangle)
    }
    fn push_clip_rects(&mut self, rectangles: &[RectangleF]) -> GraphicsResult<()> {
        self.inner.push_clip_rects(rectangles)
    }
    fn push_clip_parts(&mut self, parts: &[GraphicsPathPart], winding_mode: AreaFillMode) -> GraphicsResult<()> {
        self.inner.push_clip_parts(parts, winding_mode)
    }
    fn pop_clip(&mut self) -> GraphicsResult<()> {
        self.inner.pop_clip()
    }
    fn push_anti_aliasing(&mut self, anti_alias: bool) -> GraphicsResult<()> {
        if anti_alias {
            self.anti_alias_pushes += 1;
        }
        self.inner.push_anti_aliasing(anti_alias)
    }
    fn pop_anti_aliasing(&mut self) -> GraphicsResult<()> {
        self.inner.pop_anti_aliasing()
    }
    fn push_blending(&mut self, blend_mode: BlendMode) -> GraphicsResult<bool> {
        self.inner.push_blending(blend_mode)
    }
    fn pop_blending(&mut self) -> GraphicsResult<()> {
        self.inner.pop_blending()
    }
    fn create_path(
        &mut self,
        key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        self.inner.create_path(key, parts, winding_mode)
    }
    fn create_solid_brush(&mut self, key: GraphicsKey, color: CmykColor) -> GraphicsResult<()> {
        self.inner.create_solid_brush(key, color)
    }
    fn supports_pattern_brushes(&self) -> bool {
        self.inner.supports_pattern_brushes()
    }
    fn create_pattern_brush(
        &mut self,
        size: SizeF,
        angle: f32,
        bitmap_width: i32,
        bitmap_height: i32,
    ) -> GraphicsResult<Box<dyn BrushTarget>> {
        self.pattern_brushes += 1;
        self.inner.create_pattern_brush(size, angle, bitmap_width, bitmap_height)
    }
    fn create_pen_brush(
        &mut self,
        key: GraphicsKey,
        brush_key: GraphicsKey,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        self.inner.create_pen_brush(key, brush_key, width, caps, join, miter_limit)
    }
    fn create_pen(
        &mut self,
        key: GraphicsKey,
        color: CmykColor,
        width: f32,
        caps: LineCapMode,
        join: LineJoinMode,
        miter_limit: f32,
    ) -> GraphicsResult<()> {
        self.inner.create_pen(key, color, width, caps, join, miter_limit)
    }
    /// When skipping text: remembers the key only.
    fn create_font(
        &mut self,
        key: GraphicsKey,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<()> {
        if !self.skip_text {
            return self.inner.create_font(key, family_name, em_height, effects);
        }
        self.fonts.insert(key);
        Ok(())
    }
    fn has_path(&self, path_key: GraphicsKey) -> GraphicsResult<bool> {
        self.inner.has_path(path_key)
    }
    fn has_brush(&self, brush_key: GraphicsKey) -> GraphicsResult<bool> {
        self.inner.has_brush(brush_key)
    }
    fn has_pen(&self, pen_key: GraphicsKey) -> GraphicsResult<bool> {
        self.inner.has_pen(pen_key)
    }
    /// When skipping text: whether the key was given to `create_font`.
    fn has_font(&self, font_key: GraphicsKey) -> GraphicsResult<bool> {
        if !self.skip_text {
            return self.inner.has_font(font_key);
        }
        Ok(self.fonts.contains(&font_key))
    }
    fn draw_line(&mut self, pen_key: GraphicsKey, start: PointF, finish: PointF) -> GraphicsResult<()> {
        self.inner.draw_line(pen_key, start, finish)
    }
    fn draw_arc(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GraphicsResult<()> {
        self.inner.draw_arc(pen_key, center, radius, start_angle, sweep_angle)
    }
    fn draw_ellipse(
        &mut self,
        pen_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        self.inner.draw_ellipse(pen_key, center, radius_x, radius_y)
    }
    fn fill_ellipse(
        &mut self,
        brush_key: GraphicsKey,
        center: PointF,
        radius_x: f32,
        radius_y: f32,
    ) -> GraphicsResult<()> {
        self.inner.fill_ellipse(brush_key, center, radius_x, radius_y)
    }
    fn draw_rectangle(&mut self, pen_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        self.inner.draw_rectangle(pen_key, rect)
    }
    fn fill_rectangle(&mut self, brush_key: GraphicsKey, rect: RectangleF) -> GraphicsResult<()> {
        self.inner.fill_rectangle(brush_key, rect)
    }
    fn draw_polygon(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        self.inner.draw_polygon(pen_key, pts)
    }
    fn draw_polyline(&mut self, pen_key: GraphicsKey, pts: &[PointF]) -> GraphicsResult<()> {
        self.inner.draw_polyline(pen_key, pts)
    }
    fn fill_polygon(
        &mut self,
        brush_key: GraphicsKey,
        pts: &[PointF],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        self.inner.fill_polygon(brush_key, pts, winding_mode)
    }
    fn draw_path(&mut self, pen_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        self.inner.draw_path(pen_key, path_key)
    }
    fn draw_path_parts(&mut self, pen_key: GraphicsKey, parts: &[GraphicsPathPart]) -> GraphicsResult<()> {
        self.inner.draw_path_parts(pen_key, parts)
    }
    fn fill_path(&mut self, brush_key: GraphicsKey, path_key: GraphicsKey) -> GraphicsResult<()> {
        self.inner.fill_path(brush_key, path_key)
    }
    fn fill_path_parts(
        &mut self,
        brush_key: GraphicsKey,
        parts: &[GraphicsPathPart],
        winding_mode: AreaFillMode,
    ) -> GraphicsResult<()> {
        self.inner.fill_path_parts(brush_key, parts, winding_mode)
    }
    /// Skipped when skipping text.
    fn draw_text(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        brush_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        if !self.skip_text {
            return self.inner.draw_text(text, font_key, brush_key, upper_left);
        }
        Ok(())
    }
    /// Skipped when skipping text.
    fn draw_text_outline(
        &mut self,
        text: &str,
        font_key: GraphicsKey,
        pen_key: GraphicsKey,
        upper_left: PointF,
    ) -> GraphicsResult<()> {
        if !self.skip_text {
            return self.inner.draw_text_outline(text, font_key, pen_key, upper_left);
        }
        Ok(())
    }
    fn draw_bitmap(
        &mut self,
        bm: &dyn GraphicsBitmap,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        self.inner.draw_bitmap(bm, rectangle, scaling_mode)
    }
    fn draw_bitmap_part(
        &mut self,
        bm: &dyn GraphicsBitmap,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rectangle: RectangleF,
        scaling_mode: BitmapScaling,
    ) -> GraphicsResult<()> {
        self.inner.draw_bitmap_part(bm, x, y, width, height, rectangle, scaling_mode)
    }
}

/// A point helper for the ported tests (`new PointF(x, y)`).
pub fn pt(x: f32, y: f32) -> PointF {
    PointF::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose pixel (x, y) is the pattern value at (x - dx, y - dy): the pattern shifted by (dx, dy).
    fn pattern(width: i32, height: i32, dx: i32, dy: i32) -> Picture {
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let (u, v) = (x - dx, y - dy);
                let value = ((u * 37 + v * 91) ^ (u * v)).rem_euclid(256) as u8;
                rgba.extend_from_slice(&[value, value.wrapping_mul(3), 255 - value, 255]);
            }
        }
        Picture { width, height, rgba }
    }

    /// A comparison with a fraction above 16/255 of `per_10000` / 10 000.
    fn comparison(per_10000: u64, anti_aliased: bool, best_shift: (i32, i32)) -> Comparison {
        Comparison {
            label: String::new(),
            baseline: PathBuf::new(),
            stats: DiffStats { pixels: 10_000, over_0: per_10000, over_16: per_10000, max_diff: 255 },
            anti_aliased,
            best_shift,
            excluded_pixels: 0,
        }
    }

    #[test]
    fn best_shift_finds_every_displacement() {
        let baseline = pattern(40, 30, 0, 0);
        for &(dx, dy) in &SHIFTS {
            assert_eq!(best_shift(&pattern(40, 30, dx, dy), &baseline, None).unwrap(), (dx, dy));
        }
    }

    #[test]
    fn best_shift_prefers_zero_on_ties() {
        let flat = Picture { width: 5, height: 5, rgba: vec![128; 100] };
        assert_eq!(best_shift(&flat, &flat, None).unwrap(), (0, 0));
    }

    #[test]
    fn best_shift_ignores_excluded_pixels() {
        let baseline = pattern(40, 30, 0, 0);
        let shifted = pattern(40, 30, 1, 0);
        let mut picture = baseline.clone();
        // The left half shifted, excluded: the right half decides.
        picture.rgba[..].as_chunks_mut::<4>().0.iter_mut().enumerate().for_each(|(i, p)| {
            if i % 40 < 20 {
                p.copy_from_slice(&shifted.rgba[i * 4..i * 4 + 4]);
            }
        });
        let mask: Vec<bool> = (0..40 * 30).map(|i| i % 40 < 21).collect();
        assert_eq!(best_shift(&picture, &baseline, Some(&mask)).unwrap(), (0, 0));
        assert_eq!(best_shift(&shifted, &baseline, Some(&mask)).unwrap(), (1, 0));
    }

    #[test]
    fn d21_rule() {
        // The base rule: 0.5 % for any rendering.
        assert!(comparison(50, false, (0, 0)).passed());
        assert!(!comparison(51, false, (0, 0)).passed());
        assert!(comparison(50, true, (1, 0)).passed());
        // D21: anti-aliased, at most 2 %, best shift (0, 0).
        assert!(comparison(200, true, (0, 0)).passed());
        assert!(!comparison(201, true, (0, 0)).passed());
        assert!(!comparison(150, true, (0, 1)).passed());
        assert!(!comparison(150, false, (0, 0)).passed());
        assert_eq!(comparison(150, true, (0, 0)).rule(), Rule::D21);
        assert_eq!(comparison(150, false, (0, 0)).rule(), Rule::Base);
    }

    #[test]
    fn pixel_mask_clips_rectangles() {
        let mask = pixel_mask(4, 3, &[PixelRect { left: -2, top: 1, right: 2, bottom: 9 }]);
        let expected = [false, false, false, false, true, true, false, false, true, true, false, false];
        assert_eq!(mask, expected);
    }
}
