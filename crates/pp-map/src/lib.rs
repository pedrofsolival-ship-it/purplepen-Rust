//! Map model of Purple Pen, ported from `MapModel` of the C# code (phase 3, batches 2 to 4a of the migration).
//!
//! - [`sym_path`]: `PointKind`, `SymPath` and `SymPathWithHoles` (`SymPath.cs`), and `Util.BezierFromPoints`,
//!   with their drawing entry points (batch 3).
//! - [`glyph`]: `Glyph` and its parts (`Glyph.cs`), with their drawing (batch 3).
//! - [`render_options`]: `RenderOptions`, `HighlightOptions` and `MapHitTestOptions` (from `Map.cs`).
//! - [`symbol`]: `Symbol` and its subclasses (`Symbol.cs`), the text and bitmap symbols included (batch 11b).
//! - [`sym_def`]: the symbol definitions (`SymDef.cs`, batch 4a), with `TextSymDef` (batch 11b).
//! - [`toolbox_icon`]: `ToolboxIcon` (`ToolboxIcon.cs`), the toolbox icon of a definition.
//! - [`ocad`]: the OCAD binary file layer, LZW compression, binary helpers, input and output descriptors and the XML reader (batch 5),
//!   and the importer, the encryption, `ReadFile` and the index reader (batch 6).
//! - [`openmapper`]: the Open Orienteering Mapper file structures and importer (batch 8).
//! - [`map`]: `Map` (`Map.cs`) with its undo manager, templates, drawing and the EPSG codes (batches 6 and 7).
//! - [`projection`]: `ProjectionUtil` (`MapProjection.cs`) over `proj4rs`, with the DotSpatial compatibility
//!   layer of decision D14a (batch 9).

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod glyph;
pub mod map;
pub mod ocad;
pub mod openmapper;
pub mod projection;
pub mod render_options;
pub mod sym_def;
pub mod sym_path;
pub mod symbol;
pub mod toolbox_icon;
