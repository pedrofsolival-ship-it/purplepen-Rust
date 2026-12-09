//! The templates of a map (`Map.cs`): [`TemplateInfo`], the file loader ([`FileLoader`], `IFileLoader`), the loading
//! errors and the loaded templates (`LoadedTemplate`, `UnloadableTemplate`, `BitmapTemplate`,
//! `OcadFileTemplate`).
//!
//! Differences from the C# code:
//!
//! - the loaded templates are shared (`Arc`), loaded on demand by the map and cached under a lock, because the
//!   C# `LoadTemplates` runs inside a read lock;
//! - `IFileLoader.LoadMap` returns an `Option<Map>` and `LoadBitmap` an `Option<Box<dyn GraphicsBitmap>>`, where
//!   C# returns `null`; a map or bitmap that cannot be loaded is a template with a [`LoadingError`];
//! - a template whose loader is missing (the map was made with [`Map::new`](super::Map::new)) is
//!   `FileNotReadable`, where C# would throw a `NullReferenceException`;
//! - `TemplateInfo` equality ignores `drawAboveMap`, as `TemplateInfo.Equals`, and compares the file loaders by
//!   identity.

use super::{Map, RenderOptions, ThrowOnCancel};
use pp_graphics::geometry::{PointF, RectangleF, SizeF, bounds_of_transformed_rectangle};
use pp_graphics::graphics_target::{BitmapScaling, GraphicsBitmap, GraphicsError, GraphicsResult, GraphicsTarget};
use pp_graphics::matrix::{Matrix, MatrixOrder};
use std::fmt::Debug;
use std::sync::Arc;

/// What a path is (`FileKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// The file does not exist.
    DoesntExist,
    /// The file cannot be read.
    NotReadable,
    /// An OCAD file.
    OcadFile,
    /// Another file, taken to be a bitmap.
    OtherFile,
}

/// Loads the files that a map refers to (`IFileLoader`).
pub trait FileLoader: Send + Sync + Debug {
    /// Determines the existence and kind of a file (`CheckFileKind`).
    fn check_file_kind(&self, path: &str) -> FileKind;

    /// Loads a bitmap from a path; `None` when the format is not good (`LoadBitmap`).
    fn load_bitmap(&self, path: &str, is_template: bool) -> Option<Box<dyn GraphicsBitmap>>;

    /// Loads a bitmap from its data; `None` when the format is not good (`LoadBitmapFromData`).
    fn load_bitmap_from_data(&self, data: &[u8]) -> Option<Box<dyn GraphicsBitmap>>;

    /// Loads a map from a path (`LoadMap`); `None` when it cannot be loaded.
    fn load_map(&self, path: &str, referencing_map: &Map) -> Option<Map>;

    /// Searches for a file and returns its full path, or `None` (`SearchForFile`).
    fn search_for_file(&self, path: &str) -> Option<String>;
}

/// Provides a file loader for a directory (`IFileLoaderProvider`).
pub trait FileLoaderProvider: Send + Sync {
    /// The file loader for a directory (`GetFileLoaderForDirectory`).
    fn get_file_loader_for_directory(&self, path: &str) -> Arc<dyn FileLoader>;
}

/// Errors that can occur when loading a map file or a template (`LoadingError`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LoadingError {
    /// No error.
    #[default]
    None,
    /// The file does not exist.
    FileDoesntExist,
    /// An I/O error opening or reading the file.
    FileNotReadable,
    /// The format of the image file is no good.
    ImageFileFormat,
    /// The image file is too large.
    ImageTooLarge,
}

/// Information about a template known only after trying to load it (`TemplateLoadInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TemplateLoadInfo {
    /// The error, if any (`LoadingError`).
    pub loading_error: LoadingError,
    /// The width of a bitmap in pixels (`PixelWidth`).
    pub pixel_width: i32,
    /// The height of a bitmap in pixels (`PixelHeight`).
    pub pixel_height: i32,
}

impl TemplateLoadInfo {
    /// Load information with an error and a size of zero pixels (`TemplateLoadInfo(loadingError)`).
    pub fn new(loading_error: LoadingError) -> TemplateLoadInfo {
        TemplateLoadInfo { loading_error, pixel_width: 0, pixel_height: 0 }
    }

    /// Load information with an error and a size in pixels.
    pub fn with_size(loading_error: LoadingError, pixel_width: i32, pixel_height: i32) -> TemplateLoadInfo {
        TemplateLoadInfo { loading_error, pixel_width, pixel_height }
    }
}

/// Information about a template of the map (`TemplateInfo`).
#[derive(Debug, Clone)]
pub struct TemplateInfo {
    /// The absolute file name of the template (`absoluteFileName`).
    pub absolute_file_name: Option<String>,
    /// The center point (`centerPoint`).
    pub center_point: PointF,
    /// The resolution of a bitmap template (`dpi`).
    pub dpi: f32,
    /// The angle in degrees (`angle`).
    pub angle: f32,
    /// The horizontal scale (`scaleX`).
    pub scale_x: f32,
    /// The vertical scale (`scaleY`).
    pub scale_y: f32,
    /// The shear angle (`shearAngle`).
    pub shear_angle: f32,
    /// Whether the template is visible (`visible`).
    pub visible: bool,
    /// Whether the template is drawn above the map (`drawAboveMap`).
    pub draw_above_map: bool,
    /// The loader of the file, `None` for the loader of the map (`fileLoader`).
    pub file_loader: Option<Arc<dyn FileLoader>>,
}

impl PartialEq for TemplateInfo {
    /// `TemplateInfo.Equals`: everything but `drawAboveMap`; the file loaders must be the same object.
    fn eq(&self, other: &TemplateInfo) -> bool {
        let same_loader = match (&self.file_loader, &other.file_loader) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        self.absolute_file_name == other.absolute_file_name
            && self.angle == other.angle
            && self.center_point == other.center_point
            && self.dpi == other.dpi
            && same_loader
            && self.scale_x == other.scale_x
            && self.scale_y == other.scale_y
            && self.shear_angle == other.shear_angle
            && self.visible == other.visible
    }
}

impl TemplateInfo {
    /// A template with no scaling; the shear angle is the angle
    /// (`TemplateInfo(absoluteFileName, centerPoint, dpi, angle, visible)`).
    pub fn new(
        absolute_file_name: Option<String>,
        center_point: PointF,
        dpi: f32,
        angle: f32,
        visible: bool,
    ) -> TemplateInfo {
        TemplateInfo::new_with_loader(absolute_file_name, center_point, dpi, angle, visible, None)
    }

    /// A template with no scaling and a file loader (`TemplateInfo(..., visible, fileLoader)`).
    pub fn new_with_loader(
        absolute_file_name: Option<String>,
        center_point: PointF,
        dpi: f32,
        angle: f32,
        visible: bool,
        file_loader: Option<Arc<dyn FileLoader>>,
    ) -> TemplateInfo {
        TemplateInfo {
            absolute_file_name,
            center_point,
            dpi,
            angle,
            scale_x: 1.0,
            scale_y: 1.0,
            shear_angle: angle,
            visible,
            draw_above_map: false,
            file_loader,
        }
    }

    /// A template with scales and a shear angle
    /// (`TemplateInfo(absoluteFileName, centerPoint, dpi, angle, scaleX, scaleY, shearAngle, visible)`).
    #[allow(clippy::too_many_arguments)]
    pub fn with_scale(
        absolute_file_name: Option<String>,
        center_point: PointF,
        dpi: f32,
        angle: f32,
        scale_x: f32,
        scale_y: f32,
        shear_angle: f32,
        visible: bool,
    ) -> TemplateInfo {
        TemplateInfo::with_scale_and_loader(
            absolute_file_name,
            center_point,
            dpi,
            angle,
            scale_x,
            scale_y,
            shear_angle,
            visible,
            None,
            false,
        )
    }

    /// A template with scales, a shear angle, a file loader and the placement above or below the map (the
    /// constructors of `TemplateInfo` with `fileLoader` and `drawAboveMap`).
    #[allow(clippy::too_many_arguments)]
    pub fn with_scale_and_loader(
        absolute_file_name: Option<String>,
        center_point: PointF,
        dpi: f32,
        angle: f32,
        scale_x: f32,
        scale_y: f32,
        shear_angle: f32,
        visible: bool,
        file_loader: Option<Arc<dyn FileLoader>>,
        draw_above_map: bool,
    ) -> TemplateInfo {
        TemplateInfo {
            absolute_file_name,
            center_point,
            dpi,
            angle,
            scale_x,
            scale_y,
            shear_angle,
            visible,
            draw_above_map,
            file_loader,
        }
    }

    /// A template from the six elements of a world file transform
    /// (`TemplateInfo(absoluteFileName, transformElements, visible, fileLoader, drawAboveMap)`).
    pub fn from_transform_elements(
        absolute_file_name: Option<String>,
        transform_elements: &[f32; 6],
        visible: bool,
        file_loader: Option<Arc<dyn FileLoader>>,
        draw_above_map: bool,
    ) -> TemplateInfo {
        let (angle, skew, scale_x, scale_y, translate) = get_transform_parameters(transform_elements);
        TemplateInfo {
            absolute_file_name,
            center_point: translate,
            dpi: 25.4 / scale_x,
            angle,
            scale_x: 1.0,                // uses DPI for scaling instead.
            scale_y: -scale_y / scale_x, // negative because that's how world file parameters work.
            shear_angle: skew,
            visible,
            draw_above_map,
            file_loader,
        }
    }

    /// A copy with another file name (`UpdateFileName`).
    pub fn update_file_name(&self, new_file_name: Option<String>) -> TemplateInfo {
        TemplateInfo { absolute_file_name: new_file_name, ..self.clone() }
    }

    /// A copy with another visibility (`UpdateVisible`).
    pub fn update_visible(&self, new_visible: bool) -> TemplateInfo {
        TemplateInfo { visible: new_visible, ..self.clone() }
    }

    /// The transform from bitmap coordinates to map coordinates (`CalculateTransform`, `internal` in C#).
    pub fn calculate_transform(&self) -> Matrix {
        let mut translate = Matrix::new();
        translate.translate(self.center_point.x, self.center_point.y);

        let mut rotate = Matrix::new();
        rotate.rotate(self.angle);

        let mut scale = Matrix::new();
        scale.scale(self.scale_x * 25.4 / self.dpi, -self.scale_y * 25.4 / self.dpi);

        let mut shear = Matrix::new();
        let theta = f64::from(self.angle - self.shear_angle) * std::f64::consts::PI / 180.0;
        shear.scale(1.0, theta.cos() as f32);
        shear.shear(theta.sin() as f32, 0.0);

        let mut result = Matrix::new();
        result.multiply_order(&translate, MatrixOrder::Prepend);
        result.multiply_order(&rotate, MatrixOrder::Prepend);
        result.multiply_order(&shear, MatrixOrder::Prepend);
        result.multiply_order(&scale, MatrixOrder::Prepend);
        result
    }
}

/// Given six parameters of a matrix transform, such as from a world file, the angle, skew, scales and translation:
/// the reverse of `calculate_transform` (`GetTransformParameters`).
fn get_transform_parameters(elements: &[f32; 6]) -> (f32, f32, f32, f32, PointF) {
    // The arithmetic on the elements is in `float`, as in C#.
    let angle = (f64::from(elements[1]).atan2(f64::from(elements[0])) / (std::f64::consts::PI / 180.0)) as f32;
    let denom = f64::from(elements[0] * elements[0] + elements[1] * elements[1]);
    let scale_x = denom.sqrt() as f32;
    let mut scale_y = (elements[0] * elements[3] - elements[2] * elements[1]) / scale_x;
    let theta = f64::from((elements[0] * elements[2] + elements[1] * elements[3]) * (scale_x / scale_y)).atan2(denom);
    scale_y *= (1.0 / theta.cos()) as f32; // compensate for the weird way OCAD does skew.
    let skew = angle - (theta / (std::f64::consts::PI / 180.0)) as f32;
    (angle, skew, scale_x, scale_y, PointF::new(elements[4], elements[5]))
}

/// The kinds of loaded template.
#[derive(Debug)]
enum LoadedKind {
    /// A template that could not be loaded (`UnloadableTemplate`).
    Unloadable(LoadingError),
    /// A bitmap template (`BitmapTemplate`).
    Bitmap(BitmapTemplate),
    /// A template that is an OCAD map (`OcadFileTemplate`).
    Ocad(Box<OcadFileTemplate>),
}

/// A template whose file is loaded; loaded on demand, when a drawing operation that draws the templates is run
/// (`LoadedTemplate`).
#[derive(Debug)]
pub struct LoadedTemplate {
    /// Whether the template is drawn above the map (`DrawAboveMap`).
    draw_above_map: bool,
    /// The kind of template and its data.
    kind: LoadedKind,
}

impl LoadedTemplate {
    /// Loads a template of an owning map (`LoadedTemplate.Create`).
    pub fn create(owning_map: &Map, template_info: &TemplateInfo) -> LoadedTemplate {
        let loader = template_info.file_loader.clone().or_else(|| owning_map.file_loader().cloned());
        let file_name = template_info.absolute_file_name.as_deref().unwrap_or("");
        let kind = match loader {
            None => LoadedKind::Unloadable(LoadingError::FileNotReadable),
            Some(loader) => match loader.check_file_kind(file_name) {
                FileKind::OtherFile => LoadedKind::Bitmap(BitmapTemplate::new(loader.as_ref(), template_info)),
                FileKind::OcadFile => match OcadFileTemplate::new(owning_map, loader.as_ref(), template_info) {
                    Some(t) => LoadedKind::Ocad(Box::new(t)),
                    None => LoadedKind::Unloadable(LoadingError::FileNotReadable),
                },
                FileKind::DoesntExist => LoadedKind::Unloadable(LoadingError::FileDoesntExist),
                FileKind::NotReadable => LoadedKind::Unloadable(LoadingError::FileNotReadable),
            },
        };
        LoadedTemplate { draw_above_map: template_info.draw_above_map, kind }
    }

    /// Whether the template is drawn above the map (`DrawAboveMap`).
    pub fn draw_above_map(&self) -> bool {
        self.draw_above_map
    }

    /// The bounds of the template in map coordinates (`GetBounds`).
    pub fn get_bounds(&self, template_recursion_count: i32) -> RectangleF {
        match &self.kind {
            LoadedKind::Unloadable(_) => RectangleF::default(),
            LoadedKind::Bitmap(b) => b.get_bounds(),
            LoadedKind::Ocad(o) => o.get_bounds(template_recursion_count),
        }
    }

    /// Draws the template (`Draw`).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
        template_recursion_count: i32,
    ) -> GraphicsResult<()> {
        match &self.kind {
            LoadedKind::Unloadable(_) => Ok(()),
            LoadedKind::Bitmap(b) => b.draw(g, rect),
            LoadedKind::Ocad(o) => o.draw(g, rect, render_opts, throw_on_cancel, template_recursion_count),
        }
    }

    /// What loading the template gave (`GetTemplateLoadInfo`).
    pub fn get_template_load_info(&self) -> TemplateLoadInfo {
        match &self.kind {
            LoadedKind::Unloadable(error) => TemplateLoadInfo::new(*error),
            LoadedKind::Bitmap(b) => b.get_template_load_info(),
            LoadedKind::Ocad(_) => TemplateLoadInfo::new(LoadingError::None),
        }
    }

    /// The full paths of the files that the template refers to; only a template that is a map has any
    /// (`GetReferencedFiles`).
    pub fn get_referenced_files(&self, template_recursion_count: i32) -> Vec<String> {
        match &self.kind {
            LoadedKind::Ocad(o) => o.map.get_referenced_files(template_recursion_count),
            _ => Vec::new(),
        }
    }
}

/// A bitmap template (`BitmapTemplate`).
struct BitmapTemplate {
    /// The bitmap, `None` when its format is no good.
    bitmap: Option<Box<dyn GraphicsBitmap>>,
    /// The transform from the centered bitmap to the map.
    transform: Matrix,
    /// The size in pixels, before transformation.
    size: SizeF,
}

impl BitmapTemplate {
    /// Loads the bitmap of a template.
    fn new(loader: &dyn FileLoader, template_info: &TemplateInfo) -> BitmapTemplate {
        let bitmap = loader.load_bitmap(template_info.absolute_file_name.as_deref().unwrap_or(""), true);
        let size = match &bitmap {
            None => SizeF::default(),
            Some(b) => SizeF::new(b.pixel_width() as f32, b.pixel_height() as f32),
        };
        BitmapTemplate { bitmap, transform: template_info.calculate_transform(), size }
    }

    /// `GetTemplateLoadInfo`.
    fn get_template_load_info(&self) -> TemplateLoadInfo {
        match &self.bitmap {
            None => TemplateLoadInfo::new(LoadingError::ImageFileFormat),
            Some(b) => TemplateLoadInfo::with_size(LoadingError::None, b.pixel_width(), b.pixel_height()),
        }
    }

    /// `GetBounds`.
    fn get_bounds(&self) -> RectangleF {
        bounds_of_transformed_rectangle(
            RectangleF::new(-self.size.width / 2.0, -self.size.height / 2.0, self.size.width, self.size.height),
            &self.transform,
        )
    }

    /// `Draw`.
    fn draw(&self, g: &mut dyn GraphicsTarget, rect: RectangleF) -> GraphicsResult<()> {
        let Some(bitmap) = &self.bitmap else {
            return Ok(());
        };
        let (can_clip, clipped_bitmap, clipped_rect) = self.compute_clipped_bitmap(rect)?;
        if can_clip && (clipped_bitmap.width <= 0.0 || clipped_bitmap.height <= 0.0) {
            return Ok(()); // Nothing to draw.
        }

        g.push_transform(&self.transform)?;
        let drawn = if can_clip {
            g.draw_bitmap_part(
                bitmap.as_ref(),
                clipped_bitmap.left() as i32,
                clipped_bitmap.top() as i32,
                clipped_bitmap.width as i32,
                clipped_bitmap.height as i32,
                clipped_rect,
                BitmapScaling::MediumQuality,
            )
        } else {
            let rectangle =
                RectangleF::new(-self.size.width / 2.0, -self.size.height / 2.0, self.size.width, self.size.height);
            g.draw_bitmap(bitmap.as_ref(), rectangle, BitmapScaling::MediumQuality)
        };
        let popped = g.pop_transform();
        drawn?;
        popped
    }

    /// Whether only part of the bitmap needs drawing, and if so the source and destination rectangles
    /// (`ComputeClippedBitmap`).
    fn compute_clipped_bitmap(&self, dest_rect: RectangleF) -> GraphicsResult<(bool, RectangleF, RectangleF)> {
        // The matrix "transform" maps from a rectangle with origin at the center of the bitmap to the
        // destination in paper coordinates. First, the transform and inverse transform from bitmap pixel
        // coordinates to paper.
        let mut pixel_to_paper = self.transform;
        pixel_to_paper.translate_order(-self.size.width / 2.0, -self.size.height / 2.0, MatrixOrder::Prepend);
        let mut paper_to_pixel = pixel_to_paper;
        paper_to_pixel.invert().map_err(|e| GraphicsError::InvalidOperation(e.message))?;

        // The rectangle in bitmap coordinates that maps to destRect.
        let source_rect = bounds_of_transformed_rectangle(dest_rect, &paper_to_pixel);
        if source_rect.left() <= 0.0
            && source_rect.right() >= self.size.width
            && source_rect.top() <= 0.0
            && source_rect.bottom() >= self.size.height
        {
            // The source rectangle is bigger than the bitmap, no clipping.
            let clipped_bitmap = RectangleF::new(0.0, 0.0, self.size.width, self.size.height);
            let clipped_rect =
                RectangleF::new(-self.size.width / 2.0, -self.size.height / 2.0, self.size.width, self.size.height);
            return Ok((false, clipped_bitmap, clipped_rect));
        }

        // Restrict the source rectangle to be no larger than the bitmap, rounding out to pixel coordinates.
        let left = f64::from(source_rect.left()).floor().max(0.0) as f32;
        let top = f64::from(source_rect.top()).floor().max(0.0) as f32;
        let right = f64::from(source_rect.right()).ceil().min(f64::from(self.size.width)) as f32;
        let bottom = f64::from(source_rect.bottom()).ceil().min(f64::from(self.size.height)) as f32;
        let clipped_bitmap = RectangleF::from_ltrb(left, top, right, bottom);

        // The destination is always just offset by half of width and height.
        let mut clipped_rect = clipped_bitmap;
        clipped_rect.x += -self.size.width / 2.0;
        clipped_rect.y += -self.size.height / 2.0;
        Ok((true, clipped_bitmap, clipped_rect))
    }
}

/// A template that is itself a map (`OcadFileTemplate`).
#[derive(Debug)]
struct OcadFileTemplate {
    /// The map of the template.
    map: Map,
    /// The transform from the template map to the owning map: the identity unless the real-world coordinates
    /// dictate another alignment.
    transform: Matrix,
}

impl OcadFileTemplate {
    /// Loads the map of a template; `None` when the loader cannot load it.
    fn new(owning_map: &Map, loader: &dyn FileLoader, template_info: &TemplateInfo) -> Option<OcadFileTemplate> {
        let map = loader.load_map(template_info.absolute_file_name.as_deref().unwrap_or(""), owning_map)?;
        let transform = Self::check_real_world_coords(&map, owning_map);
        Some(OcadFileTemplate { map, transform })
    }

    /// The alignment that the real-world coordinates dictate (`CheckRealWorldCoords`).
    fn check_real_world_coords(map: &Map, owning_map: &Map) -> Matrix {
        let real_coords_this_map = map.real_world_coords();
        let scale_factor_this = (map.real_world_coords().grid_scale_factor as f32) * map.map_scale() / 1000.0;
        let real_coords_owning_map = owning_map.real_world_coords();
        let scale_factor_owning =
            (owning_map.real_world_coords().grid_scale_factor as f32) * owning_map.map_scale() / 1000.0;

        let mut transform = Matrix::new();
        if real_coords_this_map.real_world_on {
            // The transformation that aligns the real-world coordinates of this map to those of the owning map.
            transform.scale_order(scale_factor_this, scale_factor_this, MatrixOrder::Append);
            transform.rotate_order(-(real_coords_this_map.real_world_angle as f32), MatrixOrder::Append);
            transform.translate_order(
                real_coords_this_map.real_world_offset_x as f32,
                real_coords_this_map.real_world_offset_y as f32,
                MatrixOrder::Append,
            );
            transform.translate_order(
                -(real_coords_owning_map.real_world_offset_x as f32),
                -(real_coords_owning_map.real_world_offset_y as f32),
                MatrixOrder::Append,
            );
            transform.rotate_order(real_coords_owning_map.real_world_angle as f32, MatrixOrder::Append);
            transform.scale_order(1.0 / scale_factor_owning, 1.0 / scale_factor_owning, MatrixOrder::Append);
        }
        transform
    }

    /// `GetBounds`.
    fn get_bounds(&self, template_recursion_count: i32) -> RectangleF {
        let map_bounds = if template_recursion_count > 15 {
            self.map.bounds()
        } else {
            self.map.get_bounds_including_templates_at(template_recursion_count + 1)
        };
        bounds_of_transformed_rectangle(map_bounds, &self.transform)
    }

    /// `Draw`.
    fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
        template_recursion_count: i32,
    ) -> GraphicsResult<()> {
        // Don't recurse more than 15 levels. Prevents unbounded recursion when a template directly or indirectly
        // has itself as a template.
        if template_recursion_count > 15 {
            return Ok(());
        }
        let template_recursion_count = template_recursion_count + 1;

        // The bounding rectangle in drawn map coordinates.
        let mut inverse = self.transform;
        inverse.invert().map_err(|e| GraphicsError::InvalidOperation(e.message))?;
        let bounding_rect = bounds_of_transformed_rectangle(rect, &inverse);

        // Draw the template map. The transform is usually the identity, but maybe not if the real-world
        // coordinates dictate another alignment.
        g.push_transform(&self.transform)?;
        let drawn = self.map.draw_at(g, bounding_rect, render_opts, throw_on_cancel, template_recursion_count);
        let popped = g.pop_transform();
        drawn?;
        popped
    }
}

impl std::fmt::Debug for BitmapTemplate {
    /// The size and whether the bitmap loaded (a bitmap has no text form).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BitmapTemplate").field("loaded", &self.bitmap.is_some()).field("size", &self.size).finish()
    }
}
