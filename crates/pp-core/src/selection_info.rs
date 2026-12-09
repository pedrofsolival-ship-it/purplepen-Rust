//! `SelectionInfo.cs` (phase 5, batch 5.2a): the information about the current selection that the selection
//! manager returns ([`SelectionInfo`]) and the kinds of selection ([`SelectionKind`]).

use crate::description_formatter::TextLineKind;
use crate::event_db::{ControlPoint, CourseControl, CourseDesignator, Special};
use crate::object_store::Id;
use crate::query_event::LegInsertionLoc;
use crate::symbol_db::Symbol;
use std::sync::Arc;

/// What is selected (`SelectionKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SelectionKind {
    /// Nothing.
    #[default]
    None,
    /// A control.
    Control,
    /// A special object.
    Special,
    /// A leg.
    Leg,
    /// The title of the description.
    Title,
    /// The secondary title of the description.
    SecondaryTitle,
    /// The header line of the description.
    Header,
    /// A text line of the description.
    TextLine,
    /// A line of the symbol key.
    Key,
    /// A map exchange or map flip at a control.
    MapExchangeOrFlipAtControl,
}

/// The information about the current selection (`SelectionInfo`).
#[derive(Debug, Clone)]
pub struct SelectionInfo {
    /// The designator of the active course and part, or all controls (`ActiveCourseDesignator`).
    pub active_course_designator: CourseDesignator,
    /// What is selected (`SelectionKind`).
    pub selection_kind: SelectionKind,
    /// The selected control, if any (`SelectedControl`).
    pub selected_control: Id<ControlPoint>,
    /// The selected course control, if any (`SelectedCourseControl`).
    pub selected_course_control: Id<CourseControl>,
    /// For a leg, the course control at the end of the leg (`SelectedCourseControl2`).
    pub selected_course_control2: Id<CourseControl>,
    /// For a leg, which insertion location to use (`LegInsertionLoc`).
    pub leg_insertion_loc: LegInsertionLoc,
    /// The selected special, if any (`SelectedSpecial`).
    pub selected_special: Id<Special>,
    /// The symbol of the selected line of the key (`SelectedKeySymbol`).
    pub selected_key_symbol: Option<Arc<Symbol>>,
    /// The kind of the selected text line (`SelectedTextLineKind`).
    pub selected_text_line_kind: TextLineKind,
}

impl Default for SelectionInfo {
    /// Nothing selected in the all controls view.
    fn default() -> SelectionInfo {
        SelectionInfo {
            active_course_designator: CourseDesignator::all_controls(),
            selection_kind: SelectionKind::None,
            selected_control: Id::none(),
            selected_course_control: Id::none(),
            selected_course_control2: Id::none(),
            leg_insertion_loc: LegInsertionLoc::Normal,
            selected_special: Id::none(),
            selected_key_symbol: None,
            selected_text_line_kind: TextLineKind::None,
        }
    }
}
