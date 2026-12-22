//! The data part of `CoreMapUtil.cs` (`GetDefaultPageSize`, `GetDefaultPrintArea`), the standard paper sizes of
//! `PrintingStandards` (`PrintingAbstractions.cs`) and the [`MapProbe`] that replaces the opening of the map
//! file by `CoreMapUtil.ValidateMapFile`, with its implementation over `pp-map` ([`MapFileValidator`], batch 13 of
//! phase 3, with `ValidatePdf` through the optional PDF converter of the services) and `CreateToolboxIcon`.
//!
//! The C# code reads the thread's current culture and opens the map file; here the culture name and the map
//! probe are explicit parameters, so that loading an event has no hidden input.

use crate::event_db::course_appearance::MapType;
use crate::event_db::print_area::PrintArea;
use crate::geometry::RectangleF;
use crate::map_display::MapServices;
use crate::map_util::find_purple;
use crate::misc_text;
use crate::util;
use pp_dotnet::error::DotNetError;
use pp_graphics::graphics_target::{GraphicsBitmap, GraphicsError, GraphicsResult};
use pp_map::map::Map;
use pp_map::ocad::io::read_file;
use pp_map::toolbox_icon::ToolboxIcon;
use std::path::Path;
use std::sync::Arc;

/// A paper size in hundredths of an inch (`PrintingPaperSize`, only the data that the page size choice needs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrintingPaperSize {
    /// The name of the paper size, equal to the WinForms `PaperKind` name (`Name`).
    pub name: &'static str,
    /// The width in hundredths of an inch (`SizeInHundreths.Width`).
    pub width: f32,
    /// The height in hundredths of an inch (`SizeInHundreths.Height`).
    pub height: f32,
}

/// The standard sizes (`PrintingStandards`).
pub mod printing_standards {
    use super::PrintingPaperSize;

    /// Standard paper sizes in hundredths of an inch; the metric sizes come first, then the English sizes
    /// (`StandardPaperSizes`).
    pub const STANDARD_PAPER_SIZES: [PrintingPaperSize; 8] = [
        PrintingPaperSize { name: "A2", width: 1654.0, height: 2339.0 },
        PrintingPaperSize { name: "A3", width: 1169.0, height: 1654.0 },
        PrintingPaperSize { name: "A4", width: 827.0, height: 1169.0 },
        PrintingPaperSize { name: "A5", width: 583.0, height: 827.0 },
        PrintingPaperSize { name: "A6", width: 413.0, height: 583.0 },
        PrintingPaperSize { name: "Letter", width: 850.0, height: 1100.0 },
        PrintingPaperSize { name: "Legal", width: 850.0, height: 1400.0 },
        PrintingPaperSize { name: "Tabloid", width: 1100.0, height: 1700.0 },
    ];
    /// Index of the first metric paper size (`FirstMetricPaperSizeIndex`).
    pub const FIRST_METRIC_PAPER_SIZE_INDEX: usize = 0;
    /// Index of the first English paper size (`FirstEnglishPaperSizeIndex`).
    pub const FIRST_ENGLISH_PAPER_SIZE_INDEX: usize = 5;
    /// Index of the default English paper size, Letter (`DefaultEnglishPaperSizeIndex`).
    pub const DEFAULT_ENGLISH_PAPER_SIZE_INDEX: usize = 5;
    /// Index of the default metric paper size, A4 (`DefaultMetricPaperSizeindex`).
    pub const DEFAULT_METRIC_PAPER_SIZE_INDEX: usize = 2;
    /// Default map margin for English paper, a quarter of an inch (`DefaultMapEnglishMarginInHundreths`).
    pub const DEFAULT_MAP_ENGLISH_MARGIN_IN_HUNDRETHS: i32 = 25;
    /// Default map margin for metric paper, 7 mm (`DefaultMapMetricMarginInHundreths`).
    pub const DEFAULT_MAP_METRIC_MARGIN_IN_HUNDRETHS: i32 = 28;
    /// Default descriptions margin for English paper, half an inch (`DefaultDescriptionsEnglishMarginInHundreths`).
    pub const DEFAULT_DESCRIPTIONS_ENGLISH_MARGIN_IN_HUNDRETHS: i32 = 50;
    /// Default descriptions margin for metric paper, 12 mm (`DefaultDescriptionsMetricMarginInHundreths`).
    pub const DEFAULT_DESCRIPTIONS_METRIC_MARGIN_IN_HUNDRETHS: i32 = 47;
}

/// What `CoreMapUtil.ValidateMapFile` reports about a readable map file (its `out` parameters).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapFileInfo {
    /// The scale of the map; 15000 means 1:15000 (`scale`).
    pub scale: f32,
    /// The resolution of a bitmap map in dots per inch, 0 for other maps (`dpi`).
    pub dpi: f32,
    /// The size in pixels of a bitmap map, `(0, 0)` for other maps (`bitmapSize`).
    pub bitmap_size: (i32, i32),
    /// The bounds of the map in map coordinates, in millimetres (`mapBounds`).
    pub map_bounds: RectangleF,
    /// The kind of map (`mapType`).
    pub map_type: MapType,
}

/// Replaces the opening of the map file during the loading of an event (`CoreMapUtil.ValidateMapFile`). The
/// data core does not read maps; the caller passes an implementation that does (`pp-map` in the application,
/// recorded values in the tests).
pub trait MapProbe {
    /// Checks that the map file is readable and reports its scale, bounds and kind; the error is the message
    /// that the C# returns in `errorMessageText`. Loading an event treats an error as an empty map bounds
    /// rectangle, as the C# does.
    fn validate_map_file(&self, map_file_name: &str) -> Result<MapFileInfo, String>;
}

/// A [`MapProbe`] for which no map file is readable: the map bounds are always empty, so unknown page sizes
/// become the default page of the culture.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoMapProbe;

impl MapProbe for NoMapProbe {
    /// Always fails.
    fn validate_map_file(&self, map_file_name: &str) -> Result<MapFileInfo, String> {
        Err(format!("Cannot read the map file '{map_file_name}': no map reader is available"))
    }
}

/// The bounds of the map file as the probe reports them, or the empty rectangle when there is no map file or
/// the probe fails (the use that `GetDefaultPrintArea` and `FixPrintAreas` make of `ValidateMapFile`).
pub fn probe_map_bounds(map_file_name: Option<&str>, map_probe: &dyn MapProbe) -> RectangleF {
    match map_file_name {
        Some(name) => map_probe.validate_map_file(name).map(|info| info.map_bounds).unwrap_or_default(),
        None => RectangleF::default(),
    }
}

/// What `CoreMapUtil.ValidateMapFile` reports about a readable map file, with the lower purple layer of an
/// OCAD map (its `lowerPurpleLayer` parameter, `None` when the map has none).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapValidation {
    /// The scale, resolution, size, bounds and kind of the map.
    pub info: MapFileInfo,
    /// The OCAD id of the lower purple of the map, if it has one (`lowerPurpleLayer`).
    pub lower_purple_layer: Option<i32>,
}

/// The real [`MapProbe`]: reads the map file with `pp-map` and the services of the back end
/// (`CoreMapUtil.ValidateMapFile` and `ValidatePdf`).
#[derive(Debug, Clone)]
pub struct MapFileValidator {
    /// The services used to read the map, its bitmap or its PDF.
    pub services: MapServices,
}

impl MapFileValidator {
    /// A validator with the services of a back end.
    pub fn new(services: MapServices) -> MapFileValidator {
        MapFileValidator { services }
    }

    /// Checks that a map file is readable (`ValidateMapFile`). A PDF is converted (`ValidatePdf`); otherwise the
    /// file is read as an OCAD or OpenOrienteering map and, if that fails and its extension is not `.ocd`,
    /// `.omap` or `.xmap`, as an image. The error is the C# `errorMessageText`.
    pub fn validate(&self, map_file_name: &str) -> Result<MapValidation, String> {
        let extension =
            Path::new(map_file_name).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let is = |ext: &str| extension.eq_ignore_ascii_case(ext);

        if is("pdf") {
            let PdfValidation { dpi, bitmap_size, .. } = self.validate_pdf(map_file_name)?;
            return Ok(MapValidation {
                info: MapFileInfo {
                    scale: 0.0,
                    dpi,
                    bitmap_size,
                    map_bounds: bitmap_bounds(bitmap_size, dpi),
                    map_type: MapType::PDF,
                },
                lower_purple_layer: None,
            });
        }

        let directory = Path::new(map_file_name).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let loader = self.services.file_loader_provider.get_file_loader_for_directory(&directory);
        let mut map = Map::with_file_loader(Arc::clone(&self.services.text_metrics), Some(loader));
        if let Err(e) = read_file(map_file_name, &mut map) {
            // Not an OCAD file. With another extension than OCD or OpenMapper, try it as an image.
            if !is("ocd") && !is("omap") && !is("xmap") {
                let data = std::fs::read(map_file_name).unwrap_or_default();
                let Some(bitmap) = self.services.bitmap_loader.read_bitmap_from_stream(&data).ok().flatten() else {
                    // Not a bitmap file either.
                    let message = misc_text::CANNOT_READ_IMAGE_FILE().replace("{0}", map_file_name);
                    return Err(match unreadable_image_reason(&data) {
                        Some(reason) => format!("{message}\r\n\r\n{reason}"),
                        None => message,
                    });
                };
                let bitmap_size = (bitmap.pixel_width(), bitmap.pixel_height());
                // Rounded to one decimal: images do not store the resolution exactly, but close to a round number.
                let dpi = round_one_decimal(bitmap.horizontal_resolution());
                return Ok(MapValidation {
                    info: MapFileInfo {
                        scale: 0.0,
                        dpi,
                        bitmap_size,
                        map_bounds: bitmap_bounds(bitmap_size, dpi),
                        map_type: MapType::Bitmap,
                    },
                    lower_purple_layer: None,
                });
            }
            let text = if is("ocd") { misc_text::CANNOT_READ_MAP() } else { misc_text::CANNOT_READ_MAP_OOM() };
            return Err(text.replace("{0}", &e.message));
        }

        Ok(MapValidation {
            info: MapFileInfo {
                scale: map.map_scale(),
                dpi: 0.0,
                bitmap_size: (0, 0),
                map_bounds: map.bounds(),
                map_type: MapType::OCAD,
            },
            lower_purple_layer: find_purple::find_lower_purple_if_present(&map.all_colors()),
        })
    }

    /// Converts a PDF map and checks that the PNG file written can be read (`ValidatePdf`): the path of the PNG
    /// file, its resolution (rounded to one decimal) and its size in pixels. Without a PDF converter in the
    /// services, the conversion fails.
    pub fn validate_pdf(&self, pdf_file_name: &str) -> Result<PdfValidation, String> {
        let converter =
            self.services.pdf_converter.as_ref().ok_or_else(|| misc_text::PDF_CONVERSION_FAILED().to_string())?;
        let png_file_name = converter.convert_pdf(pdf_file_name).map_err(|error| {
            let output = error.output();
            if output.trim().is_empty() {
                misc_text::PDF_CONVERSION_FAILED().to_string()
            } else {
                format!("{}: {output}", misc_text::PDF_CONVERSION_FAILED())
            }
        })?;
        // The resulting image must be readable.
        let bitmap = std::fs::read(&png_file_name)
            .ok()
            .and_then(|data| self.services.bitmap_loader.read_bitmap_from_stream(&data).ok().flatten())
            .ok_or_else(|| PDF_RESULT_NOT_READABLE.replace("{0}", &png_file_name))?;
        // Should always be 600; rounded because PNG stores the resolution inaccurately.
        let dpi = round_one_decimal(bitmap.horizontal_resolution());
        Ok(PdfValidation { png_file_name, dpi, bitmap_size: (bitmap.pixel_width(), bitmap.pixel_height()) })
    }
}

/// What `CoreMapUtil.ValidatePdf` reports about a converted PDF map (its result and `out` parameters).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfValidation {
    /// The PNG file of the conversion (`PdfMapFile.PngFileName`).
    pub png_file_name: String,
    /// The resolution, rounded to one decimal (`dpi`).
    pub dpi: f32,
    /// The size in pixels (`bitmapSize`).
    pub bitmap_size: (i32, i32),
}

impl MapProbe for MapFileValidator {
    /// [`MapFileValidator::validate`] without the lower purple layer.
    fn validate_map_file(&self, map_file_name: &str) -> Result<MapFileInfo, String> {
        self.validate(map_file_name).map(|v| v.info)
    }
}

/// `MiscText.PdfResultNotReadable`: the PNG file of a converted PDF cannot be read; `{0}` is its name.
const PDF_RESULT_NOT_READABLE: &str = "Could not read result of PDF conversion from file '{0}'";

/// `(float) Math.Round(double, 1)`: rounds half to even at one decimal.
fn round_one_decimal(value: f64) -> f32 {
    ((value * 10.0).round_ties_even() / 10.0) as f32
}

/// Why an image file that could not be read is not supported, for the user, when it is known: the bitmap loader only
/// reads the plain TIFF files (deviation from the C#, which reads the compressed ones too).
pub(crate) fn unreadable_image_reason(data: &[u8]) -> Option<&'static str> {
    let is_tiff = data.starts_with(b"II\x2A\x00") || data.starts_with(b"MM\x00\x2A");
    is_tiff.then(misc_text::TIFF_NOT_SUPPORTED)
}

/// The bounds in mm of a bitmap of a size and resolution: `(0, 0, width / dpi * 25.4, height / dpi * 25.4)` in
/// single precision.
fn bitmap_bounds(bitmap_size: (i32, i32), dpi: f32) -> RectangleF {
    RectangleF::new(0.0, 0.0, bitmap_size.0 as f32 / dpi * 25.4, bitmap_size.1 as f32 / dpi * 25.4)
}

/// A toolbox icon from the top left 24 by 24 pixels of a bitmap (`CreateToolboxIcon`).
pub fn create_toolbox_icon(bm: &dyn GraphicsBitmap) -> GraphicsResult<ToolboxIcon> {
    let mut icon = ToolboxIcon::new();
    for x in 0..ToolboxIcon::WIDTH {
        for y in 0..ToolboxIcon::HEIGHT {
            let color = bm.get_pixel(x as i32, y as i32)?;
            icon.set_pixel(x, y, color).map_err(|e| GraphicsError::InvalidOperation(e.to_string()))?;
        }
    }
    Ok(icon)
}

/// The result of [`get_default_page_size`] (its `out` parameters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultPageSize {
    /// Page width in hundredths of an inch (`pageWidth`).
    pub page_width: i32,
    /// Page height in hundredths of an inch (`pageHeight`).
    pub page_height: i32,
    /// Page margin in hundredths of an inch (`pageMargin`).
    pub page_margin: i32,
    /// The page is landscape (`landscape`).
    pub landscape: bool,
}

/// Given a print area rectangle, finds the best default page size that encloses it, using the default metric
/// or English paper sizes according to the region of the culture; an empty rectangle gives the default page
/// (`GetDefaultPageSize`). A culture name without a region is an `ArgumentException`, as `new RegionInfo` in
/// C#.
pub fn get_default_page_size(
    print_area_rectangle: RectangleF,
    print_scale_ratio: f32,
    culture_name: &str,
) -> Result<DefaultPageSize, DotNetError> {
    use printing_standards::*;
    let metric = util::is_current_culture_metric(culture_name)?;
    let default_index = if metric { DEFAULT_METRIC_PAPER_SIZE_INDEX } else { DEFAULT_ENGLISH_PAPER_SIZE_INDEX };

    if print_area_rectangle.is_empty() {
        let paper_size = STANDARD_PAPER_SIZES[default_index];
        return Ok(DefaultPageSize {
            page_width: round_to_int(paper_size.width),
            page_height: round_to_int(paper_size.height),
            page_margin: 0,
            landscape: false,
        });
    }

    let landscape = print_area_rectangle.width > print_area_rectangle.height;
    // The needed page width and height in 1/100 of an inch.
    let (across, down) = if landscape {
        (print_area_rectangle.height, print_area_rectangle.width)
    } else {
        (print_area_rectangle.width, print_area_rectangle.height)
    };
    let print_area_width: f32 = across / print_scale_ratio * 100.0 / 25.4;
    let print_area_height: f32 = down / print_scale_ratio * 100.0 / 25.4;

    let first_index = if metric { 0 } else { FIRST_ENGLISH_PAPER_SIZE_INDEX };
    let end_index = if metric { FIRST_ENGLISH_PAPER_SIZE_INDEX } else { STANDARD_PAPER_SIZES.len() };

    // Scan all the paper sizes to find the smallest paper that fits the area. The -1 in the comparisons allows
    // for minor (0.01 inch) rounding errors.
    let mut best_index: Option<usize> = None;
    for (i, size) in STANDARD_PAPER_SIZES.iter().enumerate().take(end_index).skip(first_index) {
        let smaller = match best_index {
            None => true,
            Some(best) => size.width < STANDARD_PAPER_SIZES[best].width,
        };
        if size.width >= print_area_width - 1.0 && size.height >= print_area_height - 1.0 && smaller {
            best_index = Some(i);
        }
    }
    let best = STANDARD_PAPER_SIZES[best_index.unwrap_or(default_index)];
    let page_width = round_to_int(best.width);
    let page_height = round_to_int(best.height);

    // Use the default margin if it can fit, otherwise no margin.
    let default_margin =
        if metric { DEFAULT_MAP_METRIC_MARGIN_IN_HUNDRETHS } else { DEFAULT_MAP_ENGLISH_MARGIN_IN_HUNDRETHS };
    let room = (default_margin * 2) as f32;
    let page_margin = if page_width as f32 - print_area_width > room && page_height as f32 - print_area_height > room {
        default_margin
    } else {
        0
    };
    Ok(DefaultPageSize { page_width, page_height, page_margin, landscape })
}

/// `(int) Math.Round(float)`: rounds half to even.
fn round_to_int(value: f32) -> i32 {
    f64::from(value).round_ties_even() as i32
}

/// Given a map file name, gets the default print area: automatic, restricted to the page size, with the default
/// page for the bounds that the probe reports (`GetDefaultPrintArea`).
pub fn get_default_print_area(
    map_file_name: Option<&str>,
    print_scale_ratio: f32,
    culture_name: &str,
    map_probe: &dyn MapProbe,
) -> Result<PrintArea, DotNetError> {
    // If the probe fails, the bounds are the empty rectangle, which is what get_default_page_size wants.
    let map_bounds = probe_map_bounds(map_file_name, map_probe);
    let page = get_default_page_size(map_bounds, print_scale_ratio, culture_name)?;
    Ok(PrintArea {
        auto_print_area: true,
        restrict_to_page_size: true,
        page_width: page.page_width,
        page_height: page.page_height,
        page_margins: page.page_margin,
        page_landscape: page.landscape,
        ..PrintArea::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A probe that reports fixed bounds.
    struct FixedProbe(RectangleF);

    impl MapProbe for FixedProbe {
        /// Reports the fixed bounds for any file.
        fn validate_map_file(&self, _map_file_name: &str) -> Result<MapFileInfo, String> {
            Ok(MapFileInfo {
                scale: 10000.0,
                dpi: 0.0,
                bitmap_size: (0, 0),
                map_bounds: self.0,
                map_type: MapType::OCAD,
            })
        }
    }

    /// The empty rectangle gives the default page of the region, and the culture needs a region.
    #[test]
    fn default_page() {
        let empty = RectangleF::default();
        let a4 = get_default_page_size(empty, 1.0, "en-GB").unwrap();
        assert_eq!(a4, DefaultPageSize { page_width: 827, page_height: 1169, page_margin: 0, landscape: false });
        let letter = get_default_page_size(empty, 1.0, "en-US").unwrap();
        assert_eq!(letter, DefaultPageSize { page_width: 850, page_height: 1100, page_margin: 0, landscape: false });
        assert!(get_default_page_size(empty, 1.0, "").is_err());
    }

    /// The smallest paper that fits, with the default margin when there is room (values of the reference
    /// event `marymoor.ppen`).
    #[test]
    fn fitted_pages() {
        let bounds = RectangleF::new(-28.95, -152.21138, 262.86002, 238.78137);
        let area = get_default_print_area(Some("x.ocd"), 1.0, "en-GB", &FixedProbe(bounds)).unwrap();
        assert_eq!((area.page_width, area.page_height, area.page_margins, area.page_landscape), (1169, 1654, 28, true));
        assert!(area.auto_print_area && area.restrict_to_page_size);

        let none = get_default_print_area(Some("x.ocd"), 1.0, "en-GB", &NoMapProbe).unwrap();
        assert_eq!((none.page_width, none.page_height, none.page_margins, none.page_landscape), (827, 1169, 0, false));

        let part = RectangleF::from_ltrb(152.47356, -41.61827, 230.1341, 41.524757);
        let small = get_default_page_size(part, 1.0, "en-GB").unwrap();
        assert_eq!(small, DefaultPageSize { page_width: 413, page_height: 583, page_margin: 28, landscape: false });
        let us = get_default_page_size(part, 1.0, "en-US").unwrap();
        assert_eq!(us, DefaultPageSize { page_width: 850, page_height: 1100, page_margin: 25, landscape: false });
        // Nothing fits: the default paper without margin.
        let huge = get_default_page_size(RectangleF::new(0.0, 0.0, 5000.0, 9000.0), 1.0, "de-DE").unwrap();
        assert_eq!(huge, DefaultPageSize { page_width: 827, page_height: 1169, page_margin: 0, landscape: false });
    }
}
