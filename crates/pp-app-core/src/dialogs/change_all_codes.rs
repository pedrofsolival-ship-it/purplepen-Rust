//! `ChangeAllCodesDialogViewModel`: the codes of all the controls.

use crate::SharedController;
use pp_core::event_db::ControlPoint;
use pp_core::object_store::Id;
use pp_core::query_event::is_legal_control_code;

/// A row of the grid (`CodeRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRow {
    /// The control (`Key`).
    pub key: Id<ControlPoint>,
    /// The code before the dialog (`OldCode`).
    pub old_code: Option<String>,
    /// The code being edited (`NewCode`).
    pub new_code: Option<String>,
}

impl CodeRow {
    /// A row for a control (`new CodeRow(key, oldCode)`).
    pub fn new(key: Id<ControlPoint>, old_code: Option<String>) -> CodeRow {
        CodeRow { key, new_code: old_code.clone(), old_code }
    }

    /// `IsChanged`.
    pub fn is_changed(&self) -> bool {
        self.new_code != self.old_code
    }
}

/// `ChangeAllCodesDialogViewModel`.
#[derive(Clone, Default)]
pub struct ChangeAllCodesDialogViewModel {
    /// The controller, for the event (`EventDB`).
    pub controller: Option<SharedController>,
    /// `Rows`.
    pub rows: Vec<CodeRow>,
}

impl ChangeAllCodesDialogViewModel {
    /// `Codes` (get): each control and its new code.
    pub fn codes(&self) -> Vec<(Id<ControlPoint>, Option<String>)> {
        self.rows.iter().map(|r| (r.key, r.new_code.clone())).collect()
    }

    /// `Codes` (set).
    pub fn set_codes(&mut self, value: Vec<(Id<ControlPoint>, Option<String>)>) {
        self.rows = value.into_iter().map(|(key, code)| CodeRow::new(key, code)).collect();
    }

    /// `FindIllegalCode`: the index of the first illegal code and the reason.
    pub fn find_illegal_code(&self) -> Option<(usize, &'static str)> {
        for (index, row) in self.rows.iter().enumerate() {
            let (legal, reason) = is_legal_control_code(row.new_code.as_deref());
            if !legal {
                return Some((index, reason.unwrap_or_default()));
            }
        }
        None
    }

    /// `FindDuplicateCode`: the index of the first row whose code (compared ordinally) was already used.
    pub fn find_duplicate_code(&self) -> Option<usize> {
        let mut seen = std::collections::HashSet::new();
        for (index, row) in self.rows.iter().enumerate() {
            if !seen.insert(row.new_code.clone().unwrap_or_default()) {
                return Some(index);
            }
        }
        None
    }
}
