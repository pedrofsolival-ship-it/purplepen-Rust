//! The simple enums of `EventDB.cs`.

/// The different kinds of control points (`ControlPointKind`). The order of the variants determines the order of
/// sorting for the all controls view and the score course view, so [`Ord`] follows the C# numeric values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ControlPointKind {
    /// No kind (the default value).
    #[default]
    None,
    /// Map issue point (actually, the start of the marked route to the start).
    MapIssue,
    /// A start point.
    Start,
    /// A map exchange (that is not a control).
    MapExchange,
    /// A normal control point.
    Normal,
    /// A finish point.
    Finish,
    /// A crossing point.
    CrossingPoint,
}

/// Where a map issue point is (`MapIssueKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum MapIssueKind {
    /// Not a map issue point (the default value).
    #[default]
    None,
    /// Map issue at the beginning of the marked route to the start.
    Beginning,
    /// Map issue in the middle of the marked route (marked by `Leg.flagStartStop`).
    Middle,
    /// Map issue at the start triangle.
    End,
}

/// The different kinds of courses (`CourseKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum CourseKind {
    /// A normal course.
    #[default]
    Normal,
    /// A score course.
    Score,
}

/// The different kinds of control labelling (`ControlLabelKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ControlLabelKind {
    /// Control number only.
    #[default]
    Sequence,
    /// Control code only.
    Code,
    /// Control number and code.
    SequenceAndCode,
    /// Number and score.
    SequenceAndScore,
    /// Control code and score.
    CodeAndScore,
    /// Score only.
    Score,
}

/// The different kinds of control descriptions (`DescriptionKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum DescriptionKind {
    /// Symbolic only (standard).
    #[default]
    Symbols,
    /// Text only.
    Text,
    /// Symbols and text.
    SymbolsAndText,
}
