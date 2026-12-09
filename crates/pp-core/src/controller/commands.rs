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

//! The editing commands of `Controller.cs` (phase 5, batch 5.2a): deleting, courses, print areas, specials,
//! legs, gaps, texts, codes, loads, variations, the description panel and the descriptions. Each method names the
//! C# member it mirrors. The `Begin...` commands that start a command mode are batch 5.2b, with the modes.

use super::{
    CommandStatus, Controller, ControllerError, ControllerResult, CourseLoadInfo, CourseOrderInfo,
    DescriptionChangeKind, DescriptionValue, MAX_TOTAL_VARIATIONS_ALLOWED, PrintAreaKind, YesNoCancel,
    command_name_text,
};
use crate::appearance::normal_course_appearance as nca;
use crate::change_event::{self, MapExchangeType};
use crate::circle_gap::CircleGap;
use crate::climb_source::TerrainModelState;
use crate::course_formatter;
use crate::course_view::{CourseView, CourseViewKind};
use crate::description_formatter::TextLineKind;
use crate::description_localize::DescriptionLocalize;
use crate::distance_climb_report::{DistanceClimbReport, ViewerCourse};
use crate::event_db::RelaySettings;
use crate::event_db::{
    ControlLabelKind, ControlPoint, ControlPointKind, Course, CourseAppearance, CourseControl, CourseDesignator,
    CourseKind, DescriptionKind, FlaggingKind, Leg, LineKind, PrintArea, PunchPattern, PunchcardFormat, Special,
    SpecialKind,
};
use crate::geometry::{PointF, RectangleF};
use crate::leg_gap::LegGap;
use crate::map_util::find_purple::{self, PurpleColor};
use crate::misc_text;
use crate::object_store::Id;
use crate::query_event::{self, AddVariationResult, LegInsertionLoc};
use crate::relay_variations::RelayVariations;
use crate::selection_info::{SelectionInfo, SelectionKind};
use crate::special_color::SpecialColor;
use crate::symbol_db::SymbolLanguage;
use crate::symbol_text::SymbolText;
use crate::user_settings::UserSettings;
use crate::util::{self, NameStyle};
use pp_dotnet::dictionary::Dictionary;
use pp_terrain::map_source::{MapInventory, MapTerrainModel};
use std::sync::Arc;
use std::thread::JoinHandle;

/// The properties of a course in the course properties dialog (the `out` parameters of
/// `GetCurrentCourseProperties` and the arguments of `NewCourse` and `ChangeCurrentCourseProperties`).
#[derive(Debug, Clone, PartialEq)]
pub struct CourseProperties {
    /// The kind of course.
    pub course_kind: CourseKind,
    /// The name.
    pub course_name: String,
    /// How the controls are labeled.
    pub label_kind: ControlLabelKind,
    /// The column of the score.
    pub score_column: i32,
    /// The secondary title.
    pub secondary_title: Option<String>,
    /// The print scale.
    pub print_scale: f32,
    /// The climb.
    pub climb: f32,
    /// The length entered by hand, if any.
    pub length: Option<f32>,
    /// The kind of description.
    pub desc_kind: DescriptionKind,
    /// The ordinal of the first control.
    pub first_control_ordinal: i32,
    /// The course is hidden from the reports.
    pub hide_from_reports: bool,
}

/// The line properties of a line or rectangle special (`GetLineSpecialProperties`, `GetChangableLineProperties`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineProperties {
    /// The color (null in C# when the special has none).
    pub color: Option<SpecialColor>,
    /// The kind of line.
    pub line_kind: LineKind,
    /// The width of the line.
    pub line_width: f32,
    /// The size of the gaps.
    pub gap_size: f32,
    /// The size of the dashes.
    pub dash_size: f32,
    /// The corner radius.
    pub corner_radius: f32,
}

/// The text properties of a text special (`GetChangableTextProperties`, `GetAddTextDefaultProperties`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextProperties {
    /// The name of the font.
    pub font_name: String,
    /// Bold.
    pub font_bold: bool,
    /// Italic.
    pub font_italic: bool,
    /// The color (null in C# when the special has none).
    pub color: Option<SpecialColor>,
    /// The height of the font; negative for automatic size.
    pub font_height: f32,
}

/// What `CanAddTextLine` returns when a text line can be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLineInfo {
    /// The default text (`defaultText`).
    pub default_text: Option<String>,
    /// Where the line goes (`textLineKind`).
    pub text_line_kind: TextLineKind,
    /// The name of the object (`objectName`).
    pub object_name: String,
    /// The "this course only" option can be enabled (`enableThisCourse`).
    pub enable_this_course: bool,
}

impl Controller {
    // -----------------------------------------------------------------------------------------------------------
    // Deleting
    // -----------------------------------------------------------------------------------------------------------

    /// The selected object can be deleted: a control, special, text line or map exchange at a control, in the
    /// default mode (`CanDeleteSelection`).
    pub fn can_delete_selection(&mut self) -> ControllerResult<bool> {
        if !self.is_default_mode() {
            return Ok(false);
        }
        let selection = self.selection()?;
        Ok(matches!(
            selection.selection_kind,
            SelectionKind::Control
                | SelectionKind::Special
                | SelectionKind::TextLine
                | SelectionKind::MapExchangeOrFlipAtControl
        ))
    }

    /// Deletes the selected object (`DeleteSelection`).
    pub fn delete_selection(&mut self) -> ControllerResult<bool> {
        self.cancel_mode();
        let selection = self.selection()?;
        match selection.selection_kind {
            SelectionKind::Control => {
                if selection.selected_course_control.is_none() {
                    self.delete_control_from_all_controls(&selection)
                } else {
                    // Deleting one control from a course.
                    self.delete_control_from_course(
                        selection.active_course_designator.course_id(),
                        selection.selected_course_control,
                        command_name_text::DELETE_CONTROL(),
                    )
                }
            }
            SelectionKind::Special => {
                // We can delete any selected special.
                self.command(710, command_name_text::DELETE_OBJECT(), |db| {
                    change_event::delete_special(db, selection.selected_special)
                })?;
                Ok(true)
            }
            SelectionKind::TextLine => {
                // We can delete any selected text line.
                self.command(811, command_name_text::DELETE_TEXT_LINE(), |db| {
                    change_text_line(db, &selection, selection.selected_text_line_kind, None)
                })?;
                Ok(true)
            }
            SelectionKind::MapExchangeOrFlipAtControl => {
                // Remove the map exchange at this course control.
                self.command(812, command_name_text::DELETE_MAP_EXCHANGE_AT_CONTROL(), |db| {
                    change_event::change_control_exchange(db, selection.selected_course_control, MapExchangeType::None)
                })?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// The course control before the selected one in the active course (`PreviousCourseControlInSelection`).
    fn previous_course_control_in_selection(&mut self) -> ControllerResult<Id<CourseControl>> {
        let selected = self.selection()?.selected_course_control;
        let view = self.selection_mgr().active_course_view()?;
        if view.kind()? != CourseViewKind::Normal {
            return Ok(Id::none());
        }
        for (i, control_view) in view.control_views().iter().enumerate() {
            if control_view.course_control_ids.contains(&selected) {
                let prev_index = view.get_prev_control(i);
                if prev_index >= 0 {
                    return Ok(view.control_views()[prev_index as usize].course_control_ids[0]);
                }
            }
        }
        Ok(Id::none())
    }

    /// Deletes a control from a course, asking about the controls left unused, and selects the previous control
    /// (`DeleteControlFromCourse`).
    fn delete_control_from_course(
        &mut self,
        course_id: Id<Course>,
        course_control: Id<CourseControl>,
        command_name: &str,
    ) -> ControllerResult<bool> {
        let previous = self.previous_course_control_in_selection()?;
        self.event_db_mut().undo_mgr_mut().begin_command(177, command_name)?;
        let result = change_event::remove_course_control(self.event_db_mut(), course_id, course_control)
            .map_err(ControllerError::from)
            .and_then(|removed| self.ask_user_about_deleting_orphaned_controls(&removed));
        self.event_db_mut().undo_mgr_mut().end_command(177)?;
        result?;

        // Select the previous course control. Makes inserting a new control easier.
        if previous.is_not_none() && self.event_db().is_course_control_present(previous) {
            self.selection_mgr().select_course_control(previous)?;
        }
        Ok(true)
    }

    /// Deletes a control from the all controls collection, after asking when courses use it
    /// (`DeleteControlFromAllControls`).
    fn delete_control_from_all_controls(&mut self, selection: &SelectionInfo) -> ControllerResult<bool> {
        let mut delete = true; // actually delete the control?

        // If the control is used by any courses, ask the user if he is sure.
        let courses_using_control =
            query_event::courses_using_control(self.event_db(), selection.selected_control, true)?;
        if !courses_using_control.is_empty() {
            let control_name = format!(
                "\"{}\"",
                util::control_point_name(self.event_db(), selection.selected_control, NameStyle::Medium)?
            );
            let course_names = query_event::course_list(self.event_db(), &courses_using_control)?;
            let message = misc_text::DELETE_CONTROL_FROM_ALL_CONTROLS()
                .replace("{0}", &control_name)
                .replace("{1}", &course_names);
            delete = self.ui.yes_no_question(&message, false);
        }

        if !delete {
            return Ok(false);
        }
        // Actually delete the control; this removes it from the courses it is in too.
        self.command(176, command_name_text::DELETE_CONTROL(), |db| {
            change_event::remove_control(db, selection.selected_control)
        })?;
        Ok(true)
    }

    /// The current course can be deleted: not all controls (`CanDeleteCurrentCourse`).
    pub fn can_delete_current_course(&mut self) -> ControllerResult<bool> {
        Ok(self.selection()?.active_course_designator.is_not_all_controls())
    }

    /// Deletes the current course, asking about the controls left unused (`DeleteCurrentCourse`).
    pub fn delete_current_course(&mut self) -> ControllerResult<bool> {
        let designator = self.selection()?.active_course_designator;
        if designator.is_all_controls() {
            return Ok(false);
        }
        let designator = CourseDesignator::new(designator.course_id()); // all controls of this course.

        // First get a list of all the controls in the course being deleted.
        let mut used_controls = Vec::new();
        for course_control_id in query_event::enum_course_control_ids(self.event_db(), &designator)? {
            used_controls.push(self.event_db().get_course_control(course_control_id)?.control);
        }

        // Delete the course and course controls.
        self.event_db_mut().undo_mgr_mut().begin_command(712, command_name_text::DELETE_COURSE())?;
        let result = change_event::delete_course(self.event_db_mut(), designator.course_id())
            .map_err(ControllerError::from)
            .and_then(|()| self.ask_user_about_deleting_orphaned_controls(&used_controls));
        self.event_db_mut().undo_mgr_mut().end_command(712)?;
        result?;
        Ok(true)
    }

    /// Asks the user whether to remove the controls that no course uses any more
    /// (`AskUserAboutDeletingOrphanedControls`).
    fn ask_user_about_deleting_orphaned_controls(
        &mut self,
        possible_orphans: &[Id<ControlPoint>],
    ) -> ControllerResult<()> {
        // Determine if any of the controls are "orphaned".
        let mut orphaned = Vec::new();
        let mut orphaned_text = String::new();
        for &control_id in possible_orphans {
            if query_event::courses_using_control(self.event_db(), control_id, true)?.is_empty()
                && !orphaned.contains(&control_id)
            {
                orphaned.push(control_id);
                if !orphaned_text.is_empty() {
                    orphaned_text.push_str(", ");
                }
                orphaned_text.push_str(&format!(
                    "\"{}\"",
                    util::control_point_name(self.event_db(), control_id, NameStyle::Medium)?
                ));
            }
        }

        // If there are orphaned controls, ask the user whether to remove them also.
        if !orphaned.is_empty() {
            let format = if orphaned.len() == 1 {
                misc_text::DELETE_CONTROL_FROM_CONTROLS_COLLECTION()
            } else {
                misc_text::DELETE_MULTIPLE_CONTROLS_FROM_CONTROLS_COLLECTION()
            };
            if self.ui.yes_no_question(&format.replace("{0}", &orphaned_text), false) {
                for control_id in orphaned {
                    change_event::remove_control(self.event_db_mut(), control_id)?;
                }
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Courses
    // -----------------------------------------------------------------------------------------------------------

    /// The current course can be duplicated (`CanDuplicateCurrentCourse`).
    pub fn can_duplicate_current_course(&mut self) -> ControllerResult<bool> {
        Ok(self.selection()?.active_course_designator.is_not_all_controls())
    }

    /// Duplicates the current course, with all its course controls, with new properties; the kind of course
    /// cannot change (`DuplicateCurrentCourse`).
    pub fn duplicate_current_course(&mut self, p: &CourseProperties) -> ControllerResult<()> {
        let active = self.selection()?.active_course_designator;
        let current_course_id = active.course_id();
        let current_kind = self.event_db().get_course(current_course_id)?.kind;

        self.event_db_mut().undo_mgr_mut().begin_command(24713, command_name_text::DUPLICATE_COURSE())?;
        let result = (|| -> ControllerResult<()> {
            // Duplicate the course.
            let new_course_id = change_event::duplicate_course(self.event_db_mut(), current_course_id, &p.course_name)?;
            // Change properties as desired.
            change_course_properties(self.event_db_mut(), new_course_id, current_kind, p)?;
            // Show the new (duplicated) course, with the same part as before.
            let new_designator = if active.part() >= 0 {
                CourseDesignator::with_part(new_course_id, active.part())
            } else {
                CourseDesignator::new(new_course_id)
            };
            self.selection_mgr().select_course_view(new_designator)
        })();
        self.event_db_mut().undo_mgr_mut().end_command(24713)?;
        result
    }

    /// Adds a new course, with the unique start or finish if there is one (`NewCourse`).
    pub fn new_course(&mut self, p: &CourseProperties) -> ControllerResult<()> {
        self.event_db_mut().undo_mgr_mut().begin_command(713, command_name_text::NEW_COURSE())?;
        let result = (|| -> ControllerResult<()> {
            let new_course = change_event::create_course(
                self.event_db_mut(),
                p.course_kind,
                &p.course_name,
                p.label_kind,
                p.score_column,
                p.secondary_title.as_deref(),
                p.print_scale,
                p.climb,
                p.length,
                p.desc_kind,
                p.first_control_ordinal,
                true,
                p.hide_from_reports,
            )?;
            self.selection_mgr().select_course_view(CourseDesignator::new(new_course))
        })();
        self.event_db_mut().undo_mgr_mut().end_command(713)?;
        result
    }

    /// The properties of the current course can be changed (`CanChangeCourseProperties`).
    pub fn can_change_course_properties(&mut self) -> ControllerResult<bool> {
        Ok(self.selection()?.active_course_designator.is_not_all_controls())
    }

    /// The properties of the current course (`GetCurrentCourseProperties`).
    pub fn get_current_course_properties(&mut self) -> ControllerResult<CourseProperties> {
        let course_id = self.selection()?.active_course_designator.course_id();
        let course = self.event_db().get_course(course_id)?;
        Ok(CourseProperties {
            course_kind: course.kind,
            course_name: course.name.clone(),
            label_kind: course.label_kind,
            score_column: course.score_column,
            secondary_title: course.secondary_title.clone(),
            print_scale: course.print_scale,
            climb: course.climb,
            length: course.override_course_length,
            desc_kind: course.desc_kind,
            first_control_ordinal: course.first_control_ordinal,
            hide_from_reports: course.hide_from_reports,
        })
    }

    /// Changes the properties of the current course (`ChangeCurrentCourseProperties`).
    pub fn change_current_course_properties(&mut self, p: &CourseProperties) -> ControllerResult<()> {
        let course_id = self.selection()?.active_course_designator.course_id();
        self.command(888, command_name_text::CHANGE_COURSE_PROPERTIES(), |db| {
            change_course_properties(db, course_id, p.course_kind, p)
        })
    }

    /// The print scale and description kind of all controls (`GetAllControlsProperties`).
    pub fn get_all_controls_properties(&self) -> (f32, DescriptionKind) {
        let ev = self.event_db().get_event();
        (ev.all_controls_print_scale, ev.all_controls_desc_kind)
    }

    /// Changes the print scale and description kind of all controls (`ChangeAllControlsProperties`).
    pub fn change_all_controls_properties(
        &mut self,
        print_scale: f32,
        desc_kind: DescriptionKind,
    ) -> ControllerResult<()> {
        self.command(4888, command_name_text::CHANGE_ALL_CONTROLS_PROPERTIES(), |db| {
            change_event::change_all_controls_properties(db, print_scale, desc_kind)
        })
    }

    // -----------------------------------------------------------------------------------------------------------
    // Print areas
    // -----------------------------------------------------------------------------------------------------------

    /// The print area rectangle of a course and print area, in map units, the automatic or page-sized area
    /// computed (`GetPrintAreaRectangle(CourseDesignator, PrintArea)`).
    pub fn get_print_area_rectangle(
        &mut self,
        course_designator: &CourseDesignator,
        print_area: &PrintArea,
    ) -> ControllerResult<RectangleF> {
        self.check_map_display_file();
        Ok(self.doc.get_print_area_rectangle(course_designator, print_area)?)
    }

    /// The print area rectangle of a kind of print area (`GetPrintAreaRectangle(PrintAreaKind, PrintArea)`).
    pub fn get_print_area_rectangle_of_kind(
        &mut self,
        print_area_kind: PrintAreaKind,
        print_area: &PrintArea,
    ) -> ControllerResult<RectangleF> {
        let designator = self.course_designator_from_print_area_kind(print_area_kind)?;
        self.get_print_area_rectangle(&designator, print_area)
    }

    /// The current print area rectangle of a kind (`GetCurrentPrintAreaRectangle(PrintAreaKind)`).
    pub fn get_current_print_area_rectangle_of_kind(
        &mut self,
        print_area_kind: PrintAreaKind,
    ) -> ControllerResult<RectangleF> {
        let designator = self.course_designator_from_print_area_kind(print_area_kind)?;
        self.get_current_print_area_rectangle(&designator)
    }

    /// The print area rectangle of a course, the default position computed (`GetCurrentPrintAreaRectangle`).
    pub fn get_current_print_area_rectangle(
        &mut self,
        course_designator: &CourseDesignator,
    ) -> ControllerResult<RectangleF> {
        let print_area = query_event::get_print_area(self.event_db(), course_designator)?;
        self.get_print_area_rectangle(course_designator, &print_area)
    }

    /// The current print area of a kind (`GetCurrentPrintArea(PrintAreaKind)`).
    pub fn get_current_print_area_of_kind(&mut self, print_area_kind: PrintAreaKind) -> ControllerResult<PrintArea> {
        let designator = self.course_designator_from_print_area_kind(print_area_kind)?;
        self.get_current_print_area(&designator)
    }

    /// The print area of a course (`GetCurrentPrintArea(CourseDesignator)`).
    pub fn get_current_print_area(&mut self, course_designator: &CourseDesignator) -> ControllerResult<PrintArea> {
        Ok(query_event::get_print_area(self.event_db(), course_designator)?)
    }

    /// The course designator of a kind of print area (`CourseDesignatorFromPrintAreaKind`).
    fn course_designator_from_print_area_kind(&mut self, kind: PrintAreaKind) -> ControllerResult<CourseDesignator> {
        let active = self.selection()?.active_course_designator;
        Ok(match kind {
            PrintAreaKind::AllCourses => CourseDesignator::all_controls(),
            PrintAreaKind::OneCourse => CourseDesignator::new(active.course_id()),
            PrintAreaKind::OnePart => active,
        })
    }

    /// Updates the rectangle of the print area mode while the print area dialog changes it (`SetPrintAreaUpdate`).
    pub fn set_print_area_update(
        &mut self,
        print_area_kind: PrintAreaKind,
        print_area: &PrintArea,
    ) -> ControllerResult<()> {
        if self.with_rectangle_select(|_| ()).is_none() {
            return Ok(());
        }
        let rect = self.get_print_area_rectangle_of_kind(print_area_kind, print_area)?;
        let restrict = print_area.restrict_to_page_size;
        self.with_rectangle_select(|mode| {
            mode.set_rectangle(rect);
            mode.set_allow_dragging(true);
            mode.set_allow_resize(!restrict);
        });
        self.force_change_update(false);
        Ok(())
    }

    /// The rectangle of the print area mode; empty in other modes (`SetPrintAreaCurrentRectangle`).
    pub fn set_print_area_current_rectangle(&mut self) -> RectangleF {
        self.with_rectangle_select(|mode| mode.rectangle()).unwrap_or_default()
    }

    /// Ends the print area mode and sets the print area (`EndSetPrintArea`). The rectangle is always stored,
    /// even for an automatic print area, for backward compatibility.
    pub fn end_set_print_area(
        &mut self,
        print_area_kind: PrintAreaKind,
        print_area: &PrintArea,
    ) -> ControllerResult<()> {
        let Some(new_rectangle) = self.with_rectangle_select(|mode| mode.rectangle()) else { return Ok(()) };
        let mut print_area = *print_area;
        print_area.print_area_rectangle = new_rectangle;
        let active = self.selection()?.active_course_designator;
        let courses = query_event::sorted_course_ids(self.event_db(), true)?;
        self.command(1127, command_name_text::SET_PRINT_AREA(), |db| {
            if print_area_kind == PrintAreaKind::AllCourses {
                change_event::change_print_area(db, &CourseDesignator::all_controls(), true, print_area)?; // all controls
                for course_id in courses {
                    change_event::change_print_area(db, &CourseDesignator::new(course_id), true, print_area)?;
                }
                Ok(())
            } else {
                let designator =
                    if print_area_kind == PrintAreaKind::OneCourse { active.with_all_parts() } else { active.clone() };
                change_event::change_print_area(
                    db,
                    &designator,
                    print_area_kind == PrintAreaKind::OneCourse,
                    print_area,
                )
            }
        })?;
        self.default_command_mode();
        Ok(())
    }

    /// Updates the automatic print areas of the event after loading, for backward compatibility, without
    /// making a clean event dirty (`UpdateAutomaticPrintAreas`).
    pub(crate) fn update_automatic_print_areas(&mut self) -> ControllerResult<()> {
        let was_dirty = self.is_dirty();
        self.event_db_mut().undo_mgr_mut().begin_command(44527, "")?;
        let result = (|| -> ControllerResult<()> {
            self.update_automatic_print_area(&CourseDesignator::all_controls())?;
            for course_id in query_event::sorted_course_ids(self.event_db(), true)? {
                let designator = CourseDesignator::new(course_id);
                self.update_automatic_print_area(&designator)?;
                let parts = query_event::count_course_parts_with_default(self.event_db(), &designator, true)?;
                if parts > 1 {
                    for part in 0..parts {
                        self.update_automatic_print_area(&CourseDesignator::with_part(course_id, part))?;
                    }
                }
            }
            Ok(())
        })();
        self.event_db_mut().undo_mgr_mut().end_command(44527)?;
        if !was_dirty {
            // These changes shouldn't cause the file to become dirty if it wasn't already.
            self.event_db_mut().undo_mgr_mut().mark_clean()?;
        }
        result
    }

    /// Stores the default rectangle in an automatic print area, for backward compatibility when saving
    /// (`UpdateAutomaticPrintArea`).
    fn update_automatic_print_area(&mut self, course_designator: &CourseDesignator) -> ControllerResult<()> {
        if course_designator.is_not_all_controls()
            && !course_designator.all_parts()
            && !query_event::has_part_specific_print_area(self.event_db(), course_designator)?
        {
            return Ok(());
        }
        let mut print_area = query_event::get_print_area(self.event_db(), course_designator)?;
        if print_area.auto_print_area {
            print_area.print_area_rectangle = self.get_print_area_rectangle(course_designator, &print_area)?;
            change_event::change_print_area(self.event_db_mut(), course_designator, false, print_area)?;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Specials, bends and route options
    // -----------------------------------------------------------------------------------------------------------

    /// The line properties of the selected line or rectangle special of a kind (`selected_line_special`), else
    /// those of the special of that kind with the highest id, else the defaults (`GetLineSpecialProperties`).
    pub fn get_line_special_properties(
        &mut self,
        special_kind: SpecialKind,
        selected_line_special: bool,
    ) -> ControllerResult<LineProperties> {
        let of = |s: &Special| LineProperties {
            color: s.color,
            line_kind: s.line_kind,
            line_width: s.line_width,
            gap_size: s.gap_size,
            dash_size: s.dash_size,
            corner_radius: s.corner_radius,
        };
        if selected_line_special {
            let selection = self.selection()?;
            if selection.selection_kind == SelectionKind::Special {
                let special = self.event_db().get_special(selection.selected_special)?;
                if special.kind == special_kind {
                    return Ok(of(&special));
                }
            }
        }

        // We do not have a selected special of the given kind. Find the special with the highest id.
        let max = self
            .event_db()
            .all_special_pairs()
            .into_iter()
            .filter(|(_, s)| s.kind == special_kind)
            .reduce(|s1, s2| if s1.0.id > s2.0.id { s1 } else { s2 });
        Ok(match max {
            Some((_, special)) => of(&special),
            // No specials of the given kind. Use defaults.
            None => LineProperties {
                color: Some(nca::LINE_SPECIAL_COLOR),
                line_kind: LineKind::Single, // NormalCourseAppearance.lineSpecialKind
                line_width: nca::LINE_SPECIAL_WIDTH,
                gap_size: nca::LINE_SPECIAL_GAP_SIZE,
                dash_size: nca::LINE_SPECIAL_DASH_SIZE,
                corner_radius: 0.0,
            },
        })
    }

    /// Moves a special to new locations (`MoveSpecial(specialId, newLocations)`).
    pub fn move_special(&mut self, special_id: Id<Special>, new_locations: &[PointF]) -> ControllerResult<()> {
        self.command(871, command_name_text::MOVE_OBJECT(), |db| {
            change_event::change_special_locations(db, special_id, new_locations)
        })
    }

    /// Moves a description to new locations and changes its number of columns if it differs
    /// (`MoveSpecial(specialId, newLocations, numColumns)`).
    pub fn move_special_with_columns(
        &mut self,
        special_id: Id<Special>,
        new_locations: &[PointF],
        num_columns: i32,
    ) -> ControllerResult<()> {
        self.command(871, command_name_text::MOVE_OBJECT(), |db| {
            change_event::change_special_locations(db, special_id, new_locations)?;
            let current_num_columns = query_event::get_description_columns(db, special_id)?;
            if num_columns != current_num_columns {
                change_event::change_description_columns(db, special_id, num_columns)?;
            }
            Ok(())
        })
    }

    /// Moves a special by a translation (`MoveSpecialDelta`).
    pub fn move_special_delta(&mut self, special_id: Id<Special>, delta_x: f32, delta_y: f32) -> ControllerResult<()> {
        let mut new_locations = self.event_db().get_special(special_id)?.locations.clone();
        for p in &mut new_locations {
            p.x += delta_x;
            p.y += delta_y;
        }
        self.move_special(special_id, &new_locations)
    }

    /// Moves a special by changing one of its points (`MoveSpecialPoint`).
    pub fn move_special_point(
        &mut self,
        special_id: Id<Special>,
        old_point: PointF,
        new_point: PointF,
    ) -> ControllerResult<()> {
        let mut new_locations = self.event_db().get_special(special_id)?.locations.clone();
        for p in &mut new_locations {
            if *p == old_point {
                *p = new_point;
            }
        }
        self.move_special(special_id, &new_locations)
    }

    /// Moves a bend of a leg, or an end of a gap of the leg (`MoveLegBendOrGap`).
    pub fn move_leg_bend_or_gap(
        &mut self,
        course_control_id1: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        old_point: PointF,
        new_point: PointF,
    ) -> ControllerResult<()> {
        let control_id1 = self.event_db().get_course_control(course_control_id1)?.control;
        let control_id2 = self.event_db().get_course_control(course_control_id2)?.control;

        // We need to determine if the point moving is a bend or a gap start/end.
        let leg = self.event_db().get_leg(query_event::find_leg(self.event_db(), control_id1, control_id2)?)?;
        if leg.bends.as_ref().is_some_and(|b| b.contains(&old_point)) {
            // Handle must be a bend.
            self.command(877, command_name_text::MOVE_BEND(), |db| {
                change_event::move_leg_bend(db, control_id1, control_id2, old_point, new_point)
            })
        } else {
            // Handle must be a begin/end point of a gap.
            self.command(878, command_name_text::MOVE_GAP(), |db| {
                change_event::move_leg_gap(db, control_id1, control_id2, old_point, new_point)
            })
        }
    }

    /// A bend can be added to the selected leg or area special (`CanAddBend`).
    pub fn can_add_bend(&mut self) -> ControllerResult<CommandStatus> {
        Ok(combine_status(self.can_add_leg_bend()?, self.can_add_special_corner()?))
    }

    /// A bend can be removed from the selected leg or area special (`CanRemoveBend`).
    pub fn can_remove_bend(&mut self) -> ControllerResult<CommandStatus> {
        Ok(combine_status(self.can_remove_leg_bend()?, self.can_remove_special_corner()?))
    }

    /// A bend can always be added to a selected leg (`CanAddLegBend`).
    pub(crate) fn can_add_leg_bend(&mut self) -> ControllerResult<CommandStatus> {
        Ok(if self.selection()?.selection_kind == SelectionKind::Leg {
            CommandStatus::Enabled
        } else {
            CommandStatus::Disabled
        })
    }

    /// A corner can be added to a selected line or area special (`CanAddSpecialCorner`).
    pub(crate) fn can_add_special_corner(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Special {
            return Ok(CommandStatus::Disabled);
        }
        let kind = self.event_db().get_special(selection.selected_special)?.kind;
        Ok(
            if matches!(
                kind,
                SpecialKind::Boundary
                    | SpecialKind::Line
                    | SpecialKind::Dangerous
                    | SpecialKind::Construction
                    | SpecialKind::Oob
                    | SpecialKind::WhiteOut
            ) {
                CommandStatus::Enabled
            } else {
                CommandStatus::Disabled
            },
        )
    }

    /// Adds a bend to the selected leg or a corner to the selected special (`AddCorner`).
    pub fn add_corner(&mut self, new_corner: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Leg {
            let (c1, c2) = self.leg_controls(&selection)?;
            self.command(878, command_name_text::ADD_BEND(), |db| change_event::add_leg_bend(db, c1, c2, new_corner))?;
        } else if selection.selection_kind == SelectionKind::Special {
            self.command(879, command_name_text::ADD_BEND(), |db| {
                change_event::add_special_corner(db, selection.selected_special, new_corner)
            })?;
        }
        Ok(())
    }

    /// The controls at the ends of the selected leg.
    fn leg_controls(&self, selection: &SelectionInfo) -> ControllerResult<(Id<ControlPoint>, Id<ControlPoint>)> {
        let c1 = self.event_db().get_course_control(selection.selected_course_control)?.control;
        let c2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        Ok((c1, c2))
    }

    /// A route option can be drawn on the selected leg; not on the leg from the map issue point, which is measured
    /// along the purple line only (`CanAddLegRoute`).
    pub fn can_add_leg_route(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(CommandStatus::Disabled);
        }
        let control_id1 = self.event_db().get_course_control(selection.selected_course_control)?.control;
        if self.event_db().get_control(control_id1)?.kind == ControlPointKind::MapIssue {
            return Ok(CommandStatus::Disabled);
        }
        Ok(CommandStatus::Enabled)
    }

    /// Adds a route option to a leg, as one undo command (`AddLegRoute`).
    pub fn add_leg_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        intermediate_points: &[PointF],
    ) -> ControllerResult<()> {
        self.command(9101, command_name_text::ADD_LEG_ROUTE(), |db| {
            change_event::add_leg_route(db, control_id1, control_id2, intermediate_points, 0.0)
        })
    }

    /// Deletes a route option of a leg (`RemoveLegRoute`).
    pub fn remove_leg_route(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        route_index: i32,
    ) -> ControllerResult<()> {
        self.command(9102, command_name_text::REMOVE_LEG_ROUTE(), |db| {
            change_event::remove_leg_route(db, control_id1, control_id2, route_index)
        })
    }

    /// Sets the climb of a route option, entered by hand (`SetLegRouteClimb`).
    pub fn set_leg_route_climb(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        route_index: i32,
        climb: f32,
    ) -> ControllerResult<()> {
        let routes = query_event::get_leg_routes(self.event_db(), control_id1, control_id2)?;
        let route = usize::try_from(route_index).ok().and_then(|i| routes.get(i));
        match route {
            Some(r) if !(r.climb == climb && r.climb_manual) => {
                self.command(9103, command_name_text::CHANGE_LEG_ROUTE_CLIMB(), |db| {
                    change_event::change_leg_route_climb(db, control_id1, control_id2, route_index, climb, true)
                })
            }
            _ => Ok(()),
        }
    }

    /// Discards the climb entered by hand for a route option, so that the terrain model computes it again
    /// (`ResetLegRouteClimbToAuto`).
    pub fn reset_leg_route_climb_to_auto(
        &mut self,
        control_id1: Id<ControlPoint>,
        control_id2: Id<ControlPoint>,
        route_index: i32,
    ) -> ControllerResult<()> {
        let routes = query_event::get_leg_routes(self.event_db(), control_id1, control_id2)?;
        let route = usize::try_from(route_index).ok().and_then(|i| routes.get(i));
        match route {
            Some(r) if r.climb_manual => self.command(9104, command_name_text::CHANGE_LEG_ROUTE_CLIMB(), |db| {
                change_event::change_leg_route_climb(db, control_id1, control_id2, route_index, 0.0, false)
            }),
            _ => Ok(()),
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Terrain
    // -----------------------------------------------------------------------------------------------------------

    /// Measures the active course along the best route options, the climbs not entered by hand computed from the
    /// terrain model when it is ready (`GetDistanceClimbReport`).
    pub fn get_distance_climb_report(&mut self) -> ControllerResult<DistanceClimbReport> {
        self.terrain_manager.update(self.doc.event_db());
        let designator = self.active_designator()?;
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        Ok(DistanceClimbReport::create_with_climb_source(self.doc.event_db(), &view, Some(&self.terrain_manager))?)
    }

    /// The state of the terrain model, brought up to date with the event first (`TerrainModelState`).
    pub fn terrain_model_state(&mut self) -> TerrainModelState {
        self.terrain_manager.update(self.doc.event_db());
        self.terrain_manager.state()
    }

    /// The terrain model of the map, `None` if it is not ready (`TerrainModel`).
    pub fn terrain_model(&mut self) -> Option<Arc<MapTerrainModel>> {
        self.terrain_manager.update(self.doc.event_db());
        self.terrain_manager.model()
    }

    /// The contour interval, the index contour period and the symbol roles of the event (`GetTerrainSettings`).
    pub fn get_terrain_settings(&self) -> (f32, i32, Option<String>) {
        let ev = self.event_db().get_event();
        (ev.contour_interval, ev.index_contour_every, ev.terrain_roles.clone())
    }

    /// Changes the terrain settings of the event (`SetTerrainSettings`).
    pub fn set_terrain_settings(
        &mut self,
        contour_interval: f32,
        index_contour_every: i32,
        terrain_roles: Option<&str>,
    ) -> ControllerResult<()> {
        let ev = self.event_db().get_event();
        if ev.contour_interval == contour_interval
            && ev.index_contour_every == index_contour_every
            && ev.terrain_roles.as_deref() == terrain_roles
        {
            return Ok(());
        }
        self.command(9105, command_name_text::CHANGE_TERRAIN_SETTINGS(), |db| {
            change_event::change_terrain_settings(db, contour_interval, index_contour_every, terrain_roles)
        })
    }

    /// The symbol table of the OCAD map with the proposed terrain roles; `None` without an OCAD map or if it
    /// cannot be read (`GetTerrainMapInventory`).
    pub fn get_terrain_map_inventory(&self) -> Option<MapInventory> {
        let map_file = self.ocad_map_file()?;
        crate::terrain_manager::load_map(&map_file, &self.terrain_services()).ok().map(|map| MapInventory::create(&map))
    }

    /// The OCAD map file of the event, if it exists.
    fn ocad_map_file(&self) -> Option<String> {
        if self.map_type() != crate::event_db::MapType::OCAD {
            return None;
        }
        self.map_file_name().filter(|f| !f.is_empty() && std::path::Path::new(f).exists())
    }

    /// The services that read a map for the terrain model.
    fn terrain_services(&self) -> crate::terrain_manager::TerrainServices {
        crate::terrain_manager::TerrainServices {
            text_metrics: self.services.map.text_metrics.clone(),
            file_loader_provider: self.services.map.file_loader_provider.clone(),
        }
    }

    /// Sets the climb of the active course to the measured climb, rounded to the meter; false without an active
    /// course or a climb to apply (`ApplyMeasuredClimbToCourse`).
    pub fn apply_measured_climb_to_course(&mut self) -> ControllerResult<bool> {
        let course_id = self.selection()?.active_course_designator.course_id();
        if course_id.is_none() {
            return Ok(false);
        }
        let report = self.get_distance_climb_report()?;
        if report.legs.is_empty() {
            return Ok(false);
        }
        let new_climb = f64::from(report.total_climb).round_ties_even() as f32;
        if self.event_db().get_course(course_id)?.climb == new_climb {
            return Ok(true);
        }
        self.command(9106, command_name_text::CHANGE_CLIMB(), |db| {
            change_event::change_course_climb(db, course_id, new_climb)
        })?;
        Ok(true)
    }

    /// Builds a terrain model of the OCAD map with some settings, on another thread, without changing the event
    /// (`AnalyzeTerrainAsync`); the thread gives `None` without an OCAD map or if it cannot be read.
    pub fn analyze_terrain(
        &self,
        terrain_roles: Option<&str>,
        index_contour_every: i32,
    ) -> JoinHandle<Option<MapTerrainModel>> {
        let map_file = self.ocad_map_file();
        let services = self.terrain_services();
        let roles = terrain_roles.map(pp_terrain::roles::parse_roles);
        std::thread::spawn(move || {
            let map = crate::terrain_manager::load_map(&map_file?, &services).ok()?;
            Some(MapTerrainModel::build(&map, roles.as_ref(), index_contour_every))
        })
    }

    /// The courses of the event as the 3D terrain viewer shows them (`GetTerrainViewerCourses`).
    pub fn get_terrain_viewer_courses(&mut self) -> ControllerResult<Vec<ViewerCourse>> {
        self.terrain_manager.update(self.doc.event_db());
        Ok(DistanceClimbReport::create_viewer_courses(self.doc.event_db(), Some(&self.terrain_manager))?)
    }

    /// Exports the terrain model (DEM, mesh, viewer and notes) (`ExportTerrainModel`). Not ported yet: the
    /// exporter of the C# `TerrainModel/Export` folder (meshes and HTML viewer) is later work of the terrain
    /// project; the error says so.
    pub fn export_terrain_model(
        &mut self,
        _dem_file: &str,
        _cell_size_meters: f64,
    ) -> ControllerResult<Option<Vec<String>>> {
        Err(ControllerError::invalid_operation("The export of the terrain model (TerrainExporter) is not ported yet."))
    }

    // -----------------------------------------------------------------------------------------------------------
    // Legs and gaps
    // -----------------------------------------------------------------------------------------------------------

    /// Selects the leg between two course controls of the active course (`SelectLeg`).
    pub fn select_leg(
        &mut self,
        course_control_id1: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
    ) -> ControllerResult<()> {
        self.selection_mgr().select_leg(course_control_id1, course_control_id2, LegInsertionLoc::Normal)
    }

    /// The controls at the ends of the selected leg, if a leg is selected (`GetSelectedLeg`).
    pub fn get_selected_leg(&mut self) -> ControllerResult<Option<(Id<ControlPoint>, Id<ControlPoint>)>> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Leg { Ok(Some(self.leg_controls(&selection)?)) } else { Ok(None) }
    }

    /// A corner can be removed from the selected special: more than 3 corners for an area, 2 for a line
    /// (`CanRemoveSpecialCorner`).
    fn can_remove_special_corner(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Special {
            return Ok(CommandStatus::Disabled);
        }
        let special = self.event_db().get_special(selection.selected_special)?;
        let enabled = match special.kind {
            SpecialKind::Oob | SpecialKind::Dangerous | SpecialKind::Construction | SpecialKind::WhiteOut => {
                special.locations.len() > 3
            }
            SpecialKind::Boundary | SpecialKind::Line => special.locations.len() > 2,
            _ => false,
        };
        Ok(if enabled { CommandStatus::Enabled } else { CommandStatus::Disabled })
    }

    /// A bend can be removed from the selected leg (`CanRemoveLegBend`).
    fn can_remove_leg_bend(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(CommandStatus::Disabled);
        }
        let (c1, c2) = self.leg_controls(&selection)?;
        let leg_id = query_event::find_leg(self.event_db(), c1, c2)?;
        let has_bend =
            leg_id.is_not_none() && self.event_db().get_leg(leg_id)?.bends.as_ref().is_some_and(|b| !b.is_empty());
        Ok(if has_bend { CommandStatus::Enabled } else { CommandStatus::Disabled })
    }

    /// Deletes a corner of the selected special or a bend of the selected leg (`DeleteCorner`).
    pub fn delete_corner(&mut self, corner_location: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Special {
            self.command(8188, command_name_text::DELETE_CORNER(), |db| {
                change_event::remove_special_corner(db, selection.selected_special, corner_location)
            })
        } else {
            let (c1, c2) = self.leg_controls(&selection)?;
            self.command(8189, command_name_text::DELETE_BEND(), |db| {
                change_event::remove_leg_bend(db, c1, c2, corner_location)
            })
        }
    }

    /// A gap can be added to the selected control (normal or finish) or leg (`CanAddGap`).
    pub fn can_add_gap(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        Ok(match selection.selection_kind {
            SelectionKind::Control => {
                let kind = self.event_db().get_control(selection.selected_control)?.kind;
                if kind == ControlPointKind::Normal || kind == ControlPointKind::Finish {
                    CommandStatus::Enabled
                } else {
                    CommandStatus::Disabled
                }
            }
            SelectionKind::Leg => CommandStatus::Enabled, // Can add a gap to any leg.
            _ => CommandStatus::Disabled,
        })
    }

    /// The scale of the circle gaps of the active view (`ActiveCourseView.CircleGapScale(GetCourseAppearance())`).
    fn circle_gap_scale(&mut self) -> ControllerResult<f32> {
        let appearance = self.get_course_appearance();
        Ok(self.selection_mgr().active_course_view()?.circle_gap_scale(&appearance))
    }

    /// Adds a gap to the selected control at the angle of a location (`AddControlGap(gapLocation)`).
    pub fn add_control_gap(&mut self, gap_location: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Control {
            return Ok(());
        }
        // Determine the angle of the new gaps.
        let control = self.event_db().get_control(selection.selected_control)?;
        let angle =
            f64::from(gap_location.y - control.location.y).atan2(f64::from(gap_location.x - control.location.x));
        if angle.is_nan() {
            return Ok(()); // gapLocation must be the same.
        }
        // Change the gaps of the control.
        let scale = self.circle_gap_scale()?;
        self.command(8142, command_name_text::ADD_GAP(), |db| {
            let gaps = query_event::get_control_gaps(db, selection.selected_control, scale)?;
            let gaps = change_event::add_gap(gaps.as_deref(), angle);
            change_event::change_control_gaps(db, selection.selected_control, scale, gaps.as_deref())
        })
    }

    /// Adds a gap between two locations to the selected control (`AddControlGap(gapLocation1, gapLocation2)`).
    pub fn add_control_gap_between(&mut self, gap_location1: PointF, gap_location2: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Control {
            return Ok(());
        }
        let scale = self.circle_gap_scale()?;
        self.command(8142, command_name_text::ADD_GAP(), |db| {
            change_event::add_gap_to_control(db, scale, selection.selected_control, gap_location1, gap_location2)
        })
    }

    /// Moves an end of a gap of a control (`MoveControlGap`).
    pub fn move_control_gap(
        &mut self,
        control_id: Id<ControlPoint>,
        new_gaps: Option<&[CircleGap]>,
    ) -> ControllerResult<()> {
        let scale = self.circle_gap_scale()?;
        let gaps = CircleGap::simplify_gaps(new_gaps);
        self.command(8142, command_name_text::MOVE_GAP(), |db| {
            change_event::change_control_gaps(db, control_id, scale, gaps.as_deref())
        })
    }

    /// Adds a gap between two points to the selected leg (`AddLegGap(pt1, pt2)`).
    pub fn add_leg_gap(&mut self, pt1: PointF, pt2: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(());
        }
        let control_id1 = selection.selected_control;
        let control_id2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        // Figure out the new gaps.
        let path = query_event::get_leg_path(self.event_db(), control_id1, control_id2)?;
        let old_gaps = query_event::get_leg_gaps(self.event_db(), control_id1, control_id2)?;
        let new_gaps = LegGap::add_gap(&path, old_gaps.as_deref(), pt1, pt2);
        self.command(8642, command_name_text::ADD_GAP(), |db| {
            change_event::change_leg_gaps(db, control_id1, control_id2, new_gaps.as_deref())
        })
    }

    /// Adds a 2 mm gap around a point of the selected leg (`AddLegGap(ptCenter)`).
    pub fn add_leg_gap_at(&mut self, pt_center: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(());
        }
        let control_id1 = selection.selected_control;
        let control_id2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        let path = query_event::get_leg_path(self.event_db(), control_id1, control_id2)?;
        let (_, pt_on_path) = path.distance_from_point(pt_center);
        let dist = path.length_to_point(pt_on_path);
        let pt1 = path.point_at_length(dist - 1.0);
        let pt2 = path.point_at_length(dist + 1.0);
        self.add_leg_gap(pt1, pt2)
    }

    /// The selected control or leg has gaps to remove (`CanRemoveGap`).
    pub fn can_remove_gap(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        match selection.selection_kind {
            SelectionKind::Control => {
                let kind = self.event_db().get_control(selection.selected_control)?.kind;
                if kind != ControlPointKind::Normal && kind != ControlPointKind::Finish {
                    return Ok(CommandStatus::Disabled);
                }
                let scale = self.circle_gap_scale()?;
                let gaps = query_event::get_control_gaps(self.event_db(), selection.selected_control, scale)?;
                Ok(if gaps.is_some_and(|g| !g.is_empty()) { CommandStatus::Enabled } else { CommandStatus::Disabled })
            }
            SelectionKind::Leg => {
                // Does the leg have gaps?
                let control_id2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
                let gaps = query_event::get_leg_gaps(self.event_db(), selection.selected_control, control_id2)?;
                Ok(if gaps.is_some() { CommandStatus::Enabled } else { CommandStatus::Disabled })
            }
            _ => Ok(CommandStatus::Disabled),
        }
    }

    /// Removes the gap of the selected control at the angle of a location (`RemoveControlGap`).
    pub fn remove_control_gap(&mut self, gap_location: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Control {
            return Ok(());
        }
        // Determine the angle of the gap to remove.
        let control = self.event_db().get_control(selection.selected_control)?;
        let angle =
            f64::from(gap_location.y - control.location.y).atan2(f64::from(gap_location.x - control.location.x));
        if angle.is_nan() {
            return Ok(()); // gapLocation must be the same.
        }
        let scale = self.circle_gap_scale()?;
        self.command(8147, command_name_text::REMOVE_GAP(), |db| {
            let gaps = query_event::get_control_gaps(db, selection.selected_control, scale)?;
            let gaps = change_event::remove_gap(gaps.as_deref(), angle);
            change_event::change_control_gaps(db, selection.selected_control, scale, gaps.as_deref())
        })
    }

    /// Removes the gap of the selected leg at a location (`RemoveLegGap`).
    pub fn remove_leg_gap(&mut self, gap_location: PointF) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind != SelectionKind::Leg {
            return Ok(());
        }
        let control_id1 = selection.selected_control;
        let control_id2 = self.event_db().get_course_control(selection.selected_course_control2)?.control;
        self.command(8142, command_name_text::REMOVE_GAP(), |db| {
            change_event::remove_leg_gap(db, control_id1, control_id2, gap_location)
        })
    }

    /// The flagging of the selected leg, if a leg is selected (`CanSetLegFlagging`).
    pub fn can_set_leg_flagging(&mut self) -> ControllerResult<(CommandStatus, FlaggingKind)> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Leg {
            let (c1, c2) = self.leg_controls(&selection)?;
            Ok((CommandStatus::Enabled, query_event::get_leg_flagging(self.event_db(), c1, c2)?))
        } else {
            Ok((CommandStatus::Disabled, FlaggingKind::None))
        }
    }

    /// Sets the flagging of the selected leg (`SetLegFlagging`).
    pub fn set_leg_flagging(&mut self, flagging: FlaggingKind) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Leg {
            let (c1, c2) = self.leg_controls(&selection)?;
            self.command(851, command_name_text::SET_LEG_FLAGGING(), |db| {
                change_event::change_flagging(db, c1, c2, flagging)
            })?;
        }
        Ok(())
    }

    /// The controls that no course uses, with their medium names, in the order of the controls (`GetUnusedControls`).
    pub fn get_unused_controls(&self) -> ControllerResult<Vec<(Id<ControlPoint>, String)>> {
        let event_db = self.event_db();
        let mut list = Vec::new();
        for id in query_event::controls_unused_in_courses(event_db, true)? {
            list.push((id, util::control_point_name(event_db, id, NameStyle::Medium)?));
        }
        // List.Sort is not stable; the control ids are distinct, so the order is the same.
        let mut error = None;
        list.sort_by(|a, b| match query_event::compare_control_ids(event_db, a.0, b.0) {
            Ok(c) => c.cmp(&0),
            Err(e) => {
                error = Some(e);
                std::cmp::Ordering::Equal
            }
        });
        if let Some(e) = error {
            return Err(e.into());
        }
        Ok(list)
    }

    /// Removes controls (`RemoveControls`).
    pub fn remove_controls(&mut self, controls_to_remove: &[Id<ControlPoint>]) -> ControllerResult<()> {
        if !controls_to_remove.is_empty() {
            self.command(3311, command_name_text::REMOVE_UNUSED_CONTROLS(), |db| {
                for &control_id in controls_to_remove {
                    change_event::remove_control(db, control_id)?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// The courses that display the selected special (`CanChangeDisplayedCourses`): status, courses and whether
    /// all controls can be chosen.
    pub fn can_change_displayed_courses(
        &mut self,
    ) -> ControllerResult<(CommandStatus, Option<Vec<CourseDesignator>>, bool)> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Special {
            let courses =
                query_event::get_special_displayed_courses(self.event_db(), selection.selected_special, true)?;
            Ok((CommandStatus::Enabled, Some(courses), true))
        } else {
            Ok((CommandStatus::Disabled, None, false))
        }
    }

    /// Changes the courses that display the selected special (`ChangeDisplayedCourses`).
    pub fn change_displayed_courses(&mut self, displayed_courses: &[CourseDesignator]) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Special {
            self.command(852, command_name_text::CHANGE_DISPLAYED_COURSES(), |db| {
                change_event::change_displayed_courses(db, selection.selected_special, displayed_courses)
            })?;
        }
        Ok(())
    }

    /// The selected object is an optional crossing point special or a mandatory crossing point control.
    fn selected_crossing(&mut self) -> ControllerResult<Option<SelectionInfo>> {
        let selection = self.selection()?;
        let is_crossing = (selection.selection_kind == SelectionKind::Special
            && self.event_db().get_special(selection.selected_special)?.kind == SpecialKind::OptCrossing)
            || (selection.selection_kind == SelectionKind::Control
                && self.event_db().get_control(selection.selected_control)?.kind == ControlPointKind::CrossingPoint);
        Ok(is_crossing.then_some(selection))
    }

    /// Only crossing points (optional or mandatory) can be rotated (`CanRotate`).
    pub fn can_rotate(&mut self) -> ControllerResult<CommandStatus> {
        Ok(if self.selected_crossing()?.is_some() { CommandStatus::Enabled } else { CommandStatus::Disabled })
    }

    /// Rotates the selected crossing point (`Rotate`).
    pub fn rotate(&mut self, new_orientation: f32) -> ControllerResult<()> {
        let Some(selection) = self.selected_crossing()? else { return Ok(()) };
        if selection.selection_kind == SelectionKind::Special {
            self.command(8812, command_name_text::ROTATE(), |db| {
                change_event::change_special_orientation(db, selection.selected_special, new_orientation)
            })
        } else {
            self.command(8813, command_name_text::ROTATE(), |db| {
                change_event::change_control_orientation(db, selection.selected_control, new_orientation)
            })
        }
    }

    /// Only crossing points (optional or mandatory) can be stretched (`CanStretch`).
    pub fn can_stretch(&mut self) -> ControllerResult<CommandStatus> {
        self.can_rotate()
    }

    /// Stretches the selected crossing point (`Stretch`); the command of a control is named "Rotate", as in C#.
    pub fn stretch(&mut self, new_stretch: f32) -> ControllerResult<()> {
        let Some(selection) = self.selected_crossing()? else { return Ok(()) };
        if selection.selection_kind == SelectionKind::Special {
            self.command(8812, command_name_text::STRETCH(), |db| {
                change_event::change_special_stretch(db, selection.selected_special, new_stretch)
            })
        } else {
            self.command(8813, command_name_text::ROTATE(), |db| {
                change_event::change_control_stretch(db, selection.selected_control, new_stretch)
            })
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Texts and lines of specials
    // -----------------------------------------------------------------------------------------------------------

    /// Only text specials can have their text changed (`CanChangeText`).
    pub fn can_change_text(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        Ok(
            if selection.selection_kind == SelectionKind::Special
                && self.event_db().get_special(selection.selected_special)?.kind == SpecialKind::Text
            {
                CommandStatus::Enabled
            } else {
                CommandStatus::Disabled
            },
        )
    }

    /// The text of the selected text special (`GetChangableText`).
    pub fn get_changable_text(&mut self) -> ControllerResult<Option<String>> {
        if self.can_change_text()? != CommandStatus::Enabled {
            return Ok(None);
        }
        let special_id = self.selection()?.selected_special;
        Ok(self.event_db().get_special(special_id)?.text.clone())
    }

    /// The text properties of the selected text special, with true; else Arial in upper purple, automatic size,
    /// with false (`GetChangableTextProperties`).
    pub fn get_changable_text_properties(&mut self) -> ControllerResult<(bool, TextProperties)> {
        if self.can_change_text()? == CommandStatus::Enabled {
            let special_id = self.selection()?.selected_special;
            let special = self.event_db().get_special(special_id)?;
            Ok((
                true,
                TextProperties {
                    font_name: special.font_name.clone().unwrap_or_default(),
                    font_bold: special.font_bold,
                    font_italic: special.font_italic,
                    color: special.color,
                    font_height: special.font_height,
                },
            ))
        } else {
            Ok((
                false,
                TextProperties {
                    font_name: "Arial".to_string(),
                    font_bold: false,
                    font_italic: false,
                    color: Some(SpecialColor::UPPER_PURPLE),
                    font_height: -1.0,
                },
            ))
        }
    }

    /// The properties of a new text: those of the most recent text special, else the defaults; and whether the
    /// size is automatic (`GetAddTextDefaultProperties`).
    pub fn get_add_text_default_properties(&self) -> (TextProperties, bool) {
        let max = self
            .event_db()
            .all_special_pairs()
            .into_iter()
            .filter(|(_, s)| s.kind == SpecialKind::Text)
            .reduce(|s1, s2| if s1.0.id > s2.0.id { s1 } else { s2 });
        match max {
            Some((_, special)) => {
                // The text special with the largest id (most recently added).
                let auto_size = special.font_height < 0.0;
                (
                    TextProperties {
                        font_name: special.font_name.clone().unwrap_or_default(),
                        font_bold: special.font_bold,
                        font_italic: special.font_italic,
                        color: special.color,
                        font_height: if auto_size { 5.0 } else { special.font_height },
                    },
                    auto_size,
                )
            }
            None => {
                // No text specials. Use defaults.
                (
                    TextProperties {
                        font_name: nca::FONT_NAME_TEXT_SPECIAL.to_string(),
                        font_bold: true, // NormalCourseAppearance.fontEffectsTextSpecial = TextEffects.Bold
                        font_italic: false,
                        color: Some(nca::FONT_COLOR_TEXT_SPECIAL),
                        font_height: 5.0,
                    },
                    true,
                )
            }
        }
    }

    /// Changes the text of the selected text special (`ChangeText`).
    pub fn change_text(&mut self, new_text: &str, props: &TextProperties) -> ControllerResult<()> {
        if self.can_change_text()? == CommandStatus::Enabled {
            let special_id = self.selection()?.selected_special;
            self.command(7114, command_name_text::CHANGE_TEXT(), |db| {
                change_event::change_special_text(
                    db,
                    special_id,
                    new_text,
                    &props.font_name,
                    props.font_bold,
                    props.font_italic,
                    props.color.unwrap_or(SpecialColor::UPPER_PURPLE),
                    props.font_height,
                )
            })?;
        }
        Ok(())
    }

    /// Only line, rectangle and ellipse specials can have their line appearance changed
    /// (`CanChangeLineAppearance`).
    pub fn can_change_line_appearance(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Special {
            let kind = self.event_db().get_special(selection.selected_special)?.kind;
            if matches!(kind, SpecialKind::Line | SpecialKind::Rectangle | SpecialKind::Ellipse) {
                return Ok(CommandStatus::Enabled);
            }
        }
        Ok(CommandStatus::Disabled)
    }

    /// The line properties of the selected line special and whether to show the radius; always true, as in C#
    /// (`GetChangableLineProperties`).
    pub fn get_changable_line_properties(&mut self) -> ControllerResult<(bool, bool, LineProperties)> {
        if self.can_change_line_appearance()? == CommandStatus::Enabled {
            let special_id = self.selection()?.selected_special;
            let special = self.event_db().get_special(special_id)?;
            Ok((
                true,
                special.kind == SpecialKind::Rectangle,
                LineProperties {
                    color: special.color,
                    line_kind: special.line_kind,
                    line_width: special.line_width,
                    gap_size: special.gap_size,
                    dash_size: special.dash_size,
                    corner_radius: special.corner_radius,
                },
            ))
        } else {
            Ok((
                true,
                false,
                LineProperties {
                    color: Some(SpecialColor::UPPER_PURPLE),
                    line_kind: LineKind::Single,
                    line_width: 0.0,
                    gap_size: 0.0,
                    dash_size: 0.0,
                    corner_radius: 0.0,
                },
            ))
        }
    }

    /// Changes the line appearance of the selected special (`ChangeLineAppearance`).
    pub fn change_line_appearance(&mut self, p: &LineProperties) -> ControllerResult<()> {
        if self.can_change_line_appearance()? == CommandStatus::Enabled {
            let special_id = self.selection()?.selected_special;
            self.command(7154, command_name_text::CHANGE_LINE_APPEARANCE(), |db| {
                change_event::change_special_line_appearance(
                    db,
                    special_id,
                    p.color.unwrap_or(SpecialColor::UPPER_PURPLE),
                    p.line_kind,
                    p.line_width,
                    p.gap_size,
                    p.dash_size,
                    p.corner_radius,
                )
            })?;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Codes, loads, orders, symbol texts and languages
    // -----------------------------------------------------------------------------------------------------------

    /// The codes of all normal controls, in display order (`GetAllControlCodes`).
    pub fn get_all_control_codes(&self) -> ControllerResult<Vec<(Id<ControlPoint>, Option<String>)>> {
        let mut codes = Vec::new();
        for (id, control) in self.event_db().all_control_point_pairs() {
            if control.kind == ControlPointKind::Normal {
                codes.push((id, control.code.clone()));
            }
        }
        // Sort in the correct order to display (List.Sort with Util.CompareCodes).
        codes.sort_by(|a, b| util::compare_codes(a.1.as_deref(), b.1.as_deref()).cmp(&0));
        Ok(codes)
    }

    /// Changes the codes of several controls (`SetAllControlCodes`).
    pub fn set_all_control_codes(&mut self, new_codes: &[(Id<ControlPoint>, String)]) -> ControllerResult<()> {
        self.command(9912, command_name_text::CHANGE_CODES(), |db| {
            for (control_id, new_code) in new_codes {
                if db.get_control(*control_id)?.code.as_deref() != Some(new_code.as_str()) {
                    change_event::change_code(db, *control_id, new_code)?;
                }
            }
            Ok(())
        })
    }

    /// The loads of the courses, without the courses hidden from reports (`GetAllCourseLoads`).
    pub fn get_all_course_loads(&self) -> ControllerResult<Vec<CourseLoadInfo>> {
        let mut list = Vec::new();
        for course_id in query_event::sorted_course_ids(self.event_db(), false)? {
            let course = self.event_db().get_course(course_id)?;
            list.push(CourseLoadInfo { course_id, course_name: course.name.clone(), load: course.load });
        }
        Ok(list)
    }

    /// Sets the loads of the courses (`SetAllCourseLoads`).
    pub fn set_all_course_loads(&mut self, loads: &[CourseLoadInfo]) -> ControllerResult<()> {
        self.command(9315, command_name_text::SET_COURSE_LOAD(), |db| {
            for load in loads {
                change_event::change_course_load(db, load.course_id, load.load)?;
            }
            Ok(())
        })
    }

    /// The sort orders of all courses (`GetAllCourseOrders`).
    pub fn get_all_course_orders(&self) -> ControllerResult<Vec<CourseOrderInfo>> {
        let mut list = Vec::new();
        for course_id in query_event::sorted_course_ids(self.event_db(), true)? {
            let course = self.event_db().get_course(course_id)?;
            list.push(CourseOrderInfo { course_id, course_name: course.name.clone(), sort_order: course.sort_order });
        }
        Ok(list)
    }

    /// Sets the sort orders of the courses (`SetAllCourseOrders`).
    pub fn set_all_course_orders(&mut self, orders: &[CourseOrderInfo]) -> ControllerResult<()> {
        self.command(9375, command_name_text::CHANGE_COURSE_ORDER(), |db| {
            for order in orders {
                change_event::change_course_sort_order(db, order.course_id, order.sort_order)?;
            }
            Ok(())
        })
    }

    /// The custom symbol texts and keys of the event (`GetCustomSymbolText`).
    pub fn get_custom_symbol_text(&self) -> (Dictionary<String, Vec<SymbolText>>, Dictionary<String, bool>) {
        query_event::get_custom_symbol_text(self.event_db())
    }

    /// Sets the custom symbol texts and the description language (`SetCustomSymbolText`).
    pub fn set_custom_symbol_text(
        &mut self,
        custom_symbol_text: &Dictionary<String, Vec<SymbolText>>,
        custom_symbol_key: &Dictionary<String, bool>,
        description_lang_id: &str,
    ) -> ControllerResult<()> {
        self.command(9329, command_name_text::SET_CUSTOM_SYMBOL_TEXT(), |db| {
            change_event::change_description_language(db, description_lang_id)?;
            change_event::change_custom_symbol_text(db, custom_symbol_text, custom_symbol_key)
        })
    }

    /// The symbol database has a description language (`HasDescriptionLanguage`).
    pub fn has_description_language(&self, lang_id: &str) -> bool {
        self.symbol_db().has_language(lang_id)
    }

    /// Sets the description language (`SetDescriptionLanguage`).
    pub fn set_description_language(&mut self, description_lang_id: &str) -> ControllerResult<()> {
        self.command(9377, command_name_text::SET_DESCRIPTION_LANGUAGE(), |db| {
            change_event::change_description_language(db, description_lang_id)
        })
    }

    /// The default description language of new events: the one of the user settings, else the language of the
    /// user interface, without its region if needed, else English (`DefaultDescriptionLanguage` getter).
    pub fn default_description_language(&self) -> String {
        let mut default_lang =
            UserSettings::with_current(|s| s.default_description_language.clone()).unwrap_or_default();
        if default_lang.is_empty() {
            default_lang = self.doc.culture().to_string();
        }
        if self.has_description_language(&default_lang) {
            return default_lang;
        }
        // Truncate at the dash.
        if let Some(dash) = default_lang.find('-').filter(|&d| d > 0) {
            default_lang.truncate(dash);
        }
        if self.has_description_language(&default_lang) {
            return default_lang;
        }
        "en".to_string() // Use English.
    }

    /// Sets the default description language of new events, if it exists (`DefaultDescriptionLanguage` setter).
    pub fn set_default_description_language(&self, value: &str) {
        if self.has_description_language(value) {
            UserSettings::with_current(|s| s.default_description_language = Some(value.to_string()));
            let _ = UserSettings::save_current();
        }
    }

    // -----------------------------------------------------------------------------------------------------------
    // Variations and forks
    // -----------------------------------------------------------------------------------------------------------

    /// A variation can be added at the selected control, with the reason when it cannot (`CanAddVariation`).
    pub fn can_add_variation(&mut self) -> ControllerResult<(CommandStatus, &'static str)> {
        let selection = self.selection()?;
        let result = query_event::can_add_variation(
            self.event_db(),
            &selection.active_course_designator,
            selection.selected_course_control,
        )?;
        let reason = match result {
            AddVariationResult::CantAddInAllControls => misc_text::VARIATION_NOT_IN_ALL_CONTROLS(),
            AddVariationResult::CantAddInScoreCourse => misc_text::VARIATION_NOT_IN_SCORE_COURSE(),
            AddVariationResult::NoControlSelected => misc_text::VARIATION_MUST_SELECT_CONTROL(),
            AddVariationResult::CantAddToLastControl => misc_text::VARIATION_NOT_LAST_CONTROL(),
            AddVariationResult::CantAddToFinishControl => misc_text::VARIATION_NOT_FINISH(),
            AddVariationResult::VariationAlreadyExists => misc_text::VARIATION_ALREADY_EXISTS(),
            _ => misc_text::CANNOT_ADD_VARIATION(),
        };
        let status = if result == AddVariationResult::OK { CommandStatus::Enabled } else { CommandStatus::Disabled };
        Ok((status, reason))
    }

    /// Adds a variation (fork or loop) at the selected control; undone again with an error when the course then
    /// has too many variations, else the first branch is selected (`AddVariation`).
    pub fn add_variation(&mut self, loop_: bool, number_of_forks: i32) -> ControllerResult<()> {
        let selection = self.selection()?;
        let course_id = selection.active_course_designator.course_id();
        let selected_course_control = selection.selected_course_control;
        self.command(1992, command_name_text::ADD_VARIATION(), |db| {
            change_event::add_variation(
                db,
                &selection.active_course_designator,
                selected_course_control,
                loop_,
                number_of_forks,
            )
        })?;

        let total_variations = self.check_total_variations(course_id)?;
        if total_variations > MAX_TOTAL_VARIATIONS_ALLOWED {
            // Adding this variation created too many total variations.
            self.event_db_mut().undo()?;
            self.ui.error_message(
                &misc_text::TOO_MANY_VARIATIONS().replace("{0}", &MAX_TOTAL_VARIATIONS_ALLOWED.to_string()),
            );
        } else {
            // Select the first branch.
            let split = self.event_db().get_course_control(selected_course_control)?.split_course_controls.clone();
            let cc1 = split
                .and_then(|s| s.get(if loop_ { 1 } else { 0 }).copied())
                .ok_or_else(ControllerError::index_out_of_range)?;
            let cc2 = self.event_db().get_course_control(cc1)?.next_course_control;
            self.selection_mgr().select_leg(cc1, cc2, LegInsertionLoc::Normal)?;
        }
        self.ui.show_topology_view();
        Ok(())
    }

    /// The number of paths through the variations of a course (`CheckTotalVariations`).
    fn check_total_variations(&self, course_id: Id<Course>) -> ControllerResult<i32> {
        // The numbers of teams and legs are irrelevant.
        let relay_variations =
            RelayVariations::new(self.event_db(), course_id, &RelaySettings::with_teams_and_legs(1, 4))?;
        Ok(relay_variations.get_total_possible_paths())
    }

    /// A fork can be deleted at the selected control or leg (`CanDeleteFork`).
    pub fn can_delete_fork(&mut self) -> ControllerResult<CommandStatus> {
        let selection = self.selection()?;
        if selection.active_course_designator.is_all_controls() {
            return Ok(CommandStatus::Disabled);
        }
        let course_id = selection.active_course_designator.course_id();
        match selection.selection_kind {
            SelectionKind::Control | SelectionKind::MapExchangeOrFlipAtControl => {
                // Case 1: a selected control.
                let course_control = self.event_db().get_course_control(selection.selected_course_control)?;
                if !course_control.split
                    && query_event::get_fork_start(self.event_db(), course_id, selection.selected_course_control)?
                        .is_not_none()
                {
                    return Ok(CommandStatus::Enabled);
                }
            }
            // Case 2: a selected leg.
            SelectionKind::Leg
                if query_event::get_fork_start(self.event_db(), course_id, selection.selected_course_control)?
                    .is_not_none() =>
            {
                return Ok(CommandStatus::Enabled);
            }
            _ => {}
        }
        Ok(CommandStatus::Disabled)
    }

    /// Deletes the fork or loop of the selection (`DeleteFork`).
    pub fn delete_fork(&mut self) -> ControllerResult<()> {
        if self.can_delete_fork()? != CommandStatus::Enabled {
            return Ok(());
        }
        let selection = self.selection()?;
        let course_id = selection.active_course_designator.course_id();
        let fork_start = query_event::get_fork_start(self.event_db(), course_id, selection.selected_course_control)?;
        self.delete_control_from_course(course_id, fork_start, command_name_text::DELETE_FORK())?;
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Text lines
    // -----------------------------------------------------------------------------------------------------------

    /// A text line can be added for the selection, with its default text, position, object name and whether
    /// "this course only" can be chosen (`CanAddTextLine` with `out` parameters).
    pub fn can_add_text_line_info(&mut self) -> ControllerResult<Option<TextLineInfo>> {
        let selection = self.selection()?;
        let (text_line_kind, default_text) = match selection.selection_kind {
            SelectionKind::Control => (
                TextLineKind::AfterControl,
                self.event_db().get_control(selection.selected_control)?.desc_text_after.clone(),
            ),
            SelectionKind::TextLine => {
                let (line, _) = self.selection_mgr().get_selected_lines()?;
                let mut selection_mgr = self.selection_mgr();
                let description = selection_mgr.active_description()?;
                let text = usize::try_from(line)
                    .ok()
                    .and_then(|l| description.get(l))
                    .ok_or_else(ControllerError::index_out_of_range)?
                    .boxes
                    .first()
                    .cloned()
                    .flatten()
                    .map(|b| b.as_text().map(str::to_string).ok_or_else(ControllerError::invalid_cast))
                    .transpose()?;
                (selection.selected_text_line_kind, text)
            }
            _ => return Ok(None),
        };
        Ok(Some(TextLineInfo {
            default_text,
            text_line_kind,
            object_name: util::control_point_name(self.event_db(), selection.selected_control, NameStyle::Long)?,
            enable_this_course: selection.selected_course_control.is_not_none(),
        }))
    }

    /// A text line can be added for the selection (`CanAddTextLine()`).
    pub fn can_add_text_line(&mut self) -> ControllerResult<CommandStatus> {
        Ok(if self.can_add_text_line_info()?.is_some() { CommandStatus::Enabled } else { CommandStatus::Disabled })
    }

    /// Sets a text line of the selected object and selects it (`AddTextLine`).
    pub fn add_text_line(&mut self, text: Option<&str>, text_line_kind: TextLineKind) -> ControllerResult<()> {
        let selection = self.selection()?;
        if selection.selection_kind == SelectionKind::Control || selection.selection_kind == SelectionKind::TextLine {
            self.command(8173, command_name_text::ADD_TEXT_LINE(), |db| {
                change_text_line(db, &selection, text_line_kind, text)
            })?;
            if text.is_some_and(|t| !t.is_empty()) {
                // Select the new line.
                self.selection_mgr().select_text_line(
                    selection.selected_control,
                    selection.selected_course_control,
                    text_line_kind,
                );
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Punches, appearance, numbering
    // -----------------------------------------------------------------------------------------------------------

    /// The punch patterns of all controls (`GetAllPunchPatterns`).
    pub fn get_all_punch_patterns(&self) -> ControllerResult<Dictionary<String, Option<PunchPattern>>> {
        Ok(query_event::get_all_punch_patterns(self.event_db())?)
    }

    /// Changes the punch patterns (`SetAllPunchPatterns`).
    pub fn set_all_punch_patterns(
        &mut self,
        all_punches: &Dictionary<String, Option<PunchPattern>>,
    ) -> ControllerResult<()> {
        self.command(9711, command_name_text::CHANGE_PUNCH_PATTERNS(), |db| {
            change_event::set_all_punch_patterns(db, all_punches)
        })
    }

    /// A copy of the punch card format (`GetPunchcardFormat`).
    pub fn get_punchcard_format(&self) -> PunchcardFormat {
        self.event_db().get_event().punchcard_format.clone()
    }

    /// Changes the punch card format (`SetPunchcardFormat`).
    pub fn set_punchcard_format(&mut self, punchcard_format: &PunchcardFormat) -> ControllerResult<()> {
        self.command(9712, command_name_text::CHANGE_PUNCHCARD_FORMAT(), |db| {
            change_event::change_punchcard_format(db, punchcard_format)
        })
    }

    /// A copy of the course appearance (`GetCourseAppearance`).
    pub fn get_course_appearance(&self) -> CourseAppearance {
        self.doc.get_course_appearance()
    }

    /// The purple color to use (`GetPurpleColor`).
    pub fn get_purple_color(&self) -> PurpleColor {
        find_purple::get_purple_color(Some(self.doc.map_display()), Some(&self.get_course_appearance()))
    }

    /// Changes the course appearance (`SetCourseAppearance`).
    pub fn set_course_appearance(&mut self, course_appearance: &CourseAppearance) -> ControllerResult<()> {
        self.command(318, command_name_text::CHANGE_COURSE_APPEARANCE(), |db| {
            change_event::change_course_appearance(db, course_appearance)
        })
    }

    /// The colors of the underlying map, top to bottom, as OCAD id and name (`GetUnderlyingMapColors`).
    pub fn get_underlying_map_colors(&self) -> Vec<(i32, String)> {
        // The map colors of the underlying map are in reverse order.
        let colors = self.doc.map_display().get_map_colors();
        colors.iter().rev().map(|c| (i32::from(c.ocad_id()), c.name().unwrap_or_default().to_string())).collect()
    }

    /// The default layer of the lower purple (`GetDefaultLowerPurpleLayer`).
    pub fn get_default_lower_purple_layer(&self) -> i32 {
        find_purple::find_best_lower_purple_layer(&self.doc.map_display().get_map_colors())
    }

    /// The OCAD overprint effect is used (`OcadOverprintEffect`).
    pub fn ocad_overprint_effect(&self) -> bool {
        self.get_course_appearance().use_ocad_overprint
    }

    /// The map layer of the lower purple with upper and lower purple blending (`LowerPurpleMapLayer`).
    pub fn lower_purple_map_layer(&self) -> Option<i32> {
        self.doc.lower_purple_map_layer()
    }

    /// The first code of the automatic numbering and whether invertible codes are not allowed
    /// (`GetAutoNumbering`).
    pub fn get_auto_numbering(&self) -> (i32, bool) {
        query_event::get_auto_numbering(self.event_db())
    }

    /// Sets the automatic numbering, possibly renumbering the existing controls (`AutoNumbering`).
    pub fn auto_numbering(
        &mut self,
        first_code: i32,
        disallow_invertible_codes: bool,
        renumber_existing: bool,
    ) -> ControllerResult<()> {
        self.command(9913, command_name_text::AUTO_NUMBERING(), |db| {
            change_event::change_auto_numbering(db, first_code, disallow_invertible_codes)?;
            if renumber_existing {
                change_event::auto_renumber_controls(db)?;
            }
            Ok(())
        })
    }

    /// The description language (`GetDescriptionLanguage`).
    pub fn get_description_language(&self) -> String {
        self.event_db().get_event().description_lang_id.clone()
    }

    // -----------------------------------------------------------------------------------------------------------
    // The description panel
    // -----------------------------------------------------------------------------------------------------------

    /// A box of the description panel changed (`DescriptionChange`).
    pub fn description_change(
        &mut self,
        kind: DescriptionChangeKind,
        line: i32,
        box_index: i32,
        new_value: &DescriptionValue,
    ) -> ControllerResult<()> {
        let new_string_value = match new_value {
            DescriptionValue::Text(s) => s.clone(),
            _ => String::new(), // never null!
        };
        self.cancel_mode();
        let selection = self.selection()?;
        let course_id = selection.active_course_designator.course_id();
        // The ids of the description line, when the change needs them.
        let line_ids = |c: &mut Controller| -> ControllerResult<(Id<ControlPoint>, Id<CourseControl>)> {
            let mut selection_mgr = c.selection_mgr();
            let description = selection_mgr.active_description()?;
            let desc_line = usize::try_from(line)
                .ok()
                .and_then(|l| description.get(l))
                .ok_or_else(ControllerError::index_out_of_range)?;
            Ok((desc_line.control_id, desc_line.course_control_id))
        };

        match kind {
            DescriptionChangeKind::None => {}
            DescriptionChangeKind::Climb => {
                let new_climb = if new_string_value.is_empty() {
                    -1.0
                } else {
                    match parse_float(util::remove_meter_suffix(Some(&new_string_value)).as_deref()) {
                        Some(c) if (0.0..10000.0).contains(&c) => c,
                        _ => {
                            // Invalid climb value.
                            self.ui.error_message(&misc_text::BAD_CLIMB().replace("{0}", &new_string_value));
                            return Ok(());
                        }
                    }
                };
                self.command(108, command_name_text::CHANGE_CLIMB(), |db| {
                    change_event::change_course_climb(db, course_id, new_climb)
                })?;
            }
            DescriptionChangeKind::Length => {
                let new_length = if new_string_value.is_empty() {
                    -1.0
                } else {
                    match parse_float(util::remove_suffix(Some(&new_string_value), "km").as_deref()) {
                        Some(l) if l > 0.0 && l < 100.0 => l,
                        _ => {
                            // Invalid length value.
                            self.ui.error_message(&misc_text::BAD_LENGTH().replace("{0}", &new_string_value));
                            return Ok(());
                        }
                    }
                };
                // Convert km to meters.
                let length = if new_length > 0.0 { Some(new_length * 1000.0) } else { None };
                self.command(45108, command_name_text::CHANGE_CLIMB(), |db| {
                    change_event::change_course_override_length(db, course_id, length)
                })?;
            }
            DescriptionChangeKind::Score => {
                let new_score = if new_string_value.is_empty() {
                    0
                } else {
                    match parse_int(&new_string_value) {
                        Some(s) if (0..1000).contains(&s) => s,
                        _ => {
                            // Invalid score value.
                            self.ui.error_message(&misc_text::BAD_SCORE().replace("{0}", &new_string_value));
                            return Ok(());
                        }
                    }
                };
                let (_, course_control_id) = line_ids(self)?;
                self.command(107, command_name_text::CHANGE_SCORE(), |db| {
                    change_event::change_score(db, course_control_id, new_score)
                })?;
            }
            DescriptionChangeKind::SecondaryTitle => {
                self.command(106, command_name_text::CHANGE_TITLE(), |db| {
                    change_event::change_course_secondary_title(db, course_id, Some(&new_string_value))
                })?;
            }
            DescriptionChangeKind::CourseName => {
                self.command(105, command_name_text::CHANGE_COURSE_NAME(), |db| {
                    change_event::change_course_name(db, course_id, &new_string_value)
                })?;
            }
            DescriptionChangeKind::Title => {
                self.command(104, command_name_text::CHANGE_TITLE(), |db| {
                    change_event::change_event_title(db, &new_string_value)
                })?;
            }
            DescriptionChangeKind::Code => {
                let ids = line_ids(self)?;
                self.description_change_code(ids, &new_string_value, &selection)?
            }
            DescriptionChangeKind::DescriptionBox => {
                let (control_id, _) = line_ids(self)?;
                let symbol_number =
                    usize::try_from(box_index - 2).map_err(|_| ControllerError::index_out_of_range())?;
                self.command(101, command_name_text::CHANGE_SYMBOL(), |db| match new_value {
                    DescriptionValue::Null => {
                        change_event::change_description_symbol(db, control_id, symbol_number, None)
                    }
                    DescriptionValue::Symbol(symbol) => {
                        change_event::change_description_symbol(db, control_id, symbol_number, Some(symbol.id()))
                    }
                    // Must be column F.
                    DescriptionValue::Text(_) => {
                        change_event::change_column_f_text(db, control_id, Some(&new_string_value))
                    }
                })?;
            }
            DescriptionChangeKind::Directive => {
                // A directive change can't be text or empty, and must be box zero.
                let DescriptionValue::Symbol(symbol) = new_value else { return Err(ControllerError::invalid_cast()) };
                let (control_id, course_control_id) = line_ids(self)?;
                self.event_db_mut().undo_mgr_mut().begin_command(102, command_name_text::CHANGE_SYMBOL())?;
                let result = (|| -> ControllerResult<()> {
                    let mut update_control_symbol = true;
                    // Changing the directive on the finish may update the flagging instead.
                    if self.event_db().get_control(control_id)?.kind == ControlPointKind::Finish
                        && selection.active_course_designator.is_not_all_controls()
                    {
                        update_control_symbol =
                            self.update_finish_flagging(control_id, symbol.id(), &selection.active_course_designator)?;
                    }
                    // A map exchange at a control changes the attribute of the course control instead.
                    if symbol.kind() == 'Y' {
                        update_control_symbol = self.update_exchange_at_control(course_control_id, symbol.id())?;
                    }
                    if update_control_symbol {
                        change_event::change_description_symbol(self.event_db_mut(), control_id, 0, Some(symbol.id()))?;
                    }
                    Ok(())
                })();
                self.event_db_mut().undo_mgr_mut().end_command(102)?;
                result?;
            }
            DescriptionChangeKind::Key => {
                // Change the custom text of a symbol.
                let symbol_id = selection
                    .selected_key_symbol
                    .as_ref()
                    .ok_or_else(ControllerError::null_reference)?
                    .id()
                    .to_string();
                // Update the custom symbol text. An empty string means revert to the standard text.
                let (mut custom_symbol_text, mut custom_symbol_key) =
                    query_event::get_custom_symbol_text(self.event_db());
                if new_string_value.is_empty() {
                    custom_symbol_text.remove(&symbol_id);
                    custom_symbol_key.remove(&symbol_id);
                } else {
                    let texts = custom_symbol_text.get(&symbol_id).ok_or_else(|| {
                        ControllerError(format!("The given key '{symbol_id}' was not present in the dictionary."))
                    })?;
                    let new_texts: Vec<SymbolText> = texts
                        .iter()
                        .map(|t| {
                            let mut t = t.clone();
                            t.text = new_string_value.clone();
                            t
                        })
                        .collect();
                    custom_symbol_text.insert(symbol_id, new_texts);
                }
                self.command(9731, command_name_text::SET_CUSTOM_SYMBOL_TEXT(), |db| {
                    change_event::change_custom_symbol_text(db, &custom_symbol_text, &custom_symbol_key)
                })?;
            }
            DescriptionChangeKind::TextLine => {
                // Change a text line.
                self.command(8173, command_name_text::CHANGE_TEXT_LINE(), |db| {
                    change_text_line(db, &selection, selection.selected_text_line_kind, Some(&new_string_value))
                })?;
            }
        }
        Ok(())
    }

    /// The code box of a control changed (the `Code` case of `DescriptionChange`).
    fn description_change_code(
        &mut self,
        (control_id, course_control_id): (Id<ControlPoint>, Id<CourseControl>),
        new_code: &str,
        selection: &SelectionInfo,
    ) -> ControllerResult<()> {
        if self.event_db().get_control(control_id)?.code.as_deref() == Some(new_code) {
            return Ok(()); // no change to control.
        }
        if query_event::is_code_in_use(self.event_db(), Some(new_code))? {
            if selection.active_course_designator.is_all_controls() {
                // In all controls, we can't change to a control that is in use.
                self.ui.error_message(&misc_text::CODE_IN_USE().replace("{0}", new_code));
            } else {
                // In a course, we can change a control to another one by typing in its code.
                let new_control_id = query_event::find_code(self.event_db(), Some(new_code))?;
                self.command(193, command_name_text::CHANGE_CONTROL(), |db| {
                    change_event::change_control(db, course_control_id, new_control_id)
                })?;
            }
        } else {
            // The new code is not in use. Change the code to the new code after validating.
            let (valid, reason) = query_event::is_preferred_control_code(self.event_db(), Some(new_code))?;
            if let Some(reason) = reason {
                if valid {
                    self.ui.warning_message(reason); // valid, but not preferred. Warn the user but continue.
                } else {
                    self.ui.error_message(reason);
                }
            }
            if valid {
                self.command(103, command_name_text::CHANGE_CODE(), |db| {
                    change_event::change_code(db, control_id, new_code)
                })?;
            }
        }
        Ok(())
    }

    /// The flagging of the legs that end at the finish follows a new finish symbol; false if the symbol of the
    /// finish should not change (`UpdateFinishFlagging`).
    fn update_finish_flagging(
        &mut self,
        finish_id: Id<ControlPoint>,
        new_symbol_id: &str,
        active_course_designator: &CourseDesignator,
    ) -> ControllerResult<bool> {
        let mut modify_symbol_id = true;
        if active_course_designator.is_all_controls() {
            return Ok(true); // On all controls, just update the finish symbol.
        }
        // On courses, find the legs that end on the finish.
        for leg_info in query_event::enum_legs(self.event_db(), active_course_designator)? {
            if self.event_db().get_course_control(leg_info.course_control_id2)?.control != finish_id {
                continue;
            }
            let control1 = self.event_db().get_course_control(leg_info.course_control_id1)?.control;
            let control2 = self.event_db().get_course_control(leg_info.course_control_id2)?.control;
            match new_symbol_id {
                "14.1" => {
                    // Taped route to finish. Just update the flagging, which allows per-course flagging.
                    change_event::change_flagging(self.event_db_mut(), control1, control2, FlaggingKind::All)?;
                    modify_symbol_id = false;
                }
                "14.2" => {
                    // Navigate to the finish funnel.
                    let leg_id: Id<Leg> = query_event::find_leg(self.event_db(), control1, control2)?;
                    if leg_id.is_not_none() && self.event_db().get_leg(leg_id)?.flagging == FlaggingKind::All {
                        change_event::change_flagging(self.event_db_mut(), control1, control2, FlaggingKind::None)?;
                    }
                }
                "14.3" => change_event::change_flagging(self.event_db_mut(), control1, control2, FlaggingKind::None)?,
                _ => {} // Unexpected symbol id.
            }
        }
        Ok(modify_symbol_id)
    }

    /// A map exchange or flip at a control changes the course control; the symbol of the control does not
    /// change (`UpdateExchangeAtControl`).
    fn update_exchange_at_control(
        &mut self,
        course_control_id: Id<CourseControl>,
        new_symbol_id: &str,
    ) -> ControllerResult<bool> {
        match new_symbol_id {
            "13.5control" => change_event::change_control_exchange(
                self.event_db_mut(),
                course_control_id,
                MapExchangeType::Exchange,
            )?,
            "15.6" => {
                change_event::change_control_exchange(self.event_db_mut(), course_control_id, MapExchangeType::MapFlip)?
            }
            _ => {} // Unexpected symbol id.
        }
        Ok(false)
    }

    /// A map exchange can be added at a control: in a course that is not a score course
    /// (`CanAddMapExchangeControl`).
    pub fn can_add_map_exchange_control(&mut self) -> ControllerResult<CommandStatus> {
        let designator = self.selection()?.active_course_designator;
        if designator.is_all_controls() || self.event_db().get_course(designator.course_id())?.kind == CourseKind::Score
        {
            return Ok(CommandStatus::Disabled);
        }
        Ok(CommandStatus::Enabled)
    }

    /// A map flip can be added at a control: not with the 2004 standard (`CanAddMapFlipControl`).
    pub fn can_add_map_flip_control(&mut self) -> ControllerResult<CommandStatus> {
        if self.get_description_standard() == "2004" {
            return Ok(CommandStatus::Disabled);
        }
        self.can_add_map_exchange_control()
    }

    /// A separate map exchange can be added: not in a score course (`CanAddMapExchangeSeparate`).
    pub fn can_add_map_exchange_separate(&mut self) -> ControllerResult<CommandStatus> {
        let designator = self.selection()?.active_course_designator;
        if designator.is_all_controls() {
            return Ok(CommandStatus::Enabled);
        }
        if self.event_db().get_course(designator.course_id())?.kind == CourseKind::Score {
            return Ok(CommandStatus::Disabled);
        }
        Ok(CommandStatus::Enabled)
    }

    /// Expands the text macros of a text with the current state (`ExpandText`).
    pub fn expand_text(&mut self, text: &str) -> ControllerResult<String> {
        let designator = self.active_designator()?;
        let view = CourseView::create_viewing_course_view(self.doc.event_db(), &designator)?;
        Ok(course_formatter::expand_text(self.doc.event_db(), &view, text)?)
    }

    // -----------------------------------------------------------------------------------------------------------
    // Moving controls
    // -----------------------------------------------------------------------------------------------------------

    /// Moves a control of the current course; if other courses share it, asks whether to move it for all courses
    /// or to create a new control for this course (`MoveControlInCurrentCourse`).
    pub fn move_control_in_current_course(
        &mut self,
        control_id: Id<ControlPoint>,
        new_location: PointF,
    ) -> ControllerResult<()> {
        let current_course = self.selection()?.active_course_designator;
        if !current_course.is_all_controls() {
            let course_id = current_course.course_id();
            let course_controls = query_event::get_course_controls_in_course(
                self.event_db(),
                &CourseDesignator::new(course_id),
                control_id,
            )?;
            let first = *course_controls.first().ok_or_else(ControllerError::index_out_of_range)?;
            if let Some(other_courses) =
                query_event::should_warn_about_moving_control(self.event_db(), course_id, first, new_location)?
            {
                let course_list = query_event::course_list(self.event_db(), &other_courses)?;
                let code = self.event_db().get_control(control_id)?.code.clone().unwrap_or_default();
                match self.ui.moving_shared_control(&code, &course_list) {
                    YesNoCancel::Cancel => return Ok(()), // Cancel: do nothing.
                    YesNoCancel::No => {
                        // Create a new control at the location.
                        return self.command(9137, command_name_text::MOVE_CONTROL(), |db| {
                            let new_code = query_event::next_unused_control_code(db)?;
                            let kind = db.get_control(control_id)?.kind;
                            let new_control_id =
                                change_event::add_control_point(db, kind, Some(&new_code), new_location, 0.0)?;
                            change_event::replace_control_in_course(db, course_id, control_id, new_control_id)
                        });
                    }
                    _ => {} // Fall through to moving the control.
                }
            }
        }

        // Just move the control.
        self.command(137, command_name_text::MOVE_CONTROL(), |db| {
            change_event::change_control_location(db, control_id, new_location)
        })
    }

    /// Moves the number of a control; on top of the control it goes back to its default location
    /// (`MoveControlNumber`).
    pub fn move_control_number(
        &mut self,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        new_location: PointF,
    ) -> ControllerResult<()> {
        let appearance = self.get_course_appearance();
        let course_obj_ratio = self.selection_mgr().active_course_view()?.course_obj_ratio(&appearance);
        let control_location = self.event_db().get_control(control_id)?.location;

        // If moving the control number on top of the circle, go to the default location.
        let outside_diameter = self.event_db().get_event().course_appearance.control_circle_outside_diameter();
        let default_location = pp_graphics::geometry::distance(control_location, new_location)
            <= f64::from((outside_diameter / 2.0) * course_obj_ratio);
        self.command(138, command_name_text::MOVE_CONTROL_NUMBER(), |db| {
            if course_control_id.is_none() {
                let angle = (f64::from(new_location.y - control_location.y)
                    .atan2(f64::from(new_location.x - control_location.x))
                    * 180.0
                    / std::f64::consts::PI) as f32;
                change_event::change_all_controls_code_location(db, control_id, !default_location, angle)
            } else {
                change_event::change_number_location(db, course_control_id, !default_location, new_location)
            }
        })
    }

    /// Moves a course control to another place of the course, as from the topology view; split controls
    /// cannot be moved (`RearrangeControl`).
    pub fn rearrange_control(
        &mut self,
        course_control_to_move: Id<CourseControl>,
        course_control_dest1: Id<CourseControl>,
        course_control_dest2: Id<CourseControl>,
        leg_insertion_loc: LegInsertionLoc,
    ) -> ControllerResult<bool> {
        let course_id = self.selection()?.active_course_designator.course_id();

        // Get the correct insertion point.
        let (mut dest1, mut dest2, mut loc) = (course_control_dest1, course_control_dest2, leg_insertion_loc);
        query_event::find_control_insertion_point(
            self.event_db(),
            &CourseDesignator::new(course_id),
            &mut dest1,
            &mut dest2,
            &mut loc,
        )?;

        // Can't move a split control.
        if self.event_db().get_course_control(course_control_to_move)?.split {
            self.ui.error_message(misc_text::CANT_REARRANGE_SPLIT_CONTROL());
            return Ok(false);
        }

        let new_course_control = self.command(139, command_name_text::MOVE_CONTROL(), |db| {
            change_event::move_control_in_course(db, course_id, course_control_to_move, dest1, dest2, loc)
        })?;
        if new_course_control.is_not_none() && self.event_db().is_course_control_present(new_course_control) {
            self.selection_mgr().select_course_control(new_course_control)?;
        }
        Ok(true)
    }

    /// Begins moving all controls: shows all controls with nothing selected (`BeginMoveAllControls`).
    pub fn begin_move_all_controls(&mut self) -> ControllerResult<()> {
        let mut selection_mgr = self.selection_mgr();
        selection_mgr.select_course_view(CourseDesignator::all_controls())?;
        selection_mgr.clear_selection();
        Ok(())
    }

    /// Undoes the commands back to and including the last "Move All Controls".
    pub(crate) fn undo_previous_move_all_controls(&mut self) -> ControllerResult<()> {
        while self.undo_mgr().can_undo() && self.undo_mgr().undo_name()? != command_name_text::MOVE_ALL_CONTROLS() {
            self.event_db_mut().undo()?;
        }
        if self.undo_mgr().can_undo() {
            self.event_db_mut().undo()?;
        }
        Ok(())
    }

    /// Ends moving all controls, undoing the moves if asked (`FinishMoveAllControls`).
    pub fn finish_move_all_controls(&mut self, cancel_previous_updates: bool) -> ControllerResult<()> {
        if cancel_previous_updates {
            self.undo_previous_move_all_controls()?;
        }
        self.default_command_mode();
        Ok(())
    }

    // -----------------------------------------------------------------------------------------------------------
    // Symbol texts and standards
    // -----------------------------------------------------------------------------------------------------------

    /// Runs a change of the symbols file of the program (the debug-level commands) and uses the changed database.
    fn localize(
        &mut self,
        f: impl FnOnce(&mut DescriptionLocalize<'_>) -> crate::symbol_db::DescriptionResult<()>,
    ) -> ControllerResult<()> {
        let mut symbol_db = (**self.symbol_db()).clone();
        let result = {
            let mut localizer = DescriptionLocalize::new(&mut symbol_db);
            f(&mut localizer)
        };
        self.doc.set_symbol_db(symbol_db);
        Ok(result?)
    }

    /// Adds a localization language of the descriptions, a debug-level command (`AddDescriptionLanguage`).
    pub fn add_description_language(
        &mut self,
        symbol_language: &SymbolLanguage,
        lang_id_copy_from: &str,
    ) -> ControllerResult<()> {
        self.localize(|l| l.add_language(symbol_language, lang_id_copy_from))
    }

    /// Adds localized description texts permanently, a debug-level command (`AddDescriptionTexts`).
    pub fn add_description_texts(
        &mut self,
        symbol_texts: &[(String, Vec<SymbolText>)],
        symbol_names: &[(String, Vec<SymbolText>)],
    ) -> ControllerResult<()> {
        self.localize(|l| {
            l.customize_description_names(symbol_names)?;
            l.customize_description_texts(symbol_texts)
        })
    }

    /// Merges another symbols file (`MergeSymbolsXml`).
    pub fn merge_symbols_xml(&mut self, filename: &str, lang_id: &str) -> ControllerResult<()> {
        self.localize(|l| l.merge_symbols_file(filename, lang_id))
    }

    /// The description standard of the symbol database (`GetDescriptionStandard`).
    pub fn get_description_standard(&self) -> String {
        self.symbol_db().standard().to_string()
    }

    /// Changes the description standard and updates the descriptions to it (`ChangeDescriptionStandard`).
    pub fn change_description_standard(&mut self, new_description_std: &str) -> ControllerResult<()> {
        let old = self.get_description_standard();
        if old != new_description_std {
            self.doc.set_description_standard(new_description_std);
            let symbol_db = self.symbol_db().clone();
            self.command(2971, command_name_text::CHANGE_DESCRIPTION_STANDARD(), |db| {
                change_event::update_description_to_match_standard(db, &symbol_db)
            })?;
        }
        Ok(())
    }

    /// The map standard of the course appearance (`GetMapStandard`).
    pub fn get_map_standard(&self) -> String {
        self.event_db().get_event().course_appearance.map_standard.clone()
    }

    /// Changes the map standard (`ChangeMapStandard`).
    pub fn change_map_standard(&mut self, new_map_std: &str) -> ControllerResult<()> {
        if self.get_map_standard() != new_map_std {
            let mut appearance = self.event_db().get_event().course_appearance.clone();
            appearance.map_standard = new_map_std.to_string();
            self.command(2571, command_name_text::CHANGE_MAP_STANDARD(), |db| {
                change_event::change_course_appearance(db, &appearance)
            })?;
        }
        Ok(())
    }
}

/// Combines two statuses: enabled if either is, else disabled if either is, else hidden (`CombineStatus`).
fn combine_status(status1: CommandStatus, status2: CommandStatus) -> CommandStatus {
    if status1 == CommandStatus::Enabled || status2 == CommandStatus::Enabled {
        CommandStatus::Enabled
    } else if status1 == CommandStatus::Disabled || status2 == CommandStatus::Disabled {
        CommandStatus::Disabled
    } else {
        CommandStatus::Hidden
    }
}

/// Changes the text line of the selection: of the control for the text lines of all courses, else of the
/// course control (the `ChangeTextLine` calls of `DeleteSelection`, `AddTextLine` and `DescriptionChange`).
fn change_text_line(
    db: &mut crate::event_db::EventDB,
    selection: &SelectionInfo,
    text_line_kind: TextLineKind,
    text: Option<&str>,
) -> change_event::ChangeResult<()> {
    if text_line_kind == TextLineKind::BeforeControl || text_line_kind == TextLineKind::AfterControl {
        change_event::change_text_line_control(
            db,
            selection.selected_control,
            text,
            text_line_kind == TextLineKind::BeforeControl,
        )
    } else {
        change_event::change_text_line_course_control(
            db,
            selection.selected_course_control,
            text,
            text_line_kind == TextLineKind::BeforeCourseControl,
        )
    }
}

/// `ChangeEvent.ChangeCourseProperties` with the properties of a dialog and a course kind.
fn change_course_properties(
    db: &mut crate::event_db::EventDB,
    course_id: Id<Course>,
    course_kind: CourseKind,
    p: &CourseProperties,
) -> change_event::ChangeResult<()> {
    change_event::change_course_properties(
        db,
        course_id,
        course_kind,
        &p.course_name,
        p.label_kind,
        p.score_column,
        p.secondary_title.as_deref(),
        p.print_scale,
        p.climb,
        p.length,
        p.desc_kind,
        p.first_control_ordinal,
        p.hide_from_reports,
    )
}

/// `float.TryParse` with the invariant culture (the culture of the tests): leading and trailing white space, a
/// sign, digits with a decimal point and an exponent.
fn parse_float(text: Option<&str>) -> Option<f32> {
    let t = text?.trim();
    // NumberStyles.AllowThousands: group separators in the integer part.
    let t = match t.find('.') {
        Some(dot) => format!("{}{}", t[..dot].replace(',', ""), &t[dot..]),
        None => t.replace(',', ""),
    };
    let t = t.as_str();
    if t.is_empty() || t.contains(|c: char| c.is_alphabetic() && c != 'e' && c != 'E') {
        return None;
    }
    t.parse::<f32>().ok()
}

/// `int.TryParse` with the invariant culture: white space and a sign allowed.
fn parse_int(text: &str) -> Option<i32> {
    text.trim().parse::<i32>().ok()
}
