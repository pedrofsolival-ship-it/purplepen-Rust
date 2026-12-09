//! The Skia drawing back end of Purple Pen (`Map_SkiaStd` of the C# code, phase 3 batches 10 and 11a), on `skia-safe`
//! (decision D12), with text shaped by `rustybuzz`.
//!
//! - [`graphics_target`]: `Skia_GraphicsTarget` ([`SkiaGraphicsTarget`]), its pattern brush target
//!   ([`SkiaBrushTarget`]), `Skia_BitmapGraphicsTarget` ([`SkiaBitmapGraphicsTarget`]) and `SkiaColorConverter`
//!   ([`SkiaColorConverter`]).
//! - [`bitmap`]: `Skia_Bitmap`, `Skia_Image` and `Skia_Pixmap` as one type ([`SkiaBitmap`] with a
//!   [`SkiaBitmapKind`]), `SkiaBitmapGraphicsLoader` and `SkiaBitmapGraphicsTargetProvider`.
//! - [`bitmap_io`]: `BitmapIO`, `BitmapWithResolution` and `PixmapWithResolution` (format and resolution of
//!   image files, reading and writing).
//! - [`file_loader`]: `Skia_FileLoader` and `SkiaFileLoaderProvider` (the `FileLoader` of `pp-map`).
//! - [`text`]: `SkiaFont`, `Skia_TextMetrics`, `SkiaFontLoader`, `SkiaFontManager`, `ShapedTypeface`,
//!   `EnhancedTypeface`, font fallback and the vertical metrics of the font tables (batch 11a).
//! - [`test_support`]: the comparison with the C# baselines and the rendering helpers of the C# tests
//!   (`BitmapTestUtil`, `RenderingUtil`), for the tests of this crate and those ported later.
//!
//! The C# code compares with tolerance 0; the Skia of the C# code (m119) and of `skia-safe` 0.157 (m157) differ
//! slightly, so the comparisons here use the rule of phase 3: at most 0.5 % of the pixels may differ by more than
//! 16/255 in a channel ([`test_support::MAX_FRACTION`], [`test_support::THRESHOLD`]), or, for renderings drawn with
//! anti-aliasing and not displaced, 2 % (decision D21, [`test_support::MAX_FRACTION_ANTIALIASED`]).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod bitmap;
pub mod bitmap_io;
pub mod file_loader;
pub mod graphics_target;
mod legacy_aa;
mod octree;
pub mod test_support;
pub mod text;

pub use bitmap::{SkiaBitmap, SkiaBitmapGraphicsLoader, SkiaBitmapGraphicsTargetProvider, SkiaBitmapKind};
pub use bitmap_io::{BitmapWithResolution, PixmapWithResolution};
pub use file_loader::{SkiaFileLoader, SkiaFileLoaderProvider};
pub use graphics_target::{SkiaBitmapGraphicsTarget, SkiaBrushTarget, SkiaColorConverter, SkiaGraphicsTarget};
pub use skia_safe;
pub use text::{SkiaFont, SkiaFontLoader, SkiaFontManager, SkiaTextMetrics};
