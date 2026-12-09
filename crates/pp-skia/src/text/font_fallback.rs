//! `ComplexScripts` and `FontFallbackResolver` (`Map_SkiaStd/FontFallback.cs`): the scripts that OpenType cannot
//! render from the character map alone, and the font fallback of the platform (`SKFontManager.MatchCharacter`:
//! DirectWrite's system fallback on Windows, CoreText on macOS, fontconfig on Linux).

use super::font_manager::{FaceStyle, with_font_mgr};
use super::shaped_typeface::ShapedTypeface;
use rustybuzz::{Script, UnicodeBuffer, script};
use skia_safe as sk;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

/// The `GSUB` table tag.
const TAG_GSUB: sk::typeface::FontTableTag = 0x4753_5542;
/// The `GPOS` table tag.
const TAG_GPOS: sk::typeface::FontTableTag = 0x4750_4F53;
/// No script that needs the layout tables has code points below U+0600 (Arabic is the lowest).
const LOWEST_COMPLEX_CODEPOINT: u32 = 0x0600;

/// A 4-byte OpenType tag, big-endian (`MakeTag`).
const fn make_tag(tag: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*tag)
}

/// Knowledge about the scripts that need the `GSUB`/`GPOS` tables of a font (`ComplexScripts`): cursive joining
/// (Arabic, Syriac), reordering and conjuncts (Indic scripts), dependent vowels (Khmer, Myanmar). The table of
/// required tags follows Avalonia's `FontFallbackScriptHints`; Indic and Myanmar scripts have a modern and a
/// legacy tag, and either is enough.
#[derive(Debug, Clone, Copy, Default)]
pub struct ComplexScripts;

impl ComplexScripts {
    /// `MayRequireLayoutTables`: false is definitive (no script lookup needed); true means
    /// [`ComplexScripts::try_get_required_tags`] should be consulted.
    pub fn may_require_layout_tables(codepoint: u32) -> bool {
        codepoint >= LOWEST_COMPLEX_CODEPOINT
    }

    /// `TryGetRequiredTags`: the (primary, secondary) script tags a font must declare to shape a script, `None`
    /// for scripts that render from the character map alone.
    pub fn try_get_required_tags(s: Script) -> Option<(u32, u32)> {
        let single = |tag: &[u8; 4]| Some((make_tag(tag), make_tag(tag)));
        let pair = |a: &[u8; 4], b: &[u8; 4]| Some((make_tag(a), make_tag(b)));
        match s {
            _ if s == script::ARABIC => single(b"arab"),
            _ if s == script::SYRIAC => single(b"syrc"),
            _ if s == script::MONGOLIAN => single(b"mong"),
            _ if s == script::THAANA => single(b"thaa"),
            _ if s == script::KHMER => single(b"khmr"),
            _ if s == script::TIBETAN => single(b"tibt"),
            _ if s == script::SINHALA => single(b"sinh"),
            _ if s == script::DEVANAGARI => pair(b"dev2", b"deva"),
            _ if s == script::BENGALI => pair(b"bng2", b"beng"),
            _ if s == script::GURMUKHI => pair(b"gur2", b"guru"),
            _ if s == script::GUJARATI => pair(b"gjr2", b"gujr"),
            _ if s == script::ORIYA => pair(b"ory2", b"orya"),
            _ if s == script::TAMIL => pair(b"tml2", b"taml"),
            _ if s == script::TELUGU => pair(b"tel2", b"telu"),
            _ if s == script::KANNADA => pair(b"knd2", b"knda"),
            _ if s == script::MALAYALAM => pair(b"mlm2", b"mlym"),
            _ if s == script::MYANMAR => pair(b"mym2", b"mymr"),
            _ => None,
        }
    }

    /// The script of a code point as HarfBuzz reports it (`UnicodeFunctions.Default.GetScript`). Taken from the
    /// segment guess of a one-character buffer: a common or inherited character gives `Zzzz` (unknown), which,
    /// like the C# `Common`, needs no layout table.
    pub fn script_of(codepoint: char) -> Script {
        let mut buffer = UnicodeBuffer::new();
        buffer.add(codepoint, 0);
        buffer.guess_segment_properties();
        buffer.script()
    }

    /// `ReadDeclaredScriptTags`: the script tags of the `GSUB` and `GPOS` tables of a typeface (empty without
    /// either table).
    pub fn read_declared_script_tags(typeface: &sk::Typeface) -> HashSet<u32> {
        let mut tags = HashSet::new();
        for tag in [TAG_GSUB, TAG_GPOS] {
            if let Some(table) = typeface.copy_table_data(tag) {
                add_script_tags_from_table(table.as_bytes(), &mut tags);
            }
        }
        tags
    }
}

/// `AddScriptTagsFromTable`: the script tags of the `ScriptList` of a `GSUB` or `GPOS` table; a malformed or
/// truncated table adds nothing.
fn add_script_tags_from_table(table: &[u8], tags: &mut HashSet<u32>) {
    let read_u16 = |offset: usize| usize::from(u16::from_be_bytes([table[offset], table[offset + 1]]));
    if table.len() < 10 {
        return;
    }
    let script_list_offset = read_u16(4);
    if script_list_offset == 0 || script_list_offset + 2 > table.len() {
        return;
    }
    let script_count = read_u16(script_list_offset);
    let records_start = script_list_offset + 2;
    if records_start + script_count * 6 > table.len() {
        return;
    }
    for i in 0..script_count {
        let o = records_start + i * 6;
        tags.insert(u32::from_be_bytes([table[o], table[o + 1], table[o + 2], table[o + 3]]));
    }
}

/// The key of a resolved fallback: code point, family, style and language.
type FallbackKey = (u32, String, FaceStyle, String);

/// The cache of resolved fallbacks; `None` records that the platform has no font for the code point.
static CACHE: LazyLock<Mutex<HashMap<FallbackKey, Option<Arc<ShapedTypeface>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The language tag handed to the platform (`language`); `None` is the default.
static LANGUAGE: Mutex<Option<String>> = Mutex::new(None);

/// Locks the cache.
fn cache() -> MutexGuard<'static, HashMap<FallbackKey, Option<Arc<ShapedTypeface>>>> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The font fallback of the platform (`FontFallbackResolver`). The private fonts of
/// [`crate::text::SkiaFontManager`] are not considered (the platform cannot see them).
#[derive(Debug, Clone, Copy, Default)]
pub struct FontFallbackResolver;

impl FontFallbackResolver {
    /// `Language`: the BCP-47 language tag handed to the platform (it decides Han unification).
    ///
    /// Deviation: the C# default (`null`) is the current UI culture of .NET; Rust has no UI culture, so the
    /// default is the empty string, which gives the platform no hint (Skia's DirectWrite manager then uses the
    /// user's default locale).
    pub fn language() -> String {
        LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner).clone().unwrap_or_default()
    }

    /// Sets the language tag (`Language = value`); `None` restores the default.
    pub fn set_language(language: Option<&str>) {
        *LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner) = language.map(str::to_string);
    }

    /// `Resolve`: a typeface that can render the code point, matched to the requested family and style, or
    /// `None` if the platform has none (the caller then renders `.notdef`). The instance belongs to the
    /// [`ShapedTypeface`] cache.
    pub fn resolve(codepoint: char, family_name: &str, style: FaceStyle) -> Option<Arc<ShapedTypeface>> {
        let language = FontFallbackResolver::language();
        let key: FallbackKey = (u32::from(codepoint), family_name.to_string(), style, language);
        if let Some(entry) = cache().get(&key) {
            return entry.clone();
        }
        let resolved = FontFallbackResolver::match_character(codepoint, family_name, style, &key.3);
        // Another thread may have resolved the same key meanwhile: the cached entry wins.
        cache().entry(key).or_insert(resolved).clone()
    }

    /// `Match`: asks the platform for a typeface covering the code point and caches it as a [`ShapedTypeface`].
    ///
    /// Deviation: `skia-safe` takes the family name as a string, so an empty family is passed as "" where the C#
    /// code passes `null`.
    fn match_character(
        codepoint: char,
        family_name: &str,
        style: FaceStyle,
        language: &str,
    ) -> Option<Arc<ShapedTypeface>> {
        let bcp47: Vec<&str> = if language.is_empty() { Vec::new() } else { vec![language] };
        let character = i32::try_from(u32::from(codepoint)).ok()?;
        let matched =
            with_font_mgr(|mgr| mgr.match_family_style_character(family_name, style.to_sk(), &bcp47, character))?;
        ShapedTypeface::get_or_add(matched).ok()
    }

    /// `ClearCache`: drops every cached fallback (and so the reference each holds); called by
    /// [`ShapedTypeface::clear_cache`].
    pub(crate) fn clear_cache() {
        cache().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_and_tags() {
        assert!(!ComplexScripts::may_require_layout_tables(u32::from('A')));
        assert_eq!(ComplexScripts::script_of('\u{0627}'), script::ARABIC);
        assert_eq!(
            ComplexScripts::try_get_required_tags(ComplexScripts::script_of('\u{0915}')),
            Some((make_tag(b"dev2"), make_tag(b"deva")))
        );
        assert_eq!(ComplexScripts::try_get_required_tags(ComplexScripts::script_of('A')), None);
        assert_eq!(ComplexScripts::try_get_required_tags(ComplexScripts::script_of(' ')), None);
    }

    #[test]
    fn script_list_parsing() {
        // version, ScriptList at 10, two records "arab" and "latn".
        let mut table = vec![0, 1, 0, 0, 0, 10, 0, 0, 0, 0];
        table.extend_from_slice(&[0, 2]);
        table.extend_from_slice(b"arab");
        table.extend_from_slice(&[0, 0]);
        table.extend_from_slice(b"latn");
        table.extend_from_slice(&[0, 0]);
        let mut tags = HashSet::new();
        add_script_tags_from_table(&table, &mut tags);
        assert!(tags.contains(&make_tag(b"arab")) && tags.contains(&make_tag(b"latn")));
        let mut none = HashSet::new();
        add_script_tags_from_table(&table[..14], &mut none);
        assert!(none.is_empty());
    }
}
