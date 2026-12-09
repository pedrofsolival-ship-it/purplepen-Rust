//! `ChangeCourseOrderDialogViewModel`: the order of the courses.

use pp_core::controller::CourseOrderInfo;

/// A row of the list (`CourseOrderRow`): it keeps the whole record, so the hidden course id travels with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseOrderRow {
    info: CourseOrderInfo,
}

impl CourseOrderRow {
    /// A row for a course (`new CourseOrderRow(info)`).
    pub fn new(info: CourseOrderInfo) -> CourseOrderRow {
        CourseOrderRow { info }
    }

    /// `CourseName`.
    pub fn course_name(&self) -> &str {
        &self.info.course_name
    }

    /// `ToCourseOrderInfo`: the record with a sort order.
    pub fn to_course_order_info(&self, sort_order: i32) -> CourseOrderInfo {
        CourseOrderInfo { sort_order, ..self.info.clone() }
    }
}

/// `ChangeCourseOrderDialogViewModel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeCourseOrderDialogViewModel {
    /// `Rows`.
    pub rows: Vec<CourseOrderRow>,
    /// `SelectedIndex`, -1 for none.
    pub selected_index: i32,
}

impl Default for ChangeCourseOrderDialogViewModel {
    fn default() -> Self {
        ChangeCourseOrderDialogViewModel { rows: Vec::new(), selected_index: -1 }
    }
}

impl ChangeCourseOrderDialogViewModel {
    /// `CourseOrders` (get): the courses in the order of the rows, numbered from 1.
    pub fn course_orders(&self) -> Vec<CourseOrderInfo> {
        self.rows.iter().enumerate().map(|(index, row)| row.to_course_order_info(index as i32 + 1)).collect()
    }

    /// `CourseOrders` (set): the rows, sorted by their sort order.
    pub fn set_course_orders(&mut self, value: Vec<CourseOrderInfo>) {
        let mut sorted = value;
        sorted.sort_by_key(|info| info.sort_order); // stable, as `OrderBy`
        self.rows = sorted.into_iter().map(CourseOrderRow::new).collect();
    }

    /// `CanMoveUp`.
    pub fn can_move_up(&self) -> bool {
        self.selected_index > 0
    }

    /// `CanMoveDown`.
    pub fn can_move_down(&self) -> bool {
        self.selected_index >= 0 && (self.selected_index as usize) < self.rows.len().saturating_sub(1)
    }

    /// `MoveUpCommand`.
    pub fn move_up(&mut self) {
        if !self.can_move_up() {
            return;
        }
        let index = self.selected_index as usize;
        self.rows.swap(index, index - 1);
        self.selected_index = index as i32 - 1;
    }

    /// `MoveDownCommand`.
    pub fn move_down(&mut self) {
        if !self.can_move_down() {
            return;
        }
        let index = self.selected_index as usize;
        self.rows.swap(index, index + 1);
        self.selected_index = index as i32 + 1;
    }
}
