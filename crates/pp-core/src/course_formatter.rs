//! `CourseFormatter.cs` (phase 3, batch 15): turns a [`CourseView`] into the abstract description of a course on
//! the map, the [`CourseObj`]s of a [`CourseLayout`]: specials, description blocks, controls and their numbers or
//! codes (placed away from the other objects), legs (with bends, gaps, flagging and map issue points), and the
//! automatic cuts of overlapping circles and crossing legs. Also the text macros of the text specials
//! ([`expand_text`]) and the leg geometry shared with other parts of the program ([`get_leg_path`],
//! [`create_simple_leg`], [`compute_angle_out`]).
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - **Services**: the C# reads `Services.TextMetricsProvider` (text objects, text sizes) and decodes the embedded
//!   images of the image specials through the special itself. Here a [`CourseFormatterContext`] carries the text
//!   metrics, the bitmap loader that decodes the images, and the description source.
//! - **Description blocks**: the `SymbolDB` argument and `GetCourseDescription` (`DescriptionFormatter`,
//!   `DescriptionRenderer`) are reached through the [`CourseDescriptionSource`] trait of the context, which gives
//!   the renderer of the description of a course designator; the source of the program is
//!   [`crate::description_renderer::SymbolDBDescriptionSource`] (batch 16b). Without a source the description
//!   views are left out of the layout.
//! - **Images**: the image of an image special is decoded each time the course is formatted (C# keeps one decoded
//!   bitmap in the special), so two layouts with the same image special are not equal (the image objects compare
//!   their bitmaps by identity, as in C#).
//! - **Errors**: the exceptions (missing ids, failed text metrics, paths that cannot be split) are returned as
//!   [`CourseFormatError`]. A special without a color uses the upper purple, a text special without a font name
//!   uses an empty name (C# fails later on a null value).
//! - **Identity**: the C# compares control views and course objects by reference (`!=`); here by index.

use crate::appearance::FontDesc;
use crate::appearance::normal_course_appearance as nca;
use crate::circle_gap::CircleGap;
use crate::course_layout::CourseLayout;
use crate::course_obj::{
    CourseLayer, CourseObj, CourseObjError, CrossHairOptions, DescriptionRendererSeam, LineObjKind,
    MapIssueRenderStyle, PointObjKind, Shape,
};
use crate::course_view::{ControlView, CourseView, CourseViewKind, DescriptionView};
use crate::event_db::{
    ControlLabelKind, ControlPointKind, CourseAppearance, CourseControl, CourseDesignator, EventDB, FlaggingKind,
    MapIssueKind, MapType, Special, SpecialKind,
};
use crate::geometry::{
    PointF, RectangleF, SizeF, angle, distance, distance_along_line, ieee_remainder, line_segments_intersect_point,
    move_distance, radians_to_degrees, rect_from_points_pt,
};
use crate::leg_gap::LegGap;
use crate::object_store::{Id, ObjectStoreError};
use crate::query_event::{self, QueryError};
use crate::special_color::SpecialColor;
use crate::sym_path::{PointKind, SymPath};
use pp_graphics::errors::MapUsageException;
use pp_graphics::graphics_target::{GraphicsBitmap, GraphicsBitmapLoader, GraphicsError, TextEffects, TextMetrics};
use std::f64::consts::PI;
use std::fmt;
use std::sync::Arc;

/// The macros of the text specials (`TextMacros`).
pub mod text_macros {
    /// The title of the event.
    pub const EVENT_TITLE: &str = "$(EventTitle)";
    /// The name of the course.
    pub const COURSE_NAME: &str = "$(CourseName)";
    /// The length of the course in km.
    pub const COURSE_LENGTH: &str = "$(CourseLength)";
    /// The climb of the course in m.
    pub const COURSE_CLIMB: &str = "$(CourseClimb)";
    /// The classes of the course (its secondary title).
    pub const CLASS_LIST: &str = "$(ClassList)";
    /// The print scale.
    pub const PRINT_SCALE: &str = "$(PrintScale)";
    /// The part of a multi-part course.
    pub const COURSE_PART: &str = "$(CoursePart)";
    /// The variation.
    pub const VARIATION: &str = "$(Variation)";
    /// The relay team.
    pub const RELAY_TEAM: &str = "$(RelayTeam)";
    /// The relay leg.
    pub const RELAY_LEG: &str = "$(RelayLeg)";
    /// The file name of the event.
    pub const FILE_NAME: &str = "$(FileName)";
    /// The file name of the map.
    pub const MAP_FILE_NAME: &str = "$(MapFileName)";
}

/// The options of the course formatter (`CourseFormatterOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourseFormatterOptions {
    /// Show the control numbers or codes (`showControlNumbers`).
    pub show_control_numbers: bool,
    /// Show the description blocks (`showDescriptions`).
    pub show_descriptions: bool,
}

impl Default for CourseFormatterOptions {
    fn default() -> Self {
        CourseFormatterOptions { show_control_numbers: true, show_descriptions: true }
    }
}

/// The error of formatting a course (the exceptions of the C# code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseFormatError(pub String);

impl fmt::Display for CourseFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CourseFormatError {}

impl From<QueryError> for CourseFormatError {
    fn from(e: QueryError) -> CourseFormatError {
        CourseFormatError(e.to_string())
    }
}

impl From<ObjectStoreError> for CourseFormatError {
    fn from(e: ObjectStoreError) -> CourseFormatError {
        CourseFormatError(e.to_string())
    }
}

impl From<CourseObjError> for CourseFormatError {
    fn from(e: CourseObjError) -> CourseFormatError {
        CourseFormatError(e.0)
    }
}

impl From<MapUsageException> for CourseFormatError {
    fn from(e: MapUsageException) -> CourseFormatError {
        CourseFormatError(e.message)
    }
}

impl From<GraphicsError> for CourseFormatError {
    fn from(e: GraphicsError) -> CourseFormatError {
        CourseFormatError(e.to_string())
    }
}

impl From<crate::symbol_db::DescriptionError> for CourseFormatError {
    fn from(e: crate::symbol_db::DescriptionError) -> CourseFormatError {
        CourseFormatError(e.to_string())
    }
}

impl From<pp_dotnet::error::DotNetError> for CourseFormatError {
    fn from(e: pp_dotnet::error::DotNetError) -> CourseFormatError {
        CourseFormatError(e.to_string())
    }
}

/// The result of the formatter.
pub type FormatResult<T> = Result<T, CourseFormatError>;

/// The source of the description blocks on the map: the `SymbolDB` argument of `FormatCourseToLayout` with
/// `GetCourseDescription` (`DescriptionFormatter`) and `new DescriptionRenderer`; implemented by
/// [`crate::description_renderer::SymbolDBDescriptionSource`].
pub trait CourseDescriptionSource: Send + Sync {
    /// The renderer of the description of a course designator, before its cell size, margin and columns are set
    /// (`GetCourseDescription` and the description renderer that `DescriptionCourseObj` creates).
    fn description_renderer(
        &self,
        event_db: &EventDB,
        course_designator: &CourseDesignator,
    ) -> FormatResult<Box<dyn DescriptionRendererSeam>>;
}

/// The services of the formatter: the C# service locator and the `SymbolDB` argument.
#[derive(Clone)]
pub struct CourseFormatterContext<'s> {
    /// Measures text (`Services.TextMetricsProvider`); kept by the text objects.
    pub text_metrics: Arc<dyn TextMetrics>,
    /// Decodes the images of the image specials; `None` makes an image special an error.
    pub bitmap_loader: Option<Arc<dyn GraphicsBitmapLoader>>,
    /// Gives the description blocks; `None` leaves them out.
    pub descriptions: Option<&'s dyn CourseDescriptionSource>,
}

impl fmt::Debug for CourseFormatterContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CourseFormatterContext")
            .field("bitmap_loader", &self.bitmap_loader.is_some())
            .field("descriptions", &self.descriptions.is_some())
            .finish_non_exhaustive()
    }
}

impl<'s> CourseFormatterContext<'s> {
    /// A context with text metrics only: no image decoding, no description blocks.
    pub fn new(text_metrics: Arc<dyn TextMetrics>) -> CourseFormatterContext<'s> {
        CourseFormatterContext { text_metrics, bitmap_loader: None, descriptions: None }
    }
}

/// The `TextEffects` of a font description (`FontDesc.TextEffects`).
fn effects_of(font: &FontDesc) -> TextEffects {
    text_effects(font.bold, font.italic)
}

/// `Util.GetTextEffects(bold, italic)`.
pub fn text_effects(bold: bool, italic: bool) -> TextEffects {
    let mut effects = TextEffects::REGULAR;
    if bold {
        effects = effects | TextEffects::BOLD;
    }
    if italic {
        effects = effects | TextEffects::ITALIC;
    }
    effects
}

/// Whether an object is a control circle (`is ControlCourseObj`, which the exchange start derives from).
fn is_control(obj: &CourseObj) -> bool {
    matches!(&obj.shape, Shape::Point(p) if matches!(p.kind, PointObjKind::Control { .. } | PointObjKind::ExchangeStart { .. }))
}

/// Whether an object is a finish circle (`is FinishCourseObj`).
fn is_finish(obj: &CourseObj) -> bool {
    matches!(&obj.shape, Shape::Point(p) if matches!(p.kind, PointObjKind::Finish { .. }))
}

/// Whether an object is a normal or flagged leg (`is LegCourseObj || is FlaggedLegCourseObj`).
fn is_leg(obj: &CourseObj) -> bool {
    matches!(&obj.shape, Shape::Line(l) if matches!(l.kind, LineObjKind::Leg | LineObjKind::FlaggedLeg))
}

/// Formats a course view into course objects added to a layout in a layer (`FormatCourseToLayout`): the specials,
/// the description blocks (in the description layer unless the appearance puts them in purple), the controls and
/// legs, the custom-placed numbers, the extra controls, the automatically placed numbers, then the automatic
/// cuts. `options` `None` is the default options.
pub fn format_course_to_layout(
    context: &CourseFormatterContext<'_>,
    course_view: &CourseView<'_>,
    appearance: &CourseAppearance,
    course_layout: &mut CourseLayout,
    layer: CourseLayer,
    options: Option<&CourseFormatterOptions>,
) -> FormatResult<()> {
    let event_db = course_view.event_db();
    let kind = course_view.kind()?;
    let label_kind = course_view.control_label_kind()?;
    let course_obj_ratio = course_view.course_obj_ratio(appearance);
    let control_views = course_view.control_views();
    let options = options.copied().unwrap_or_default();

    // The specials of the view.
    for &special_id in course_view.special_ids() {
        if let Some(course_obj) =
            create_special(context, event_db, course_view, course_obj_ratio, appearance, special_id, layer)?
        {
            course_layout.add_course_object(course_obj);
        }
    }

    // The description blocks of the view.
    if options.show_descriptions
        && let Some(source) = context.descriptions
    {
        for description_view in course_view.description_views() {
            // The layer depends on the "descriptions in purple" setting of the appearance.
            let description_layer = if appearance.descriptions_purple { layer } else { CourseLayer::DESCRIPTIONS };
            let course_obj = create_description_special(source, event_db, description_view, description_layer)?;
            course_layout.add_course_object(course_obj);
        }
    }

    // The controls and legs.
    for (control_index, control_view) in control_views.iter().enumerate() {
        if !control_view.hidden_control {
            // The angle of the leg out of this control, in radians.
            let angle_out = compute_angle_out(event_db, course_view, control_index)?;

            // The normal course object of this control.
            if let Some(mut course_obj) = create_course_object_for_view(
                event_db,
                kind,
                course_obj_ratio,
                appearance,
                course_view.circle_gap_scale(appearance),
                control_view,
                angle_out,
            )? {
                course_obj.layer = layer;
                course_layout.add_course_object(course_obj);
            }

            // A custom-placed number or code is placed now, so that it influences the automatically placed ones.
            if options.show_control_numbers && custom_place_number(event_db, control_view)? {
                let course_obj = create_label(
                    context,
                    event_db,
                    kind,
                    label_kind,
                    course_obj_ratio,
                    appearance,
                    control_index,
                    course_view,
                    course_layout,
                )?;
                if let Some(mut course_obj) = course_obj {
                    course_obj.layer = layer;
                    course_layout.add_course_object(course_obj);
                }
            }
        }

        let control_kind = event_db.get_control(control_view.control_id)?.kind;
        if (kind == CourseViewKind::Normal
            || kind == CourseViewKind::AllVariations
            || (kind == CourseViewKind::Score && control_kind == ControlPointKind::MapIssue))
            && let Some(leg_to) = &control_view.leg_to
        {
            // The objects of the legs to the next controls.
            for (leg, &to) in leg_to.iter().enumerate() {
                let to_view = usize::try_from(to)
                    .ok()
                    .and_then(|i| control_views.get(i))
                    .ok_or_else(|| CourseFormatError(format!("The leg goes to a missing control view {to}")))?;
                let leg_id = control_view.leg_id.as_ref().and_then(|ids| ids.get(leg).copied()).unwrap_or_default();
                let course_objs = create_leg(
                    event_db,
                    course_view,
                    course_obj_ratio,
                    appearance,
                    control_view.course_control_ids[leg],
                    control_view,
                    to_view,
                    leg_id,
                )?;
                if let Some(course_objs) = course_objs {
                    for mut o in course_objs {
                        o.layer = layer;
                        course_layout.add_course_object(o);
                    }
                }
            }
        }
    }

    // The additional controls (no layer assigned, as in C#).
    for &extra_course_control in course_view.extra_course_controls() {
        let control_id = event_db.get_course_control(extra_course_control)?.control;
        if let Some(course_obj) = create_course_object(
            event_db,
            kind,
            course_obj_ratio,
            appearance,
            course_view.circle_gap_scale(appearance),
            control_id,
            extra_course_control,
            false,
            f64::NAN,
        )? {
            course_layout.add_course_object(course_obj);
        }
    }

    // The automatically placed numbers and codes, last, so that every fixed object influences them.
    if options.show_control_numbers {
        for (control_index, control_view) in control_views.iter().enumerate() {
            // Only the numbers WITHOUT custom placement: those were placed above.
            if !control_view.hidden_control && !custom_place_number(event_db, control_view)? {
                let course_obj = create_label(
                    context,
                    event_db,
                    kind,
                    label_kind,
                    course_obj_ratio,
                    appearance,
                    control_index,
                    course_view,
                    course_layout,
                )?;
                if let Some(mut course_obj) = course_obj {
                    course_obj.layer = layer;
                    course_layout.add_course_object(course_obj);
                }
            }
        }
    }

    // Cut the overlapping control circles and the crossing legs.
    if kind != CourseViewKind::AllControls {
        auto_cut_circles(course_layout, layer);
        auto_cut_legs(event_db, appearance, course_view.course_designator(), course_layout, layer)?;
    }

    Ok(())
}

/// The code (all controls), the code (all variations) or the label of a control.
#[allow(clippy::too_many_arguments)]
fn create_label(
    context: &CourseFormatterContext<'_>,
    event_db: &EventDB,
    kind: CourseViewKind,
    label_kind: ControlLabelKind,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    control_index: usize,
    course_view: &CourseView<'_>,
    course_layout: &CourseLayout,
) -> FormatResult<Option<CourseObj>> {
    let control_view = &course_view.control_views()[control_index];
    match kind {
        CourseViewKind::AllControls => {
            create_code(context, event_db, course_obj_ratio, appearance, control_view, course_layout.objects())
        }
        CourseViewKind::AllVariations => create_control_number(
            context,
            event_db,
            course_obj_ratio,
            appearance,
            ControlLabelKind::Code,
            control_index,
            course_view,
            course_layout.objects(),
        ),
        _ => create_control_number(
            context,
            event_db,
            course_obj_ratio,
            appearance,
            label_kind,
            control_index,
            course_view,
            course_layout.objects(),
        ),
    }
}

/// Whether a control view has a custom number placement (`CustomPlaceNumber`).
fn custom_place_number(event_db: &EventDB, control_view: &ControlView) -> FormatResult<bool> {
    let first = control_view.course_control_ids.first().copied().unwrap_or_default();
    Ok((first.is_not_none() && event_db.get_course_control(first)?.custom_number_placement)
        || (first.is_none() && event_db.get_control(control_view.control_id)?.custom_code_location))
}

/// The indexes of the control views that use a control (`FindControlViewsWithControlId`), for the repeated
/// controls of a butterfly course.
fn find_control_views_with_control_id(
    course_view: &CourseView<'_>,
    control_id: Id<crate::event_db::ControlPoint>,
) -> Vec<usize> {
    course_view.control_views().iter().enumerate().filter(|(_, v)| v.control_id == control_id).map(|(i, _)| i).collect()
}

/// The text of a control label (`GetControlLabelText`): empty for a repeated control after its first use.
fn get_control_label_text(
    event_db: &EventDB,
    label_kind: ControlLabelKind,
    control_index: usize,
    course_view: &CourseView<'_>,
) -> FormatResult<String> {
    let control_views = course_view.control_views();
    let control_view = &control_views[control_index];
    let mut text = String::new();

    let repeated = find_control_views_with_control_id(course_view, control_view.control_id);
    if repeated.len() > 1 && repeated[0] != control_index {
        // A repeated control (as in a butterfly course), not its first use: no text.
        return Ok(String::new());
    }

    if matches!(
        label_kind,
        ControlLabelKind::Sequence | ControlLabelKind::SequenceAndCode | ControlLabelKind::SequenceAndScore
    ) {
        text.push_str(&control_view.ordinal.to_string());
        // The numbers of the repeated controls.
        for &i in repeated.iter().skip(1) {
            text.push('/');
            text.push_str(&control_views[i].ordinal.to_string());
        }
    }
    if label_kind == ControlLabelKind::SequenceAndCode {
        text.push('-');
    }
    if matches!(label_kind, ControlLabelKind::SequenceAndCode | ControlLabelKind::Code | ControlLabelKind::CodeAndScore)
    {
        let control = event_db.get_control(control_view.control_id)?;
        text.push_str(control.code.as_deref().unwrap_or(""));
    }

    if matches!(
        label_kind,
        ControlLabelKind::CodeAndScore | ControlLabelKind::SequenceAndScore | ControlLabelKind::Score
    ) {
        let first = control_view.course_control_ids.first().copied().unwrap_or_default();
        let points = event_db.get_course_control(first)?.points;
        if points > 0 {
            if label_kind == ControlLabelKind::Score {
                text.push_str(&points.to_string());
            } else {
                text.push_str(&format!("({points})"));
            }
        }
    }

    Ok(text)
}

/// The font of the control numbers of an appearance (Arial or Roboto, bold or not).
fn control_number_font(appearance: &CourseAppearance) -> FontDesc {
    match (appearance.number_bold, appearance.number_roboto) {
        (false, false) => nca::CONTROL_NUMBER_FONT_ARIAL,
        (true, false) => nca::CONTROL_NUMBER_FONT_ARIAL_BOLD,
        (false, true) => nca::CONTROL_NUMBER_FONT_ROBOTO,
        (true, true) => nca::CONTROL_NUMBER_FONT_ROBOTO_BOLD,
    }
}

/// The number of a control, a sequence number, a code or both, placed away from the existing objects
/// (`CreateControlNumber`); `None` for a control that is not normal.
#[allow(clippy::too_many_arguments)]
fn create_control_number(
    context: &CourseFormatterContext<'_>,
    event_db: &EventDB,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    label_kind: ControlLabelKind,
    control_index: usize,
    course_view: &CourseView<'_>,
    existing_objects: &[CourseObj],
) -> FormatResult<Option<CourseObj>> {
    let control_view = &course_view.control_views()[control_index];
    let first = control_view.course_control_ids.first().copied().unwrap_or_default();
    let control = event_db.get_control(control_view.control_id)?;
    let course_control = event_db.get_course_control(first)?;
    let control_location = control.location;

    if control.kind != ControlPointKind::Normal {
        // Only normal controls have numbers.
        return Ok(None);
    }

    let text = get_control_label_text(event_db, label_kind, control_index, course_view)?;

    // Where the number goes.
    let text_center_location = if course_control.custom_number_placement {
        PointF::new(
            control_location.x + course_control.number_delta_x,
            control_location.y + course_control.number_delta_y,
        )
    } else {
        let font_desc = control_number_font(appearance);
        let text_distance = ((appearance.control_circle_outside_diameter() / 2.0)
            + (nca::CONTROL_NUMBER_CIRCLE_DISTANCE * appearance.control_circle_size))
            * course_obj_ratio;
        get_text_location(
            context.text_metrics.as_ref(),
            control_location,
            text_distance,
            &text,
            &font_desc,
            course_obj_ratio * appearance.number_height,
            existing_objects,
        )?
    };

    Ok(Some(CourseObj::control_number(
        context.text_metrics.clone(),
        control_view.control_id,
        first,
        course_obj_ratio,
        appearance,
        &text,
        text_center_location,
    )?))
}

/// The code of a control placed away from the existing objects (`CreateCode`); `None` for a control that is not
/// normal.
fn create_code(
    context: &CourseFormatterContext<'_>,
    event_db: &EventDB,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    control_view: &ControlView,
    existing_objects: &[CourseObj],
) -> FormatResult<Option<CourseObj>> {
    let control = event_db.get_control(control_view.control_id)?;
    let first = control_view.course_control_ids.first().copied().unwrap_or_default();
    let course_control: Option<Arc<CourseControl>> =
        if first.is_not_none() { Some(event_db.get_course_control(first)?) } else { None };
    let control_location = control.location;
    let distance_from_center = ((appearance.control_circle_outside_diameter() / 2.0)
        + (nca::CODE_CIRCLE_DISTANCE * appearance.control_circle_size))
        * course_obj_ratio;

    if control.kind != ControlPointKind::Normal {
        // Only normal controls get codes.
        return Ok(None);
    }

    let text = control.code.clone().unwrap_or_default();
    let metrics = context.text_metrics.as_ref();
    let text_center_location = match &course_control {
        Some(cc) if cc.custom_number_placement => {
            PointF::new(control_location.x + cc.number_delta_x, control_location.y + cc.number_delta_y)
        }
        None if control.custom_code_location => {
            // float(angle * PI / 180F) passed as a double.
            let angle_radians = (f64::from(control.code_location_angle) * PI / 180.0) as f32;
            get_rectangle_center(
                control_location,
                distance_from_center,
                f64::from(angle_radians),
                get_text_size(metrics, &text, &nca::CONTROL_CODE_FONT, course_obj_ratio * appearance.number_height)?,
            )
        }
        _ => get_text_location(
            metrics,
            control_location,
            distance_from_center,
            &text,
            &nca::CONTROL_CODE_FONT,
            course_obj_ratio * appearance.number_height,
            existing_objects,
        )?,
    };

    Ok(Some(CourseObj::code(
        context.text_metrics.clone(),
        control_view.control_id,
        first,
        course_obj_ratio,
        appearance,
        &text,
        text_center_location,
    )?))
}

/// The location of a text around a control that is furthest from the surrounding objects (`GetTextLocation`):
/// 32 angles from the default angle, the first best one wins.
pub fn get_text_location(
    metrics: &dyn TextMetrics,
    control_location: PointF,
    distance_from_center: f32,
    text: &str,
    font: &FontDesc,
    font_scaling: f32,
    list: &[CourseObj],
) -> FormatResult<PointF> {
    // The angle to increase by each time.
    let delta_angle = PI / 16.0;

    // The nearby objects to stay away from.
    let nearby_objects = get_nearby_objects(list, control_location, distance_from_center * 4.0);

    // The size of the text.
    let text_size = get_text_size(metrics, text, font, font_scaling)?;

    // Try 32 locations, starting at the default angle, so that it wins if all are equally good.
    let mut best_point = PointF::default();
    let mut best_distance = -1.0;

    let mut angle = nca::DEFAULT_CONTROL_NUMBER_ANGLE;
    while angle < nca::DEFAULT_CONTROL_NUMBER_ANGLE + 2.0 * PI {
        let pt = get_rectangle_center(control_location, distance_from_center, angle, text_size);
        let distance_from_nearby = get_min_distance_from_nearby(pt, &nearby_objects);

        if distance_from_nearby > best_distance {
            best_point = pt;
            best_distance = distance_from_nearby;
        }
        angle += delta_angle;
    }

    Ok(best_point)
}

/// The objects within a distance of a point, but not a control circle at that point (`GetNearbyObjects`).
fn get_nearby_objects(list: &[CourseObj], pt: PointF, distance: f32) -> Vec<&CourseObj> {
    list.iter()
        .filter(|obj| {
            // Ignore the control circle.
            let own_circle = is_control(obj) && matches!(&obj.shape, Shape::Point(p) if p.location == pt);
            !own_circle && obj.distance_from_point(pt) <= f64::from(distance)
        })
        .collect()
}

/// The minimum distance of a point from the objects of a list, 0 for an empty list (`GetMinDistanceFromNearby`).
fn get_min_distance_from_nearby(pt: PointF, list: &[&CourseObj]) -> f64 {
    if list.is_empty() {
        return 0.0;
    }
    let mut min_distance = 1_000_000.0;
    for course_obj in list {
        let distance = course_obj.distance_from_point(pt);
        if distance < min_distance {
            min_distance = distance;
        }
    }
    min_distance
}

/// The size of a text in a font scaled by a factor, the height of the digits and capital letters only: the
/// descent is taken off at the bottom and at the top (`GetTextSize`).
pub fn get_text_size(metrics: &dyn TextMetrics, text: &str, font: &FontDesc, font_scaling: f32) -> FormatResult<SizeF> {
    let text_metrics = metrics.get_text_face_metrics(font.name, font.em_height * font_scaling, effects_of(font))?;
    let mut size = text_metrics.get_text_size(text);
    // No way to get the offset from the top of the box to the top of the capital letters.
    let descender = text_metrics.descent();
    size.height -= 2.0 * descender;
    Ok(size)
}

/// The center of a rectangle of a size at an angle from a point, whose nearest edge or corner is at a distance
/// from the point (`GetRectangleCenter`).
pub fn get_rectangle_center(center_pt: PointF, distance_from_center: f32, angle: f64, rect_size: SizeF) -> PointF {
    let w2 = f64::from(rect_size.width / 2.0); // half the width
    let h2 = f64::from(rect_size.height / 2.0); // half the height
    let r = f64::from(distance_from_center);
    let tangent = angle.tan();

    let rect_center = if w2 == 0.0 && h2 == 0.0 {
        // Degenerate case: the rectangle is empty.
        PointF::new((angle.cos() * r) as f32, (angle.sin() * r) as f32)
    } else if w2 > 0.0 && tangent.abs() >= (h2 + r) / w2 {
        // Case 1: the top or bottom edge of the rectangle touches the circle.
        let mut c = PointF::new(((h2 + r) / tangent) as f32, (h2 + r) as f32);
        if angle.sin() < 0.0 {
            // The top edge touches the bottom of the circle.
            c.x = -c.x;
            c.y = -c.y;
        }
        c
    } else if tangent.abs() <= h2 / (w2 + r) {
        // Case 2: the left or right edge of the rectangle touches the circle.
        let mut c = PointF::new((r + w2) as f32, ((r + w2) * tangent) as f32);
        if angle.cos() < 0.0 {
            // The right edge touches the left of the circle.
            c.x = -c.x;
            c.y = -c.y;
        }
        c
    } else {
        // Case 3: a corner of the rectangle touches the circle.
        let normal_angle = angle.sin().abs().atan2(angle.cos().abs()); // first quadrant
        let angle_rect = h2.atan2(w2);
        let radius_rect = (h2 * h2 + w2 * w2).sqrt();
        let alpha = normal_angle - angle_rect;
        let beta = (alpha.sin() / r * radius_rect).asin();
        let angle_to_touch = normal_angle + beta;

        let mut c = PointF::new((angle_to_touch.cos() * r + w2) as f32, (angle_to_touch.sin() * r + h2) as f32);
        if angle.cos() < 0.0 {
            c.x = -c.x;
        }
        if angle.sin() < 0.0 {
            c.y = -c.y;
        }
        c
    };

    PointF::new(rect_center.x + center_pt.x, rect_center.y + center_pt.y)
}

/// `string.Format("{0:N0}", value)`: rounded to an integer (half away from zero) with the separator of the numbers
/// shown between the groups of thousands (`,` in the en-US culture of the C# suite).
fn format_n0(value: f32) -> String {
    let rounded = f64::from(value).round();
    let negative = rounded < 0.0;
    let digits = format!("{:.0}", rounded.abs());
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    crate::util::display_number(&if negative { format!("-{grouped}") } else { grouped })
}

/// The file name of a path (`Path.GetFileName`): what follows the last `\` or `/`.
fn file_name_of(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Expands the macros of a text special for a course view (`ExpandText`).
pub fn expand_text(event_db: &EventDB, course_view: &CourseView<'_>, text: &str) -> FormatResult<String> {
    use text_macros as tm;
    let mut text = text.to_string();
    let designator = course_view.course_designator();

    if text.contains(tm::EVENT_TITLE) {
        text = text.replace(tm::EVENT_TITLE, &query_event::get_event_title(event_db, " "));
    }

    if text.contains(tm::COURSE_NAME) {
        text = text.replace(tm::COURSE_NAME, course_view.course_name());
    }

    if text.contains(tm::COURSE_PART) {
        if designator.is_not_all_controls() && !designator.all_parts() {
            text = text.replace(tm::COURSE_PART, &(designator.part() + 1).to_string());
        } else {
            text = text.replace(tm::COURSE_PART, "");
        }
    }

    if text.contains(tm::VARIATION) {
        text = text.replace(tm::VARIATION, &course_view.variation_name());
    }

    if text.contains(tm::RELAY_TEAM) {
        match course_view.relay_team() {
            Some(team) => text = text.replace(tm::RELAY_TEAM, &team.to_string()),
            None => text = text.replace(tm::RELAY_TEAM, "--"),
        }
    }

    if text.contains(tm::RELAY_LEG) {
        match course_view.relay_leg() {
            Some(leg) => text = text.replace(tm::RELAY_LEG, &leg.to_string()),
            None => text = text.replace(tm::RELAY_LEG, "-"),
        }
    }

    if text.contains(tm::COURSE_LENGTH) {
        let length =
            crate::util::get_length_in_km(course_view.min_total_length(), course_view.max_total_length(), 1, false)?;
        text = text.replace(tm::COURSE_LENGTH, &length);
    }

    if text.contains(tm::COURSE_CLIMB) {
        if course_view.total_climb() < 0.0 {
            text = text.replace(tm::COURSE_CLIMB, "");
        } else {
            // Math.Round(TotalClimb / 5, MidpointRounding.AwayFromZero) * 5.0, then Convert.ToString(double).
            let climb = f64::from(course_view.total_climb() / 5.0).round() * 5.0;
            text = text.replace(tm::COURSE_CLIMB, &pp_dotnet::round_trip::format_f64(climb));
        }
    }

    if text.contains(tm::PRINT_SCALE) {
        text = text.replace(tm::PRINT_SCALE, &format!("1:{}", format_n0(course_view.print_scale())));
    }

    if text.contains(tm::CLASS_LIST) {
        let mut class_list = String::new();
        if designator.is_not_all_controls()
            && let Some(title) = &event_db.get_course(course_view.base_course_id())?.secondary_title
        {
            class_list = title.replace('|', " ");
        }
        text = text.replace(tm::CLASS_LIST, &class_list);
    }

    if text.contains(tm::FILE_NAME) {
        let file_name = event_db.path_name().map(file_name_of).unwrap_or("").to_string();
        text = text.replace(tm::FILE_NAME, &file_name);
    }

    if text.contains(tm::MAP_FILE_NAME) {
        let ev = event_db.get_event();
        let map_file_name = if ev.map_type == MapType::None {
            String::new()
        } else {
            ev.map_file_name.as_deref().map(file_name_of).unwrap_or("").to_string()
        };
        text = text.replace(tm::MAP_FILE_NAME, &map_file_name);
    }

    Ok(text)
}

/// The course object of a special, in a layer (`CreateSpecial`); `None` for a description special (those go
/// through [`create_description_special`]).
fn create_special(
    context: &CourseFormatterContext<'_>,
    event_db: &EventDB,
    course_view: &CourseView<'_>,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    special_id: Id<Special>,
    normal_layer: CourseLayer,
) -> FormatResult<Option<CourseObj>> {
    let special = event_db.get_special(special_id)?;
    let loc = |i: usize| {
        special
            .locations
            .get(i)
            .copied()
            .ok_or_else(|| CourseFormatError(format!("Special {special_id} has too few locations")))
    };
    // Deviation: a special without a color is drawn in the upper purple.
    let color = special.color.unwrap_or(SpecialColor::UPPER_PURPLE);

    let mut course_obj = match special.kind {
        SpecialKind::FirstAid => CourseObj::first_aid(special_id, course_obj_ratio, appearance, loc(0)?),
        SpecialKind::Water => CourseObj::water(special_id, course_obj_ratio, appearance, loc(0)?),
        SpecialKind::OptCrossing => CourseObj::crossing(
            Id::none(),
            Id::none(),
            special_id,
            course_obj_ratio,
            appearance,
            special.orientation,
            special.stretch,
            loc(0)?,
        ),
        SpecialKind::Forbidden => CourseObj::forbidden(special_id, course_obj_ratio, appearance, loc(0)?),
        SpecialKind::RegMark => CourseObj::reg_mark(special_id, course_obj_ratio, appearance, loc(0)?),
        SpecialKind::Boundary => {
            CourseObj::boundary(special_id, course_obj_ratio, appearance, SymPath::new(&special.locations)?)
        }
        SpecialKind::Rectangle | SpecialKind::Ellipse => CourseObj::rect_special(
            special_id,
            appearance,
            special.kind == SpecialKind::Ellipse,
            color,
            special.line_kind,
            special.line_width,
            special.corner_radius,
            special.gap_size,
            special.dash_size,
            rect_from_points_pt(loc(0)?, loc(1)?),
        ),
        SpecialKind::Line => CourseObj::line_special(
            special_id,
            appearance,
            color,
            special.line_kind,
            special.line_width,
            special.gap_size,
            special.dash_size,
            SymPath::new(&special.locations)?,
        ),
        SpecialKind::Oob => CourseObj::oob(special_id, course_obj_ratio, appearance, &special.locations)?,
        SpecialKind::Dangerous => CourseObj::dangerous(special_id, course_obj_ratio, appearance, &special.locations)?,
        SpecialKind::Construction => {
            CourseObj::temp_construction(special_id, course_obj_ratio, appearance, &special.locations)?
        }
        SpecialKind::WhiteOut => CourseObj::white_out(special_id, course_obj_ratio, appearance, &special.locations)?,
        SpecialKind::Image => {
            let bitmap = decode_image(context, &special)?;
            CourseObj::image(
                special_id,
                course_obj_ratio,
                appearance,
                [loc(0)?, loc(1)?],
                special.text.as_deref().unwrap_or(""),
                bitmap,
            )
        }
        SpecialKind::Text => {
            let text = expand_text(event_db, course_view, special.text.as_deref().unwrap_or(""))?;
            let effects = text_effects(special.font_bold, special.font_italic);
            let (p0, p1) = (loc(0)?, loc(1)?);
            let bounding_rect = RectangleF::from_ltrb(p0.x.min(p1.x), p0.y.min(p1.y), p0.x.max(p1.x), p0.y.max(p1.y));
            CourseObj::basic_text(
                context.text_metrics.clone(),
                special_id,
                &text,
                bounding_rect,
                special.font_name.as_deref().unwrap_or(""),
                effects,
                color,
                special.font_height,
            )?
        }
        SpecialKind::Descriptions => {
            // Description specials are not created here.
            return Ok(None);
        }
    };

    if special.kind.can_turn() {
        // A rectangle, ellipse, text or image turns around the center of its two corners (also when it is not
        // turned yet, for the rotation handle).
        let (p0, p1) = (loc(0)?, loc(1)?);
        let center = PointF::new((p0.x + p1.x) / 2.0, (p0.y + p1.y) / 2.0);
        course_obj.set_rotation(special.orientation, center);
    }
    course_obj.layer = normal_layer;
    Ok(Some(course_obj))
}

/// The decoded embedded image of an image special, always the same bitmap for the same image; a placeholder when the
/// image cannot be decoded.
fn decode_image(context: &CourseFormatterContext<'_>, special: &Special) -> FormatResult<Arc<dyn GraphicsBitmap>> {
    let loader = context
        .bitmap_loader
        .as_ref()
        .ok_or_else(|| CourseFormatError("No bitmap loader to decode the image of an image special".to_string()))?;
    let image =
        special.image_bitmap.as_ref().ok_or_else(|| CourseFormatError("The image special has no image".to_string()))?;
    Ok(image.decoded(loader.as_ref())?)
}

/// The description block of a description view, in a layer (`CreateDescriptionSpecial`), through the description
/// source.
fn create_description_special(
    source: &dyn CourseDescriptionSource,
    event_db: &EventDB,
    description_view: &DescriptionView,
    layer: CourseLayer,
) -> FormatResult<CourseObj> {
    let special = event_db.get_special(description_view.special_id)?;
    debug_assert!(special.kind == SpecialKind::Descriptions);
    let (p0, p1) = match (special.locations.first(), special.locations.get(1)) {
        (Some(p0), Some(p1)) => (*p0, *p1),
        _ => return Err(CourseFormatError("The description special has too few locations".to_string())),
    };
    let renderer = source.description_renderer(event_db, &description_view.course_designator)?;
    let mut course_obj =
        CourseObj::description(description_view.special_id, p0, distance(p0, p1) as f32, renderer, special.num_columns);
    course_obj.layer = layer;
    Ok(course_obj)
}

/// The course object of a control view (`CreateCourseObject(..., controlView, angleOut)`).
fn create_course_object_for_view(
    event_db: &EventDB,
    course_kind: CourseViewKind,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    scale_for_circle_gaps: f32,
    control_view: &ControlView,
    angle_out: f64,
) -> FormatResult<Option<CourseObj>> {
    create_course_object(
        event_db,
        course_kind,
        course_obj_ratio,
        appearance,
        scale_for_circle_gaps,
        control_view.control_id,
        control_view.course_control_ids.first().copied().unwrap_or_default(),
        control_view.exchange_start,
        angle_out,
    )
}

/// The object of a control, start, finish, crossing or map issue point (`CreateCourseObject`). `angle_out` is the
/// direction of the leg out, in radians, NaN for none.
#[allow(clippy::too_many_arguments)]
fn create_course_object(
    event_db: &EventDB,
    course_kind: CourseViewKind,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    scale_for_circle_gaps: f32,
    control_id: Id<crate::event_db::ControlPoint>,
    course_control_id: Id<CourseControl>,
    exchange_start: bool,
    angle_out: f64,
) -> FormatResult<Option<CourseObj>> {
    let control = event_db.get_control(control_id)?;
    let gaps = query_event::get_control_gaps(event_db, control_id, scale_for_circle_gaps)?;
    let orientation = if angle_out.is_nan() { 0.0 } else { radians_to_degrees(angle_out) as f32 };

    let course_obj = match control.kind {
        ControlPointKind::MapIssue => {
            let render_style =
                if control.map_issue_kind == MapIssueKind::Beginning && course_kind == CourseViewKind::AllControls {
                    MapIssueRenderStyle::WithTail
                } else if control.map_issue_kind == MapIssueKind::Beginning {
                    MapIssueRenderStyle::WithoutTail
                } else {
                    MapIssueRenderStyle::Nothing
                };
            CourseObj::map_issue(
                control_id,
                course_control_id,
                course_obj_ratio,
                appearance,
                orientation,
                control.location,
                render_style,
            )
        }
        ControlPointKind::Start | ControlPointKind::MapExchange => CourseObj::start(
            control_id,
            course_control_id,
            course_obj_ratio,
            appearance,
            orientation,
            control.location,
            CrossHairOptions::HighlightCrossHair,
        ),
        ControlPointKind::Finish => CourseObj::finish(
            control_id,
            course_control_id,
            course_obj_ratio,
            appearance,
            gaps,
            control.location,
            CrossHairOptions::HighlightCrossHair,
        ),
        ControlPointKind::Normal => {
            if exchange_start && appearance.map_standard != "2000" {
                // A map exchange at a control (exchange or flip): the triangle in a circle.
                CourseObj::exchange_start(
                    control_id,
                    course_control_id,
                    course_obj_ratio,
                    appearance,
                    gaps,
                    orientation,
                    control.location,
                )
            } else {
                CourseObj::control(control_id, course_control_id, course_obj_ratio, appearance, gaps, control.location)
            }
        }
        ControlPointKind::CrossingPoint => CourseObj::crossing(
            control_id,
            course_control_id,
            Id::none(),
            course_obj_ratio,
            appearance,
            control.orientation,
            control.stretch,
            control.location,
        ),
        ControlPointKind::None => {
            debug_assert!(false, "bad control kind");
            return Ok(None);
        }
    };

    Ok(Some(course_obj))
}

/// One object for the leg between two course controls, without flagging (but with bends and gaps), for
/// highlighting on the map (`CreateSimpleLeg`); `None` for a leg of zero length.
pub fn create_simple_leg(
    event_db: &EventDB,
    course_view: &CourseView<'_>,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    course_control_id1: Id<CourseControl>,
    course_control_id2: Id<CourseControl>,
) -> FormatResult<Option<CourseObj>> {
    let control_id1 = event_db.get_course_control(course_control_id1)?.control;
    let control_id2 = event_db.get_course_control(course_control_id2)?.control;
    let control1 = event_db.get_control(control_id1)?;
    let control2 = event_db.get_control(control_id2)?;

    let (leg_path, gaps) = get_leg_path(
        event_db,
        control1.location,
        control1.kind,
        control_id1,
        control2.location,
        control2.kind,
        control_id2,
        compute_start_angle_out(event_db, course_view)?,
        course_obj_ratio,
        appearance,
    )?;
    let Some(leg_path) = leg_path else {
        return Ok(None);
    };

    Ok(Some(CourseObj::leg(
        control_id1,
        course_control_id1,
        course_control_id2,
        course_obj_ratio,
        appearance,
        leg_path,
        gaps,
    )))
}

/// The objects of the leg between two control views (`CreateLeg`): one per segment, as a leg may be partly
/// flagged, and a map issue point along the leg; `None` for a leg of zero length.
#[allow(clippy::too_many_arguments)]
fn create_leg(
    event_db: &EventDB,
    course_view: &CourseView<'_>,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
    course_control_id1: Id<CourseControl>,
    control_view1: &ControlView,
    control_view2: &ControlView,
    leg_id: Id<crate::event_db::Leg>,
) -> FormatResult<Option<Vec<CourseObj>>> {
    let control1 = event_db.get_control(control_view1.control_id)?;
    let control2 = event_db.get_control(control_view2.control_id)?;
    let leg = if leg_id.is_not_none() { Some(event_db.get_leg(leg_id)?) } else { None };

    // The path of the line, and the gaps.
    let (leg_path, gaps) = get_leg_path(
        event_db,
        control1.location,
        if control_view1.hidden_control { ControlPointKind::None } else { control1.kind },
        control_view1.control_id,
        control2.location,
        if control_view2.hidden_control { ControlPointKind::None } else { control2.kind },
        control_view2.control_id,
        compute_start_angle_out(event_db, course_view)?,
        course_obj_ratio,
        appearance,
    )?;
    let Some(leg_path) = leg_path else {
        return Ok(None);
    };

    // The flagging of the leg (none, full, begin, end).
    let flagging = query_event::get_leg_flagging_with_leg_id(
        event_db,
        control_view1.control_id,
        control_view2.control_id,
        leg_id,
    )?;

    // The segments of the leg, with their gaps, and whether each is flagged.
    let mut segments: Vec<(SymPath, Option<Vec<LegGap>>, bool)> = Vec::new();
    if flagging == FlaggingKind::Begin || flagging == FlaggingKind::End {
        // Partial flagging: the path is split in two.
        let flag_start_stop = leg.as_ref().map(|l| l.flag_start_stop).unwrap_or_default();
        let (begin_path, end_path) = match leg_path.split(flag_start_stop) {
            Some((Some(b), Some(e))) => (b, e),
            _ => return Err(CourseFormatError("The flagged leg cannot be split at its flagging point".to_string())),
        };
        let begin_length = begin_path.length();
        segments.push((begin_path, gaps.clone(), flagging == FlaggingKind::Begin));

        // The gaps of the end part.
        let end_gaps = gaps.map(|mut g| {
            for gap in &mut g {
                gap.distance_from_start -= begin_length;
            }
            g
        });
        segments.push((end_path, end_gaps, flagging == FlaggingKind::End));
    } else {
        // Not partial: a single path.
        segments.push((leg_path.clone(), gaps, flagging == FlaggingKind::All));
    }

    let course_control_id2 = control_view2.course_control_ids.first().copied().unwrap_or_default();
    let mut objs = Vec::new();
    for (path, gaps, flagged) in segments {
        if flagged {
            objs.push(CourseObj::flagged_leg(
                control_view1.control_id,
                course_control_id1,
                course_control_id2,
                course_obj_ratio,
                appearance,
                path,
                gaps,
            ));
        } else {
            objs.push(CourseObj::leg(
                control_view1.control_id,
                course_control_id1,
                course_control_id2,
                course_obj_ratio,
                appearance,
                path,
                gaps,
            ));
        }
    }

    // A map issue point along the leg, not associated with a control or course control (the timed start is).
    if let Some(leg) = &leg
        && leg.flagging == FlaggingKind::IssuePointMiddle
    {
        let angle_of_issue_point = leg_path.tangent_angle_at_point(leg.flag_start_stop) + 90.0;
        objs.push(CourseObj::map_issue(
            Id::none(),
            Id::none(),
            course_obj_ratio,
            appearance,
            angle_of_issue_point,
            leg.flag_start_stop,
            MapIssueRenderStyle::WithoutTail,
        ));
    }

    Ok(Some(objs))
}

/// The path of a leg from `pt1` to `pt2`, starting and ending at the radius of the control kinds, and its gaps with
/// the radius taken off (`GetLegPath`); the path is `None` for a leg of zero length. The control ids, when both are
/// not none, give the bends and gaps of the leg. `angle_out_start` is the direction out of the start, in radians.
#[allow(clippy::too_many_arguments)]
pub fn get_leg_path(
    event_db: &EventDB,
    pt1: PointF,
    kind1: ControlPointKind,
    control_id1: Id<crate::event_db::ControlPoint>,
    pt2: PointF,
    kind2: ControlPointKind,
    control_id2: Id<crate::event_db::ControlPoint>,
    angle_out_start: f64,
    course_obj_ratio: f32,
    appearance: &CourseAppearance,
) -> FormatResult<(Option<SymPath>, Option<Vec<LegGap>>)> {
    let mut bends: Option<Vec<PointF>> = None;
    let mut dash_point: Option<PointF> = None;
    let mut gaps: Option<Vec<LegGap>> = None;
    let (mut pt1, mut pt2) = (pt1, pt2);

    // The bends and gaps, if the controls were supplied.
    if control_id1.is_not_none() && control_id2.is_not_none() {
        let leg_id = query_event::find_leg(event_db, control_id1, control_id2)?;
        if leg_id.is_not_none() {
            let leg = event_db.get_leg(leg_id)?;
            bends = leg.bends.clone();
            if leg.flagging == FlaggingKind::IssuePointMiddle {
                // The issue point is a dash point, so that the dashes look right.
                dash_point = Some(leg.flag_start_stop);
            }
            gaps = query_event::get_leg_gaps(event_db, control_id1, control_id2)?;
        }
    }

    let leg_radius1 = get_leg_radius(kind1, course_obj_ratio, appearance);
    let mut leg_radius2 = get_leg_radius(kind2, course_obj_ratio, appearance);

    if kind1 == ControlPointKind::CrossingPoint && control_id1.is_not_none() {
        pt1 = adjusted_crossing_point_location(event_db, control_id1, pt2, course_obj_ratio)?;
    }
    if kind2 == ControlPointKind::CrossingPoint && control_id2.is_not_none() {
        pt2 = adjusted_crossing_point_location(event_db, control_id2, pt1, course_obj_ratio)?;
    }

    if kind2 == ControlPointKind::Start && !angle_out_start.is_nan() {
        let angle_in_start = match bends.as_deref() {
            Some(b) if !b.is_empty() => {
                let last = b[b.len() - 1];
                f64::from(pt2.y - last.y).atan2(f64::from(pt2.x - last.x))
            }
            _ => f64::from(pt2.y - pt1.y).atan2(f64::from(pt2.x - pt1.x)),
        };
        leg_radius2 *= start_triangle_radius_adjustment(angle_in_start, angle_out_start);
    }

    let path = leg_path_between(pt1, leg_radius1, pt2, leg_radius2, bends.as_deref(), gaps.as_deref_mut(), dash_point)?;
    Ok((path, gaps))
}

/// The location of the end of a leg at a stretched crossing point: the end of the crossing nearer the other end of
/// the leg (`AdjustedCrossingPointLocation`).
fn adjusted_crossing_point_location(
    event_db: &EventDB,
    control_id: Id<crate::event_db::ControlPoint>,
    pt_other_end: PointF,
    course_obj_ratio: f32,
) -> FormatResult<PointF> {
    let control = event_db.get_control(control_id)?;
    if control.kind == ControlPointKind::CrossingPoint && control.stretch > 0.0 {
        // The two possible places of the new end point.
        let possible_pt1 =
            move_distance(control.location, course_obj_ratio * (control.stretch / 2.0), control.orientation + 90.0);
        let possible_pt2 =
            move_distance(control.location, course_obj_ratio * (control.stretch / 2.0), control.orientation - 90.0);

        // The one nearer the other end of the leg.
        if distance(possible_pt1, pt_other_end) < distance(possible_pt2, pt_other_end) {
            Ok(possible_pt1)
        } else {
            Ok(possible_pt2)
        }
    } else {
        // Not stretched.
        Ok(control.location)
    }
}

/// The path from `pt1` to `pt2` with a radius around each end and the bends, if any; `None` for a leg of zero
/// length. The gaps, if any, have the first radius taken off (`GetLegPath(pt1, radius1, ...)`).
fn leg_path_between(
    pt1: PointF,
    radius1: f64,
    pt2: PointF,
    radius2: f64,
    bends: Option<&[PointF]>,
    gaps: Option<&mut [LegGap]>,
    dash_point: Option<PointF>,
) -> FormatResult<Option<SymPath>> {
    let leg_length = distance(pt1, pt2);

    // No leg.
    if leg_length <= radius1 + radius2 {
        return Ok(None);
    }

    let bends = bends.unwrap_or(&[]);
    let bend_count = bends.len();
    let mut coords = vec![PointF::default(); 2 + bend_count];
    let mut kinds = vec![PointKind::Normal; 2 + bend_count];

    // The end points.
    let last = coords.len() - 1;
    coords[0] = distance_along_line(pt1, if bend_count > 0 { bends[0] } else { pt2 }, radius1);
    coords[last] = distance_along_line(pt2, if bend_count > 0 { bends[bend_count - 1] } else { pt1 }, radius2);

    // The bends.
    coords[1..=bend_count].copy_from_slice(bends);

    // The gaps.
    if let Some(gaps) = gaps {
        for gap in gaps.iter_mut() {
            gap.distance_from_start -= radius1 as f32;
        }
    }

    // The dash point, if one is requested.
    if let Some(dash_point) = dash_point {
        for (coord, kind) in coords.iter().zip(kinds.iter_mut()) {
            if *coord == dash_point {
                *kind = PointKind::Dash;
            }
        }
    }

    Ok(Some(SymPath::with_kinds(&coords, &kinds)?))
}

/// The radius at which a leg starts from a control of a kind (`GetLegRadius`).
fn get_leg_radius(control_kind: ControlPointKind, course_obj_ratio: f32, appearance: &CourseAppearance) -> f64 {
    match control_kind {
        ControlPointKind::CrossingPoint => {
            f64::from(course_obj_ratio * nca::CROSSING_RADIUS * appearance.control_circle_size)
        }
        ControlPointKind::Normal => f64::from(
            course_obj_ratio
                * ((appearance.control_circle_outside_diameter() / 2.0)
                    - (nca::LINE_THICKNESS * appearance.line_width / 2.0)),
        ),
        ControlPointKind::Finish => f64::from(
            course_obj_ratio
                * ((appearance.finish_circle_outside_diameter() / 2.0)
                    - (nca::LINE_THICKNESS * appearance.line_width / 2.0)),
        ),
        ControlPointKind::Start | ControlPointKind::MapExchange => {
            f64::from(course_obj_ratio * appearance.start_radius())
        }
        ControlPointKind::None | ControlPointKind::MapIssue => 0.0,
    }
}

/// The direction out of the start, in radians, NaN without a start (`ComputeStartAngleOut`).
pub fn compute_start_angle_out(event_db: &EventDB, course_view: &CourseView<'_>) -> FormatResult<f64> {
    for (i, control_view) in course_view.control_views().iter().enumerate() {
        if event_db.get_control(control_view.control_id)?.kind == ControlPointKind::Start {
            return compute_angle_out(event_db, course_view, i);
        }
    }
    Ok(f64::NAN)
}

/// The direction from a control to the next one, or to the first bend of the leg, in radians; π/2 for the last
/// control (`ComputeAngleOut`).
pub fn compute_angle_out(event_db: &EventDB, course_view: &CourseView<'_>, control_index: usize) -> FormatResult<f64> {
    let control_views = course_view.control_views();
    let pt1 = event_db.get_control(control_views[control_index].control_id)?.location;

    // The index of the next control.
    let next_control_index = course_view.get_next_control(control_index);
    let Some(next) = usize::try_from(next_control_index).ok().and_then(|i| control_views.get(i)) else {
        return Ok(PI / 2.0);
    };

    // By default, the direction of the next control.
    let mut pt2 = event_db.get_control(next.control_id)?.location;

    // With a custom leg, the direction of the first bend.
    let leg_id = query_event::find_leg(event_db, control_views[control_index].control_id, next.control_id)?;
    if leg_id.is_not_none() {
        let leg = event_db.get_leg(leg_id)?;
        if let Some(first_bend) = leg.bends.as_ref().and_then(|b| b.first()) {
            pt2 = *first_bend;
        }
    }

    Ok(f64::from(pt2.y - pt1.y).atan2(f64::from(pt2.x - pt1.x)))
}

/// The factor of the radius of a start triangle pointing to `angle_out` for a line coming in at `angle_in`
/// (`StartTriangleRadiusAdjustment`).
fn start_triangle_radius_adjustment(angle_in: f64, angle_out: f64) -> f64 {
    if angle_in.is_nan() || angle_out.is_nan() {
        return 1.0;
    }

    let one_third_circle = PI * 2.0 / 3.0;
    let net_angle = ieee_remainder(angle_out - angle_in, one_third_circle).abs();

    // The intersection of a ray from the origin at the net angle with a side of the triangle; by symmetry the net
    // angle intersects that side.
    let ray_end = PointF::new((2.0 * net_angle.cos()) as f32, (2.0 * net_angle.sin()) as f32);
    let end1 = PointF::new((one_third_circle / 2.0).cos() as f32, (one_third_circle / 2.0).sin() as f32);
    let end2 = PointF::new(end1.x, -end1.y);
    let (intersects, intersection_point) = line_segments_intersect_point(end1, end2, PointF::new(0.0, 0.0), ray_end);
    if intersects { distance(PointF::new(0.0, 0.0), intersection_point) } else { 1.0 }
}

/// Cuts the overlapping control circles of a layer (`AutoCutCircles`).
fn auto_cut_circles(course_layout: &mut CourseLayout, layer: CourseLayer) {
    let count = course_layout.count();
    for i in 0..count {
        let obj = &course_layout[i];
        if obj.layer == layer && (is_control(obj) || is_finish(obj)) {
            auto_cut_control(i, course_layout);
        }
    }
}

/// Cuts a control with respect to the other point objects of its layer (`AutoCutControl`).
fn auto_cut_control(control_index: usize, course_layout: &mut CourseLayout) {
    let count = course_layout.count();
    for j in 0..count {
        let control_obj = &course_layout[control_index];
        let course_obj = &course_layout[j];
        if j != control_index
            && course_obj.layer == control_obj.layer
            && matches!(course_obj.shape, Shape::Point(_))
            && let Some(gaps) = cut_control_with_respect_to(control_obj, course_obj)
            && let Shape::Point(p) = &mut course_layout.objects_mut()[control_index].shape
        {
            p.gaps = gaps;
        }
    }
}

/// The new gaps of a control cut where another point object is close enough to overlap, `None` for no change
/// (`CutControlWithRespectTo`).
fn cut_control_with_respect_to(control_obj: &CourseObj, course_obj: &CourseObj) -> Option<Option<Vec<CircleGap>>> {
    let (Shape::Point(control), Shape::Point(other)) = (&control_obj.shape, &course_obj.shape) else {
        return None;
    };
    let radius_control = control.apparent_radius_of(control_obj);
    let radius_other = other.apparent_radius_of(course_obj);
    let distance = distance(control.location, other.location);

    // Close enough to cut, but not too close (0.9 and 0.35 look good).
    if distance < f64::from((radius_control + radius_other) * 0.9)
        && distance > f64::from((radius_control + radius_other) * 0.35)
    {
        // Law of cosines.
        let arc_cos = (f64::from(radius_control * radius_control) + distance * distance
            - f64::from(radius_other * radius_other))
            / (f64::from(2.0 * radius_control) * distance);
        if arc_cos.abs() < 1.0 {
            let half_angle_gap = (180.0 * arc_cos.acos() / PI) as f32;
            let angle_gap = angle(control.location, other.location);
            return Some(CircleGap::add_gap(
                control.gaps.as_deref(),
                angle_gap - half_angle_gap,
                angle_gap + half_angle_gap,
            ));
        }
    }
    None
}

/// Cuts the crossing and overlapping legs of a layer (`AutoCutLegs`).
fn auto_cut_legs(
    event_db: &EventDB,
    appearance: &CourseAppearance,
    course_designator: &CourseDesignator,
    course_layout: &mut CourseLayout,
    layer: CourseLayer,
) -> FormatResult<()> {
    if appearance.auto_leg_gap_size <= 0.0 {
        return Ok(()); // No cutting requested.
    }

    let count = course_layout.count();
    for i in 0..count {
        let obj = &course_layout[i];
        if obj.layer == layer && is_leg(obj) {
            auto_cut_leg(event_db, appearance, course_designator, i, course_layout)?;
        }
    }
    Ok(())
}

/// Cuts a leg with respect to the other legs and point objects of its layer (`AutoCutLeg`).
fn auto_cut_leg(
    event_db: &EventDB,
    appearance: &CourseAppearance,
    course_designator: &CourseDesignator,
    leg_index: usize,
    course_layout: &mut CourseLayout,
) -> FormatResult<()> {
    let count = course_layout.count();
    for j in 0..count {
        if j == leg_index || course_layout[j].layer != course_layout[leg_index].layer {
            continue;
        }
        if is_leg(&course_layout[j]) {
            cut_leg_with_respect_to_line(event_db, appearance, course_designator, leg_index, j, course_layout)?;
        }
        if matches!(course_layout[j].shape, Shape::Point(_)) {
            cut_leg_with_respect_to_point(appearance, leg_index, j, course_layout);
        }
    }
    Ok(())
}

/// Cuts a leg where another leg crosses it, if the other leg comes earlier in the course: only the later leg is
/// cut (`CutLegWithRespectTo(..., LineCourseObj otherObj)`).
fn cut_leg_with_respect_to_line(
    event_db: &EventDB,
    appearance: &CourseAppearance,
    course_designator: &CourseDesignator,
    leg_index: usize,
    other_index: usize,
    course_layout: &mut CourseLayout,
) -> FormatResult<()> {
    let leg_obj = &course_layout[leg_index];
    let other_obj = &course_layout[other_index];
    let (Shape::Line(leg), Shape::Line(other)) = (&leg_obj.shape, &other_obj.shape) else {
        return Ok(());
    };

    if let (true, Some(intersection_points)) = leg.path.intersects(&other.path)
        && query_event::does_course_control_precede(
            event_db,
            course_designator,
            other_obj.course_control_id,
            leg_obj.course_control_id,
        )?
    {
        let gap_radius = leg_obj.course_obj_ratio * (appearance.auto_leg_gap_size / 2.0);
        for intersection_point in intersection_points {
            cut_leg_at_point(course_layout, leg_index, intersection_point, gap_radius);
        }
    }
    Ok(())
}

/// Adds a gap of a radius around a point of a leg (`CutLegAtPoint`).
fn cut_leg_at_point(course_layout: &mut CourseLayout, leg_index: usize, intersection_point: PointF, gap_radius: f32) {
    if let Shape::Line(leg) = &mut course_layout.objects_mut()[leg_index].shape {
        let distance_along_line = leg.path.length_to_point(intersection_point);
        let pt1 = leg.path.point_at_length(distance_along_line - gap_radius);
        let pt2 = leg.path.point_at_length(distance_along_line + gap_radius);
        leg.gaps = LegGap::add_gap(&leg.path, leg.gaps.as_deref(), pt1, pt2);
    }
}

/// Cuts a leg where a point object overlaps it, away from the ends of the leg
/// (`CutLegWithRespectTo(..., PointCourseObj otherObj)`).
fn cut_leg_with_respect_to_point(
    appearance: &CourseAppearance,
    leg_index: usize,
    other_index: usize,
    course_layout: &mut CourseLayout,
) {
    let other_obj = &course_layout[other_index];
    let (Shape::Line(leg), Shape::Point(other)) = (&course_layout[leg_index].shape, &other_obj.shape) else {
        return;
    };
    let apparent_radius = other.apparent_radius_of(other_obj);
    if apparent_radius == 0.0 {
        return;
    }

    let radius_other = apparent_radius + (appearance.line_width * nca::LINE_THICKNESS * 2.0);
    let (distance, nearest_point_on_leg) = leg.path.distance_from_point(other.location);

    if distance < radius_other
        && crate::geometry::distance(nearest_point_on_leg, leg.path.first_point()) > 0.5
        && crate::geometry::distance(nearest_point_on_leg, leg.path.last_point()) > 0.5
    {
        // Pythagorean theorem.
        let mut gap_radius = f64::from(radius_other * radius_other - distance * distance).sqrt() as f32;
        gap_radius += appearance.auto_leg_gap_size / 2.0;
        cut_leg_at_point(course_layout, leg_index, nearest_point_on_leg, gap_radius);
    }
}
