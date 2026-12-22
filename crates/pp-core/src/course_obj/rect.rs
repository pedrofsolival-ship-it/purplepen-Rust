//! The rectangular objects (`RectCourseObj` and its subclasses): rectangle and ellipse specials, description
//! blocks and images, the last two keeping their aspect ratio when resized (`AspectPreservingRectCourseObj`).

use super::line::{add_line_symbols, create_line_special_sym_def};
use super::{
    CourseObj, CourseObjError, Ctx, MapRenderOptions, ObjSymDefKey, Shape, SpecialColorKey, SymDefDict, SymDefDictKey,
    f2, highlight_fill_color, rect_handles, rt,
};
use crate::event_db::{CourseAppearance, LineKind as SpecialLineKind, Special};
use crate::geometry::{PointF, RectangleF, SizeF, rect_center, rect_from_points, transform_rectangle};
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::special_color::{ColorKind, SpecialColor};
use crate::sym_path::SymPath;
use pp_graphics::color::Color;
use pp_graphics::graphics_bitmap_format::GraphicsBitmapFormat;
use pp_graphics::graphics_target::{
    BitmapGraphicsTarget, ColorConverter, GraphicsBitmap, GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::{FileKind, FileLoader, Map, TemplateInfo};
use pp_map::sym_def::SymDefHandle;
use pp_map::symbol::ImageBitmapSymbol;
use std::fmt;
use std::sync::Arc;

/// The description renderer seen by the description object (the part of `DescriptionRenderer` that
/// `DescriptionCourseObj` uses). Implemented by [`crate::description_renderer::DescriptionRenderer`] (batch 16b);
/// tests may implement it with doubles.
pub trait DescriptionRendererSeam: Send + Sync + fmt::Debug {
    /// A copy of the renderer (`Clone`).
    fn clone_box(&self) -> Box<dyn DescriptionRendererSeam>;
    /// The renderer as `Any`, so that [`DescriptionRendererSeam::same_description`] can compare two renderers of
    /// the same type.
    fn as_any(&self) -> &dyn std::any::Any;
    /// The size of the rendered description (`Measure`).
    fn measure(&self) -> SizeF;
    /// The number of columns (`NumberOfColumns`).
    fn number_of_columns(&self) -> i32;
    /// Sets the number of columns.
    fn set_number_of_columns(&mut self, value: i32);
    /// The cell size (`CellSize`).
    fn cell_size(&self) -> f32;
    /// Sets the cell size.
    fn set_cell_size(&mut self, value: f32);
    /// The margin (`Margin`).
    fn margin(&self) -> f32;
    /// Sets the margin.
    fn set_margin(&mut self, value: f32);
    /// The width of a column (`ColumnWidth`).
    fn column_width(&self) -> f32;
    /// The gap between columns (`ColumnGap`).
    fn column_gap(&self) -> f32;
    /// The length of a column in cells (`ColumnLengthInCells`).
    fn column_length_in_cells(&self) -> f32;
    /// The number of lines of the description (`Description.Length`).
    fn description_len(&self) -> usize;
    /// Whether the kind, the number of columns, the H column of score courses and every line of the
    /// description are equal (the comparisons of `DescriptionCourseObj.Equals`).
    fn same_description(&self, other: &dyn DescriptionRendererSeam) -> bool;
    /// Renders the description into a map at a top left location (`RenderToMap`).
    fn render_to_map(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        location: PointF,
        dict: &mut SymDefDict,
    ) -> Result<(), CourseObjError>;
}

impl Clone for Box<dyn DescriptionRendererSeam> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// A rectangle or ellipse special (`RectSpecialCourseObj`).
#[derive(Debug, Clone, PartialEq)]
pub struct RectSpecialObj {
    /// An ellipse instead of a rectangle (`isEllipse`).
    pub is_ellipse: bool,
    /// The color (`color`).
    pub color: SpecialColor,
    /// Single, double or dashed (`lineKind`).
    pub line_kind: SpecialLineKind,
    /// The width of a line (`lineWidth`).
    pub line_width: f32,
    /// The corner radius of a rectangle (`cornerRadius`).
    pub corner_radius: f32,
    /// The gap between double lines or dashes (`gapSize`).
    pub gap_size: f32,
    /// The length of the dashes (`dashSize`).
    pub dash_size: f32,
}

/// An image (`ImageCourseObj`).
#[derive(Clone)]
pub struct ImageObj {
    /// The name of the image (`imageName`).
    pub image_name: String,
    /// The bitmap, shared (`imageBitmap`).
    pub image_bitmap: Arc<dyn GraphicsBitmap>,
    /// The aspect to keep, width / height (`aspect`).
    aspect: f32,
}

impl fmt::Debug for ImageObj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageObj")
            .field("image_name", &self.image_name)
            .field("pixel_size", &(self.image_bitmap.pixel_width(), self.image_bitmap.pixel_height()))
            .field("aspect", &self.aspect)
            .finish()
    }
}

/// The kinds of rectangular objects.
#[derive(Debug, Clone)]
pub enum RectKind {
    /// A rectangle or ellipse special (`RectSpecialCourseObj`).
    Special(RectSpecialObj),
    /// A description block (`DescriptionCourseObj`).
    Description(DescriptionObj),
    /// An image (`ImageCourseObj`).
    Image(ImageObj),
}

impl RectKind {
    /// The C# class name without `CourseObj`.
    pub fn type_name(&self) -> &'static str {
        match self {
            RectKind::Special(_) => "RectSpecial",
            RectKind::Description(_) => "Description",
            RectKind::Image(_) => "Image",
        }
    }
}

/// A description block (`DescriptionCourseObj`).
#[derive(Debug, Clone)]
pub struct DescriptionObj {
    /// The renderer that holds the description (`renderer`); cloned with the object.
    pub renderer: Box<dyn DescriptionRendererSeam>,
    /// The angles of the aspect closest to each number of columns (`aspectAnglesByColumns`).
    aspect_angles_by_columns: Vec<f32>,
    /// The aspect to keep, width / height (`aspect`).
    aspect: f32,
}

/// A rectangular object (`RectCourseObj`).
#[derive(Debug, Clone)]
pub struct RectObj {
    /// The rectangle (`rect`), inverted (y up).
    pub rect: RectangleF,
    /// The kind and its fields.
    pub kind: RectKind,
}

impl PartialEq for RectObj {
    /// `RectCourseObj.Equals` with the overrides: the rectangle, and the fields of a special, the description of
    /// a description block, the name and bitmap (by reference) of an image.
    fn eq(&self, other: &RectObj) -> bool {
        let kind_equal = match (&self.kind, &other.kind) {
            (RectKind::Special(a), RectKind::Special(b)) => a == b,
            (RectKind::Description(a), RectKind::Description(b)) => a.renderer.same_description(b.renderer.as_ref()),
            (RectKind::Image(a), RectKind::Image(b)) => {
                a.image_name == b.image_name && Arc::ptr_eq(&a.image_bitmap, &b.image_bitmap)
            }
            _ => false,
        };
        kind_equal && self.rect == other.rect
    }
}

/// The aspect of a rectangle, 1 for no height.
fn aspect_of(rect: RectangleF) -> f32 {
    if rect.height != 0.0 { rect.width / rect.height } else { 1.0 }
}

impl CourseObj {
    /// A rectangle or ellipse special (`new RectSpecialCourseObj(specialId, appearance, isEllipse, color,
    /// lineKind, lineWidth, cornerRadius, gapSize, dashSize, rect)`); its scale ratio is 1.
    #[allow(clippy::too_many_arguments)]
    pub fn rect_special(
        special_id: Id<Special>,
        appearance: &CourseAppearance,
        is_ellipse: bool,
        color: SpecialColor,
        line_kind: SpecialLineKind,
        line_width: f32,
        corner_radius: f32,
        gap_size: f32,
        dash_size: f32,
        rect: RectangleF,
    ) -> CourseObj {
        let kind = RectKind::Special(RectSpecialObj {
            is_ellipse,
            color,
            line_kind,
            line_width,
            corner_radius,
            gap_size,
            dash_size,
        });
        CourseObj::from_parts(Id::none(), Id::none(), special_id, 1.0, appearance, Shape::Rect(RectObj { rect, kind }))
    }

    /// An image between two corner locations (`new ImageCourseObj(specialId, courseObjRatio, appearance,
    /// locations, imageName, imageBitmap)`).
    pub fn image(
        special_id: Id<Special>,
        ratio: f32,
        appearance: &CourseAppearance,
        locations: [PointF; 2],
        image_name: &str,
        image_bitmap: Arc<dyn GraphicsBitmap>,
    ) -> CourseObj {
        let rect = rect_from_points(locations[0].x, locations[0].y, locations[1].x, locations[1].y);
        let kind =
            RectKind::Image(ImageObj { image_name: image_name.to_string(), image_bitmap, aspect: aspect_of(rect) });
        CourseObj::from_parts(
            Id::none(),
            Id::none(),
            special_id,
            ratio,
            appearance,
            Shape::Rect(RectObj { rect, kind }),
        )
    }

    /// A description block (`new DescriptionCourseObj(specialId, topLeft, cellSize, symbolDB, description, kind,
    /// columnHScore, numColumns)`). The renderer holds the description, its kind and the H column; this sets its
    /// margin (a twentieth of the cell size), cell size and number of columns. Deviation: the rectangle is
    /// measured with the H column of the renderer (the C# measures with a fresh renderer without it).
    pub fn description(
        special_id: Id<Special>,
        top_left: PointF,
        cell_size: f32,
        mut renderer: Box<dyn DescriptionRendererSeam>,
        num_columns: i32,
    ) -> CourseObj {
        renderer.set_margin(cell_size / 20.0); // about the thickness of the thick lines
        renderer.set_cell_size(cell_size);
        renderer.set_number_of_columns(num_columns);
        let size = renderer.measure();
        let rect = RectangleF::new(top_left.x, top_left.y - size.height, size.width, size.height);
        let aspect_angles_by_columns = compute_aspect_angles(renderer.as_mut());
        let kind =
            RectKind::Description(DescriptionObj { renderer, aspect_angles_by_columns, aspect: aspect_of(rect) });
        CourseObj::from_parts(
            Id::none(),
            Id::none(),
            special_id,
            1.0,
            &CourseAppearance::default(),
            Shape::Rect(RectObj { rect, kind }),
        )
    }
}

/// The angle of the aspect for each number of columns from 1 to the maximum (`ComputeAspectAngles`).
fn compute_aspect_angles(renderer: &mut dyn DescriptionRendererSeam) -> Vec<f32> {
    let num_columns = renderer.number_of_columns();
    let max_columns = ((renderer.description_len() as i32 - 1) / 4).max(1);
    let mut angles = vec![0.0f32; max_columns as usize + 1];
    for i in 1..=max_columns {
        renderer.set_number_of_columns(i);
        let size = renderer.measure();
        angles[i as usize] = f64::from(size.height).atan2(f64::from(size.width)) as f32;
    }
    renderer.set_number_of_columns(num_columns);
    angles
}

impl DescriptionObj {
    /// The number of columns closest to the aspect of a size (`BestNumberOfColumns`).
    fn best_number_of_columns(&self, size: SizeF) -> i32 {
        let aspect_angle = f64::from(size.height).atan2(f64::from(size.width)) as f32;
        let angles = &self.aspect_angles_by_columns;
        let mut best_diff = (angles.get(1).copied().unwrap_or(0.0) - aspect_angle).abs();
        let mut best = 1;
        for (i, angle) in angles.iter().enumerate().skip(2) {
            let diff = (angle - aspect_angle).abs();
            if diff < best_diff {
                best_diff = diff;
                best = i as i32;
            }
        }
        best
    }
}

/// Draws a rectangle with a 25 % transparent interior (the brush itself when erasing) and a boundary
/// (`DrawBorderedRectangle`).
pub(crate) fn draw_bordered_rectangle(
    g: &mut dyn GraphicsTarget,
    xform: &Matrix,
    rect_to_draw: RectangleF,
    brush: GraphicsKey,
    erasing: bool,
) -> GraphicsResult<()> {
    let xformed = transform_rectangle(xform, rect_to_draw);
    let fill_brush = if erasing {
        brush
    } else {
        let key = GraphicsKey::new();
        g.create_solid_brush(key, highlight_fill_color())?;
        key
    };
    g.fill_rectangle(fill_brush, xformed)?;
    let pen = GraphicsKey::new();
    g.create_pen_brush(pen, brush, 2.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
    g.draw_rectangle(pen, xformed)
}

/// Adjusts a rectangle to keep an aspect, depending on how it was dragged
/// (`AspectPreservingRectCourseObj.RectangleUpdating`).
#[allow(clippy::too_many_arguments)]
fn preserve_aspect(
    aspect: f32,
    new_rect: &mut RectangleF,
    drag_all: bool,
    drag_left: bool,
    drag_top: bool,
    drag_right: bool,
    drag_bottom: bool,
) {
    if drag_all {
        return;
    }
    let (mut left, mut right, mut top, mut bottom) =
        (new_rect.left(), new_rect.right(), new_rect.top(), new_rect.bottom());
    let mut adjust_width = false;
    let mut adjust_height = false;
    if !drag_top && !drag_bottom {
        adjust_height = true;
    } else if !drag_left && !drag_right {
        adjust_width = true;
    }
    if !adjust_width && !adjust_height {
        if aspect.abs() < 1.0 {
            adjust_width = true;
        } else {
            adjust_height = true;
        }
    }
    if adjust_height && aspect != 0.0 {
        // Adjust the height to match the width.
        let new_height = (right - left).abs() / aspect;
        if drag_bottom {
            bottom = if bottom > top { top + new_height } else { top - new_height };
        } else {
            top = if top < bottom { bottom - new_height } else { bottom + new_height };
        }
    } else if adjust_width {
        // Adjust the width to match the height.
        let new_width = (bottom - top).abs() * aspect;
        if drag_left {
            left = if left < right { right - new_width } else { right + new_width };
        } else {
            right = if right > left { left + new_width } else { left - new_width };
        }
    }
    *new_rect = rect_from_points(left, top, right, bottom);
}

impl RectObj {
    /// The full width of the line of a special, both lines of a double line included (`FullWidth`).
    fn full_width(s: &RectSpecialObj) -> f32 {
        if s.line_kind == SpecialLineKind::Double { s.line_width * 2.0 + s.gap_size } else { s.line_width }
    }

    /// The path of a special: an ellipse or a rounded rectangle (`CreateSymPath`).
    fn special_path(&self, s: &RectSpecialObj) -> SymPath {
        if s.is_ellipse {
            SymPath::create_ellipse_path(self.rect)
        } else {
            SymPath::create_rounded_rectangle(self.rect, s.corner_radius)
        }
    }

    /// The path of the border of the rectangle.
    fn border_path(&self) -> Option<SymPath> {
        let r = self.rect;
        SymPath::new(&[
            PointF::new(r.left(), r.top()),
            PointF::new(r.right(), r.top()),
            PointF::new(r.right(), r.bottom()),
            PointF::new(r.left(), r.bottom()),
            PointF::new(r.left(), r.top()),
        ])
        .ok()
    }

    /// The number of columns of a description block, 1 for the other kinds.
    pub fn number_of_columns(&self) -> i32 {
        if let RectKind::Description(d) = &self.kind { d.renderer.number_of_columns() } else { 1 }
    }

    /// The cell size of a description block, 0 for the other kinds (`CellSize`).
    pub fn cell_size(&self) -> f32 {
        if let RectKind::Description(d) = &self.kind { d.renderer.cell_size() } else { 0.0 }
    }

    pub(super) fn custom_color(&self) -> Option<SpecialColor> {
        if let RectKind::Special(s) = &self.kind { Some(s.color) } else { None }
    }

    pub(super) fn sym_def_key(&self) -> ObjSymDefKey {
        match &self.kind {
            RectKind::Special(s) => ObjSymDefKey::RectSpecial(
                SpecialColorKey::of(&s.color),
                s.line_kind,
                s.line_width.to_bits(),
                s.gap_size.to_bits(),
                s.dash_size.to_bits(),
            ),
            kind => ObjSymDefKey::Type(kind.type_name()),
        }
    }

    pub(super) fn get_handles(&self) -> Vec<PointF> {
        rect_handles(self.rect)
    }

    pub(super) fn distance_from_point(&self, pt: PointF) -> f64 {
        if let RectKind::Special(s) = &self.kind {
            let (dist, _) = self.special_path(s).distance_from_point(pt);
            return f64::from(dist - Self::full_width(s) / 2.0).max(0.0);
        }
        if self.rect.contains_point(pt) {
            return 0.0;
        }
        self.border_path().map_or(0.0, |path| f64::from(path.distance_from_point(pt).0))
    }

    pub(super) fn highlight_bounds(&self) -> RectangleF {
        let mut bounds = self.rect;
        if let RectKind::Special(s) = &self.kind {
            let w = Self::full_width(s);
            bounds.inflate(w / 2.0, w / 2.0);
        }
        bounds
    }

    pub(super) fn highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
        erasing: bool,
    ) -> GraphicsResult<()> {
        match &self.kind {
            RectKind::Special(s) => {
                let pen = GraphicsKey::new();
                let width = crate::geometry::transform_distance(Self::full_width(s), xform);
                g.create_pen_brush(pen, brush, width, LineCapMode::Flat, LineJoinMode::Miter, 10.0)?;
                self.special_path(s).transform(xform).draw(g, pen)
            }
            RectKind::Description(d) if d.renderer.number_of_columns() != 1 => {
                let mut column = self.rect;
                column.width = d.renderer.column_width() + d.renderer.margin() * 2.0;
                for _ in 0..d.renderer.number_of_columns() {
                    draw_bordered_rectangle(g, xform, column, brush, erasing)?;
                    column.x += d.renderer.column_width() + d.renderer.column_gap();
                }
                Ok(())
            }
            _ => draw_bordered_rectangle(g, xform, self.rect, brush, erasing),
        }
    }

    pub(super) fn offset(&mut self, dx: f32, dy: f32) {
        let mut new_rect = self.rect;
        new_rect.offset(dx, dy);
        self.rectangle_updating(&mut new_rect, true, false, false, false, false);
        self.rect = new_rect;
    }

    /// Moves a handle (`MoveHandle`); `keep_proportions` keeps the aspect of a rectangle or ellipse (not in the C#; images and
    /// descriptions always keep theirs).
    pub(super) fn move_handle_keeping(&mut self, old_handle: PointF, new_handle: PointF, keep_proportions: bool) {
        let aspect = aspect_of(self.rect);
        let handles = self.get_handles();
        let index = handles.iter().position(|h| *h == old_handle);
        let (mut left, mut top, mut right, mut bottom) =
            (self.rect.left(), self.rect.top(), self.rect.right(), self.rect.bottom());
        let (mut change_left, mut change_top, mut change_right, mut change_bottom) = (false, false, false, false);
        match index {
            Some(0) => (change_left, change_top) = (true, true),
            Some(1) => change_top = true,
            Some(2) => (change_right, change_top) = (true, true),
            Some(3) => change_left = true,
            Some(4) => change_right = true,
            Some(5) => (change_left, change_bottom) = (true, true),
            Some(6) => change_bottom = true,
            Some(7) => (change_right, change_bottom) = (true, true),
            _ => debug_assert!(false, "bad handle"),
        }
        if change_left {
            left = new_handle.x;
        }
        if change_top {
            top = new_handle.y;
        }
        if change_right {
            right = new_handle.x;
        }
        if change_bottom {
            bottom = new_handle.y;
        }
        let mut new_rect = rect_from_points(left, top, right, bottom);
        if left > right {
            std::mem::swap(&mut change_left, &mut change_right);
        }
        if top > bottom {
            std::mem::swap(&mut change_top, &mut change_bottom);
        }
        self.rectangle_updating(&mut new_rect, false, change_left, change_top, change_right, change_bottom);
        if keep_proportions && matches!(self.kind, RectKind::Special(_)) && aspect.is_finite() && aspect > 0.0 {
            preserve_aspect(aspect, &mut new_rect, false, change_left, change_top, change_right, change_bottom);
        }
        self.rect = new_rect;
    }

    /// The rectangle is about to change; the kind may adjust it (`RectangleUpdating`): images keep their aspect;
    /// description blocks pick the best number of columns, keep the aspect of that layout and fit the cell size.
    #[allow(clippy::too_many_arguments)]
    pub fn rectangle_updating(
        &mut self,
        new_rect: &mut RectangleF,
        drag_all: bool,
        drag_left: bool,
        drag_top: bool,
        drag_right: bool,
        drag_bottom: bool,
    ) {
        match &mut self.kind {
            RectKind::Special(_) => {}
            RectKind::Image(i) => {
                preserve_aspect(i.aspect, new_rect, drag_all, drag_left, drag_top, drag_right, drag_bottom);
            }
            RectKind::Description(d) => {
                let best = d.best_number_of_columns(new_rect.size());
                if best != d.renderer.number_of_columns() {
                    d.renderer.set_number_of_columns(best);
                    let size = d.renderer.measure();
                    d.aspect = size.width / size.height;
                }
                preserve_aspect(d.aspect, new_rect, drag_all, drag_left, drag_top, drag_right, drag_bottom);
                let cell = (new_rect.height - d.renderer.margin() * 2.0) / d.renderer.column_length_in_cells();
                d.renderer.set_cell_size(cell);
            }
        }
    }

    pub(super) fn fmt_fields(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let r = self.rect;
        write!(f, "rect:{{X={},Y={},Width={},Height={}}}", f2(r.x), f2(r.y), f2(r.width), f2(r.height))?;
        match &self.kind {
            RectKind::Special(s) => {
                if s.is_ellipse {
                    write!(f, "  ellipse")?;
                }
                // The C# writes the corner radius under "lineWidth" and the line width under "cornerRadius".
                write!(
                    f,
                    "  color:{}  lineKind:{:?}  lineWidth:{}  cornerRadius:{}  gapSize:{}  dashSize:{}",
                    s.color,
                    s.line_kind,
                    rt(s.corner_radius),
                    rt(s.line_width),
                    rt(s.gap_size),
                    rt(s.dash_size)
                )
            }
            RectKind::Description(d) if d.renderer.number_of_columns() > 1 => {
                write!(f, " columns:{}", d.renderer.number_of_columns())
            }
            _ => Ok(()),
        }
    }

    pub(super) fn create_sym_def(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower: &Arc<SymColor>,
        dict: &SymDefDict,
    ) -> Result<SymDefHandle, CourseObjError> {
        let RectKind::Special(s) = &self.kind else {
            return Err(CourseObjError("not supported".to_string()));
        };
        let symbol_color = if s.color.kind == ColorKind::LowerPurple { lower } else { sym_color };
        create_line_special_sym_def(
            map,
            dict,
            symbol_color,
            s.line_kind,
            s.line_width,
            s.gap_size,
            s.dash_size,
            LineJoinMode::Miter,
            LineCapMode::Flat,
        )
    }

    pub(super) fn add_symbol(&self, map: &mut Map, symdef: &SymDefHandle) -> Result<(), CourseObjError> {
        let RectKind::Special(s) = &self.kind else {
            return Err(CourseObjError("not supported".to_string()));
        };
        add_line_symbols(map, symdef, [self.special_path(s)])
    }

    /// The `AddToMap` overrides of description blocks (the renderer) and images (a template or a layout bitmap).
    pub(super) fn add_to_map_special(
        &self,
        ctx: &Ctx<'_>,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        options: &MapRenderOptions,
        dict: &mut SymDefDict,
        rotation: f32,
    ) -> Result<(), CourseObjError> {
        match &self.kind {
            RectKind::Description(d) => {
                d.renderer.render_to_map(map, sym_color, PointF::new(self.rect.left(), self.rect.bottom()), dict)
            }
            RectKind::Image(i) => {
                let center = rect_center(self.rect);
                if options.render_images_as_templates {
                    let dpi = (25.4 * i.image_bitmap.pixel_width() as f32) / self.rect.width;
                    // Above the map (`drawAboveMap`): below it, the areas of the map would hide the image.
                    let mut template = TemplateInfo::new(Some(i.image_name.clone()), center, dpi, rotation, true);
                    template.draw_above_map = true;
                    let mut templates = vec![template];
                    templates.extend(map.templates());
                    map.set_templates(Some(templates));
                } else {
                    // An image symbol of the layout layer: OCAD 11+ only, but layered above the white-out.
                    let Some(SymDefHandle::Image(layout)) = dict.get(&SymDefDictKey::Layout).cloned() else {
                        return Err(CourseObjError("The layout definition is missing".to_string()));
                    };
                    let loader: Arc<dyn FileLoader> = Arc::new(ImageLoader {
                        image_name: i.image_name.clone(),
                        image_bitmap: Arc::clone(&i.image_bitmap),
                    });
                    let symbol = ImageBitmapSymbol::new(
                        layout,
                        Some(i.image_name.clone()),
                        center,
                        self.rect.width / i.image_bitmap.pixel_width() as f32,
                        self.rect.height / i.image_bitmap.pixel_height() as f32,
                        None,
                        true,
                        ctx.special_id.id,
                        Some(loader),
                    );
                    map.add_symbol(Box::new(symbol))?;
                }
                Ok(())
            }
            RectKind::Special(_) => Err(CourseObjError("not supported".to_string())),
        }
    }
}

/// Gives the bitmap of an image to the map by its name (`ImageCourseObj.ImageLoader`).
struct ImageLoader {
    /// The name of the image.
    image_name: String,
    /// The bitmap.
    image_bitmap: Arc<dyn GraphicsBitmap>,
}

impl fmt::Debug for ImageLoader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageLoader").field("image_name", &self.image_name).finish_non_exhaustive()
    }
}

impl ImageLoader {
    /// Whether a path names the image (case-insensitive).
    fn is_image(&self, path: &str) -> bool {
        path.to_lowercase() == self.image_name.to_lowercase()
    }
}

impl FileLoader for ImageLoader {
    fn check_file_kind(&self, path: &str) -> FileKind {
        if self.is_image(path) { FileKind::OtherFile } else { FileKind::DoesntExist }
    }

    fn load_bitmap(&self, path: &str, _is_template: bool) -> Option<Box<dyn GraphicsBitmap>> {
        if self.is_image(path) { Some(Box::new(SharedBitmap(Arc::clone(&self.image_bitmap)))) } else { None }
    }

    fn load_bitmap_from_data(&self, _data: &[u8]) -> Option<Box<dyn GraphicsBitmap>> {
        None
    }

    fn load_map(&self, _path: &str, _referencing_map: &Map) -> Option<Map> {
        None
    }

    fn search_for_file(&self, path: &str) -> Option<String> {
        if self.is_image(path) {
            Some(std::path::absolute(path).map_or_else(|_| path.to_string(), |p| p.to_string_lossy().into_owned()))
        } else {
            None
        }
    }
}

/// A shared bitmap handed out as a box (the C# returns the same object). Deviation: the resolution setters do
/// nothing, and a graphics target is only given on a copy (`copy_bits`).
struct SharedBitmap(Arc<dyn GraphicsBitmap>);

impl GraphicsBitmap for SharedBitmap {
    fn disposed(&self) -> bool {
        self.0.disposed()
    }
    fn pixel_width(&self) -> i32 {
        self.0.pixel_width()
    }
    fn pixel_height(&self) -> i32 {
        self.0.pixel_height()
    }
    fn must_copy_bits_for_graphics_target(&self) -> bool {
        true
    }
    fn horizontal_resolution(&self) -> f64 {
        self.0.horizontal_resolution()
    }
    fn set_horizontal_resolution(&mut self, _value: f64) {}
    fn vertical_resolution(&self) -> f64 {
        self.0.vertical_resolution()
    }
    fn set_vertical_resolution(&mut self, _value: f64) {}
    fn get_original_format(&self) -> GraphicsBitmapFormat {
        self.0.get_original_format()
    }
    fn get_pixel(&self, x: i32, y: i32) -> GraphicsResult<Color> {
        self.0.get_pixel(x, y)
    }
    fn crop(&self, x: i32, y: i32, width: i32, height: i32) -> GraphicsResult<Box<dyn GraphicsBitmap>> {
        self.0.crop(x, y, width, height)
    }
    fn write_to_stream(
        &self,
        format: GraphicsBitmapFormat,
        stream: &mut Vec<u8>,
        quality: i32,
    ) -> GraphicsResult<bool> {
        self.0.write_to_stream(format, stream, quality)
    }
    fn get_graphics_target(
        &mut self,
        copy_bits: bool,
        color_converter: Option<Arc<dyn ColorConverter>>,
    ) -> GraphicsResult<Box<dyn BitmapGraphicsTarget>> {
        if !copy_bits {
            return Err(GraphicsError::InvalidOperation("A shared bitmap must be copied to draw on it".to_string()));
        }
        let mut copy = self.0.crop(0, 0, self.0.pixel_width(), self.0.pixel_height())?;
        copy.get_graphics_target(true, color_converter)
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        self.0.as_any()
    }
}
