//! `PunchPatternDialogViewModel`: the pattern of punch holes of each control code.

use super::PunchCardLayoutDialogViewModel;
use pp_core::appearance::punchcard_appearance;
use pp_core::event_db::{PunchPattern, PunchcardFormat};
use pp_core::util::compare_codes;
use pp_dotnet::dictionary::Dictionary;

/// `PunchCodeItem`: a code of the list and whether it has a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchCodeItem {
    /// `Code`.
    pub code: String,
    /// `HasPattern`.
    pub has_pattern: bool,
}

/// `PunchPatternDialogViewModel`. The grid of dots (`Dots`, a `bool[,]`) is a [`PunchPattern`] of the grid
/// size; the selected code is the index of the item in `code_items`.
#[derive(Debug, Clone, Default)]
pub struct PunchPatternDialogViewModel {
    patterns: Dictionary<String, Option<PunchPattern>>,
    code_items: Vec<PunchCodeItem>,
    selected_index: Option<usize>,
    dots: Option<PunchPattern>,
    /// `PunchcardFormat`.
    pub punchcard_format: Option<PunchcardFormat>,
}

/// `IsDotsEmpty`.
fn is_dots_empty(dots: Option<&PunchPattern>) -> bool {
    dots.is_none_or(|d| !d.dots.iter().any(|dot| *dot))
}

impl PunchPatternDialogViewModel {
    /// `CodeItems`.
    pub fn code_items(&self) -> &[PunchCodeItem] {
        &self.code_items
    }

    /// `SelectedCodeItem`: the index in `code_items`.
    pub fn selected_code_item(&self) -> Option<usize> {
        self.selected_index
    }

    /// The code of the selected item.
    fn selected_code(&self) -> Option<String> {
        self.selected_index.and_then(|i| self.code_items.get(i)).map(|item| item.code.clone())
    }

    /// Sets `SelectedCodeItem` (`OnSelectedCodeItemChanged`): saves the pattern of the previous code and loads
    /// the one of the new code.
    pub fn set_selected_code_item(&mut self, index: Option<usize>) {
        let old = self.selected_code();
        self.change_selection(old, index);
    }

    fn change_selection(&mut self, old_code: Option<String>, index: Option<usize>) {
        if let Some(code) = old_code {
            self.save_pattern_for_code(&code);
        }
        self.selected_index = index;
        if let Some(code) = self.selected_code() {
            self.load_pattern_for_code(&code);
        }
    }

    /// `Dots`.
    pub fn dots(&self) -> Option<&PunchPattern> {
        self.dots.as_ref()
    }

    /// Sets `Dots` (`OnDotsChanged`): the selected code has a pattern when some dot is on.
    pub fn set_dots(&mut self, dots: Option<PunchPattern>) {
        let has_pattern = !is_dots_empty(dots.as_ref());
        self.dots = dots;
        if let Some(item) = self.selected_index.and_then(|i| self.code_items.get_mut(i)) {
            item.has_pattern = has_pattern;
        }
    }

    /// Turns a dot of the grid on or off (the interface replaces `Dots` by a changed copy).
    pub fn set_dot(&mut self, row: usize, column: usize, value: bool) {
        if let Some(mut dots) = self.dots.clone() {
            dots.set(row, column, value);
            self.set_dots(Some(dots));
        }
    }

    /// `AllPunchPatterns` (getter): saves the pattern being edited first.
    pub fn all_punch_patterns(&mut self) -> Dictionary<String, Option<PunchPattern>> {
        self.save_current_pattern();
        self.patterns.clone()
    }

    /// `AllPunchPatterns` (setter): the codes are sorted and the first one is selected.
    pub fn set_all_punch_patterns(&mut self, value: Dictionary<String, Option<PunchPattern>>) {
        let old_code = self.selected_code();
        self.patterns.clear();
        for (key, pattern) in value.iter() {
            self.patterns.insert(key.clone(), pattern.clone());
        }
        let mut codes: Vec<String> = self.patterns.keys().cloned().collect();
        codes.sort_by(|a, b| compare_codes(Some(a), Some(b)).cmp(&0));
        self.code_items = codes
            .into_iter()
            .map(|code| {
                let has_pattern = self.patterns.get(&code).is_some_and(Option::is_some);
                PunchCodeItem { code, has_pattern }
            })
            .collect();
        self.selected_index = None;
        if !self.code_items.is_empty() {
            self.change_selection(old_code, Some(0));
        }
    }

    fn save_current_pattern(&mut self) {
        if let Some(code) = self.selected_code() {
            self.save_pattern_for_code(&code);
        }
    }

    fn save_pattern_for_code(&mut self, code: &str) {
        let pattern = self.create_pattern_from_dots();
        let has_pattern = pattern.is_some();
        self.patterns.insert(code.to_string(), pattern);
        if let Some(item) = self.code_items.iter_mut().find(|item| item.code == code) {
            item.has_pattern = has_pattern;
        }
    }

    fn load_pattern_for_code(&mut self, code: &str) {
        let dots = match self.patterns.get(&code.to_string()).cloned().flatten() {
            Some(pattern) => pattern,
            None => PunchPattern::new(punchcard_appearance::GRID_SIZE as usize),
        };
        self.set_dots(Some(dots));
    }

    fn create_pattern_from_dots(&self) -> Option<PunchPattern> {
        let dots = self.dots.as_ref()?;
        let pattern = PunchPattern { size: dots.size, dots: dots.dots.clone() };
        if pattern.is_empty() { None } else { Some(pattern) }
    }

    /// `ShowFormatCommand`, first half: the view model of the layout dialog, set from the format.
    pub fn begin_show_format(&self) -> PunchCardLayoutDialogViewModel {
        let mut layout = PunchCardLayoutDialogViewModel::default();
        if let Some(format) = &self.punchcard_format {
            layout.set_punchcard_format(format);
        }
        layout
    }

    /// `ShowFormatCommand`, second half: takes the format of the layout dialog that the user accepted.
    pub fn end_show_format(&mut self, layout: &PunchCardLayoutDialogViewModel) {
        self.punchcard_format = Some(layout.punchcard_format());
    }
}
