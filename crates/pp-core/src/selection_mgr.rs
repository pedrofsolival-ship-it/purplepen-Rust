// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! `SelectionMgr.cs` (phase 5, batch 5.2a): the active course view (tab), the selection, and the course layout,
//! topology and description derived from them.
//!
//! Differences from the C# class, which keeps references to the event database, the symbol database and the
//! controller:
//! - [`SelectionMgr`] holds only its own state; the operations are on [`SelectionMgrRef`], which borrows the
//!   selection manager together with the document of the controller (event, symbol database, map display and
//!   services) and the user interface. The controller hands it out with
//!   [`crate::controller::Controller::selection_mgr`].
//! - The derived state is updated lazily, as in C# (`UpdateState` before each query, keyed by the change number);
//!   the queries therefore take `&mut self` and can fail with a [`ControllerError`] (the exceptions of C#).
//! - The active course view borrows the event, so it is not kept between calls: [`SelectionMgrRef::active_course_view`]
//!   creates it again from the active designator (the same view: a course view is a pure function of the event
//!   and the designator). The course layouts are shared ([`Arc`]).
//! - Before the first query the state is always computed (the C# relies on the change number of a new event
//!   being non-zero).

use crate::appearance::normal_course_appearance as nca;
use crate::controller::{ControllerError, UserInterface};
use crate::course_formatter::{self, CourseFormatterOptions};
use crate::course_layout::{CourseLayout, EXTRA_COURSE_COUNT};
use crate::course_obj::{CourseLayer, CourseObj, PointObjKind as PointKind};
use crate::course_view::{CourseView, CourseViewKind, CourseViewOptions};
use crate::description_formatter::{
    DescriptionBox, DescriptionFormatter, DescriptionLine, DescriptionLineKind, Purpose, TextLineKind,
};
use crate::event_db::{ControlPoint, ControlPointKind, Course, CourseControl, CourseDesignator, EventDB, Special};
use crate::export_driver::ExportController;
use crate::map_util::find_purple;
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event::{self, LegInsertionLoc};
use crate::selection_info::{SelectionInfo, SelectionKind};
use crate::symbol_db::Symbol;
use crate::topology_formatter::TopologyFormatter;
use std::sync::Arc;

/// The result of the selection manager.
pub type SelectionResult<T> = Result<T, ControllerError>;

/// The state of the selection and the state derived from it (`SelectionMgr`).
#[derive(Debug, Clone)]
pub struct SelectionMgr {
    // The active state of the application, apart from the event database. Changes to the event database could
    // delete these ids.
    /// The designator of the active course and part, or all controls (`activeCourseDesignator`).
    active_course_designator: CourseDesignator,
    /// What is selected (`selectionKind`).
    selection_kind: SelectionKind,
    /// The selected course control, if any (`selectedCourseControl`).
    selected_course_control: Id<CourseControl>,
    /// If a leg is selected, the course control after the leg (`selectedCourseControl2`).
    selected_course_control2: Id<CourseControl>,
    /// If a leg is selected, which insertion location to use (`legInsertionLoc`).
    leg_insertion_loc: LegInsertionLoc,
    /// The selected control, if any (`selectedControl`).
    selected_control: Id<ControlPoint>,
    /// The selected special, if any (`selectedSpecial`).
    selected_special: Id<Special>,
    /// The symbol of the selected line of the key (`selectedKeySymbol`).
    selected_key_symbol: Option<Arc<Symbol>>,
    /// The kind of the selected text line (`selectedTextLineKind`).
    selected_text_line_kind: TextLineKind,

    // The additional course displays.
    /// If true, a secondary display of all controls not in the primary (`showAllControls`).
    show_all_controls: bool,
    /// Filters the all controls display to this kind of control point, unless none (`allControlsFilter`).
    all_controls_filter: ControlPointKind,
    /// The extra courses displayed (`extraCourses`).
    extra_courses: Option<Vec<Id<Course>>>,
    /// Incremented every time one of the above changes, except within the update (`selectionChangeNum`).
    selection_change_num: i64,

    // The state derived from the active state and the event; `active_change_num` is the change number it is
    // synced with (`None` before the first update).
    /// `activeChangeNum`.
    active_change_num: Option<i64>,
    /// The names of all course views (tabs) to show (`courseViewNames`).
    course_view_names: Vec<String>,
    /// The corresponding course ids (`courseViewIds`).
    course_view_ids: Vec<Id<Course>>,
    /// The index of the active course view (tab) (`activeCourseViewIndex`).
    active_course_view_index: usize,
    /// The active description (`activeDescription`).
    active_description: Vec<DescriptionLine>,
    /// If there is a selection, the first selected line of the description (`selectedDescriptionLineFirst`).
    selected_description_line_first: i32,
    /// If there is a selection, the last selected line of the description (`selectedDescriptionLineLast`).
    selected_description_line_last: i32,
    /// The active course (`activeCourse`).
    active_course: Arc<CourseLayout>,
    /// The selected objects in the active course (`selectedCourseObjects`).
    selected_course_objects: Option<Vec<CourseObj>>,
    /// The selected objects in the topology (`selectedTopologyObjects`).
    selected_topology_objects: Option<Vec<CourseObj>>,
    /// The active topology (`activeTopologyCourseLayout`).
    active_topology_course_layout: Option<Arc<CourseLayout>>,
}

impl Default for SelectionMgr {
    fn default() -> SelectionMgr {
        SelectionMgr::new()
    }
}

impl SelectionMgr {
    /// A selection manager showing all controls, with nothing selected (`new SelectionMgr(...)`).
    pub fn new() -> SelectionMgr {
        SelectionMgr {
            active_course_designator: CourseDesignator::all_controls(),
            selection_kind: SelectionKind::None,
            selected_course_control: Id::none(),
            selected_course_control2: Id::none(),
            leg_insertion_loc: LegInsertionLoc::Normal,
            selected_control: Id::none(),
            selected_special: Id::none(),
            selected_key_symbol: None,
            selected_text_line_kind: TextLineKind::None,
            show_all_controls: false,
            all_controls_filter: ControlPointKind::None,
            extra_courses: None,
            selection_change_num: 0,
            active_change_num: None,
            course_view_names: Vec::new(),
            course_view_ids: Vec::new(),
            active_course_view_index: 0,
            active_description: Vec::new(),
            selected_description_line_first: -1,
            selected_description_line_last: -1,
            active_course: Arc::new(CourseLayout::new()),
            selected_course_objects: None,
            selected_topology_objects: None,
            active_topology_course_layout: None,
        }
    }

    /// The designator of the active course view, as of the last update (`activeCourseDesignator`).
    pub fn active_course_designator(&self) -> &CourseDesignator {
        &self.active_course_designator
    }

    /// The change number of the selection alone (`selectionChangeNum`).
    pub fn selection_change_num(&self) -> i64 {
        self.selection_change_num
    }
}

/// The selection manager with what it reads: the document of the controller and the user interface.
pub struct SelectionMgrRef<'c> {
    /// The selection manager.
    pub(crate) mgr: &'c mut SelectionMgr,
    /// The event, symbol database, map display and services.
    pub(crate) doc: &'c ExportController,
    /// The user interface (`controller.QueueIdleEvent`).
    pub(crate) ui: &'c mut dyn UserInterface,
    /// The `ScrollHighlightIntoView` flag of the controller.
    pub(crate) scroll_highlight_into_view: &'c mut bool,
}

impl<'c> SelectionMgrRef<'c> {
    /// The change number of both the selection and the event database (`ChangeNum`).
    pub fn change_num(&self) -> i64 {
        self.mgr.selection_change_num + self.doc.event_db().change_num()
    }

    /// Updates a change number with the current one; true if it changed (`HasStateChanged`).
    pub fn has_state_changed(&self, change_num: &mut i64) -> bool {
        let new_change_num = self.change_num();
        let changed = new_change_num != *change_num;
        *change_num = new_change_num;
        changed
    }

    /// Forces the derived state to be updated (`ForceChangeUpdate`).
    pub fn force_change_update(&mut self) {
        self.ui.queue_idle_event();
        self.mgr.selection_change_num += 1;
    }

    /// The number of tabs to show (`TabCount`).
    pub fn tab_count(&mut self) -> SelectionResult<usize> {
        self.update_state()?;
        Ok(self.mgr.course_view_names.len())
    }

    /// The tab shown as active (`ActiveTab` getter).
    pub fn active_tab(&mut self) -> SelectionResult<usize> {
        self.update_state()?;
        Ok(self.mgr.active_course_view_index)
    }

    /// Makes a tab active (`ActiveTab` setter); an error if the index is out of range.
    pub fn set_active_tab(&mut self, value: usize) -> SelectionResult<()> {
        self.update_state()?;
        if value >= self.mgr.course_view_names.len() {
            return Err(ControllerError::argument_out_of_range("value"));
        }
        let course_id = self.mgr.course_view_ids[value];
        if course_id != self.mgr.active_course_designator.course_id() {
            self.select_course_view(CourseDesignator::new(course_id))?;
        }
        Ok(())
    }

    /// The name shown on a tab (`TabName`).
    pub fn tab_name(&mut self, index: usize) -> SelectionResult<String> {
        self.update_state()?;
        self.mgr.course_view_names.get(index).cloned().ok_or_else(ControllerError::index_out_of_range)
    }

    /// All the information about the current selection (`Selection`).
    pub fn selection(&mut self) -> SelectionResult<SelectionInfo> {
        self.update_state()?;
        let m = &self.mgr;
        Ok(SelectionInfo {
            active_course_designator: m.active_course_designator.clone(),
            selection_kind: m.selection_kind,
            selected_control: m.selected_control,
            selected_course_control: m.selected_course_control,
            selected_course_control2: m.selected_course_control2,
            leg_insertion_loc: m.leg_insertion_loc,
            selected_special: m.selected_special,
            selected_key_symbol: m.selected_key_symbol.clone(),
            selected_text_line_kind: m.selected_text_line_kind,
        })
    }

    /// The first and last selected lines of the description, -1 for none (`GetSelectedLines`).
    pub fn get_selected_lines(&mut self) -> SelectionResult<(i32, i32)> {
        self.update_state()?;
        Ok((self.mgr.selected_description_line_first, self.mgr.selected_description_line_last))
    }

    /// The course view of the active tab (`ActiveCourseView`), created again from the active designator.
    pub fn active_course_view(&mut self) -> SelectionResult<CourseView<'c>> {
        self.update_state()?;
        let doc: &'c ExportController = self.doc;
        Ok(CourseView::create_viewing_course_view(doc.event_db(), &self.mgr.active_course_designator)?)
    }

    /// The description of the active tab (`ActiveDescription`).
    pub fn active_description(&mut self) -> SelectionResult<&[DescriptionLine]> {
        self.update_state()?;
        Ok(&self.mgr.active_description)
    }

    /// The course layout of the active tab (`CourseLayout`).
    pub fn course_layout(&mut self) -> SelectionResult<Arc<CourseLayout>> {
        self.update_state()?;
        Ok(self.mgr.active_course.clone())
    }

    /// The layout that shows the topology; `None` for all controls and score courses (`TopologyLayout`).
    pub fn topology_layout(&mut self) -> SelectionResult<Option<Arc<CourseLayout>>> {
        self.update_state()?;
        Ok(self.mgr.active_topology_course_layout.clone())
    }

    /// The selected objects of the active course, `None` without a selection (`SelectedCourseObjects`).
    pub fn selected_course_objects(&mut self) -> SelectionResult<Option<&[CourseObj]>> {
        self.update_state()?;
        Ok(self.mgr.selected_course_objects.as_deref())
    }

    /// The selected objects of the topology (`SelectedTopologyObjects`).
    pub fn selected_topology_objects(&mut self) -> SelectionResult<Option<&[CourseObj]>> {
        self.update_state()?;
        Ok(self.mgr.selected_topology_objects.as_deref())
    }

    /// Selects the object of a description line; -1 clears the selection (`SelectDescriptionLine`).
    pub fn select_description_line(&mut self, line: i32) -> SelectionResult<()> {
        self.update_state()?;
        if line == -1 {
            self.clear_selection();
            return Ok(());
        }
        let desc_line = usize::try_from(line)
            .ok()
            .and_then(|l| self.mgr.active_description.get(l))
            .cloned()
            .ok_or_else(ControllerError::index_out_of_range)?;
        let first_symbol =
            desc_line.boxes.first().and_then(|b| b.as_ref()).and_then(DescriptionBox::as_symbol).cloned();
        let none_cc = Id::none();
        match desc_line.kind {
            DescriptionLineKind::Title => self.set_selection_kind(SelectionKind::Title),
            DescriptionLineKind::SecondaryTitle => self.set_selection_kind(SelectionKind::SecondaryTitle),
            DescriptionLineKind::Header2Box | DescriptionLineKind::Header3Box => {
                self.set_selection_kind(SelectionKind::Header)
            }
            DescriptionLineKind::Key => {
                let symbol = first_symbol.ok_or_else(ControllerError::invalid_cast)?;
                self.set_selection(
                    SelectionKind::Key,
                    none_cc,
                    none_cc,
                    LegInsertionLoc::Normal,
                    Id::none(),
                    Id::none(),
                    Some(symbol),
                    TextLineKind::None,
                );
            }
            DescriptionLineKind::Text => self.set_selection(
                SelectionKind::TextLine,
                desc_line.course_control_id,
                none_cc,
                LegInsertionLoc::Normal,
                desc_line.control_id,
                Id::none(),
                None,
                desc_line.text_line_kind,
            ),
            DescriptionLineKind::Directive
                if is_map_flip_or_exchange_at_control(
                    first_symbol.as_ref().ok_or_else(ControllerError::invalid_cast)?.id(),
                ) =>
            {
                self.set_selection(
                    SelectionKind::MapExchangeOrFlipAtControl,
                    desc_line.course_control_id,
                    none_cc,
                    LegInsertionLoc::Normal,
                    desc_line.control_id,
                    Id::none(),
                    None,
                    TextLineKind::None,
                )
            }
            _ if desc_line.is_leg => self.set_selection(
                SelectionKind::Leg,
                desc_line.course_control_id,
                desc_line.course_control_id2,
                LegInsertionLoc::Normal,
                desc_line.control_id,
                Id::none(),
                None,
                TextLineKind::None,
            ),
            _ => self.set_selection(
                SelectionKind::Control,
                desc_line.course_control_id,
                none_cc,
                LegInsertionLoc::Normal,
                desc_line.control_id,
                Id::none(),
                None,
                TextLineKind::None,
            ),
        }
        Ok(())
    }

    /// Makes a course view (tab and part) active; switching courses (but not parts) clears the selection and the
    /// extra courses (`SelectCourseView`).
    pub fn select_course_view(&mut self, new_designator: CourseDesignator) -> SelectionResult<()> {
        self.update_state()?;
        if self.mgr.active_course_designator != new_designator {
            let course_changed = self.mgr.active_course_designator.course_id() != new_designator.course_id();
            self.mgr.selection_change_num += 1;
            self.mgr.active_course_designator = new_designator;
            // For now, when switching tabs (but not parts) the selection is cleared.
            if course_changed {
                self.clear_selection();
                self.mgr.extra_courses = None;
            }
        }
        Ok(())
    }

    /// Clears the selection without changing the tab (`ClearSelection`).
    pub fn clear_selection(&mut self) {
        self.set_selection_kind(SelectionKind::None);
    }

    /// Selects the title of the current course view (`SelectTitle`).
    pub fn select_title(&mut self) {
        self.set_selection_kind(SelectionKind::Title);
    }

    /// Selects the secondary title of the current course view (`SelectSecondaryTitle`).
    pub fn select_secondary_title(&mut self) {
        self.set_selection_kind(SelectionKind::SecondaryTitle);
    }

    /// Selects the header of the current course view (`SelectHeader`).
    pub fn select_header(&mut self) {
        self.set_selection_kind(SelectionKind::Header);
    }

    /// Selects a course control of the current course view (`SelectCourseControl`).
    pub fn select_course_control(&mut self, course_control_id: Id<CourseControl>) -> SelectionResult<()> {
        let control = self.doc.event_db().get_course_control(course_control_id)?.control;
        self.set_selection(
            SelectionKind::Control,
            course_control_id,
            Id::none(),
            LegInsertionLoc::Normal,
            control,
            Id::none(),
            None,
            TextLineKind::None,
        );
        Ok(())
    }

    /// Selects a control of the current course view (`SelectControl`).
    pub fn select_control(&mut self, control_id: Id<ControlPoint>) -> SelectionResult<()> {
        self.doc.event_db().check_control_id(control_id)?;
        self.set_selection(
            SelectionKind::Control,
            Id::none(),
            Id::none(),
            LegInsertionLoc::Normal,
            control_id,
            Id::none(),
            None,
            TextLineKind::None,
        );
        Ok(())
    }

    /// Selects a leg of the current course view (`SelectLeg`).
    pub fn select_leg(
        &mut self,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        leg_insertion_loc: LegInsertionLoc,
    ) -> SelectionResult<()> {
        let event_db = self.doc.event_db();
        event_db.check_course_control_id(course_control_id)?;
        event_db.check_course_control_id(course_control_id2)?;
        let control = event_db.get_course_control(course_control_id)?.control;
        self.set_selection(
            SelectionKind::Leg,
            course_control_id,
            course_control_id2,
            leg_insertion_loc,
            control,
            Id::none(),
            None,
            TextLineKind::None,
        );
        Ok(())
    }

    /// Selects a special of the current course view (`SelectSpecial`).
    pub fn select_special(&mut self, special_id: Id<Special>) -> SelectionResult<()> {
        self.doc.event_db().check_special_id(special_id)?;
        self.set_selection(
            SelectionKind::Special,
            Id::none(),
            Id::none(),
            LegInsertionLoc::Normal,
            Id::none(),
            special_id,
            None,
            TextLineKind::None,
        );
        Ok(())
    }

    /// Selects a course object of the displayed course (`SelectCourseObject`).
    pub fn select_course_object(&mut self, course_object: &CourseObj) {
        let type_name = course_object.type_name();
        let is_control_like = matches!(type_name, "Control" | "ExchangeStart" | "Start" | "Finish" | "MapIssue")
            || (type_name == "Crossing" && course_object.special_id.is_none())
            || matches!(type_name, "Code" | "ControlNumber");
        if is_control_like {
            self.set_selection(
                SelectionKind::Control,
                course_object.course_control_id,
                Id::none(),
                LegInsertionLoc::Normal,
                course_object.control_id,
                Id::none(),
                None,
                TextLineKind::None,
            );
        } else if course_object.special_id.is_not_none() {
            self.set_selection(
                SelectionKind::Special,
                Id::none(),
                Id::none(),
                LegInsertionLoc::Normal,
                Id::none(),
                course_object.special_id,
                None,
                TextLineKind::None,
            );
        } else if let (true, Some(line)) =
            (matches!(type_name, "Leg" | "FlaggedLeg" | "TopologyLeg"), course_object.as_line())
        {
            self.set_selection(
                SelectionKind::Leg,
                course_object.course_control_id,
                line.course_control_id2,
                LegInsertionLoc::Normal,
                course_object.control_id,
                Id::none(),
                None,
                TextLineKind::None,
            );
        } else if let Some(PointKind::TopologyDropTarget { course_control_id2, leg_insertion_loc }) =
            course_object.as_point().map(|p| &p.kind)
        {
            self.set_selection(
                SelectionKind::Leg,
                course_object.course_control_id,
                *course_control_id2,
                *leg_insertion_loc,
                course_object.control_id,
                Id::none(),
                None,
                TextLineKind::None,
            );
        }
    }

    /// Selects a line of the key (`SelectKeyLine`).
    pub fn select_key_line(&mut self, key_symbol: Arc<Symbol>) {
        self.set_selection(
            SelectionKind::Key,
            Id::none(),
            Id::none(),
            LegInsertionLoc::Normal,
            Id::none(),
            Id::none(),
            Some(key_symbol),
            TextLineKind::None,
        );
    }

    /// Selects a text line (`SelectTextLine`).
    pub fn select_text_line(
        &mut self,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        text_line_kind: TextLineKind,
    ) {
        self.set_selection(
            SelectionKind::TextLine,
            course_control_id,
            Id::none(),
            LegInsertionLoc::Normal,
            control_id,
            Id::none(),
            None,
            text_line_kind,
        );
    }

    /// Selects the line of a map exchange at a control (`SelectMapExchangeAtControl`).
    pub fn select_map_exchange_at_control(
        &mut self,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
    ) {
        self.set_selection(
            SelectionKind::MapExchangeOrFlipAtControl,
            course_control_id,
            Id::none(),
            LegInsertionLoc::Normal,
            control_id,
            Id::none(),
            None,
            TextLineKind::None,
        );
    }

    /// Sets a selection with no ids.
    fn set_selection_kind(&mut self, kind: SelectionKind) {
        self.set_selection(
            kind,
            Id::none(),
            Id::none(),
            LegInsertionLoc::Normal,
            Id::none(),
            Id::none(),
            None,
            TextLineKind::None,
        );
    }

    /// Sets the current selection (`SetSelection`). It is not checked: an invalid selection is cleared when the
    /// state is next updated. A changed selection asks the controller to scroll it into view.
    #[allow(clippy::too_many_arguments)]
    fn set_selection(
        &mut self,
        selection_kind: SelectionKind,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        leg_insertion_loc: LegInsertionLoc,
        control_id: Id<ControlPoint>,
        special_id: Id<Special>,
        key_symbol: Option<Arc<Symbol>>,
        text_line_kind: TextLineKind,
    ) {
        let m = &mut *self.mgr;
        if m.selection_kind != selection_kind
            || m.selected_course_control != course_control_id
            || m.selected_course_control2 != course_control_id2
            || m.selected_control != control_id
            || m.selected_special != special_id
        {
            *self.scroll_highlight_into_view = true; // scroll the newly selection item into view.
        }
        m.selection_change_num += 1;
        m.selection_kind = selection_kind;
        m.selected_course_control = course_control_id;
        m.selected_course_control2 = course_control_id2;
        m.leg_insertion_loc = leg_insertion_loc;
        m.selected_control = control_id;
        m.selected_special = special_id;
        m.selected_key_symbol = key_symbol;
        m.selected_text_line_kind = text_line_kind;
    }

    /// Sets the display of all controls (`SetAllControlsDisplay`).
    pub fn set_all_controls_display(&mut self, show_all_controls: bool, all_controls_filter: ControlPointKind) {
        self.mgr.selection_change_num += 1;
        self.mgr.show_all_controls = show_all_controls;
        self.mgr.all_controls_filter = all_controls_filter;
    }

    /// Sets the display of extra courses (`SetExtraCourseDisplay`).
    pub fn set_extra_course_display(&mut self, extra_courses: Option<Vec<Id<Course>>>) {
        self.mgr.selection_change_num += 1;
        self.mgr.extra_courses = extra_courses;
    }

    /// Brings the derived state up to date with the event, when either changed (`UpdateState`).
    pub fn update_state(&mut self) -> SelectionResult<()> {
        let new_change_num = self.change_num();
        if self.mgr.active_change_num == Some(new_change_num) {
            return Ok(());
        }
        self.mgr.active_change_num = Some(new_change_num);
        let result = self.compute_state();
        if result.is_err() {
            // Try again on the next query, as the C# would throw again.
            self.mgr.active_change_num = None;
        }
        result
    }

    /// The body of `UpdateState`.
    fn compute_state(&mut self) -> SelectionResult<()> {
        // Update the selection.
        self.update_selection()?;

        let doc: &'c ExportController = self.doc;
        let event_db = doc.event_db();
        // Update the course view information.
        let (active_view, topology_view) = self.update_course_views()?;
        // Update the course.
        self.update_course(&active_view)?;
        // Update the topology course layout.
        self.update_topology(&active_view, topology_view.as_ref())?;
        // Update the active description.
        self.mgr.active_description =
            DescriptionFormatter::new(&active_view, doc.symbol_db(), Purpose::ForUI).create_description(true)?;
        // Find the line in the description that is selected.
        self.update_selected_line();
        // Find the course objects in the course that are selected.
        self.update_selected_course_objects(&active_view)?;
        // Find the course objects in the topology that are selected.
        self.update_selected_topology_objects(event_db)?;
        Ok(())
    }

    /// Checks that the selected course view and objects still exist, and updates them (`UpdateSelection`).
    fn update_selection(&mut self) -> SelectionResult<()> {
        let event_db = self.doc.event_db();

        // Check the selection validity.
        if !self.mgr.active_course_designator.is_all_controls()
            && !event_db.is_course_present(self.mgr.active_course_designator.course_id())
        {
            // Active course was deleted. Switch to all controls.
            self.mgr.active_course_designator = CourseDesignator::all_controls();
            self.clear_selection();
        }

        // Check that variation still exists.
        if self.mgr.active_course_designator.is_variation()
            && query_event::has_variations(event_db, self.mgr.active_course_designator.course_id())?
        {
            let variations = query_event::get_all_variations(event_db, self.mgr.active_course_designator.course_id())?;
            if !variations.iter().any(|v| Some(v) == self.mgr.active_course_designator.variation_info()) {
                self.mgr.active_course_designator = self.mgr.active_course_designator.with_all_variations();
            }
        }

        // Does the current part still exist?
        let number_of_parts = query_event::count_course_parts(event_db, &self.mgr.active_course_designator)?;
        let d = &self.mgr.active_course_designator;
        if !d.is_all_controls() && !d.all_parts() && (number_of_parts == 1 || d.part() >= number_of_parts) {
            // No part that large any more.
            self.mgr.active_course_designator =
                if number_of_parts > 1 { d.with_part_of(number_of_parts - 1) } else { d.with_all_parts() };
            self.clear_selection();
        }

        if self.mgr.selected_course_control.is_not_none()
            && !event_db.is_course_control_present(self.mgr.selected_course_control)
        {
            // Selected course control is no longer there.
            self.mgr.selected_course_control = Id::none();
            self.clear_selection();
        }

        let d = self.mgr.active_course_designator.clone();
        if self.mgr.selected_course_control.is_not_none()
            && d.is_not_all_controls()
            && (!d.all_parts() || d.is_variation())
            && !query_event::is_course_control_in_part(event_db, &d, self.mgr.selected_course_control)?
        {
            // Selected course control is not in active part. Could be allowed if it's the finish.
            let control_id = event_db.get_course_control(self.mgr.selected_course_control)?.control;
            let finish_shown = event_db.is_control_present(control_id)
                && event_db.get_control(control_id)?.kind == ControlPointKind::Finish
                && query_event::get_part_options(event_db, &d)?
                    .ok_or_else(ControllerError::null_reference)?
                    .show_finish;
            if !finish_shown {
                self.mgr.selected_course_control = Id::none();
                self.clear_selection();
            }
        }

        if self.mgr.selected_course_control2.is_not_none()
            && !event_db.is_course_control_present(self.mgr.selected_course_control2)
        {
            // Selected course control 2 is no longer there.
            self.mgr.selected_course_control2 = Id::none();
            self.clear_selection();
        }

        if self.mgr.selected_course_control2.is_not_none()
            && d.is_not_all_controls()
            && !d.all_parts()
            && !query_event::is_course_control_in_part(event_db, &d, self.mgr.selected_course_control2)?
        {
            // Selected course control 2 is not in active part.
            self.mgr.selected_course_control2 = Id::none();
            self.clear_selection();
        }

        if self.mgr.selected_control.is_not_none() && !event_db.is_control_present(self.mgr.selected_control) {
            // Selected control is no longer there.
            self.clear_selection();
        }

        if self.mgr.selected_special.is_not_none() && !event_db.is_special_present(self.mgr.selected_special) {
            // Selected special is no longer there.
            self.clear_selection();
        }

        if self.mgr.selected_special.is_not_none()
            && !(d.is_all_controls() || query_event::course_contains_special(event_db, &d, self.mgr.selected_special)?)
        {
            // Selected special is not in current course.
            self.clear_selection();
        }

        let d = &self.mgr.active_course_designator;
        if d.is_not_all_controls() && d.all_parts() && !d.is_variation() {
            // Viewing all variations. A split control appears only once in this view, and its course objects and
            // description lines use the first course control of the split. A selection made while viewing a single
            // variation may refer to a different course control of the split; switch it to the first one so that the
            // selection matches the course objects. Legs leaving a split control do use the specific course control of
            // each variation, so the first course control of a leg selection is left alone.
            if self.mgr.selection_kind != SelectionKind::Leg {
                self.mgr.selected_course_control =
                    first_course_control_of_split(event_db, self.mgr.selected_course_control)?;
            }
            self.mgr.selected_course_control2 =
                first_course_control_of_split(event_db, self.mgr.selected_course_control2)?;
        }
        Ok(())
    }

    /// Updates the names of all course views and finds the active one (`UpdateCourseViews`). Returns the active
    /// course view and the topology course view (`None` for all controls and score courses; the active view
    /// again, as `Some(None)` is not needed: a topology equal to the active view is returned as `None` in the
    /// second element of the inner option).
    #[allow(clippy::type_complexity)]
    fn update_course_views(&mut self) -> SelectionResult<(CourseView<'c>, Option<Option<CourseView<'c>>>)> {
        let doc: &'c ExportController = self.doc;
        let event_db = doc.event_db();

        // Get all the pairs of course ids in sorted order.
        let course_ids = query_event::sorted_course_ids(event_db, true)?;

        // Copy to the names and ids arrays, adding in All Controls as the first element.
        let mut names = vec![misc_text::ALL_CONTROLS().to_string()];
        let mut ids = vec![Id::none()];
        for course_id in course_ids {
            names.push(event_db.get_course(course_id)?.name.clone());
            ids.push(course_id);
        }
        self.mgr.course_view_names = names;
        self.mgr.course_view_ids = ids;

        // Figure out which course view is the active one. The active course id has been validated already.
        if self.mgr.active_course_designator.is_all_controls() {
            self.mgr.active_course_view_index = 0;
        } else if let Some(i) = (1..self.mgr.course_view_ids.len())
            .find(|&i| self.mgr.course_view_ids[i] == self.mgr.active_course_designator.course_id())
        {
            self.mgr.active_course_view_index = i;
        }
        let active_view = CourseView::create_viewing_course_view(event_db, &self.mgr.active_course_designator)?;

        // Get/create the topology course view. Not supported for score and all controls. Always shows all
        // variations for a course with variations.
        let topology = match active_view.kind()? {
            CourseViewKind::Normal => {
                if query_event::has_variations(event_db, active_view.base_course_id())?
                    || !active_view.course_designator().all_parts()
                {
                    Some(Some(CourseView::create_viewing_course_view(
                        event_db,
                        &CourseDesignator::new(active_view.base_course_id()),
                    )?))
                } else {
                    Some(None) // the active view itself
                }
            }
            CourseViewKind::AllVariations => Some(None),
            _ => None,
        };
        Ok((active_view, topology))
    }

    /// Formats the active course, with all controls and the extra courses, into the layout (`UpdateCourse`).
    fn update_course(&mut self, active_view: &CourseView<'c>) -> SelectionResult<()> {
        let doc = self.doc;
        let appearance = doc.get_course_appearance();
        let purple = find_purple::get_purple_color(Some(doc.map_display()), Some(&appearance));
        let context = doc.formatter_context();
        let no_extra = self.mgr.extra_courses.as_ref().is_none_or(Vec::is_empty);

        // Place the active course in the layout.
        let mut layout = CourseLayout::new();
        layout.set_layer_color(
            CourseLayer::DESCRIPTIONS,
            nca::BLACK_COLOR_OCAD_ID,
            nca::BLACK_COLOR_NAME,
            nca::BLACK_COLOR_C,
            nca::BLACK_COLOR_M,
            nca::BLACK_COLOR_Y,
            nca::BLACK_COLOR_K,
            false,
        );
        layout.set_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::COURSE_OCAD_ID,
            nca::COURSE_COLOR_NAME,
            purple.cyan,
            purple.magenta,
            purple.yellow,
            purple.black,
            purple.overprint && no_extra,
        );
        layout.set_lower_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::LOWER_PURPLE_OCAD_ID,
            nca::LOWER_PURPLE_COLOR_NAME,
            purple.cyan,
            purple.magenta,
            purple.yellow,
            purple.black,
            purple.overprint && no_extra,
        );
        course_formatter::format_course_to_layout(
            &context,
            active_view,
            &appearance,
            &mut layout,
            CourseLayer::MAIN_COURSE,
            None,
        )?;

        if self.mgr.show_all_controls && !self.mgr.active_course_designator.is_all_controls() {
            // Create the all controls view.
            let all_controls_view = CourseView::create_filtered_all_controls_view(
                doc.event_db(),
                Some(std::slice::from_ref(&self.mgr.active_course_designator)),
                self.mgr.all_controls_filter,
                &CourseViewOptions {
                    show_non_description_specials: false,
                    show_description_specials: false,
                    ..Default::default()
                },
            )?;
            // Add it to the course layout.
            layout.set_layer_color(
                CourseLayer::ALL_CONTROLS,
                nca::ALL_CONTROLS_OCAD_ID,
                nca::ALL_CONTROLS_COLOR_NAME,
                nca::ALL_CONTROLS_COLOR_C,
                nca::ALL_CONTROLS_COLOR_M,
                nca::ALL_CONTROLS_COLOR_Y,
                nca::ALL_CONTROLS_COLOR_K,
                purple.overprint,
            );
            layout.set_lower_layer_color(
                CourseLayer::ALL_CONTROLS,
                nca::ALL_CONTROLS_LOWER_PURPLE_OCAD_ID,
                nca::ALL_CONTROLS_COLOR_NAME,
                nca::ALL_CONTROLS_COLOR_C,
                nca::ALL_CONTROLS_COLOR_M,
                nca::ALL_CONTROLS_COLOR_Y,
                nca::ALL_CONTROLS_COLOR_K,
                purple.overprint,
            );
            course_formatter::format_course_to_layout(
                &context,
                &all_controls_view,
                &appearance,
                &mut layout,
                CourseLayer::ALL_CONTROLS,
                None,
            )?;
        }

        if let Some(extra_courses) = self.mgr.extra_courses.clone() {
            for (i, course_id) in extra_courses.iter().enumerate() {
                if doc.event_db().is_course_present(*course_id) {
                    self.add_extra_course_to_layout(&mut layout, *course_id, (i as i32) % EXTRA_COURSE_COUNT)?;
                }
            }
        }
        self.mgr.active_course = Arc::new(layout);
        Ok(())
    }

    /// Adds an extra course in the layer and color of an index (`AddExtraCourseToLayout`).
    fn add_extra_course_to_layout(
        &self,
        course_layout: &mut CourseLayout,
        course_id: Id<Course>,
        extra_course_index: i32,
    ) -> SelectionResult<()> {
        if extra_course_index >= EXTRA_COURSE_COUNT {
            return Ok(());
        }
        let doc = self.doc;
        let appearance = doc.get_course_appearance();
        let layer = CourseLayer(CourseLayer::OTHER_COURSE_1.0 + extra_course_index);
        let i = extra_course_index as usize;

        // Create the course view.
        let course_view = CourseView::create_course_view(
            doc.event_db(),
            &CourseDesignator::new(course_id),
            &CourseViewOptions {
                show_non_description_specials: false,
                show_description_specials: false,
                show_control_numbers: false,
            },
        )?;

        // Add it to the course layout.
        let name = nca::EXTRA_COURSE_COLOR_NAME.replace("{0}", &(extra_course_index + 1).to_string());
        course_layout.set_layer_color(
            layer,
            nca::EXTRA_COURSE_OCAD_ID + extra_course_index as i16,
            &name,
            nca::EXTRA_COURSE_C[i],
            nca::EXTRA_COURSE_M[i],
            nca::EXTRA_COURSE_Y[i],
            nca::EXTRA_COURSE_K[i],
            false,
        );
        course_layout.set_lower_layer_color(
            layer,
            nca::EXTRA_COURSE_OCAD_ID + (extra_course_index + EXTRA_COURSE_COUNT) as i16,
            &name,
            nca::EXTRA_COURSE_C[i],
            nca::EXTRA_COURSE_M[i],
            nca::EXTRA_COURSE_Y[i],
            nca::EXTRA_COURSE_K[i],
            false,
        );
        course_formatter::format_course_to_layout(
            &doc.formatter_context(),
            &course_view,
            &appearance,
            course_layout,
            layer,
            Some(&CourseFormatterOptions { show_control_numbers: false, ..Default::default() }),
        )?;
        Ok(())
    }

    /// Formats the topology of the active course (`UpdateTopology`).
    fn update_topology(
        &mut self,
        active_view: &CourseView<'c>,
        topology_view: Option<&Option<CourseView<'c>>>,
    ) -> SelectionResult<()> {
        let Some(topology_view) = topology_view else {
            self.mgr.active_topology_course_layout = None;
            return Ok(());
        };
        let topology_view = topology_view.as_ref().unwrap_or(active_view);

        // Place the active course in the layout.
        let mut layout = CourseLayout::new();
        layout.set_layer_color(CourseLayer::ALL_VARIATIONS, 1, nca::BLACK_COLOR_NAME, 0.0, 0.0, 0.0, 0.55, false);
        layout.set_layer_color(
            CourseLayer::MAIN_COURSE,
            nca::BLACK_COLOR_OCAD_ID,
            nca::BLACK_COLOR_NAME,
            nca::BLACK_COLOR_C,
            nca::BLACK_COLOR_M,
            nca::BLACK_COLOR_Y,
            nca::BLACK_COLOR_K,
            false,
        );
        layout.set_layer_color(CourseLayer::INVISIBLE_OBJECTS, 2, "DropTargets", 0.0, 0.0, 0.0, 0.0, false);

        TopologyFormatter::format_course_to_layout(
            self.doc.services().text_metrics.clone(),
            topology_view,
            active_view,
            &mut layout,
            self.mgr.selected_course_control,
            self.mgr.selected_course_control2,
            CourseLayer::ALL_VARIATIONS,
            CourseLayer::MAIN_COURSE,
        )?;
        self.mgr.active_topology_course_layout = Some(Arc::new(layout));
        Ok(())
    }

    /// Finds the lines of the active description that are selected (`UpdateSelectedLine`).
    fn update_selected_line(&mut self) {
        let mut title_found = false;
        let kind = self.mgr.selection_kind;

        if kind == SelectionKind::None || kind == SelectionKind::Special {
            self.mgr.selected_description_line_first = -1;
            self.mgr.selected_description_line_last = -1;
            return;
        }

        // Go through each line and try to find one that matches the selection.
        let m = &mut *self.mgr;
        for (line, desc) in m.active_description.iter().enumerate() {
            let line = line as i32;
            let line_kind = desc.kind;
            let first_symbol = desc.boxes.first().and_then(|b| b.as_ref()).and_then(DescriptionBox::as_symbol);

            let title_like = (kind == SelectionKind::Title && line_kind == DescriptionLineKind::Title)
                || (kind == SelectionKind::SecondaryTitle && line_kind == DescriptionLineKind::SecondaryTitle)
                || (kind == SelectionKind::TextLine
                    && line_kind == DescriptionLineKind::Text
                    && desc.text_line_kind == m.selected_text_line_kind
                    && m.selected_course_control == desc.course_control_id
                    && m.selected_control == desc.control_id);
            if title_like {
                if !title_found {
                    m.selected_description_line_first = line;
                }
                m.selected_description_line_last = line;
                title_found = true;
            }

            let single = (kind == SelectionKind::Header
                && (line_kind == DescriptionLineKind::Header2Box || line_kind == DescriptionLineKind::Header3Box))
                || (kind == SelectionKind::Key
                    && line_kind == DescriptionLineKind::Key
                    && matches!((first_symbol, &m.selected_key_symbol), (Some(a), Some(b)) if Arc::ptr_eq(a, b)))
                || (kind == SelectionKind::MapExchangeOrFlipAtControl
                    && line_kind == DescriptionLineKind::Directive
                    && first_symbol.is_some_and(|s| is_map_flip_or_exchange_at_control(s.id()))
                    && m.selected_course_control == desc.course_control_id);
            if single {
                m.selected_description_line_first = line;
                m.selected_description_line_last = line;
                return;
            }

            if kind == SelectionKind::Control
                && (line_kind == DescriptionLineKind::Normal || line_kind == DescriptionLineKind::Directive)
                && !desc.is_leg
            {
                if m.selected_course_control.is_not_none() && m.selected_course_control == desc.course_control_id {
                    m.selected_control = desc.control_id;
                    m.selected_description_line_first = line;
                    m.selected_description_line_last = line;
                    return;
                }
                if m.selected_course_control.is_none()
                    && m.selected_control.is_not_none()
                    && m.selected_control == desc.control_id
                {
                    m.selected_description_line_first = line;
                    m.selected_description_line_last = line;
                    return;
                }
            }

            if kind == SelectionKind::Leg
                && desc.is_leg
                && m.selected_course_control.is_not_none()
                && m.selected_course_control == desc.course_control_id
                && m.selected_course_control2.is_not_none()
                && m.selected_course_control2 == desc.course_control_id2
            {
                m.selected_description_line_first = line;
                m.selected_description_line_last = line;
                return;
            }
        }

        if title_found {
            return;
        }

        // No matching line (not all legs have a matching line).
        m.selected_description_line_first = -1;
        m.selected_description_line_last = -1;
        if kind == SelectionKind::TextLine || kind == SelectionKind::Key || kind == SelectionKind::SecondaryTitle {
            // No matching line found. The selection must be gone.
            self.clear_selection();
        }
    }

    /// Finds the selected objects of the active course (`UpdateSelectedCourseObjects`).
    fn update_selected_course_objects(&mut self, active_view: &CourseView<'c>) -> SelectionResult<()> {
        let kind = self.mgr.selection_kind;
        if kind == SelectionKind::None {
            self.mgr.selected_course_objects = None;
            return Ok(());
        }

        let m = &*self.mgr;
        let mut list = Vec::new();
        // Go through each object in the active course and find which ones match. Ignore the All Controls layer.
        for course_obj in m.active_course.iter() {
            if course_obj.layer == CourseLayer::ALL_CONTROLS {
                continue;
            }
            let line = course_obj.as_line();
            if kind == SelectionKind::Control
                && line.is_none()
                && course_obj.control_id == m.selected_control
                && course_obj.course_control_id == m.selected_course_control
            {
                list.push(course_obj.clone());
            } else if kind == SelectionKind::Leg
                && line.is_some_and(|l| l.course_control_id2 == m.selected_course_control2)
                && course_obj.course_control_id == m.selected_course_control
            {
                // The leg may be made up of multiple parts due to flagging and gaps. Create a single course object
                // for the whole thing.
                if let Some(leg_object) = course_formatter::create_simple_leg(
                    self.doc.event_db(),
                    active_view,
                    course_obj.course_obj_ratio,
                    &course_obj.appearance,
                    m.selected_course_control,
                    m.selected_course_control2,
                )? {
                    list.push(leg_object);
                }
                break;
            } else if kind == SelectionKind::Special && course_obj.special_id == m.selected_special {
                list.push(course_obj.clone());
            }
        }
        self.mgr.selected_course_objects = Some(list);
        Ok(())
    }

    /// Finds the selected objects of the topology (`UpdateSelectedTopologyObjects`).
    fn update_selected_topology_objects(&mut self, event_db: &crate::event_db::EventDB) -> SelectionResult<()> {
        let kind = self.mgr.selection_kind;
        let Some(topology) = self.mgr.active_topology_course_layout.clone().filter(|_| kind != SelectionKind::None)
        else {
            self.mgr.selected_topology_objects = None;
            return Ok(());
        };

        let m = &*self.mgr;
        let mut list = Vec::new();
        // Go through each object in the topology and find which ones match. Ignore the All Controls layer.
        for course_obj in topology.iter() {
            if course_obj.layer == CourseLayer::ALL_CONTROLS {
                continue;
            }
            let is_line = course_obj.as_line().is_some();
            let drop_target = match course_obj.as_point().map(|p| &p.kind) {
                Some(PointKind::TopologyDropTarget { course_control_id2, leg_insertion_loc }) => {
                    Some((*course_control_id2, *leg_insertion_loc))
                }
                _ => None,
            };
            let same_control = course_obj.control_id == m.selected_control
                && course_obj.course_control_id == m.selected_course_control;

            if kind == SelectionKind::Control
                && course_obj.type_name() != "VariationCode"
                && !is_line
                && drop_target.is_none()
                && same_control
            {
                list.push(course_obj.clone());
            } else if kind == SelectionKind::Control && drop_target.is_some() && same_control {
                // Possible drop target. Check if it's the one we would insert at.
                let (mut cc1, mut cc2, mut loc) = (m.selected_course_control, Id::none(), LegInsertionLoc::Normal);
                query_event::find_control_insertion_point(
                    event_db,
                    &m.active_course_designator,
                    &mut cc1,
                    &mut cc2,
                    &mut loc,
                )?;
                if drop_target == Some((cc2, loc)) {
                    list.push(course_obj.clone());
                }
            } else if kind == SelectionKind::Leg
                && course_obj.course_control_id == m.selected_course_control
                && (course_obj.as_line().is_some_and(|l| l.course_control_id2 == m.selected_course_control2)
                    || drop_target == Some((m.selected_course_control2, m.leg_insertion_loc)))
            {
                list.push(course_obj.clone());
            }
        }
        self.mgr.selected_topology_objects = Some(list);
        Ok(())
    }
}

/// The first course control of the split of a split course control, the one that the view of all variations uses; any
/// other course control, or none, unchanged (`FirstCourseControlOfSplit`).
fn first_course_control_of_split(
    event_db: &EventDB,
    course_control_id: Id<CourseControl>,
) -> SelectionResult<Id<CourseControl>> {
    if course_control_id.is_none() {
        return Ok(course_control_id);
    }
    let course_control = event_db.get_course_control(course_control_id)?;
    let first = course_control.split_course_controls.as_ref().and_then(|ids| ids.first().copied());
    Ok(first.filter(|_| course_control.split).unwrap_or(course_control_id))
}

/// The symbols of a map exchange or map flip at a control (`IsMapFlipOrExchangeAtControl`).
fn is_map_flip_or_exchange_at_control(id: &str) -> bool {
    id == "13.5control" || id == "15.6"
}
