//! Graphics base of Purple Pen, ported from `Graphics2D`, `Graphics2DStd` and `MapModel` of the C# code
//! (phase 3, batch 1 of the migration). It replaces the phase 2 stand-ins of `pp-core`.
//!
//! - [`geometry`]: `PointF`, `SizeF`, `RectangleF`, `Point`, `Size`, `Rectangle` and `Geometry.cs`.
//! - [`matrix`]: the affine `Matrix` (`double` elements, `float` points).
//! - [`bezier`], [`pair`], [`rect_set`], [`cmyk_color`], [`color`], [`version_number`], [`extension_methods`].
//! - [`fill_mode`], [`line_cap`], [`line_join`]: the drawing enumerations.
//! - [`matrix_util`], [`util`], [`graphics_util`], [`sym_color`]: the `MapModel` helpers that need no map.
//! - [`errors`]: the .NET exceptions as error values.
//! - [`graphics_target`], [`recording_graphics_target`], [`logging_graphics_target`] (batch 3): the `GraphicsTarget`
//!   trait of `IGraphicsTarget.cs` with its related types, the recording target of `RecordingGraphicsTarget.cs`,
//!   and a text-logging target for tests.
//! - [`pdf_writer`] (phase 4, batch 4.3): the `IPdfWriter` and `IPdfDocumentWriter` abstraction of PDF writing.
//!
//! Not in this batch: the OCAD input and output helpers of `Util.cs` (they need `FastBinaryReader` and the
//! code page encodings) and `Util.BezierFromPoints` (needs `SymPath`, batch 2).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod bezier;
pub mod cmyk_color;
pub mod color;
pub mod errors;
pub mod extension_methods;
pub mod fill_mode;
pub mod geometry;
pub mod graphics_bitmap_format;
pub mod graphics_target;
pub mod graphics_util;
pub mod line_cap;
pub mod line_join;
pub mod logging_graphics_target;
pub mod matrix;
pub mod matrix_util;
pub mod pair;
pub mod pdf_converter;
pub mod pdf_writer;
pub mod recording_graphics_target;
pub mod rect_set;
pub mod sym_color;
pub mod util;
pub mod version_number;
