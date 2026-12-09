//! `SkiaFontManager` (`Map_SkiaStd/EnhancedTypeface.cs`): private font files registered by family and style, the
//! system fonts of Skia's font manager with the parsing of style suffixes in family names ("Arial Narrow Bold",
//! "Segoe UI Light"), the CSS Fonts Level 3 (section 5.2) matching of the private fonts, and the default family
//! used when nothing matches.
//!
//! The C# class is static with a lock; here the state is a process-wide mutex and the functions are associated
//! functions of the unit type [`SkiaFontManager`]. The system font manager is Skia's (DirectWrite on Windows, as
//! `SKFontManager.Default` of SkiaSharp), one per thread because `FontMgr` is not `Sync`.

use pp_graphics::graphics_target::{GraphicsError, GraphicsResult, TextEffects};
use skia_safe as sk;
use skia_safe::font_style::{Slant, Weight, Width};
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

/// A font style: weight (100 to 1000, `SKFontStyleWeight`), width (1 to 9, `SKFontStyleWidth`) and slant
/// (`SKFontStyleSlant`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FaceStyle {
    /// The weight (400 normal, 700 bold).
    pub weight: i32,
    /// The width (5 normal, 3 condensed).
    pub width: i32,
    /// The slant.
    pub slant: Slant,
}

impl Hash for FaceStyle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.weight.hash(state);
        self.width.hash(state);
        (self.slant as i32).hash(state);
    }
}

impl FaceStyle {
    /// A style from its three parts.
    pub fn new(weight: i32, width: i32, slant: Slant) -> FaceStyle {
        FaceStyle { weight, width, slant }
    }

    /// Normal weight, normal width, upright.
    pub fn normal() -> FaceStyle {
        FaceStyle::new(*Weight::NORMAL, *Width::NORMAL, Slant::Upright)
    }

    /// The style of text effects (`SkiaFont.GetSKFontStyleWeight` and `GetSKFontStyleSlant`, normal width).
    pub fn from_effects(effects: TextEffects) -> FaceStyle {
        let weight = if effects.contains(TextEffects::BOLD) { *Weight::BOLD } else { *Weight::NORMAL };
        let slant = if effects.contains(TextEffects::ITALIC) { Slant::Italic } else { Slant::Upright };
        FaceStyle::new(weight, *Width::NORMAL, slant)
    }

    /// The style of a typeface (`typeface.FontWeight`, `FontWidth`, `FontSlant`).
    pub fn of_typeface(typeface: &sk::Typeface) -> FaceStyle {
        let style = typeface.font_style();
        FaceStyle::new(*style.weight(), *style.width(), style.slant())
    }

    /// The Skia font style.
    pub fn to_sk(self) -> sk::FontStyle {
        sk::FontStyle::new(Weight::from(self.weight), Width::from(self.width), self.slant)
    }
}

thread_local! {
    /// The system font manager of this thread (`SKFontManager.Default`).
    static FONT_MGR: sk::FontMgr = sk::FontMgr::new();
}

/// Runs a function with the system font manager of the thread.
pub(crate) fn with_font_mgr<R>(f: impl FnOnce(&sk::FontMgr) -> R) -> R {
    FONT_MGR.with(f)
}

/// `string.Equals(a, b, StringComparison.OrdinalIgnoreCase)`, approximated by comparing the upper-case forms.
pub(crate) fn eq_ignore_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_uppercase() == b.to_uppercase()
}

/// `SKTypeface.FromFamilyName(familyName, weight, width, slant)`: Skia's legacy matching, which returns the
/// platform default typeface when the family is not found (`None` only without any font).
pub(crate) fn typeface_from_family_name(family_name: Option<&str>, style: FaceStyle) -> Option<sk::Typeface> {
    with_font_mgr(|mgr| mgr.legacy_make_typeface(family_name, style.to_sk()))
}

/// `SKTypeface.FromFile(path)`: the first face of a font file, `None` if it cannot be read.
pub(crate) fn typeface_from_file(path: &Path) -> Option<sk::Typeface> {
    let bytes = std::fs::read(path).ok()?;
    with_font_mgr(|mgr| mgr.new_from_data(sk::Data::new_copy(&bytes), None))
}

/// The family name of Skia's default typeface (`skiaDefaultFont.FamilyName`): Skia falls back to it when its
/// matching finds nothing, which [`is_good_family_name_match`] detects.
static SKIA_DEFAULT_FAMILY: LazyLock<Option<String>> =
    LazyLock::new(|| typeface_from_family_name(None, FaceStyle::normal()).map(|t| t.family_name()));

/// The kind of a style suffix of a family name (`SuffixKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SuffixKind {
    /// A weight suffix ("Bold").
    Weight,
    /// A width suffix ("Condensed").
    Width,
    /// A slant suffix ("Italic").
    Slant,
}

/// A style suffix of a family name (`SuffixEntry`).
#[derive(Debug, Clone, Copy)]
struct SuffixEntry {
    /// The suffix.
    suffix: &'static str,
    /// What it sets.
    kind: SuffixKind,
    /// The value it sets (weight, width or `Slant as i32`).
    value: i32,
    /// Whether it is the suffix used to name a style in [`SkiaFontManager::get_font_families`].
    default_suffix: bool,
}

/// `BuildSuffixTable`: the suffixes, longest first (a stable sort, as `OrderByDescending`), so "Extra Bold" is
/// tried before "Bold".
static ALL_SUFFIXES: LazyLock<Vec<SuffixEntry>> = LazyLock::new(|| {
    use SuffixKind::{Slant as S, Weight as W, Width as D};
    let entry = |suffix, kind, value, default_suffix| SuffixEntry { suffix, kind, value, default_suffix };
    let mut entries = vec![
        entry("Extra Black", W, 950, false),
        entry("ExtraBlack", W, 950, true),
        entry("Ultra Black", W, 950, false),
        entry("UltraBlack", W, 950, false),
        entry("Black", W, 900, true),
        entry("Heavy", W, 900, false),
        entry("Extra Bold", W, 800, false),
        entry("ExtraBold", W, 800, true),
        entry("Ultra Bold", W, 800, false),
        entry("UltraBold", W, 800, false),
        entry("Bold", W, 700, true),
        entry("Semi Bold", W, 600, false),
        entry("SemiBold", W, 600, true),
        entry("Semibold", W, 600, false),
        entry("Demi Bold", W, 600, false),
        entry("DemiBold", W, 600, false),
        entry("Demibold", W, 600, false),
        entry("Medium", W, 500, true),
        entry("Light", W, 300, true),
        entry("Semi Light", W, 350, false),
        entry("SemiLight", W, 350, true),
        entry("Semilight", W, 350, false),
        entry("Extra Light", W, 200, false),
        entry("ExtraLight", W, 200, true),
        entry("Ultra Light", W, 200, false),
        entry("UltraLight", W, 200, false),
        entry("Thin", W, 100, true),
        entry("Hairline", W, 100, false),
        entry("Ultra Condensed", D, 1, false),
        entry("UltraCondensed", D, 1, true),
        entry("Extra Condensed", D, 2, false),
        entry("ExtraCondensed", D, 2, true),
        entry("Condensed", D, 3, true),
        entry("Narrow", D, 3, false),
        entry("Compressed", D, 3, false),
        entry("Semi Condensed", D, 4, false),
        entry("SemiCondensed", D, 4, true),
        entry("Semi Expanded", D, 6, false),
        entry("SemiExpanded", D, 6, true),
        entry("Expanded", D, 7, false),
        entry("Wide", D, 7, true),
        entry("Extra Expanded", D, 8, false),
        entry("ExtraExpanded", D, 8, true),
        entry("Ultra Expanded", D, 9, false),
        entry("UltraExpanded", D, 9, true),
        entry("Italic", S, Slant::Italic as i32, true),
        entry("Oblique", S, Slant::Oblique as i32, true),
    ];
    entries.sort_by_key(|e| std::cmp::Reverse(e.suffix.len()));
    entries
});

/// The slant of a suffix value.
fn slant_of(value: i32) -> Slant {
    if value == Slant::Italic as i32 {
        Slant::Italic
    } else if value == Slant::Oblique as i32 {
        Slant::Oblique
    } else {
        Slant::Upright
    }
}

/// `GetDefaultSuffix`: the default suffix of a kind and value, if any.
fn default_suffix(kind: SuffixKind, value: i32) -> Option<&'static str> {
    ALL_SUFFIXES.iter().find(|e| e.kind == kind && e.value == value && e.default_suffix).map(|e| e.suffix)
}

/// The key of a private font (`FontKey`; the family name compares case-sensitively, as the C# struct).
#[derive(Debug, Clone, PartialEq, Eq)]
struct FontKey {
    /// The family name it was registered under.
    family_name: String,
    /// The style it was registered under.
    style: FaceStyle,
}

/// The state of the font manager (the static fields of `SkiaFontManager`).
#[derive(Debug)]
struct ManagerState {
    /// The private font files in registration order (`privateTypeFace`; a C# `Dictionary` without removals
    /// enumerates in insertion order, which the matching relies on).
    private_fonts: Vec<(FontKey, PathBuf)>,
    /// The family used when nothing matches (`defaultFontFamilyName`, "Arial" by default).
    default_family: String,
}

impl ManagerState {
    /// Registers a path under a key unless the key is already registered.
    fn add(&mut self, key: FontKey, path: PathBuf) {
        if !self.private_fonts.iter().any(|(k, _)| *k == key) {
            self.private_fonts.push((key, path));
        }
    }
}

/// The state, shared by the whole process.
static STATE: LazyLock<Mutex<ManagerState>> =
    LazyLock::new(|| Mutex::new(ManagerState { private_fonts: Vec::new(), default_family: "Arial".to_string() }));

/// Locks the state (a poisoned lock is taken over: the state stays consistent between calls).
fn state() -> MutexGuard<'static, ManagerState> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The private fonts and system fonts of Purple Pen (`SkiaFontManager`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SkiaFontManager;

impl SkiaFontManager {
    /// `AddFontFile`: registers a font file for a family and style; a later request for that family uses it.
    ///
    /// Deviation: the C# code makes the path absolute (`Path.GetFullPath`), and for a missing file calls
    /// `Debug.Fail` and returns; here a missing file is an error ([`GraphicsError::Argument`]) and nothing is
    /// registered.
    pub fn add_font_file(family_name: &str, style: FaceStyle, font_file_path: &Path) -> GraphicsResult<()> {
        let path = std::path::absolute(font_file_path).unwrap_or_else(|_| font_file_path.to_path_buf());
        if !path.is_file() {
            return Err(GraphicsError::Argument(format!("Font path doesn't exist: {}", path.display())));
        }
        state().add(FontKey { family_name: family_name.to_string(), style }, path);
        Ok(())
    }

    /// `SetDefaultFontFamilyName`: the family used when a requested family matches no private or system font
    /// ("Arial" until set).
    pub fn set_default_font_family_name(family_name: &str) {
        state().default_family = family_name.to_string();
    }

    /// The family used when nothing matches.
    pub fn default_font_family_name() -> String {
        state().default_family.clone()
    }

    /// `CreateTypeface`: a typeface for a family and style, from the private fonts (CSS matching), then the
    /// system fonts (with suffix parsing), then the default family, then whatever Skia returns for the default
    /// family. Not cached (the cache is [`crate::text::ShapedTypeface`]). An error only when Skia has no font
    /// at all.
    pub fn create_typeface(family_name: &str, style: FaceStyle) -> GraphicsResult<sk::Typeface> {
        let mut st = state();
        create_typeface_locked(&mut st, family_name, style)
            .ok_or_else(|| GraphicsError::InvalidOperation(format!("no typeface available for {family_name}")))
    }

    /// `FontFamilyIsInstalled`: a private family (any case) or a system family (with suffix parsing).
    pub fn font_family_is_installed(family_name: &str) -> bool {
        let st = state();
        if st.private_fonts.iter().any(|(k, _)| eq_ignore_case(&k.family_name, family_name)) {
            return true;
        }
        try_get_typeface_locked(&st, family_name, FaceStyle::normal(), false).is_some()
    }

    /// `FontVariantIsInstalled`: whether the variant of the text effects is installed (private and system fonts,
    /// or only system fonts with `ignore_private_fonts`): bold needs weight 700 or more, regular 300 to 500;
    /// italic needs a slanted face, regular an upright one.
    pub fn font_variant_is_installed(family_name: &str, text_effects: TextEffects, ignore_private_fonts: bool) -> bool {
        let st = state();
        let style = FaceStyle::from_effects(text_effects);
        let Some(typeface) = try_get_typeface_locked(&st, family_name, style, ignore_private_fonts) else {
            return false;
        };
        let actual = FaceStyle::of_typeface(&typeface);
        let bold_ok = if text_effects.contains(TextEffects::BOLD) {
            actual.weight >= *Weight::BOLD
        } else {
            actual.weight <= *Weight::MEDIUM && actual.weight >= *Weight::LIGHT
        };
        let italic_ok = if text_effects.contains(TextEffects::ITALIC) {
            actual.slant != Slant::Upright
        } else {
            actual.slant == Slant::Upright
        };
        bold_ok && italic_ok
    }

    /// `TryGetTypefaceFromNameAndStyle`: like `SKTypeface.FromFamilyName`, but style suffixes of the name
    /// ("Segoe UI Light", "Arial Narrow Bold Italic") override the given style, `None` is returned instead of a
    /// platform default, and the private fonts count unless `ignore_private_fonts`.
    pub fn try_get_typeface_from_name_and_style(
        family_name: &str,
        style: FaceStyle,
        ignore_private_fonts: bool,
    ) -> Option<sk::Typeface> {
        let st = state();
        try_get_typeface_locked(&st, family_name, style, ignore_private_fonts)
    }

    /// `GetFontFamilies`: the private family names and, for each system family, one name per style with the
    /// default weight suffix (except 400 and 700) and width suffix (except 5), suffixes being left out when all
    /// styles of the family share the value; without duplicates (any case), sorted ignoring case.
    pub fn get_font_families() -> Vec<String> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut names: Vec<String> = Vec::new();
        let mut add = |name: String| {
            if seen.insert(name.to_uppercase()) {
                names.push(name);
            }
        };
        let private: Vec<String> = state().private_fonts.iter().map(|(k, _)| k.family_name.clone()).collect();
        for name in private {
            add(name);
        }
        with_font_mgr(|mgr| {
            for family in mgr.family_names() {
                let mut style_set = mgr.match_family(&family);
                let count = style_set.count();
                let styles: Vec<(i32, i32)> = (0..count)
                    .map(|i| {
                        let (style, _) = style_set.style(i);
                        (*style.weight(), *style.width())
                    })
                    .collect();
                let all_same_weight = styles.iter().all(|s| s.0 == styles[0].0);
                let all_same_width = styles.iter().all(|s| s.1 == styles[0].1);
                for &(weight, width) in &styles {
                    let mut name = family.clone();
                    if !all_same_weight
                        && weight != *Weight::NORMAL
                        && weight != *Weight::BOLD
                        && let Some(suffix) = default_suffix(SuffixKind::Weight, weight)
                    {
                        name.push(' ');
                        name.push_str(suffix);
                    }
                    if !all_same_width
                        && width != *Width::NORMAL
                        && let Some(suffix) = default_suffix(SuffixKind::Width, width)
                    {
                        name.push(' ');
                        name.push_str(suffix);
                    }
                    add(name);
                }
            }
        });
        names.sort_by_key(|n| n.to_uppercase());
        names
    }

    /// `ClearPrivateFonts`: forgets every registered font file (for test isolation).
    pub fn clear_private_fonts() {
        state().private_fonts.clear();
    }
}

/// `CreateTypeface` with the state locked (the C# lock is reentrant; here the state is passed down).
fn create_typeface_locked(st: &mut ManagerState, family_name: &str, style: FaceStyle) -> Option<sk::Typeface> {
    // A registered file that cannot be read (the C# `Debug.Assert`) goes on with the system fonts.
    if let Some(path) = find_best_private_font_match(st, family_name, style)
        && let Some(typeface) = typeface_from_file(&path)
    {
        // If the family name is not the one in the font, register the font under its own name and style too, so
        // that the font can be found again from the typeface.
        let actual_family = typeface.family_name();
        if !eq_ignore_case(&actual_family, family_name) {
            let key = FontKey { family_name: actual_family, style: FaceStyle::of_typeface(&typeface) };
            st.add(key, path);
        }
        return Some(typeface);
    }

    let mut typeface = try_get_typeface_locked(st, family_name, style, false);

    if typeface.is_none() && family_name != st.default_family {
        // OCAD falls back to the default family (usually Arial), not to the platform default.
        let default_family = st.default_family.clone();
        typeface = create_typeface_locked(st, &default_family, style);
    }

    // Even the default family was not found (the C# `Debug.Fail`): whatever Skia returns for it.
    typeface.or_else(|| typeface_from_family_name(Some(&st.default_family), style))
}

/// `TryGetTypefaceFromNameAndStyle` with the state locked.
fn try_get_typeface_locked(
    st: &ManagerState,
    family_name: &str,
    style: FaceStyle,
    ignore_private_fonts: bool,
) -> Option<sk::Typeface> {
    // The full name as is first.
    if let Some(typeface) = create_typeface_from_system_or_private(st, family_name, style, ignore_private_fonts) {
        return Some(typeface);
    }

    // Parse suffixes from the end of the name; the first one found of each kind wins.
    let mut base_name = family_name.trim().to_string();
    let (mut weight, mut width, mut slant): (Option<i32>, Option<i32>, Option<i32>) = (None, None, None);
    loop {
        let found = ALL_SUFFIXES.iter().find(|entry| ends_with_suffix(&base_name, entry.suffix));
        let Some(entry) = found else { break };
        match entry.kind {
            SuffixKind::Weight => {
                weight.get_or_insert(entry.value);
            }
            SuffixKind::Width => {
                width.get_or_insert(entry.value);
            }
            SuffixKind::Slant => {
                slant.get_or_insert(entry.value);
            }
        }
        let new_len = base_name.len() - entry.suffix.len() - 1;
        base_name.truncate(new_len);
        let trimmed_len = base_name.trim_end().len();
        base_name.truncate(trimmed_len);
        if base_name.is_empty() {
            break;
        }
    }

    if base_name.is_empty() {
        // The whole name was suffixes.
        return None;
    }

    let parsed = FaceStyle::new(
        weight.unwrap_or(style.weight),
        width.unwrap_or(style.width),
        slant.map_or(style.slant, slant_of),
    );
    create_typeface_from_system_or_private(st, &base_name, parsed, ignore_private_fonts)
}

/// `name.EndsWith(" " + suffix, StringComparison.OrdinalIgnoreCase)` (the suffixes are ASCII).
fn ends_with_suffix(name: &str, suffix: &str) -> bool {
    let needed = suffix.len() + 1;
    if name.len() < needed || !name.is_char_boundary(name.len() - needed) {
        return false;
    }
    let tail = &name[name.len() - needed..];
    tail.starts_with(' ') && tail[1..].eq_ignore_ascii_case(suffix)
}

/// `CreateTypefaceFromSystemOrPrivate`: a private font (unless ignored), else a system font that is a good match
/// for the family name; `None` instead of a platform default.
fn create_typeface_from_system_or_private(
    st: &ManagerState,
    family_name: &str,
    style: FaceStyle,
    ignore_private_fonts: bool,
) -> Option<sk::Typeface> {
    if !ignore_private_fonts && let Some(path) = find_best_private_font_match(st, family_name, style) {
        return typeface_from_file(&path);
    }
    let typeface = typeface_from_family_name(Some(family_name), style)?;
    is_good_family_name_match(family_name, &typeface).then_some(typeface)
}

/// `IsGoodFamilyNameMatch`: the same family name (any case), or a family the platform knows that is not Skia's
/// default fallback family.
fn is_good_family_name_match(requested_family: &str, result: &sk::Typeface) -> bool {
    let result_family = result.family_name();
    if eq_ignore_case(requested_family, &result_family) {
        return true;
    }
    if with_font_mgr(|mgr| mgr.match_family(requested_family).count()) == 0 {
        return false;
    }
    SKIA_DEFAULT_FAMILY.as_deref() != Some(result_family.as_str())
}

/// `FindBestPrivateFontMatch`: the path of the registered font that best matches the family (any case) and
/// style, narrowing by width, then slant, then weight (CSS Fonts Level 3, section 5.2); `None` if the family has
/// no registered font.
fn find_best_private_font_match(st: &ManagerState, family_name: &str, style: FaceStyle) -> Option<PathBuf> {
    let candidates: Vec<&(FontKey, PathBuf)> =
        st.private_fonts.iter().filter(|(k, _)| eq_ignore_case(&k.family_name, family_name)).collect();
    if candidates.len() <= 1 {
        return candidates.first().map(|(_, p)| p.clone());
    }

    let candidates = narrow_by_width(candidates, style.width);
    if candidates.len() == 1 {
        return Some(candidates[0].1.clone());
    }

    let candidates = narrow_by_slant(candidates, style.slant);
    if candidates.len() == 1 {
        return Some(candidates[0].1.clone());
    }

    select_by_weight(&candidates, style.weight)
}

/// `NarrowByWidth`: the candidates of the best width: the exact one, else narrower first for normal and condensed
/// requests, wider first for expanded ones.
fn narrow_by_width(candidates: Vec<&(FontKey, PathBuf)>, requested: i32) -> Vec<&(FontKey, PathBuf)> {
    let widths: Vec<i32> = candidates.iter().map(|(k, _)| k.style.width).collect();
    let best = if widths.contains(&requested) {
        Some(requested)
    } else if requested <= *Width::NORMAL {
        largest_below(&widths, requested).or_else(|| smallest_above(&widths, requested))
    } else {
        smallest_above(&widths, requested).or_else(|| largest_below(&widths, requested))
    };
    match best {
        Some(width) => candidates.into_iter().filter(|(k, _)| k.style.width == width).collect(),
        None => candidates,
    }
}

/// `NarrowBySlant`: the candidates of the first available slant in the order of preference of the requested
/// slant (italic: italic, oblique, upright; oblique: oblique, italic, upright; upright: upright, oblique, italic).
fn narrow_by_slant(candidates: Vec<&(FontKey, PathBuf)>, requested: Slant) -> Vec<&(FontKey, PathBuf)> {
    let order = match requested {
        Slant::Italic => [Slant::Italic, Slant::Oblique, Slant::Upright],
        Slant::Oblique => [Slant::Oblique, Slant::Italic, Slant::Upright],
        _ => [Slant::Upright, Slant::Oblique, Slant::Italic],
    };
    for slant in order {
        let filtered: Vec<&(FontKey, PathBuf)> =
            candidates.iter().copied().filter(|(k, _)| k.style.slant == slant).collect();
        if !filtered.is_empty() {
            return filtered;
        }
    }
    candidates
}

/// `SelectByWeight`: the path of the best weight: exact; for 400, 500 then below 400 then above 500; for 500,
/// 400 then below 400 then above 500; below 400, descending then ascending; above 500, ascending then descending.
fn select_by_weight(candidates: &[&(FontKey, PathBuf)], requested: i32) -> Option<PathBuf> {
    let weights: Vec<i32> = candidates.iter().map(|(k, _)| k.style.weight).collect();
    // The first registered path of each weight.
    let path_of = |weight: i32| candidates.iter().find(|(k, _)| k.style.weight == weight).map(|(_, p)| p.clone());

    if let Some(path) = path_of(requested) {
        return Some(path);
    }
    let best = if requested == 400 || requested == 500 {
        let other = if requested == 400 { 500 } else { 400 };
        if let Some(path) = path_of(other) {
            return Some(path);
        }
        largest_below(&weights, 400).or_else(|| smallest_above(&weights, 500))
    } else if requested < 400 {
        largest_below(&weights, requested).or_else(|| smallest_above(&weights, requested))
    } else {
        smallest_above(&weights, requested).or_else(|| largest_below(&weights, requested))
    };
    best.and_then(path_of).or_else(|| candidates.first().map(|(_, p)| p.clone()))
}

/// `LargestBelow`: the largest value strictly below the target (the C# -1 is `None`).
fn largest_below(values: &[i32], target: i32) -> Option<i32> {
    values.iter().copied().filter(|&v| v < target && v > -1).max()
}

/// `SmallestAbove`: the smallest value strictly above the target (the C# -1 is `None`).
fn smallest_above(values: &[i32], target: i32) -> Option<i32> {
    values.iter().copied().filter(|&v| v > target).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_detection() {
        assert!(ends_with_suffix("Arial Narrow", "Narrow"));
        assert!(ends_with_suffix("Segoe UI semilight", "Semilight"));
        assert!(!ends_with_suffix("ArialNarrow", "Narrow"));
        assert!(!ends_with_suffix("Bold", "Bold"));
    }

    #[test]
    fn suffixes_longest_first() {
        let pos = |s: &str| ALL_SUFFIXES.iter().position(|e| e.suffix == s).unwrap();
        assert!(pos("Extra Bold") < pos("Bold"));
        assert_eq!(default_suffix(SuffixKind::Weight, 600), Some("SemiBold"));
        assert_eq!(default_suffix(SuffixKind::Width, 3), Some("Condensed"));
    }
}
