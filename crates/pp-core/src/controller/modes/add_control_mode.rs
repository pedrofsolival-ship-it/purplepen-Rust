// Copyright (c) 2006-2008, Peter Golde. All rights reserved; see the full notice in `mod.rs`.

//! `AddControlMode.cs`: the modes that add a control point ([`AddControlMode`]), a point special
//! ([`AddPointSpecialMode`]) and a line or area special ([`AddLineAreaSpecialMode`]).

use super::{appearance_and_ratio, highlights, offset_location, report};
use crate::change_event::{self, ChangeResult, MapExchangeType};
use crate::controller::{
    CommandMode, Controller, ControllerError, ControllerResult, DragAction, Pane, command_name_text,
    convert_text_parts_to_tool_tip,
};
use crate::course_formatter;
use crate::course_obj::{CourseLayer, CourseObj, CrossHairOptions, MapIssueRenderStyle, MousePointerShape};
use crate::event_db::{
    ControlPoint, ControlPointKind, CourseAppearance, CourseControl, CourseDesignator, CourseKind, EventDB,
    MapIssueKind, Special, SpecialKind,
};
use crate::geometry::{self, PointF};
use crate::highlights::MapViewerHighlight;
use crate::object_store::Id;
use crate::query_event::{self, LegInsertionLoc};
use crate::selection_describer;
use crate::selection_info::SelectionKind;
use crate::status_bar_text;
use crate::sym_path::SymPath;
use std::sync::Arc;

/// The mode to add a control, start, finish, crossing point, map exchange or map issue point (`AddControlMode`).
#[derive(Debug)]
pub struct AddControlMode {
    /// Adding to all controls (true), or to a course (false) (`allControls`).
    all_controls: bool,
    /// The kind of control being added (`controlKind`).
    control_kind: ControlPointKind,
    /// If not none, the kind is normal and a control becomes a map exchange (`mapExchangeType`).
    map_exchange_type: MapExchangeType,
    /// The kind of map issue point (`mapIssueKind`).
    map_issue_kind: MapIssueKind,
    /// The ratio of the course objects (`courseObjRatio`).
    course_obj_ratio: f32,
    /// The appearance of the course (`appearance`).
    appearance: CourseAppearance,
    /// The highlight of the control being created (`highlight`).
    highlight: Option<CourseObj>,
    /// The legs to and from it, also shown (`additionalHighlights`).
    additional_highlights: Vec<CourseObj>,
}

impl AddControlMode {
    /// The mode for a kind of control (`new AddControlMode(...)`).
    pub fn new(
        controller: &mut Controller,
        all_controls: bool,
        control_kind: ControlPointKind,
        map_exchange_type: MapExchangeType,
        map_issue_kind: MapIssueKind,
    ) -> ControllerResult<AddControlMode> {
        let (appearance, course_obj_ratio) = appearance_and_ratio(controller)?;
        Ok(AddControlMode {
            all_controls,
            control_kind,
            map_exchange_type,
            map_issue_kind,
            course_obj_ratio,
            appearance,
            highlight: None,
            additional_highlights: Vec::new(),
        })
    }

    /// The existing control under a point, or none for a new control, and the location of the highlight
    /// (`HitTestPoint`).
    fn hit_test_point(
        &self,
        controller: &mut Controller,
        mouse_location: PointF,
        pixel_size: f32,
    ) -> ControllerResult<(Id<ControlPoint>, PointF)> {
        let new_location = offset_location(mouse_location, pixel_size);
        if self.all_controls {
            // If all controls, always new control.
            return Ok((Id::none(), new_location));
        }

        // Are we over a control we might add?
        let layout = controller.get_course_layout()?;
        let is_point = |co: &CourseObj| co.as_point().is_some();
        if let Some(course_obj) =
            layout.hit_test(mouse_location, pixel_size, CourseLayer::ALL_CONTROLS, Some(&is_point))
        {
            return Ok((course_obj.control_id, point_location(course_obj)));
        }
        let Some(course_obj) = layout.hit_test(mouse_location, pixel_size, CourseLayer::MAIN_COURSE, Some(&is_point))
        else {
            return Ok((Id::none(), new_location));
        };
        if course_obj.control_id.is_not_none() {
            // Allow selecting a control in the current course for a butterfly course. But it must be a normal
            // control or crossing point, and not adjacent to the control being inserted.
            let kind = controller.event_db().get_control(course_obj.control_id)?.kind;
            if kind == self.control_kind
                && matches!(self.control_kind, ControlPointKind::Normal | ControlPointKind::CrossingPoint)
            {
                let location = point_location(course_obj);
                let (designator, course_control1, course_control2, _) =
                    get_control_insertion_point(controller, location)?;
                // The course is none if the active course changed to all controls while this mode was active.
                if designator.is_not_all_controls()
                    && controller.event_db().get_course(designator.course_id())?.kind != CourseKind::Score
                    && (self.map_exchange_type != MapExchangeType::None
                        || (course_obj.course_control_id != course_control1
                            && course_obj.course_control_id != course_control2))
                {
                    return Ok((course_obj.control_id, location));
                }
            }
        }
        Ok((Id::none(), new_location))
    }

    /// Creates the highlight at a location, unless it is already there; sets `display_update_needed` if it was
    /// created or moved (`SetHighlightLocation`).
    fn set_highlight_location(
        &mut self,
        controller: &mut Controller,
        highlight_location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> ControllerResult<()> {
        if self.highlight.as_ref().is_some_and(|h| point_location(h) == highlight_location) {
            return Ok(());
        }

        let (existing_control, _) = self.hit_test_point(controller, highlight_location, pixel_size)?;

        // Get where the control is being inserted.
        let (designator, course_control1, course_control2, _) =
            get_control_insertion_point(controller, highlight_location)?;
        let not_score = |c: &Controller| -> ControllerResult<bool> {
            Ok(designator.is_not_all_controls()
                && c.event_db().get_course(designator.course_id())?.kind != CourseKind::Score)
        };

        let (ratio, appearance) = (self.course_obj_ratio, &self.appearance);
        let none = Id::none();
        let mut show_legs = false;
        self.additional_highlights.clear();
        let highlight = match self.control_kind {
            ControlPointKind::Normal => {
                show_legs = not_score(controller)?
                    && !(self.map_exchange_type != MapExchangeType::None
                        && existing_control.is_not_none()
                        && query_event::course_uses_control(controller.event_db(), &designator, existing_control)?);
                CourseObj::control(none, Id::none(), ratio, appearance, None, highlight_location)
            }
            ControlPointKind::MapIssue => CourseObj::map_issue(
                none,
                Id::none(),
                ratio,
                appearance,
                0.0,
                highlight_location,
                MapIssueRenderStyle::WithTail,
            ),
            ControlPointKind::Start => CourseObj::start(
                none,
                Id::none(),
                ratio,
                appearance,
                0.0,
                highlight_location,
                CrossHairOptions::HighlightCrossHair,
            ),
            ControlPointKind::MapExchange => {
                show_legs = not_score(controller)?;
                CourseObj::start(
                    none,
                    Id::none(),
                    ratio,
                    appearance,
                    0.0,
                    highlight_location,
                    CrossHairOptions::HighlightCrossHair,
                )
            }
            ControlPointKind::Finish => CourseObj::finish(
                none,
                Id::none(),
                ratio,
                appearance,
                None,
                highlight_location,
                CrossHairOptions::HighlightCrossHair,
            ),
            ControlPointKind::CrossingPoint => {
                show_legs = not_score(controller)?;
                CourseObj::crossing(none, Id::none(), Id::none(), ratio, appearance, 0.0, 0.0, highlight_location)
            }
            ControlPointKind::None => return Err(ControllerError("bad control kind".to_string())),
        };
        if show_legs {
            // Show the legs to and from the control also as additional highlights.
            self.additional_highlights = create_leg_highlights(
                controller.event_db(),
                highlight_location,
                Id::none(),
                self.control_kind,
                course_control1,
                course_control2,
                ratio,
                appearance,
            )?;
        }
        self.highlight = Some(highlight);
        *display_update_needed = true;
        Ok(())
    }

    /// Moves the highlight to the point under a mouse location.
    fn update_highlight(
        &mut self,
        controller: &mut Controller,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> ControllerResult<()> {
        let (_, highlight_location) = self.hit_test_point(controller, location, pixel_size)?;
        self.set_highlight_location(controller, highlight_location, pixel_size, display_update_needed)
    }

    /// The status text (`StatusText`).
    fn status(&self, controller: &mut Controller) -> ControllerResult<String> {
        let mut existing_control = Id::none();
        if let Some((location, pixel_size)) = controller.get_current_location() {
            existing_control = self.hit_test_point(controller, location, pixel_size)?.0;
        }
        let new = existing_control.is_none();
        let text = match self.control_kind {
            ControlPointKind::MapIssue => {
                if new {
                    status_bar_text::ADDING_MAP_ISSUE()
                } else {
                    status_bar_text::ADDING_EXISTING_MAP_ISSUE()
                }
            }
            ControlPointKind::Start => {
                if new {
                    status_bar_text::ADDING_START()
                } else {
                    status_bar_text::ADDING_EXISTING_START()
                }
            }
            ControlPointKind::Finish => {
                if new {
                    status_bar_text::ADDING_FINISH()
                } else {
                    status_bar_text::ADDING_EXISTING_FINISH()
                }
            }
            ControlPointKind::CrossingPoint => {
                if new {
                    status_bar_text::ADDING_CROSSING_POINT()
                } else {
                    status_bar_text::ADDING_EXISTING_CROSSING_POINT()
                }
            }
            ControlPointKind::MapExchange => {
                if new {
                    status_bar_text::ADDING_MAP_EXCHANGE()
                } else {
                    status_bar_text::ADDING_EXISTING_MAP_EXCHANGE()
                }
            }
            ControlPointKind::Normal => {
                if new {
                    status_bar_text::ADDING_CONTROL()
                } else {
                    let designator = controller.selection()?.active_course_designator;
                    let format = if self.map_exchange_type != MapExchangeType::None
                        && query_event::course_uses_control(controller.event_db(), &designator, existing_control)?
                    {
                        status_bar_text::ADDING_MAP_EXCHANGE_TO_CONTROL()
                    } else {
                        status_bar_text::ADDING_EXISTING_CONTROL()
                    };
                    let code = controller.event_db().get_control(existing_control)?.code.clone().unwrap_or_default();
                    return Ok(format.replace("{0}", &code));
                }
            }
            ControlPointKind::None => "",
        };
        Ok(text.to_string())
    }

    /// The name of the undo command.
    fn command_name(&self) -> &'static str {
        match self.control_kind {
            ControlPointKind::MapIssue => command_name_text::ADD_MAP_ISSUE(),
            ControlPointKind::Start => command_name_text::ADD_START(),
            ControlPointKind::Finish => command_name_text::ADD_FINISH(),
            ControlPointKind::CrossingPoint => command_name_text::ADD_CROSSING_POINT(),
            ControlPointKind::MapExchange => command_name_text::ADD_MAP_EXCHANGE(),
            _ => match self.map_exchange_type {
                MapExchangeType::Exchange => command_name_text::ADD_MAP_EXCHANGE(),
                MapExchangeType::MapFlip => command_name_text::ADD_MAP_FLIP(),
                MapExchangeType::None => command_name_text::ADD_CONTROL(),
            },
        }
    }

    /// Creates the control, as one undo command, and selects it.
    fn add_control(&self, controller: &mut Controller, location: PointF, pixel_size: f32) -> ControllerResult<()> {
        // Are we creating a new control point, or using an existing one?
        let (control_id, highlight_location) = self.hit_test_point(controller, location, pixel_size)?;
        controller.event_db_mut().undo_mgr_mut().begin_command(1321, self.command_name())?;
        let result = self.add_control_in_command(controller, control_id, highlight_location);
        controller.event_db_mut().undo_mgr_mut().end_command(1321)?;
        result
    }

    /// The changes of [`AddControlMode::add_control`], within the undo command.
    fn add_control_in_command(
        &self,
        controller: &mut Controller,
        mut control_id: Id<ControlPoint>,
        highlight_location: PointF,
    ) -> ControllerResult<()> {
        let kind = self.control_kind;
        if control_id.is_none() {
            // Creating a new control point.
            let new_code = if kind == ControlPointKind::Normal {
                Some(query_event::next_unused_control_code(controller.event_db())?)
            } else {
                None
            };
            let db = controller.event_db_mut();
            control_id = change_event::add_control_point_with_map_issue(
                db,
                kind,
                new_code.as_deref(),
                highlight_location,
                0.0,
                self.map_issue_kind,
            )?;
            let symbol = match kind {
                ControlPointKind::Finish => Some("14.3"),        // navigate to finish.
                ControlPointKind::CrossingPoint => Some("13.3"), // mandatory crossing point.
                ControlPointKind::MapIssue => Some("13.6"),      // map issue point.
                _ => None,
            };
            if let Some(symbol) = symbol {
                change_event::change_description_symbol(db, control_id, 0, Some(symbol))?;
            }
        }

        if self.all_controls {
            // Select the new control.
            controller.selection_mgr().select_control(control_id)?;
            return Ok(());
        }

        // Add the control to the current course: get where to add the control.
        let (designator, course_control1, course_control2, leg_insertion_loc) =
            get_control_insertion_point(controller, highlight_location)?;
        let course_id = designator.course_id();
        let uses_control = self.map_exchange_type != MapExchangeType::None
            && query_event::course_uses_control(controller.event_db(), &designator, control_id)?;
        let db = controller.event_db_mut();
        let course_control_id = match kind {
            ControlPointKind::Start | ControlPointKind::MapIssue => {
                change_event::add_start_or_map_issue_to_course(db, control_id, course_id, true)?
            }
            ControlPointKind::Finish => change_event::add_finish_to_course(db, control_id, course_id, true)?,
            ControlPointKind::MapExchange => {
                let id = change_event::add_course_control(
                    db,
                    control_id,
                    course_id,
                    course_control1,
                    course_control2,
                    leg_insertion_loc,
                )?;
                change_event::change_control_exchange(db, id, MapExchangeType::Exchange)?;
                id
            }
            _ if uses_control => {
                // The selected control is already on the course: just add a map exchange at its course controls.
                let mut id = Id::none();
                for becomes_exchange in query_event::get_course_controls_in_course(db, &designator, control_id)? {
                    change_event::change_control_exchange(db, becomes_exchange, self.map_exchange_type)?;
                    id = becomes_exchange;
                }
                id
            }
            _ => {
                let id = change_event::add_course_control(
                    db,
                    control_id,
                    course_id,
                    course_control1,
                    course_control2,
                    leg_insertion_loc,
                )?;
                if self.map_exchange_type != MapExchangeType::None {
                    change_event::change_control_exchange(db, id, self.map_exchange_type)?;
                }
                id
            }
        };

        // Select the new control.
        controller.selection_mgr().select_course_control(course_control_id)?;
        Ok(())
    }
}

/// The location of a point object.
fn point_location(course_obj: &CourseObj) -> PointF {
    course_obj.as_point().map(|p| p.location).unwrap_or_default()
}

/// The course and the course controls between which a new control is inserted, and where on the leg
/// (`GetControlInsertionPoint`).
fn get_control_insertion_point(
    controller: &mut Controller,
    pt: PointF,
) -> ControllerResult<(CourseDesignator, Id<CourseControl>, Id<CourseControl>, LegInsertionLoc)> {
    let selection = controller.selection()?;
    let designator = selection.active_course_designator.clone();
    let mut course_control_id1 = Id::none();
    let mut course_control_id2 = Id::none();
    let mut leg_insertion_loc = LegInsertionLoc::Normal;
    let db = controller.event_db();

    if selection.selection_kind == SelectionKind::Control
        && (designator.is_all_controls()
            || query_event::is_course_control_in_part(db, &designator, selection.selected_course_control)?)
    {
        course_control_id1 = selection.selected_course_control;
    } else if selection.selection_kind == SelectionKind::Leg {
        course_control_id1 = selection.selected_course_control;
        course_control_id2 = selection.selected_course_control2;
        leg_insertion_loc = selection.leg_insertion_loc;
    } else if designator.is_not_all_controls() {
        // Not all controls, and neither a control nor a leg is selected. Use the closest leg.
        let leg = query_event::find_closest_leg(db, &designator, pt)?;
        course_control_id1 = leg.course_control_id1;
        course_control_id2 = leg.course_control_id2;
    }

    if designator.is_not_all_controls() {
        query_event::find_control_insertion_point(
            db,
            &designator,
            &mut course_control_id1,
            &mut course_control_id2,
            &mut leg_insertion_loc,
        )?;
    }
    Ok((designator, course_control_id1, course_control_id2, leg_insertion_loc))
}

/// A leg object from one point to another, `None` if there is no path. The control ids may be none; when given
/// they give the bends. Gaps are never displayed (`CreateLegHighlight`).
#[allow(clippy::too_many_arguments)]
fn create_leg_highlight(
    event_db: &EventDB,
    pt1: PointF,
    kind1: ControlPointKind,
    control_id1: Id<ControlPoint>,
    pt2: PointF,
    kind2: ControlPointKind,
    control_id2: Id<ControlPoint>,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
) -> ControllerResult<Option<CourseObj>> {
    let (path, _gaps) = course_formatter::get_leg_path(
        event_db,
        pt1,
        kind1,
        control_id1,
        pt2,
        kind2,
        control_id2,
        f64::NAN,
        course_obj_ratio,
        appearance,
    )?;
    // We never display the gaps, because it looks dumb.
    Ok(path.map(|path| CourseObj::leg(control_id1, Id::none(), Id::none(), course_obj_ratio, appearance, path, None)))
}

/// The highlights of the legs to and from a point and two course controls; `control_drag`, if not none, gives
/// the bends of the legs. Also used when dragging a control (`CreateLegHighlights`).
#[allow(clippy::too_many_arguments)]
pub(super) fn create_leg_highlights(
    event_db: &EventDB,
    new_point: PointF,
    control_drag: Id<ControlPoint>,
    control_kind: ControlPointKind,
    course_control_id1: Id<CourseControl>,
    course_control_id2: Id<CourseControl>,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
) -> ControllerResult<Vec<CourseObj>> {
    let mut highlights = Vec::new();
    if course_control_id1.is_not_none() {
        let control_id1 = event_db.get_course_control(course_control_id1)?.control;
        let control1 = event_db.get_control(control_id1)?;
        if let Some(highlight) = create_leg_highlight(
            event_db,
            control1.location,
            control1.kind,
            control_id1,
            new_point,
            control_kind,
            control_drag,
            course_obj_ratio,
            appearance,
        )? {
            highlights.push(highlight);
        }
    }
    if course_control_id2.is_not_none() {
        let control_id2 = event_db.get_course_control(course_control_id2)?.control;
        let control2 = event_db.get_control(control_id2)?;
        if let Some(highlight) = create_leg_highlight(
            event_db,
            new_point,
            control_kind,
            control_drag,
            control2.location,
            control2.kind,
            control_id2,
            course_obj_ratio,
            appearance,
        )? {
            highlights.push(highlight);
        }
    }
    Ok(highlights)
}

impl CommandMode for AddControlMode {
    fn begin_mode(&mut self, controller: &mut Controller) {
        if !self.all_controls {
            // Show all the existing controls we could add (not already in the course).
            let result = controller.set_temporary_control_view(true, self.control_kind);
            report(controller, result);
        }
        // Create the initial highlight.
        if let Some((location, pixel_size)) = controller.get_current_location() {
            let mut temp = false;
            let result = self.update_highlight(controller, location, pixel_size, &mut temp);
            report(controller, result);
        }
    }

    fn end_mode(&mut self, controller: &mut Controller) {
        // Don't view any other controls any more.
        let result = controller.set_temporary_control_view(false, ControlPointKind::None);
        report(controller, result);
    }

    fn status_text(&mut self, controller: &mut Controller) -> String {
        let status = self.status(controller);
        report(controller, status).unwrap_or_default()
    }

    fn mouse_moved(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane == Pane::Map {
            let result = self.update_highlight(controller, location, pixel_size, display_update_needed);
            report(controller, result);
        }
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        let highlight = self.highlight.clone()?;
        highlights(std::iter::once(highlight).chain(self.additional_highlights.iter().cloned()))
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        // Delay to see if click or pan map.
        if pane == Pane::Map { DragAction::DelayedMapPan } else { DragAction::None }
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // Create the new control!
        let result = self.add_control(controller, location, pixel_size);
        report(controller, result);
        controller.default_command_mode();
        false
    }

    fn get_tool_tip(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> Option<(String, String)> {
        if pane != Pane::Map {
            return None;
        }
        let tip = (|| -> ControllerResult<Option<(String, String)>> {
            let (existing_control, _) = self.hit_test_point(controller, location, pixel_size)?;
            if existing_control.is_none() {
                return Ok(None);
            }
            let parts =
                selection_describer::describe_control(controller.symbol_db(), controller.event_db(), existing_control)?;
            Ok(Some(convert_text_parts_to_tool_tip(&parts)))
        })();
        report(controller, tip).flatten()
    }
}

/// The mode to add a point special: first aid, water, optional crossing point, forbidden route, registration
/// mark (`AddPointSpecialMode`).
#[derive(Debug)]
pub struct AddPointSpecialMode {
    /// The kind of special being added (`specialKind`).
    special_kind: SpecialKind,
    /// The ratio of the course objects (`courseObjRatio`).
    course_obj_ratio: f32,
    /// The appearance of the course (`appearance`).
    appearance: CourseAppearance,
    /// The highlight being created (`highlight`).
    highlight: Option<CourseObj>,
}

impl AddPointSpecialMode {
    /// The mode for a kind of point special (`new AddPointSpecialMode(...)`).
    pub fn new(controller: &mut Controller, special_kind: SpecialKind) -> ControllerResult<AddPointSpecialMode> {
        let (appearance, course_obj_ratio) = appearance_and_ratio(controller)?;
        Ok(AddPointSpecialMode { special_kind, course_obj_ratio, appearance, highlight: None })
    }

    /// Creates the highlight at a location, unless it is already there (`SetHighlightLocation`).
    fn set_highlight_location(
        &mut self,
        highlight_location: PointF,
        display_update_needed: &mut bool,
    ) -> ControllerResult<()> {
        if self.highlight.as_ref().is_some_and(|h| point_location(h) == highlight_location) {
            return Ok(());
        }
        let (ratio, appearance, none) = (self.course_obj_ratio, &self.appearance, Id::<Special>::none());
        self.highlight = Some(match self.special_kind {
            SpecialKind::FirstAid => CourseObj::first_aid(none, ratio, appearance, highlight_location),
            SpecialKind::Water => CourseObj::water(none, ratio, appearance, highlight_location),
            SpecialKind::OptCrossing => {
                CourseObj::crossing(Id::none(), Id::none(), none, ratio, appearance, 0.0, 0.0, highlight_location)
            }
            SpecialKind::Forbidden => CourseObj::forbidden(none, ratio, appearance, highlight_location),
            SpecialKind::RegMark => CourseObj::reg_mark(none, ratio, appearance, highlight_location),
            _ => return Err(ControllerError("bad special kind".to_string())),
        });
        *display_update_needed = true;
        Ok(())
    }

    /// Creates the special as one undo command and selects it.
    fn add_special(&self, controller: &mut Controller, location: PointF) -> ControllerResult<()> {
        let special_kind = self.special_kind;
        controller.event_db_mut().undo_mgr_mut().begin_command(1322, command_name_text::ADD_OBJECT())?;
        let result = change_event::add_point_special(controller.event_db_mut(), special_kind, location, 0.0)
            .map_err(ControllerError::from)
            .and_then(|special_id| controller.selection_mgr().select_special(special_id));
        controller.event_db_mut().undo_mgr_mut().end_command(1322)?;
        result
    }
}

impl CommandMode for AddPointSpecialMode {
    fn begin_mode(&mut self, controller: &mut Controller) {
        // Create the initial highlight.
        if let Some((location, pixel_size)) = controller.get_current_location() {
            let mut temp = false;
            let result = self.set_highlight_location(offset_location(location, pixel_size), &mut temp);
            report(controller, result);
        }
    }

    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_OBJECT().to_string()
    }

    fn mouse_moved(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        if pane == Pane::Map {
            let result = self.set_highlight_location(offset_location(location, pixel_size), display_update_needed);
            report(controller, result);
        }
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.highlight.clone()?])
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
        _display_update_needed: &mut bool,
    ) -> DragAction {
        // Delay to see if click or drag.
        if pane == Pane::Map { DragAction::DelayedMapPan } else { DragAction::None }
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        location: PointF,
        pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // Create the new special!
        let result = self.add_special(controller, offset_location(location, pixel_size));
        report(controller, result);
        controller.default_command_mode();
        false
    }
}

/// The function that creates a line or area special from its points (`Func<PointF[], Id<Special>>`).
pub type CreateLineAreaSpecial = Box<dyn Fn(&mut EventDB, &[PointF]) -> ChangeResult<Id<Special>> + Send>;

/// The pixel distance within which the polygon is closed (`CLOSEDISTANCE`).
const CLOSE_DISTANCE: f32 = 5.0;

/// The mode to add a line or area special by dragging segments (`AddLineAreaSpecialMode`).
pub struct AddLineAreaSpecialMode {
    /// It is an area special (`isArea`).
    is_area: bool,
    /// Creates the special (`createObject`).
    create_object: CreateLineAreaSpecial,
    /// The ratio of the course objects (`courseObjRatio`).
    course_obj_ratio: f32,
    /// The appearance of the course (`appearance`).
    appearance: CourseAppearance,
    /// The points of the path being created (`points`).
    points: Vec<PointF>,
    /// The number of points now fixed; the last point may or may not be fixed (`numberFixedPoints`).
    number_fixed_points: usize,
    /// The highlight of the path being created (`highlight`).
    highlight: Option<CourseObj>,
}

impl std::fmt::Debug for AddLineAreaSpecialMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddLineAreaSpecialMode")
            .field("is_area", &self.is_area)
            .field("points", &self.points)
            .field("number_fixed_points", &self.number_fixed_points)
            .finish_non_exhaustive()
    }
}

impl AddLineAreaSpecialMode {
    /// The mode with the function that creates the special (`new AddLineAreaSpecialMode(...)`).
    pub fn new(
        controller: &mut Controller,
        create_object: CreateLineAreaSpecial,
        is_area: bool,
    ) -> ControllerResult<AddLineAreaSpecialMode> {
        let (appearance, course_obj_ratio) = appearance_and_ratio(controller)?;
        Ok(AddLineAreaSpecialMode {
            is_area,
            create_object,
            course_obj_ratio,
            appearance,
            points: Vec::new(),
            number_fixed_points: 0,
            highlight: None,
        })
    }

    /// Adds a fixed point, which never changes (`AddFixedPoint`).
    fn add_fixed_point(&mut self, new_point: PointF) {
        self.add_unfixed_point(new_point);
        self.number_fixed_points += 1;
    }

    /// Adds or changes the last, unfixed point (`AddUnfixedPoint`).
    fn add_unfixed_point(&mut self, new_point: PointF) {
        if self.number_fixed_points + 1 > self.points.len() {
            self.points.push(new_point);
        } else {
            self.points[self.number_fixed_points] = new_point;
        }
        if self.points.len() >= 2
            && let Ok(path) = SymPath::new(&self.points)
        {
            self.highlight = Some(CourseObj::boundary(Id::none(), self.course_obj_ratio, &self.appearance, path));
        }
    }

    /// Creates the special with the fixed points, if there are enough: 2 for a line, 3 for an area; true if it
    /// was created (`CreateObject`).
    fn create_object(&self, controller: &mut Controller) -> ControllerResult<bool> {
        if self.number_fixed_points < 2 || (self.is_area && self.number_fixed_points < 3) {
            return Ok(false);
        }
        let points = &self.points[..self.number_fixed_points];
        controller.event_db_mut().undo_mgr_mut().begin_command(1327, command_name_text::ADD_OBJECT())?;
        let result = (self.create_object)(controller.event_db_mut(), points)
            .map_err(ControllerError::from)
            .and_then(|special_id| controller.selection_mgr().select_special(special_id));
        controller.event_db_mut().undo_mgr_mut().end_command(1327)?;
        result.map(|()| true)
    }
}

impl CommandMode for AddLineAreaSpecialMode {
    fn status_text(&mut self, _controller: &mut Controller) -> String {
        status_bar_text::ADDING_LINE_AREA().to_string()
    }

    fn get_mouse_cursor(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> MousePointerShape {
        if pane == Pane::Map { MousePointerShape::CROSS } else { MousePointerShape::ARROW }
    }

    fn get_highlights(&mut self, _controller: &mut Controller, pane: Pane) -> Option<Vec<Arc<dyn MapViewerHighlight>>> {
        if pane != Pane::Map {
            return None;
        }
        highlights([self.highlight.clone()?])
    }

    fn left_button_down(
        &mut self,
        _controller: &mut Controller,
        pane: Pane,
        location: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) -> DragAction {
        if pane != Pane::Map {
            return DragAction::None;
        }
        if self.number_fixed_points == 0 {
            // The first point. Fix it at the location.
            self.add_fixed_point(location);
        }
        *display_update_needed = true;
        DragAction::DelayedDrag
    }

    fn left_button_drag(
        &mut self,
        _controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        _pixel_size: f32,
        display_update_needed: &mut bool,
    ) {
        // In the middle of dragging. Current location isn't fixed yet.
        self.add_unfixed_point(location);
        *display_update_needed = true;
    }

    fn left_button_end_drag(
        &mut self,
        controller: &mut Controller,
        _pane: Pane,
        location: PointF,
        _location_start: PointF,
        pixel_size: f32,
    ) -> bool {
        // If we ended near to the first point, we've created a polygon and creation is done.
        if self.number_fixed_points >= 3
            && geometry::distance(location, self.points[0]) < f64::from(pixel_size * CLOSE_DISTANCE)
        {
            if !self.is_area {
                self.add_fixed_point(self.points[0]); // area symbols close automatically.
            }
            let result = self.create_object(controller);
            report(controller, result);
            controller.default_command_mode();
        } else {
            // Ended dragging. Current location the next location.
            self.add_fixed_point(location);
        }
        true
    }

    fn left_button_click(
        &mut self,
        controller: &mut Controller,
        pane: Pane,
        _location: PointF,
        _pixel_size: f32,
    ) -> bool {
        if pane != Pane::Map {
            return false;
        }
        // Left button clicked. Ends creating the item and we're done.
        let result = self.create_object(controller);
        report(controller, result);
        controller.default_command_mode();
        true
    }
}
