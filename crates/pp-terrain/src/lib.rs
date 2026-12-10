//! Terrain model of Purple Pen, ported from `PurplePen-LEVE/src/TerrainModel` (C#).
//!
//! The model turns the contour lines of an orienteering map into a planar network of faces, gives each
//! contour a relative level, builds a height surface and measures the climb along course legs.
//!
//! Coordinates are in mm on paper with Y up, as in the C# map model. Values that the C# code keeps in
//! single precision (`PointF`, `RectangleF`) are kept as `f32` where they are stored and widened to
//! `f64` for computation, as the C# code does.
//!
//! The equivalence with the C# program is checked by `tests/equivalence.rs` against the frozen
//! reference results in `rust/reference/out/sample/terrain` (decision D3).

pub mod crossval;
/// The seeded .NET `System.Random`, now in the shared crate `pp-dotnet`.
pub use pp_dotnet::random as dotnet_random;
pub mod error;
pub mod export;
pub mod geom;
pub mod ground;
pub mod inventory;
pub mod layers;
pub mod legs;
pub mod levels;
pub mod map_source;
pub mod model;
pub mod network;
pub mod noding;
pub mod outline;
pub mod polygonize;
pub mod roles;
pub mod surface;
pub mod tps;

pub use error::Error;
