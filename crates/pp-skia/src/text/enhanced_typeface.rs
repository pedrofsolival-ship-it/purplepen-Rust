//! `EnhancedTypeface` and `GlyphPosition` (`Map_SkiaStd/EnhancedTypeface.cs`): text shaped with HarfBuzz
//! (`rustybuzz`) and drawn with Skia, with font fallback for the code points the main typeface cannot render.
//!
//! Pipeline: the text is segmented by typeface coverage, each segment is shaped on its own, the glyph positions
//! are accumulated across segments, and the segments are drawn as one Skia text blob with one run per segment.
//!
//! Adaptations:
//! - The text is UTF-8 (`&str`): cluster values, run starts and lengths are byte offsets into the text instead of
//!   UTF-16 indices, so [`GlyphPosition::glyph_text`] is the same substring as in C#. An unpaired surrogate cannot
//!   occur in a `&str`.
//! - Deviation: the C# code normalizes the text to NFC before shaping (`NormalizeForShaping`); no Unicode
//!   normalization crate is in the workspace, so the text is shaped as given. HarfBuzz's own normalization still
//!   composes a base letter and a combining mark when the font has the composed glyph, so the drawing is the same;
//!   only the cluster of such a decomposed sequence covers several code points.
//! - `DRAW_TEXT_AS_PATHS` is not defined in the C# project, so text is drawn as a text blob, as there.

use super::font_fallback::{ComplexScripts, FontFallbackResolver};
use super::font_manager::FaceStyle;
use super::shaped_typeface::ShapedTypeface;
use rustybuzz::ttf_parser::Tag;
use rustybuzz::{Feature, UnicodeBuffer};
use skia_safe as sk;
use std::sync::Arc;

/// A contiguous range of text shaped with one typeface (`TextRun`).
struct TextRun {
    /// The typeface.
    entry: Arc<ShapedTypeface>,
    /// Start in the text (byte offset).
    start: usize,
    /// Length in bytes.
    length: usize,
}

/// The result of shaping one run (`ShapedRunResult`).
struct ShapedRunResult {
    /// The typeface.
    entry: Arc<ShapedTypeface>,
    /// The glyph ids.
    glyph_ids: Vec<u16>,
    /// The glyph positions at the font size, relative to the baseline, with the x of the previous runs.
    positions: Vec<sk::Point>,
    /// The clusters as byte offsets into the whole text.
    clusters: Vec<u32>,
    /// The advance width of the run.
    width: f32,
    /// Start of the run in the text (byte offset).
    text_start: usize,
    /// Length of the run in bytes.
    text_length: usize,
}

/// The position of a glyph (`GlyphPosition`): its id, the text it represents, its position on the canvas (on the
/// baseline) and the typeface that renders it.
#[derive(Debug, Clone)]
pub struct GlyphPosition {
    /// The glyph id in the typeface (`GlyphId`).
    pub glyph_id: u16,
    /// The source text of the glyph, from the HarfBuzz cluster mapping (`GlyphText`).
    pub glyph_text: String,
    /// The position of the glyph origin (`Position`).
    pub position: sk::Point,
    /// The typeface (`Typeface`).
    pub typeface: sk::Typeface,
}

/// Text shaping and drawing with a main typeface and platform font fallback (`EnhancedTypeface`).
#[derive(Debug)]
pub struct EnhancedTypeface {
    /// The typeface the text is drawn with (`mainEntry`).
    main_entry: Arc<ShapedTypeface>,
    /// The OpenType features applied when shaping (`features`).
    features: Vec<Feature>,
    /// The family requested for the text (`requestedFamilyName`); fallbacks are matched against it.
    requested_family_name: String,
    /// The style requested for the text (`requestedWeight`, `requestedWidth`, `requestedSlant`).
    requested_style: FaceStyle,
}

impl EnhancedTypeface {
    /// `new EnhancedTypeface(mainTypeface, familyName, weight, width, slant, harfBuzzProperties)`: the properties
    /// map OpenType feature tags ("kern", "liga") to values (1 on, 0 off); tags shorter than 4 characters are
    /// ignored. The main typeface is shared, not owned.
    pub fn new(
        main_typeface: Arc<ShapedTypeface>,
        family_name: &str,
        style: FaceStyle,
        harfbuzz_properties: &[(&str, i32)],
    ) -> EnhancedTypeface {
        let features = harfbuzz_properties
            .iter()
            .filter_map(|(tag, value)| {
                let bytes = tag.as_bytes();
                (bytes.len() >= 4).then(|| {
                    Feature::new(Tag::from_bytes(&[bytes[0], bytes[1], bytes[2], bytes[3]]), *value as u32, ..)
                })
            })
            .collect();
        EnhancedTypeface {
            main_entry: main_typeface,
            features,
            requested_family_name: family_name.to_string(),
            requested_style: style,
        }
    }

    /// The main typeface.
    pub fn main_typeface(&self) -> &Arc<ShapedTypeface> {
        &self.main_entry
    }

    /// `FindTypefaceForCodepoint`: the main typeface when it can render the code point properly, else the
    /// platform fallback, else the main typeface (which renders `.notdef`).
    fn find_typeface_for_codepoint(&self, codepoint: char) -> Arc<ShapedTypeface> {
        let cp = u32::from(codepoint);
        let main_has_glyph = self.main_entry.has_glyph(cp);
        if main_has_glyph && !ComplexScripts::may_require_layout_tables(cp) {
            return Arc::clone(&self.main_entry);
        }
        let script = ComplexScripts::script_of(codepoint);
        if main_has_glyph && self.main_entry.can_shape_script(script) {
            return Arc::clone(&self.main_entry);
        }
        if let Some(fallback) =
            FontFallbackResolver::resolve(codepoint, &self.requested_family_name, self.requested_style)
        {
            // Leave the main typeface only for a fallback that shapes the script better.
            if !main_has_glyph || fallback.can_shape_script(script) {
                return fallback;
            }
        }
        Arc::clone(&self.main_entry)
    }

    /// `SegmentByTypeface`: the runs of adjacent code points that map to the same typeface.
    fn segment_by_typeface(&self, text: &str) -> Vec<TextRun> {
        let mut runs = Vec::new();
        let mut current: Option<Arc<ShapedTypeface>> = None;
        let mut run_start = 0;
        for (i, ch) in text.char_indices() {
            let entry = self.find_typeface_for_codepoint(ch);
            if let Some(cur) = &current
                && !Arc::ptr_eq(cur, &entry)
            {
                runs.push(TextRun { entry: Arc::clone(cur), start: run_start, length: i - run_start });
                run_start = i;
            }
            current = Some(entry);
        }
        if let Some(cur) = current {
            runs.push(TextRun { entry: cur, start: run_start, length: text.len() - run_start });
        }
        runs
    }

    /// `ShapeRun`: shapes one run and scales the HarfBuzz design units to the font size; `x_offset` is the advance
    /// of the previous runs. The cursor is accumulated in single precision, as in C#.
    fn shape_run(&self, run: &TextRun, full_text: &str, font_size: f32, x_offset: f32) -> ShapedRunResult {
        let entry = &run.entry;
        let run_text = &full_text[run.start..run.start + run.length];
        let scale = font_size / entry.units_per_em() as f32;

        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(run_text);
        buffer.guess_segment_properties();
        let shaped = rustybuzz::shape(entry.hb_face(), &self.features, buffer);

        let count = shaped.len();
        let mut glyph_ids = Vec::with_capacity(count);
        let mut positions = Vec::with_capacity(count);
        let mut clusters = Vec::with_capacity(count);
        let mut cursor_x = x_offset;
        for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            glyph_ids.push(info.glyph_id as u16);
            // HarfBuzz is y up, Skia y down; relative to the baseline at y = 0.
            positions.push(sk::Point::new(cursor_x + pos.x_offset as f32 * scale, -(pos.y_offset as f32) * scale));
            clusters.push(info.cluster + run.start as u32);
            cursor_x += pos.x_advance as f32 * scale;
        }

        ShapedRunResult {
            entry: Arc::clone(entry),
            glyph_ids,
            positions,
            clusters,
            width: cursor_x - x_offset,
            text_start: run.start,
            text_length: run.length,
        }
    }

    /// `ShapeText`: the shaped runs of the whole text and its total advance width.
    fn shape_text(&self, text: &str, font_size: f32) -> (Vec<ShapedRunResult>, f32) {
        let mut shaped_runs = Vec::new();
        let mut x_offset = 0.0f32;
        for run in self.segment_by_typeface(text) {
            let result = self.shape_run(&run, text, font_size, x_offset);
            x_offset += result.width;
            shaped_runs.push(result);
        }
        (shaped_runs, x_offset)
    }

    /// `BuildTextBlob`: one positioned run per shaped run, shifted down by `y_baseline`, each with a font whose
    /// settings are all explicit (no hinting, no subpixel positioning, linear metrics), so the rasterization does
    /// not depend on platform defaults. `None` without glyphs.
    fn build_text_blob(
        runs: &[ShapedRunResult],
        font_size: f32,
        y_baseline: f32,
        anti_alias: bool,
    ) -> Option<sk::TextBlob> {
        let mut builder = sk::TextBlobBuilder::new();
        let mut has_glyphs = false;
        for run in runs.iter().filter(|r| !r.glyph_ids.is_empty()) {
            has_glyphs = true;
            let mut font = sk::Font::from_typeface(run.entry.typeface().clone(), font_size);
            font.set_edging(if anti_alias { sk::font::Edging::AntiAlias } else { sk::font::Edging::Alias });
            font.set_hinting(sk::FontHinting::None);
            font.set_subpixel(false);
            font.set_embedded_bitmaps(false);
            font.set_linear_metrics(true);
            font.set_baseline_snap(false);
            font.set_force_auto_hinting(false);
            let (glyphs, positions) = builder.alloc_run_pos(&font, run.glyph_ids.len(), None);
            glyphs.copy_from_slice(&run.glyph_ids);
            for (target, source) in positions.iter_mut().zip(&run.positions) {
                *target = sk::Point::new(source.x, source.y + y_baseline);
            }
        }
        if has_glyphs { builder.make() } else { None }
    }

    /// `GetMainAscent`: the ascent of the main typeface at a size, from the font tables; the same quantity as
    /// `SkiaFont.Ascent`.
    fn main_ascent(&self, font_size: f32) -> f32 {
        self.main_entry.vertical_metrics().ascent * font_size
    }

    /// `DrawText`: shapes the text and draws it on the canvas with a paint; `origin` is the top-left corner of the
    /// text (the baseline is one ascent below it). The edging of the glyphs follows the anti-aliasing of the
    /// paint.
    pub fn draw_text(&self, canvas: &sk::Canvas, text: &str, origin: sk::Point, font_size: f32, paint: &sk::Paint) {
        if text.is_empty() {
            return;
        }
        let (runs, _) = self.shape_text(text, font_size);
        let ascent = self.main_ascent(font_size);
        if let Some(blob) = EnhancedTypeface::build_text_blob(&runs, font_size, ascent, paint.is_anti_alias()) {
            canvas.draw_text_blob(&blob, origin, paint);
        }
    }

    /// `GetTextPath`: the outlines of the shaped glyphs as a path; `origin` is the top-left corner of the text.
    /// The glyph paths come from fonts with the default settings, as in C#. Empty for an empty text.
    pub fn get_text_path(&self, text: &str, origin: sk::Point, font_size: f32) -> sk::Path {
        let mut result = sk::PathBuilder::new();
        if text.is_empty() {
            return result.detach();
        }
        let (runs, _) = self.shape_text(text, font_size);
        let ascent = self.main_ascent(font_size);
        for run in runs.iter().filter(|r| !r.glyph_ids.is_empty()) {
            let font = sk::Font::from_typeface(run.entry.typeface().clone(), font_size);
            for (glyph, position) in run.glyph_ids.iter().zip(&run.positions) {
                if let Some(glyph_path) = font.get_path(*glyph).filter(|p| !p.is_empty()) {
                    let offset = (origin.x + position.x, origin.y + position.y + ascent);
                    result.add_path_with_offset(&glyph_path, offset, None);
                }
            }
        }
        result.detach()
    }

    /// `MeasureTextAdvanceWidth`: the total advance width of the shaped text (0 for an empty text).
    pub fn measure_text_advance_width(&self, text: &str, font_size: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        self.shape_text(text, font_size).1
    }

    /// `MeasureTextBounds`: the union of the tight glyph bounds of the shaped text, relative to the baseline at
    /// y = 0 (negative top above the baseline); empty for an empty text.
    pub fn measure_text_bounds(&self, text: &str, font_size: f32) -> sk::Rect {
        let mut total: Option<sk::Rect> = None;
        if text.is_empty() {
            return sk::Rect::new_empty();
        }
        let (runs, _) = self.shape_text(text, font_size);
        for run in runs.iter().filter(|r| !r.glyph_ids.is_empty()) {
            let font = sk::Font::from_typeface(run.entry.typeface().clone(), font_size);
            let mut bounds = vec![sk::Rect::new_empty(); run.glyph_ids.len()];
            font.get_widths_bounds(&run.glyph_ids, None, Some(&mut bounds), None);
            for (gb, p) in bounds.iter().zip(&run.positions) {
                let positioned = sk::Rect::from_ltrb(p.x + gb.left, p.y + gb.top, p.x + gb.right, p.y + gb.bottom);
                total = Some(match total {
                    None => positioned,
                    Some(t) => union_rect(t, positioned),
                });
            }
        }
        total.unwrap_or_else(sk::Rect::new_empty)
    }

    /// `GetGlyphPositions`: every glyph of the shaped text with its source text, its position on the canvas (on the
    /// baseline, `origin` being the top-left corner of the text) and its typeface.
    pub fn get_glyph_positions(&self, text: &str, origin: sk::Point, font_size: f32) -> Vec<GlyphPosition> {
        if text.is_empty() {
            return Vec::new();
        }
        let (runs, _) = self.shape_text(text, font_size);
        let ascent = self.main_ascent(font_size);
        let mut result = Vec::new();
        for run in &runs {
            for i in 0..run.glyph_ids.len() {
                let cluster_start = run.clusters[i] as usize;
                let cluster_end = find_cluster_end(run, i, text);
                let glyph_text = if cluster_start < cluster_end {
                    text.get(cluster_start..cluster_end).unwrap_or_default().to_string()
                } else {
                    String::new()
                };
                result.push(GlyphPosition {
                    glyph_id: run.glyph_ids[i],
                    glyph_text,
                    position: sk::Point::new(origin.x + run.positions[i].x, origin.y + ascent + run.positions[i].y),
                    typeface: run.entry.typeface().clone(),
                });
            }
        }
        result
    }
}

/// `SKRect.Union`: the smallest rectangle containing both.
fn union_rect(a: sk::Rect, b: sk::Rect) -> sk::Rect {
    sk::Rect::from_ltrb(a.left.min(b.left), a.top.min(b.top), a.right.max(b.right), a.bottom.max(b.bottom))
}

/// `FindClusterEnd`: the end of the cluster of a glyph: the next different cluster value (at least one character
/// after the start, for right-to-left text), else the end of the run.
///
/// Adaptation: "one character" is one UTF-8 character (`currentCluster + 1` UTF-16 unit in C#).
fn find_cluster_end(run: &ShapedRunResult, glyph_index: usize, text: &str) -> usize {
    let current = run.clusters[glyph_index] as usize;
    if let Some(next) = run.clusters[glyph_index + 1..].iter().find(|&&c| c as usize != current) {
        let one_char = text.get(current..).and_then(|s| s.chars().next()).map_or(1, char::len_utf8);
        return (current + one_char).max(*next as usize);
    }
    (run.text_start + run.text_length).min(text.len())
}
