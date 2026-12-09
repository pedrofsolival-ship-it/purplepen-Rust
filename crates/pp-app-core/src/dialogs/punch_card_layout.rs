//! `PunchCardLayoutDialogViewModel`: the number of boxes of a punch card and the order in which they are filled.

use pp_core::event_db::PunchcardFormat;

/// `PunchCardLayoutDialogViewModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchCardLayoutDialogViewModel {
    /// `BoxesDown`.
    pub boxes_down: i32,
    /// `BoxesAcross`.
    pub boxes_across: i32,
    /// `IsOrderLRBT`.
    pub is_order_lrbt: bool,
    /// `IsOrderLRTB`.
    pub is_order_lrtb: bool,
    /// `IsOrderRLTB`.
    pub is_order_rltb: bool,
    /// `IsOrderRLBT`.
    pub is_order_rlbt: bool,
}

impl Default for PunchCardLayoutDialogViewModel {
    fn default() -> Self {
        PunchCardLayoutDialogViewModel {
            boxes_down: 3,
            boxes_across: 8,
            is_order_lrbt: false,
            is_order_lrtb: false,
            is_order_rltb: false,
            is_order_rlbt: false,
        }
    }
}

impl PunchCardLayoutDialogViewModel {
    /// `PunchcardFormat` (getter): the order stays as the default of the format when no option is chosen.
    pub fn punchcard_format(&self) -> PunchcardFormat {
        let mut format =
            PunchcardFormat { boxes_down: self.boxes_down, boxes_across: self.boxes_across, ..Default::default() };
        let order = if self.is_order_lrtb {
            Some((true, true))
        } else if self.is_order_lrbt {
            Some((true, false))
        } else if self.is_order_rltb {
            Some((false, true))
        } else if self.is_order_rlbt {
            Some((false, false))
        } else {
            None
        };
        if let Some((left_to_right, top_to_bottom)) = order {
            format.left_to_right = left_to_right;
            format.top_to_bottom = top_to_bottom;
        }
        format
    }

    /// `PunchcardFormat` (setter).
    pub fn set_punchcard_format(&mut self, value: &PunchcardFormat) {
        self.boxes_down = value.boxes_down;
        self.boxes_across = value.boxes_across;
        self.is_order_lrbt = value.left_to_right && !value.top_to_bottom;
        self.is_order_lrtb = value.left_to_right && value.top_to_bottom;
        self.is_order_rltb = !value.left_to_right && value.top_to_bottom;
        self.is_order_rlbt = !value.left_to_right && !value.top_to_bottom;
    }
}
