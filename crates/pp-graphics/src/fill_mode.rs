//! `AreaFillMode` of `Graphics2D/FillMode.cs`.

/// How the interior of a self-intersecting area is determined (`AreaFillMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AreaFillMode {
    /// Alternate (even-odd) fill, value 0.
    #[default]
    Alternate = 0,
    /// Winding (non-zero) fill, value 1.
    Winding = 1,
}
