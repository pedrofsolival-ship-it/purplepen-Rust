//! The objects of a rendered course (`PurplePenCore/CourseObject.cs`, phase 3, batch 14): control circles, start
//! triangles, finish circles, legs with gaps, flagged legs, crossing points, codes and control numbers,
//! descriptions, map exchanges, the line, rectangle, text and image specials, boundaries, out-of-bounds and
//! dangerous areas, water and first aid points, and the topology objects.
//!
//! Each object knows how to draw its highlight (through the `pp-graphics` traits only), how far it is from a
//! point (hit testing), its handles and how they move, its bounds, its text dump, and how it adds itself to a map
//! as OCAD-like symbols (`AddToMap`, which creates and caches the symbol definitions).
//!
//! # Structure
//!
//! The C# class hierarchy (`CourseObj` with `PointCourseObj`, `LineCourseObj`, `AreaCourseObj`, `RectCourseObj`
//! and `TextCourseObj`, and their 27 leaves) is one struct, [`CourseObj`], holding the common fields of the C#
//! base class and a [`Shape`]: one enum variant per intermediate class ([`PointObj`], [`LineObj`], [`AreaObj`],
//! [`RectObj`], [`TextObj`]), each with the fields of that class and an enum of the leaves with their own fields.
//! The constructors of the leaves are the associated functions of [`CourseObj`] (`CourseObj::control`,
//! `CourseObj::leg`, ...). `GetType()` is [`CourseObj::type_name`].
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - `CourseLayer` is a newtype over its integer value ([`CourseLayer`]), as the C# casts integers to it.
//! - Equality (`Equals`) compares the circle gaps of point objects by value; the C# compares the array
//!   references, so two objects with distinct but equal gap arrays are unequal there.
//! - The text objects need the text metrics (`Services.TextMetricsProvider`): their constructors take an
//!   `Arc<dyn TextMetrics>`, kept in the object, and fail (`Err`) when the metrics fail (C# throws).
//! - `AddToMap` takes a [`SymDefDict`], the `Dictionary<object, SymDef>` of the C#, which also carries the bitmap
//!   loader of the toolbox icons (`ImageResources`); without a loader the definitions get no toolbox icon.
//! - The description object ([`DescriptionCourseObj`](RectKind::Description)) draws through the
//!   [`DescriptionRendererSeam`] trait, implemented by `DescriptionRenderer`
//!   ([`crate::description_renderer`], batch 16b).
//! - Drawing errors are returned (`GraphicsResult`); the C# lets the exceptions through, except in the leg
//!   highlight, which ignores them (kept).

mod area;
mod line;
mod point;
mod rect;
mod text;

pub use area::{AreaKind, AreaObj};
pub use line::{LineKind as LineObjKind, LineObj};
pub use point::{MapIssueRenderStyle, PointKind as PointObjKind, PointObj};
pub(crate) use rect::draw_bordered_rectangle;
pub use rect::{DescriptionRendererSeam, ImageObj, RectKind, RectObj, RectSpecialObj};
pub use text::{TextKind, TextObj, em_height_to_digit_height_ratio};

use crate::appearance::normal_course_appearance as nca;
use crate::color::{CmykColor, Color};
use crate::event_db::{ControlPoint, CourseAppearance, CourseControl, Special};
use crate::geometry::{PointF, RectangleF, transform_point};
use crate::image_resources::ImageResource;
use crate::matrix::{Matrix, MatrixOrder};
use crate::object_store::Id;
use crate::special_color::SpecialColor;
use pp_graphics::errors::MapUsageException;
use pp_graphics::graphics_target::{GraphicsBitmapLoader, GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::Map;
use pp_map::sym_def::{SymDef, SymDefHandle};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

// ---------------------------------------------------------------------------------------------------------------
// Small types
// ---------------------------------------------------------------------------------------------------------------

/// The layer of a course object in the map (`CourseLayer` of `CourseLayout.cs`). The lower the number, the higher
/// the layer: the main course is above all controls. Deviation: a newtype over the integer, since the C# code
/// computes layers (`OtherCourse1 + n`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CourseLayer(pub i32);

impl CourseLayer {
    /// For filtering to all layers (`All`).
    pub const ALL: CourseLayer = CourseLayer(-1);
    /// The main course in regular purple (`MainCourse`).
    pub const MAIN_COURSE: CourseLayer = CourseLayer(0);
    /// The descriptions in black (`Descriptions`).
    pub const DESCRIPTIONS: CourseLayer = CourseLayer(1);
    /// The first other course (`OtherCourse1`); there are [`CourseLayer::EXTRA_COURSE_COUNT`] of them.
    pub const OTHER_COURSE_1: CourseLayer = CourseLayer(2);
    /// The last other course (`OtherCourseMax`).
    pub const OTHER_COURSE_MAX: CourseLayer = CourseLayer(2 + CourseLayer::EXTRA_COURSE_COUNT - 1);
    /// The All Controls layer (`AllControls`).
    pub const ALL_CONTROLS: CourseLayer = CourseLayer(2 + CourseLayer::EXTRA_COURSE_COUNT);
    /// The All Variations layer in topology when viewing one variation (`AllVariations`).
    pub const ALL_VARIATIONS: CourseLayer = CourseLayer(3 + CourseLayer::EXTRA_COURSE_COUNT);
    /// For invisible objects such as the topology drop targets (`InvisibleObjects`).
    pub const INVISIBLE_OBJECTS: CourseLayer = CourseLayer(4 + CourseLayer::EXTRA_COURSE_COUNT);
    /// The number of layers (`Count`, `CourseLayout.LAYERCOUNT`).
    pub const COUNT: CourseLayer = CourseLayer(5 + CourseLayer::EXTRA_COURSE_COUNT);
    /// The number of other courses (`CourseLayout.EXTRACOURSECOUNT`).
    pub const EXTRA_COURSE_COUNT: i32 = 10;
}

/// Whether a start or finish highlight draws a cross-hair (`CrossHairOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CrossHairOptions {
    /// No cross-hair.
    #[default]
    NoCrossHair,
    /// A cross-hair at the location.
    HighlightCrossHair,
}

/// The predefined mouse pointer shapes (`PredefinedMousePointerShape` of `MousePointerShape.cs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PredefinedMousePointerShape {
    /// No pointer.
    None,
    /// The arrow (also `Default`).
    #[default]
    Arrow,
    /// Cross.
    Cross,
    /// Hand.
    Hand,
    /// Help.
    Help,
    /// I-beam.
    IBeam,
    /// No.
    No,
    /// Size all.
    SizeAll,
    /// Size north-east to south-west.
    SizeNESW,
    /// Size north to south.
    SizeNS,
    /// Size north-west to south-east.
    SizeNWSE,
    /// Size west to east.
    SizeWE,
    /// Up arrow.
    UpArrow,
    /// Wait.
    Wait,
    /// Move a handle.
    MoveHandle,
    /// Delete a handle.
    DeleteHandle,
    /// Drag with the hand.
    HandDrag,
}

/// A mouse pointer shape (`MousePointerShape`); only the predefined shapes are ported (the custom pointer is UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MousePointerShape {
    /// The predefined shape (`PredefinedShape`).
    pub predefined_shape: PredefinedMousePointerShape,
}

impl MousePointerShape {
    /// A pointer of a predefined shape.
    pub const fn new(predefined_shape: PredefinedMousePointerShape) -> MousePointerShape {
        MousePointerShape { predefined_shape }
    }
    /// `MousePointerShape.Default` (the arrow).
    pub const DEFAULT: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::Arrow);
    /// `MousePointerShape.Arrow`.
    pub const ARROW: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::Arrow);
    /// `MousePointerShape.Cross`.
    pub const CROSS: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::Cross);
    /// `MousePointerShape.SizeAll`.
    pub const SIZE_ALL: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::SizeAll);
    /// `MousePointerShape.DeleteHandle`.
    pub const DELETE_HANDLE: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::DeleteHandle);
    /// `MousePointerShape.MoveHandle`.
    pub const MOVE_HANDLE: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::MoveHandle);
    /// `MousePointerShape.SizeNESW`.
    pub const SIZE_NESW: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::SizeNESW);
    /// `MousePointerShape.SizeNS`.
    pub const SIZE_NS: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::SizeNS);
    /// `MousePointerShape.SizeNWSE`.
    pub const SIZE_NWSE: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::SizeNWSE);
    /// `MousePointerShape.SizeWE`.
    pub const SIZE_WE: MousePointerShape = MousePointerShape::new(PredefinedMousePointerShape::SizeWE);
}

/// The options of rendering a course to a map (`CourseLayout.MapRenderOptions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapRenderOptions {
    /// Images are rendered as templates instead of to the layout layer (OCAD 6 to 10) (`RenderImagesAsTemplates`).
    pub render_images_as_templates: bool,
    /// The lower colors are rendered below the white-out layer (upper/lower purple blending)
    /// (`LowerColorsBelowWhiteOut`).
    pub lower_colors_below_white_out: bool,
}

/// The error of adding an object to a map (the exceptions of the C# code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseObjError(pub String);

impl fmt::Display for CourseObjError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CourseObjError {}

impl From<MapUsageException> for CourseObjError {
    fn from(e: MapUsageException) -> CourseObjError {
        CourseObjError(e.message)
    }
}

impl From<GraphicsError> for CourseObjError {
    fn from(e: GraphicsError) -> CourseObjError {
        CourseObjError(e.to_string())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The symbol definition dictionary
// ---------------------------------------------------------------------------------------------------------------

/// A hashable form of a [`SpecialColor`] (kind and the bits of the custom CMYKA components).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpecialColorKey(crate::special_color::ColorKind, [u32; 5]);

impl SpecialColorKey {
    /// The key of a color.
    pub fn of(color: &SpecialColor) -> SpecialColorKey {
        let bits = color.custom_color.map_or([0; 5], |c| {
            [c.cyan.to_bits(), c.magenta.to_bits(), c.yellow.to_bits(), c.black.to_bits(), c.alpha.to_bits()]
        });
        SpecialColorKey(color.kind, bits)
    }
}

/// What identifies the symbol definition of an object (`SymDefKey()`): the type of the object by default, or the
/// fields that change the definition. Floats are kept as their bits (the C# struct equality of these keys).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ObjSymDefKey {
    /// The type of the object (`GetType()`).
    Type(&'static str),
    /// A map issue point with its render style.
    MapIssue(MapIssueRenderStyle),
    /// A crossing point with its stretch.
    Crossing(u32),
    /// A line special: color, line kind, line width, gap size, dash size.
    LineSpecial(SpecialColorKey, crate::event_db::LineKind, u32, u32, u32),
    /// A rectangle special: color, line kind, line width, gap size, dash size (another C# type than the line one).
    RectSpecial(SpecialColorKey, crate::event_db::LineKind, u32, u32, u32),
    /// A text object (all kinds share it): font name, effects, color, em height, outline width.
    Text(String, u32, SpecialColorKey, u32, u32),
}

/// A key of the symbol definition dictionary (`object` keys of the C# dictionary).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SymDefDictKey {
    /// The white-out area definition (`CourseLayout.KeyWhiteOut`).
    WhiteOut,
    /// The layout image definition (`CourseLayout.KeyLayout`).
    Layout,
    /// The definition of an object kind in a color (`Pair<short, object>(symColor.OcadId, SymDefKey())`).
    Object(i16, ObjSymDefKey),
    /// A key of another renderer, by name.
    Other(String),
    /// The point definition of a description symbol drawn by one map rendering of a description
    /// (`Pair<object, Symbol>(mapRenderer, symbol)` of `DescriptionRenderer`): the number of the rendering and the
    /// address of the shared symbol (`Arc::as_ptr`, the C# reference identity).
    DescriptionSymbol(u64, usize),
}

/// The symbol definitions created while adding objects to a map (`Dictionary<object, SymDef>`, with the same
/// lifetime as the map). Deviation: it also carries the bitmap loader that decodes the toolbox icons
/// (`ImageResources` and `Services.BitmapLoader` in C#); without one, no toolbox icon is set.
#[derive(Default)]
pub struct SymDefDict {
    /// The definitions by key.
    entries: HashMap<SymDefDictKey, SymDefHandle>,
    /// Decodes the toolbox icons; `None` for no icons.
    toolbox_loader: Option<Arc<dyn GraphicsBitmapLoader>>,
}

impl fmt::Debug for SymDefDict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SymDefDict")
            .field("keys", &self.entries.keys().collect::<Vec<_>>())
            .field("toolbox_loader", &self.toolbox_loader.is_some())
            .finish()
    }
}

impl SymDefDict {
    /// An empty dictionary; `toolbox_loader` decodes the toolbox icons of the definitions created.
    pub fn new(toolbox_loader: Option<Arc<dyn GraphicsBitmapLoader>>) -> SymDefDict {
        SymDefDict { entries: HashMap::new(), toolbox_loader }
    }

    /// The definition of a key.
    pub fn get(&self, key: &SymDefDictKey) -> Option<&SymDefHandle> {
        self.entries.get(key)
    }

    /// Sets the definition of a key.
    pub fn insert(&mut self, key: SymDefDictKey, symdef: SymDefHandle) {
        self.entries.insert(key, symdef);
    }

    /// Whether a key has a definition.
    pub fn contains_key(&self, key: &SymDefDictKey) -> bool {
        self.entries.contains_key(key)
    }

    /// Sets the toolbox icon of a definition from an embedded image (`symdef.ToolboxImage =
    /// CoreMapUtil.CreateToolboxIcon(ImageResources.X)`), when the dictionary has a loader.
    pub fn set_toolbox_image(&self, symdef: &dyn SymDef, image: ImageResource) -> Result<(), CourseObjError> {
        if let Some(loader) = &self.toolbox_loader {
            let bitmap = image.load(loader.as_ref())?;
            let icon = crate::core_map_util::create_toolbox_icon(bitmap.as_ref())?;
            symdef.base().set_toolbox_image(icon)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The course object
// ---------------------------------------------------------------------------------------------------------------

/// The shape of a course object: one variant per intermediate C# class.
#[derive(Debug, Clone)]
pub enum Shape {
    /// An object at a single point (`PointCourseObj`).
    Point(PointObj),
    /// A series of line segments (`LineCourseObj`).
    Line(LineObj),
    /// An area (`AreaCourseObj`).
    Area(AreaObj),
    /// A rectangle (`RectCourseObj`).
    Rect(RectObj),
    /// Text (`TextCourseObj`).
    Text(TextObj),
}

/// A single object of a rendered course (`CourseObj`).
#[derive(Debug, Clone)]
pub struct CourseObj {
    /// The layer in the map, set when the objects are added to a course layout (`layer`).
    pub layer: CourseLayer,
    /// The associated control (control, start, finish, crossing) (`controlId`).
    pub control_id: Id<ControlPoint>,
    /// The associated course control (`courseControlId`).
    pub course_control_id: Id<CourseControl>,
    /// The associated special (water, dangerous, ...) (`specialId`).
    pub special_id: Id<Special>,
    /// The scale to display in, 1.0 for normal (`courseObjRatio`).
    pub course_obj_ratio: f32,
    /// The appearance of the course (`appearance`).
    pub appearance: CourseAppearance,
    /// The shape and its kind.
    pub shape: Shape,
    /// The rotation of the object around [`CourseObj::rotation_center`], in degrees counterclockwise (not in the
    /// C#: the turned rectangles, ellipses, texts and images of the event). The shape stays unturned; the
    /// rotation is applied when the object is drawn, hit, highlighted and added to a map.
    pub rotation: f32,
    /// The center of the rotation, in map coordinates.
    pub rotation_center: PointF,
    /// The object can be turned with the mouse: it has a rotation handle (set with the rotation).
    pub turnable: bool,
    /// The brush of the handles (`blueBrushKey`).
    blue_brush_key: GraphicsKey,
}

/// The common fields that the shape code reads.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ctx<'a> {
    /// `courseObjRatio`.
    pub ratio: f32,
    /// `appearance`.
    pub appearance: &'a CourseAppearance,
    /// `specialId`.
    pub special_id: Id<Special>,
}

/// The index of the rotation handle among the handles of a turnable object (after the 8 handles of its box).
const ROTATION_HANDLE: usize = 8;

/// The highlight brush shared by all course objects (`highlightBrushKey`, static in C#).
fn highlight_brush_key() -> GraphicsKey {
    static KEY: OnceLock<GraphicsKey> = OnceLock::new();
    *KEY.get_or_init(GraphicsKey::new)
}

/// The color of the selected item (`NormalCourseAppearance.highlightColor`).
pub(crate) fn highlight_color() -> Color {
    let [r, g, b] = nca::HIGHLIGHT_COLOR_RGB;
    Color::from_rgb(r, g, b)
}

/// The 25 % transparent highlight color used to fill areas and rectangles.
pub(crate) fn highlight_fill_color() -> CmykColor {
    let c = highlight_color();
    CmykColor::from_rgba(f32::from(c.r) / 255.0, f32::from(c.g) / 255.0, f32::from(c.b) / 255.0, 0.25)
}

/// `Math.Round` of a float (banker's rounding), as a float.
pub(crate) fn round_even(f: f32) -> f32 {
    f64::from(f).round_ties_even() as f32
}

/// Formats a float with `{0:0.##}` (invariant culture).
pub(crate) fn f2(value: f32) -> String {
    pp_dotnet::custom_format::format_f32(value, 0, 2)
}

/// Formats a float with the default `ToString` (shortest round trip).
pub(crate) fn rt(value: f32) -> String {
    pp_dotnet::round_trip::format_f32(value)
}

/// Scales coordinates by the ratio and the control circle size (`ScaleCoords`).
pub(crate) fn scale_coords(ctx: &Ctx<'_>, coords: &mut [PointF]) {
    let factor = ctx.ratio * ctx.appearance.control_circle_size;
    for c in coords.iter_mut() {
        c.x *= factor;
        c.y *= factor;
    }
}

/// Offsets coordinates (`OffsetCoords`).
pub(crate) fn offset_coords(coords: &mut [PointF], dx: f32, dy: f32) {
    for c in coords.iter_mut() {
        c.x += dx;
        c.y += dy;
    }
}

/// Rotates coordinates by an angle in degrees (`RotateCoords`).
pub(crate) fn rotate_coords(coords: &mut [PointF], angle: f32) {
    let mut m = Matrix::new();
    m.rotate(angle);
    m.transform_points(coords);
}

/// Transforms an x distance (`TransformDistance` of `CourseObj`).
pub(crate) fn transform_distance(distance: f32, xform: &Matrix) -> f32 {
    let mut v = [PointF::new(distance, 0.0)];
    xform.transform_vectors(&mut v);
    f64::from(v[0].x * v[0].x + v[0].y * v[0].y).sqrt() as f32
}

/// The size of a handle in pixels for a layout scale: 5.6 times the scale rounded to the nearest odd integer
/// (`HandleSize`).
pub(crate) fn handle_size(layout_scale: f64) -> i32 {
    2 * ((5.6 * layout_scale - 1.0) / 2.0).round_ties_even() as i32 + 1
}

/// The pixel rectangle of a handle.
fn handle_rect(handle_location: PointF, xform: &Matrix, layout_scale: f64) -> RectangleF {
    let p = transform_point(handle_location, xform);
    let (px, py) = (f64::from(p.x).round_ties_even() as i32, f64::from(p.y).round_ties_even() as i32);
    let size = handle_size(layout_scale);
    RectangleF::new((px - (size - 1) / 2) as f32, (py - (size - 1) / 2) as f32, size as f32, size as f32)
}

impl CourseObj {
    /// The common constructor (`CourseObj(controlId, courseControlId, specialId, courseObjRatio, appearance)`).
    pub(crate) fn from_parts(
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        special_id: Id<Special>,
        course_obj_ratio: f32,
        appearance: &CourseAppearance,
        shape: Shape,
    ) -> CourseObj {
        CourseObj {
            layer: CourseLayer::MAIN_COURSE,
            control_id,
            course_control_id,
            special_id,
            course_obj_ratio,
            appearance: appearance.clone(),
            shape,
            rotation: 0.0,
            rotation_center: PointF::default(),
            turnable: false,
            blue_brush_key: GraphicsKey::new(),
        }
    }

    /// Turns the object around a center by an angle in degrees, counterclockwise.
    pub fn set_rotation(&mut self, angle: f32, center: PointF) {
        self.rotation = angle;
        self.rotation_center = center;
        self.turnable = true;
    }

    /// The box of a turnable object before the rotation: the rectangle of a rectangle, ellipse or image, the
    /// bounding rectangle of a text.
    pub(crate) fn unturned_box(&self) -> Option<RectangleF> {
        match &self.shape {
            Shape::Rect(r) => Some(r.rect),
            Shape::Text(t) => t.rect_bounding(),
            _ => None,
        }
    }

    /// The handles of a turnable object before the rotation: the 8 handles of its box, then the rotation
    /// handle above the middle of its top edge.
    fn unturned_handles(&self) -> Option<Vec<PointF>> {
        if !self.turnable {
            return None;
        }
        let b = self.unturned_box()?;
        let mut handles = rect_handles(b);
        // The map coordinates grow upwards: the top edge is the bottom of the rectangle.
        let distance = (b.height.abs().max(b.width.abs()) * 0.2).max(2.0);
        handles.push(PointF::new(b.x + b.width / 2.0, b.bottom() + distance));
        Some(handles)
    }

    /// The index of the handle of a turnable object nearest to a point, among [`CourseObj::get_handles`].
    fn nearest_handle(&self, point: PointF) -> Option<usize> {
        let handles = self.get_handles()?;
        (0..handles.len()).min_by(|&a, &b| {
            crate::geometry::distance(handles[a], point).total_cmp(&crate::geometry::distance(handles[b], point))
        })
    }

    /// The handle is the rotation handle of a turnable object.
    pub fn is_rotation_handle(&self, handle: PointF) -> bool {
        self.turnable && self.nearest_handle(handle) == Some(ROTATION_HANDLE)
    }

    /// The angle given by the rotation handle dragged to a point: whole degrees, held at the multiples of 45
    /// degrees within 3 degrees, from 0 to 360.
    pub fn angle_to(&self, point: PointF) -> f32 {
        let raw = crate::geometry::angle(self.rotation_center, point) - 90.0;
        let mut a = raw.round();
        let nearest_45 = (raw / 45.0).round() * 45.0;
        if (raw - nearest_45).abs() <= 3.0 {
            a = nearest_45;
        }
        a.rem_euclid(360.0)
    }

    /// Moves a handle of a turnable object: the rotation handle turns it; another handle resizes its box in
    /// its own frame, the opposite side staying where it is on the map. `keep_proportions` keeps the aspect of
    /// rectangles and ellipses.
    fn move_turnable_handle(&mut self, old_handle: PointF, new_handle: PointF, keep_proportions: bool) {
        let (Some(index), Some(local)) = (self.nearest_handle(old_handle), self.unturned_handles()) else {
            return;
        };
        if index == ROTATION_HANDLE {
            self.rotation = self.angle_to(new_handle);
            return;
        }
        let local_new = self.unturned_point(new_handle);
        match &mut self.shape {
            Shape::Rect(r) => r.move_handle_keeping(local[index], local_new, keep_proportions),
            Shape::Text(t) => t.move_handle(local[index], local_new),
            _ => return,
        }
        // The box keeps its place on the map: its new center, turned around the old center, becomes the
        // center of the rotation.
        let Some(b) = self.unturned_box() else { return };
        let local_center = PointF::new(b.x + b.width / 2.0, b.y + b.height / 2.0);
        let mut m = Matrix::new();
        m.rotate_at(self.rotation, self.rotation_center);
        let world_center = transform_point(local_center, &m);
        let (dx, dy) = (world_center.x - local_center.x, world_center.y - local_center.y);
        match &mut self.shape {
            Shape::Rect(r) => r.rect.offset(dx, dy),
            Shape::Text(t) => t.offset(dx, dy),
            _ => {}
        }
        self.rotation_center = world_center;
    }

    /// The bounds of the highlight without the rotation.
    pub fn unturned_highlight_bounds(&self) -> RectangleF {
        let (ctx, shape) = self.parts();
        match shape {
            Shape::Point(p) => p.highlight_bounds(&ctx),
            Shape::Line(l) => l.highlight_bounds(),
            Shape::Area(a) => a.highlight_bounds(&ctx),
            Shape::Rect(r) => r.highlight_bounds(),
            Shape::Text(t) => t.highlight_bounds(),
        }
    }

    /// The matrix of the rotation, `None` when the object is not turned.
    fn rotation_matrix(&self) -> Option<Matrix> {
        (self.rotation != 0.0).then(|| {
            let mut m = Matrix::new();
            m.rotate_at(self.rotation, self.rotation_center);
            m
        })
    }

    /// A point of the map in the unturned frame of the object.
    fn unturned_point(&self, pt: PointF) -> PointF {
        let mut m = Matrix::new();
        m.rotate_at(-self.rotation, self.rotation_center);
        transform_point(pt, &m)
    }

    /// The common fields and the shape.
    fn parts(&self) -> (Ctx<'_>, &Shape) {
        let ctx = Ctx { ratio: self.course_obj_ratio, appearance: &self.appearance, special_id: self.special_id };
        (ctx, &self.shape)
    }

    /// The common fields and the mutable shape.
    fn parts_mut(&mut self) -> (Ctx<'_>, &mut Shape) {
        let ctx = Ctx { ratio: self.course_obj_ratio, appearance: &self.appearance, special_id: self.special_id };
        (ctx, &mut self.shape)
    }

    /// The name of the C# class without `CourseObj` (`GetType().Name`), for example `Control` or `Leg`.
    pub fn type_name(&self) -> &'static str {
        match &self.shape {
            Shape::Point(p) => p.kind.type_name(),
            Shape::Line(l) => l.kind.type_name(),
            Shape::Area(a) => a.kind.type_name(),
            Shape::Rect(r) => r.kind.type_name(),
            Shape::Text(t) => t.kind.type_name(),
        }
    }

    /// The point object, if this is one.
    pub fn as_point(&self) -> Option<&PointObj> {
        if let Shape::Point(p) = &self.shape { Some(p) } else { None }
    }

    /// The line object, if this is one.
    pub fn as_line(&self) -> Option<&LineObj> {
        if let Shape::Line(l) = &self.shape { Some(l) } else { None }
    }

    /// The area object, if this is one.
    pub fn as_area(&self) -> Option<&AreaObj> {
        if let Shape::Area(a) = &self.shape { Some(a) } else { None }
    }

    /// The rectangle object, if this is one.
    pub fn as_rect(&self) -> Option<&RectObj> {
        if let Shape::Rect(r) = &self.shape { Some(r) } else { None }
    }

    /// The mutable rectangle object, if this is one.
    pub fn as_rect_mut(&mut self) -> Option<&mut RectObj> {
        if let Shape::Rect(r) = &mut self.shape { Some(r) } else { None }
    }

    /// The text object, if this is one.
    pub fn as_text(&self) -> Option<&TextObj> {
        if let Shape::Text(t) = &self.shape { Some(t) } else { None }
    }

    /// The mutable text object, if this is one.
    pub fn as_text_mut(&mut self) -> Option<&mut TextObj> {
        if let Shape::Text(t) = &mut self.shape { Some(t) } else { None }
    }

    /// The color of the object, `None` for the default of its layer (`CustomColor`).
    pub fn custom_color(&self) -> Option<SpecialColor> {
        match &self.shape {
            Shape::Line(l) => l.custom_color(),
            Shape::Rect(r) => r.custom_color(),
            Shape::Text(t) => Some(t.font_color),
            Shape::Point(_) | Shape::Area(_) => None,
        }
    }

    /// Adds the object to a map, creating its symbol definition if the dictionary does not have it yet
    /// (`AddToMap(map, symColor, lower_symColor, mapRenderOptions, dict)`). `lower_sym_color` is the color of the
    /// objects drawn in the lower purple; it may be `sym_color`. The caller holds the map for writing.
    pub fn add_to_map(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower_sym_color: &Arc<SymColor>,
        options: &MapRenderOptions,
        dict: &mut SymDefDict,
    ) -> Result<(), CourseObjError> {
        let Some(rotation) = self.rotation_matrix() else {
            return self.add_unturned_to_map(map, sym_color, lower_sym_color, options, dict);
        };
        // The symbols are added unturned, then each is replaced by a turned copy.
        let before: std::collections::HashSet<_> = map.all_symbols().iter().map(|s| s.id()).collect();
        self.add_unturned_to_map(map, sym_color, lower_sym_color, options, dict)?;
        let added: Vec<_> = map.all_symbols().iter().map(|s| s.id()).filter(|id| !before.contains(id)).collect();
        for id in added {
            let turned = match map.all_symbols().iter().find(|s| s.id() == id) {
                Some(symbol) => symbol.clone_detached_with_transform(&rotation)?,
                None => continue,
            };
            map.remove_symbol(id)?;
            map.add_symbol(turned)?;
        }
        Ok(())
    }

    /// Adds the object to a map without its rotation.
    fn add_unturned_to_map(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower_sym_color: &Arc<SymColor>,
        options: &MapRenderOptions,
        dict: &mut SymDefDict,
    ) -> Result<(), CourseObjError> {
        let (ctx, shape) = self.parts();
        // The overrides of AddToMap(map, symColor, lower, options, dict).
        match shape {
            Shape::Area(a) if matches!(a.kind, AreaKind::WhiteOut) => {
                let symdef = dict
                    .get(&SymDefDictKey::WhiteOut)
                    .cloned()
                    .ok_or_else(|| CourseObjError("The white-out definition is missing".to_string()))?;
                return a.add_symbol(map, &symdef);
            }
            Shape::Rect(r) if !matches!(r.kind, RectKind::Special(_)) => {
                return r.add_to_map_special(&ctx, map, sym_color, options, dict, self.rotation);
            }
            Shape::Text(t) => return t.add_to_map(map, sym_color, lower_sym_color, dict),
            _ => {}
        }
        let key = SymDefDictKey::Object(sym_color.ocad_id(), self.sym_def_key());
        let symdef = match dict.get(&key) {
            Some(symdef) => symdef.clone(),
            None => {
                let symdef = match shape {
                    Shape::Point(p) => p.create_sym_def(&ctx, map, sym_color, lower_sym_color, dict)?,
                    Shape::Line(l) => l.create_sym_def(&ctx, map, sym_color, lower_sym_color, dict)?,
                    Shape::Area(a) => a.create_sym_def(&ctx, map, sym_color, dict)?,
                    Shape::Rect(r) => r.create_sym_def(map, sym_color, lower_sym_color, dict)?,
                    Shape::Text(_) => unreachable!("handled above"),
                };
                dict.insert(key, symdef.clone());
                symdef
            }
        };
        match shape {
            Shape::Point(p) => p.add_symbol(map, &symdef),
            Shape::Line(l) => l.add_symbol(map, &symdef),
            Shape::Area(a) => a.add_symbol(map, &symdef),
            Shape::Rect(r) => r.add_symbol(map, &symdef),
            Shape::Text(_) => unreachable!("handled above"),
        }
    }

    /// The key of the symbol definition of this object (`SymDefKey()`).
    pub fn sym_def_key(&self) -> ObjSymDefKey {
        match &self.shape {
            Shape::Point(p) => p.sym_def_key(),
            Shape::Line(l) => l.sym_def_key(),
            Shape::Area(a) => ObjSymDefKey::Type(a.kind.type_name()),
            Shape::Rect(r) => r.sym_def_key(),
            Shape::Text(t) => t.sym_def_key(),
        }
    }

    /// The distance of a point from this object, 0 if the object covers the point (`DistanceFromPoint`).
    pub fn distance_from_point(&self, pt: PointF) -> f64 {
        let pt = if self.rotation != 0.0 { self.unturned_point(pt) } else { pt };
        let (ctx, shape) = self.parts();
        match shape {
            Shape::Point(p) => p.distance_from_point(&ctx, pt),
            Shape::Line(l) => l.distance_from_point(&ctx, pt),
            Shape::Area(a) => a.distance_from_point(pt),
            Shape::Rect(r) => r.distance_from_point(pt),
            Shape::Text(t) => t.distance_from_point(pt),
        }
    }

    /// The selection priority: 100 by default, higher selected in preference (`SelectionPriority`).
    pub fn selection_priority(&self) -> i32 {
        match &self.shape {
            Shape::Point(p) if matches!(p.kind, PointObjKind::MapIssue { .. }) && self.control_id.is_none() => 0,
            Shape::Area(a) if matches!(a.kind, AreaKind::WhiteOut) => 0,
            Shape::Rect(r) => match r.kind {
                RectKind::Description(_) => 80,
                RectKind::Image(_) => 50,
                RectKind::Special(_) => 100,
            },
            _ => 100,
        }
    }

    /// Draws or erases the highlight with a brush (`Highlight`); everything is drawn in pixel coordinates.
    pub fn highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        brush: GraphicsKey,
        erasing: bool,
    ) -> GraphicsResult<()> {
        // A turned object is highlighted unturned, through the rotation in pixel coordinates (so that the
        // rectangles and the texts of the highlight turn too).
        if let Some(rotation) = self.rotation_matrix() {
            let mut to_world = *xform_world_to_pixel;
            if to_world.invert().is_ok() {
                let mut in_pixels = to_world;
                in_pixels.multiply_order(&rotation, MatrixOrder::Append);
                in_pixels.multiply_order(xform_world_to_pixel, MatrixOrder::Append);
                g.push_transform(&in_pixels)?;
                let result = self.highlight_unturned(g, xform_world_to_pixel, brush, erasing);
                let popped = g.pop_transform();
                return result.and(popped);
            }
        }
        self.highlight_unturned(g, xform_world_to_pixel, brush, erasing)
    }

    /// Draws or erases the highlight without the rotation.
    fn highlight_unturned(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        brush: GraphicsKey,
        erasing: bool,
    ) -> GraphicsResult<()> {
        let (ctx, shape) = self.parts();
        match shape {
            Shape::Point(p) => p.highlight(&ctx, g, xform_world_to_pixel, brush),
            Shape::Line(l) => l.highlight(&ctx, g, xform_world_to_pixel, brush),
            Shape::Area(a) => a.highlight(g, xform_world_to_pixel, brush, erasing),
            Shape::Rect(r) => r.highlight(g, xform_world_to_pixel, brush, erasing),
            Shape::Text(t) => t.highlight(g, xform_world_to_pixel, brush, erasing),
        }
    }

    /// Offsets the object (`Offset`).
    pub fn offset(&mut self, dx: f32, dy: f32) {
        self.rotation_center.x += dx;
        self.rotation_center.y += dy;
        match &mut self.shape {
            Shape::Point(p) => {
                p.location.x += dx;
                p.location.y += dy;
            }
            Shape::Line(l) => l.offset(dx, dy),
            Shape::Area(a) => a.offset(dx, dy),
            Shape::Rect(r) => r.offset(dx, dy),
            Shape::Text(t) => t.offset(dx, dy),
        }
    }

    /// Moves a handle of the object (`MoveHandle`).
    pub fn move_handle(&mut self, old_handle: PointF, new_handle: PointF) {
        self.move_handle_keeping(old_handle, new_handle, false);
    }

    /// Moves a handle of the object; `keep_proportions` keeps the aspect of the rectangles and ellipses that are
    /// resized (not in the C#).
    pub fn move_handle_keeping(&mut self, old_handle: PointF, new_handle: PointF, keep_proportions: bool) {
        if self.turnable {
            self.move_turnable_handle(old_handle, new_handle, keep_proportions);
            return;
        }
        let (ctx, shape) = self.parts_mut();
        match shape {
            Shape::Point(p) => p.move_handle(&ctx, old_handle, new_handle),
            Shape::Line(l) => l.move_handle(old_handle, new_handle),
            Shape::Area(a) => a.move_handle(old_handle, new_handle),
            Shape::Rect(r) => r.move_handle_keeping(old_handle, new_handle, keep_proportions),
            Shape::Text(t) => t.move_handle(old_handle, new_handle),
        }
    }

    /// The bounds of the highlight (`GetHighlightBounds`).
    pub fn get_highlight_bounds(&self) -> RectangleF {
        let bounds = self.unturned_highlight_bounds();
        // The rotation handle of a turnable object is outside its box: the area that is drawn again includes it.
        let bounds = match self.unturned_handles() {
            Some(handles) => {
                let h = handles[ROTATION_HANDLE];
                RectangleF::from_ltrb(
                    bounds.left().min(h.x),
                    bounds.top().min(h.y),
                    bounds.right().max(h.x),
                    bounds.bottom().max(h.y),
                )
            }
            None => bounds,
        };
        self.turned_bounds(bounds)
    }

    /// The bounds of the object as it shows on the map, turned, without the rotation handle (not in the C#: the
    /// selection of items by a rectangle, their alignment).
    pub fn item_bounds(&self) -> RectangleF {
        self.turned_bounds(self.unturned_highlight_bounds())
    }

    /// The box that the guides align (not in the C#): the box of a rectangle, ellipse, image or text without the
    /// width of its outline, turned; the bounds of the item for the other shapes.
    pub fn snap_bounds(&self) -> RectangleF {
        match self.unturned_box() {
            Some(b) => {
                let b = RectangleF::from_ltrb(
                    b.left().min(b.right()),
                    b.top().min(b.bottom()),
                    b.left().max(b.right()),
                    b.top().max(b.bottom()),
                );
                self.turned_bounds(b)
            }
            None => self.item_bounds(),
        }
    }

    /// The bounds of a rectangle of the unturned frame once turned.
    fn turned_bounds(&self, bounds: RectangleF) -> RectangleF {
        match self.rotation_matrix() {
            Some(rotation) => {
                let mut corners = [
                    PointF::new(bounds.left(), bounds.top()),
                    PointF::new(bounds.right(), bounds.top()),
                    PointF::new(bounds.right(), bounds.bottom()),
                    PointF::new(bounds.left(), bounds.bottom()),
                ];
                rotation.transform_points(&mut corners);
                let (mut l, mut t, mut r, mut b) = (corners[0].x, corners[0].y, corners[0].x, corners[0].y);
                for c in &corners[1..] {
                    (l, t, r, b) = (l.min(c.x), t.min(c.y), r.max(c.x), b.max(c.y));
                }
                RectangleF::from_ltrb(l, t, r, b)
            }
            None => bounds,
        }
    }

    /// The pixels of the border around the object for a layout scale (`GetBorderPixels`).
    pub fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        match self.get_handles() {
            Some(h) if !h.is_empty() => handle_size(layout_scale) / 2,
            _ => 0,
        }
    }

    /// The handles drawn with the object, `None` for none (`GetHandles`).
    pub fn get_handles(&self) -> Option<Vec<PointF>> {
        if self.turnable {
            // The handles of the box and the rotation handle, turned with the object.
            let mut handles = self.unturned_handles()?;
            if let Some(rotation) = self.rotation_matrix() {
                rotation.transform_points(&mut handles);
            }
            return Some(handles);
        }
        let (ctx, shape) = self.parts();
        match shape {
            Shape::Point(p) => p.get_handles(&ctx),
            Shape::Line(l) => l.get_handles(),
            Shape::Area(a) => Some(a.get_handles()),
            Shape::Rect(r) => Some(r.get_handles()),
            Shape::Text(t) => t.get_handles(),
        }
    }

    /// The cursor for a handle (`GetHandleCursor`).
    pub fn get_handle_cursor(&self, handle_point: PointF) -> MousePointerShape {
        if self.turnable {
            // The cursor follows the direction of the handle from the center, turned with the object.
            return match self.nearest_handle(handle_point) {
                Some(ROTATION_HANDLE) | None => MousePointerShape::CROSS,
                Some(_) => {
                    let a = crate::geometry::angle(self.rotation_center, handle_point).rem_euclid(180.0);
                    match ((a / 45.0).round() as i32).rem_euclid(4) {
                        0 => MousePointerShape::SIZE_WE,
                        1 => MousePointerShape::SIZE_NESW,
                        2 => MousePointerShape::SIZE_NS,
                        _ => MousePointerShape::SIZE_NWSE,
                    }
                }
            };
        }
        let handles = match &self.shape {
            Shape::Rect(r) => Some(r.get_handles()),
            Shape::Text(t) if matches!(t.kind, TextKind::BasicText { .. }) => t.get_handles(),
            _ => None,
        };
        match handles {
            Some(handles) => rect_handle_cursor(&handles, handle_point),
            None => MousePointerShape::MOVE_HANDLE,
        }
    }

    /// Draws the highlight and the handles (`DrawHighlight`).
    pub fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        let brush = highlight_brush(g)?;
        self.highlight(g, xform_world_to_pixel, brush, false)?;
        let handles = self.get_handles();
        match handles.as_deref() {
            Some(handles) if self.turnable && handles.len() > ROTATION_HANDLE => {
                draw_handles(
                    g,
                    xform_world_to_pixel,
                    layout_scale,
                    Some(&handles[..ROTATION_HANDLE]),
                    self.blue_brush_key,
                )?;
                // The rotation handle: a round handle on a stem from the middle of the top edge.
                let (top, knob) = self.rotation_stem(handles, xform_world_to_pixel);
                let pen = GraphicsKey::new();
                g.create_pen(
                    pen,
                    CmykColor::from_rgb(0.0, 0.0, 1.0),
                    1.0,
                    LineCapMode::Flat,
                    LineJoinMode::Miter,
                    5.0,
                )?;
                g.draw_line(pen, top, knob)?;
                let radius = handle_size(layout_scale) as f32 / 2.0 + 1.0;
                g.fill_ellipse(self.blue_brush_key, knob, radius, radius)
            }
            handles => draw_handles(g, xform_world_to_pixel, layout_scale, handles, self.blue_brush_key),
        }
    }

    /// The pixel locations of the stem of the rotation handle: the middle of the top edge and the handle.
    fn rotation_stem(&self, handles: &[PointF], xform_world_to_pixel: &Matrix) -> (PointF, PointF) {
        // The middle of the top edge on the map is the bottom middle handle of the rectangle (index 6).
        (
            transform_point(handles[6], xform_world_to_pixel),
            transform_point(handles[ROTATION_HANDLE], xform_world_to_pixel),
        )
    }

    /// Erases the highlight and the handles with a brush (`EraseHighlight`).
    pub fn erase_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        erase_brush: GraphicsKey,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        self.highlight(g, xform_world_to_pixel, erase_brush, true)?;
        if let Some(handles) = self.get_handles() {
            for handle in &handles {
                g.fill_rectangle(erase_brush, handle_rect(*handle, xform_world_to_pixel, layout_scale))?;
            }
            if self.turnable && handles.len() > ROTATION_HANDLE {
                let (top, knob) = self.rotation_stem(&handles, xform_world_to_pixel);
                let pen = GraphicsKey::new();
                g.create_pen_brush(pen, erase_brush, 3.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
                g.draw_line(pen, top, knob)?;
                let radius = handle_size(layout_scale) as f32 / 2.0 + 2.0;
                g.fill_ellipse(erase_brush, knob, radius, radius)?;
            }
        }
        Ok(())
    }

    /// The equality of the common fields (`CourseObj.Equals`, after the type check).
    fn base_equals(&self, other: &CourseObj) -> bool {
        self.type_name() == other.type_name()
            && self.layer == other.layer
            && self.control_id == other.control_id
            && self.course_control_id == other.course_control_id
            && self.special_id == other.special_id
            && self.course_obj_ratio == other.course_obj_ratio
            && self.appearance == other.appearance
            && self.rotation == other.rotation
            && self.rotation_center == other.rotation_center
            && self.turnable == other.turnable
    }
}

/// The highlight brush, created on the target if needed (the start of `DrawHighlight`).
pub(crate) fn highlight_brush(g: &mut dyn GraphicsTarget) -> GraphicsResult<GraphicsKey> {
    let brush = highlight_brush_key();
    if !g.has_brush(brush)? {
        g.create_solid_brush(brush, CmykColor::from_color(highlight_color()))?;
    }
    Ok(brush)
}

/// Draws the handles of a highlight as blue squares (the end of `DrawHighlight`).
pub(crate) fn draw_handles(
    g: &mut dyn GraphicsTarget,
    xform_world_to_pixel: &Matrix,
    layout_scale: f64,
    handles: Option<&[PointF]>,
    blue_brush_key: GraphicsKey,
) -> GraphicsResult<()> {
    for handle in handles.unwrap_or_default() {
        let rect = handle_rect(*handle, xform_world_to_pixel, layout_scale);
        if !g.has_brush(blue_brush_key)? {
            g.create_solid_brush(blue_brush_key, CmykColor::from_rgb(0.0, 0.0, 1.0))?;
        }
        g.fill_rectangle(blue_brush_key, rect)?;
    }
    Ok(())
}

/// The cursor of a rectangle handle by its index: corners size diagonally, sides size straight
/// (`RectCourseObj.GetHandleCursor`, `BasicTextCourseObj.GetHandleCursor`).
pub(crate) fn rect_handle_cursor(handles: &[PointF], handle_point: PointF) -> MousePointerShape {
    match handles.iter().position(|h| *h == handle_point) {
        Some(0 | 7) => MousePointerShape::SIZE_NESW,
        Some(1 | 6) => MousePointerShape::SIZE_NS,
        Some(2 | 5) => MousePointerShape::SIZE_NWSE,
        Some(3 | 4) => MousePointerShape::SIZE_WE,
        _ => MousePointerShape::MOVE_HANDLE,
    }
}

/// The 8 handles of a rectangle: handle 0 at the bottom left (`rect.Left, rect.Top`, as the rectangle is
/// inverted), then counter-clockwise.
pub(crate) fn rect_handles(rect: RectangleF) -> Vec<PointF> {
    let middle_width = (rect.left() + rect.right()) / 2.0;
    let middle_height = (rect.top() + rect.bottom()) / 2.0;
    vec![
        PointF::new(rect.left(), rect.top()),
        PointF::new(middle_width, rect.top()),
        PointF::new(rect.right(), rect.top()),
        PointF::new(rect.left(), middle_height),
        PointF::new(rect.right(), middle_height),
        PointF::new(rect.left(), rect.bottom()),
        PointF::new(middle_width, rect.bottom()),
        PointF::new(rect.right(), rect.bottom()),
    ]
}

impl PartialEq for CourseObj {
    /// `Equals`: the same type, the same common fields and the same fields of the type. Deviation: the circle gaps
    /// of point objects are compared by value (by reference in C#).
    fn eq(&self, other: &CourseObj) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        if !self.base_equals(other) {
            return false;
        }
        match (&self.shape, &other.shape) {
            (Shape::Point(a), Shape::Point(b)) => a == b,
            (Shape::Line(a), Shape::Line(b)) => a == b,
            (Shape::Area(a), Shape::Area(b)) => a == b,
            (Shape::Rect(a), Shape::Rect(b)) => a == b,
            (Shape::Text(a), Shape::Text(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Display for CourseObj {
    /// `ToString`: the type name padded to 16, the non-default ids, the scale, then the fields of the type.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<16}", format!("{}:", self.type_name()))?;
        if self.layer.0 != 0 {
            write!(f, "layer:{}  ", self.layer.0)?;
        }
        if self.control_id.is_not_none() {
            write!(f, "control:{}  ", self.control_id)?;
        }
        if self.course_control_id.is_not_none() {
            write!(f, "course-control:{}  ", self.course_control_id)?;
        }
        if self.special_id.is_not_none() {
            write!(f, "special:{}  ", self.special_id)?;
        }
        write!(f, "scale:{}  ", rt(self.course_obj_ratio))?;
        match &self.shape {
            Shape::Point(p) => p.fmt_fields(f),
            Shape::Line(l) => l.fmt_fields(f),
            Shape::Area(a) => write!(f, "path:{}", a.path),
            Shape::Rect(r) => r.fmt_fields(f),
            Shape::Text(t) => t.fmt_fields(f),
        }
    }
}

/// Adds a definition to the map with a toolbox icon and returns its handle.
pub(crate) fn add_symdef(
    map: &mut Map,
    dict: &SymDefDict,
    symdef: SymDefHandle,
    icon: Option<ImageResource>,
) -> Result<SymDefHandle, CourseObjError> {
    if let Some(icon) = icon {
        dict.set_toolbox_image(symdef.sym_def(), icon)?;
    }
    map.add_symdef(symdef.clone())?;
    Ok(symdef)
}

#[cfg(test)]
mod rotation_tests {
    use super::*;
    use crate::course_layout::CourseLayout;
    use crate::event_db::LineKind;
    use pp_graphics::graphics_target::{TextEffects, TextFaceMetrics, TextMetrics};

    /// Text metrics for the maps of the tests: nothing is measured.
    struct NoMetrics;

    impl TextMetrics for NoMetrics {
        fn get_text_face_metrics(&self, _: &str, _: f32, _: TextEffects) -> GraphicsResult<Box<dyn TextFaceMetrics>> {
            Err(GraphicsError::InvalidOperation("no metrics".to_string()))
        }

        fn text_face_is_installed(&self, _: &str) -> bool {
            true
        }
    }

    /// A 20 x 10 rectangle special centered on (10, 5), turned by an angle.
    fn rectangle(angle: f32) -> CourseObj {
        let mut obj = CourseObj::rect_special(
            Id::new(1),
            &CourseAppearance::default(),
            false,
            SpecialColor::UPPER_PURPLE,
            LineKind::Single,
            0.5,
            0.0,
            0.0,
            0.0,
            RectangleF::new(0.0, 0.0, 20.0, 10.0),
        );
        obj.set_rotation(angle, PointF::new(10.0, 5.0));
        obj
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn a_turned_rectangle_is_hit_on_its_turned_edges() {
        let obj = rectangle(90.0);
        // Turned a quarter, the 20 mm side stands upright through x = 15 (the center plus half the height).
        assert!(obj.distance_from_point(PointF::new(15.0, 5.0)) < 0.01);
        assert!(obj.distance_from_point(PointF::new(10.0, 15.0)) < 0.01);
        // The unturned right edge is now inside, far from any line.
        assert!(obj.distance_from_point(PointF::new(20.0, 5.0)) > 4.0);
    }

    #[test]
    fn the_handles_turn_with_the_object() {
        // Unturned: the 8 handles of the box, then the rotation handle 4 mm above the middle of the top edge
        // (a fifth of the larger side, at least 2 mm).
        let handles = rectangle(0.0).get_handles().unwrap();
        assert_eq!(handles.len(), 9);
        assert_eq!(handles[8], PointF::new(10.0, 14.0));
        // Turned a quarter, the rotation handle points left; the right middle handle points up.
        let handles = rectangle(90.0).get_handles().unwrap();
        assert!(close(handles[8].x, 1.0) && close(handles[8].y, 5.0), "{:?}", handles[8]);
        assert!(close(handles[4].x, 10.0) && close(handles[4].y, 15.0), "{:?}", handles[4]);
        assert!(rectangle(90.0).is_rotation_handle(handles[8]));
        assert!(!rectangle(90.0).is_rotation_handle(handles[4]));
    }

    #[test]
    fn the_rotation_handle_turns_the_object() {
        let mut obj = rectangle(0.0);
        let handle = obj.get_handles().unwrap()[8];
        // Dragged to the left of the center: a quarter turn counterclockwise.
        obj.move_handle(handle, PointF::new(0.0, 5.0));
        assert_eq!(obj.rotation, 90.0);
        // Near a multiple of 45 degrees, the angle is held at it; elsewhere it is rounded to a degree.
        assert_eq!(obj.angle_to(PointF::new(10.0 - 10.0, 5.0 + 10.4)), 45.0);
        assert_eq!(obj.angle_to(PointF::new(10.0 + 10.0, 5.0 + 3.64)), 290.0);
    }

    #[test]
    fn a_turned_rectangle_is_resized_with_its_opposite_side_in_place() {
        let mut obj = rectangle(90.0);
        let before = obj.get_handles().unwrap();
        // Turned a quarter, the right middle handle (index 4) is at the top; drag it 6 mm further up.
        let top = before[4];
        obj.move_handle(top, PointF::new(top.x, top.y + 6.0));
        let after = obj.get_handles().unwrap();
        // The box is 26 mm long now; the opposite handle (left middle, index 3) has not moved.
        assert!(close(obj.as_rect().unwrap().rect.width, 26.0));
        assert!(close(after[3].x, before[3].x) && close(after[3].y, before[3].y), "{:?} {:?}", before[3], after[3]);
        assert!(close(after[4].x, top.x) && close(after[4].y, top.y + 6.0), "{:?}", after[4]);
        assert_eq!(obj.rotation, 90.0);
    }

    #[test]
    fn the_proportions_can_be_kept() {
        let mut obj = rectangle(0.0);
        // The bottom right corner on the map (index 2 of the handles: right, top of the rectangle).
        let corner = obj.get_handles().unwrap()[2];
        obj.move_handle_keeping(corner, PointF::new(corner.x + 20.0, corner.y), true);
        let r = obj.as_rect().unwrap().rect;
        assert!(close(r.width / r.height, 2.0), "{r:?}");
        let mut free = rectangle(0.0);
        free.move_handle_keeping(corner, PointF::new(corner.x + 20.0, corner.y), false);
        let r = free.as_rect().unwrap().rect;
        assert!(close(r.width, 40.0) && close(r.height, 10.0), "{r:?}");
    }

    #[test]
    fn the_highlight_bounds_of_a_turned_rectangle_are_turned() {
        let b = rectangle(90.0).get_highlight_bounds();
        // 10 wide and 20 high, plus half the line width on each side, and the rotation handle 4 mm to the left.
        assert!(close(b.width, 14.25) && close(b.height, 20.5), "{b:?}");
        assert!(close(b.left(), 1.0) && close(b.top(), -5.25), "{b:?}");
        // Without a rotation handle, the highlight is the box with the line.
        let mut plain = rectangle(0.0);
        plain.turnable = false;
        let b = plain.get_highlight_bounds();
        assert!(close(b.width, 20.5) && close(b.height, 10.5), "{b:?}");
    }

    #[test]
    fn a_moved_turned_rectangle_keeps_turning_around_its_center() {
        let mut obj = rectangle(45.0);
        obj.offset(3.0, -2.0);
        assert_eq!(obj.rotation_center, PointF::new(13.0, 3.0));
        assert!(obj != rectangle(45.0));
    }

    #[test]
    fn a_turned_rectangle_is_drawn_turned_in_the_map() {
        let mut layout = CourseLayout::new();
        layout.set_layer_color(CourseLayer::MAIN_COURSE, 11, "Purple", 0.2, 1.0, 0.0, 0.0, false);
        layout.add_course_object(rectangle(90.0));
        let map = layout.render_to_map(&MapRenderOptions::default(), Arc::new(NoMetrics), None).unwrap();
        let symbols = map.all_symbols();
        assert_eq!(symbols.len(), 1);
        let b = symbols[0].bounding_box();
        // 10 wide and 20 high once turned, plus the corners of the line, around the same center.
        assert!((10.0..11.0).contains(&b.width) && (20.0..21.0).contains(&b.height), "{b:?}");
        assert!(close(b.left() + b.width / 2.0, 10.0) && close(b.top() + b.height / 2.0, 5.0), "{b:?}");
    }
}
