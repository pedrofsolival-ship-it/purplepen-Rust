//! Text and fonts of the Skia back end (phase 3 batch 11a): the text part of `SkiaGraphicsTarget.cs`
//! (`SkiaFont`, `Skia_TextMetrics`, `SkiaFontLoader`), `EnhancedTypeface.cs` (`ShapedTypeface`,
//! `EnhancedTypeface`, `GlyphPosition`, `SkiaFontManager`), `FontFallback.cs` (`ComplexScripts`,
//! `FontFallbackResolver`) and `FontVerticalMetrics.cs`.
//!
//! - [`SkiaFont`] is the font of a graphics target and the [`TextFaceMetrics`] of the map model: vertical
//!   metrics from the `OS/2` and `hhea` tables (Windows values on every platform), widths from HarfBuzz shaping
//!   (`rustybuzz`, with kerning on and ligatures off, as OCAD), tight bounds from the glyph outlines.
//! - [`SkiaTextMetrics`] ([`TextMetrics`]) creates [`SkiaFont`]s; [`SkiaFontLoader`] ([`FontLoader`]) registers
//!   private font files with [`SkiaFontManager`]. [`initialize_fonts`] registers the fonts bundled with Purple
//!   Pen (`Appearance.InitializeFonts`) from a folder given by the caller.
//! - The font manager, the typeface cache and the fallback cache are process-wide, as the static C# classes.

mod enhanced_typeface;
mod font_fallback;
mod font_manager;
mod shaped_typeface;
mod vertical_metrics;

pub use enhanced_typeface::{EnhancedTypeface, GlyphPosition};
pub use font_fallback::{ComplexScripts, FontFallbackResolver};
pub use font_manager::{FaceStyle, SkiaFontManager};
pub use shaped_typeface::{ShapedTypeface, intern_font_data};
pub use vertical_metrics::FontVerticalMetrics;

use pp_graphics::geometry::{PointF, RectangleF, SizeF};
use pp_graphics::graphics_target::{FontLoader, GraphicsResult, TextEffects, TextFaceMetrics, TextMetrics};
use skia_safe as sk;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// The OpenType features of the text of Purple Pen (`harfBuzzProperties` of `SkiaFont`), mostly as OCAD renders
/// text: kerning on; standard, contextual, discretionary and historical ligatures and contextual alternates off.
pub const HARFBUZZ_PROPERTIES: [(&str, i32); 6] =
    [("kern", 1), ("liga", 0), ("clig", 0), ("dlig", 0), ("hlig", 0), ("calt", 0)];

/// `SkiaFont.GetSKFontStyleWeight` and `GetSKFontStyleSlant`: the Skia font style of text effects (normal width).
pub fn font_style(effects: TextEffects) -> sk::FontStyle {
    FaceStyle::from_effects(effects).to_sk()
}

/// A font of the Skia back end (`SkiaFont`): a cached [`ShapedTypeface`] with its [`EnhancedTypeface`] at an em
/// height. Dropping it is `Dispose` (it releases its reference to the cached typeface).
#[derive(Clone)]
pub struct SkiaFont {
    /// The typeface (`shapedTypeface`).
    shaped_typeface: Arc<ShapedTypeface>,
    /// The shaping and drawing of the text (`enhancedTypeface`).
    enhanced_typeface: Arc<EnhancedTypeface>,
    /// The requested family name.
    family_name: String,
    /// The em height (`emHeight`).
    em_height: f32,
    /// Whether the text is underlined (`underline`; not drawn, as in C#).
    underline: bool,
    /// The width of a space, computed on first use (`spaceWidth`).
    space_width: OnceLock<f32>,
    /// The height of a capital W, computed on first use (`capHeight`).
    cap_height: OnceLock<f32>,
}

impl std::fmt::Debug for SkiaFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SkiaFont")
            .field("family_name", &self.family_name)
            .field("em_height", &self.em_height)
            .field("underline", &self.underline)
            .field("typeface", &self.shaped_typeface)
            .finish()
    }
}

/// Is a font family installed on the system? The fonts that this program registers for itself do not count.
pub fn system_has_family(family_name: &str) -> bool {
    sk::FontMgr::default().match_family(family_name).count() > 0
}

impl SkiaFont {
    /// `new SkiaFont(familyName, emHeight, effects)`: the cached typeface of the family with the weight and slant
    /// of the effects ([`ShapedTypeface::get`]; a missing family gives the default family). An error only when no
    /// typeface can be read at all.
    pub fn new(family_name: &str, em_height: f32, effects: TextEffects) -> GraphicsResult<SkiaFont> {
        let style = FaceStyle::from_effects(effects);
        let shaped_typeface = ShapedTypeface::get(family_name, style)?;
        let enhanced_typeface =
            Arc::new(EnhancedTypeface::new(Arc::clone(&shaped_typeface), family_name, style, &HARFBUZZ_PROPERTIES));
        Ok(SkiaFont {
            shaped_typeface,
            enhanced_typeface,
            family_name: family_name.to_string(),
            em_height,
            underline: effects.contains(TextEffects::UNDERLINE),
            space_width: OnceLock::new(),
            cap_height: OnceLock::new(),
        })
    }

    /// The requested family name.
    pub fn family_name(&self) -> &str {
        &self.family_name
    }

    /// `EmHeight`.
    pub fn em_height(&self) -> f32 {
        self.em_height
    }

    /// `Underline`.
    pub fn underline(&self) -> bool {
        self.underline
    }

    /// `EnhancedTypeface`.
    pub fn enhanced_typeface(&self) -> &EnhancedTypeface {
        &self.enhanced_typeface
    }

    /// The cached typeface.
    pub fn shaped_typeface(&self) -> &Arc<ShapedTypeface> {
        &self.shaped_typeface
    }

    /// `Ascent`: the table ascent times the em height.
    pub fn ascent(&self) -> f32 {
        self.shaped_typeface.vertical_metrics().ascent * self.em_height
    }

    /// `Descent`: the table descent times the em height.
    pub fn descent(&self) -> f32 {
        self.shaped_typeface.vertical_metrics().descent * self.em_height
    }

    /// `RecommendedLineSpacing`: (ascent + descent + leading) times the em height.
    pub fn recommended_line_spacing(&self) -> f32 {
        let m = self.shaped_typeface.vertical_metrics();
        (m.ascent + m.descent + m.leading) * self.em_height
    }

    /// `CapHeight`: the height of the tight bounds of "W" at 100 times the em height, divided by 100.
    pub fn cap_height(&self) -> f32 {
        *self.cap_height.get_or_init(|| {
            let font = sk::Font::from_typeface(self.shaped_typeface.typeface().clone(), self.em_height * 100.0);
            let path = sk::utils::text_utils::get_path("W", (0.0, 0.0), &font);
            path.compute_tight_bounds().height() / 100.0
        })
    }

    /// `SpaceWidth`: the width of " ".
    pub fn space_width(&self) -> f32 {
        *self.space_width.get_or_init(|| self.get_text_width(" "))
    }

    /// `GetTextWidth`: the shaped advance width (kerning included), measured at 100 times the em height and
    /// divided by 100.
    pub fn get_text_width(&self, text: &str) -> f32 {
        self.enhanced_typeface.measure_text_advance_width(text, self.em_height * 100.0) / 100.0
    }

    /// `GetTextSize`: the shaped width and the ascent plus descent.
    pub fn get_text_size(&self, text: &str) -> SizeF {
        let width = self.enhanced_typeface.measure_text_advance_width(text, self.em_height * 100.0);
        SizeF { width: width / 100.0, height: self.ascent() + self.descent() }
    }

    /// `GetTightBoundingBox`: the tight bounds of the glyph outlines of the text with its top-left corner at the
    /// start point.
    pub fn get_tight_bounding_box(&self, start_point: PointF, text: &str) -> RectangleF {
        let path =
            self.enhanced_typeface.get_text_path(text, sk::Point::new(start_point.x, start_point.y), self.em_height);
        let bounds = path.compute_tight_bounds();
        RectangleF { x: bounds.left, y: bounds.top, width: bounds.width(), height: bounds.height() }
    }

    /// `GetSKFontStyleWeight`: bold is 700, otherwise 400.
    pub fn sk_font_style_weight(effects: TextEffects) -> i32 {
        FaceStyle::from_effects(effects).weight
    }

    /// `GetSKFontStyleSlant`: italic or upright.
    pub fn sk_font_style_slant(effects: TextEffects) -> sk::font_style::Slant {
        FaceStyle::from_effects(effects).slant
    }
}

impl TextFaceMetrics for SkiaFont {
    fn em_height(&self) -> f32 {
        SkiaFont::em_height(self)
    }
    fn ascent(&self) -> f32 {
        SkiaFont::ascent(self)
    }
    fn descent(&self) -> f32 {
        SkiaFont::descent(self)
    }
    fn cap_height(&self) -> f32 {
        SkiaFont::cap_height(self)
    }
    fn space_width(&self) -> f32 {
        SkiaFont::space_width(self)
    }
    fn recommended_line_spacing(&self) -> f32 {
        SkiaFont::recommended_line_spacing(self)
    }
    fn get_text_width(&self, text: &str) -> f32 {
        SkiaFont::get_text_width(self, text)
    }
    fn get_text_size(&self, text: &str) -> SizeF {
        SkiaFont::get_text_size(self, text)
    }
    fn get_tight_bounding_box(&self, start_point: PointF, text: &str) -> RectangleF {
        SkiaFont::get_tight_bounding_box(self, start_point, text)
    }
}

/// The text metrics of the Skia back end (`Skia_TextMetrics`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaTextMetrics;

impl TextMetrics for SkiaTextMetrics {
    /// `GetTextFaceMetrics`: a new [`SkiaFont`].
    fn get_text_face_metrics(
        &self,
        family_name: &str,
        em_height: f32,
        effects: TextEffects,
    ) -> GraphicsResult<Box<dyn TextFaceMetrics>> {
        Ok(Box::new(SkiaFont::new(family_name, em_height, effects)?))
    }

    /// `TextFaceIsInstalled`: [`SkiaFontManager::font_family_is_installed`].
    fn text_face_is_installed(&self, family_name: &str) -> bool {
        SkiaFontManager::font_family_is_installed(family_name)
    }
}

/// The font loader of the Skia back end (`SkiaFontLoader`); the C# singleton `Instance` is any value of this unit
/// type (the state is the process-wide [`SkiaFontManager`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaFontLoader;

impl FontLoader for SkiaFontLoader {
    /// `FontFamilyIsInstalled`.
    fn font_family_is_installed(&self, family_name: &str) -> bool {
        SkiaFontManager::font_family_is_installed(family_name)
    }

    /// `FontVariantIsInstalled`.
    fn font_variant_is_installed(
        &self,
        family_name: &str,
        text_effects: TextEffects,
        ignore_private_fonts: bool,
    ) -> bool {
        SkiaFontManager::font_variant_is_installed(family_name, text_effects, ignore_private_fonts)
    }

    /// `AddFontFile`: registers the file for the weight and slant of the effects, normal width.
    fn add_font_file(&self, family_name: &str, text_effects: TextEffects, font_file_path: &str) -> GraphicsResult<()> {
        SkiaFontManager::add_font_file(family_name, FaceStyle::from_effects(text_effects), Path::new(font_file_path))
    }

    /// `GetFontFamilies`.
    fn get_font_families(&self) -> Vec<String> {
        SkiaFontManager::get_font_families()
    }
}

/// The fonts bundled with Purple Pen (`Appearance.InitializeFonts`): family, effects, file name.
pub const BUNDLED_FONTS: [(&str, TextEffects, &str); 9] = [
    ("TeX Gyre Pagella", TextEffects(TextEffects::BOLD.0 | TextEffects::ITALIC.0), "texgyrepagella-bolditalic.otf"),
    ("Roboto", TextEffects::REGULAR, "Roboto-Regular.ttf"),
    ("Roboto", TextEffects::BOLD, "Roboto-Bold.ttf"),
    ("Roboto", TextEffects::ITALIC, "Roboto-Italic.ttf"),
    ("Roboto", TextEffects(TextEffects::BOLD.0 | TextEffects::ITALIC.0), "Roboto-BoldItalic.ttf"),
    ("Roboto Condensed", TextEffects::REGULAR, "RobotoCondensed-Regular.ttf"),
    ("Roboto Condensed", TextEffects::BOLD, "RobotoCondensed-Bold.ttf"),
    ("Roboto Condensed", TextEffects::ITALIC, "RobotoCondensed-Italic.ttf"),
    ("Roboto Condensed", TextEffects(TextEffects::BOLD.0 | TextEffects::ITALIC.0), "RobotoCondensed-BoldItalic.ttf"),
];

/// `Appearance.InitializeFonts`: registers the fonts bundled with Purple Pen ([`BUNDLED_FONTS`]) with a font
/// loader, from `font_dir` (the `fonts` folder next to the executable in C#). Stops at the first missing file.
pub fn initialize_fonts(loader: &dyn FontLoader, font_dir: &Path) -> GraphicsResult<()> {
    for (family, effects, file) in BUNDLED_FONTS {
        loader.add_font_file(family, effects, &font_dir.join(file).to_string_lossy())?;
    }
    Ok(())
}
