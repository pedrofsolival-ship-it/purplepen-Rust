//! The objects that span an area (`AreaCourseObj` and its subclasses): out-of-bounds, dangerous, temporary
//! construction and white-out areas.

use super::{CourseObj, CourseObjError, Ctx, Shape, SymDefDict, add_symdef, highlight_fill_color};
use crate::appearance::normal_course_appearance as nca;
use crate::event_db::{CourseAppearance, Special};
use crate::geometry::{PointF, RectangleF};
use crate::image_resources::ImageResource;
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::sym_path::{PointKind as PK, SymPath, SymPathWithHoles};
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::Map;
use pp_map::sym_def::{AreaSymDef, HatchInfo, LineSymDef, RotateMode, SymDefHandle};
use pp_map::symbol::AreaSymbol;
use std::sync::Arc;

/// The kinds of area objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AreaKind {
    /// An out-of-bounds area (`OOBCourseObj`).
    Oob,
    /// A dangerous area (`DangerousCourseObj`).
    Dangerous,
    /// A temporary construction (`TempConstructionCourseObj`).
    TempConstruction,
    /// A white-out area (`WhiteOutCourseObj`).
    WhiteOut,
}

impl AreaKind {
    /// The C# class name without `CourseObj`.
    pub fn type_name(&self) -> &'static str {
        match self {
            AreaKind::Oob => "OOB",
            AreaKind::Dangerous => "Dangerous",
            AreaKind::TempConstruction => "TempConstruction",
            AreaKind::WhiteOut => "WhiteOut",
        }
    }
}

/// An object that spans an area (`AreaCourseObj`).
#[derive(Debug, Clone)]
pub struct AreaObj {
    /// The closed path of the area (`path`).
    pub path: SymPathWithHoles,
    /// The kind.
    pub kind: AreaKind,
}

impl PartialEq for AreaObj {
    /// `AreaCourseObj.Equals`: the path (the kind is compared with the type).
    fn eq(&self, other: &AreaObj) -> bool {
        self.path == other.path
    }
}

impl CourseObj {
    /// The common area constructor (`AreaCourseObj(...)`): a final point equal to the first is synthesized when
    /// needed to close the path. An error for fewer than two points (C# throws).
    fn area(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        pts: &[PointF],
        kind: AreaKind,
    ) -> Result<CourseObj, CourseObjError> {
        let mut pts = pts.to_vec();
        let mut synthesized = false;
        if let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied())
            && last != first
        {
            pts.push(first);
            synthesized = true;
        }
        let kinds = vec![PK::Normal; pts.len()];
        let path = SymPath::with_flags_synthesized(&pts, &kinds, None, synthesized)?;
        let obj = AreaObj { path: SymPathWithHoles::new(path, None), kind };
        Ok(CourseObj::from_parts(Id::none(), Id::none(), special_id, ratio, appearance, Shape::Area(obj)))
    }

    /// An out-of-bounds area (`new OOBCourseObj(specialId, courseObjRatio, appearance, pts)`).
    pub fn oob(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        pts: &[PointF],
    ) -> Result<CourseObj, CourseObjError> {
        CourseObj::area(special_id, ratio, appearance, pts, AreaKind::Oob)
    }

    /// A dangerous area (`new DangerousCourseObj(...)`).
    pub fn dangerous(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        pts: &[PointF],
    ) -> Result<CourseObj, CourseObjError> {
        CourseObj::area(special_id, ratio, appearance, pts, AreaKind::Dangerous)
    }

    /// A temporary construction (`new TempConstructionCourseObj(...)`).
    pub fn temp_construction(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        pts: &[PointF],
    ) -> Result<CourseObj, CourseObjError> {
        CourseObj::area(special_id, ratio, appearance, pts, AreaKind::TempConstruction)
    }

    /// A white-out area (`new WhiteOutCourseObj(...)`).
    pub fn white_out(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        pts: &[PointF],
    ) -> Result<CourseObj, CourseObjError> {
        CourseObj::area(special_id, ratio, appearance, pts, AreaKind::WhiteOut)
    }
}

/// A hatching of a color.
fn hatch(color: &Arc<SymColor>, width: f32, spacing: f32, angle: f32) -> HatchInfo {
    HatchInfo {
        hatch_color: Arc::clone(color),
        hatch_width: width,
        hatch_spacing: spacing,
        hatch_offset: 0.0,
        hatch_angle: angle,
        hatch_rotate_mode: RotateMode::default(),
    }
}

impl AreaObj {
    /// The handles: all points but the last, which repeats the first (`GetHandles`).
    pub(super) fn get_handles(&self) -> Vec<PointF> {
        let points = self.path.main_path().points();
        points[..points.len().saturating_sub(1)].to_vec()
    }

    /// Adds the area symbol (`AddToMap(map, symdef)`).
    pub(super) fn add_symbol(&self, map: &mut Map, symdef: &SymDefHandle) -> Result<(), CourseObjError> {
        let SymDefHandle::Area(def) = symdef else {
            return Err(CourseObjError("An area object needs an area symbol definition".to_string()));
        };
        map.add_symbol(Box::new(AreaSymbol::new(Arc::clone(def), self.path.clone(), 0.0, PointF::default())))?;
        Ok(())
    }

    pub(super) fn distance_from_point(&self, pt: PointF) -> f64 {
        if self.path.is_inside(pt) {
            return 0.0;
        }
        f64::from(self.path.main_path().distance_from_point(pt).0)
    }

    /// Draws the boundary and the 25 % transparent interior (the brush itself when erasing).
    pub(super) fn highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
        erasing: bool,
    ) -> GraphicsResult<()> {
        let pen = GraphicsKey::new();
        g.create_pen_brush(pen, brush, 2.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
        self.path.draw_transformed(g, pen, xform)?;
        let fill_brush = if erasing {
            brush
        } else {
            let key = GraphicsKey::new();
            g.create_solid_brush(key, highlight_fill_color())?;
            key
        };
        self.path.fill_transformed(g, fill_brush, xform)
    }

    pub(super) fn highlight_bounds(&self, ctx: &Ctx<'_>) -> RectangleF {
        let mut bounds = self.path.bounding_box();
        if self.kind == AreaKind::TempConstruction {
            let thickness = 0.1 * ctx.ratio;
            bounds.inflate(thickness * 5.0, thickness * 5.0);
        }
        bounds
    }

    pub(super) fn offset(&mut self, dx: f32, dy: f32) {
        let mut m = Matrix::new();
        m.translate(dx, dy);
        self.path = self.path.transform(&m);
    }

    /// Moves every point equal to the old handle (`MoveHandle`); the synthesized flag of the last point is lost,
    /// as in C#.
    pub(super) fn move_handle(&mut self, old_handle: PointF, new_handle: PointF) {
        let mut points = self.path.main_path().points().to_vec();
        let kinds = self.path.main_path().point_kinds().to_vec();
        for pt in points.iter_mut() {
            if *pt == old_handle {
                *pt = new_handle;
            }
        }
        if let Ok(path) = SymPath::with_kinds(&points, &kinds) {
            self.path = SymPathWithHoles::new(path, None);
        }
    }

    pub(super) fn create_sym_def(
        &self,
        ctx: &Ctx<'_>,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        dict: &SymDefDict,
    ) -> Result<SymDefHandle, CourseObjError> {
        let r = ctx.ratio;
        let std2000 = ctx.appearance.map_standard == "2000";
        match self.kind {
            AreaKind::Oob => {
                // OOB in the upper purple.
                let mut symdef = AreaSymDef::new("Out-of-bounds area", "709", None, None);
                let icon = if std2000 {
                    symdef.add_hatching(hatch(sym_color, 0.25 * r, 0.6 * r, 90.0))?;
                    ImageResource::OobOcadToolbox
                } else {
                    symdef.add_hatching(hatch(sym_color, 0.2 * r, 1.2 * r, 45.0))?;
                    symdef.add_hatching(hatch(sym_color, 0.2 * r, 1.2 * r, 135.0))?;
                    ImageResource::DangerousOcadToolbox
                };
                add_symdef(map, dict, SymDefHandle::Area(Arc::new(symdef)), Some(icon))
            }
            AreaKind::Dangerous => {
                // Dangerous area in the upper purple.
                let mut symdef = AreaSymDef::new("Dangerous area", "710", None, None);
                let (spacing, width) = if std2000 { (0.6 * r, 0.25 * r) } else { (1.2 * r, 0.2 * r) };
                symdef.add_hatching(hatch(sym_color, width, spacing, 45.0))?;
                symdef.add_hatching(hatch(sym_color, width, spacing, 135.0))?;
                add_symdef(map, dict, SymDefHandle::Area(Arc::new(symdef)), Some(ImageResource::DangerousOcadToolbox))
            }
            AreaKind::TempConstruction => {
                // The boundary is in the upper purple, the area 50 % purple at the same level.
                let purple50 = purple_50_percent(map, sym_color)?;
                let border = Arc::new(LineSymDef::new(
                    "Temporary construction border",
                    "714.1",
                    Some(Arc::clone(sym_color)),
                    0.1 * r,
                    LineJoinMode::Miter,
                    LineCapMode::Flat,
                ));
                add_symdef(
                    map,
                    dict,
                    SymDefHandle::Line(border.clone()),
                    Some(ImageResource::ConstructionBoundaryOcadToolbox),
                )?;
                let symdef = AreaSymDef::new("Temporary construction", "714", Some(purple50), Some(border));
                add_symdef(
                    map,
                    dict,
                    SymDefHandle::Area(Arc::new(symdef)),
                    Some(ImageResource::ConstructionOcadToolbox),
                )
            }
            AreaKind::WhiteOut => Err(CourseObjError("should never be called".to_string())),
        }
    }
}

/// The 50 % purple of the map: the color of that name, or a new one directly below the purple with half its CMYK
/// values and the same overprint (`GetPurple50Percent`).
fn purple_50_percent(map: &mut Map, purple: &Arc<SymColor>) -> Result<Arc<SymColor>, CourseObjError> {
    let colors = map.all_colors();
    if let Some(color) = colors.iter().find(|c| c.name() == Some(nca::PURPLE_50_COLOR_NAME)) {
        return Ok(Arc::clone(color));
    }
    let (c, m, y, k) = purple.get_cmyk().unwrap_or((0.0, 0.0, 0.0, 0.0));
    let index = colors
        .iter()
        .position(|color| Arc::ptr_eq(color, purple))
        .ok_or_else(|| CourseObjError("The purple color is not in the map".to_string()))?;
    Ok(map.add_color_at_index(
        index,
        Some(nca::PURPLE_50_COLOR_NAME.to_string()),
        nca::PURPLE_50_OCAD_ID,
        c / 2.0,
        m / 2.0,
        y / 2.0,
        k / 2.0,
        purple.overprint(),
    )?)
}
