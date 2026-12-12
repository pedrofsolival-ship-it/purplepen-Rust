//! `CourseLayout.cs` (phase 3, batch 15): how a course is laid out on the map, a list of [`CourseObj`]s and the
//! colors of the layers they are drawn in, rendered into a map of OCAD-like symbols ([`CourseLayout::render_to_map`]),
//! hit tested, bounded, dumped and compared.
//!
//! `CourseLayer` and `MapRenderOptions` were ported with the course objects (batch 14) and live in
//! [`crate::course_obj`].
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - `RenderToMap` takes the services that the C# reads from the service locator: the text metrics of the new map
//!   (`Services.TextMetricsProvider`) and the bitmap loader of the toolbox icons (`Services.BitmapLoader`, through
//!   `ImageResources`); without a loader the symbol definitions get no toolbox icon. Errors of the map are returned
//!   (C# throws). A layer without a color is an error (C# passes a null color on and fails later).
//! - `Dump` writes to a [`fmt::Write`] with the Windows line end `\r\n` of `TextWriter.WriteLine`.
//! - The `filter` of `HitTest` is an optional closure (`Predicate<CourseObj>`); the result borrows the object.
//! - `GetHashCode` (which only asserts in C#) is not ported: the layout is not hashed.

use crate::course_obj::{
    CourseLayer, CourseObj, CourseObjError, MapRenderOptions, SpecialColorKey, SymDefDict, SymDefDictKey,
};
use crate::geometry::{PointF, RectangleF};
use crate::image_resources::ImageResource;
use crate::special_color::ColorKind;
use pp_graphics::graphics_target::{GraphicsBitmapLoader, TextMetrics};
use pp_graphics::sym_color::{SymColor, SymLayer};
use pp_map::map::Map;
use pp_map::sym_def::{AreaSymDef, ImageSymDef, SymDefHandle};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// The number of layers (`CourseLayout.LAYERCOUNT`).
pub const LAYER_COUNT: usize = CourseLayer::COUNT.0 as usize;

/// The number of other courses that can be shown at once (`CourseLayout.EXTRACOURSECOUNT`).
pub const EXTRA_COURSE_COUNT: i32 = CourseLayer::EXTRA_COURSE_COUNT;

/// The OCAD id of the white color of the white-out symbol (`CourseLayout.WHITEOUT_COLOR_OCADID`).
pub const WHITEOUT_COLOR_OCADID: i16 = 44;

/// The color of a layer: the arrays `ocadColorId`, `colorName`, `colorC`, `colorM`, `colorY`, `colorK` and
/// `colorOverprint` of the C# class, one entry per layer. No name means no color.
#[derive(Debug, Clone, Default, PartialEq)]
struct LayerColor {
    /// The OCAD id of the color.
    ocad_id: i16,
    /// The name of the color; `None` when the layer has no color.
    name: Option<String>,
    /// Cyan.
    c: f32,
    /// Magenta.
    m: f32,
    /// Yellow.
    y: f32,
    /// Black.
    k: f32,
    /// Overprint.
    overprint: bool,
}

impl LayerColor {
    /// Adds the color to a map (`map.AddColor`), if the layer has one.
    fn add_to_map(&self, map: &mut Map) -> Result<Option<Arc<SymColor>>, CourseObjError> {
        match &self.name {
            Some(name) => Ok(Some(map.add_color(
                Some(name.clone()),
                self.ocad_id,
                self.c,
                self.m,
                self.y,
                self.k,
                self.overprint,
            )?)),
            None => Ok(None),
        }
    }
}

/// How a course is laid out on the map (`CourseLayout`): the course objects in order and the color of each layer,
/// with a "lower" color per layer for the upper and lower purple blending.
#[derive(Debug, Clone)]
pub struct CourseLayout {
    /// The objects (`objects`).
    objects: Vec<CourseObj>,
    /// The color of each layer.
    colors: Vec<LayerColor>,
    /// The "lower" color of each layer (`lower_*` arrays), used for the upper and lower purple blending.
    lower_colors: Vec<LayerColor>,
}

impl Default for CourseLayout {
    fn default() -> Self {
        CourseLayout::new()
    }
}

impl CourseLayout {
    /// An empty layout without colors (`new CourseLayout()`).
    pub fn new() -> CourseLayout {
        CourseLayout {
            objects: Vec::new(),
            colors: vec![LayerColor::default(); LAYER_COUNT],
            lower_colors: vec![LayerColor::default(); LAYER_COUNT],
        }
    }

    /// The index of a layer in the color arrays; `None` for a layer outside `0..LAYER_COUNT`.
    fn layer_index(layer: CourseLayer) -> Option<usize> {
        usize::try_from(layer.0).ok().filter(|i| *i < LAYER_COUNT)
    }

    /// Sets the color of a layer (`SetLayerColor`). A layer outside the layers is ignored (an index exception in
    /// C#).
    #[allow(clippy::too_many_arguments)]
    pub fn set_layer_color(
        &mut self,
        layer: CourseLayer,
        ocad_color_id: i16,
        color_name: &str,
        c: f32,
        m: f32,
        y: f32,
        k: f32,
        overprint: bool,
    ) {
        if let Some(i) = Self::layer_index(layer) {
            self.colors[i] =
                LayerColor { ocad_id: ocad_color_id, name: Some(color_name.to_string()), c, m, y, k, overprint };
        }
    }

    /// Sets the "lower" color of a layer, used for the upper and lower purple blending (`SetLowerLayerColor`).
    #[allow(clippy::too_many_arguments)]
    pub fn set_lower_layer_color(
        &mut self,
        layer: CourseLayer,
        ocad_color_id: i16,
        color_name: &str,
        c: f32,
        m: f32,
        y: f32,
        k: f32,
        overprint: bool,
    ) {
        if let Some(i) = Self::layer_index(layer) {
            self.lower_colors[i] =
                LayerColor { ocad_id: ocad_color_id, name: Some(color_name.to_string()), c, m, y, k, overprint };
        }
    }

    /// The object at an index (`this[i]`).
    pub fn get(&self, i: usize) -> Option<&CourseObj> {
        self.objects.get(i)
    }

    /// The number of objects (`Count`).
    pub fn count(&self) -> usize {
        self.objects.len()
    }

    /// Whether the layout has no objects.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// The objects in order (`GetEnumerator`).
    pub fn iter(&self) -> std::slice::Iter<'_, CourseObj> {
        self.objects.iter()
    }

    /// The objects in order.
    pub fn objects(&self) -> &[CourseObj] {
        &self.objects
    }

    /// The objects in order, for changing them in place (the C# changes the objects through their references).
    pub fn objects_mut(&mut self) -> &mut [CourseObj] {
        &mut self.objects
    }

    /// The same course without the objects of some items (not in the C#: the items being dragged).
    pub fn without_specials(&self, ids: &[crate::object_store::Id<crate::event_db::Special>]) -> CourseLayout {
        self.with_objects(self.objects.iter().filter(|o| !ids.contains(&o.special_id)).cloned().collect())
    }

    /// A course with the colours of this one and other objects (not in the C#: the preview of dragged items).
    pub fn with_objects(&self, objects: Vec<CourseObj>) -> CourseLayout {
        CourseLayout { objects, colors: self.colors.clone(), lower_colors: self.lower_colors.clone() }
    }

    /// Adds an object at the end (`AddCourseObject`).
    pub fn add_course_object(&mut self, new_object: CourseObj) {
        self.objects.push(new_object);
    }

    /// Renders the course into a new map (`RenderToMap`): the lower colors (below the white-out when
    /// `lower_colors_below_white_out`), the white color and the white-out symbol, the layout symbol, the custom
    /// colors of the objects, the colors of the layers (with their lower colors, unless below the white-out) and
    /// every object in its color.
    ///
    /// Deviation: `text_metrics` is the `Services.TextMetricsProvider` of the new map and `toolbox_loader` decodes
    /// the toolbox icons (none without a loader); a layer without a color is an error.
    pub fn render_to_map(
        &self,
        options: &MapRenderOptions,
        text_metrics: Arc<dyn TextMetrics>,
        toolbox_loader: Option<Arc<dyn GraphicsBitmapLoader>>,
    ) -> Result<Map, CourseObjError> {
        // Create the map to render into.
        let mut map = Map::new(text_metrics);
        if self.objects.is_empty() {
            return Ok(map);
        }

        let mut colors: Vec<Option<Arc<SymColor>>> = vec![None; LAYER_COUNT];
        let mut lower_colors: Vec<Option<Arc<SymColor>>> = vec![None; LAYER_COUNT];

        {
            let mut w = map.write();
            // The dictionary of the symbol definition state.
            let mut dict = SymDefDict::new(toolbox_loader);
            let mut custom_colors: HashMap<SpecialColorKey, Arc<SymColor>> = HashMap::new();

            if options.lower_colors_below_white_out {
                // The "lower" colors go below the white-out layer.
                for layer_index in (0..LAYER_COUNT).rev() {
                    lower_colors[layer_index] = self.lower_colors[layer_index].add_to_map(&mut w)?;
                }
            }

            // The white color and the white-out symbol.
            let white = w.add_color(Some("White".to_string()), WHITEOUT_COLOR_OCADID, 0.0, 0.0, 0.0, 0.0, false)?;
            let white_area = AreaSymDef::new("White out", "890", Some(white), None);
            dict.set_toolbox_image(&white_area, ImageResource::WhiteOutOcadToolbox)?;
            let white_area = SymDefHandle::Area(Arc::new(white_area));
            w.add_symdef(white_area.clone())?;
            dict.insert(SymDefDictKey::WhiteOut, white_area);

            // The layout symbol.
            let layout = SymDefHandle::Image(Arc::new(ImageSymDef::new(SymLayer::Layout)));
            w.add_symdef(layout.clone())?;
            dict.insert(SymDefDictKey::Layout, layout);

            // The colors of the custom special colors.
            let mut custom_color_id: i16 = 61;
            for course_object in &self.objects {
                if let Some(color) = course_object.custom_color().filter(|c| c.kind == ColorKind::Custom) {
                    let key = SpecialColorKey::of(&color);
                    if let std::collections::hash_map::Entry::Vacant(entry) = custom_colors.entry(key) {
                        let (c, m, y, k) =
                            color.custom_color.map_or((0.0, 0.0, 0.0, 0.0), |c| (c.cyan, c.magenta, c.yellow, c.black));
                        entry.insert(w.add_color(
                            Some(format!("Color {custom_color_id}")),
                            custom_color_id,
                            c,
                            m,
                            y,
                            k,
                            false,
                        )?);
                        custom_color_id += 1;
                    }
                }
            }

            // The regular colors in the right order (lower layers on top).
            for layer_index in (0..LAYER_COUNT).rev() {
                if !options.lower_colors_below_white_out && self.lower_colors[layer_index].name.is_some() {
                    lower_colors[layer_index] = self.lower_colors[layer_index].add_to_map(&mut w)?;
                }
                if self.colors[layer_index].name.is_some() {
                    colors[layer_index] = self.colors[layer_index].add_to_map(&mut w)?;
                }
            }

            for course_object in &self.objects {
                let custom = course_object.custom_color();
                let mut layer = course_object.layer;
                if custom.is_some_and(|c| c.kind == ColorKind::Black) {
                    layer = CourseLayer::DESCRIPTIONS;
                }
                let layer_index = Self::layer_index(layer)
                    .ok_or_else(|| CourseObjError(format!("The layer {} is not a layer of the map", layer.0)))?;

                let mut color = colors[layer_index]
                    .clone()
                    .ok_or_else(|| CourseObjError(format!("The layer {} has no color", layer.0)))?;
                // Just use the regular color if a "lower" color was not defined.
                let lower_color = lower_colors[layer_index].clone().unwrap_or_else(|| color.clone());

                if let Some(c) = custom.filter(|c| c.kind == ColorKind::Custom)
                    && let Some(custom_color) = custom_colors.get(&SpecialColorKey::of(&c))
                {
                    color = custom_color.clone();
                }

                course_object.add_to_map(&mut w, &color, &lower_color, options, &mut dict)?;
            }
        }

        Ok(map)
    }

    /// The object hit by a point (`HitTest`), within 3 pixels of size `pixel_size`; `None` if no object is hit.
    /// `layer_filter`, if not negative, limits the objects to that layer; `filter`, if any, must accept them.
    pub fn hit_test(
        &self,
        point: PointF,
        pixel_size: f32,
        layer_filter: CourseLayer,
        filter: Option<&dyn Fn(&CourseObj) -> bool>,
    ) -> Option<&CourseObj> {
        Self::hit_test_collection(self.objects.iter(), point, pixel_size, layer_filter, filter)
    }

    /// The object of a collection hit by a point (`HitTestCollection`): the one of highest selection priority
    /// within 3 pixels, the nearest of equal priorities.
    pub fn hit_test_collection<'b>(
        course_objects: impl IntoIterator<Item = &'b CourseObj>,
        point: PointF,
        pixel_size: f32,
        layer_filter: CourseLayer,
        filter: Option<&dyn Fn(&CourseObj) -> bool>,
    ) -> Option<&'b CourseObj> {
        // We need to hit within 3 pixels of an object to select it.
        let distance_limit = f64::from(pixel_size) * 3.0;
        let mut best_distance = distance_limit;
        let mut best_priority = -1;
        let mut best_object = None;

        for course_object in course_objects {
            if layer_filter.0 >= 0 && course_object.layer != layer_filter {
                continue;
            }
            if let Some(filter) = filter
                && !filter(course_object)
            {
                continue;
            }

            let dist = course_object.distance_from_point(point);
            let priority = course_object.selection_priority();
            if dist < distance_limit
                && (priority > best_priority || (priority == best_priority && dist < best_distance))
            {
                // Could be selected, and better than the others.
                best_distance = dist;
                best_object = Some(course_object);
                best_priority = priority;
            }
        }

        best_object
    }

    /// The union of the highlight bounds of the objects, the empty rectangle at the origin for no objects
    /// (`BoundingRect`).
    pub fn bounding_rect(&self) -> RectangleF {
        let mut rect = RectangleF::default();
        for (i, course_object) in self.objects.iter().enumerate() {
            let bounds = course_object.get_highlight_bounds();
            rect = if i == 0 { bounds } else { RectangleF::union(rect, bounds) };
        }
        rect
    }

    /// Writes an empty line, then each object on its own line (`Dump`); lines end with `\r\n`, as
    /// `TextWriter.WriteLine` on Windows.
    pub fn dump(&self, writer: &mut dyn fmt::Write) -> fmt::Result {
        writer.write_str("\r\n")?;
        for course_object in &self.objects {
            write!(writer, "{course_object}\r\n")?;
        }
        Ok(())
    }

    /// [`CourseLayout::dump`] into a string.
    pub fn dump_to_string(&self) -> String {
        let mut text = String::new();
        // Writing to a String cannot fail.
        let _ = self.dump(&mut text);
        text
    }
}

impl<'b> IntoIterator for &'b CourseLayout {
    type Item = &'b CourseObj;
    type IntoIter = std::slice::Iter<'b, CourseObj>;

    fn into_iter(self) -> Self::IntoIter {
        self.objects.iter()
    }
}

impl std::ops::Index<usize> for CourseLayout {
    type Output = CourseObj;

    /// The object at an index (`this[i]`).
    fn index(&self, i: usize) -> &CourseObj {
        &self.objects[i]
    }
}

impl PartialEq for CourseLayout {
    /// `Equals`: the colors of the layers (not the lower colors, as in C#) and the objects, in order.
    fn eq(&self, other: &CourseLayout) -> bool {
        if std::ptr::eq(self, other) {
            return true; // identical objects are equal.
        }
        self.colors == other.colors && self.objects == other.objects
    }
}
