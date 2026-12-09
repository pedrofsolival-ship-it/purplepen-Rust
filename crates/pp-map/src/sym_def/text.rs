//! The text part of `SymDef.cs` (C# lines 2630 to 4358, batch 11b of phase 3, formerly batch 4b): the text
//! alignments, [`TextCoord`], [`TextCoordMapper`] and [`TextSymDef`] with its framing, underlining, paragraphs,
//! tabs, wrapping, character and word spacing, text along a path and the OCAD adjustments
//! (`GetOcadTopAdjustment`, `GetOcadFormattedHorizAdjustment`).
//!
//! The font metrics come from the text metrics of the map that contains the definition
//! ([`crate::symbol::MapContext::text_metrics`], `map.TextMetricsProvider` in C#), created on first use and
//! cached until `free_gdi_objects`, as in C#.
//!
//! Differences from the C# class (each is also documented where it happens):
//!
//! - **No metrics.** When the definition is not in a map, or the map gives no metrics (no provider, or the
//!   provider fails), the metrics are [`FallbackTextFaceMetrics`]: the em height of the font and zero for
//!   everything else (ascent, descent, cap height, widths). The C# code throws a `NullReferenceException` or the
//!   exception of the provider. The fallback is not cached, so that real metrics are used once they exist.
//! - **Text elements.** `StringInfo.GetNextTextElement` (extended grapheme clusters of UAX #29) is
//!   [`next_text_element`]: a character with the combining marks, variation selectors, emoji modifiers, joiners
//!   and regional indicator pairs that follow it, and CR LF. No Unicode segmentation library is available; the
//!   rules cover Latin, Greek, Cyrillic, combining diacritics and emoji sequences, which are what map text uses.
//! - **Columns.** A [`TextCoord`] column and the `indexInText` of a grapheme count UTF-16 code units, as the C#
//!   string indices; the text itself is kept as Rust strings.
//! - **Infinite loops.** The two loops of C# that never end with a zero step (repeating tab stops whose increment
//!   is zero or negative, framing pens of a font of size zero) stop: such a tab advances by 0, and the extra
//!   framing pens are not created.
//! - The pen of the underline font effect has a stable key per definition; C# uses a new `Underlining` object as
//!   key on every draw (so it creates a new pen each time).
//! - `LineTextVertOffset` with `BaselineLast` (an `ArgumentException` in C#) is an error of the drawing and a
//!   miss of the hit test.

use super::{
    CopyToMapContext, PointSymDef, SymDef, SymDefBase, SymDefHandle, color_value, lock, map_color, same_color,
};
use crate::render_options::RenderOptions;
use crate::sym_path::{SymPath, dotnet_max_f32};
use crate::symbol::MapRef;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{
    Matrix, PointF, RectangleF, SizeF, bounds_of_rotated_rectangle, distance_from_rectangle, move_distance,
};
use pp_graphics::graphics_target::{
    GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextFaceMetrics, TextMetrics,
};
use pp_graphics::graphics_util::{LineStyle, create_solid_pen};
use pp_graphics::sym_color::SymColor;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

/// The horizontal alignment of text symbols (`TextSymDefHorizAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextSymDefHorizAlignment {
    /// The default of the definition.
    #[default]
    Default,
    /// Left.
    Left,
    /// Right.
    Right,
    /// Centered.
    Center,
    /// Justified.
    Justified,
}

/// The vertical alignment of text symbols (`TextSymDefVertAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TextSymDefVertAlignment {
    /// The default of the definition.
    #[default]
    Default,
    /// At the top of the ascent line.
    TopAscent,
    /// Midpoint between ascent and baseline of the first line.
    Midpoint,
    /// At the baseline of the first line.
    Baseline,
    /// At the baseline of the last line.
    BaselineLast,
    /// Midpoint between the ascent of the top line and the baseline of the last line.
    MidpointAllLines,
    /// Baseline of the last line.
    Bottom,
}

/// A coordinate (line and column) in a text (`TextCoord`). The column counts UTF-16 code units, as C#.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TextCoord {
    /// The line, from 0 (`Line`).
    pub line: i32,
    /// The column, from 0 (`Col`).
    pub col: i32,
}

impl TextCoord {
    /// A coordinate (`new TextCoord(line, col)`).
    pub fn new(line: i32, col: i32) -> TextCoord {
        TextCoord { line, col }
    }
}

/// The mapping between the coordinates of a text and of the text after wrapping (`TextCoordMapper`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextCoordMapper {
    /// For each wrapped line, the unwrapped coordinate of its start (`unwrappedCoordOfWrappedLine`).
    unwrapped_coord_of_wrapped_line: Vec<TextCoord>,
}

impl TextCoordMapper {
    /// Adds the unwrapped coordinate of the start of the next wrapped line (`AddUnwrappedCoord`).
    pub fn add_unwrapped_coord(&mut self, unwrapped_text_coord: TextCoord) {
        self.unwrapped_coord_of_wrapped_line.push(unwrapped_text_coord);
    }

    /// Adds all the coordinates of another mapper with a line offset (`AddCoordMapper`).
    pub fn add_coord_mapper(&mut self, line_offset: i32, coord_mapper_to_add: &TextCoordMapper) {
        for c in &coord_mapper_to_add.unwrapped_coord_of_wrapped_line {
            self.add_unwrapped_coord(TextCoord::new(c.line + line_offset, c.col));
        }
    }

    /// The unwrapped coordinate of a wrapped one (`UnwrappedFromWrapped`); the texts are only checked in debug
    /// builds, as the C# `Debug.Assert`s.
    pub fn unwrapped_from_wrapped(&self, wrapped_text_coord: TextCoord) -> TextCoord {
        let start = usize::try_from(wrapped_text_coord.line)
            .ok()
            .and_then(|i| self.unwrapped_coord_of_wrapped_line.get(i))
            .copied()
            .unwrap_or_default();
        TextCoord::new(start.line, start.col + wrapped_text_coord.col)
    }

    /// The wrapped coordinate of an unwrapped one (`WrappedFromUnwrapped`): the last wrapped line that starts on
    /// the same unwrapped line at or before the column. The C# loop compares with the start of the same line
    /// where it means the next one, so it never stops early; this is its actual behaviour.
    pub fn wrapped_from_unwrapped(&self, unwrapped_text_coord: TextCoord) -> TextCoord {
        let (mut wrapped_line, mut wrapped_col) = (0, 0);
        for (i, start) in self.unwrapped_coord_of_wrapped_line.iter().enumerate() {
            if start.line == unwrapped_text_coord.line && start.col <= unwrapped_text_coord.col {
                wrapped_line = i as i32;
                wrapped_col = unwrapped_text_coord.col - start.col;
            }
        }
        TextCoord::new(wrapped_line, wrapped_col)
    }
}

/// The kind of symbol a text definition is meant for (`TextSymDef.PreferredSymbolKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PreferredSymbolKind {
    /// Normal text.
    #[default]
    NormalText,
    /// Text along a line.
    LineText,
    /// None.
    None,
}

/// The kind of framing of a text (`TextSymDef.FramingStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FramingStyle {
    /// No framing.
    #[default]
    None,
    /// A line around the letters.
    Line,
    /// A shadow.
    Shadow,
    /// A rectangle.
    Rectangle,
}

/// The framing of a text (`TextSymDef.Framing`).
#[derive(Debug, Clone, Default)]
pub struct Framing {
    /// The style (`framingStyle`).
    pub framing_style: FramingStyle,
    /// The color (`framingColor`).
    pub framing_color: Option<Arc<SymColor>>,
    /// The width of the line framing (`lineWidth`).
    pub line_width: f32,
    /// The style of the line framing (`lineStyle`).
    pub line_style: LineStyle,
    /// The horizontal offset of the shadow (`shadowX`).
    pub shadow_x: f32,
    /// The vertical offset of the shadow (`shadowY`).
    pub shadow_y: f32,
    /// The left border of the rectangle (`rectBorderLeft`).
    pub rect_border_left: f32,
    /// The top border of the rectangle (`rectBorderTop`).
    pub rect_border_top: f32,
    /// The right border of the rectangle (`rectBorderRight`).
    pub rect_border_right: f32,
    /// The bottom border of the rectangle (`rectBorderBottom`).
    pub rect_border_bottom: f32,
}

/// The underlining of a text (`TextSymDef.Underlining`).
#[derive(Debug, Clone, Default)]
pub struct Underlining {
    /// Whether the text is underlined (`underlineOn`).
    pub underline_on: bool,
    /// The color of the line (`underlineColor`).
    pub underline_color: Option<Arc<SymColor>>,
    /// The width of the line (`underlineWidth`).
    pub underline_width: f32,
    /// The distance from the baseline (`underlineDistance`).
    pub underline_distance: f32,
}

/// The font parameters of a text definition (the arguments of `TextSymDef.SetFont`).
#[derive(Debug, Clone, Default)]
pub struct TextFont {
    /// The font name (`fontName`).
    pub font_name: String,
    /// The font size, in mm (`emHeight`).
    pub font_size: f32,
    /// Bold, italic and underline (`effects`).
    pub effects: TextEffects,
    /// The font color (`fontColor`).
    pub font_color: Option<Arc<SymColor>>,
    /// The distance between lines, in mm (`lineSpacing`).
    pub line_spacing: f32,
    /// The extra distance between paragraphs, in mm (`paraSpacing`).
    pub para_spacing: f32,
    /// The indent of the first line, in mm (`firstIndent`).
    pub first_indent: f32,
    /// The indent of the other lines, in mm (`restIndent`).
    pub rest_indent: f32,
    /// The tab stops, in mm (`tabs`).
    pub tabs: Option<Vec<f32>>,
    /// The extra spacing between characters, as a fraction of the space width (`charSpacing`).
    pub char_spacing: f32,
    /// The spacing between words, as a fraction of the space width (`wordSpacing`).
    pub word_spacing: f32,
    /// The default horizontal alignment (`defaultHorizAlign`).
    pub font_alignment: TextSymDefHorizAlignment,
    /// The default vertical alignment (`defaultVertAlign`).
    pub vert_alignment: TextSymDefVertAlignment,
}

/// The text that marks the boundary of two paragraphs in wrapped text (`ParagraphMark`, U+2029).
pub const PARAGRAPH_MARK: &str = "\u{2029}";

/// Width of the line of the underline font effect, as a fraction of the em height (`fontEffectUnderlineWidth`).
const FONT_EFFECT_UNDERLINE_WIDTH: f32 = 0.05;
/// Distance of the underline font effect from the baseline, as a fraction of the em height
/// (`fontEffectUnderlineDistance`).
const FONT_EFFECT_UNDERLINE_DISTANCE: f32 = 0.02;

/// The text `[" "]` used for the vertical offsets of the OCAD adjustments (`emptyText`).
fn empty_text() -> [String; 1] {
    [" ".to_string()]
}

/// The metrics used when the map gives none (see the module documentation): the em height of the font and zero
/// for every other measure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackTextFaceMetrics {
    /// The em height.
    pub em_height: f32,
}

impl TextFaceMetrics for FallbackTextFaceMetrics {
    fn em_height(&self) -> f32 {
        self.em_height
    }
    fn ascent(&self) -> f32 {
        0.0
    }
    fn descent(&self) -> f32 {
        0.0
    }
    fn cap_height(&self) -> f32 {
        0.0
    }
    fn space_width(&self) -> f32 {
        0.0
    }
    fn recommended_line_spacing(&self) -> f32 {
        self.em_height
    }
    fn get_text_width(&self, _text: &str) -> f32 {
        0.0
    }
    fn get_text_size(&self, _text: &str) -> SizeF {
        SizeF::new(0.0, 0.0)
    }
    fn get_tight_bounding_box(&self, start_point: PointF, _text: &str) -> RectangleF {
        RectangleF::new(start_point.x, start_point.y, 0.0, 0.0)
    }
}

/// The metrics of a font from the text metrics of a map (`map.TextMetricsProvider.GetTextFaceMetrics`), `None`
/// when there is no map, no provider, or the provider fails.
pub(crate) fn map_face_metrics(
    map: Option<&MapRef>,
    family: &str,
    em_height: f32,
    effects: TextEffects,
) -> Option<Box<dyn TextFaceMetrics>> {
    let provider = map?.text_metrics()?;
    provider.get_text_face_metrics(family, em_height, effects).ok()
}

/// [`map_face_metrics`] or, when there are none, [`FallbackTextFaceMetrics`].
pub(crate) fn map_face_metrics_or_fallback(
    map: Option<&MapRef>,
    family: &str,
    em_height: f32,
    effects: TextEffects,
) -> Box<dyn TextFaceMetrics> {
    map_face_metrics(map, family, em_height, effects).unwrap_or_else(|| Box::new(FallbackTextFaceMetrics { em_height }))
}

// ---- Strings: UTF-16 lengths, text segments and text elements ----

/// The length of a string in UTF-16 code units (`string.Length`).
pub fn utf16_len(s: &str) -> i32 {
    s.encode_utf16().count() as i32
}

/// Whether a character extends the text element before it (combining marks, joiners, variation selectors,
/// emoji modifiers and tags).
fn is_extending(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF | 0x05C1..=0x05C2 | 0x05C4..=0x05C5 | 0x05C7
        | 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED | 0x0900..=0x0903 | 0x093A..=0x094F | 0x0951..=0x0957 | 0x0962..=0x0963
        | 0x0981..=0x0983 | 0x09BC..=0x09D7 | 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x1AB0..=0x1AFF
        | 0x1DC0..=0x1DFF | 0x200C..=0x200D | 0x20D0..=0x20FF | 0x302A..=0x302F | 0x3099..=0x309A
        | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F | 0x1F3FB..=0x1F3FF | 0xE0020..=0xE007F | 0xE0100..=0xE01EF)
}

/// Whether a character is a regional indicator (pairs of them are flags).
fn is_regional_indicator(c: char) -> bool {
    matches!(c as u32, 0x1F1E6..=0x1F1FF)
}

/// The first text element of a string, `""` for an empty string (`GetNextTextElement` of `TextSymDef`, over
/// `StringInfo.GetNextTextElement`; see the module documentation for the rules).
pub fn next_text_element(s: &str) -> &str {
    let mut chars = s.char_indices().peekable();
    let Some((_, first)) = chars.next() else { return "" };
    let mut end = first.len_utf8();
    if first == '\r' {
        if s[end..].starts_with('\n') {
            end += 1;
        }
        return &s[..end];
    }
    if first == '\n' {
        return &s[..end];
    }
    let mut previous = first;
    let mut regional_pair_done = false;
    while let Some(&(i, c)) = chars.peek() {
        let joins = previous == '\u{200D}';
        let regional = is_regional_indicator(previous) && is_regional_indicator(c) && !regional_pair_done;
        if is_extending(c) || joins || regional {
            if regional {
                regional_pair_done = true;
            }
            end = i + c.len_utf8();
            previous = c;
            chars.next();
        } else {
            break;
        }
    }
    &s[..end]
}

/// The text elements of a string with their UTF-16 index (`StringInfo.GetTextElementEnumerator`).
pub(crate) fn text_elements(s: &str) -> Vec<(i32, &str)> {
    let mut result = Vec::new();
    let (mut rest, mut index) = (s, 0i32);
    while !rest.is_empty() {
        let element = next_text_element(rest);
        result.push((index, element));
        index += utf16_len(element);
        rest = &rest[element.len()..];
    }
    result
}

/// The next text segment: a space, a tab, or the word up to the next space or tab; `None` for an empty text
/// (`GetNextTextSegment`).
pub fn get_next_text_segment(text: &str) -> Option<&str> {
    if text.is_empty() {
        return None;
    }
    if text.starts_with(' ') {
        return Some(" ");
    }
    if text.starts_with('\t') {
        return Some("\t");
    }
    let end = text.find([' ', '\t']).unwrap_or(text.len());
    Some(&text[..end])
}

// ---- Wrapping ----

/// What wrapping text needs (`TextSymDef.WrapTextProperties`).
#[derive(Clone, Copy)]
pub struct WrapTextProperties<'a> {
    /// The metrics of the font (`TextFaceMetrics`).
    pub text_face_metrics: &'a dyn TextFaceMetrics,
    /// The tab stops (`Tabs`).
    pub tabs: Option<&'a [f32]>,
    /// The extra spacing between characters (`CharSpacing`).
    pub char_spacing: f32,
    /// The spacing between words (`WordSpacing`).
    pub word_spacing: f32,
    /// The horizontal alignment (`FontAlign`).
    pub font_align: TextSymDefHorizAlignment,
    /// The indent of the first line (`FirstIndent`).
    pub first_indent: f32,
    /// The indent of the other lines (`RestIndent`).
    pub rest_indent: f32,
    /// Whether line breaks become paragraph marks (`AddParagraphMarks`).
    pub add_paragraph_marks: bool,
}

/// Text broken into lines (the results of `BreakLines` and `BreakUnwrappedLines`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WrappedText {
    /// The lines, with [`PARAGRAPH_MARK`] lines between paragraphs when asked.
    pub lines: Vec<String>,
    /// The width of each line (`lineWidths`).
    pub line_widths: Vec<f32>,
    /// The mapping between the coordinates of the text and of the lines (`coordMapper`).
    pub coord_mapper: TextCoordMapper,
    /// Whether at least one paragraph was wrapped (`didWrapAtLeastOneLine`).
    pub did_wrap_at_least_one_line: bool,
}

/// The width of a single line of text (the static `MeasureStringWidth`).
fn measure_string_width(props: &WrapTextProperties<'_>, text: &str) -> f32 {
    props.text_face_metrics.get_text_width(text)
}

/// The width of a text segment: tabs, spaces between characters and space widths (the static
/// `WidthOfTextSegment`). Repeating tab stops with an increment of zero or less advance by 0 (C# loops for ever).
pub fn width_of_text_segment(props: &WrapTextProperties<'_>, text: &str, width_so_far: f32) -> f32 {
    if text == " " {
        props.text_face_metrics.space_width() * props.word_spacing
    } else if text == "\t" {
        let Some(tabs) = props.tabs.filter(|t| !t.is_empty()) else { return 0.0 };
        // Find the first tab stop beyond the current location.
        if let Some(stop) = tabs.iter().find(|&&t| t > width_so_far) {
            return stop - width_so_far;
        }
        // Find repeating tabs and the first tab stop beyond the current location.
        let n = tabs.len();
        let (mut tab_stop, tab_inc) = if n > 2 && tabs[n - 1] > tabs[n - 2] {
            (tabs[n - 1], tabs[n - 1] - tabs[n - 2])
        } else {
            (tabs[n - 1], tabs[n - 1])
        };
        if tab_inc.is_nan() || tab_inc <= 0.0 {
            return 0.0;
        }
        loop {
            if tab_stop > width_so_far {
                return tab_stop - width_so_far;
            }
            tab_stop += tab_inc;
        }
    } else if props.char_spacing > 0.0 {
        let mut width = 0.0f32;
        for (_, element) in text_elements(text) {
            width +=
                measure_string_width(props, element) + (props.char_spacing * props.text_face_metrics.space_width());
        }
        width
    } else {
        measure_string_width(props, text)
    }
}

/// The width of one line, not limited by wrapping (the static `LineWidth`).
pub fn line_width(props: &WrapTextProperties<'_>, text: &str) -> f32 {
    let mut rest = text;
    let mut width = 0.0f32;
    while let Some(segment) = get_next_text_segment(rest) {
        width += width_of_text_segment(props, segment, width);
        rest = &rest[segment.len()..];
    }
    width
}

/// Breaks unwrapped text into paragraphs: a paragraph mark between lines when asked (the static
/// `BreakUnwrappedLines`).
pub fn break_unwrapped_lines(props: &WrapTextProperties<'_>, text: &[String]) -> WrappedText {
    let mut result = WrappedText::default();
    if text.is_empty() {
        return result;
    }
    for (i, line) in text.iter().enumerate() {
        result.lines.push(line.clone());
        result.line_widths.push(self::line_width(props, line));
        result.coord_mapper.add_unwrapped_coord(TextCoord::new(i as i32, 0));
        if props.add_paragraph_marks && i != text.len() - 1 {
            result.lines.push(PARAGRAPH_MARK.to_string());
            result.line_widths.push(0.0);
            // Paragraph marks don't correspond to any unwrapped text.
            result.coord_mapper.add_unwrapped_coord(TextCoord::new(-1, -1));
        }
    }
    result
}

/// Breaks text into lines of at most `width`; an existing line break becomes a paragraph mark when asked (the
/// static `BreakLines`).
pub fn break_lines(props: &WrapTextProperties<'_>, text: &[String], width: f32) -> WrappedText {
    let mut result = WrappedText::default();
    let (width_first_line, width_remaining_lines) =
        if matches!(props.font_align, TextSymDefHorizAlignment::Left | TextSymDefHorizAlignment::Justified) {
            (dotnet_max_f32(0.0, width - props.first_indent), dotnet_max_f32(0.0, width - props.rest_indent))
        } else {
            // Indents are only used for left-aligned and justified text.
            (width, width)
        };
    for (i, paragraph) in text.iter().enumerate() {
        let (n_lines, mapper) = wrap_paragraph(
            props,
            paragraph,
            width_first_line,
            width_remaining_lines,
            &mut result.lines,
            &mut result.line_widths,
        );
        if n_lines > 1 {
            result.did_wrap_at_least_one_line = true;
        }
        result.coord_mapper.add_coord_mapper(i as i32, &mapper);
        if i < text.len() - 1 && props.add_paragraph_marks {
            result.lines.push(PARAGRAPH_MARK.to_string());
            result.line_widths.push(0.0);
            result.coord_mapper.add_unwrapped_coord(TextCoord::new(-1, -1));
        }
    }
    result
}

/// Splits a paragraph into lines of the widths and adds them; returns the number of lines and the mapping
/// (`WrapParagraph`).
fn wrap_paragraph(
    props: &WrapTextProperties<'_>,
    text: &str,
    width_first_line: f32,
    width_remaining_lines: f32,
    line_list: &mut Vec<String>,
    width_list: &mut Vec<f32>,
) -> (i32, TextCoordMapper) {
    let mut mapper = TextCoordMapper::default();
    let mut unwrapped_col = 0;
    let mut lines = 0;
    let mut remaining = Some(text);
    let mut first = true;
    while let Some(rest) = remaining {
        let length_before_wrap = utf16_len(rest);
        let (line, width, after) =
            wrap_one_line(props, rest, if first { width_first_line } else { width_remaining_lines });
        line_list.push(line);
        width_list.push(width);
        first = false;
        mapper.add_unwrapped_coord(TextCoord::new(0, unwrapped_col));
        unwrapped_col += length_before_wrap - after.map_or(0, utf16_len);
        lines += 1;
        remaining = after;
    }
    (lines, mapper)
}

/// The part of a line that fits in a width, its width, and the rest (`None` when nothing is left)
/// (`WrapOneLine`).
fn wrap_one_line<'a>(props: &WrapTextProperties<'_>, line: &'a str, line_width: f32) -> (String, f32, Option<&'a str>) {
    let mut line_so_far = String::new();
    let mut rest = line;
    let mut width_used = 0.0f32;
    let mut use_single_letters = false;
    while !rest.is_empty() {
        let next_segment =
            if use_single_letters { next_text_element(rest) } else { get_next_text_segment(rest).unwrap_or("") };
        if next_segment.is_empty() {
            break;
        }
        // See if this segment will fit on the line.
        let segment_width = width_of_text_segment(props, next_segment, width_used);
        if segment_width + width_used > line_width {
            // The segment won't fit. If no segment is placed yet, try placing single letters.
            if width_used == 0.0 {
                if !use_single_letters {
                    use_single_letters = true;
                    continue;
                }
            } else {
                break;
            }
        }
        line_so_far.push_str(next_segment);
        rest = &rest[next_segment.len()..];
        width_used += segment_width;
    }
    // If we're wrapping, the new line replaces spaces.
    if !rest.is_empty() {
        while line_so_far.ends_with(' ') {
            line_so_far.pop();
            width_used -= width_of_text_segment(props, " ", width_used);
        }
        rest = rest.trim_start_matches(' ');
    }
    (line_so_far, width_used, (!rest.is_empty()).then_some(rest))
}

// ---- The definition ----

/// Where the insertion point of a text is: three points on the insertion line (`InsertionPointLocation`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InsertionPointLocation {
    /// On the baseline (`Baseline`).
    pub baseline: PointF,
    /// At the top of the ascent (`Ascent`).
    pub ascent: PointF,
    /// At the bottom of the descent (`Descent`).
    pub descent: PointF,
}

/// A block of wrapped text placed on the map: the arguments of `Draw`, `HitTest`, `FindInsertionPoint`,
/// `CalcBounds` and `GetHighlightPath` of `TextSymDef`.
#[derive(Debug, Clone, Copy)]
pub struct TextBlock<'a> {
    /// The wrapped lines, with paragraph marks.
    pub text: &'a [String],
    /// The width of each line.
    pub line_widths: &'a [f32],
    /// The location (anchor) of the text.
    pub location: PointF,
    /// The angle in degrees.
    pub angle: f32,
    /// The width of formatted text, 0 for unformatted text.
    pub full_width: f32,
    /// The horizontal alignment of the object.
    pub horiz_alignment: TextSymDefHorizAlignment,
    /// The vertical alignment of the object.
    pub vert_alignment: TextSymDefVertAlignment,
}

/// Where one grapheme of line text goes (`GraphemePlacement`).
#[derive(Debug, Clone, PartialEq)]
struct GraphemePlacement {
    /// The grapheme to draw.
    grapheme: String,
    /// Its index in the text, in UTF-16 code units.
    index_in_text: i32,
    /// Its width.
    width: f32,
    /// Where it starts.
    point_start: PointF,
    /// Its angle.
    angle: f32,
}

/// The cached metrics of a definition, with a `Debug` that shows only whether they exist.
#[derive(Default)]
struct MetricsCache(RwLock<Option<Arc<dyn TextFaceMetrics>>>);

impl fmt::Debug for MetricsCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let created = self.0.read().unwrap_or_else(PoisonError::into_inner).is_some();
        f.debug_struct("MetricsCache").field("created", &created).finish()
    }
}

/// A text symbol definition (`TextSymDef`).
#[derive(Debug)]
pub struct TextSymDef {
    /// The common data.
    base: SymDefBase,
    /// The preferred kind of symbol (`preferredSymbolKind`).
    preferred_kind: PreferredSymbolKind,
    /// The point definition drawn at the center of the text, if any (`centerPointSymdef`).
    center_point_symdef: Option<Arc<PointSymDef>>,
    /// The font parameters (`SetFont`).
    font: TextFont,
    /// The framing (`framing`).
    framing: Framing,
    /// The underlining (`underline`).
    underline: Underlining,
    /// The key of the font on a target (`font`).
    font_key: GraphicsKey,
    /// The keys of the framing pens (`framingPens`).
    framing_pens: Mutex<Vec<GraphicsKey>>,
    /// The key of the pen of the underlining (the `Underlining` object as key).
    underline_pen: GraphicsKey,
    /// The key of the pen of the underline font effect.
    effect_underline_pen: GraphicsKey,
    /// The metrics of the font, created on first use (`textFaceMetrics`).
    metrics: MetricsCache,
}

impl TextSymDef {
    /// A text definition with no font yet (`new TextSymDef(name, symbolId, preferredSymbolKind,
    /// centerPointSymdef)`).
    pub fn new(
        name: &str,
        symbol_id: &str,
        preferred_kind: PreferredSymbolKind,
        center_point_symdef: Option<Arc<PointSymDef>>,
    ) -> TextSymDef {
        TextSymDef {
            base: SymDefBase::new(name, symbol_id),
            preferred_kind,
            center_point_symdef,
            font: TextFont { effects: TextEffects::REGULAR, ..TextFont::default() },
            framing: Framing::default(),
            underline: Underlining::default(),
            font_key: GraphicsKey::new(),
            framing_pens: Mutex::new(Vec::new()),
            underline_pen: GraphicsKey::new(),
            effect_underline_pen: GraphicsKey::new(),
            metrics: MetricsCache::default(),
        }
    }

    /// Sets the font parameters (`SetFont`); an error once in a map.
    pub fn set_font(&mut self, font: TextFont) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.font = font;
        Ok(())
    }

    /// Sets one repeating tab stop of the width of a text in the font (`SetRepeatingTabs`); an error once in a
    /// map. The metrics are those of `text_metrics` (`map.TextMetricsProvider`); when it fails, the tab stops
    /// are left unchanged (C# throws).
    pub fn set_repeating_tabs(
        &mut self,
        text_metrics: &dyn TextMetrics,
        tab_text_width: &str,
    ) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        if let Ok(metrics) =
            text_metrics.get_text_face_metrics(&self.font.font_name, self.font.font_size, self.font.effects)
        {
            self.font.tabs = Some(vec![metrics.get_text_width(tab_text_width)]);
        }
        Ok(())
    }

    /// Sets the framing (`SetFraming`); an error once in a map.
    pub fn set_framing(&mut self, framing: Framing) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.framing = framing;
        Ok(())
    }

    /// Sets the underlining (`SetUnderline`); an error once in a map.
    pub fn set_underline(&mut self, underline: Underlining) -> Result<(), MapUsageException> {
        self.base.check_modifiable()?;
        self.underline = underline;
        Ok(())
    }

    /// The preferred kind of symbol (`SymbolKind`).
    pub fn preferred_kind(&self) -> PreferredSymbolKind {
        self.preferred_kind
    }

    /// The point definition drawn at the center (`CenterPointSymdef`).
    pub fn center_point_symdef(&self) -> Option<&Arc<PointSymDef>> {
        self.center_point_symdef.as_ref()
    }

    /// The font parameters.
    pub fn font(&self) -> &TextFont {
        &self.font
    }

    /// The font name (`FontName`).
    pub fn font_name(&self) -> &str {
        &self.font.font_name
    }

    /// The text effects (`TextEffects`).
    pub fn text_effects(&self) -> TextEffects {
        self.font.effects
    }

    /// The font color (`FontColor`).
    pub fn font_color(&self) -> Option<&Arc<SymColor>> {
        self.font.font_color.as_ref()
    }

    /// The default horizontal alignment (`FontAlignment`).
    pub fn font_alignment(&self) -> TextSymDefHorizAlignment {
        self.font.font_alignment
    }

    /// The default vertical alignment (`VertAlignment`).
    pub fn vert_alignment(&self) -> TextSymDefVertAlignment {
        self.font.vert_alignment
    }

    /// The line spacing (`LineSpacing`).
    pub fn line_spacing(&self) -> f32 {
        self.font.line_spacing
    }

    /// The paragraph spacing (`ParaSpacing`).
    pub fn para_spacing(&self) -> f32 {
        self.font.para_spacing
    }

    /// The indent of the first line (`FirstIndent`).
    pub fn first_indent(&self) -> f32 {
        self.font.first_indent
    }

    /// The indent of the other lines (`RestIndent`).
    pub fn rest_indent(&self) -> f32 {
        self.font.rest_indent
    }

    /// The character spacing (`CharSpacing`).
    pub fn char_spacing(&self) -> f32 {
        self.font.char_spacing
    }

    /// The word spacing (`WordSpacing`).
    pub fn word_spacing(&self) -> f32 {
        self.font.word_spacing
    }

    /// The font size (`FontEmHeight`).
    pub fn font_em_height(&self) -> f32 {
        self.font.font_size
    }

    /// The tab stops (`Tabs`).
    pub fn tabs(&self) -> Option<&[f32]> {
        self.font.tabs.as_deref()
    }

    /// The framing (`FramingInfo`).
    pub fn framing(&self) -> &Framing {
        &self.framing
    }

    /// The underlining (`Underline`).
    pub fn underline(&self) -> &Underlining {
        &self.underline
    }

    /// The metrics of the font, created on first use (`CreateFontMetrics`); see the module documentation for the
    /// fallback.
    pub fn text_face_metrics(&self) -> Arc<dyn TextFaceMetrics> {
        if let Some(m) = self.metrics.0.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
            return Arc::clone(m);
        }
        let mut cache = self.metrics.0.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(m) = cache.as_ref() {
            return Arc::clone(m);
        }
        let map = self.base.containing_map();
        match map_face_metrics(map.as_ref(), &self.font.font_name, self.font.font_size, self.font.effects) {
            Some(metrics) => {
                let metrics: Arc<dyn TextFaceMetrics> = Arc::from(metrics);
                *cache = Some(Arc::clone(&metrics));
                metrics
            }
            None => Arc::new(FallbackTextFaceMetrics { em_height: self.font.font_size }),
        }
    }

    /// The ascent of the font (`FontAscent`).
    pub fn font_ascent(&self) -> f32 {
        self.text_face_metrics().ascent()
    }

    /// The height of the "W" character (`WHeight`).
    pub fn w_height(&self) -> f32 {
        self.text_face_metrics().cap_height()
    }

    /// The descent of the font (`FontDescent`).
    pub fn font_descent(&self) -> f32 {
        self.text_face_metrics().descent()
    }

    /// The horizontal alignment to use, from the object and the definition; never `Default`
    /// (`GetHorizAlignment`).
    pub fn get_horiz_alignment(&self, object_horiz_alignment: TextSymDefHorizAlignment) -> TextSymDefHorizAlignment {
        let mut align = object_horiz_alignment;
        if align == TextSymDefHorizAlignment::Default {
            align = self.font.font_alignment;
        }
        if align == TextSymDefHorizAlignment::Default {
            align = TextSymDefHorizAlignment::Left;
        }
        align
    }

    /// The vertical alignment to use, from the object and the definition; never `Default` (`GetVertAlignment`).
    pub fn get_vert_alignment(&self, object_vert_alignment: TextSymDefVertAlignment) -> TextSymDefVertAlignment {
        let mut align = object_vert_alignment;
        if align == TextSymDefVertAlignment::Default {
            align = self.font.vert_alignment;
        }
        if align == TextSymDefVertAlignment::Default {
            align = TextSymDefVertAlignment::TopAscent;
        }
        align
    }

    /// The offset from the top of the ascent of a vertical alignment (`VertOffset`).
    pub fn vert_offset(&self, vert_alignment: TextSymDefVertAlignment, text: &[String]) -> f32 {
        let m = self.text_face_metrics();
        match self.get_vert_alignment(vert_alignment) {
            TextSymDefVertAlignment::Baseline => m.ascent(),
            TextSymDefVertAlignment::Bottom => m.ascent() + m.descent(),
            TextSymDefVertAlignment::Midpoint => m.ascent() / 2.0,
            TextSymDefVertAlignment::MidpointAllLines => (self.text_height(text) - m.descent()) / 2.0,
            TextSymDefVertAlignment::BaselineLast => self.text_height(text) - m.descent(),
            TextSymDefVertAlignment::TopAscent | TextSymDefVertAlignment::Default => 0.0,
        }
    }

    /// The offset from the top of the ascent of a vertical alignment for line text (`LineTextVertOffset`); an
    /// error for `BaselineLast` (an `ArgumentException` in C#).
    pub fn line_text_vert_offset(&self, vert_alignment: TextSymDefVertAlignment) -> GraphicsResult<f32> {
        let m = self.text_face_metrics();
        match self.get_vert_alignment(vert_alignment) {
            TextSymDefVertAlignment::TopAscent | TextSymDefVertAlignment::Default => Ok(m.ascent() - m.cap_height()),
            TextSymDefVertAlignment::Baseline => Ok(m.ascent()),
            TextSymDefVertAlignment::Bottom => Ok(m.ascent() + m.descent()),
            TextSymDefVertAlignment::Midpoint | TextSymDefVertAlignment::MidpointAllLines => {
                Ok(m.ascent() - m.cap_height() / 2.0)
            }
            TextSymDefVertAlignment::BaselineLast => {
                Err(GraphicsError::InvalidOperation("Bad vertical alignment".to_string()))
            }
        }
    }

    /// The wrapping properties of the definition (`GetWrapProperties`), over metrics that the caller holds.
    pub fn wrap_properties<'a>(
        &'a self,
        metrics: &'a dyn TextFaceMetrics,
        object_horiz_alignment: TextSymDefHorizAlignment,
    ) -> WrapTextProperties<'a> {
        WrapTextProperties {
            text_face_metrics: metrics,
            tabs: self.font.tabs.as_deref(),
            char_spacing: self.font.char_spacing,
            word_spacing: self.font.word_spacing,
            font_align: self.get_horiz_alignment(object_horiz_alignment),
            first_indent: self.font.first_indent,
            rest_indent: self.font.rest_indent,
            add_paragraph_marks: true,
        }
    }

    /// Breaks unwrapped text into paragraphs (`BreakUnwrappedLines`).
    pub fn break_unwrapped_lines(
        &self,
        text: &[String],
        object_horiz_alignment: TextSymDefHorizAlignment,
    ) -> WrappedText {
        let metrics = self.text_face_metrics();
        break_unwrapped_lines(&self.wrap_properties(metrics.as_ref(), object_horiz_alignment), text)
    }

    /// Breaks text into lines of a width (`BreakLines`).
    pub fn break_lines(
        &self,
        text: &[String],
        width: f32,
        object_horiz_alignment: TextSymDefHorizAlignment,
    ) -> WrappedText {
        let metrics = self.text_face_metrics();
        break_lines(&self.wrap_properties(metrics.as_ref(), object_horiz_alignment), text, width)
    }

    /// The width of a text segment for an alignment (`WidthOfTextSegment`).
    fn segment_width(
        &self,
        metrics: &dyn TextFaceMetrics,
        text: &str,
        width_so_far: f32,
        align: TextSymDefHorizAlignment,
    ) -> f32 {
        width_of_text_segment(&self.wrap_properties(metrics, align), text, width_so_far)
    }

    /// The height of a text (`TextHeight`).
    pub fn text_height(&self, text: &[String]) -> f32 {
        let new_para_count = text.iter().filter(|l| l.as_str() == PARAGRAPH_MARK).count() as i32;
        let line_count = text.len() as i32 - new_para_count;
        let m = self.text_face_metrics();
        m.ascent()
            + m.descent()
            + ((line_count - 1) as f32 * self.font.line_spacing)
            + (new_para_count as f32 * self.font.para_spacing)
    }

    /// The full width of a text: the given width, or for unformatted text the widest line plus the first indent
    /// when left aligned or justified (`CalcFullWidth`).
    fn calc_full_width(&self, line_widths: &[f32], full_width: f32, align: TextSymDefHorizAlignment) -> f32 {
        let align = self.get_horiz_alignment(align);
        let mut full_width = full_width;
        if full_width == 0.0 {
            for &w in line_widths {
                if w > full_width {
                    full_width = w;
                }
            }
            if matches!(align, TextSymDefHorizAlignment::Justified | TextSymDefHorizAlignment::Left) {
                full_width += self.font.first_indent;
            }
        }
        full_width
    }

    /// The additional width of the spaces of a justified line (`JustifyText`).
    fn justify_text(text: &str, text_width: f32, full_width: f32) -> f32 {
        let space_count = text.chars().filter(|&c| c == ' ').count();
        if space_count > 0 { (full_width - text_width) / space_count as f32 } else { 0.0 }
    }

    /// The matrix from the text coordinates (y down, origin at the location) to the map (the start of `Draw`).
    fn text_matrix(location: PointF, angle: f32) -> Matrix {
        let mut matrix = Matrix::new();
        matrix.translate(location.x, location.y);
        matrix.scale(1.0, -1.0);
        if angle != 0.0 {
            matrix.rotate_at(-angle, PointF::new(0.0, 0.0));
        }
        matrix
    }

    /// Creates the font and the framing pens that are not on the target yet (`CreateObjects`).
    fn create_objects(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        if !g.has_font(self.font_key)? {
            // Underlining is drawn otherwise.
            let effects = TextEffects(self.font.effects.0 & !TextEffects::UNDERLINE.0);
            g.create_font(self.font_key, &self.font.font_name, self.font.font_size, effects)?;
        }
        if self.framing.framing_style == FramingStyle::Line
            && let Some(framing_color) = &self.framing.framing_color
        {
            // Several pens avoid artifacts with overlapping parts. A step of 0 (font size 0) makes no extra pens,
            // where C# loops for ever.
            let value = color_value(framing_color)?;
            let step = self.font.font_size * 0.33;
            let mut widths = Vec::new();
            if step > 0.0 {
                let mut width = step;
                while width < self.framing.line_width * 2.0 {
                    widths.push((width, LineStyle::Beveled));
                    width += step;
                }
            }
            widths.push((self.framing.line_width * 2.0, self.framing.line_style));
            let pens: Vec<GraphicsKey> = {
                let mut pens = lock(&self.framing_pens);
                while pens.len() < widths.len() {
                    pens.push(GraphicsKey::new());
                }
                pens[..widths.len()].to_vec()
            };
            for (pen, (width, style)) in pens.into_iter().zip(widths) {
                if !g.has_pen(pen)? {
                    create_solid_pen(g, pen, value, width, style)?;
                }
            }
        }
        Ok(())
    }

    /// Draws a string with the shadow or line framing, when the color is theirs (`DrawStringWithEffects`).
    fn draw_string_with_effects(
        &self,
        g: &mut dyn GraphicsTarget,
        color: &Arc<SymColor>,
        text: &str,
        pt: PointF,
    ) -> GraphicsResult<()> {
        if let Some(font_color) = &self.font.font_color
            && Arc::ptr_eq(font_color, color)
        {
            let brush = font_color.get_brush_key(g)?;
            g.draw_text(text, self.font_key, brush, pt)?;
        }
        if self.framing.framing_style != FramingStyle::None
            && let Some(framing_color) = &self.framing.framing_color
            && Arc::ptr_eq(framing_color, color)
        {
            if self.framing.framing_style == FramingStyle::Line {
                let brush = framing_color.get_brush_key(g)?;
                g.draw_text(text, self.font_key, brush, pt)?;
                let pens = lock(&self.framing_pens).clone();
                for pen in pens {
                    g.draw_text_outline(text, self.font_key, pen, pt)?;
                }
            } else if self.framing.framing_style == FramingStyle::Shadow {
                let brush = framing_color.get_brush_key(g)?;
                let shadow = PointF::new(pt.x + self.framing.shadow_x, pt.y - self.framing.shadow_y);
                g.draw_text(text, self.font_key, brush, shadow)?;
            }
        }
        Ok(())
    }

    /// The rectangle of a text, for the framing (`CalcTextRectangle`).
    fn calc_text_rectangle(
        &self,
        line_widths: &[f32],
        full_width: f32,
        top_of_text: f32,
        bottom_of_text: f32,
        align: TextSymDefHorizAlignment,
    ) -> RectangleF {
        let align = self.get_horiz_alignment(align);
        let full_width = self.calc_full_width(line_widths, full_width, align);
        let l = match align {
            TextSymDefHorizAlignment::Right => -full_width,
            TextSymDefHorizAlignment::Center => -(full_width / 2.0),
            _ => 0.0,
        };
        let r = l + full_width;
        let t = top_of_text + self.font_ascent() - self.w_height();
        RectangleF::from_ltrb(l, t, r, bottom_of_text)
    }

    /// Fills the framing rectangle around a text (`DrawFramingRectangle`).
    #[allow(clippy::too_many_arguments)]
    fn draw_framing_rectangle(
        &self,
        g: &mut dyn GraphicsTarget,
        line_widths: &[f32],
        full_width: f32,
        color: &Arc<SymColor>,
        top_of_text: f32,
        bottom_of_text: f32,
        align: TextSymDefHorizAlignment,
    ) -> GraphicsResult<()> {
        if self.framing.framing_style == FramingStyle::Rectangle
            && same_color(Some(color), self.framing.framing_color.as_ref())
        {
            let text_rect = self.calc_text_rectangle(line_widths, full_width, top_of_text, bottom_of_text, align);
            let t = text_rect.top() - self.framing.rect_border_top;
            let b = text_rect.bottom() + self.framing.rect_border_bottom;
            let l = text_rect.left() - self.framing.rect_border_left;
            let r = text_rect.right() + self.framing.rect_border_right;
            let brush = color.get_brush_key(g)?;
            g.fill_rectangle(brush, RectangleF::new(l, t, r - l, b - t))?;
        }
        Ok(())
    }

    /// Draws the center point symbol of unformatted text (`DrawCenterPoint`).
    #[allow(clippy::too_many_arguments)]
    fn draw_center_point(
        &self,
        g: &mut dyn GraphicsTarget,
        line_widths: &[f32],
        full_width: f32,
        color: &Arc<SymColor>,
        top_of_text: f32,
        bottom_of_text: f32,
        align: TextSymDefHorizAlignment,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        let align = self.get_horiz_alignment(align);
        // OCAD only draws the center point for unformatted text.
        let Some(center) = &self.center_point_symdef else { return Ok(()) };
        if !center.has_color(color) || full_width != 0.0 {
            return Ok(());
        }
        let full_width = self.calc_full_width(line_widths, full_width, align);
        let l = match align {
            TextSymDefHorizAlignment::Right => -full_width,
            TextSymDefHorizAlignment::Center => -(full_width / 2.0),
            _ => 0.0,
        };
        let r = l + full_width;
        let m = self.text_face_metrics();
        let t = top_of_text - (m.ascent() + m.descent()) + self.font.font_size; // strange OCAD adjustment.
        let b = bottom_of_text + m.descent(); // include the descender of the text.
        let center_point = PointF::new((r + l) / 2.0, (t + b) / 2.0);
        // We're in a reversed coordinate space; re-reverse it.
        let mut matrix = Matrix::new();
        matrix.translate(center_point.x, center_point.y);
        matrix.scale(1.0, -1.0);
        g.push_transform(&matrix)?;
        let result = center.draw(g, PointF::new(0.0, 0.0), 0.0, None, color, render_opts);
        let popped = g.pop_transform();
        result.and(popped)
    }

    /// Draws an underline under a line, when the color is the one of the underlining (`DrawUnderline`).
    #[allow(clippy::too_many_arguments)]
    fn draw_underline(
        &self,
        g: &mut dyn GraphicsTarget,
        underlining: &Underlining,
        pen_key: GraphicsKey,
        color: &Arc<SymColor>,
        baseline: f32,
        width: f32,
        indent: f32,
        align: TextSymDefHorizAlignment,
    ) -> GraphicsResult<()> {
        let Some(underline_color) = &underlining.underline_color else { return Ok(()) };
        if !underlining.underline_on || !Arc::ptr_eq(underline_color, color) {
            return Ok(());
        }
        let align = self.get_horiz_alignment(align);
        let l = match align {
            TextSymDefHorizAlignment::Right => -width,
            TextSymDefHorizAlignment::Center => -(width / 2.0),
            _ => indent,
        };
        let r = l + width;
        let y = baseline + underlining.underline_distance + underlining.underline_width / 2.0;
        if !g.has_pen(pen_key)? {
            create_solid_pen(
                g,
                pen_key,
                color_value(underline_color)?,
                underlining.underline_width,
                LineStyle::Mitered,
            )?;
        }
        g.draw_line(pen_key, PointF::new(l, y), PointF::new(r, y))
    }

    /// Draws one color of a block of text (`Draw`, `internal` in C#).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        block: &TextBlock<'_>,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        if let Some(font_color) = &self.font.font_color
            && !Arc::ptr_eq(font_color, color)
            && (self.framing.framing_style == FramingStyle::None
                || !same_color(Some(color), self.framing.framing_color.as_ref()))
            && (!self.underline.underline_on || !same_color(Some(color), self.underline.underline_color.as_ref()))
            && self.center_point_symdef.as_ref().is_none_or(|c| !c.has_color(color))
        {
            return Ok(());
        }

        self.create_objects(g)?;
        g.push_transform(&Self::text_matrix(block.location, block.angle))?;
        let result = self.draw_lines(g, block, color, render_opts);
        let popped = g.pop_transform();
        result.and(popped)
    }

    /// The body of [`TextSymDef::draw`], inside the transform of the text.
    fn draw_lines(
        &self,
        g: &mut dyn GraphicsTarget,
        block: &TextBlock<'_>,
        color: &Arc<SymColor>,
        render_opts: &RenderOptions,
    ) -> GraphicsResult<()> {
        let font_align = self.get_horiz_alignment(block.horiz_alignment);
        let vert_align = self.get_vert_alignment(block.vert_alignment);
        let metrics = self.text_face_metrics();
        let m = metrics.as_ref();
        let text = block.text;

        let effect_underline = if self.font.effects.contains(TextEffects::UNDERLINE) {
            Underlining {
                underline_on: true,
                underline_color: self.font.font_color.clone(),
                underline_distance: self.font.font_size * FONT_EFFECT_UNDERLINE_DISTANCE,
                underline_width: self.font.font_size * FONT_EFFECT_UNDERLINE_WIDTH,
            }
        } else {
            Underlining::default()
        };

        let mut pt = PointF::new(0.0, 0.0);
        let mut baseline_of_line = 0.0f32;
        let mut first_line_of_para = true;
        pt.y -= self.vert_offset(vert_align, text);
        let top_of_first_line = pt.y;

        for (line_index, line) in text.iter().enumerate() {
            let line_width = block.line_widths.get(line_index).copied().unwrap_or(0.0);
            let last_line_of_para = line_index == text.len() - 1 || text[line_index + 1] == PARAGRAPH_MARK;
            if line == PARAGRAPH_MARK {
                pt.y += self.font.para_spacing;
                first_line_of_para = true;
                continue;
            }
            let mut indent = 0.0f32;
            let left_edge;
            match font_align {
                TextSymDefHorizAlignment::Right => {
                    pt.x = -line_width;
                    left_edge = pt.x;
                }
                TextSymDefHorizAlignment::Center => {
                    pt.x = -(line_width / 2.0);
                    left_edge = pt.x;
                }
                _ => {
                    left_edge = 0.0;
                    indent = if first_line_of_para { self.font.first_indent } else { self.font.rest_indent };
                    pt.x = indent;
                }
            }

            // The size of spaces; justification adjusts it.
            let mut size_of_space = self.font.word_spacing * m.space_width();
            if font_align == TextSymDefHorizAlignment::Justified && !last_line_of_para && block.full_width > 0.0 {
                size_of_space += Self::justify_text(line, line_width, block.full_width - indent);
            }

            // Draw the segments: words, or graphemes when the character spacing is positive.
            let mut index = 0usize;
            loop {
                let rest = &line[index..];
                let segment = if self.font.char_spacing > 0.0 {
                    next_text_element(rest)
                } else {
                    get_next_text_segment(rest).unwrap_or("")
                };
                if segment.is_empty() {
                    break;
                }
                if segment == " " {
                    pt.x += size_of_space;
                } else if segment == "\t" {
                    pt.x += self.segment_width(m, "\t", pt.x - left_edge, font_align);
                } else {
                    self.draw_string_with_effects(g, color, segment, pt)?;
                    pt.x += m.get_text_width(segment);
                    if self.font.char_spacing > 0.0 {
                        pt.x += self.font.char_spacing * m.space_width();
                    }
                }
                index += segment.len();
            }

            baseline_of_line = pt.y + m.ascent();

            // The underline font effect is drawn like this so that it works with the extra character and space
            // widths.
            self.draw_underline(
                g,
                &effect_underline,
                self.effect_underline_pen,
                color,
                baseline_of_line,
                line_width,
                indent,
                font_align,
            )?;
            if last_line_of_para {
                self.draw_underline(
                    g,
                    &self.underline,
                    self.underline_pen,
                    color,
                    baseline_of_line,
                    dotnet_max_f32(block.full_width, line_width),
                    if block.full_width == 0.0 { indent } else { 0.0 },
                    font_align,
                )?;
            }
            pt.y += self.font.line_spacing;
            first_line_of_para = false;
        }

        self.draw_center_point(
            g,
            block.line_widths,
            block.full_width,
            color,
            top_of_first_line,
            baseline_of_line,
            font_align,
            render_opts,
        )?;

        if self.underline.underline_on {
            baseline_of_line += self.underline.underline_distance + self.underline.underline_width;
        }
        self.draw_framing_rectangle(
            g,
            block.line_widths,
            block.full_width,
            color,
            top_of_first_line,
            baseline_of_line,
            font_align,
        )
    }

    /// The three points of the insertion line at a coordinate of the wrapped text, `None` for a coordinate
    /// outside the text (`FindInsertionPoint`).
    pub fn find_insertion_point(&self, text_coord: TextCoord, block: &TextBlock<'_>) -> Option<InsertionPointLocation> {
        let font_align = self.get_horiz_alignment(block.horiz_alignment);
        let vert_align = self.get_vert_alignment(block.vert_alignment);
        let text = block.text;
        let line_count = text.len() as i32;
        if text_coord.line < 0
            || text_coord.line >= line_count
            || text_coord.col < 0
            || text_coord.col > utf16_len(&text[text_coord.line as usize])
        {
            return None;
        }
        let metrics = self.text_face_metrics();
        let m = metrics.as_ref();
        let matrix = Self::text_matrix(block.location, block.angle);

        let mut pt = PointF::new(0.0, 0.0);
        let mut first_line_of_para = true;
        pt.y -= self.vert_offset(vert_align, text);

        for (line_index, line) in text.iter().enumerate() {
            let line_width = block.line_widths.get(line_index).copied().unwrap_or(0.0);
            let last_line_of_para = line_index == text.len() - 1 || text[line_index + 1] == PARAGRAPH_MARK;
            if line == PARAGRAPH_MARK {
                pt.y += self.font.para_spacing;
                first_line_of_para = true;
                continue;
            }
            if line_index as i32 == text_coord.line {
                let mut indent = 0.0f32;
                let left_edge;
                match font_align {
                    TextSymDefHorizAlignment::Right => {
                        pt.x = -line_width;
                        left_edge = pt.x;
                    }
                    TextSymDefHorizAlignment::Center => {
                        pt.x = -(line_width / 2.0);
                        left_edge = pt.x;
                    }
                    _ => {
                        left_edge = 0.0;
                        indent = if first_line_of_para { self.font.first_indent } else { self.font.rest_indent };
                        pt.x = indent;
                    }
                }
                let mut size_of_space = self.font.word_spacing * m.space_width();
                if font_align == TextSymDefHorizAlignment::Justified && !last_line_of_para && block.full_width > 0.0 {
                    size_of_space += Self::justify_text(line, line_width, block.full_width - indent);
                }
                let (mut index, mut byte_index) = (0i32, 0usize);
                let mut index_by_graphemes = self.font.char_spacing > 0.0;
                loop {
                    if index >= text_coord.col {
                        return Some(insertion_point(&matrix, pt, m.ascent(), m.descent()));
                    }
                    let rest = &line[byte_index..];
                    let mut segment;
                    if index_by_graphemes {
                        segment = next_text_element(rest);
                    } else {
                        segment = get_next_text_segment(rest).unwrap_or("");
                        if !segment.is_empty() && utf16_len(segment) > text_coord.col - index {
                            // The coordinate is inside the next segment: go by graphemes instead.
                            index_by_graphemes = true;
                            segment = next_text_element(rest);
                        }
                    }
                    if segment.is_empty() {
                        break;
                    }
                    if segment == " " {
                        pt.x += size_of_space;
                    } else if segment == "\t" {
                        pt.x += self.segment_width(m, "\t", pt.x - left_edge, font_align);
                    } else {
                        pt.x += m.get_text_width(segment);
                        if self.font.char_spacing > 0.0 {
                            pt.x += self.font.char_spacing * m.space_width();
                        }
                    }
                    index += utf16_len(segment);
                    byte_index += segment.len();
                }
            }
            pt.y += self.font.line_spacing;
            first_line_of_para = false;
        }
        None
    }

    /// Whether a point is within a distance of a block of text, with the distance (`HitTest`).
    pub fn hit_test(&self, block: &TextBlock<'_>, point_test: PointF, distance_test: f32) -> (bool, f32) {
        let font_align = self.get_horiz_alignment(block.horiz_alignment);
        let vert_align = self.get_vert_alignment(block.vert_alignment);
        let mut matrix = Self::text_matrix(block.location, block.angle);
        // Invert to translate the point to the text coordinates (never singular: a rotation and a reflection).
        let _ = matrix.invert();
        let point_test = matrix.transform_point(point_test);

        let text = block.text;
        let mut pt = PointF::new(0.0, 0.0);
        let mut first_line_of_para = true;
        pt.y -= self.vert_offset(vert_align, text);
        let mut min_distance = f32::MAX;
        for (line_index, line) in text.iter().enumerate() {
            let mut line_width = block.line_widths.get(line_index).copied().unwrap_or(0.0);
            let last_line_of_para = line_index == text.len() - 1 || text[line_index + 1] == PARAGRAPH_MARK;
            if line == PARAGRAPH_MARK {
                pt.y += self.font.para_spacing;
                first_line_of_para = true;
                continue;
            }
            let mut indent = 0.0f32;
            match font_align {
                TextSymDefHorizAlignment::Right => pt.x = -line_width,
                TextSymDefHorizAlignment::Center => pt.x = -(line_width / 2.0),
                _ => {
                    indent = if first_line_of_para { self.font.first_indent } else { self.font.rest_indent };
                    pt.x = indent;
                }
            }
            if font_align == TextSymDefHorizAlignment::Justified && !last_line_of_para && block.full_width > 0.0 {
                line_width = block.full_width - indent;
            }
            let rect = RectangleF::new(pt.x, pt.y, line_width, self.font.line_spacing);
            let distance = distance_from_rectangle(rect, point_test);
            if distance < min_distance {
                min_distance = distance;
            }
            pt.y += self.font.line_spacing;
            first_line_of_para = false;
        }
        (min_distance <= distance_test, min_distance)
    }

    /// The rectangle of a block before the rotation, with the size of the text (the common part of `CalcBounds`
    /// and `GetHighlightPath`).
    fn aligned_rectangle(&self, block: &TextBlock<'_>, font_align: TextSymDefHorizAlignment) -> (RectangleF, SizeF) {
        let height = self.text_height(block.text);
        let full_width = self.calc_full_width(block.line_widths, block.full_width, font_align);
        let size = SizeF::new(full_width, height);
        let location = block.location;
        let rect = match font_align {
            TextSymDefHorizAlignment::Right => {
                RectangleF::new(location.x - size.width, location.y - size.height, size.width, size.height)
            }
            TextSymDefHorizAlignment::Center => {
                RectangleF::new(location.x - size.width / 2.0, location.y - size.height, size.width, size.height)
            }
            // Indents are only used for left aligned and justified text.
            _ => RectangleF::new(location.x, location.y - size.height, size.width, size.height),
        };
        (rect, size)
    }

    /// The bounding box of a block of text and the size of the text (`CalcBounds`).
    pub fn calc_bounds(&self, block: &TextBlock<'_>) -> (RectangleF, SizeF) {
        let font_align = self.get_horiz_alignment(block.horiz_alignment);
        let vert_align = self.get_vert_alignment(block.vert_alignment);
        let (mut rect, size) = self.aligned_rectangle(block, font_align);

        // Expand for framing and underlining.
        if self.underline.underline_on {
            rect = RectangleF::from_ltrb(
                rect.left(),
                rect.top() - (self.underline.underline_distance + self.underline.underline_width),
                rect.right(),
                rect.bottom(),
            );
        }
        let f = &self.framing;
        match f.framing_style {
            FramingStyle::Line => rect.inflate(f.line_width, f.line_width),
            FramingStyle::Shadow => {
                let mut shadow = rect;
                shadow.offset(f.shadow_x, f.shadow_y);
                rect = RectangleF::union(rect, shadow);
            }
            FramingStyle::Rectangle => {
                rect = RectangleF::from_ltrb(
                    rect.left() - f.rect_border_left,
                    rect.top() - f.rect_border_bottom,
                    rect.right() + f.rect_border_right,
                    rect.bottom() + f.rect_border_top,
                );
            }
            FramingStyle::None => {}
        }

        rect.offset(0.0, self.vert_offset(vert_align, block.text));
        if block.angle != 0.0 {
            rect = bounds_of_rotated_rectangle(rect, block.location, block.angle);
        }
        (rect, size)
    }

    /// The rectangle path of the highlight of a block of text (`GetHighlightPath`); `block.angle` is the
    /// rotation and `block.full_width` the width of the text.
    pub fn get_highlight_path(&self, block: &TextBlock<'_>) -> SymPath {
        let font_align = self.get_horiz_alignment(block.horiz_alignment);
        let vert_align = self.get_vert_alignment(block.vert_alignment);
        let (mut rect, _) = self.aligned_rectangle(block, font_align);
        rect.offset(0.0, self.vert_offset(vert_align, block.text));
        let mut path = SymPath::create_rectangle_path(rect);
        if block.angle != 0.0 {
            let mut matrix = Matrix::new();
            matrix.rotate_at(block.angle, block.location);
            path = path.transform(&matrix);
        }
        path
    }

    // ---- Text along a path ("line text") ----

    /// Where each grapheme of a text along a path goes (`GetLineTextGraphemePlacement`). Distances along the
    /// path use the OCAD metric (`BizzarroDistance`), as OCAD does.
    fn get_line_text_grapheme_placement(
        &self,
        metrics: &dyn TextFaceMetrics,
        path: &SymPath,
        text: &str,
        object_horiz_alignment: TextSymDefHorizAlignment,
    ) -> Vec<GraphemePlacement> {
        let font_align = self.get_horiz_alignment(object_horiz_alignment);
        let mut total_width = 0.0f32;
        let mut list: Vec<GraphemePlacement> = Vec::new();
        let path_length = path.bizzarro_length();
        if path_length == 0.0 {
            return list;
        }
        let space_width = metrics.space_width();
        for (index, grapheme) in text_elements(text) {
            let grapheme_width = if grapheme == " " {
                self.font.word_spacing * space_width
            } else {
                metrics.get_text_width(grapheme) + self.font.char_spacing * space_width
            };
            list.push(GraphemePlacement {
                grapheme: grapheme.to_string(),
                index_in_text: index,
                width: grapheme_width,
                point_start: PointF::default(),
                angle: 0.0,
            });
            total_width += grapheme_width;
            if total_width + 0.01 >= path_length && font_align != TextSymDefHorizAlignment::Justified {
                break; // No room for more characters (0.01 prevents a very small tail at the end).
            }
        }

        // For OCAD compatibility, right aligned text that is too big is truncated so that the whole string fits.
        if path_length < total_width
            && font_align != TextSymDefHorizAlignment::Left
            && font_align != TextSymDefHorizAlignment::Justified
            && let Some(last) = list.last()
        {
            total_width -= last.width;
            if font_align == TextSymDefHorizAlignment::Right {
                list.pop();
            }
        }

        let starting_distance = match font_align {
            TextSymDefHorizAlignment::Right => path_length - total_width,
            TextSymDefHorizAlignment::Center => (path_length - total_width) / 2.0,
            _ => 0.0,
        };

        // Justified text: the widths are adjusted so that all fit.
        if font_align == TextSymDefHorizAlignment::Justified && list.len() > 1 {
            if self.font.char_spacing > 0.0 {
                // The last character has no space added.
                let extra = self.font.char_spacing * space_width;
                if let Some(last) = list.last_mut() {
                    last.width -= extra;
                }
                total_width -= extra;
            }
            let adjustment = (path_length - total_width) / (list.len() - 1) as f32;
            let n = list.len();
            for placement in &mut list[..n - 1] {
                placement.width += adjustment;
            }
        }

        // The points along the path that start and end each grapheme.
        let mut points = Vec::with_capacity(list.len() + 1);
        let mut cur_distance = starting_distance;
        for placement in &list {
            points.push(path.point_at_length_bizzarro(cur_distance));
            cur_distance += placement.width;
        }
        points.push(path.point_at_length_bizzarro(cur_distance.min(path_length)));

        for (i, placement) in list.iter_mut().enumerate() {
            placement.point_start = points[i];
            let dist_x = points[i + 1].x - points[i].x;
            let dist_y = points[i + 1].y - points[i].y;
            placement.angle =
                (f64::from(dist_y).atan2(f64::from(dist_x)) * 360.0 / (std::f64::consts::PI * 2.0)) as f32;
        }
        list
    }

    /// The matrix of one grapheme of line text.
    fn grapheme_matrix(placement: &GraphemePlacement) -> Matrix {
        let mut matrix = Matrix::new();
        matrix.translate(placement.point_start.x, placement.point_start.y);
        matrix.scale(1.0, -1.0);
        matrix.rotate_at(-placement.angle, PointF::new(0.0, 0.0));
        matrix
    }

    /// Draws one color of a text along a path (`DrawTextOnPath`).
    pub fn draw_text_on_path(
        &self,
        g: &mut dyn GraphicsTarget,
        path: &SymPath,
        text: &str,
        color: &Arc<SymColor>,
        object_horiz_alignment: TextSymDefHorizAlignment,
        object_vert_alignment: TextSymDefVertAlignment,
    ) -> GraphicsResult<()> {
        let is_font_color = same_color(Some(color), self.font.font_color.as_ref());
        let is_framing_color = self.framing.framing_style != FramingStyle::None
            && same_color(Some(color), self.framing.framing_color.as_ref());
        if !is_font_color && !is_framing_color {
            return Ok(());
        }
        self.create_objects(g)?;
        let metrics = self.text_face_metrics();
        let placements = self.get_line_text_grapheme_placement(metrics.as_ref(), path, text, object_horiz_alignment);
        let top_ascent_point = PointF::new(0.0, -self.line_text_vert_offset(object_vert_alignment)?);
        for placement in &placements {
            g.push_transform(&Self::grapheme_matrix(placement))?;
            let result = self.draw_string_with_effects(g, color, &placement.grapheme, top_ascent_point);
            let popped = g.pop_transform();
            result.and(popped)?;
        }
        Ok(())
    }

    /// The insertion point at a UTF-16 index of a text along a path (`FindInsertionPointOnPath`). The distance
    /// metric of the map is used for the angle of an empty text (the OCAD metric when the definition is in no
    /// map, where C# dereferences `null`).
    pub fn find_insertion_point_on_path(
        &self,
        path: &SymPath,
        text: &str,
        text_index: i32,
        object_horiz_alignment: TextSymDefHorizAlignment,
        object_vert_alignment: TextSymDefVertAlignment,
    ) -> Option<InsertionPointLocation> {
        let metrics = self.text_face_metrics();
        let mut placements =
            self.get_line_text_grapheme_placement(metrics.as_ref(), path, text, object_horiz_alignment);
        // One more zero-width space at the end handles the last character.
        let end = match placements.last() {
            Some(last) => GraphemePlacement {
                grapheme: " ".to_string(),
                index_in_text: utf16_len(text),
                width: 0.0,
                point_start: move_distance(last.point_start, last.width, last.angle),
                angle: last.angle,
            },
            None => {
                let near_point = match self.base.containing_map() {
                    Some(map) => path.point_at_length_metric(0.01, map.map_distance_metric()),
                    None => path.point_at_length_bizzarro(0.01),
                };
                let first = path.first_point();
                let angle = (f64::from(near_point.y - first.y).atan2(f64::from(near_point.x - first.x)) * 180.0
                    / std::f64::consts::PI) as f32;
                GraphemePlacement {
                    grapheme: " ".to_string(),
                    index_in_text: utf16_len(text),
                    width: 0.0,
                    point_start: first,
                    angle,
                }
            }
        };
        placements.push(end);
        let top_ascent_point = PointF::new(0.0, -self.line_text_vert_offset(object_vert_alignment).ok()?);
        let count = placements.len();
        for (i, placement) in placements.iter().enumerate() {
            let length = utf16_len(&placement.grapheme);
            if (text_index >= placement.index_in_text && text_index < placement.index_in_text + length)
                || i == count - 1
            {
                let matrix = Self::grapheme_matrix(placement);
                return Some(insertion_point(&matrix, top_ascent_point, metrics.ascent(), metrics.descent()));
            }
        }
        None
    }

    /// Whether a point is within a distance of a text along a path, with the distance (`HitTestTextOnPath`);
    /// a miss for the `BaselineLast` alignment (an exception in C#).
    pub fn hit_test_text_on_path(
        &self,
        path: &SymPath,
        text: &str,
        point_test: PointF,
        distance_test: f32,
        object_horiz_alignment: TextSymDefHorizAlignment,
        object_vert_alignment: TextSymDefVertAlignment,
    ) -> (bool, f32) {
        let metrics = self.text_face_metrics();
        let (w_height, descent, ascent) = (metrics.cap_height(), metrics.descent(), metrics.ascent());
        // A much quicker test rules out points: the distance from the path.
        let distance_from_path = path.distance_from_point_only(point_test);
        if distance_from_path > distance_test + w_height + descent {
            return (false, f32::MAX);
        }
        let placements = self.get_line_text_grapheme_placement(metrics.as_ref(), path, text, object_horiz_alignment);
        let Ok(offset) = self.line_text_vert_offset(object_vert_alignment) else { return (false, f32::MAX) };
        let mut top_ascent_point = PointF::new(0.0, -offset);
        top_ascent_point.y -= w_height - ascent;
        let mut min_distance = f32::MAX;
        for placement in &placements {
            let mut matrix = Self::grapheme_matrix(placement);
            let _ = matrix.invert();
            let transformed = matrix.transform_point(point_test);
            let rect = RectangleF::new(top_ascent_point.x, top_ascent_point.y, placement.width, w_height + descent);
            let distance = distance_from_rectangle(rect, transformed);
            if distance < min_distance {
                min_distance = distance;
            }
        }
        (min_distance <= distance_test, min_distance)
    }

    /// The bounds of a text along a path: the bounds of the path grown by the height of the font and the framing
    /// (`CalcBounds(SymPath, string)`; the text itself is not taken into account, as in C#).
    pub fn calc_bounds_on_path(&self, path: &SymPath) -> RectangleF {
        let mut rect = path.bounding_box();
        let height = self.font_ascent() + self.font_descent();
        rect.inflate(height, height);
        let f = &self.framing;
        match f.framing_style {
            FramingStyle::Line => rect.inflate(f.line_width, f.line_width),
            FramingStyle::Shadow => {
                let grow = dotnet_max_f32(f.shadow_x, f.shadow_y);
                rect.inflate(grow, grow);
            }
            _ => {}
        }
        rect
    }

    // ---- OCAD ----

    /// The vertical adjustment of the location of an OCAD text, formatted or not, for an OCAD version
    /// (`GetOcadTopAdjustment`).
    pub fn get_ocad_top_adjustment(&self, formatted: bool, version: i32) -> f32 {
        let m = self.text_face_metrics();
        if formatted {
            // OCAD adds an extra internal leading (incorrectly), and always aligns formatted text by the top.
            let top_adjust = self.font.font_size - (m.ascent() + m.descent());
            top_adjust - self.vert_offset(self.font.vert_alignment, &empty_text())
        } else if version >= 10 {
            // OCAD 10 and up support vertical alignment for unformatted text.
            match self.font.vert_alignment {
                TextSymDefVertAlignment::TopAscent => m.ascent() - m.cap_height(),
                TextSymDefVertAlignment::Midpoint => (m.ascent() - m.cap_height()) / 2.0,
                _ => 0.0,
            }
        } else {
            // OCAD 9 and below always align by the baseline.
            m.ascent() - self.vert_offset(self.font.vert_alignment, &empty_text())
        }
    }

    /// The horizontal adjustment of formatted OCAD text, stored by its left edge
    /// (`GetOcadFormattedHorizAdjustment`).
    pub fn get_ocad_formatted_horiz_adjustment(&self, width: f32) -> f32 {
        match self.font.font_alignment {
            TextSymDefHorizAlignment::Right => width,
            TextSymDefHorizAlignment::Center => width / 2.0,
            _ => 0.0,
        }
    }
}

/// The three points of an insertion line at a point of the text coordinates.
fn insertion_point(matrix: &Matrix, pt: PointF, ascent: f32, descent: f32) -> InsertionPointLocation {
    let mut insert = pt;
    let ascent_point = matrix.transform_point(insert);
    insert.y += ascent;
    let baseline = matrix.transform_point(insert);
    insert.y += descent;
    let descent_point = matrix.transform_point(insert);
    InsertionPointLocation { baseline, ascent: ascent_point, descent: descent_point }
}

impl SymDef for TextSymDef {
    /// The common data.
    fn base(&self) -> &SymDefBase {
        &self.base
    }

    /// The font color, the framing color, the underline color or a color of the center point (`HasColor`).
    fn has_color(&self, color: &Arc<SymColor>) -> bool {
        if color.is_special_layer() {
            return false;
        }
        let color = Some(color);
        same_color(self.font.font_color.as_ref(), color)
            || (self.framing.framing_style != FramingStyle::None
                && same_color(self.framing.framing_color.as_ref(), color))
            || (self.underline.underline_on && same_color(self.underline.underline_color.as_ref(), color))
            || self.center_point_symdef.as_ref().is_some_and(|p| color.is_some_and(|c| p.has_color(c)))
    }

    /// The center point definition (`DependsOnSymdef`).
    fn depends_on_symdef(&self) -> Option<SymDefHandle> {
        self.center_point_symdef.as_ref().map(|p| SymDefHandle::Point(Arc::clone(p)))
    }

    /// Forgets the metrics of the font (`FreeGdiObjects`).
    fn free_gdi_objects(&self) {
        *self.metrics.0.write().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// A copy with the colors and center point of another map (`CopyToMap`); the caller adds it to the map.
    fn copy_to_map(&self, map: &dyn CopyToMapContext) -> Result<SymDefHandle, MapUsageException> {
        let new_center =
            self.center_point_symdef.as_ref().and_then(|c| match map.symdef_from_symbol_id(c.symbol_id()) {
                Some(SymDefHandle::Point(p)) => Some(p),
                _ => None,
            });
        let mut new_symdef = TextSymDef::new(self.name(), self.symbol_id(), self.preferred_kind, new_center);
        let mut font = self.font.clone();
        font.font_color = map_color(map, self.font.font_color.as_ref());
        new_symdef.set_font(font)?;
        if self.framing.framing_style != FramingStyle::None {
            let mut framing = self.framing.clone();
            framing.framing_color = map_color(map, self.framing.framing_color.as_ref());
            new_symdef.set_framing(framing)?;
        }
        if self.underline.underline_on {
            let mut underline = self.underline.clone();
            underline.underline_color = map_color(map, self.underline.underline_color.as_ref());
            new_symdef.set_underline(underline)?;
        }
        Ok(SymDefHandle::Text(Arc::new(new_symdef)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Metrics with fixed values: every character is 1 wide, a space 0.5.
    struct FixedMetrics;

    impl TextFaceMetrics for FixedMetrics {
        fn em_height(&self) -> f32 {
            2.0
        }
        fn ascent(&self) -> f32 {
            1.5
        }
        fn descent(&self) -> f32 {
            0.5
        }
        fn cap_height(&self) -> f32 {
            1.25
        }
        fn space_width(&self) -> f32 {
            0.5
        }
        fn recommended_line_spacing(&self) -> f32 {
            2.25
        }
        fn get_text_width(&self, text: &str) -> f32 {
            text.chars().map(|c| if c == ' ' { 0.5 } else { 1.0 }).sum()
        }
        fn get_text_size(&self, text: &str) -> SizeF {
            SizeF::new(self.get_text_width(text), 2.0)
        }
        fn get_tight_bounding_box(&self, p: PointF, text: &str) -> RectangleF {
            RectangleF::new(p.x, p.y, self.get_text_width(text), 1.5)
        }
    }

    fn props<'a>(m: &'a FixedMetrics, tabs: Option<&'static [f32]>) -> WrapTextProperties<'a> {
        WrapTextProperties {
            text_face_metrics: m,
            tabs,
            char_spacing: 0.0,
            word_spacing: 1.0,
            font_align: TextSymDefHorizAlignment::Left,
            first_indent: 0.0,
            rest_indent: 0.0,
            add_paragraph_marks: true,
        }
    }

    #[test]
    fn text_elements_keep_combining_marks_and_crlf() {
        assert_eq!(next_text_element("e\u{301}x"), "e\u{301}");
        assert_eq!(next_text_element("\r\nx"), "\r\n");
        assert_eq!(next_text_element(""), "");
        assert_eq!(next_text_element("\u{1F1F5}\u{1F1F9}\u{1F1EC}"), "\u{1F1F5}\u{1F1F9}");
        let elements = text_elements("a\u{1F600}b");
        assert_eq!(elements, vec![(0, "a"), (1, "\u{1F600}"), (3, "b")]);
    }

    #[test]
    fn wraps_words_and_maps_coordinates() {
        let m = FixedMetrics;
        let text = vec!["abc def ghi".to_string(), "xy".to_string()];
        let wrapped = break_lines(&props(&m, None), &text, 7.5);
        assert_eq!(wrapped.lines, vec!["abc def", "ghi", PARAGRAPH_MARK, "xy"]);
        assert_eq!(wrapped.line_widths, vec![6.5, 3.0, 0.0, 2.0]);
        assert!(wrapped.did_wrap_at_least_one_line);
        assert_eq!(wrapped.coord_mapper.wrapped_from_unwrapped(TextCoord::new(0, 9)), TextCoord::new(1, 1));
        assert_eq!(wrapped.coord_mapper.unwrapped_from_wrapped(TextCoord::new(1, 1)), TextCoord::new(0, 9));
        assert_eq!(wrapped.coord_mapper.wrapped_from_unwrapped(TextCoord::new(1, 1)), TextCoord::new(3, 1));
    }

    #[test]
    fn long_words_are_split_into_letters() {
        let m = FixedMetrics;
        let wrapped = break_lines(&props(&m, None), &["abcdef".to_string()], 2.5);
        assert_eq!(wrapped.lines, vec!["ab", "cd", "ef"]);
    }

    #[test]
    fn tabs_go_to_stops_and_repeat() {
        let m = FixedMetrics;
        let p = props(&m, Some(&[2.0, 5.0, 6.0]));
        assert_eq!(width_of_text_segment(&p, "\t", 1.0), 1.0);
        assert_eq!(width_of_text_segment(&p, "\t", 6.5), 0.5);
        let p = props(&m, Some(&[0.0]));
        assert_eq!(width_of_text_segment(&p, "\t", 1.0), 0.0);
        assert_eq!(line_width(&props(&m, Some(&[4.0])), "a\tb"), 5.0);
    }

    #[test]
    fn unwrapped_lines_get_paragraph_marks() {
        let m = FixedMetrics;
        let text = vec!["a b".to_string(), String::new()];
        let wrapped = break_unwrapped_lines(&props(&m, None), &text);
        assert_eq!(wrapped.lines, vec!["a b", PARAGRAPH_MARK, ""]);
        assert_eq!(wrapped.line_widths, vec![2.5, 0.0, 0.0]);
        assert!(break_unwrapped_lines(&props(&m, None), &[]).lines.is_empty());
    }
}
