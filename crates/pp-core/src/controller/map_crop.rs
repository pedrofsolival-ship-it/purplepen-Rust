//! The commands of the crop of the map (not in the C# Purple Pen): edit it in [`CropSelectMode`], apply it,
//! switch it off and on, remove it, copy it from another course and fit the print area to it. Each change is one
//! command of the event, so it can be undone.

use super::modes::CropSelectMode;
use super::{Controller, ControllerResult, PrintAreaKind, command_name_text};
use crate::change_event;
use crate::event_db::{Course, CourseDesignator, MapCrop, MapCropShape};
use crate::geometry::PointF;
use crate::object_store::Id;
use crate::query_event;

/// What the map panel shows of the crops of the active course or part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MapCropSummary {
    /// The all controls view is active: only the crop of the event can be set.
    pub all_controls: bool,
    /// The active course has more than one part.
    pub has_parts: bool,
    /// The crop of the event.
    pub event: Option<MapCrop>,
    /// The crop of the active course.
    pub course: Option<MapCrop>,
    /// The crop of the active part, when a part is active.
    pub part: Option<MapCrop>,
    /// The level whose crop applies to the active view; `None` when no crop applies.
    pub applied_from: Option<PrintAreaKind>,
    /// The crop being edited: its level and shape.
    pub editing: Option<(PrintAreaKind, MapCropShape)>,
    /// The other courses that have a crop of their own, to copy it, with their names.
    pub other_courses: Vec<(Id<Course>, String)>,
}

/// The undo cookie of the crop commands.
const MAP_CROP_COOKIE: i32 = 9201;

impl Controller {
    /// The designator whose own crop a kind of crop is: the event (all controls), the active course, or the active
    /// part. With the all controls view active, every kind is the crop of the event.
    pub fn map_crop_designator(&mut self, kind: PrintAreaKind) -> ControllerResult<CourseDesignator> {
        let active = self.selection()?.active_course_designator;
        if active.is_all_controls() {
            return Ok(CourseDesignator::all_controls());
        }
        Ok(match kind {
            PrintAreaKind::AllCourses => CourseDesignator::all_controls(),
            PrintAreaKind::OneCourse => active.with_all_parts(),
            PrintAreaKind::OnePart => active,
        })
    }

    /// The crop set for exactly a kind of crop, `None` if there is none at that level.
    pub fn own_map_crop(&mut self, kind: PrintAreaKind) -> ControllerResult<Option<MapCrop>> {
        let designator = self.map_crop_designator(kind)?;
        Ok(query_event::get_own_map_crop(self.event_db(), &designator)?)
    }

    /// The crop that applies to the active course or part, switched off or not.
    pub fn active_map_crop(&mut self) -> ControllerResult<Option<MapCrop>> {
        let active = self.selection()?.active_course_designator;
        Ok(query_event::get_map_crop(self.event_db(), &active)?)
    }

    /// The polygon that clips the map of the active course or part, if a crop is applied.
    pub fn active_map_crop_polygon(&mut self) -> ControllerResult<Option<Vec<PointF>>> {
        Ok(self.active_map_crop()?.and_then(|crop| crop.clip_polygon().map(<[PointF]>::to_vec)))
    }

    /// Starts editing a crop of a shape: from the crop of that level, else from the crop that applies, else from
    /// the print area.
    pub fn begin_edit_map_crop(&mut self, kind: PrintAreaKind, shape: MapCropShape) -> ControllerResult<()> {
        let start = match self.own_map_crop(kind)? {
            Some(crop) => crop.points,
            None => match self.active_map_crop()? {
                Some(crop) => crop.points,
                None => {
                    let print_area = self.get_current_print_area_rectangle_of_kind(kind)?;
                    crate::event_db::map_crop::rectangle_points(print_area)
                }
            },
        };
        self.set_command_mode(Some(Box::new(CropSelectMode::new(kind, shape, start))));
        Ok(())
    }

    /// A crop is being edited.
    pub fn is_editing_map_crop(&mut self) -> bool {
        self.with_crop_select(|_| ()).is_some()
    }

    /// The crops of the active course or part for the map panel.
    pub fn map_crop_summary(&mut self) -> ControllerResult<MapCropSummary> {
        let active = self.selection()?.active_course_designator;
        let event = self.event_db().get_event().map_crop.clone();
        let mut summary = MapCropSummary {
            all_controls: active.is_all_controls(),
            event,
            editing: self.with_crop_select(|mode| (mode.kind(), mode.crop().shape)),
            ..MapCropSummary::default()
        };
        if !active.is_all_controls() {
            summary.has_parts = self.number_of_parts()? > 1;
            summary.course = query_event::get_own_map_crop(self.event_db(), &active.with_all_parts())?;
            if !active.all_parts() {
                summary.part = query_event::get_own_map_crop(self.event_db(), &active)?;
            }
            for course_id in query_event::sorted_course_ids(self.event_db(), true)? {
                let course = self.event_db().get_course(course_id)?;
                if course_id != active.course_id() && course.map_crop.is_some() {
                    summary.other_courses.push((course_id, course.name.clone()));
                }
            }
        }
        summary.applied_from = if summary.part.is_some() {
            Some(PrintAreaKind::OnePart)
        } else if summary.course.is_some() {
            Some(PrintAreaKind::OneCourse)
        } else if summary.event.is_some() {
            Some(PrintAreaKind::AllCourses)
        } else {
            None
        };
        Ok(summary)
    }

    /// The crop being edited, as edited so far.
    pub fn editing_map_crop(&mut self) -> Option<MapCrop> {
        self.with_crop_select(|mode| mode.crop())
    }

    /// The kind of the crop being edited.
    pub fn editing_map_crop_kind(&mut self) -> Option<PrintAreaKind> {
        self.with_crop_select(|mode| mode.kind())
    }

    /// Saves the crop being edited and ends the mode; nothing if no crop is being edited.
    pub fn end_edit_map_crop(&mut self) -> ControllerResult<()> {
        let Some((kind, crop)) = self.with_crop_select(|mode| (mode.kind(), mode.crop())) else { return Ok(()) };
        self.set_map_crop(kind, Some(crop))?;
        self.default_command_mode();
        Ok(())
    }

    /// Ends the editing of the crop without saving it.
    pub fn cancel_edit_map_crop(&mut self) {
        if self.is_editing_map_crop() {
            self.default_command_mode();
        }
    }

    /// Sets or removes the crop of a kind, as one command.
    pub fn set_map_crop(&mut self, kind: PrintAreaKind, crop: Option<MapCrop>) -> ControllerResult<()> {
        let designator = self.map_crop_designator(kind)?;
        if query_event::get_own_map_crop(self.event_db(), &designator)? == crop {
            return Ok(());
        }
        self.command(MAP_CROP_COOKIE, command_name_text::SET_MAP_CROP(), |db| {
            change_event::change_map_crop(db, &designator, crop)
        })?;
        self.force_change_update(false);
        Ok(())
    }

    /// Switches the crop of a kind off (the whole map shows again) or on; nothing without a crop at that level.
    pub fn set_map_crop_enabled(&mut self, kind: PrintAreaKind, enabled: bool) -> ControllerResult<()> {
        let Some(mut crop) = self.own_map_crop(kind)? else { return Ok(()) };
        crop.enabled = enabled;
        self.set_map_crop(kind, Some(crop))
    }

    /// Gives the level of a kind the crop that applies to another course, to start from it (for example a smaller
    /// crop for a short course from the crop of the long one).
    pub fn copy_map_crop_from(&mut self, kind: PrintAreaKind, source: Id<Course>) -> ControllerResult<()> {
        let crop = query_event::get_map_crop(self.event_db(), &CourseDesignator::new(source))?;
        if crop.is_some() {
            self.set_map_crop(kind, crop)?;
        }
        Ok(())
    }

    /// Makes the print area of the level of a kind the bounding rectangle of the crop that applies there, keeping
    /// the paper size; nothing without a crop.
    pub fn fit_print_area_to_map_crop(&mut self, kind: PrintAreaKind) -> ControllerResult<()> {
        let designator = self.map_crop_designator(kind)?;
        let Some(crop) = query_event::get_map_crop(self.event_db(), &designator)?.filter(MapCrop::is_valid) else {
            return Ok(());
        };
        let mut print_area = query_event::get_print_area(self.event_db(), &designator)?;
        print_area.auto_print_area = false;
        print_area.restrict_to_page_size = false;
        print_area.print_area_rectangle = crop.bounds();
        let remove_parts = kind == PrintAreaKind::OneCourse;
        self.command(MAP_CROP_COOKIE + 1, command_name_text::SET_PRINT_AREA(), |db| {
            change_event::change_print_area(db, &designator, remove_parts, print_area)
        })?;
        self.force_change_update(false);
        Ok(())
    }

    /// Runs a function on the crop mode, if it is the current mode.
    fn with_crop_select<R>(&mut self, f: impl FnOnce(&mut CropSelectMode) -> R) -> Option<R> {
        self.modes.current.as_mut()?.as_crop_select().map(f)
    }
}
