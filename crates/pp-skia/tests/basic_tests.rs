//! Port of `PurplePen-LEVE/src/MapModel/Map_Skia.Tests/BasicTests.cs` (28 `[Test]` methods): the Skia text
//! metrics (`Skia_TextMetrics`), the typeface cache (`ShapedTypeface`), the font manager (`SkiaFontManager`:
//! private fonts and the CSS-like width, slant and weight matching), the vertical metrics of the `OS/2` and `hhea`
//! tables (`FontVerticalMetrics`) and `SkiaFont`.
//!
//! Adaptations:
//! - Every C# assertion is one `assert!`/`assert_eq!`/`assert_ne!`; `Assert.AreEqual(expected, actual, delta)` is
//!   `|expected - actual| <= delta` ([`near`]) with the C# delta.
//! - `Assert.AreSame`/`AreNotSame` compare `Arc` allocations ([`Arc::ptr_eq`]); `Dispose` is dropping the `Arc`.
//!   Where the C# test compares with an instance it disposed, the Rust test keeps a `Weak` (the allocation stays,
//!   so its address cannot be reused) and compares its pointer.
//! - The C# fixtures run their tests one after the other; the font manager and the caches are process-wide, so
//!   every test here holds [`serial`] (a mutex) for its whole body.
//! - `FontPath` reads the fonts of `assets/fonts` of the repository (the same files as the `fonts` folder
//!   of `Map_Skia.Tests`, checked byte by byte), through `test_support::font_path`.
//! - `SKTypeface.FromFamilyName("Arial")` is Skia's legacy matching (`FontMgr::legacy_make_typeface`);
//!   `SKTypeface.FromFile` is `FontMgr::new_from_data` of the file.
//! - `SkiaFont_DrawnBaselineMatchesAscent` casts the `ITextFaceMetrics` of `GetTextFaceMetrics` to `SkiaFont`;
//!   `GetTextFaceMetrics` is `new SkiaFont(...)`, which the test calls directly (`SkiaFont::new`), since a
//!   `Box<dyn TextFaceMetrics>` cannot be downcast.
//! - The C# `#if false` block of `SkiaFontMetrics` (the GDI+ comparison) is not ported, as it is not compiled.
//! - The `try`/`finally` of `RestoreFontState` is a guard that restores the state when dropped.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pp_graphics::graphics_target::{TextEffects, TextMetrics};
use pp_skia::skia_safe as sk;
use pp_skia::test_support::font_path;
use pp_skia::text::{FaceStyle, FontVerticalMetrics, ShapedTypeface, SkiaFont, SkiaFontManager, SkiaTextMetrics};
use sk::font_style::Slant;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// `SKFontStyleWeight` values.
const THIN: i32 = 100;
const EXTRA_LIGHT: i32 = 200;
const LIGHT: i32 = 300;
const NORMAL: i32 = 400;
const MEDIUM: i32 = 500;
const SEMI_BOLD: i32 = 600;
const BOLD: i32 = 700;
const EXTRA_BOLD: i32 = 800;
const BLACK: i32 = 900;

/// `SKFontStyleWidth` values.
const W_CONDENSED: i32 = 3;
const W_NORMAL: i32 = 5;
const W_SEMI_EXPANDED: i32 = 6;
const W_EXPANDED: i32 = 7;
const W_ULTRA_EXPANDED: i32 = 9;

/// Serializes the tests of this file (the C# tests of a fixture do not run in parallel).
static SERIAL: Mutex<()> = Mutex::new(());

/// Takes the lock of [`SERIAL`] (a test that failed does not block the others).
fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `Assert.AreEqual(expected, actual, delta)`.
fn near(expected: f64, actual: f64, delta: f64) -> bool {
    (expected - actual).abs() <= delta
}

/// A style (`SKFontStyleWeight`, `SKFontStyleWidth`, `SKFontStyleSlant`).
fn style(weight: i32, width: i32, slant: Slant) -> FaceStyle {
    FaceStyle::new(weight, width, slant)
}

/// `ShapedTypeface.Get(family, Normal, Normal, Upright)`.
fn get_normal(family: &str) -> Arc<ShapedTypeface> {
    ShapedTypeface::get(family, style(NORMAL, W_NORMAL, Slant::Upright)).unwrap()
}

/// `ClearFontState`: no private fonts, unused cache entries released.
fn clear_font_state() {
    SkiaFontManager::clear_private_fonts();
    ShapedTypeface::clear_cache();
}

/// `SkiaFontManager.AddFontFile("TestFont", ...)` of a file of the test fonts.
fn add_test_font(weight: i32, width: i32, slant: Slant, file: &str) {
    SkiaFontManager::add_font_file("TestFont", style(weight, width, slant), &font_path(file)).unwrap();
}

/// `SkiaFontManager.CreateTypeface("TestFont", ...)`.
fn create_test_typeface(weight: i32, width: i32, slant: Slant) -> sk::Typeface {
    SkiaFontManager::create_typeface("TestFont", style(weight, width, slant)).unwrap()
}

/// The weight of a typeface (`typeface.FontStyle.Weight`).
fn weight_of(typeface: &sk::Typeface) -> i32 {
    *typeface.font_style().weight()
}

/// The slant of a typeface (`typeface.FontStyle.Slant`).
fn slant_of(typeface: &sk::Typeface) -> Slant {
    typeface.font_style().slant()
}

/// `RestoreFontState` when dropped: the default family back to "Arial" and the font state cleared.
struct RestoreFontState;

impl Drop for RestoreFontState {
    fn drop(&mut self) {
        SkiaFontManager::set_default_font_family_name("Arial");
        clear_font_state();
    }
}

/// `UseOnlyTestFont`: Roboto registered as "TestFont" and made the default family; the returned guard restores
/// the state (`finally { RestoreFontState(); }`).
fn use_only_test_font() -> RestoreFontState {
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    SkiaFontManager::set_default_font_family_name("TestFont");
    RestoreFontState
}

/// `MakeHheaTable`: a synthetic `hhea` table with only the fields read.
fn make_hhea_table(ascender: i16, descender: i16, line_gap: i16) -> Vec<u8> {
    let mut table = vec![0u8; 10];
    write_i16(&mut table, 4, ascender);
    write_i16(&mut table, 6, descender);
    write_i16(&mut table, 8, line_gap);
    table
}

/// `MakeOS2Table`: a synthetic `OS/2` table with only the fields read.
fn make_os2_table(
    version: u16,
    fs_selection: u16,
    typo_ascender: i16,
    typo_descender: i16,
    typo_line_gap: i16,
    win_ascent: u16,
    win_descent: u16,
) -> Vec<u8> {
    let mut table = vec![0u8; 78];
    write_i16(&mut table, 0, version as i16);
    write_i16(&mut table, 62, fs_selection as i16);
    write_i16(&mut table, 68, typo_ascender);
    write_i16(&mut table, 70, typo_descender);
    write_i16(&mut table, 72, typo_line_gap);
    write_i16(&mut table, 74, win_ascent as i16);
    write_i16(&mut table, 76, win_descent as i16);
    table
}

/// `WriteInt16`: a big-endian 16-bit value.
fn write_i16(table: &mut [u8], offset: usize, value: i16) {
    table[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

/// `BasicTests.SkiaFontMetrics`: `Trebuchet MS` at 50. The values are those of the font of Windows; elsewhere another
/// font takes its place.
#[test]
#[cfg_attr(not(windows), ignore = "Trebuchet MS is a font of Windows")]
fn skia_font_metrics() {
    let _serial = serial();
    let skia_metrics = SkiaTextMetrics;
    let m = skia_metrics.get_text_face_metrics("Trebuchet MS", 50.0, TextEffects::REGULAR).unwrap();
    println!(
        "Trebuchet MS 50: em {} ascent {} descent {} cap {} space {} line {} width {} height {}",
        m.em_height(),
        m.ascent(),
        m.descent(),
        m.cap_height(),
        m.space_width(),
        m.recommended_line_spacing(),
        m.get_text_width("Hello, world  "),
        m.get_text_size("Hello, world").height
    );
    assert!(near(50.0, f64::from(m.em_height()), 0.1));
    assert!(near(46.95, f64::from(m.ascent()), 0.1));
    assert!(near(11.11, f64::from(m.descent()), 0.1));
    assert!(near(36.25, f64::from(m.cap_height()), 0.5));
    assert!(near(15.06, f64::from(m.space_width()), 0.1));
    assert!(near(58.05, f64::from(m.recommended_line_spacing()), 0.1));
    assert!(near(305.93, f64::from(m.get_text_width("Hello, world  ")), 0.1));
    assert!(near(58.06, f64::from(m.get_text_size("Hello, world").height), 0.1));
}

/// `BasicTests.IsTextFaceInstalled`.
#[test]
fn is_text_face_installed() {
    let _serial = serial();
    let skia_metrics = SkiaTextMetrics;
    assert!(skia_metrics.text_face_is_installed("Arial"));
    assert!(skia_metrics.text_face_is_installed("Times New Roman"));
    assert!(skia_metrics.text_face_is_installed("Arial Narrow"));
    // Fonts that come with Windows only.
    if cfg!(windows) {
        assert!(skia_metrics.text_face_is_installed("Leelawadee UI"));
        assert!(skia_metrics.text_face_is_installed("Leelawadee UI Semilight"));
        assert!(skia_metrics.text_face_is_installed("Bahnschrift"));
        assert!(skia_metrics.text_face_is_installed("Bahnschrift SemiBold"));
    }
    assert!(!skia_metrics.text_face_is_installed("Bahnschrift Bold Banana"));
    assert!(!skia_metrics.text_face_is_installed("Big Chicken"));
    assert!(!skia_metrics.text_face_is_installed("Tekton"));
}

/// `BasicTests.ShapedTypeface_Get_ReturnsSameInstance`.
#[test]
fn shaped_typeface_get_returns_same_instance() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let a = get_normal("Arial");
    let b = get_normal("Arial");
    assert!(Arc::ptr_eq(&a, &b));
    drop(b);
    drop(a);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.ShapedTypeface_Get_CaseInsensitive`.
#[test]
fn shaped_typeface_get_case_insensitive() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let lower = get_normal("arial");
    let upper = get_normal("ARIAL");
    assert!(Arc::ptr_eq(&lower, &upper));
    drop(upper);
    drop(lower);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.ShapedTypeface_Get_DifferentStylesAreDifferentInstances`.
#[test]
fn shaped_typeface_get_different_styles_are_different_instances() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let normal = get_normal("Arial");
    let bold = ShapedTypeface::get("Arial", style(BOLD, W_NORMAL, Slant::Upright)).unwrap();
    assert!(!Arc::ptr_eq(&normal, &bold));
    drop(bold);
    drop(normal);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.ShapedTypeface_CachedEntry_SurvivesDispose`.
#[test]
fn shaped_typeface_cached_entry_survives_dispose() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let first = get_normal("Arial");
    let first_weak = Arc::downgrade(&first);
    drop(first);

    // The entry is still cached, held by nobody else: Get returns the same instance.
    let second = get_normal("Arial");
    assert!(std::ptr::eq(first_weak.as_ptr(), Arc::as_ptr(&second)));

    // The typeface is still usable.
    assert!(second.has_glyph(u32::from('A')));

    drop(second);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.ShapedTypeface_ClearCache_RemovesUnusedOnly`.
#[test]
fn shaped_typeface_clear_cache_removes_unused_only() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let held = get_normal("Arial");
    let released = get_normal("Times New Roman");
    let released_weak = Arc::downgrade(&released);
    drop(released);

    ShapedTypeface::clear_cache();

    // "held" is still the same cached instance.
    let held_again = get_normal("Arial");
    assert!(Arc::ptr_eq(&held, &held_again));

    // "Times New Roman" was cleared: a new Get creates a new instance.
    let new_tnr = get_normal("Times New Roman");
    assert!(!std::ptr::eq(released_weak.as_ptr(), Arc::as_ptr(&new_tnr)));

    drop(held_again);
    drop(held);
    drop(new_tnr);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.ShapedTypeface_FromTypeface_NotCached`.
#[test]
fn shaped_typeface_from_typeface_not_cached() {
    let _serial = serial();
    ShapedTypeface::clear_cache();
    let sk_typeface = sk::FontMgr::new().legacy_make_typeface(Some("Arial"), sk::FontStyle::normal()).unwrap();
    let from_tf = ShapedTypeface::from_typeface(sk_typeface).unwrap();

    // Usable.
    assert!(from_tf.has_glyph(u32::from('A')));

    // Not the cached instance.
    let cached = get_normal("Arial");
    assert!(!Arc::ptr_eq(&from_tf, &cached));

    drop(from_tf);
    drop(cached);
    ShapedTypeface::clear_cache();
}

/// `BasicTests.FontMatch_ExactMatch`.
#[test]
fn font_match_exact_match() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(BOLD, W_NORMAL, Slant::Upright, "Roboto-Bold.ttf");
    assert_eq!(weight_of(&create_test_typeface(NORMAL, W_NORMAL, Slant::Upright)), NORMAL);
    assert_eq!(weight_of(&create_test_typeface(BOLD, W_NORMAL, Slant::Upright)), BOLD);
    clear_font_state();
}

/// `BasicTests.FontMatch_FamilyNotFound`: an unregistered family falls through to the system fonts.
#[test]
fn font_match_family_not_found() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    let typeface =
        SkiaFontManager::create_typeface("NonExistentFamily", style(NORMAL, W_NORMAL, Slant::Upright)).unwrap();
    // Arial (the default fallback), not Roboto.
    assert_ne!(typeface.family_name(), "Roboto");
    clear_font_state();
}

/// `BasicTests.FontMatch_CaseInsensitiveFamily`.
#[test]
fn font_match_case_insensitive_family() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    let lower = SkiaFontManager::create_typeface("testfont", style(NORMAL, W_NORMAL, Slant::Upright)).unwrap();
    assert_eq!(lower.family_name(), "Roboto");
    let upper = SkiaFontManager::create_typeface("TESTFONT", style(NORMAL, W_NORMAL, Slant::Upright)).unwrap();
    assert_eq!(upper.family_name(), "Roboto");
    clear_font_state();
}

/// `BasicTests.FontMatch_Weight400_Tries500First`.
#[test]
fn font_match_weight400_tries500_first() {
    let _serial = serial();
    clear_font_state();
    add_test_font(LIGHT, W_NORMAL, Slant::Upright, "Roboto-Light.ttf");
    add_test_font(MEDIUM, W_NORMAL, Slant::Upright, "Roboto-Medium.ttf");
    assert_eq!(weight_of(&create_test_typeface(NORMAL, W_NORMAL, Slant::Upright)), MEDIUM);
    clear_font_state();
}

/// `BasicTests.FontMatch_Weight500_Tries400First`.
#[test]
fn font_match_weight500_tries400_first() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(SEMI_BOLD, W_NORMAL, Slant::Upright, "Roboto-Bold.ttf");
    assert_eq!(weight_of(&create_test_typeface(MEDIUM, W_NORMAL, Slant::Upright)), NORMAL);
    clear_font_state();
}

/// `BasicTests.FontMatch_WeightBelow400_DescendingFirst`: ExtraLight (200) between Thin (100) and Light (300) takes
/// Thin; Roboto-Thin.ttf reports weight 250.
#[test]
fn font_match_weight_below400_descending_first() {
    let _serial = serial();
    clear_font_state();
    add_test_font(THIN, W_NORMAL, Slant::Upright, "Roboto-Thin.ttf");
    add_test_font(LIGHT, W_NORMAL, Slant::Upright, "Roboto-Light.ttf");
    assert_eq!(weight_of(&create_test_typeface(EXTRA_LIGHT, W_NORMAL, Slant::Upright)), 250);
    clear_font_state();
}

/// `BasicTests.FontMatch_WeightAbove500_AscendingFirst`.
#[test]
fn font_match_weight_above500_ascending_first() {
    let _serial = serial();
    clear_font_state();
    add_test_font(BOLD, W_NORMAL, Slant::Upright, "Roboto-Bold.ttf");
    add_test_font(BLACK, W_NORMAL, Slant::Upright, "Roboto-Black.ttf");
    assert_eq!(weight_of(&create_test_typeface(EXTRA_BOLD, W_NORMAL, Slant::Upright)), BLACK);
    clear_font_state();
}

/// `BasicTests.FontMatch_WeightAbove500_FallsBackDescending`.
#[test]
fn font_match_weight_above500_falls_back_descending() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    assert_eq!(weight_of(&create_test_typeface(BOLD, W_NORMAL, Slant::Upright)), NORMAL);
    clear_font_state();
}

/// `BasicTests.FontMatch_SlantItalicFallsToUpright`.
#[test]
fn font_match_slant_italic_falls_to_upright() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    assert_eq!(slant_of(&create_test_typeface(NORMAL, W_NORMAL, Slant::Italic)), Slant::Upright);
    clear_font_state();
}

/// `BasicTests.FontMatch_SlantItalicExactMatch`.
#[test]
fn font_match_slant_italic_exact_match() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(NORMAL, W_NORMAL, Slant::Italic, "Roboto-Italic.ttf");
    assert_eq!(slant_of(&create_test_typeface(NORMAL, W_NORMAL, Slant::Italic)), Slant::Italic);
    clear_font_state();
}

/// `BasicTests.FontMatch_WidthNormalPrefersNarrower`: the Condensed slot (Roboto-Regular.ttf, weight 400) wins.
#[test]
fn font_match_width_normal_prefers_narrower() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_CONDENSED, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(NORMAL, W_EXPANDED, Slant::Upright, "Roboto-Bold.ttf");
    assert_eq!(
        weight_of(&create_test_typeface(NORMAL, W_NORMAL, Slant::Upright)),
        400,
        "Should select the Condensed variant (Roboto-Regular.ttf)"
    );
    clear_font_state();
}

/// `BasicTests.FontMatch_WidthExpandedPrefersWider`: the UltraExpanded slot (Roboto-Bold.ttf, weight 700) wins.
#[test]
fn font_match_width_expanded_prefers_wider() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_CONDENSED, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(NORMAL, W_ULTRA_EXPANDED, Slant::Upright, "Roboto-Bold.ttf");
    assert_eq!(
        weight_of(&create_test_typeface(NORMAL, W_SEMI_EXPANDED, Slant::Upright)),
        700,
        "Should select the UltraExpanded variant (Roboto-Bold.ttf)"
    );
    clear_font_state();
}

/// `BasicTests.FontMatch_CombinedMatching`.
#[test]
fn font_match_combined_matching() {
    let _serial = serial();
    clear_font_state();
    add_test_font(NORMAL, W_NORMAL, Slant::Upright, "Roboto-Regular.ttf");
    add_test_font(NORMAL, W_NORMAL, Slant::Italic, "Roboto-Italic.ttf");
    add_test_font(BOLD, W_NORMAL, Slant::Upright, "Roboto-Bold.ttf");
    add_test_font(BOLD, W_NORMAL, Slant::Italic, "Roboto-BoldItalic.ttf");

    // SemiBold (600) italic: italic variants, then ascending above 600: Bold.
    let typeface = create_test_typeface(SEMI_BOLD, W_NORMAL, Slant::Italic);
    assert_eq!(weight_of(&typeface), BOLD);
    assert_eq!(slant_of(&typeface), Slant::Italic);

    // Medium (500) upright: upright variants, then 400.
    let typeface = create_test_typeface(MEDIUM, W_NORMAL, Slant::Upright);
    assert_eq!(weight_of(&typeface), NORMAL);
    assert_eq!(slant_of(&typeface), Slant::Upright);

    clear_font_state();
}

/// `BasicTests.FontMatch_SingleVariant_AlwaysReturned`.
#[test]
fn font_match_single_variant_always_returned() {
    let _serial = serial();
    clear_font_state();
    add_test_font(LIGHT, W_NORMAL, Slant::Upright, "Roboto-Light.ttf");
    assert_eq!(weight_of(&create_test_typeface(BLACK, W_EXPANDED, Slant::Italic)), LIGHT);
    clear_font_state();
}

/// `BasicTests.FontVerticalMetrics_ReadsWindowsFieldsFromRealFont`: Roboto has three ascents (sTypo 1536, hhea
/// 1900, usWin 1946 at 2048 units per em); the Windows one is used.
#[test]
fn font_vertical_metrics_reads_windows_fields_from_real_font() {
    let _serial = serial();
    let bytes = std::fs::read(font_path("Roboto-Regular.ttf")).unwrap();
    let typeface = sk::FontMgr::new().new_from_data(sk::Data::new_copy(&bytes), None).unwrap();
    let metrics = FontVerticalMetrics::from_typeface(&typeface);

    assert_eq!(typeface.units_per_em(), Some(2048));

    // usWinAscent 1946 / 2048, usWinDescent 512 / 2048.
    assert!(near(1946.0 / 2048.0, f64::from(metrics.ascent), 0.000001));
    assert!(near(512.0 / 2048.0, f64::from(metrics.descent), 0.000001));

    // hhea lineGap is 0 and the win cell (2458) is taller than the hhea cell (2400): leading floors at 0.
    assert!(near(0.0, f64::from(metrics.leading), 0.000001));

    // At em height 1000, the value Windows produces.
    assert!(near(950.1953, f64::from(metrics.ascent * 1000.0), 0.001));
}

/// `BasicTests.FontVerticalMetrics_UsesTypoMetricsWhenFlagSet` (modelled on Source Sans 3).
#[test]
fn font_vertical_metrics_uses_typo_metrics_when_flag_set() {
    let _serial = serial();
    let os2 = make_os2_table(4, 0x00C0, 1024, -400, 0, 934, 288);
    let hhea = make_hhea_table(1024, -400, 0);
    let metrics = FontVerticalMetrics::from_tables(Some(&os2), Some(&hhea), 1000);
    assert!(near(1.024, f64::from(metrics.ascent), 0.000001));
    assert!(near(0.400, f64::from(metrics.descent), 0.000001));
    assert!(near(0.000, f64::from(metrics.leading), 0.000001));
}

/// `BasicTests.FontVerticalMetrics_LeadingAbsorbsWinCellGrowth` (Calibri and Arial).
#[test]
fn font_vertical_metrics_leading_absorbs_win_cell_growth() {
    let _serial = serial();
    let calibri = FontVerticalMetrics::from_tables(
        Some(&make_os2_table(3, 0x0040, 1536, -512, 452, 1950, 550)),
        Some(&make_hhea_table(1536, -512, 452)),
        2048,
    );
    assert!(near(1950.0 / 2048.0, f64::from(calibri.ascent), 0.000001));
    assert!(near(0.0, f64::from(calibri.leading), 0.000001));

    let arial = FontVerticalMetrics::from_tables(
        Some(&make_os2_table(3, 0x0040, 1491, -431, 307, 1854, 434)),
        Some(&make_hhea_table(1854, -434, 67)),
        2048,
    );
    assert!(near(1854.0 / 2048.0, f64::from(arial.ascent), 0.000001));
    assert!(near(67.0 / 2048.0, f64::from(arial.leading), 0.000001));
}

/// `BasicTests.FontVerticalMetrics_FallsBackToHheaWithoutOS2` (no table, a short table, version 0xFFFF).
#[test]
fn font_vertical_metrics_falls_back_to_hhea_without_os2() {
    let _serial = serial();
    let hhea = make_hhea_table(800, -200, 100);

    let no_table = FontVerticalMetrics::from_tables(None, Some(&hhea), 1000);
    assert!(near(0.8, f64::from(no_table.ascent), 0.000001));
    assert!(near(0.2, f64::from(no_table.descent), 0.000001));
    assert!(near(0.1, f64::from(no_table.leading), 0.000001));

    let short_table = FontVerticalMetrics::from_tables(Some(&[0u8; 20]), Some(&hhea), 1000);
    assert!(near(0.8, f64::from(short_table.ascent), 0.000001));

    let bad_version =
        FontVerticalMetrics::from_tables(Some(&make_os2_table(0xFFFF, 0, 1, 1, 1, 1, 1)), Some(&hhea), 1000);
    assert!(near(0.8, f64::from(bad_version.ascent), 0.000001));
}

/// `BasicTests.SkiaFont_MetricsComeFromFontTables`.
#[test]
fn skia_font_metrics_come_from_font_tables() {
    let _serial = serial();
    let _restore = use_only_test_font();
    let text_metrics = SkiaTextMetrics;
    let metrics = text_metrics.get_text_face_metrics("TestFont", 1000.0, TextEffects::REGULAR).unwrap();
    assert!(near(950.1953, f64::from(metrics.ascent()), 0.001));
    assert!(near(250.0, f64::from(metrics.descent()), 0.001));
    // ascent + descent + leading, with leading 0 for Roboto.
    assert!(near(1200.1953, f64::from(metrics.recommended_line_spacing()), 0.001));
}

/// `BasicTests.SkiaFont_DrawnBaselineMatchesAscent`: the glyph baseline is one ascent below the top-left origin.
#[test]
fn skia_font_drawn_baseline_matches_ascent() {
    let _serial = serial();
    let _restore = use_only_test_font();
    let skia_font = SkiaFont::new("TestFont", 1000.0, TextEffects::REGULAR).unwrap();
    let glyphs =
        skia_font.enhanced_typeface().get_glyph_positions("A", sk::Point::new(0.0, 0.0), skia_font.em_height());
    assert_eq!(glyphs.len(), 1);
    assert!(near(f64::from(skia_font.ascent()), f64::from(glyphs[0].position.y), 0.001));
}
