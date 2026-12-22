//! `ExportBitmap.cs` (phase 3, batch 16c): a rectangle of a map display drawn on a new bitmap whose size follows
//! the resolution, written as an image file, with an optional world file ([`ExportBitmap`]).
//!
//! The bitmap comes from the bitmap loader of the services of the map display (`Services.BitmapLoader`) and is
//! drawn only through the `pp-graphics` traits. The formats are those that the back end can write (with the Skia
//! back end: PNG, JPEG, BMP, TIFF, GIF and WebP, decision D27).
//!
//! Deviations from the C# code: errors are returned as [`ExportError`] where C# throws; the world file is
//! written with `\r\n` line ends, as the `StreamWriter` of the C# on Windows.

use crate::export_driver::{ExportError, export_err};
use crate::geometry::{PointF, RectangleF, create_inverted_rectangle_transform, transform_points};
use crate::gpx_file::CoordinateMapper;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::map_display::MapDisplay;
use std::path::Path;

/// Exports a map display to bitmap files (`ExportBitmap`).
pub struct ExportBitmap {
    /// The map display drawn; a clone, since it is changed.
    map_display: MapDisplay,
}

impl ExportBitmap {
    /// An export of a map display (a clone, since it is changed): anti-aliasing on, full intensity, not
    /// printing (`new ExportBitmap(mapDisplay)`). The route choice lines of the screen (not in the C#) are never
    /// exported.
    pub fn new(mut map_display: MapDisplay) -> ExportBitmap {
        map_display.set_anti_alias(true);
        map_display.set_map_intensity(1.0);
        map_display.set_printing(false);
        map_display.set_route_overlay(None);
        ExportBitmap { map_display }
    }

    /// The map display drawn.
    pub fn map_display(&self) -> &MapDisplay {
        &self.map_display
    }

    /// Draws a rectangle of the map (in map mm) at a resolution and returns the encoded file and the exact size of
    /// the bitmap in pixels (the drawing part of `CreateBitmap`): the bitmap is the size rounded up, JPEG quality
    /// 80.
    pub fn create_bitmap_bytes(
        &self,
        rect: RectangleF,
        image_format: GraphicsBitmapFormat,
        dpi: f32,
    ) -> Result<(Vec<u8>, f32, f32), ExportError> {
        // The size of the bitmap in pixels, and rounded up to integer.
        let bitmap_width = (rect.width / 25.4) * dpi;
        let bitmap_height = (rect.height / 25.4) * dpi;
        let pixel_width = f64::from(bitmap_width).ceil() as i32;
        let pixel_height = f64::from(bitmap_height).ceil() as i32;

        let services = self.map_display.services();
        let mut bitmap =
            services.bitmap_loader.create_empty_bitmap(pixel_width, pixel_height, None).map_err(export_err)?;
        bitmap.set_horizontal_resolution(f64::from(dpi));
        bitmap.set_vertical_resolution(f64::from(dpi));

        // Set the transform.
        let transform =
            create_inverted_rectangle_transform(rect, RectangleF::new(0.0, 0.0, bitmap_width, bitmap_height));

        // And draw.
        self.map_display.draw_bitmap(bitmap.as_mut(), &transform, None).map_err(export_err)?;

        // Currently we just use a quality of 80 for JPEG. This is a good compromise between quality and file size.
        let mut stream = Vec::new();
        bitmap.write_to_stream(image_format, &mut stream, 80).map_err(export_err)?;
        Ok((stream, bitmap_width, bitmap_height))
    }

    /// Creates a bitmap file of a rectangle of the map at a resolution; with a coordinate mapper of a map that has
    /// real world coordinates, also a world file (`CreateBitmap`).
    pub fn create_bitmap(
        &self,
        file_name: &str,
        rect: RectangleF,
        image_format: GraphicsBitmapFormat,
        dpi: f32,
        mapper_for_world_file: Option<&CoordinateMapper>,
    ) -> Result<(), ExportError> {
        let (bytes, bitmap_width, bitmap_height) = self.create_bitmap_bytes(rect, image_format, dpi)?;
        std::fs::write(file_name, bytes)
            .map_err(|e| ExportError { message: format!("{file_name}: {e}"), ..ExportError::file(&e) })?;

        if let Some(mapper) = mapper_for_world_file.filter(|m| m.has_real_world_coords()) {
            let path = Path::new(file_name);
            let extension = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            let world_extension = world_file_extension(&extension);
            let world_file_name = path.with_extension(world_extension.trim_start_matches('.'));
            create_world_file(&world_file_name.to_string_lossy(), rect, bitmap_width, bitmap_height, mapper)?;
        }
        Ok(())
    }

    /// [`ExportBitmap::create_bitmap`] at the resolution that makes the larger side `max_pixel_width` pixels,
    /// within the limits, rounded to 10 dpi inside them (`CreateBitmapAutoDpi`).
    #[allow(clippy::too_many_arguments)]
    pub fn create_bitmap_auto_dpi(
        &self,
        file_name: &str,
        rect: RectangleF,
        image_format: GraphicsBitmapFormat,
        max_pixel_width: i32,
        min_dpi: f32,
        max_dpi: f32,
        mapper_for_world_file: Option<&CoordinateMapper>,
    ) -> Result<(), ExportError> {
        let mut dpi = max_pixel_width as f32 * 25.4 / rect.width.max(rect.height);
        if dpi > max_dpi {
            dpi = max_dpi;
        } else if dpi < min_dpi {
            dpi = min_dpi;
        } else {
            dpi = (f64::from(dpi / 10.0).round_ties_even() as f32) * 10.0;
        }
        self.create_bitmap(file_name, rect, image_format, dpi, mapper_for_world_file)
    }
}

/// The extension of the world file of an image extension: the first and last letters and "w" for a three-letter
/// extension (".png" gives ".pgw"), else the extension and "w" (`WorldFileExtension`).
pub fn world_file_extension(extension: &str) -> String {
    let chars: Vec<char> = extension.chars().collect();
    if chars.len() == 4 { format!(".{}{}w", chars[1], chars[3]) } else { format!("{extension}w") }
}

/// The six lines of a world file: the real world size of a pixel and the real world position of the center of
/// the top left pixel (`CreateWorldFile`, see <https://en.wikipedia.org/wiki/World_file>).
pub fn world_file_text(
    rect: RectangleF,
    bitmap_width: f32,
    bitmap_height: f32,
    mapper: &CoordinateMapper,
) -> Result<String, ExportError> {
    let transform = create_inverted_rectangle_transform(RectangleF::new(0.0, 0.0, bitmap_width, bitmap_height), rect);
    let transformed =
        transform_points(&[PointF::new(0.0, 0.0), PointF::new(1.0, 0.0), PointF::new(0.0, 1.0)], &transform);
    let mut real = Vec::with_capacity(3);
    for pt in transformed {
        real.push(mapper.get_real_world(pt).unwrap_or((0.0, 0.0)));
    }

    let (c, f) = real[0];
    let (a, d) = (real[1].0 - c, real[1].1 - f);
    let (b, e) = (real[2].0 - c, real[2].1 - f);

    Ok(format!("{a:.10}\r\n{d:.10}\r\n{b:.10}\r\n{e:.10}\r\n{c:.5}\r\n{f:.5}\r\n"))
}

/// Writes a world file (`CreateWorldFile`).
fn create_world_file(
    world_file_name: &str,
    rect: RectangleF,
    bitmap_width: f32,
    bitmap_height: f32,
    mapper: &CoordinateMapper,
) -> Result<(), ExportError> {
    let text = world_file_text(rect, bitmap_width, bitmap_height, mapper)?;
    std::fs::write(world_file_name, text).map_err(|e| ExportError::new(format!("{world_file_name}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The extensions of the world files.
    #[test]
    fn world_file_extensions() {
        assert_eq!(world_file_extension(".png"), ".pgw");
        assert_eq!(world_file_extension(".jpg"), ".jgw");
        assert_eq!(world_file_extension(".gif"), ".gfw");
        assert_eq!(world_file_extension(".tiff"), ".tiffw");
    }
}
