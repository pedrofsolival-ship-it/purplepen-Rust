//! `LineCapMode` of `Graphics2D/LineCap.cs`.

/// The shape of the ends of a line (`LineCapMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LineCapMode {
    /// Flat ends, value 0.
    #[default]
    Flat = 0,
    /// Square ends, value 1.
    Square = 1,
    /// Round ends, value 2.
    Round = 2,
}
