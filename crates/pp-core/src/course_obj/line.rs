//! The objects made of line segments (`LineCourseObj` and its subclasses): legs, flagged legs, topology legs,
//! boundaries and line specials.

use super::{
    CourseObj, CourseObjError, Ctx, ObjSymDefKey, Shape, SpecialColorKey, SymDefDict, add_symdef, f2, rt,
    transform_distance,
};
use crate::appearance::normal_course_appearance as nca;
use crate::event_db::{ControlPoint, CourseAppearance, CourseControl, LineKind as SpecialLineKind, Special};
use crate::geometry::{PointF, RectangleF};
use crate::image_resources::ImageResource;
use crate::leg_gap::LegGap;
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::special_color::{ColorKind, SpecialColor};
use crate::sym_path::SymPath;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::Map;
use pp_map::sym_def::{DashInfo, DoubleLineInfo, LineSymDef, SymDefHandle};
use pp_map::symbol::LineSymbol;
use std::fmt;
use std::sync::Arc;

/// The thickness of a topology leg (`TopologyLegCourseObj.LineThickness`).
const TOPOLOGY_LINE_THICKNESS: f32 = 0.55;

/// The kinds of line objects, with their own fields.
#[derive(Debug, Clone, PartialEq)]
pub enum LineKind {
    /// A normal leg (`LegCourseObj`).
    Leg,
    /// A flagged leg (`FlaggedLegCourseObj`).
    FlaggedLeg,
    /// A leg of the topology view (`TopologyLegCourseObj`).
    TopologyLeg,
    /// An uncrossable boundary (`BoundaryCourseObj`).
    Boundary,
    /// An arbitrary line (`LineSpecialCourseObj`).
    LineSpecial {
        /// The color (`color`).
        color: SpecialColor,
        /// Single, double or dashed (`lineKind`).
        line_kind: SpecialLineKind,
        /// The width of a line (`lineWidth`).
        line_width: f32,
        /// The gap between double lines or dashes (`gapSize`).
        gap_size: f32,
        /// The length of the dashes (`dashSize`).
        dash_size: f32,
    },
}

impl LineKind {
    /// The C# class name without `CourseObj`.
    pub fn type_name(&self) -> &'static str {
        match self {
            LineKind::Leg => "Leg",
            LineKind::FlaggedLeg => "FlaggedLeg",
            LineKind::TopologyLeg => "TopologyLeg",
            LineKind::Boundary => "Boundary",
            LineKind::LineSpecial { .. } => "LineSpecial",
        }
    }
}

/// An object made of line segments (`LineCourseObj`).
#[derive(Debug, Clone)]
pub struct LineObj {
    /// The second course control (normal and flagged legs) (`courseControlId2`).
    pub course_control_id2: Id<CourseControl>,
    /// The path of the line (`path`).
    pub path: SymPath,
    /// The gaps (`gaps`).
    pub gaps: Option<Vec<LegGap>>,
    /// The gaps that can be moved with a handle (`movableGaps`).
    pub movable_gaps: Option<Vec<LegGap>>,
    /// The unscaled thickness of the line (`thickness`).
    thickness: f32,
    /// The kind and its fields.
    pub kind: LineKind,
}

impl PartialEq for LineObj {
    /// `LineCourseObj.Equals` (with `LineSpecialCourseObj.Equals`): second course control, thickness, path, gaps,
    /// and the fields of a line special.
    fn eq(&self, other: &LineObj) -> bool {
        self.course_control_id2 == other.course_control_id2
            && self.thickness == other.thickness
            && self.path == other.path
            && self.gaps == other.gaps
            && self.kind == other.kind
    }
}

impl CourseObj {
    /// The common line constructor (`LineCourseObj(...)`).
    #[allow(clippy::too_many_arguments)]
    fn line(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        thickness: f32,
        path: SymPath,
        gaps: Option<Vec<LegGap>>,
        kind: LineKind,
    ) -> CourseObj {
        let obj = LineObj { course_control_id2, path, movable_gaps: gaps.clone(), gaps, thickness, kind };
        CourseObj::from_parts(control_id, course_control_id, special_id, ratio, appearance, Shape::Line(obj))
    }

    /// A normal leg (`new LegCourseObj(controlId, courseControlId, courseControlId2, courseObjRatio, appearance,
    /// path, gaps)`).
    #[allow(clippy::too_many_arguments)]
    pub fn leg(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        path: SymPath,
        gaps: Option<Vec<LegGap>>,
    ) -> CourseObj {
        let thickness = nca::LINE_THICKNESS * appearance.line_width;
        CourseObj::line(
            control_id,
            course_control_id,
            course_control_id2,
            Id::none(),
            ratio,
            appearance,
            thickness,
            path,
            gaps,
            LineKind::Leg,
        )
    }

    /// A flagged leg (`new FlaggedLegCourseObj(...)`).
    #[allow(clippy::too_many_arguments)]
    pub fn flagged_leg(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        path: SymPath,
        gaps: Option<Vec<LegGap>>,
    ) -> CourseObj {
        let thickness = nca::LINE_THICKNESS * appearance.line_width;
        CourseObj::line(
            control_id,
            course_control_id,
            course_control_id2,
            Id::none(),
            ratio,
            appearance,
            thickness,
            path,
            gaps,
            LineKind::FlaggedLeg,
        )
    }

    /// A leg of the topology view (`new TopologyLegCourseObj(controlId, courseControlId, courseControlId2,
    /// courseObjRatio, appearance, path)`).
    pub fn topology_leg(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        course_control_id2: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        path: SymPath,
    ) -> CourseObj {
        CourseObj::line(
            control_id,
            course_control_id,
            course_control_id2,
            Id::none(),
            ratio,
            appearance,
            TOPOLOGY_LINE_THICKNESS,
            path,
            None,
            LineKind::TopologyLeg,
        )
    }

    /// An uncrossable boundary (`new BoundaryCourseObj(specialId, courseObjRatio, appearance, path)`).
    pub fn boundary(special_id: Id<Special>, ratio: f32, appearance: &CourseAppearance, path: SymPath) -> CourseObj {
        let thickness = boundary_width(appearance) * appearance.line_width;
        CourseObj::line(
            Id::none(),
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            thickness,
            path,
            None,
            LineKind::Boundary,
        )
    }

    /// An arbitrary line (`new LineSpecialCourseObj(specialId, appearance, color, lineKind, lineWidth, gapSize,
    /// dashSize, path)`); its scale ratio is 1.
    #[allow(clippy::too_many_arguments)]
    pub fn line_special(
        special_id: Id<Special>,
        appearance: &CourseAppearance,
        color: SpecialColor,
        line_kind: SpecialLineKind,
        line_width: f32,
        gap_size: f32,
        dash_size: f32,
        path: SymPath,
    ) -> CourseObj {
        let thickness = if line_kind == SpecialLineKind::Double { line_width * 2.0 + gap_size } else { line_width };
        CourseObj::line(
            Id::none(),
            Id::none(),
            Id::none(),
            special_id,
            1.0,
            appearance,
            thickness,
            path,
            None,
            LineKind::LineSpecial { color, line_kind, line_width, gap_size, dash_size },
        )
    }
}

/// The width of the boundary line of a standard, before the line width ratio.
fn boundary_width(appearance: &CourseAppearance) -> f32 {
    if appearance.map_standard == "Spr2019" { 1.0 } else { 0.7 }
}

/// The definition of a line or rectangle special (`LineSpecialCourseObj.CreateLineSpecialSymDef`): single,
/// double or dashed, numbered from 901.
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_line_special_sym_def(
    map: &mut Map,
    dict: &SymDefDict,
    sym_color: &Arc<SymColor>,
    line_kind: SpecialLineKind,
    line_width: f32,
    gap_size: f32,
    dash_size: f32,
    line_join: LineJoinMode,
    line_cap: LineCapMode,
) -> Result<SymDefHandle, CourseObjError> {
    let symbol_id = map.get_free_symbol_id(901);
    let symdef = match line_kind {
        SpecialLineKind::Single => {
            LineSymDef::new("Line", &symbol_id, Some(Arc::clone(sym_color)), line_width, line_join, line_cap)
        }
        SpecialLineKind::Double => {
            let info = DoubleLineInfo {
                double_left_color: Some(Arc::clone(sym_color)),
                double_right_color: Some(Arc::clone(sym_color)),
                double_thick: gap_size,
                double_left_width: line_width,
                double_right_width: line_width,
                ..DoubleLineInfo::default()
            };
            let mut symdef = LineSymDef::new("Line", &symbol_id, None, 0.0, line_join, line_cap);
            symdef.set_double_lines(info)?;
            symdef
        }
        SpecialLineKind::Dashed => {
            let info = DashInfo {
                dash_length: dash_size,
                first_dash_length: dash_size,
                last_dash_length: dash_size,
                gap_length: gap_size,
                ..DashInfo::default()
            };
            let mut symdef =
                LineSymDef::new("Line", &symbol_id, Some(Arc::clone(sym_color)), line_width, line_join, line_cap);
            symdef.set_dash_info(info)?;
            symdef
        }
    };
    add_symdef(map, dict, SymDefHandle::Line(Arc::new(symdef)), Some(ImageResource::LineSpecialOcadToolbox))
}

/// Adds line symbols along paths.
pub(crate) fn add_line_symbols(
    map: &mut Map,
    symdef: &SymDefHandle,
    paths: impl IntoIterator<Item = SymPath>,
) -> Result<(), CourseObjError> {
    let SymDefHandle::Line(def) = symdef else {
        return Err(CourseObjError("A line object needs a line symbol definition".to_string()));
    };
    for path in paths {
        map.add_symbol(Box::new(LineSymbol::new(Arc::clone(def), path)))?;
    }
    Ok(())
}

impl LineObj {
    /// Whether the ends of the line have handles (`HandlesOnEnds`): not for legs.
    pub fn handles_on_ends(&self) -> bool {
        !matches!(self.kind, LineKind::Leg | LineKind::FlaggedLeg)
    }

    /// The thickness of the line, unscaled.
    pub fn thickness(&self) -> f32 {
        self.thickness
    }

    pub(super) fn custom_color(&self) -> Option<SpecialColor> {
        if let LineKind::LineSpecial { color, .. } = &self.kind { Some(*color) } else { None }
    }

    pub(super) fn sym_def_key(&self) -> ObjSymDefKey {
        match &self.kind {
            LineKind::LineSpecial { color, line_kind, line_width, gap_size, dash_size } => ObjSymDefKey::LineSpecial(
                SpecialColorKey::of(color),
                *line_kind,
                line_width.to_bits(),
                gap_size.to_bits(),
                dash_size.to_bits(),
            ),
            kind => ObjSymDefKey::Type(kind.type_name()),
        }
    }

    pub(super) fn get_handles(&self) -> Option<Vec<PointF>> {
        if matches!(self.kind, LineKind::TopologyLeg) {
            return None;
        }
        // Handles for the bends, and possibly the end points.
        let mut handles: Vec<PointF> = self.path.points().to_vec();
        if !self.handles_on_ends() && !handles.is_empty() {
            handles.remove(0);
            handles.pop();
        }
        // Handles for the movable gaps.
        if self.movable_gaps.is_some()
            && let Some(points) = LegGap::gap_start_stop_points(&self.path, self.movable_gaps.as_deref())
        {
            handles.extend(points);
        }
        if handles.is_empty() { None } else { Some(handles) }
    }

    pub(super) fn add_symbol(&self, map: &mut Map, symdef: &SymDefHandle) -> Result<(), CourseObjError> {
        add_line_symbols(map, symdef, LegGap::split_path_with_gaps(&self.path, self.gaps.as_deref()))
    }

    pub(super) fn distance_from_point(&self, ctx: &Ctx<'_>, pt: PointF) -> f64 {
        let (dist, _) = self.path.distance_from_point(pt);
        let dist = f64::from(dist) - (f64::from(self.thickness) / 2.0 * f64::from(ctx.ratio));
        dist.max(0.0)
    }

    pub(super) fn fmt_fields(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.course_control_id2.is_not_none() {
            write!(f, "course-control2:{}  ", self.course_control_id2)?;
        }
        write!(f, "path:{}", self.path)?;
        if let Some(gaps) = &self.gaps {
            write!(f, "  gaps:")?;
            for gap in gaps {
                write!(f, " (s:{},l:{})", f2(gap.distance_from_start), f2(gap.length))?;
            }
        }
        if let LineKind::LineSpecial { color, line_kind, line_width, gap_size, dash_size } = &self.kind {
            write!(
                f,
                "  color:{}  lineKind:{:?}  lineWidth:{}  gapSize:{}  dashSize:{}",
                color,
                line_kind,
                rt(*line_width),
                rt(*gap_size),
                rt(*dash_size)
            )?;
        }
        Ok(())
    }

    /// Draws the highlight; drawing errors are ignored, as in C# (GDI+ overflows, bug #1997301).
    pub(super) fn highlight(
        &self,
        ctx: &Ctx<'_>,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
    ) -> GraphicsResult<()> {
        let pixel_thickness = transform_distance(self.thickness * ctx.ratio, xform);
        let gapped = LegGap::split_path_with_gaps(&self.path, self.gaps.as_deref());
        let pen = GraphicsKey::new();
        g.create_pen_brush(pen, brush, pixel_thickness, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        for p in gapped {
            if p.draw_transformed(g, pen, xform).is_err() {
                break;
            }
        }
        Ok(())
    }

    pub(super) fn highlight_bounds(&self) -> RectangleF {
        let mut bounds = self.path.bounding_box();
        bounds.inflate(self.thickness * 5.0, self.thickness * 5.0);
        bounds
    }

    pub(super) fn offset(&mut self, dx: f32, dy: f32) {
        let mut m = Matrix::new();
        m.translate(dx, dy);
        self.path = self.path.transform(&m);
    }

    pub(super) fn move_handle(&mut self, old_handle: PointF, new_handle: PointF) {
        let old_path = self.path.clone();
        let mut points = self.path.points().to_vec();
        let kinds = self.path.point_kinds().to_vec();
        let range = if self.handles_on_ends() { 0..points.len() } else { 1..points.len().saturating_sub(1) };
        let mut found = false;
        for i in range {
            if !found && points[i] == old_handle {
                points[i] = new_handle;
                found = true;
            }
        }
        if found {
            if let Ok(path) = SymPath::with_kinds(&points, &kinds) {
                self.path = path;
            }
            // Update the gaps for the new path.
            if self.gaps.is_some() {
                self.gaps = LegGap::move_gaps_to_new_path(self.gaps.as_deref(), &old_path, &self.path);
            }
        } else {
            // The handle may be on the gaps.
            if let Some(gaps) = &self.gaps {
                self.gaps = Some(LegGap::move_start_stop_point(&self.path, gaps, old_handle, new_handle));
            }
            if let Some(gaps) = &self.movable_gaps {
                self.movable_gaps = Some(LegGap::move_start_stop_point(&self.path, gaps, old_handle, new_handle));
            }
        }
    }

    pub(super) fn create_sym_def(
        &self,
        ctx: &Ctx<'_>,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower: &Arc<SymColor>,
        dict: &SymDefDict,
    ) -> Result<SymDefHandle, CourseObjError> {
        let normal_width = nca::LINE_THICKNESS * ctx.ratio * ctx.appearance.line_width;
        let (symdef, icon) = match &self.kind {
            LineKind::Leg => (
                LineSymDef::new(
                    "Line",
                    "704",
                    Some(Arc::clone(lower)),
                    normal_width,
                    LineJoinMode::Bevel,
                    LineCapMode::Flat,
                ),
                ImageResource::LineOcadToolbox,
            ),
            LineKind::FlaggedLeg => {
                // The marked route uses the upper purple.
                let mut symdef = LineSymDef::new(
                    "Marked route",
                    "705",
                    Some(Arc::clone(sym_color)),
                    normal_width,
                    LineJoinMode::Bevel,
                    LineCapMode::Flat,
                );
                let dash = 2.0 * ctx.ratio;
                symdef.set_dash_info(DashInfo {
                    dash_length: dash,
                    first_dash_length: dash,
                    last_dash_length: dash,
                    gap_length: 0.5 * ctx.ratio,
                    min_gaps: 1,
                    ..DashInfo::default()
                })?;
                (symdef, ImageResource::DashedLineOcadToolbox)
            }
            LineKind::TopologyLeg => (
                LineSymDef::new(
                    "Line",
                    "704",
                    Some(Arc::clone(lower)),
                    TOPOLOGY_LINE_THICKNESS * ctx.ratio,
                    LineJoinMode::Round,
                    LineCapMode::Flat,
                ),
                ImageResource::LineOcadToolbox,
            ),
            LineKind::Boundary => (
                LineSymDef::new(
                    "Uncrossable boundary",
                    "707",
                    Some(Arc::clone(lower)),
                    boundary_width(ctx.appearance) * ctx.ratio * ctx.appearance.line_width,
                    LineJoinMode::Miter,
                    LineCapMode::Flat,
                ),
                ImageResource::LineOcadToolbox,
            ),
            LineKind::LineSpecial { color, line_kind, line_width, gap_size, dash_size } => {
                let symbol_color = if color.kind == ColorKind::LowerPurple { lower } else { sym_color };
                return create_line_special_sym_def(
                    map,
                    dict,
                    symbol_color,
                    *line_kind,
                    *line_width,
                    *gap_size,
                    *dash_size,
                    LineJoinMode::Bevel,
                    LineCapMode::Flat,
                );
            }
        };
        add_symdef(map, dict, SymDefHandle::Line(Arc::new(symdef)), Some(icon))
    }
}
