//! `LineJoinMode` of `Graphics2D/LineJoin.cs`.

/// The shape of the corners of a line (`LineJoinMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineJoinMode {
    /// Mitered corners, value 0.
    #[default]
    Miter = 0,
    /// Beveled corners, value 1.
    Bevel = 1,
    /// Round corners, value 2.
    Round = 2,
    /// Mitered corners clipped at the miter limit, value 3.
    MiterClipped = 3,
}
