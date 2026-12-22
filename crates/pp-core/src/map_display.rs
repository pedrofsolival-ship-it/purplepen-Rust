//! `MapDisplay.cs`: everything that is normally shown on the map (the map proper, an OCAD or OpenOrienteering
//! map, a bitmap or a PDF converted to a bitmap, the courses on top, the alternative routes and the outline of the
//! print area) drawn onto a [`GraphicsTarget`] or a bitmap, with the color model, the intensity, anti-aliasing,
//! pattern bitmaps and the lower purple layer.
//!
//! Drawing goes only through the traits of `pp-graphics`; the back end (Skia) is supplied by the caller through
//! [`MapServices`], which replaces the C# service locator (`Services.TextMetricsProvider`,
//! `Services.FileLoaderProvider`, `Services.BitmapLoader`, `Services.BitmapGraphicsTargetProvider`).
//!
//! Seams for later batches:
//! - **Courses** (batch 15): [`MapDisplay::set_course`] (`SetCourse(CourseLayout)`) renders the course layout
//!   into a map (`CourseLayout.RenderToMap`, with `LowerColorsBelowWhiteOut` when there is a lower purple map
//!   layer) and keeps that map, drawn in the lower and upper purple sequence. [`MapDisplay::set_course_map`] (batch
//!   13) still sets a course map directly.
//! - **PDF maps**: a PDF map is converted by the optional [`PdfMapConverter`] of the services, normally
//!   [`crate::pdf_map_file::PdfMapFileConverter`] (`PdfMapFile` with the PDFium converter of `pp-pdf`, batch 4.4);
//!   without one, or when the conversion fails, a PDF map leaves the display without a map, as the C# does when the
//!   conversion fails.
//! - **Coordinate mapper** (`CoordinateMapper` of `GpxFile.cs`): it is [`crate::gpx_file::CoordinateMapper`], made
//!   from the display by [`crate::gpx_file::CoordinateMapper::of_map_display`].
//! - The `Changed` event is a list of callbacks ([`MapDisplay::on_changed`]); the view cache is UI (not ported).

use crate::color::{CmykColor, DefaultColorConverter};
use crate::core_map_util::unreadable_image_reason;
use crate::course_layout::CourseLayout;
use crate::course_obj::{CourseObj, CourseObjError, MapRenderOptions};
use crate::event_db::MapType;
use crate::geometry::{PointF, RectangleF, transform_distance, transform_rectangle};
use crate::matrix::Matrix;
use crate::route_choice::RouteColor;
use crate::route_overlay_line::RouteOverlayLine;
use crate::swop_color_converter::SwopColorConverter;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::graphics_target::{
    BitmapGraphicsTargetProvider, BitmapScaling, ColorConverter, GraphicsBitmap, GraphicsBitmapLoader, GraphicsError,
    GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget, TextEffects, TextMetrics,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::{FileLoaderProvider, Map, RealWorldCoords, TemplateInfo, ThrowOnCancel};
use pp_map::ocad::io::{MapFileFormat, read_file};
use pp_map::render_options::{RenderOptions, RenderTemplateOption};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

/// The OCAD id of the white-out color of the course map (`CourseLayout.WHITEOUT_COLOR_OCADID`): the lower
/// purple of the course map is everything below it.
pub use crate::course_layout::WHITEOUT_COLOR_OCADID;

/// The color model used to draw (`ColorModel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ColorModel {
    /// The default conversion of CMYK to RGB (`DefaultColorConverter`).
    RGB,
    /// The SWOP profile ([`SwopColorConverter`]).
    #[default]
    CMYK,
}

/// Converts a PDF map to a bitmap file (the part of `PdfMapFile` and `CoreMapUtil.ValidatePdf` that the map
/// display needs; implemented by [`crate::pdf_map_file::PdfMapFileConverter`]).
pub trait PdfMapConverter: Send + Sync {
    /// Converts a PDF file and returns the path of the PNG file written, or the error
    /// (`PdfMapFile.BeginConversion`, `Status`, `PngFileName`, `ConversionOutput`).
    fn convert_pdf(&self, pdf_file_name: &str) -> Result<String, PdfConversionError>;
}

/// Why the conversion of a PDF map gave no bitmap (batch 5.6, finding I6: an error with a kind).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfConversionError {
    /// The user cancelled the loading dialog before the conversion ended (`ShowLoadingStatus` returned false).
    Cancelled,
    /// The conversion failed (for example a file that is not a valid PDF), with the output of the converter
    /// (`ConversionOutput`, which may be empty).
    Failed(String),
}

impl PdfConversionError {
    /// The output of the converter (`ConversionOutput`): empty for a cancelled conversion.
    pub fn output(&self) -> &str {
        match self {
            PdfConversionError::Cancelled => "",
            PdfConversionError::Failed(output) => output,
        }
    }
}

impl fmt::Display for PdfConversionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfConversionError::Cancelled => f.write_str(crate::misc_text::CANCELLED_BY_USER()),
            PdfConversionError::Failed(output) => f.write_str(output),
        }
    }
}

impl std::error::Error for PdfConversionError {}

/// The services of the back end that the map display uses (the C# `Services` locator).
#[derive(Clone)]
pub struct MapServices {
    /// Measures text of the maps read (`Services.TextMetricsProvider`, `MapUtil.TextMetricsProvider`).
    pub text_metrics: Arc<dyn TextMetrics>,
    /// Gives the file loader of the directory of a map, for its templates (`Services.FileLoaderProvider`).
    pub file_loader_provider: Arc<dyn FileLoaderProvider>,
    /// Reads bitmap maps (`Services.BitmapLoader`).
    pub bitmap_loader: Arc<dyn GraphicsBitmapLoader>,
    /// Creates the target of the dimmed bitmap (`Services.BitmapGraphicsTargetProvider`).
    pub bitmap_graphics_target_provider: Arc<dyn BitmapGraphicsTargetProvider>,
    /// Converts PDF maps, if available (`PdfMapFile`).
    pub pdf_converter: Option<Arc<dyn PdfMapConverter>>,
}

impl fmt::Debug for MapServices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapServices").field("pdf_converter", &self.pdf_converter.is_some()).finish_non_exhaustive()
    }
}

/// The error of setting a map file (the exceptions that `SetMapFile` lets through in C#).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapDisplayError(pub String);

impl fmt::Display for MapDisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MapDisplayError {}

/// A callback of the `Changed` event (`MapDisplayChanged`).
pub type MapDisplayChanged = Arc<dyn Fn() + Send + Sync>;

/// Color of the best route choice line of a leg: green.
const BEST_ROUTE_COLOR: [f32; 3] = [0.00, 0.36, 0.06];
/// Color of the shortest route choice line when another route was marked as the best one: red.
const SHORTEST_ROUTE_COLOR: [f32; 3] = [0.62, 0.03, 0.03];
/// Color of the other route choice lines: blue.
const OTHER_ROUTE_COLOR: [f32; 3] = [0.02, 0.20, 0.60];
/// Line width of a route choice line, in map mm.
const ROUTE_WIDTH: f32 = 0.35;
/// Line width of the selected route choice line, in map mm.
const SELECTED_ROUTE_WIDTH: f32 = 0.55;
/// Opacity of the core of a route choice line: the routes below and the map show through it.
const ROUTE_ALPHA: f32 = 0.88;
/// Opacity and width (times the width of the line) of the glow around a route choice line.
const ROUTE_GLOW_ALPHA: f32 = 0.22;
const ROUTE_GLOW_WIDTH: f32 = 2.0;
/// Height of the number of a route, in map mm, and the font that draws it (bold, so that it reads at a glance).
const ROUTE_NUMBER_SIZE: f32 = 3.2;
const ROUTE_NUMBER_FONT: &str = "Roboto";

/// The red, green and blue (0 to 1) of a route choice line of a color, as drawn on the map; for the route choice
/// panel and the numbers of the routes.
pub fn route_rgb(color: RouteColor) -> [f32; 3] {
    match color {
        RouteColor::Best => BEST_ROUTE_COLOR,
        RouteColor::Shortest => SHORTEST_ROUTE_COLOR,
        RouteColor::Other => OTHER_ROUTE_COLOR,
    }
}

/// The map display (`MapDisplay`). Cloning shares the map, the bitmap and the course map, as the C#
/// `MemberwiseClone` does.
#[derive(Clone)]
pub struct MapDisplay {
    /// The back end services.
    services: MapServices,
    /// The map type; OCAD and OpenOrienteering maps are both `OCAD` (`mapType`).
    map_type: MapType,
    /// The file name of the map (`filename`).
    filename: Option<String>,
    /// The bitmap of a bitmap or PDF map (`bitmap`).
    bitmap: Option<Arc<dyn GraphicsBitmap>>,
    /// The dimmed bitmap (`dimmedBitmap`).
    dimmed_bitmap: Option<Arc<dyn GraphicsBitmap>>,
    /// The resolution of the bitmap in dots per inch (`bitmapDpi`).
    bitmap_dpi: f32,
    /// The format of an OCAD map (`mapVersion`).
    map_version: MapFileFormat,
    /// The map of an OCAD map (`map`).
    map: Option<Arc<Map>>,
    /// The PNG file of a PDF map (`pdfMapFile.PngFileName`).
    pdf_png_file: Option<String>,
    /// The course shown (`course`); `None` when there is no course or the course map was set directly.
    course: Option<Arc<CourseLayout>>,
    /// The courses rendered into a map (`courseMap`).
    course_map: Option<Arc<Map>>,
    /// The intensity of the map (`mapIntensity`).
    map_intensity: f32,
    /// The color model (`colorModel`).
    color_model: ColorModel,
    /// Anti-alias the map (`antialiased`).
    antialiased: bool,
    /// The overprint effect of the colors of the OCAD map, not of the course on top (`ocadOverprintEffect`).
    ocad_overprint_effect: bool,
    /// Show the bounds of the symbols, for testing (`showBounds`).
    show_bounds: bool,
    /// If set, the lower purple of the course is drawn just above this OCAD color of the map
    /// (`lowerPurpleMapLayer`).
    lower_purple_map_layer: Option<i32>,
    /// The print area to show, or none (`printArea`).
    print_area: Option<RectangleF>,
    /// Printing (`Printing`).
    printing: bool,
    /// The alternative routes drawn over the course, or none (`routeOverlay`).
    route_overlay: Option<Vec<RouteOverlayLine>>,
    /// The polygon of the crop of the map, or none (not in the C#): the map outside it is not drawn.
    map_crop: Option<Vec<PointF>>,
    /// While the crop is edited on screen the map outside it is veiled instead of hidden; never when printing.
    map_crop_veiled: bool,
    /// The listeners of the `Changed` event.
    changed: Vec<MapDisplayChanged>,
}

impl fmt::Debug for MapDisplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MapDisplay")
            .field("map_type", &self.map_type)
            .field("filename", &self.filename)
            .field("map_intensity", &self.map_intensity)
            .field("color_model", &self.color_model)
            .field("antialiased", &self.antialiased)
            .finish_non_exhaustive()
    }
}

impl MapDisplay {
    /// A map display without a map (`new MapDisplay()`): intensity 1, CMYK, no anti-aliasing.
    pub fn new(services: MapServices) -> MapDisplay {
        MapDisplay {
            services,
            map_type: MapType::None,
            filename: None,
            bitmap: None,
            dimmed_bitmap: None,
            bitmap_dpi: 0.0,
            map_version: MapFileFormat::default(),
            map: None,
            pdf_png_file: None,
            course: None,
            course_map: None,
            map_intensity: 1.0,
            color_model: ColorModel::CMYK,
            antialiased: false,
            ocad_overprint_effect: false,
            show_bounds: false,
            lower_purple_map_layer: None,
            print_area: None,
            printing: false,
            route_overlay: None,
            map_crop: None,
            map_crop_veiled: false,
            changed: Vec::new(),
        }
    }

    /// A clone with its own dimmed bitmap (`Clone`).
    pub fn clone_display(&self) -> MapDisplay {
        let mut new_map_display = self.clone();
        new_map_display.dimmed_bitmap = None; // Clones do not share dimmed bitmaps.
        new_map_display.update_dimmed_bitmap();
        new_map_display
    }

    /// A clone at full intensity, without a dimmed bitmap (`CloneToFullIntensity`).
    pub fn clone_to_full_intensity(&self) -> MapDisplay {
        let mut new_map_display = self.clone();
        new_map_display.dimmed_bitmap = None;
        new_map_display.map_intensity = 1.0;
        new_map_display
    }

    /// The services of the display.
    pub fn services(&self) -> &MapServices {
        &self.services
    }

    /// The map type (`MapType`).
    pub fn map_type(&self) -> MapType {
        self.map_type
    }

    /// The file name of the map (`FileName`).
    pub fn file_name(&self) -> Option<&str> {
        self.filename.as_deref()
    }

    /// The format of an OCAD map (`MapVersion`).
    pub fn map_version(&self) -> MapFileFormat {
        self.map_version
    }

    /// The map of an OCAD map, if any (the `map` field; what `CoordinateMapper` and the exports need).
    pub fn map(&self) -> Option<&Arc<Map>> {
        self.map.as_ref()
    }

    /// The scale of the map, 0 without an OCAD map (`MapScale`).
    pub fn map_scale(&self) -> f32 {
        self.map.as_ref().map_or(0.0, |map| map.map_scale())
    }

    /// The resolution of a bitmap map, 0 for other maps (`Dpi` getter).
    pub fn dpi(&self) -> f32 {
        if self.map_type == MapType::Bitmap { self.bitmap_dpi } else { 0.0 }
    }

    /// Sets the resolution of the bitmap (`Dpi` setter).
    pub fn set_dpi(&mut self, value: f32) {
        self.bitmap_dpi = value;
        self.raise_changed(); // Redraw everything.
    }

    /// The real world coordinates of the map, the default without an OCAD map (`RealWorldCoords`).
    pub fn real_world_coords(&self) -> RealWorldCoords {
        self.map.as_ref().map_or_else(RealWorldCoords::new, |map| map.real_world_coords())
    }

    /// The bounds of the map, empty without a map (`MapBounds`).
    pub fn map_bounds(&self) -> RectangleF {
        match self.map_type {
            MapType::Bitmap | MapType::PDF => match &self.bitmap {
                Some(bitmap) if bitmap.pixel_width() != 0 && bitmap.pixel_height() != 0 => transform_rectangle(
                    &self.bitmap_transform(bitmap.as_ref()),
                    RectangleF::new(0.0, 0.0, bitmap.pixel_width() as f32, bitmap.pixel_height() as f32),
                ),
                _ => RectangleF::default(),
            },
            MapType::OCAD => {
                self.map.as_ref().map_or_else(RectangleF::default, |map| map.get_bounds_including_templates())
            }
            MapType::None => RectangleF::default(),
        }
    }

    /// The bounds of the map and of the course (`Bounds`).
    pub fn bounds(&self) -> RectangleF {
        let map_bounds = self.map_bounds();
        let course_bounds = self.course_map.as_ref().map_or_else(RectangleF::default, |course_map| course_map.bounds());
        if map_bounds.is_empty() {
            course_bounds
        } else if course_bounds.is_empty() {
            map_bounds
        } else {
            RectangleF::union(map_bounds, course_bounds)
        }
    }

    /// The files that the map refers to (`GetReferencedFiles`).
    pub fn get_referenced_files(&self) -> Vec<String> {
        match (&self.map, self.map_type) {
            (Some(map), MapType::OCAD) => map.get_referenced_files(1),
            _ => Vec::new(),
        }
    }

    /// The colors of the map, empty without an OCAD map (`GetMapColors`).
    pub fn get_map_colors(&self) -> Vec<Arc<SymColor>> {
        match (&self.map, self.map_type) {
            (Some(map), MapType::OCAD) => map.all_colors(),
            _ => Vec::new(),
        }
    }

    /// The templates of the map, empty without an OCAD map (`GetMapTemplates`).
    pub fn get_map_templates(&self) -> Vec<TemplateInfo> {
        match (&self.map, self.map_type) {
            (Some(map), MapType::OCAD) => map.templates(),
            _ => Vec::new(),
        }
    }

    /// The intensity of the map (`MapIntensity` getter).
    pub fn map_intensity(&self) -> f32 {
        self.map_intensity
    }

    /// Sets the intensity of the map and dims the bitmap (`MapIntensity` setter).
    pub fn set_map_intensity(&mut self, value: f32) {
        if self.map_intensity != value {
            self.map_intensity = value;
            self.update_dimmed_bitmap();
            self.raise_changed();
        }
    }

    /// The color model (`ColorModel` getter).
    pub fn color_model(&self) -> ColorModel {
        self.color_model
    }

    /// Sets the color model (`ColorModel` setter).
    pub fn set_color_model(&mut self, value: ColorModel) {
        if self.color_model != value {
            self.color_model = value;
            self.raise_changed();
        }
    }

    /// The format of the bitmap file of a bitmap map, `None` otherwise (`BitmapImageFormat`).
    pub fn bitmap_image_format(&self) -> crate::graphics_target::GraphicsBitmapFormat {
        match (&self.bitmap, self.map_type) {
            (Some(bitmap), MapType::Bitmap) => bitmap.get_original_format(),
            _ => crate::graphics_target::GraphicsBitmapFormat::None,
        }
    }

    /// The fonts the OCAD map needs and that are missing, `None` for other maps (`MissingFonts`).
    pub fn missing_fonts(&self) -> Option<Vec<String>> {
        if self.map_type == MapType::OCAD { self.map.as_ref().map(|map| map.missing_fonts().to_vec()) } else { None }
    }

    /// The objects of the OCAD map that cannot be drawn, `None` for other maps (`NonRenderableObjects`).
    pub fn non_renderable_objects(&self) -> Option<Vec<String>> {
        if self.map_type == MapType::OCAD {
            self.map.as_ref().map(|map| map.not_renderable_objects().to_vec())
        } else {
            None
        }
    }

    /// Anti-alias the map (`AntiAlias` getter).
    pub fn anti_alias(&self) -> bool {
        self.antialiased
    }

    /// Sets anti-aliasing (`AntiAlias` setter).
    pub fn set_anti_alias(&mut self, value: bool) {
        if self.antialiased != value {
            self.antialiased = value;
            self.raise_changed();
        }
    }

    /// The overprint effect of the OCAD map (`OcadOverprintEffect` getter).
    pub fn ocad_overprint_effect(&self) -> bool {
        self.ocad_overprint_effect
    }

    /// Sets the overprint effect of the OCAD map (`OcadOverprintEffect` setter).
    pub fn set_ocad_overprint_effect(&mut self, value: bool) {
        if self.ocad_overprint_effect != value {
            self.ocad_overprint_effect = value;
            self.raise_changed();
        }
    }

    /// The OCAD color of the map just below the lower purple, if any (`LowerPurpleMapLayer` getter).
    pub fn lower_purple_map_layer(&self) -> Option<i32> {
        self.lower_purple_map_layer
    }

    /// Sets the map color just below the lower purple (`LowerPurpleMapLayer` setter).
    pub fn set_lower_purple_map_layer(&mut self, value: Option<i32>) {
        if self.lower_purple_map_layer != value {
            self.lower_purple_map_layer = value;
            self.raise_changed();
        }
    }

    /// Printing (`Printing` getter).
    pub fn printing(&self) -> bool {
        self.printing
    }

    /// Sets printing (`Printing` setter).
    pub fn set_printing(&mut self, value: bool) {
        self.printing = value;
    }

    /// Show the bounds of the symbols (`ShowSymbolBounds` getter).
    pub fn show_symbol_bounds(&self) -> bool {
        self.show_bounds
    }

    /// Sets the showing of the bounds of the symbols (`ShowSymbolBounds` setter).
    pub fn set_show_symbol_bounds(&mut self, value: bool) {
        if self.show_bounds != value {
            self.show_bounds = value;
            self.raise_changed();
        }
    }

    /// The transform from the pixels of the bitmap to world coordinates (`BitmapTransform`): world mm / 25.4 * dpi
    /// = pixels, with Y up.
    fn bitmap_transform(&self, bitmap: &dyn GraphicsBitmap) -> Matrix {
        let scale_factor = self.bitmap_dpi / 25.4;
        let mut matrix = Matrix::new();
        matrix.translate(0.0, bitmap.pixel_height() as f32);
        matrix.scale(scale_factor, -scale_factor);
        // A zero resolution leaves a singular matrix; the C# Invert throws, and nothing can be drawn.
        let _ = matrix.invert();
        matrix
    }

    /// Sets the map file to draw (`SetMapFile`). An OCAD or OpenOrienteering map is read with a file loader of its
    /// directory; a bitmap map is read with the bitmap loader and takes its resolution; a PDF map is converted by
    /// the PDF converter of the services (without one, or when the conversion fails, the display has no map).
    pub fn set_map_file(&mut self, new_map_type: MapType, new_filename: &str) -> Result<(), MapDisplayError> {
        self.map_type = new_map_type;
        self.filename = Some(new_filename.to_string());
        self.bitmap = None;
        self.map = None;
        self.pdf_png_file = None;
        self.map_version = MapFileFormat::default();

        match new_map_type {
            MapType::None => {}
            MapType::OCAD => {
                let directory =
                    Path::new(new_filename).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
                let loader = self.services.file_loader_provider.get_file_loader_for_directory(&directory);
                let mut map = Map::with_file_loader(Arc::clone(&self.services.text_metrics), Some(loader));
                self.map_version = read_file(new_filename, &mut map).map_err(|e| MapDisplayError(e.message))?;
                self.map = Some(Arc::new(map));
            }
            MapType::Bitmap => {
                let bitmap = self.read_bitmap(new_filename)?;
                self.bitmap_dpi = bitmap.horizontal_resolution() as f32;
                self.bitmap = Some(bitmap);
            }
            MapType::PDF => {
                let converted = self.services.pdf_converter.as_ref().map(|c| c.convert_pdf(new_filename));
                match converted {
                    Some(Ok(png_file)) => {
                        let bitmap = self.read_bitmap(&png_file)?;
                        // ValidatePdf rounds the resolution to one decimal, because PNG stores it inaccurately.
                        self.bitmap_dpi = ((bitmap.horizontal_resolution() * 10.0).round_ties_even() / 10.0) as f32;
                        self.bitmap = Some(bitmap);
                        self.pdf_png_file = Some(png_file);
                    }
                    _ => self.map_type = MapType::None,
                }
            }
        }

        self.update_dimmed_bitmap();
        self.raise_changed(); // Redraw everything.
        Ok(())
    }

    /// Reads a bitmap file with the bitmap loader (`Services.BitmapLoader.ReadBitmapFromStream`).
    fn read_bitmap(&self, file_name: &str) -> Result<Arc<dyn GraphicsBitmap>, MapDisplayError> {
        let data = std::fs::read(file_name).map_err(|e| MapDisplayError(format!("{file_name}: {e}")))?;
        let bitmap = self
            .services
            .bitmap_loader
            .read_bitmap_from_stream(&data)
            .map_err(|e| match unreadable_image_reason(&data) {
                Some(reason) => MapDisplayError(format!("{file_name}: {reason}")),
                None => MapDisplayError(format!("{file_name}: {e}")),
            })?
            .ok_or_else(|| MapDisplayError(format!("{file_name}: not a readable image")))?;
        Ok(Arc::from(bitmap))
    }

    /// Sets the courses shown (`SetCourse`); `None` for no course. When the layout differs from the one shown
    /// (value equality, as `object.Equals` of the C#), it is rendered into the course map with the lower colors
    /// below the white-out when the display has a lower purple map layer, and the display changes.
    ///
    /// Deviation: the map is rendered with the text metrics and bitmap loader of the services, and a rendering
    /// error is returned (C# throws); the display then keeps its previous course.
    pub fn set_course(&mut self, new_course: Option<Arc<CourseLayout>>) -> Result<(), CourseObjError> {
        let same = match (&self.course, &new_course) {
            (None, None) => self.course_map.is_none(),
            (Some(a), Some(b)) => Arc::ptr_eq(a, b) || **a == **b,
            _ => false,
        };
        if !same {
            // The order of the layers depends on whether there is a lower purple map layer.
            let render_options = MapRenderOptions {
                lower_colors_below_white_out: self.lower_purple_map_layer.is_some(),
                ..MapRenderOptions::default()
            };

            let course_map = match &new_course {
                None => None,
                Some(course) => Some(Arc::new(course.render_to_map(
                    &render_options,
                    self.services.text_metrics.clone(),
                    Some(self.services.bitmap_loader.clone()),
                )?)),
            };
            self.course = new_course;
            self.course_map = course_map;
            self.raise_changed();
        }
        Ok(())
    }

    /// Renders some objects alone with the colours of a course, as [`MapDisplay::set_course`] renders the course
    /// (not in the C#: the preview of dragged items).
    pub fn render_course_objects(&self, course: &CourseLayout, objects: Vec<CourseObj>) -> Result<Map, CourseObjError> {
        let render_options = MapRenderOptions {
            lower_colors_below_white_out: self.lower_purple_map_layer.is_some(),
            ..MapRenderOptions::default()
        };
        course.with_objects(objects).render_to_map(
            &render_options,
            self.services.text_metrics.clone(),
            Some(self.services.bitmap_loader.clone()),
        )
    }

    /// The course shown, if it was set with [`MapDisplay::set_course`] (`course`).
    pub fn course(&self) -> Option<&Arc<CourseLayout>> {
        self.course.as_ref()
    }

    /// Sets the courses shown directly as a map rendered from a course layout (the result of
    /// `CourseLayout.RenderToMap` that `SetCourse` keeps); `None` for no course. The map is compared by identity.
    /// The course layout shown is forgotten. Kept from batch 13 for maps rendered elsewhere (for example with other
    /// render options).
    pub fn set_course_map(&mut self, course_map: Option<Arc<Map>>) {
        let same = match (&self.course_map, &course_map) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same {
            self.course = None;
            self.course_map = course_map;
            self.raise_changed();
        }
    }

    /// The map of the courses shown, if any (`courseMap`).
    pub fn course_map(&self) -> Option<&Arc<Map>> {
        self.course_map.as_ref()
    }

    /// Sets the print area shown, or none (`SetPrintArea`).
    pub fn set_print_area(&mut self, print_area: Option<RectangleF>) {
        if self.print_area != print_area {
            self.print_area = print_area;
            self.raise_changed();
        }
    }

    /// Sets the route choice lines drawn over the course; never printed. An empty list is none.
    pub fn set_route_overlay(&mut self, routes: Option<Vec<RouteOverlayLine>>) {
        let routes = routes.filter(|r| !r.is_empty());
        if RouteOverlayLine::same_lines(self.route_overlay.as_deref(), routes.as_deref()) {
            return;
        }
        self.route_overlay = routes;
        self.raise_changed();
    }

    /// Sets the polygon of the crop of the map, or none (not in the C#). The map outside the polygon is left
    /// white; the course is never cropped. A polygon of fewer than three corners is none.
    pub fn set_map_crop(&mut self, polygon: Option<Vec<PointF>>) {
        let polygon = polygon.filter(|p| p.len() >= 3);
        if self.map_crop != polygon {
            self.map_crop = polygon;
            self.raise_changed();
        }
    }

    /// The polygon of the crop of the map, if any.
    pub fn map_crop(&self) -> Option<&[PointF]> {
        self.map_crop.as_deref()
    }

    /// Veils the map outside the crop instead of hiding it, to edit the crop on screen (not in the C#). Printing
    /// always hides it.
    pub fn set_map_crop_veiled(&mut self, veiled: bool) {
        if self.map_crop_veiled != veiled {
            self.map_crop_veiled = veiled;
            self.raise_changed();
        }
    }

    /// The polygon to clip the map with: the crop, unless it is only veiled on screen.
    fn map_crop_clip(&self) -> Option<&[PointF]> {
        if self.map_crop_veiled && !self.printing { None } else { self.map_crop.as_deref() }
    }

    /// The parts of a closed polygon.
    fn polygon_parts(points: &[PointF]) -> Vec<GraphicsPathPart> {
        vec![
            GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![points[0]]),
            GraphicsPathPart::new(GraphicsPathPartKind::Lines, points[1..].to_vec()),
            GraphicsPathPart::new(GraphicsPathPartKind::Close, Vec::new()),
        ]
    }

    /// Starts clipping the map to the crop; gives whether a clip was pushed, to pop it after the map.
    fn push_map_crop(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<bool> {
        match self.map_crop_clip() {
            Some(polygon) => {
                g.push_clip_parts(&MapDisplay::polygon_parts(polygon), AreaFillMode::Alternate)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Veils the visible rectangle outside the crop with 70 % white, while the crop is edited on screen.
    fn draw_map_crop_veil(&self, g: &mut dyn GraphicsTarget, vis_rect: RectangleF) -> GraphicsResult<()> {
        let Some(polygon) = self.map_crop.as_deref().filter(|_| self.map_crop_veiled && !self.printing) else {
            return Ok(());
        };
        let outer = [
            PointF::new(vis_rect.left(), vis_rect.top()),
            PointF::new(vis_rect.right(), vis_rect.top()),
            PointF::new(vis_rect.right(), vis_rect.bottom()),
            PointF::new(vis_rect.left(), vis_rect.bottom()),
        ];
        let mut parts = MapDisplay::polygon_parts(&outer);
        parts.extend(MapDisplay::polygon_parts(polygon));
        let brush = GraphicsKey::new();
        g.create_solid_brush(brush, CmykColor::from_cmyka(0.0, 0.0, 0.0, 0.0, 0.7))?;
        g.push_anti_aliasing(false)?;
        g.fill_path_parts(brush, &parts, AreaFillMode::Alternate)?;
        g.pop_anti_aliasing()
    }

    /// Dims the bitmap of a bitmap or PDF map when the intensity is below 0.99 and the bitmap is not too large
    /// (36 million pixels), otherwise drops the dimmed bitmap (`UpdateDimmedBitmap`).
    pub fn update_dimmed_bitmap(&mut self) {
        self.dimmed_bitmap = None;
        let Some(bitmap) = &self.bitmap else { return };
        if matches!(self.map_type, MapType::Bitmap | MapType::PDF)
            && self.map_intensity < 0.99
            && i64::from(bitmap.pixel_width()) * i64::from(bitmap.pixel_height()) < 36_000_000
        {
            // The color converter does not matter: only a bitmap is drawn.
            self.dimmed_bitmap = self.dim_bitmap(bitmap.as_ref()).ok();
        }
    }

    /// Draws the bitmap at the map intensity on a new bitmap of its size.
    fn dim_bitmap(&self, bitmap: &dyn GraphicsBitmap) -> GraphicsResult<Arc<dyn GraphicsBitmap>> {
        let (width, height) = (bitmap.pixel_width(), bitmap.pixel_height());
        let mut target = self.services.bitmap_graphics_target_provider.create_bitmap_graphics_target(
            width,
            height,
            CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0),
            Arc::new(DefaultColorConverter),
        )?;
        target.set_intensity(self.map_intensity)?;
        target.draw_bitmap(
            bitmap,
            RectangleF::new(0.0, 0.0, width as f32, height as f32),
            BitmapScaling::NearestNeighbor,
        )?;
        Ok(Arc::from(target.finish_bitmap()?))
    }

    /// Draws the OCAD map (`DrawOcadMap`).
    fn draw_ocad_map(
        &self,
        g: &mut dyn GraphicsTarget,
        vis_rect: RectangleF,
        render_options: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
    ) -> GraphicsResult<()> {
        match &self.map {
            Some(map) => map.draw(g, vis_rect, render_options, throw_on_cancel),
            None => Ok(()),
        }
    }

    /// Draws the bitmap map (`DrawBitmapMap`), dimmed with the dimmed bitmap or, without one, with a translucent
    /// white rectangle on top.
    fn draw_bitmap_map(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let Some(bitmap) = &self.bitmap else { return Ok(()) };
        g.push_transform(&self.bitmap_transform(bitmap.as_ref()))?;

        let mut scaling_mode =
            if self.antialiased { BitmapScaling::MediumQuality } else { BitmapScaling::NearestNeighbor };
        if i64::from(bitmap.pixel_height()) * i64::from(bitmap.pixel_width()) > 50_000_000 {
            scaling_mode = BitmapScaling::NearestNeighbor; // No high quality scaling for very large bitmaps.
        }

        // The dimmed bitmap if there is one.
        let source_bitmap = self.dimmed_bitmap.as_ref().unwrap_or(bitmap);
        let rect = RectangleF::new(0.0, 0.0, bitmap.pixel_width() as f32, bitmap.pixel_height() as f32);
        g.draw_bitmap(source_bitmap.as_ref(), rect, scaling_mode)?;

        if self.map_intensity < 0.99 && self.dimmed_bitmap.is_none() {
            // Dimming wanted without a dimmed bitmap: a translucent white on top.
            let dimmed_white = CmykColor::from_cmyka(0.0, 0.0, 0.0, 0.0, 1.0 - self.map_intensity);
            let brush = GraphicsKey::new();
            g.create_solid_brush(brush, dimmed_white)?;
            g.fill_rectangle(brush, rect)?;
        }

        g.pop_transform()
    }

    /// The PNG file of a PDF map, if any (`pdfMapFile.PngFileName`).
    pub fn pdf_png_file(&self) -> Option<&str> {
        self.pdf_png_file.as_deref()
    }

    /// Writes the bitmap of a bitmap or PDF map in a format and returns its resolution (`WriteBitmapMap`).
    pub fn write_bitmap_map(
        &self,
        file_name: &str,
        format: crate::graphics_target::GraphicsBitmapFormat,
    ) -> Result<f32, MapDisplayError> {
        let bitmap = self.bitmap.as_ref().ok_or_else(|| MapDisplayError("no bitmap map".to_string()))?;
        let mut data = Vec::new();
        bitmap.write_to_stream(format, &mut data, 100).map_err(|e| MapDisplayError(e.to_string()))?;
        std::fs::write(file_name, data).map_err(|e| MapDisplayError(format!("{file_name}: {e}")))?;
        Ok(self.bitmap_dpi)
    }

    /// The OCAD id of the color just below a color of a map, if any (`ColorIdBelow`).
    fn color_id_below(map: &Map, color_id: i16) -> Option<i32> {
        let all_colors = map.all_colors();
        let index = all_colors.iter().position(|sc| sc.ocad_id() == color_id)?;
        (index > 0).then(|| i32::from(all_colors[index - 1].ocad_id()))
    }

    /// Draws the map and the courses onto a graphics target (`Draw(IGraphicsTarget, ...)`). The color model is
    /// that of the target; the target should support blending for the purple.
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        vis_rect: RectangleF,
        min_resolution: f32,
        throw_on_cancel: ThrowOnCancel<'_>,
    ) -> GraphicsResult<()> {
        self.draw_helper(g, vis_rect, min_resolution, throw_on_cancel)
    }

    /// The color converter of the color model.
    pub fn color_converter(&self) -> Arc<dyn ColorConverter> {
        match self.color_model {
            ColorModel::CMYK => SwopColorConverter::instance(),
            // The same SWOP conversion as for the screen, so that RGB images look like the map on the screen (the OCAD
            // formula of `DefaultColorConverter` gives lighter, neon-like colors).
            ColorModel::RGB => SwopColorConverter::instance(),
        }
    }

    /// Draws the map and the courses onto a bitmap: the bitmap is cleared to white, then `transform` maps world
    /// coordinates onto it (`Draw(IGraphicsBitmap, Matrix, RectangleF?)`).
    ///
    /// As in the C#, `clip_rect` is not used: the visible rectangle is the whole bitmap.
    pub fn draw_bitmap(
        &self,
        bitmap: &mut dyn GraphicsBitmap,
        transform: &Matrix,
        clip_rect: Option<RectangleF>,
    ) -> GraphicsResult<()> {
        let _ = clip_rect;
        if bitmap.pixel_height() == 0 || bitmap.pixel_width() == 0 {
            return Ok(());
        }
        if bitmap.must_copy_bits_for_graphics_target() {
            return Err(GraphicsError::InvalidOperation("Bitmap must allow non-copying graphics target".to_string()));
        }
        let (pixel_width, pixel_height) = (bitmap.pixel_width() as f32, bitmap.pixel_height() as f32);
        let mut g = bitmap.get_graphics_target(false, Some(self.color_converter()))?;

        // Clear the bitmap with white.
        let entire_bitmap_rect = RectangleF::from_ltrb(-10.0, -10.0, pixel_width + 10.0, pixel_height + 10.0);
        let white_brush = GraphicsKey::new();
        g.create_solid_brush(white_brush, CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0))?;
        g.fill_rectangle(white_brush, entire_bitmap_rect)?;

        g.push_transform(transform)?;
        let min_resolution = get_min_resolution(transform);
        let mut transform_inverse = *transform;
        transform_inverse
            .invert()
            .map_err(|_| GraphicsError::InvalidOperation("the transform is not invertible".to_string()))?;
        let clip_bounds = transform_rectangle(&transform_inverse, RectangleF::new(0.0, 0.0, pixel_width, pixel_height));

        self.draw_helper(g.as_mut(), clip_bounds, min_resolution, None)?;
        g.finish_bitmap()?;
        Ok(())
    }

    /// Draws the map and the courses (`DrawHelper`): the map (below the lower purple when there is a lower purple
    /// layer), the course map (its lower purple), the map above the lower purple and the rest of the course map,
    /// then the routes and the print area outline.
    fn draw_helper(
        &self,
        g: &mut dyn GraphicsTarget,
        vis_rect: RectangleF,
        min_resolution: f32,
        throw_on_cancel: ThrowOnCancel<'_>,
    ) -> GraphicsResult<()> {
        let check_cancel = || throw_on_cancel.map_or(Ok(()), |f| f());
        check_cancel()?;

        let mut render_options = RenderOptions { min_resolution, ..RenderOptions::default() };

        // The color just below the white-out of the course map divides the lower and upper purple.
        let color_id_below_white_out = match (self.lower_purple_map_layer, &self.course_map) {
            (Some(_), Some(course_map)) => MapDisplay::color_id_below(course_map, WHITEOUT_COLOR_OCADID),
            _ => None,
        };

        // No pattern bitmaps when printing (problems with some printer drivers, best quality wanted) or when
        // anti-aliased and zoomed in very far.
        render_options.use_pattern_bitmaps = !(self.printing || (self.antialiased && min_resolution < 0.007));
        render_options.show_symbol_bounds = self.show_bounds;
        render_options.render_templates = RenderTemplateOption::MapAndTemplates;
        render_options.blend_overprinted_colors = self.ocad_overprint_effect;
        let anti_alias = !self.printing && self.antialiased; // Never anti-alias on a printer.

        // First the map itself.
        match self.map_type {
            MapType::OCAD => {
                let save_intensity = g.intensity();
                g.set_intensity(self.map_intensity)?;
                g.push_anti_aliasing(anti_alias)?;
                if self.lower_purple_map_layer.is_some() {
                    // Only the part below the lower purple.
                    render_options.color_begin_draw_exclusive = None;
                    render_options.color_end_draw_inclusive = self.lower_purple_map_layer;
                }
                let clipped = self.push_map_crop(g)?;
                self.draw_ocad_map(g, vis_rect, &render_options, throw_on_cancel)?;
                if clipped {
                    g.pop_clip()?;
                }
                g.pop_anti_aliasing()?;
                g.set_intensity(save_intensity)?;
            }
            MapType::Bitmap | MapType::PDF => {
                g.push_anti_aliasing(anti_alias)?;
                let clipped = self.push_map_crop(g)?;
                self.draw_bitmap_map(g)?;
                if clipped {
                    g.pop_clip()?;
                }
                g.pop_anti_aliasing()?;
            }
            MapType::None => {}
        }

        // Then the course map on top.
        if self.lower_purple_map_layer.is_some() {
            // Only the part below the white-out layer, which is all of the lower purple.
            render_options.color_begin_draw_exclusive = None;
            render_options.color_end_draw_inclusive = color_id_below_white_out;
        }
        self.draw_course_map(g, vis_rect, &mut render_options)?;

        if self.map_type == MapType::OCAD && self.lower_purple_map_layer.is_some() {
            // The part of the map above the lower purple.
            let save_intensity = g.intensity();
            g.set_intensity(self.map_intensity)?;
            g.push_anti_aliasing(anti_alias)?;
            render_options.color_begin_draw_exclusive = self.lower_purple_map_layer;
            render_options.color_end_draw_inclusive = None;
            let clipped = self.push_map_crop(g)?;
            self.draw_ocad_map(g, vis_rect, &render_options, throw_on_cancel)?;
            if clipped {
                g.pop_clip()?;
            }
            g.pop_anti_aliasing()?;
            g.set_intensity(save_intensity)?;

            // The rest of the course map on top.
            check_cancel()?;
            render_options.color_begin_draw_exclusive = color_id_below_white_out;
            render_options.color_end_draw_inclusive = None;
            self.draw_course_map(g, vis_rect, &mut render_options)?;
        }

        self.draw_map_crop_veil(g, vis_rect)?;

        check_cancel()?;
        self.draw_route_overlay(g)?;

        check_cancel()?;
        self.draw_print_area_outline(g, vis_rect)
    }

    /// Draws the route choice lines: the blue ones first, then the red and the green ones, then the selected one on
    /// top; translucent, with a glow, so that crossing routes all stay visible.
    fn draw_route_overlay(&self, g: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let Some(route_overlay) = self.route_overlay.as_ref().filter(|_| !self.printing) else { return Ok(()) };
        let layer = |line: &RouteOverlayLine| -> u8 {
            if line.selected {
                3
            } else {
                match line.color {
                    RouteColor::Other => 0,
                    RouteColor::Shortest => 1,
                    RouteColor::Best => 2,
                }
            }
        };
        g.push_anti_aliasing(true)?;
        for current in 0..4 {
            for line in route_overlay {
                if layer(line) != current || line.path.len() < 2 {
                    continue;
                }
                let rgb = route_rgb(line.color);
                let width = if line.selected { SELECTED_ROUTE_WIDTH } else { ROUTE_WIDTH };
                // As in Condes, the lines are translucent and dark, so a route under another one still shows and
                // none disappears: a wide, faint glow of the route color lightened towards white, then the darker
                // core of the line over it. The layers still decide which one is on top where they cross.
                let glow = [rgb[0] * 0.5 + 0.5, rgb[1] * 0.5 + 0.5, rgb[2] * 0.5 + 0.5, ROUTE_GLOW_ALPHA];
                for (color, w) in [(glow, width * ROUTE_GLOW_WIDTH), ([rgb[0], rgb[1], rgb[2], ROUTE_ALPHA], width)] {
                    let pen = GraphicsKey::new();
                    g.create_screen_pen(pen, color, w, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
                    g.draw_polyline(pen, &line.path)?;
                }
            }
        }
        // The numbers of the routes, over every line, so that each route is told from the others (the color alone is
        // not enough, and the route choice panel names them by number).
        for line in route_overlay {
            if let (Some(number), Some(at)) = (line.number, line.label_point()) {
                self.draw_route_number(g, number, at, route_rgb(line.color))?;
            }
        }
        g.pop_anti_aliasing()
    }

    /// Draws the number of a route centered on a point: the color of the route inside a light outline, so that it
    /// reads over the map and over the lines.
    fn draw_route_number(
        &self,
        g: &mut dyn GraphicsTarget,
        number: usize,
        at: PointF,
        rgb: [f32; 3],
    ) -> GraphicsResult<()> {
        let text = number.to_string();
        let effects = TextEffects::BOLD;
        let font = GraphicsKey::new();
        g.create_font(font, ROUTE_NUMBER_FONT, ROUTE_NUMBER_SIZE, effects)?;
        // Centered with the measured size of the text; without metrics, a digit is about 0.6 of the height wide.
        let (width, height) =
            match self.services.text_metrics.get_text_face_metrics(ROUTE_NUMBER_FONT, ROUTE_NUMBER_SIZE, effects) {
                Ok(metrics) => {
                    let size = metrics.get_text_size(&text);
                    (size.width, size.height)
                }
                Err(_) => (0.6 * ROUTE_NUMBER_SIZE * text.len() as f32, ROUTE_NUMBER_SIZE),
            };
        let upper_left = PointF::new(at.x - width / 2.0, at.y - height / 2.0);
        let (outline, fill) = (GraphicsKey::new(), GraphicsKey::new());
        g.create_pen(
            outline,
            CmykColor::from_rgba(1.0, 1.0, 1.0, 0.85),
            ROUTE_NUMBER_SIZE * 0.22,
            LineCapMode::Round,
            LineJoinMode::Round,
            5.0,
        )?;
        g.create_solid_brush(fill, CmykColor::from_rgb(rgb[0], rgb[1], rgb[2]))?;
        // The map is drawn with the y axis pointing up, and the text would come out upside down: it is mirrored back
        // around its own center line.
        g.push_transform(&Matrix::from_elements(1.0, 0.0, 0.0, -1.0, 0.0, 2.0 * at.y))?;
        let drawn = g
            .draw_text_outline(&text, font, outline, upper_left)
            .and_then(|()| g.draw_text(&text, font, fill, upper_left));
        g.pop_transform()?;
        drawn
    }

    /// Draws the course map, anti-aliased unless printing and always blended (`DrawCourseMap`).
    fn draw_course_map(
        &self,
        g: &mut dyn GraphicsTarget,
        vis_rect: RectangleF,
        render_options: &mut RenderOptions,
    ) -> GraphicsResult<()> {
        g.push_anti_aliasing(!self.printing)?;
        // Always turn blending on, then restore it.
        let save_blend_overprinted_colors = render_options.blend_overprinted_colors;
        render_options.blend_overprinted_colors = true;
        let result = match &self.course_map {
            Some(course_map) => course_map.draw(g, vis_rect, render_options, None),
            None => Ok(()),
        };
        render_options.blend_overprinted_colors = save_blend_overprinted_colors;
        result?;
        g.pop_anti_aliasing()
    }

    /// Draws a gray veil outside the print area (`DrawPrintAreaOutline`).
    fn draw_print_area_outline(&self, g: &mut dyn GraphicsTarget, vis_rect: RectangleF) -> GraphicsResult<()> {
        g.push_anti_aliasing(false)?;
        if let Some(print_area) = self.print_area.filter(|area| !area.contains_rect(vis_rect)) {
            let brush = GraphicsKey::new();
            g.create_solid_brush(brush, CmykColor::from_cmyka(0.0, 0.0, 0.0, 1.0, 0.12))?;
            if print_area.top() > vis_rect.top() {
                let draw = RectangleF::from_ltrb(vis_rect.left(), vis_rect.top(), vis_rect.right(), print_area.top());
                g.fill_rectangle(brush, draw)?;
            }
            if print_area.bottom() < vis_rect.bottom() {
                let draw =
                    RectangleF::from_ltrb(vis_rect.left(), print_area.bottom(), vis_rect.right(), vis_rect.bottom());
                g.fill_rectangle(brush, draw)?;
            }
            if print_area.left() > vis_rect.left() {
                let draw =
                    RectangleF::from_ltrb(vis_rect.left(), print_area.top(), print_area.left(), print_area.bottom());
                g.fill_rectangle(brush, draw)?;
            }
            if print_area.right() < vis_rect.right() {
                let draw =
                    RectangleF::from_ltrb(print_area.right(), print_area.top(), vis_rect.right(), print_area.bottom());
                g.fill_rectangle(brush, draw)?;
            }
        }
        g.pop_anti_aliasing()
    }

    /// Adds a listener of the `Changed` event.
    pub fn on_changed(&mut self, handler: MapDisplayChanged) {
        self.changed.push(handler);
    }

    /// Raises the `Changed` event (`RaiseChanged`).
    fn raise_changed(&self) {
        for handler in &self.changed {
            handler();
        }
    }
}

/// The size in world coordinates of one pixel of a transform (`GetMinResolution`).
pub fn get_min_resolution(transform: &Matrix) -> f32 {
    let mut m = *transform;
    // A singular transform draws nothing; the C# Invert would throw.
    let _ = m.invert();
    transform_distance(1.0, &m)
}

#[cfg(test)]
mod tests_cor {
    use super::*;

    /// The OCAD formula turns a full cyan into the neon (0, 255, 255); the SWOP profile, used for the screen and now
    /// also for the RGB model, gives the darker cyan of the printed ink.
    #[test]
    fn swop_cyan_is_darker_than_the_ocad_formula() {
        let cyan = CmykColor::from_cmyk(1.0, 0.0, 0.0, 0.0);
        let ocad = DefaultColorConverter.to_color(cyan);
        let swop = SwopColorConverter::instance().to_color(cyan);
        assert_eq!((ocad.r, ocad.g, ocad.b), (0, 255, 255));
        assert!(swop.g < 230 && swop.b < 255, "{swop:?}");
    }
}
