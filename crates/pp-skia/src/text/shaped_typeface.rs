//! `ShapedTypeface` (`Map_SkiaStd/EnhancedTypeface.cs`): a Skia typeface together with its HarfBuzz face
//! (`rustybuzz`, the equivalent of `SkiaSharp.HarfBuzz`), its vertical metrics and the script tags of its layout
//! tables, cached by family name and style.
//!
//! Mapping of the C# reference counting:
//!
//! - an instance is shared as an [`Arc`]; `Dispose` is dropping the `Arc`. The C# reference count of a cached
//!   entry is the number of `Arc`s held outside the cache (the strong count minus the cache's own);
//! - [`ShapedTypeface::get`] and [`ShapedTypeface::get_or_add`] return the cached instance (same `Arc`
//!   allocation, so `Assert.AreSame` is [`Arc::ptr_eq`]);
//! - [`ShapedTypeface::clear_cache`] first empties the fallback cache ([`crate::text::FontFallbackResolver`]),
//!   then removes the entries that nobody else holds; their resources are released when the last `Arc` goes;
//! - [`ShapedTypeface::from_typeface`] returns an instance that is not cached.
//!
//! Deviation (no `unsafe`, no self-referencing crate): a `rustybuzz::Face` borrows the font data, so the data of
//! every face is interned for the life of the process ([`intern_font_data`]): equal data is stored once, however
//! often a typeface is created again (the C# `HBBlob` wraps the stream and is released with the face).

use super::font_fallback::{ComplexScripts, FontFallbackResolver};
use super::font_manager::{FaceStyle, SkiaFontManager};
use super::vertical_metrics::FontVerticalMetrics;
use pp_graphics::graphics_target::{GraphicsError, GraphicsResult};
use skia_safe as sk;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};

/// The interned font data by (length, hash): the distinct contents with that key.
type FontDataStore = HashMap<(usize, u64), Vec<&'static [u8]>>;

/// The interned font data.
static FONT_DATA: LazyLock<Mutex<FontDataStore>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Keeps font data for the life of the process and returns it; equal data is stored once.
pub fn intern_font_data(bytes: Vec<u8>) -> &'static [u8] {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let key = (bytes.len(), hasher.finish());
    let mut store = FONT_DATA.lock().unwrap_or_else(PoisonError::into_inner);
    let same = store.entry(key).or_default();
    if let Some(existing) = same.iter().find(|d| **d == bytes.as_slice()) {
        return existing;
    }
    let leaked: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    same.push(leaked);
    leaked
}

/// The key of the cache: the family name in upper case and the style.
type CacheKey = (String, FaceStyle);

/// The cache of shaped typefaces (`cache`).
static CACHE: LazyLock<Mutex<HashMap<CacheKey, Arc<ShapedTypeface>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Locks the cache.
fn cache() -> MutexGuard<'static, HashMap<CacheKey, Arc<ShapedTypeface>>> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A typeface with its HarfBuzz face (`ShapedTypeface`).
pub struct ShapedTypeface {
    /// The Skia typeface (`Typeface`).
    typeface: sk::Typeface,
    /// The vertical metrics from the font tables (`VerticalMetrics`); never `SKFont.Metrics`, which differs
    /// between platforms.
    vertical_metrics: FontVerticalMetrics,
    /// The HarfBuzz face of the font data (`HBFace`/`HBFont`, scaled to design units).
    face: rustybuzz::Face<'static>,
    /// The font data (`fontStream`): the whole collection for a face of a `.ttc`.
    data: &'static [u8],
    /// The index of the face in the data (`ttcIndex`).
    ttc_index: u32,
    /// The design units per em of the typeface (`HBFace.UnitsPerEm = Typeface.UnitsPerEm`).
    units_per_em: i32,
    /// The OpenType script tags of the `GSUB` and `GPOS` tables, read on first use (`declaredScriptTags`).
    declared_script_tags: OnceLock<HashSet<u32>>,
    /// Whether the instance is managed by the cache (`isCached`).
    cached: bool,
}

impl std::fmt::Debug for ShapedTypeface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShapedTypeface")
            .field("family_name", &self.typeface.family_name())
            .field("style", &FaceStyle::of_typeface(&self.typeface))
            .field("ttc_index", &self.ttc_index)
            .field("units_per_em", &self.units_per_em)
            .field("cached", &self.cached)
            .finish()
    }
}

impl ShapedTypeface {
    /// The constructor of a typeface (both C# constructors end here): reads the font data of the typeface
    /// (`OpenStream`, with the face index of a collection) and builds the HarfBuzz face of that face.
    fn build(typeface: sk::Typeface, cached: bool) -> GraphicsResult<ShapedTypeface> {
        let vertical_metrics = FontVerticalMetrics::from_typeface(&typeface);
        let (bytes, ttc_index) = typeface.to_font_bytes().ok_or_else(|| {
            GraphicsError::InvalidOperation(format!("cannot read the font data of {}", typeface.family_name()))
        })?;
        let data = intern_font_data(bytes);
        let face = rustybuzz::Face::from_slice(data, ttc_index).ok_or_else(|| {
            GraphicsError::InvalidOperation(format!("cannot parse the font data of {}", typeface.family_name()))
        })?;
        let units_per_em = typeface.units_per_em().unwrap_or_else(|| face.units_per_em());
        Ok(ShapedTypeface {
            typeface,
            vertical_metrics,
            face,
            data,
            ttc_index,
            units_per_em,
            declared_script_tags: OnceLock::new(),
            cached,
        })
    }

    /// `Get`: the cached instance for a family name (any case) and style, created with
    /// [`SkiaFontManager::create_typeface`] the first time.
    pub fn get(family_name: &str, style: FaceStyle) -> GraphicsResult<Arc<ShapedTypeface>> {
        let key = (family_name.to_uppercase(), style);
        if let Some(entry) = cache().get(&key) {
            return Ok(Arc::clone(entry));
        }
        let typeface = SkiaFontManager::create_typeface(family_name, style)?;
        let candidate = Arc::new(ShapedTypeface::build(typeface, true)?);
        // Another thread may have cached an equivalent face meanwhile: that one wins.
        Ok(Arc::clone(cache().entry(key).or_insert(candidate)))
    }

    /// `FromTypeface`: an instance that is not cached, owning the typeface.
    pub fn from_typeface(typeface: sk::Typeface) -> GraphicsResult<Arc<ShapedTypeface>> {
        Ok(Arc::new(ShapedTypeface::build(typeface, false)?))
    }

    /// `GetOrAdd`: the cached instance for a typeface already resolved (a fallback typeface), cached under the
    /// typeface's own family name and style, so that a later [`ShapedTypeface::get`] of that family finds it.
    pub fn get_or_add(typeface: sk::Typeface) -> GraphicsResult<Arc<ShapedTypeface>> {
        let key = (typeface.family_name().to_uppercase(), FaceStyle::of_typeface(&typeface));
        if let Some(entry) = cache().get(&key) {
            return Ok(Arc::clone(entry));
        }
        let candidate = Arc::new(ShapedTypeface::build(typeface, true)?);
        Ok(Arc::clone(cache().entry(key).or_insert(candidate)))
    }

    /// `TryGetCached`: the cached instance for a family name and style, without resolving the name if it is not
    /// cached. The returned `Arc` is a reference while it is held (the C# call does not count one).
    pub fn try_get_cached(family_name: &str, style: FaceStyle) -> Option<Arc<ShapedTypeface>> {
        cache().get(&(family_name.to_uppercase(), style)).cloned()
    }

    /// `ClearCache`: drops the fallback cache, then removes the cached entries that nobody holds.
    pub fn clear_cache() {
        FontFallbackResolver::clear_cache();
        cache().retain(|_, entry| Arc::strong_count(entry) > 1);
    }

    /// The Skia typeface (`Typeface`).
    pub fn typeface(&self) -> &sk::Typeface {
        &self.typeface
    }

    /// The vertical metrics in em units (`VerticalMetrics`).
    pub fn vertical_metrics(&self) -> FontVerticalMetrics {
        self.vertical_metrics
    }

    /// The HarfBuzz face (`HBFace`, `HBFont`).
    pub fn hb_face(&self) -> &rustybuzz::Face<'static> {
        &self.face
    }

    /// The design units per em (`HBFace.UnitsPerEm`).
    pub fn units_per_em(&self) -> i32 {
        self.units_per_em
    }

    /// Whether the instance is managed by the cache.
    pub fn is_cached(&self) -> bool {
        self.cached
    }

    /// `FontDataCollectionIndex`: the index of the face in [`ShapedTypeface::get_font_data`] (0 unless the data
    /// is a collection).
    pub fn font_data_collection_index(&self) -> u32 {
        self.ttc_index
    }

    /// `GetFontData`: a copy of the font data (the whole collection for a face of a `.ttc`).
    pub fn get_font_data(&self) -> Vec<u8> {
        self.data.to_vec()
    }

    /// `HasGlyph`: whether the typeface maps the code point to a glyph other than `.notdef`.
    pub fn has_glyph(&self, codepoint: u32) -> bool {
        i32::try_from(codepoint).is_ok_and(|c| self.typeface.unichar_to_glyph(c) != 0)
    }

    /// `CanShapeScript`: true for scripts that need nothing from the layout tables; for the complex scripts of
    /// [`ComplexScripts`], whether the font declares one of their script tags in `GSUB` or `GPOS`.
    pub fn can_shape_script(&self, script: rustybuzz::Script) -> bool {
        let Some((primary, secondary)) = ComplexScripts::try_get_required_tags(script) else {
            return true;
        };
        let tags = self.declared_script_tags.get_or_init(|| ComplexScripts::read_declared_script_tags(&self.typeface));
        tags.contains(&primary) || tags.contains(&secondary)
    }
}
