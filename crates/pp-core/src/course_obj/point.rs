//! The objects at a single point (`PointCourseObj` and its subclasses): control circles, map exchanges, start
//! triangles, map issue points, finish circles, first aid and water points, crossing points, registration marks,
//! forbidden crosses and topology drop targets.

use super::{
    CourseObj, CourseObjError, CrossHairOptions, Ctx, ObjSymDefKey, Shape, SymDefDict, add_symdef, f2, offset_coords,
    rotate_coords, round_even, scale_coords, transform_distance,
};
use crate::appearance::normal_course_appearance as nca;
use crate::circle_gap::CircleGap;
use crate::event_db::{ControlPoint, CourseAppearance, CourseControl, Special};
use crate::geometry::{PointF, RectangleF, distance, transform_point};
use crate::image_resources::ImageResource;
use crate::matrix::{Matrix, MatrixOrder};
use crate::object_store::Id;
use crate::query_event::LegInsertionLoc;
use crate::sym_path::{PointKind as PK, SymPath, SymPathWithHoles};
use pp_graphics::extension_methods::RectangleFExtension;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::glyph::Glyph;
use pp_map::map::Map;
use pp_map::sym_def::{PointSymDef, SymDefHandle};
use pp_map::symbol::PointSymbol;
use std::fmt;
use std::sync::Arc;

/// How a map issue point is rendered (`MapIssueCourseObj.RenderStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapIssueRenderStyle {
    /// Not rendered (the beginning when the map issue is at the middle or end) (`Nothing`).
    Nothing,
    /// Rendered without tail (`WithoutTail`).
    WithoutTail,
    /// Rendered with tail (`WithTail`).
    #[default]
    WithTail,
}

/// The kinds of point objects, with their own fields.
#[derive(Debug, Clone)]
pub enum PointKind {
    /// A control circle (`ControlCourseObj`).
    Control {
        /// The pen of the circle (`penKey`).
        pen_key: GraphicsKey,
    },
    /// A control circle with a triangle inside, after a map exchange or flip (`ExchangeStartCourseObj`). The
    /// orientation is that of the triangle; the circle gaps do not rotate with it.
    ExchangeStart {
        /// The pen of the circle and the triangle (`penKey`).
        pen_key: GraphicsKey,
    },
    /// A start triangle (`StartCourseObj`).
    Start {
        /// Whether the highlight draws a cross-hair (`crossHairOptions`).
        cross_hair: CrossHairOptions,
        /// The pen of the triangle (`penKey`).
        pen_key: GraphicsKey,
    },
    /// A map issue point, optionally with a tail (`MapIssueCourseObj`).
    MapIssue {
        /// The render style (`renderStyle`).
        render_style: MapIssueRenderStyle,
        /// The pen of the bar (`penKey1`).
        pen_key1: GraphicsKey,
        /// The pen of the tail (`penKey2`).
        pen_key2: GraphicsKey,
    },
    /// A finish circle (`FinishCourseObj`).
    Finish {
        /// Whether the highlight draws a cross-hair (`crossHairOptions`).
        cross_hair: CrossHairOptions,
        /// The pen of the circles (`penKey`).
        pen_key: GraphicsKey,
    },
    /// A first aid point (`FirstAidCourseObj`).
    FirstAid,
    /// A water point (`WaterCourseObj`).
    Water,
    /// A crossing point (`CrossingCourseObj`).
    Crossing {
        /// The stretch (`stretch`).
        stretch: f32,
        /// The left curve (`coords1`, widened for the Spr2019 standard).
        coords1: [PointF; 4],
        /// The right curve (`coords2`).
        coords2: [PointF; 4],
    },
    /// A registration mark (`RegMarkCourseObj`).
    RegMark,
    /// A forbidden cross (`ForbiddenCourseObj`).
    Forbidden,
    /// A drop target of the topology view (`TopologyDropTargetCourseObj`).
    TopologyDropTarget {
        /// The second course control (`courseControlId2`).
        course_control_id2: Id<CourseControl>,
        /// Which of two drop positions on a leg (`legInsertionLoc`).
        leg_insertion_loc: LegInsertionLoc,
    },
}

impl PointKind {
    /// The C# class name without `CourseObj`.
    pub fn type_name(&self) -> &'static str {
        match self {
            PointKind::Control { .. } => "Control",
            PointKind::ExchangeStart { .. } => "ExchangeStart",
            PointKind::Start { .. } => "Start",
            PointKind::MapIssue { .. } => "MapIssue",
            PointKind::Finish { .. } => "Finish",
            PointKind::FirstAid => "FirstAid",
            PointKind::Water => "Water",
            PointKind::Crossing { .. } => "Crossing",
            PointKind::RegMark => "RegMark",
            PointKind::Forbidden => "Forbidden",
            PointKind::TopologyDropTarget { .. } => "TopologyDropTarget",
        }
    }
}

/// An object at a single point (`PointCourseObj`).
#[derive(Debug, Clone)]
pub struct PointObj {
    /// The gaps of a control or finish circle (`gaps`).
    pub gaps: Option<Vec<CircleGap>>,
    /// The gaps that can be moved with handles (`movableGaps`).
    pub movable_gaps: Option<Vec<CircleGap>>,
    /// The orientation in degrees (start, crossing) (`orientation`).
    pub orientation: f32,
    /// The location (`location`).
    pub location: PointF,
    /// The unscaled radius, for hit testing (`radius`).
    radius: f32,
    /// The pen of the cross-hair (`highlightPen`).
    highlight_pen: GraphicsKey,
    /// The kind and its fields.
    pub kind: PointKind,
}

impl PartialEq for PointObj {
    /// `PointCourseObj.Equals`: gaps (by value, a deviation), orientation, location and radius.
    fn eq(&self, other: &PointObj) -> bool {
        self.gaps == other.gaps
            && self.orientation == other.orientation
            && self.location == other.location
            && self.radius == other.radius
    }
}

// ---- Coordinates of the symbols ----

const fn p(x: f32, y: f32) -> PointF {
    PointF::new(x, y)
}

/// The start triangle, 2000 standard.
const START_COORDS_2000: [PointF; 4] = [p(0.0, 4.041), p(3.5, -2.021), p(-3.5, -2.021), p(0.0, 4.041)];
/// The start triangle, 2017 standard.
const START_COORDS_2017: [PointF; 4] = [p(0.0, 3.464), p(3.0, -1.732), p(-3.0, -1.732), p(0.0, 3.464)];

/// The bar of the map issue point.
const MAP_ISSUE_COORDS: [PointF; 2] = [p(nca::MAP_ISSUE_LENGTH / 2.0, 0.0), p(-nca::MAP_ISSUE_LENGTH / 2.0, 0.0)];
/// The tail of the map issue point.
const MAP_ISSUE_TAIL: [PointF; 2] = [p(0.0, 0.0), p(0.0, nca::MAP_ISSUE_LENGTH * 0.6)];

/// The outline of the first aid cross, 2000 standard.
const FIRST_AID_2000: [PointF; 13] = [
    p(-0.5, 1.5),
    p(0.5, 1.5),
    p(0.5, 0.5),
    p(1.5, 0.5),
    p(1.5, -0.5),
    p(0.5, -0.5),
    p(0.5, -1.5),
    p(-0.5, -1.5),
    p(-0.5, -0.5),
    p(-1.5, -0.5),
    p(-1.5, 0.5),
    p(-0.5, 0.5),
    p(-0.5, 1.5),
];
/// The outline of the first aid cross, 2017 standard.
const FIRST_AID_2017: [PointF; 13] = [
    p(-0.667, 2.0),
    p(0.667, 2.0),
    p(0.667, 0.667),
    p(2.0, 0.667),
    p(2.0, -0.667),
    p(0.667, -0.667),
    p(0.667, -2.0),
    p(-0.667, -2.0),
    p(-0.667, -0.667),
    p(-2.0, -0.667),
    p(-2.0, 0.667),
    p(-0.667, 0.667),
    p(-0.667, 2.0),
];

/// The constant of a near-circle made of Bezier curves.
#[allow(clippy::excessive_precision)] // the literal of the C# code (0.5522847498F)
const KAPPA: f32 = 0.552_284_749_8;
const ALPHA_X: f32 = KAPPA * 1.55;
const ALPHA_Y: f32 = KAPPA * 0.35;
const BETA_X: f32 = KAPPA * 0.85;
const BETA_Y: f32 = KAPPA * 0.15;
const GAMMA_X: f32 = BETA_Y * 0.23;
/// The line width of the water symbol, 2017 standards.
const WATER_THICKNESS_2017: f32 = 0.4;

const N: PK = PK::Normal;
const B: PK = PK::BezierControl;
const WATER_KINDS1: [PK; 13] = [N, B, B, N, B, B, N, B, B, N, B, B, N];
const WATER_KINDS2: [PK; 7] = [N, B, B, N, B, B, N];
const LINE_KINDS: [PK; 2] = [N, N];

const WATER1_2000: [PointF; 13] = [
    p(1.5, 1.375),
    p(1.5, 1.5825),
    p(0.8275, 1.75),
    p(0.0, 1.75),
    p(-0.8275, 1.75),
    p(-1.5, 1.5825),
    p(-1.5, 1.375),
    p(-1.5, 1.1675),
    p(-0.8275, 1.0),
    p(0.0, 1.0),
    p(0.8275, 1.0),
    p(1.5, 1.1675),
    p(1.5, 1.375),
];
const WATER2_2000: [PointF; 7] =
    [p(1.0, -1.5), p(1.0, -1.6375), p(0.551, -1.75), p(0.0, -1.75), p(-0.551, -1.75), p(-1.0, -1.6375), p(-1.0, -1.5)];
const WATER3_2000: [PointF; 2] = [p(1.5, 1.375), p(1.0, -1.5)];
const WATER4_2000: [PointF; 2] = [p(-1.5, 1.375), p(-1.0, -1.5)];
const WATER1_2017: [PointF; 13] = [
    p(1.55, 1.071),
    p(1.55, 1.071 + ALPHA_Y),
    p(ALPHA_X, 1.421),
    p(0.0, 1.421),
    p(-ALPHA_X, 1.421),
    p(-1.55, 1.071 + ALPHA_Y),
    p(-1.55, 1.071),
    p(-1.55, 1.071 - ALPHA_Y),
    p(-ALPHA_X, 0.721),
    p(0.0, 0.721),
    p(ALPHA_X, 0.721),
    p(1.55, 1.071 - ALPHA_Y),
    p(1.55, 1.071),
];
const WATER2_2017: [PointF; 7] = [
    p(0.85, -1.529),
    p(0.85 - GAMMA_X, -1.529 - BETA_Y),
    p(BETA_X, -1.679),
    p(0.0, -1.679),
    p(-BETA_X, -1.679),
    p(-0.85, -1.529 - BETA_Y),
    p(-0.85 + GAMMA_X, -1.529),
];
const WATER3_2017: [PointF; 2] = [p(1.55, 1.071), p(0.85, -1.529)];
const WATER4_2017: [PointF; 2] = [p(-1.55, 1.071), p(-0.85, -1.529)];

/// The left curve of the crossing point.
const CROSSING1: [PointF; 4] = [p(-0.85, -1.5), p(-0.35, -0.65), p(-0.35, 0.65), p(-0.85, 1.5)];
/// The right curve of the crossing point.
const CROSSING2: [PointF; 4] = [p(0.85, -1.5), p(0.35, -0.65), p(0.35, 0.65), p(0.85, 1.5)];

/// The line thickness of the registration mark.
const REG_MARK_THICKNESS: f32 = 0.1;
const REG_MARK1: [PointF; 2] = [p(-2.0, 0.0), p(2.0, 0.0)];
const REG_MARK2: [PointF; 2] = [p(0.0, -2.0), p(0.0, 2.0)];
const FORBIDDEN1: [PointF; 2] = [p(-1.06, -1.06), p(1.06, 1.06)];
const FORBIDDEN2: [PointF; 2] = [p(1.06, -1.06), p(-1.06, 1.06)];

const TIP_OFFSET: f32 = 0.75;
const HEAD_HALF_WIDTH: f32 = 1.5;
const TAIL_HALF_WIDTH: f32 = 0.5;
const TAIL_LENGTH: f32 = 1.25;
/// The right arrow of the drop target.
const DROP_RIGHT: [PointF; 8] = [
    p(TIP_OFFSET, 0.0),
    p(TIP_OFFSET + HEAD_HALF_WIDTH, HEAD_HALF_WIDTH),
    p(TIP_OFFSET + HEAD_HALF_WIDTH, TAIL_HALF_WIDTH),
    p(TIP_OFFSET + HEAD_HALF_WIDTH + TAIL_LENGTH, TAIL_HALF_WIDTH),
    p(TIP_OFFSET + HEAD_HALF_WIDTH + TAIL_LENGTH, -TAIL_HALF_WIDTH),
    p(TIP_OFFSET + HEAD_HALF_WIDTH, -TAIL_HALF_WIDTH),
    p(TIP_OFFSET + HEAD_HALF_WIDTH, -HEAD_HALF_WIDTH),
    p(TIP_OFFSET, 0.0),
];
/// The left arrow of the drop target.
const DROP_LEFT: [PointF; 8] = [
    p(-TIP_OFFSET, 0.0),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH), HEAD_HALF_WIDTH),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH), TAIL_HALF_WIDTH),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH + TAIL_LENGTH), TAIL_HALF_WIDTH),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH + TAIL_LENGTH), -TAIL_HALF_WIDTH),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH), -TAIL_HALF_WIDTH),
    p(-(TIP_OFFSET + HEAD_HALF_WIDTH), -HEAD_HALF_WIDTH),
    p(-TIP_OFFSET, 0.0),
];

/// The radius of the drop target (`RADIUS`).
fn drop_target_radius() -> f32 {
    ((f64::from(TIP_OFFSET + HEAD_HALF_WIDTH)).powi(2) + f64::from(TAIL_HALF_WIDTH).powi(2)).sqrt() as f32
}

/// The outside diameter of a control circle of a standard.
fn control_diameter_std(appearance: &CourseAppearance) -> f32 {
    match appearance.map_standard.as_str() {
        "2017" => nca::CONTROL_OUTSIDE_DIAMETER_2017,
        "Spr2019" => nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
        _ => nca::CONTROL_OUTSIDE_DIAMETER_2000,
    }
}

/// A path that is known to be valid (constant shapes of at least two points).
fn path(points: &[PointF], kinds: &[PK]) -> SymPath {
    match SymPath::with_kinds(points, kinds) {
        Ok(path) => path,
        Err(e) => unreachable!("constant course object path: {}", e.message),
    }
}

/// The `Highlight` pen setup used by most point objects: creates the pen with the brush when the target does not
/// have it.
fn ensure_pen(
    g: &mut dyn GraphicsTarget,
    pen: GraphicsKey,
    brush: GraphicsKey,
    width: f32,
    cap: LineCapMode,
    join: LineJoinMode,
    miter: f32,
) -> GraphicsResult<()> {
    if !g.has_pen(pen)? {
        g.create_pen_brush(pen, brush, width, cap, join, miter)?;
    }
    Ok(())
}

impl CourseObj {
    /// The common point constructor (`PointCourseObj(...)`).
    #[allow(clippy::too_many_arguments)]
    fn point(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        gaps: Option<Vec<CircleGap>>,
        orientation: f32,
        radius: f32,
        location: PointF,
        kind: PointKind,
    ) -> CourseObj {
        let obj = PointObj {
            movable_gaps: gaps.clone(),
            gaps,
            orientation,
            location,
            radius,
            highlight_pen: GraphicsKey::new(),
            kind,
        };
        CourseObj::from_parts(control_id, course_control_id, special_id, ratio, appearance, Shape::Point(obj))
    }

    /// A control circle (`new ControlCourseObj(controlId, courseControlId, courseObjRatio, appearance, gaps,
    /// location)`).
    pub fn control(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        gaps: Option<Vec<CircleGap>>,
        location: PointF,
    ) -> CourseObj {
        let radius = control_diameter_std(appearance) / 2.0;
        CourseObj::point(
            control_id,
            course_control_id,
            Id::none(),
            ratio,
            appearance,
            gaps,
            0.0,
            radius,
            location,
            PointKind::Control { pen_key: GraphicsKey::new() },
        )
    }

    /// A map exchange control (`new ExchangeStartCourseObj(..., gaps, orientation, location)`).
    pub fn exchange_start(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        gaps: Option<Vec<CircleGap>>,
        orientation: f32,
        location: PointF,
    ) -> CourseObj {
        let radius = control_diameter_std(appearance) / 2.0;
        CourseObj::point(
            control_id,
            course_control_id,
            Id::none(),
            ratio,
            appearance,
            gaps,
            orientation,
            radius,
            location,
            PointKind::ExchangeStart { pen_key: GraphicsKey::new() },
        )
    }

    /// A start triangle (`new StartCourseObj(..., orientation, location, crossHairOptions)`).
    pub fn start(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        orientation: f32,
        location: PointF,
        cross_hair: CrossHairOptions,
    ) -> CourseObj {
        let radius = if appearance.map_standard == "2017" { nca::START_RADIUS_2017 } else { nca::START_RADIUS_2000 };
        CourseObj::point(
            control_id,
            course_control_id,
            Id::none(),
            ratio,
            appearance,
            None,
            orientation,
            radius,
            location,
            PointKind::Start { cross_hair, pen_key: GraphicsKey::new() },
        )
    }

    /// A map issue point (`new MapIssueCourseObj(..., orientation, location, renderStyle)`).
    pub fn map_issue(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        orientation: f32,
        location: PointF,
        render_style: MapIssueRenderStyle,
    ) -> CourseObj {
        CourseObj::point(
            control_id,
            course_control_id,
            Id::none(),
            ratio,
            appearance,
            None,
            orientation,
            nca::MAP_ISSUE_LENGTH * 0.6,
            location,
            PointKind::MapIssue { render_style, pen_key1: GraphicsKey::new(), pen_key2: GraphicsKey::new() },
        )
    }

    /// A finish circle (`new FinishCourseObj(..., gaps, location, crossHairOptions)`).
    pub fn finish(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        gaps: Option<Vec<CircleGap>>,
        location: PointF,
        cross_hair: CrossHairOptions,
    ) -> CourseObj {
        let diameter = match appearance.map_standard.as_str() {
            "2017" => nca::FINISH_OUTSIDE_DIAMETER_2017,
            "Spr2019" => nca::FINISH_OUTSIDE_DIAMETER_SPR_2019,
            _ => nca::FINISH_OUTSIDE_DIAMETER_2000,
        };
        CourseObj::point(
            control_id,
            course_control_id,
            Id::none(),
            ratio,
            appearance,
            gaps,
            0.0,
            diameter / 2.0,
            location,
            PointKind::Finish { cross_hair, pen_key: GraphicsKey::new() },
        )
    }

    /// A first aid point (`new FirstAidCourseObj(specialId, courseObjRatio, appearance, location)`).
    pub fn first_aid(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        location: PointF,
    ) -> CourseObj {
        let radius = if appearance.map_standard == "2000" { 1.5 } else { 2.0 };
        CourseObj::point(
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            None,
            0.0,
            radius,
            location,
            PointKind::FirstAid,
        )
    }

    /// A water point (`new WaterCourseObj(specialId, courseObjRatio, appearance, location)`).
    pub fn water(special_id: Id<Special>, ratio: f32, appearance: &CourseAppearance, location: PointF) -> CourseObj {
        let radius = if appearance.map_standard == "2000" { 2.0 } else { 1.5 };
        CourseObj::point(
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            None,
            0.0,
            radius,
            location,
            PointKind::Water,
        )
    }

    /// A crossing point (`new CrossingCourseObj(controlId, courseControlId, specialId, courseObjRatio, appearance,
    /// orientation, stretch, location)`).
    #[allow(clippy::too_many_arguments)]
    pub fn crossing(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        orientation: f32,
        stretch: f32,
        location: PointF,
    ) -> CourseObj {
        let spr = appearance.map_standard == "Spr2019";
        let radius = (if spr { 1.82 } else { 1.72 }) + stretch / 2.0;
        let mut coords1 = CROSSING1;
        let mut coords2 = CROSSING2;
        if spr {
            // In ISSpr2019, the inner width of crossing symbols is larger.
            for i in 0..coords1.len() {
                coords1[i].x -= 0.175;
                coords2[i].x += 0.175;
            }
        }
        CourseObj::point(
            control_id,
            course_control_id,
            special_id,
            ratio,
            appearance,
            None,
            orientation,
            radius,
            location,
            PointKind::Crossing { stretch, coords1, coords2 },
        )
    }

    /// A registration mark (`new RegMarkCourseObj(specialId, courseObjRatio, appearance, location)`).
    pub fn reg_mark(special_id: Id<Special>, ratio: f32, appearance: &CourseAppearance, location: PointF) -> CourseObj {
        CourseObj::point(
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            None,
            0.0,
            2.0,
            location,
            PointKind::RegMark,
        )
    }

    /// A forbidden cross (`new ForbiddenCourseObj(specialId, courseObjRatio, appearance, location)`).
    pub fn forbidden(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        location: PointF,
    ) -> CourseObj {
        CourseObj::point(
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            None,
            0.0,
            1.5,
            location,
            PointKind::Forbidden,
        )
    }

    /// A drop target of the topology view (`new TopologyDropTargetCourseObj(controlId, courseControlId1,
    /// courseControlId2, courseObjRatio, appearance, location, legInsertionLoc)`).
    #[allow(clippy::too_many_arguments)]
    pub fn topology_drop_target(
        control_id: Id<ControlPoint>,
        course_control_id1: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        location: PointF,
        leg_insertion_loc: LegInsertionLoc,
    ) -> CourseObj {
        CourseObj::point(
            control_id,
            course_control_id1,
            Id::none(),
            ratio,
            appearance,
            None,
            0.0,
            drop_target_radius(),
            location,
            PointKind::TopologyDropTarget { course_control_id2, leg_insertion_loc },
        )
    }

    /// Changes the orientation of a crossing point (`ChangeOrientation`); any point object accepts it.
    pub fn change_orientation(&mut self, new_orientation: f32) {
        if let Shape::Point(p) = &mut self.shape {
            p.orientation = new_orientation;
        }
    }

    /// Changes the stretch of a crossing point (`ChangeStretch`).
    pub fn change_stretch(&mut self, new_stretch: f32) {
        if let Shape::Point(PointObj { kind: PointKind::Crossing { stretch, .. }, .. }) = &mut self.shape {
            *stretch = new_stretch;
        }
    }
}

impl PointObj {
    /// The full radius (`FullRadius`).
    pub(crate) fn full_radius(&self, ctx: &Ctx<'_>) -> f32 {
        self.radius * ctx.ratio * ctx.appearance.control_circle_size
    }

    /// The radius of the handles, compensated for the line width; 0 for a map issue point (`ApparentRadius`).
    pub(crate) fn apparent_radius(&self, ctx: &Ctx<'_>) -> f32 {
        if matches!(self.kind, PointKind::MapIssue { .. }) {
            return 0.0;
        }
        self.full_radius(ctx) - ((ctx.appearance.line_width * nca::LINE_THICKNESS * ctx.ratio) / 2.0)
    }

    /// The full radius of the object (`FullRadius` of the C# object).
    pub fn full_radius_of(&self, obj: &CourseObj) -> f32 {
        self.full_radius(&obj.parts().0)
    }

    /// The radius on which handles are placed (`ApparentRadius` of the C# object).
    pub fn apparent_radius_of(&self, obj: &CourseObj) -> f32 {
        self.apparent_radius(&obj.parts().0)
    }

    /// The stretch of a crossing point, 0 for the other kinds.
    pub fn stretch(&self) -> f32 {
        if let PointKind::Crossing { stretch, .. } = self.kind { stretch } else { 0.0 }
    }

    pub(super) fn distance_from_point(&self, ctx: &Ctx<'_>, pt: PointF) -> f64 {
        let dist = distance(pt, self.location) - f64::from(self.full_radius(ctx));
        dist.max(0.0)
    }

    pub(super) fn highlight_bounds(&self, ctx: &Ctx<'_>) -> RectangleF {
        let r = self.full_radius(ctx);
        RectangleF::new(self.location.x - r, self.location.y - r, r * 2.0, r * 2.0)
    }

    pub(super) fn get_handles(&self, ctx: &Ctx<'_>) -> Option<Vec<PointF>> {
        self.gaps.as_ref()?;
        CircleGap::gap_start_stop_points(self.location, self.apparent_radius(ctx), self.movable_gaps.as_deref())
    }

    pub(super) fn move_handle(&mut self, ctx: &Ctx<'_>, old_handle: PointF, new_handle: PointF) {
        let radius = self.apparent_radius(ctx);
        if let Some(gaps) = &self.movable_gaps {
            self.movable_gaps =
                Some(CircleGap::move_start_stop_point(self.location, radius, gaps, old_handle, new_handle));
        }
        if let Some(gaps) = &self.gaps {
            self.gaps = Some(CircleGap::move_start_stop_point(self.location, radius, gaps, old_handle, new_handle));
        }
    }

    pub(super) fn sym_def_key(&self) -> ObjSymDefKey {
        match &self.kind {
            PointKind::MapIssue { render_style, .. } => ObjSymDefKey::MapIssue(*render_style),
            PointKind::Crossing { stretch, .. } => ObjSymDefKey::Crossing(stretch.to_bits()),
            kind => ObjSymDefKey::Type(kind.type_name()),
        }
    }

    /// Adds the point symbol (`AddToMap(map, symdef)`); a map exchange counter-rotates its gaps, so that they do
    /// not turn with the triangle.
    pub(super) fn add_symbol(&self, map: &mut Map, symdef: &SymDefHandle) -> Result<(), CourseObjError> {
        let SymDefHandle::Point(def) = symdef else {
            return Err(CourseObjError("A point object needs a point symbol definition".to_string()));
        };
        let gaps = if matches!(self.kind, PointKind::ExchangeStart { .. }) {
            CircleGap::starts_and_stops(CircleGap::rotate_gaps(self.gaps.as_deref(), -self.orientation).as_deref())
        } else {
            CircleGap::starts_and_stops(self.gaps.as_deref())
        };
        map.add_symbol(Box::new(PointSymbol::new(Arc::clone(def), self.location, self.orientation, gaps)))?;
        Ok(())
    }

    /// The dump of the point fields: location, then the fields of the kind.
    pub(super) fn fmt_fields(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "location:({},{})", f2(self.location.x), f2(self.location.y))?;
        match &self.kind {
            PointKind::Control { .. } => write!(f, "  gaps:{}", format_gaps(self.gaps.as_deref())),
            PointKind::ExchangeStart { .. } => {
                write!(f, "  gaps:{}  orientation:{}", format_gaps(self.gaps.as_deref()), f2(self.orientation))
            }
            PointKind::Start { .. } | PointKind::MapIssue { .. } => write!(f, "  orientation:{}", f2(self.orientation)),
            PointKind::Finish { .. } => write!(f, "  gaps:{}", CircleGap::encode_gaps(self.gaps.as_deref())),
            PointKind::Crossing { stretch, .. } => {
                if *stretch <= 0.0 {
                    write!(f, "  orientation:{}", f2(self.orientation))
                } else {
                    write!(f, "  orientation:{}  stretch:{}", f2(self.orientation), f2(*stretch))
                }
            }
            _ => Ok(()),
        }
    }

    // ---- Control circles ----

    /// The outside diameter of a control circle (`Diameter`).
    fn control_diameter(ctx: &Ctx<'_>) -> f32 {
        control_diameter_std(ctx.appearance) * ctx.ratio * ctx.appearance.control_circle_size
    }

    /// The thickness of the lines of a control or finish circle (`LineThickness`).
    fn line_thickness(ctx: &Ctx<'_>) -> f32 {
        nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width
    }

    /// The corners of the exchange triangle around (0, 0), optionally with the first again at the end
    /// (`TriangleCorners`).
    fn triangle_corners(ctx: &Ctx<'_>, duplicate_first: bool) -> Vec<PointF> {
        let mut rotate120 = Matrix::new();
        rotate120.rotate(120.0);
        let first = PointF::new(0.0, Self::control_diameter(ctx) / 2.0 - Self::line_thickness(ctx) / 2.0);
        let second = transform_point(first, &rotate120);
        let third = transform_point(second, &rotate120);
        if duplicate_first { vec![first, second, third, first] } else { vec![first, second, third] }
    }

    /// The glyph of a control circle, with its center dot.
    fn control_glyph(ctx: &Ctx<'_>, sym_color: &Arc<SymColor>, lower: &Arc<SymColor>) -> Glyph {
        let mut glyph = Glyph::new();
        glyph.add_circle(
            Arc::clone(lower),
            PointF::new(0.0, 0.0),
            Self::line_thickness(ctx),
            Self::control_diameter(ctx),
        );
        if ctx.appearance.center_dot_diameter > 0.0 {
            // The center dot is drawn in the upper purple color.
            glyph.add_filled_circle(
                Arc::clone(sym_color),
                PointF::new(0.0, 0.0),
                ctx.appearance.center_dot_diameter * ctx.ratio,
            );
        }
        glyph
    }

    /// The scaled copy of constant coordinates (`ScaleCoords((PointF[])coords.Clone())`).
    fn scaled(ctx: &Ctx<'_>, coords: &[PointF]) -> Vec<PointF> {
        let mut pts = coords.to_vec();
        scale_coords(ctx, &mut pts);
        pts
    }

    /// The scaled copy of coordinates moved to the location.
    fn placed(&self, ctx: &Ctx<'_>, coords: &[PointF]) -> Vec<PointF> {
        let mut pts = Self::scaled(ctx, coords);
        offset_coords(&mut pts, self.location.x, self.location.y);
        pts
    }

    /// The paths of a crossing point, scaled (`GetPaths`).
    fn crossing_paths(ctx: &Ctx<'_>, stretch: f32, coords1: &[PointF; 4], coords2: &[PointF; 4]) -> [SymPath; 2] {
        if stretch <= 0.0 {
            let kinds = [N, B, B, N];
            [path(&Self::scaled(ctx, coords1), &kinds), path(&Self::scaled(ctx, coords2), &kinds)]
        } else {
            let h = stretch / 2.0;
            let kinds = [N, B, B, N, N, B, B, N];
            let spr = ctx.appearance.map_standard == "Spr2019";
            let mut pts1 = vec![
                p(-0.85, -1.5 - h),
                p(-0.6, -1.08 - h),
                p(-0.48, -0.5 - h),
                p(-0.48, -h),
                p(-0.48, h),
                p(-0.48, 0.5 + h),
                p(-0.6, 1.08 + h),
                p(-0.85, 1.5 + h),
            ];
            let mut pts2 = vec![
                p(0.85, -1.5 - h),
                p(0.6, -1.08 - h),
                p(0.48, -0.5 - h),
                p(0.48, -h),
                p(0.48, h),
                p(0.48, 0.5 + h),
                p(0.6, 1.08 + h),
                p(0.85, 1.5 + h),
            ];
            if spr {
                // In ISSpr2019, the inner width of crossing symbols is larger.
                pts1.iter_mut().for_each(|pt| pt.x -= 0.175);
                pts2.iter_mut().for_each(|pt| pt.x += 0.175);
            }
            scale_coords(ctx, &mut pts1);
            scale_coords(ctx, &mut pts2);
            [path(&pts1, &kinds), path(&pts2, &kinds)]
        }
    }

    /// The four paths and the line width of the water symbol, scaled (not moved).
    fn water_paths(ctx: &Ctx<'_>) -> ([Vec<PointF>; 4], f32) {
        let std2000 = ctx.appearance.map_standard == "2000";
        let line_width = if std2000 {
            nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width
        } else {
            WATER_THICKNESS_2017 * ctx.ratio
        };
        let coords: [&[PointF]; 4] = if std2000 {
            [&WATER1_2000, &WATER2_2000, &WATER3_2000, &WATER4_2000]
        } else {
            [&WATER1_2017, &WATER2_2017, &WATER3_2017, &WATER4_2017]
        };
        (coords.map(|c| Self::scaled(ctx, c)), line_width)
    }

    /// The kinds of the four water paths.
    const WATER_KINDS: [&'static [PK]; 4] = [&WATER_KINDS1, &WATER_KINDS2, &LINE_KINDS, &LINE_KINDS];

    /// Creates the symbol definition of the object and adds it to the map (`CreateSymDef`).
    pub(super) fn create_sym_def(
        &self,
        ctx: &Ctx<'_>,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower: &Arc<SymColor>,
        dict: &SymDefDict,
    ) -> Result<SymDefHandle, CourseObjError> {
        let (name, id, glyph, rotate, icon): (&str, String, Glyph, bool, Option<ImageResource>) = match &self.kind {
            PointKind::Control { .. } => (
                "Control point",
                "702".to_string(),
                Self::control_glyph(ctx, sym_color, lower),
                false,
                Some(ImageResource::ControlOcadToolbox),
            ),
            PointKind::ExchangeStart { .. } => {
                let mut glyph = Self::control_glyph(ctx, sym_color, lower);
                glyph.add_line(
                    Arc::clone(lower),
                    path(&Self::triangle_corners(ctx, true), &[N, N, N, N]),
                    Self::line_thickness(ctx),
                    LineJoinMode::Round,
                    LineCapMode::Flat,
                );
                ("Continuing point", "716".to_string(), glyph, false, Some(ImageResource::ExchangeStartOcadToolbox))
            }
            PointKind::Start { .. } => {
                let coords =
                    if ctx.appearance.map_standard == "2017" { &START_COORDS_2017 } else { &START_COORDS_2000 };
                let mut glyph = Glyph::new();
                glyph.add_line(
                    Arc::clone(lower),
                    path(&Self::scaled(ctx, coords), &[N, N, N, N]),
                    nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width,
                    LineJoinMode::Miter,
                    LineCapMode::Flat,
                );
                ("Start", "701".to_string(), glyph, true, Some(ImageResource::StartOcadToolbox))
            }
            PointKind::MapIssue { render_style, .. } => {
                let mut glyph = Glyph::new();
                // The map issue point is in the upper purple.
                if *render_style != MapIssueRenderStyle::Nothing {
                    glyph.add_line(
                        Arc::clone(sym_color),
                        path(&Self::scaled(ctx, &MAP_ISSUE_COORDS), &LINE_KINDS),
                        nca::MAP_ISSUE_WIDTH * ctx.ratio * ctx.appearance.control_circle_size,
                        LineJoinMode::Miter,
                        LineCapMode::Flat,
                    );
                    if *render_style == MapIssueRenderStyle::WithTail {
                        glyph.add_line(
                            Arc::clone(sym_color),
                            path(&Self::scaled(ctx, &MAP_ISSUE_TAIL), &LINE_KINDS),
                            nca::LINE_THICKNESS * ctx.ratio,
                            LineJoinMode::Miter,
                            LineCapMode::Flat,
                        );
                    }
                }
                ("Map Issue Point", "715".to_string(), glyph, true, Some(ImageResource::MapIssueOcadToolbox))
            }
            PointKind::Finish { .. } => {
                let mut glyph = Glyph::new();
                let thickness = Self::line_thickness(ctx);
                glyph.add_circle(
                    Arc::clone(lower),
                    PointF::new(0.0, 0.0),
                    thickness,
                    ctx.appearance.finish_circle_inside_diameter() * ctx.ratio,
                );
                glyph.add_circle(
                    Arc::clone(lower),
                    PointF::new(0.0, 0.0),
                    thickness,
                    ctx.appearance.finish_circle_outside_diameter() * ctx.ratio,
                );
                ("Finish", "706".to_string(), glyph, false, Some(ImageResource::FinishOcadToolbox))
            }
            PointKind::FirstAid => {
                let outline = if ctx.appearance.map_standard == "2000" { &FIRST_AID_2000 } else { &FIRST_AID_2017 };
                let mut glyph = Glyph::new();
                glyph.add_area(
                    Arc::clone(lower),
                    SymPathWithHoles::new(path(&Self::scaled(ctx, outline), &[N; 13]), None),
                );
                ("First aid post", "712".to_string(), glyph, false, Some(ImageResource::FirstAidOcadToolbox))
            }
            PointKind::Water => {
                let (paths, line_width) = Self::water_paths(ctx);
                let mut glyph = Glyph::new();
                for (pts, kinds) in paths.iter().zip(Self::WATER_KINDS) {
                    glyph.add_line(
                        Arc::clone(lower),
                        path(pts, kinds),
                        line_width,
                        LineJoinMode::Round,
                        LineCapMode::Round,
                    );
                }
                ("Refreshment point", "713".to_string(), glyph, false, Some(ImageResource::WaterOcadToolbox))
            }
            PointKind::Crossing { stretch, coords1, coords2 } => {
                let mut glyph = Glyph::new();
                let width = nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width;
                for path in Self::crossing_paths(ctx, *stretch, coords1, coords2) {
                    glyph.add_line(Arc::clone(lower), path, width, LineJoinMode::Miter, LineCapMode::Flat);
                }
                ("Crossing point", map.get_free_symbol_id(708), glyph, true, Some(ImageResource::CrossingOcadToolbox))
            }
            PointKind::RegMark => {
                // The registration mark is in the upper purple.
                let mut glyph = Glyph::new();
                let width = REG_MARK_THICKNESS * ctx.ratio * ctx.appearance.line_width;
                for coords in [&REG_MARK1, &REG_MARK2] {
                    glyph.add_line(
                        Arc::clone(sym_color),
                        path(&Self::scaled(ctx, coords), &LINE_KINDS),
                        width,
                        LineJoinMode::Miter,
                        LineCapMode::Flat,
                    );
                }
                ("Registration mark", "717".to_string(), glyph, false, Some(ImageResource::RegistrationOcadToolbox))
            }
            PointKind::Forbidden => {
                // The line thickness of forbidden marks scales with the control circle size, not with the line
                // width of the appearance (by design). The forbidden route uses the upper purple.
                let mut glyph = Glyph::new();
                let width = 0.35 * ctx.ratio * ctx.appearance.control_circle_size;
                for coords in [&FORBIDDEN1, &FORBIDDEN2] {
                    glyph.add_line(
                        Arc::clone(sym_color),
                        path(&Self::scaled(ctx, coords), &LINE_KINDS),
                        width,
                        LineJoinMode::Miter,
                        LineCapMode::Flat,
                    );
                }
                ("Forbidden route", "710".to_string(), glyph, false, Some(ImageResource::ForbiddenOcadToolbox))
            }
            PointKind::TopologyDropTarget { .. } => {
                let mut glyph = Glyph::new();
                glyph.add_area(
                    Arc::clone(sym_color),
                    SymPathWithHoles::new(path(&Self::scaled(ctx, &DROP_LEFT), &[N; 8]), None),
                );
                glyph.add_area(
                    Arc::clone(sym_color),
                    SymPathWithHoles::new(path(&Self::scaled(ctx, &DROP_RIGHT), &[N; 8]), None),
                );
                ("Move control target", "781".to_string(), glyph, false, None)
            }
        };
        let mut glyph = glyph;
        glyph.construction_complete()?;
        let symdef = PointSymDef::new(name, &id, glyph, rotate)?;
        add_symdef(map, dict, SymDefHandle::Point(Arc::new(symdef)), icon)
    }

    // ---- Highlights ----

    /// Draws the cross-hair at the location, crisp (no anti-aliasing) (`HighlightCrossHair`).
    fn highlight_cross_hair(
        &self,
        ctx: &Ctx<'_>,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
    ) -> GraphicsResult<()> {
        // The cross-hair is 1.5 mm in each direction.
        let len = 1.5 * ctx.ratio;
        let loc = self.location;
        let mut pts = [p(loc.x - len, loc.y), p(loc.x + len, loc.y), p(loc.x, loc.y - len), p(loc.x, loc.y + len)];
        xform.transform_points(&mut pts);
        ensure_pen(g, self.highlight_pen, brush, 1.0, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        let half = |f: f32| f.floor() + 0.5;
        g.push_anti_aliasing(false)?;
        g.draw_line(
            self.highlight_pen,
            p(round_even(pts[0].x), half(pts[0].y)),
            p(round_even(pts[1].x), half(pts[1].y)),
        )?;
        g.draw_line(
            self.highlight_pen,
            p(half(pts[2].x), round_even(pts[2].y)),
            p(half(pts[3].x), round_even(pts[3].y)),
        )?;
        g.pop_anti_aliasing()
    }

    /// Draws a circle (or its arcs between gaps) of a radius around the location with a pen.
    fn draw_circle_or_arcs(
        &self,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        pen: GraphicsKey,
        radius: f32,
        gaps: Option<&[CircleGap]>,
    ) -> GraphicsResult<()> {
        let loc = self.location;
        let mut pts = [loc, p(loc.x - radius, loc.y - radius), p(loc.x + radius, loc.y + radius)];
        xform.transform_points(&mut pts);
        let rect = RectangleF::from_ltrb(pts[1].x, pts[2].y, pts[2].x, pts[1].y);
        match gaps {
            None => g.draw_ellipse(pen, rect.center(), rect.width / 2.0, rect.height / 2.0),
            Some(gaps) => {
                let sweeps = CircleGap::arc_start_sweeps(Some(gaps));
                for pair in sweeps.as_chunks::<2>().0 {
                    g.draw_arc(pen, rect.center(), rect.width / 2.0, pair[0], pair[1])?;
                }
                Ok(())
            }
        }
    }

    pub(super) fn highlight(
        &self,
        ctx: &Ctx<'_>,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
    ) -> GraphicsResult<()> {
        match &self.kind {
            PointKind::Control { pen_key } | PointKind::ExchangeStart { pen_key } => {
                let line_thickness = Self::line_thickness(ctx);
                let thickness = transform_distance(line_thickness, xform);
                let radius = (Self::control_diameter(ctx) - line_thickness) / 2.0;
                let triangle = if matches!(self.kind, PointKind::ExchangeStart { .. }) {
                    let mut corners = Self::triangle_corners(ctx, false);
                    rotate_coords(&mut corners, self.orientation);
                    offset_coords(&mut corners, self.location.x, self.location.y);
                    xform.transform_points(&mut corners);
                    Some(corners)
                } else {
                    None
                };
                ensure_pen(g, *pen_key, brush, thickness, LineCapMode::Flat, LineJoinMode::Round, 5.0)?;
                let gaps_to_draw = CircleGap::simplify_gaps(self.gaps.as_deref());
                self.draw_circle_or_arcs(g, xform, *pen_key, radius, gaps_to_draw.as_deref())?;
                if let Some(triangle) = triangle {
                    g.draw_polygon(*pen_key, &triangle)?;
                }
                // No center dot for highlighting (cross-hair instead).
                self.highlight_cross_hair(ctx, g, xform, brush)
            }
            PointKind::Start { cross_hair, pen_key } => {
                let coords =
                    if ctx.appearance.map_standard == "2017" { &START_COORDS_2017 } else { &START_COORDS_2000 };
                let thickness = transform_distance(nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width, xform);
                let mut pts = coords.to_vec();
                rotate_coords(&mut pts, self.orientation);
                scale_coords(ctx, &mut pts);
                offset_coords(&mut pts, self.location.x, self.location.y);
                xform.transform_points(&mut pts);
                ensure_pen(g, *pen_key, brush, thickness, LineCapMode::Flat, LineJoinMode::Miter, 10.0)?;
                g.draw_polygon(*pen_key, &pts)?;
                if *cross_hair == CrossHairOptions::HighlightCrossHair {
                    self.highlight_cross_hair(ctx, g, xform, brush)?;
                }
                Ok(())
            }
            PointKind::MapIssue { render_style, pen_key1, pen_key2 } => {
                let thickness1 =
                    transform_distance(nca::MAP_ISSUE_WIDTH * ctx.ratio * ctx.appearance.control_circle_size, xform);
                let thickness2 = transform_distance(nca::LINE_THICKNESS * ctx.ratio, xform);
                let mut pts1 = MAP_ISSUE_COORDS.to_vec();
                let mut pts2 = MAP_ISSUE_TAIL.to_vec();
                for pts in [&mut pts1, &mut pts2] {
                    rotate_coords(pts, self.orientation);
                    scale_coords(ctx, pts);
                    offset_coords(pts, self.location.x, self.location.y);
                    xform.transform_points(pts);
                }
                // Even the style Nothing draws the highlight, without tail.
                ensure_pen(g, *pen_key1, brush, thickness1, LineCapMode::Flat, LineJoinMode::Miter, 10.0)?;
                g.draw_polyline(*pen_key1, &pts1)?;
                if *render_style != MapIssueRenderStyle::WithoutTail {
                    ensure_pen(g, *pen_key2, brush, thickness2, LineCapMode::Flat, LineJoinMode::Miter, 10.0)?;
                    g.draw_polyline(*pen_key2, &pts2)?;
                }
                Ok(())
            }
            PointKind::Finish { cross_hair, pen_key } => {
                let line_thickness = Self::line_thickness(ctx);
                let thickness = transform_distance(line_thickness, xform);
                let outside = ctx.appearance.finish_circle_outside_diameter() * ctx.ratio;
                let inside = ctx.appearance.finish_circle_inside_diameter() * ctx.ratio;
                let radius_outer = (outside - line_thickness) / 2.0;
                let radius_inner = (inside - line_thickness) / 2.0;
                ensure_pen(g, *pen_key, brush, thickness, LineCapMode::Flat, LineJoinMode::Round, 5.0)?;
                match &self.gaps {
                    None => {
                        self.draw_circle_or_arcs(g, xform, *pen_key, radius_inner, None)?;
                        self.draw_circle_or_arcs(g, xform, *pen_key, radius_outer, None)?;
                    }
                    Some(gaps) => {
                        // The C# draws the inner and outer arc of each sweep in turn.
                        let loc = self.location;
                        let mut pts = [
                            loc,
                            p(loc.x - radius_inner, loc.y - radius_inner),
                            p(loc.x + radius_inner, loc.y + radius_inner),
                            p(loc.x - radius_outer, loc.y - radius_outer),
                            p(loc.x + radius_outer, loc.y + radius_outer),
                        ];
                        xform.transform_points(&mut pts);
                        let rect1 = RectangleF::from_ltrb(pts[1].x, pts[2].y, pts[2].x, pts[1].y);
                        let rect2 = RectangleF::from_ltrb(pts[3].x, pts[4].y, pts[4].x, pts[3].y);
                        let sweeps = CircleGap::arc_start_sweeps(Some(gaps));
                        for pair in sweeps.as_chunks::<2>().0 {
                            g.draw_arc(*pen_key, rect1.center(), rect1.width / 2.0, pair[0], pair[1])?;
                            g.draw_arc(*pen_key, rect2.center(), rect2.width / 2.0, pair[0], pair[1])?;
                        }
                    }
                }
                if *cross_hair == CrossHairOptions::HighlightCrossHair {
                    self.highlight_cross_hair(ctx, g, xform, brush)?;
                }
                Ok(())
            }
            PointKind::FirstAid => {
                let outline = if ctx.appearance.map_standard == "2000" { &FIRST_AID_2000 } else { &FIRST_AID_2017 };
                let mut coords = self.placed(ctx, outline);
                xform.transform_points(&mut coords);
                g.fill_polygon(brush, &coords, AreaFillMode::Winding)
            }
            PointKind::Water => {
                let (paths, line_width) = Self::water_paths(ctx);
                let thickness = transform_distance(line_width, xform);
                let pen = GraphicsKey::new();
                g.create_pen_brush(pen, brush, thickness, LineCapMode::Round, LineJoinMode::Miter, 5.0)?;
                for (mut pts, kinds) in paths.into_iter().zip(Self::WATER_KINDS) {
                    offset_coords(&mut pts, self.location.x, self.location.y);
                    path(&pts, kinds).draw_transformed(g, pen, xform)?;
                }
                Ok(())
            }
            PointKind::Crossing { stretch, coords1, coords2 } => {
                let thickness = transform_distance(nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width, xform);
                let mut move_and_rotate = Matrix::new();
                move_and_rotate.rotate(self.orientation);
                move_and_rotate.translate_order(self.location.x, self.location.y, MatrixOrder::Append);
                let pen = GraphicsKey::new();
                g.create_pen_brush(pen, brush, thickness, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
                for path in Self::crossing_paths(ctx, *stretch, coords1, coords2) {
                    path.transform(&move_and_rotate).draw_transformed(g, pen, xform)?;
                }
                Ok(())
            }
            PointKind::RegMark | PointKind::Forbidden => {
                let (width, coords): (f32, [&[PointF]; 2]) = if matches!(self.kind, PointKind::RegMark) {
                    (REG_MARK_THICKNESS * ctx.ratio * ctx.appearance.line_width, [&REG_MARK1, &REG_MARK2])
                } else {
                    (nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.control_circle_size, [&FORBIDDEN1, &FORBIDDEN2])
                };
                let thickness = transform_distance(width, xform);
                let pen = GraphicsKey::new();
                g.create_pen_brush(pen, brush, thickness, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
                for c in coords {
                    path(&self.placed(ctx, c), &LINE_KINDS).draw_transformed(g, pen, xform)?;
                }
                Ok(())
            }
            PointKind::TopologyDropTarget { .. } => {
                for outline in [&DROP_LEFT, &DROP_RIGHT] {
                    let mut coords = self.placed(ctx, outline);
                    xform.transform_points(&mut coords);
                    g.fill_polygon(brush, &coords, AreaFillMode::Winding)?;
                }
                Ok(())
            }
        }
    }
}

/// Formats gaps as `45:180,181:185` with at most two decimals (`ControlCourseObj.FormatGaps`).
fn format_gaps(gaps: Option<&[CircleGap]>) -> String {
    gaps.unwrap_or_default()
        .iter()
        .map(|gap| format!("{}:{}", f2(gap.start_angle), f2(gap.stop_angle)))
        .collect::<Vec<_>>()
        .join(",")
}
