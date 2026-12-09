//! `PunchPattern` and `PunchcardFormat`.

use crate::appearance::punchcard_appearance;

/// Largest punch pattern size accepted when loading a file (a real pattern is 5 to 10 dots wide); a larger value
/// is corrupt data whose dots array would abort the process.
pub const MAX_PUNCH_PATTERN_SIZE: usize = 1024;

/// The dots of a punch pattern, `size` by `size` (`PunchPattern`). Equality, like the C# `Equals`, compares the
/// size and the first `size * size` dots.
#[derive(Debug, Clone, Default)]
pub struct PunchPattern {
    /// Size of the punch pattern (for example 9 means 9x9) (`size`).
    pub size: usize,
    /// Dots of the pattern in row-major order: the dot of row `i` and column `j` is `dots[i * size + j]` (the C#
    /// `dots[i, j]`). Use [`PunchPattern::get`] and [`PunchPattern::set`].
    pub dots: Vec<bool>,
}

impl PunchPattern {
    /// Creates an empty (all dots off) pattern of the given size (`new PunchPattern()` with `size` and `dots`
    /// set).
    pub fn new(size: usize) -> PunchPattern {
        PunchPattern { size, dots: vec![false; size * size] }
    }

    /// The dot at row `i` and column `j` (`dots[i, j]`); false outside the grid.
    pub fn get(&self, i: usize, j: usize) -> bool {
        if i >= self.size || j >= self.size {
            return false;
        }
        self.dots.get(i * self.size + j).copied().unwrap_or(false)
    }

    /// Sets the dot at row `i` and column `j` (`dots[i, j] = value`); does nothing outside the grid.
    pub fn set(&mut self, i: usize, j: usize, value: bool) {
        if i < self.size
            && j < self.size
            && let Some(dot) = self.dots.get_mut(i * self.size + j)
        {
            *dot = value;
        }
    }

    /// Is the punch pattern empty (`IsEmpty`)?
    pub fn is_empty(&self) -> bool {
        (0..self.size).all(|i| (0..self.size).all(|j| !self.get(i, j)))
    }
}

impl PartialEq for PunchPattern {
    /// Same size and the same dots (`Equals`).
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && (0..self.size).all(|i| (0..self.size).all(|j| self.get(i, j) == other.get(i, j)))
    }
}

impl Eq for PunchPattern {}

/// The format of a punch card (`PunchcardFormat`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PunchcardFormat {
    /// Left-to-right or right-to-left (`leftToRight`).
    pub left_to_right: bool,
    /// Top-to-bottom or bottom-to-top (`topToBottom`).
    pub top_to_bottom: bool,
    /// Number of boxes across (`boxesAcross`).
    pub boxes_across: i32,
    /// Number of boxes down (`boxesDown`).
    pub boxes_down: i32,
}

impl Default for PunchcardFormat {
    /// The default format, from `PunchcardAppearance`.
    fn default() -> Self {
        PunchcardFormat {
            left_to_right: punchcard_appearance::DEFAULT_LEFT_TO_RIGHT,
            top_to_bottom: punchcard_appearance::DEFAULT_TOP_TO_BOTTOM,
            boxes_across: punchcard_appearance::DEFAULT_BOXES_ACROSS,
            boxes_down: punchcard_appearance::DEFAULT_BOXES_DOWN,
        }
    }
}
