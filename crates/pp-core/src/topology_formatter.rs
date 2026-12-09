//! `TopologyFormatter.cs` (phase 3, batch 15): lays out the topology of a course (its forks, joins, loops and
//! variations) as a diagram of [`CourseObj`]s in a [`CourseLayout`]: the control codes, start and finish symbols,
//! the legs drawn as vertical and horizontal lines with rounded corners, the drop targets for inserting controls,
//! and the variation codes of the forks.
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - The `SymbolDB` argument, unused by the C# code, is not taken; the text metrics of the code objects
//!   (`Services.TextMetricsProvider`) are.
//! - The C# compares the control view lists of the two views by reference ("the specific variation is the view of
//!   all variations"); here the slices are compared by address, which is true when the same view is passed twice.
//! - Errors (missing ids, missing positions or variation codes) are returned; C# throws.

use crate::course_formatter::{CourseFormatError, FormatResult};
use crate::course_layout::CourseLayout;
use crate::course_obj::{CourseLayer, CourseObj, CrossHairOptions, MapIssueRenderStyle};
use crate::course_view::{ControlView, CourseView};
use crate::event_db::{ControlPointKind, CourseAppearance, CourseControl, EventDB};
use crate::geometry::{PointF, RectangleF, SizeF};
use crate::object_store::Id;
use crate::query_event::{self, LegInsertionLoc};
use crate::sym_path::{PointKind, SymPath};
use pp_dotnet::dictionary::Dictionary;
use pp_graphics::graphics_target::TextMetrics;
use std::sync::Arc;

/// The height of one abstract unit (`heightUnit`).
const HEIGHT_UNIT: f32 = 10.0;
/// The width of one abstract unit (`widthUnit`).
const WIDTH_UNIT: f32 = 15.0;

/// Where a control goes, in abstract units (`ControlPosition`).
#[derive(Debug, Clone, Default)]
struct ControlPosition {
    /// The starting location, in abstract width units.
    x: f32,
    /// The starting location, in abstract height units.
    y: f32,
    /// For a fork, where each branch goes, so that empty forks can be drawn (`forkStart`).
    fork_start: Option<Vec<Option<ForkPosition>>>,
    /// The bottom of the loop, if this starts a loop (`loopBottom`).
    loop_bottom: f32,
}

/// Where a branch of a fork starts (`ForkPosition`).
#[derive(Debug, Clone, Copy)]
struct ForkPosition {
    /// Abstract x.
    x: f32,
    /// Abstract y.
    y: f32,
    /// A branch of a loop.
    loop_start: bool,
    /// The fall-through branch of a loop.
    loop_fall_thru: bool,
    /// The variation code of the branch, `'\0'` for none.
    variation_code: char,
}

/// A place where a control can be dropped (`DropTarget`).
#[derive(Debug, Clone, Copy)]
struct DropTarget {
    /// Abstract x.
    abstract_x: f32,
    /// Abstract y.
    abstract_y: f32,
    /// Where on the leg a control dropped here is inserted.
    insertion_loc: LegInsertionLoc,
}

/// The topology formatter (`TopologyFormatter`).
pub struct TopologyFormatter<'v, 'e> {
    /// The event (`eventDB`).
    event_db: &'e EventDB,
    /// Measures the text of the code objects.
    text_metrics: Arc<dyn TextMetrics>,
    /// The layer of the objects outside the specific variation (`courseLayerAllVariationsAndParts`).
    course_layer_all_variations_and_parts: CourseLayer,
    /// The layer of the objects of the specific variation (`courseLayerSpecificVariation`).
    course_layer_specific_variation: CourseLayer,
    /// The control views of all variations and parts (`controlViewsAllVariationsAndParts`).
    control_views_all: &'v [ControlView],
    /// Whether the specific variation is the view of all variations (the reference comparison of the C#).
    specific_is_all: bool,
    /// The variation code of each fork branch (`variationMap`).
    variation_map: Dictionary<Id<CourseControl>, char>,
    /// The course controls of the specific variation (`courseControlIdsSpecificVariation`).
    course_control_ids_specific_variation: Vec<Id<CourseControl>>,
    /// The first selected course control (`courseControlIdSelection1`).
    course_control_id_selection1: Id<CourseControl>,
    /// The second selected course control (`courseControlIdSelection2`).
    course_control_id_selection2: Id<CourseControl>,
    /// The appearance: always the default (`appearance`).
    appearance: CourseAppearance,
    /// The ratio of the objects: always 1 (`courseObjRatio`).
    course_obj_ratio: f32,
    /// The positions of the control views (`controlPositions`).
    control_positions: Vec<Option<ControlPosition>>,
}

/// `Math.Sign` of a float, as a float.
fn sign(value: f32) -> f32 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// The map location of an abstract position (`LocationFromAbstractPosition`).
fn location_from_abstract_position(x: f32, y: f32) -> PointF {
    PointF::new(x * WIDTH_UNIT, -y * HEIGHT_UNIT)
}

/// The map size of an abstract size (`SizeFromAbstractSize`).
fn size_from_abstract_size(abstract_size: SizeF) -> SizeF {
    SizeF::new(abstract_size.width * WIDTH_UNIT, abstract_size.height * HEIGHT_UNIT)
}

impl<'v, 'e> TopologyFormatter<'v, 'e> {
    /// Formats the topology of a course into a layout (`FormatCourseToLayout`) and returns the rectangle that the
    /// diagram covers, with a margin of one unit. `specific_variation` is the variation shown in
    /// `layer_specific_variation` (pass `course_view_all_variations` itself when the course has no variation);
    /// the drop targets of the leg from `cc_selection1` to `cc_selection2` are visible.
    #[allow(clippy::too_many_arguments)]
    pub fn format_course_to_layout(
        text_metrics: Arc<dyn TextMetrics>,
        course_view_all_variations: &'v CourseView<'e>,
        specific_variation: &CourseView<'e>,
        course_layout: &mut CourseLayout,
        cc_selection1: Id<CourseControl>,
        cc_selection2: Id<CourseControl>,
        layer_all_variations: CourseLayer,
        layer_specific_variation: CourseLayer,
    ) -> FormatResult<RectangleF> {
        let event_db = course_view_all_variations.event_db();
        let control_views_all = course_view_all_variations.control_views();
        let specific_is_all = std::ptr::eq(control_views_all, specific_variation.control_views());
        let mut formatter = TopologyFormatter {
            event_db,
            text_metrics,
            course_layer_all_variations_and_parts: layer_all_variations,
            course_layer_specific_variation: layer_specific_variation,
            control_views_all,
            specific_is_all,
            variation_map: query_event::get_variant_code_mapping(
                event_db,
                course_view_all_variations.course_designator(),
            )?,
            course_control_ids_specific_variation: query_event::enum_course_control_ids(
                event_db,
                specific_variation.course_designator(),
            )?,
            course_control_id_selection1: cc_selection1,
            course_control_id_selection2: cc_selection2,
            appearance: CourseAppearance::default(),
            course_obj_ratio: 1.0,
            control_positions: vec![None; control_views_all.len()],
        };

        let count = i32::try_from(control_views_all.len()).unwrap_or(i32::MAX);
        let total_abstract_size = formatter.assign_control_positions(0, count, 0.0, 0.0)?;

        // Create the objects now that the positions are known.
        for index in 0..control_views_all.len() {
            formatter.create_objects_for_control_view(index, course_layout)?;
        }

        let bottom_center = location_from_abstract_position(0.0, 0.0);
        let size = size_from_abstract_size(total_abstract_size);
        let mut rect =
            RectangleF::new(bottom_center.x - size.width / 2.0, bottom_center.y - size.height, size.width, size.height);
        rect.inflate(WIDTH_UNIT, HEIGHT_UNIT);
        Ok(rect)
    }

    /// The position of a control view.
    fn position(&self, index: usize) -> FormatResult<&ControlPosition> {
        self.control_positions
            .get(index)
            .and_then(Option::as_ref)
            .ok_or_else(|| CourseFormatError(format!("The control view {index} has no position")))
    }

    /// The control view of an index of a `legTo` or `joinIndex`.
    fn view_index(&self, index: i32) -> FormatResult<usize> {
        usize::try_from(index)
            .ok()
            .filter(|i| *i < self.control_views_all.len())
            .ok_or_else(|| CourseFormatError(format!("There is no control view {index}")))
    }

    /// The objects of a control view: its code or symbol and its legs (`CreateObjectsForControlView`).
    fn create_objects_for_control_view(&self, index: usize, course_layout: &mut CourseLayout) -> FormatResult<()> {
        let control_view = &self.control_views_all[index];
        let control_position = self.position(index)?;
        self.create_control_number(control_view, control_position, course_layout)?;

        if let Some(leg_to) = &control_view.leg_to {
            for (i, &to) in leg_to.iter().enumerate() {
                let fork_start = control_position.fork_start.as_ref().and_then(|f| f.get(i).copied().flatten());
                let to = self.view_index(to)?;
                self.create_leg_between_controls(
                    control_view,
                    control_position,
                    &self.control_views_all[to],
                    self.position(to)?,
                    i,
                    fork_start,
                    course_layout,
                )?;
            }
        }
        Ok(())
    }

    /// Whether a control view is in the specific variation (`ControlViewInSpecificVariation`).
    fn control_view_in_specific_variation(&self, control_view: &ControlView) -> bool {
        if self.specific_is_all {
            return true;
        }
        control_view.course_control_ids.iter().any(|id| self.course_control_ids_specific_variation.contains(id))
    }

    /// Whether a leg is in the specific variation (`LegInSpecificVariation`).
    fn leg_in_specific_variation(&self, start: Id<CourseControl>, end: Id<CourseControl>) -> FormatResult<bool> {
        if self.specific_is_all {
            return Ok(true);
        }
        let ids = &self.course_control_ids_specific_variation;
        for i in 0..ids.len().saturating_sub(1) {
            if ids[i] == start {
                if ids[i + 1] == end {
                    return Ok(true);
                }
                let end_course_control = self.event_db.get_course_control(end)?;
                if end_course_control.split_course_controls.as_ref().is_some_and(|s| s.contains(&ids[i + 1])) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The code or symbol of a control (`CreateControlNumber`).
    fn create_control_number(
        &self,
        control_view: &ControlView,
        control_position: &ControlPosition,
        course_layout: &mut CourseLayout,
    ) -> FormatResult<()> {
        let control_id = control_view.control_id;
        let course_control_id = control_view.course_control_ids.first().copied().unwrap_or_default();
        let control = self.event_db.get_control(control_id)?;
        let location = location_from_abstract_position(control_position.x, control_position.y);
        let ratio = self.course_obj_ratio;
        let appearance = &self.appearance;

        let layer = if self.control_view_in_specific_variation(control_view) {
            self.course_layer_specific_variation
        } else {
            self.course_layer_all_variations_and_parts
        };

        let mut course_obj = match control.kind {
            // The triangle looks best displaced down a bit (0.8 looks right).
            ControlPointKind::Start | ControlPointKind::MapExchange => CourseObj::start(
                control_id,
                course_control_id,
                ratio * 0.75,
                appearance,
                0.0,
                PointF::new(location.x, location.y - 0.8),
                CrossHairOptions::NoCrossHair,
            ),
            ControlPointKind::Finish => CourseObj::finish(
                control_id,
                course_control_id,
                ratio * 0.75,
                appearance,
                None,
                location,
                CrossHairOptions::NoCrossHair,
            ),
            ControlPointKind::Normal => CourseObj::control_number(
                self.text_metrics.clone(),
                control_id,
                course_control_id,
                ratio,
                appearance,
                control.code.as_deref().unwrap_or(""),
                location,
            )?,
            ControlPointKind::CrossingPoint => CourseObj::crossing(
                control_id,
                course_control_id,
                Id::none(),
                ratio * 1.5,
                appearance,
                0.0,
                0.0,
                location,
            ),
            ControlPointKind::MapIssue => CourseObj::map_issue(
                control_id,
                course_control_id,
                ratio * 1.5,
                appearance,
                -90.0,
                PointF::new(location.x - 0.8, location.y),
                MapIssueRenderStyle::WithTail,
            ),
            ControlPointKind::None => {
                debug_assert!(false, "bad control kind");
                return Ok(());
            }
        };

        course_obj.layer = layer;
        course_layout.add_course_object(course_obj);
        Ok(())
    }

    /// The leg between two controls, its drop targets and the variation code of its fork
    /// (`CreateLegBetweenControls`).
    #[allow(clippy::too_many_arguments)]
    fn create_leg_between_controls(
        &self,
        control_view1: &ControlView,
        control_position1: &ControlPosition,
        control_view2: &ControlView,
        control_position2: &ControlPosition,
        split_leg_index: usize,
        fork_start: Option<ForkPosition>,
        course_layout: &mut CourseLayout,
    ) -> FormatResult<()> {
        let (path, drop_targets) = self.path_between_controls(control_position1, control_position2, fork_start)?;
        let cc1 = control_view1.course_control_ids.get(split_leg_index).copied().unwrap_or_default();
        let cc2 = control_view2.course_control_ids.first().copied().unwrap_or_default();
        let mut course_obj =
            CourseObj::topology_leg(control_view1.control_id, cc1, cc2, self.course_obj_ratio, &self.appearance, path);

        course_obj.layer = if self.leg_in_specific_variation(cc1, cc2)? {
            self.course_layer_specific_variation
        } else {
            self.course_layer_all_variations_and_parts
        };
        course_layout.add_course_object(course_obj);

        // No drop targets between a map issue point and the start.
        let kind1 = self.event_db.get_control(control_view1.control_id)?.kind;
        let kind2 = self.event_db.get_control(control_view2.control_id)?.kind;
        if !(kind1 == ControlPointKind::MapIssue && kind2 == ControlPointKind::Start) {
            for drop_target in drop_targets {
                let mut course_obj = CourseObj::topology_drop_target(
                    control_view1.control_id,
                    cc1,
                    cc2,
                    self.course_obj_ratio,
                    &self.appearance,
                    location_from_abstract_position(drop_target.abstract_x, drop_target.abstract_y),
                    drop_target.insertion_loc,
                );

                // Along the selected leg, the drop targets are light gray; along the other legs, invisible.
                course_obj.layer = if cc1 == self.course_control_id_selection1
                    && control_view2.course_control_ids.contains(&self.course_control_id_selection2)
                {
                    CourseLayer::ALL_VARIATIONS
                } else {
                    CourseLayer::INVISIBLE_OBJECTS
                };
                course_layout.add_course_object(course_obj);
            }
        }

        if let Some(fork_start) = fork_start
            && fork_start.variation_code != '\0'
        {
            // A variation fork.
            let course_obj =
                self.create_variation_code(control_view1, control_position1, split_leg_index, &fork_start)?;
            course_layout.add_course_object(course_obj);
        }
        Ok(())
    }

    /// The path between two controls and its drop targets (`PathBetweenControls`).
    fn path_between_controls(
        &self,
        control_position1: &ControlPosition,
        control_position2: &ControlPosition,
        fork_start: Option<ForkPosition>,
    ) -> FormatResult<(SymPath, Vec<DropTarget>)> {
        let x_start = control_position1.x;
        let y_start = control_position1.y;
        let x_end = control_position2.x;
        let y_end = control_position2.y;

        let dt = |abstract_x: f32, abstract_y: f32, insertion_loc: LegInsertionLoc| DropTarget {
            abstract_x,
            abstract_y,
            insertion_loc,
        };
        let mut drop_targets = Vec::new();

        if let Some(fork_start) = &fork_start {
            if fork_start.loop_fall_thru {
                drop_targets.push(dt(x_end, y_end - 0.5, LegInsertionLoc::Normal));
            } else if fork_start.loop_start {
                drop_targets.push(dt(fork_start.x, fork_start.y - 0.5, LegInsertionLoc::Normal));
            } else {
                drop_targets.push(dt(x_start, y_start + 0.5, LegInsertionLoc::PreSplit));
                drop_targets.push(dt(fork_start.x, fork_start.y - 0.5, LegInsertionLoc::Normal));
                if fork_start.x != x_end {
                    // An empty fork.
                    drop_targets.push(dt(x_end, y_end - 0.5, LegInsertionLoc::PostJoin));
                }
            }
        } else if x_end != x_start {
            // Below the start control (when a join is coming).
            drop_targets.push(dt(x_start, y_start + 0.5, LegInsertionLoc::Normal));
            if y_end > y_start {
                // Right before the join point.
                drop_targets.push(dt(x_end, y_end - 0.5, LegInsertionLoc::PostJoin));
            }
        } else if f64::from(y_end) > f64::from(y_start) + 1.25 {
            // Straight down, but with a join at the end.
            drop_targets.push(dt(x_start, y_start + 0.5, LegInsertionLoc::Normal));
            drop_targets.push(dt(x_end, y_end - 0.5, LegInsertionLoc::PostJoin));
        } else {
            // Above the end control (the other cases).
            drop_targets.push(dt(x_end, y_end - 0.5, LegInsertionLoc::Normal));
        }

        let start_horizontal = fork_start.is_some_and(|f| f.loop_start);

        let path = match fork_start {
            Some(fork_start) if fork_start.x != control_position2.x => {
                // The fork starts at another horizontal position than it ends, probably a fork without controls:
                // the path is made in two pieces.
                let (x_middle, y_middle) = (fork_start.x, fork_start.y);
                let path1 = path_from_start_to_end(x_start, y_start, x_middle, y_middle, start_horizontal, 0.0)?;
                let path3 =
                    path_from_start_to_end(x_middle, y_middle, x_end, y_end, false, control_position2.loop_bottom)?;
                let path2 = SymPath::new(&[path1.last_point(), path3.first_point()])?;
                SymPath::join(&SymPath::join(&path1, &path2, PointKind::Normal)?, &path3, PointKind::Normal)?
            }
            _ => {
                path_from_start_to_end(x_start, y_start, x_end, y_end, start_horizontal, control_position2.loop_bottom)?
            }
        };
        Ok((path, drop_targets))
    }

    /// The code of a variation, next to the start of its fork (`CreateVariationCode`).
    fn create_variation_code(
        &self,
        control_view1: &ControlView,
        control_position1: &ControlPosition,
        split_leg_index: usize,
        fork_start: &ForkPosition,
    ) -> FormatResult<CourseObj> {
        // The offset of the code from the start of the fork.
        let delta_x = if fork_start.x < control_position1.x { -0.4 } else { 0.4 };
        let delta_y = -0.4;

        let x = fork_start.x + delta_x;
        let y = fork_start.y + delta_y;

        let text = format!("({})", fork_start.variation_code);
        let mut course_obj = CourseObj::variation_code(
            self.text_metrics.clone(),
            control_view1.control_id,
            control_view1.course_control_ids.get(split_leg_index).copied().unwrap_or_default(),
            self.course_obj_ratio,
            &self.appearance,
            &text,
            location_from_abstract_position(x, y),
        )?;
        course_obj.layer = CourseLayer::ALL_VARIATIONS;
        Ok(course_obj)
    }

    /// The variation code of a branch of a fork.
    fn variation_code(&self, control_view_index: usize, branch: usize) -> FormatResult<char> {
        let id = self.control_views_all[control_view_index].course_control_ids.get(branch).copied().unwrap_or_default();
        self.variation_map
            .get(&id)
            .copied()
            .ok_or_else(|| CourseFormatError(format!("The course control {id} has no variation code")))
    }

    /// Assigns the positions of the control views from `start_index` up to (not including) `end_index`, starting
    /// at a position, and returns the abstract size used (`AssignControlPositions`).
    fn assign_control_positions(
        &mut self,
        start_index: i32,
        end_index: i32,
        start_x: f32,
        start_y: f32,
    ) -> FormatResult<SizeF> {
        let mut index = start_index;
        let (x, mut y) = (start_x, start_y);
        let (mut total_width, mut total_height) = (1.0f32, 0.0f32); // always at least a width of 1.

        while index != end_index {
            let i = self.view_index(index)?;
            let leg_to = self.control_views_all[i].leg_to.clone();
            let join_index = self.control_views_all[i].join_index;
            let num_forks = leg_to.as_ref().map_or(0, Vec::len);

            // Simple case, no splitting.
            self.control_positions[i] = Some(ControlPosition { x, y, ..ControlPosition::default() });
            total_width = total_width.max(1.0);
            total_height += 1.0;
            y += 1.0;

            if num_forks > 1 {
                let leg_to = leg_to.unwrap_or_default();
                let is_loop = join_index == index;

                // A fork or a loop: first the total width and the largest height.
                let (mut total_fork_width, mut max_fork_height) = (0.0f32, 1.0f32);
                let mut fork_size = vec![SizeF::default(); num_forks];
                let mut fork_start: Vec<Option<ForkPosition>> = vec![None; num_forks];

                let mut start_fork = 0;
                if is_loop {
                    start_fork = 1;
                    total_fork_width = 1.0;
                }

                // The size of each branch.
                for f in start_fork..num_forks {
                    fork_size[f] = self.assign_control_positions(leg_to[f], join_index, 0.0, 0.0)?;
                    total_fork_width += fork_size[f].width;
                    max_fork_height = max_fork_height.max(fork_size[f].height);
                }

                // The position of each branch.
                if is_loop {
                    let fork_y = y;
                    let mut fork_x = x;
                    fork_start[0] = Some(ForkPosition {
                        x: fork_x,
                        y: fork_y,
                        loop_start: false,
                        loop_fall_thru: true,
                        variation_code: '\0',
                    });
                    let half_forks = num_forks.div_ceil(2);

                    total_fork_width = 0.0;

                    fork_x = x - 0.5;
                    for size in fork_size.iter().take(half_forks).skip(start_fork) {
                        fork_x -= size.width;
                    }

                    total_fork_width = total_fork_width.max((x - fork_x) * 2.0);

                    for f in start_fork..half_forks {
                        fork_x += fork_size[f].width / 2.0;
                        fork_start[f] = Some(ForkPosition {
                            x: fork_x,
                            y: fork_y,
                            loop_start: is_loop,
                            loop_fall_thru: false,
                            variation_code: self.variation_code(i, f)?,
                        });
                        fork_x += fork_size[f].width / 2.0;
                    }

                    fork_x = x + 0.5;

                    for f in half_forks..num_forks {
                        fork_x += fork_size[f].width / 2.0;
                        fork_start[f] = Some(ForkPosition {
                            x: fork_x,
                            y: fork_y,
                            loop_start: is_loop,
                            loop_fall_thru: false,
                            variation_code: self.variation_code(i, f)?,
                        });
                        fork_x += fork_size[f].width / 2.0;
                    }

                    total_fork_width = total_fork_width.max((fork_x - x) * 2.0);

                    if let Some(p) = self.control_positions[i].as_mut() {
                        p.loop_bottom = y + max_fork_height - 0.5;
                    }
                } else {
                    let fork_y = y + 0.5;
                    let mut fork_x = x - total_fork_width / 2.0;
                    for f in start_fork..num_forks {
                        fork_x += fork_size[f].width / 2.0;
                        fork_start[f] = Some(ForkPosition {
                            x: fork_x,
                            y: fork_y,
                            loop_start: is_loop,
                            loop_fall_thru: false,
                            variation_code: self.variation_code(i, f)?,
                        });
                        fork_x += fork_size[f].width / 2.0;
                    }
                }

                // Assign the positions of each branch again, now that its start is known.
                for f in start_fork..num_forks {
                    if let Some(start) = fork_start[f] {
                        self.assign_control_positions(leg_to[f], join_index, start.x, start.y)?;
                    }
                }

                if let Some(p) = self.control_positions[i].as_mut() {
                    p.fork_start = Some(fork_start);
                }

                let height = max_fork_height + 1.0;
                total_height += height;
                y += height;
                total_width = total_width.max(total_fork_width);

                index = if index == join_index { leg_to[0] } else { join_index };
            } else {
                match leg_to.as_ref().and_then(|l| l.first()) {
                    Some(&next) => index = next,
                    None => break, // no more controls.
                }
            }
        }

        Ok(SizeF::new(total_width, total_height))
    }
}

/// The path from an abstract start to an abstract end: straight, or vertical and horizontal lines joined by
/// rounded corners (`PathFromStartToEnd`).
fn path_from_start_to_end(
    x_start: f32,
    y_start: f32,
    x_end: f32,
    y_end: f32,
    start_horizontal: bool,
    y_loop_bottom: f32,
) -> FormatResult<SymPath> {
    const Y_UP: f32 = 0.45; // horizontal line above the end
    const X_CORNER: f32 = 0.15;
    const Y_CORNER: f32 = X_CORNER * WIDTH_UNIT / HEIGHT_UNIT;
    const X_BEZ: f32 = 0.075;
    const Y_BEZ: f32 = X_BEZ * WIDTH_UNIT / HEIGHT_UNIT;
    use PointKind::{BezierControl as B, Normal as N};
    let loc = location_from_abstract_position;

    let (mut x_start, mut y_start, mut x_end, mut y_end) = (x_start, y_start, x_end, y_end);
    let x_dir = sign(x_end - x_start);
    let y_dir: f32 = if y_end <= y_start { -1.0 } else { 1.0 };

    y_end -= 0.3 * y_dir;
    if start_horizontal {
        x_start += 0.4 * x_dir;
    } else {
        y_start += 0.3;
    }

    let path = if x_start == x_end {
        SymPath::new(&[loc(x_start, y_start), loc(x_end, y_end)])?
    } else if start_horizontal {
        let y_horiz = y_start;
        SymPath::with_kinds(
            &[
                loc(x_start, y_horiz),
                // horizontal line
                loc(x_end - X_CORNER * x_dir, y_horiz),
                loc(x_end - X_BEZ * x_dir, y_horiz),
                // corner: loc(x_end, y_horiz)
                loc(x_end, y_horiz + Y_BEZ * y_dir),
                loc(x_end, y_horiz + Y_CORNER * y_dir),
                // vertical line
                loc(x_end, y_end),
            ],
            &[N, N, B, B, N, N],
        )?
    } else {
        let y_horiz = if y_dir < 0.0 {
            x_end -= 0.3 * x_dir;
            y_loop_bottom + Y_UP
        } else {
            y_end - Y_UP
        };

        SymPath::with_kinds(
            &[
                loc(x_start, y_start),
                // vertical line
                loc(x_start, y_horiz - Y_CORNER),
                loc(x_start, y_horiz - Y_BEZ),
                // corner: loc(x_start, y_horiz)
                loc(x_start + X_BEZ * x_dir, y_horiz),
                loc(x_start + X_CORNER * x_dir, y_horiz),
                // horizontal line
                loc(x_end - X_CORNER * x_dir, y_horiz),
                loc(x_end - X_BEZ * x_dir, y_horiz),
                // corner: loc(x_end, y_horiz)
                loc(x_end, y_horiz + Y_BEZ * y_dir),
                loc(x_end, y_horiz + Y_CORNER * y_dir),
                // vertical line
                loc(x_end, y_end),
            ],
            &[N, N, B, B, N, N, B, B, N, N],
        )?
    };

    Ok(path)
}
