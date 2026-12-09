//! `AddVariationDialogViewModel`: a fork or a loop at a control.

use pp_core::util::factorial;

/// `AddVariationDialogViewModel`.
#[derive(Debug, Clone, PartialEq)]
pub struct AddVariationDialogViewModel {
    /// A loop instead of a fork (`IsLoop`).
    pub is_loop: bool,
    /// The number of branches (`NumberOfBranches`), 2 by default.
    pub number_of_branches: i32,
}

impl Default for AddVariationDialogViewModel {
    fn default() -> Self {
        AddVariationDialogViewModel { is_loop: false, number_of_branches: 2 }
    }
}

impl AddVariationDialogViewModel {
    /// `BranchCounts`: the numbers of branches that can be chosen, 2 to 10.
    pub fn branch_counts() -> [i32; 9] {
        [2, 3, 4, 5, 6, 7, 8, 9, 10]
    }

    /// `LoopVisits`: the number of controls visited in a loop.
    pub fn loop_visits(&self) -> i32 {
        self.number_of_branches + 1
    }

    /// `LoopPaths`: the number of paths of a loop.
    pub fn loop_paths(&self) -> i64 {
        factorial(self.number_of_branches)
    }

    /// `RelayParticipants`: the numbers of relay participants (2 to 20) that the fork divides evenly, as text.
    pub fn relay_participants(&self) -> String {
        (2..=20)
            .filter(|i| self.number_of_branches != 0 && i % self.number_of_branches == 0)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}
