//! `PrintArea` of `EventDB.cs`: the print area of the all controls view, of a course or of a course part, with
//! its page size.

use crate::core_map_util;
use crate::geometry::RectangleF;
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::error::DotNetError;
use pp_dotnet::xml_convert;

/// A print area with its page size (`PrintArea`). `PrintArea::default()` is `new PrintArea()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PrintArea {
    /// Automatically set the print area; `print_area_rectangle` should be ignored (`autoPrintArea`).
    pub auto_print_area: bool,
    /// Do not allow the print area size to change from the print size, but the position can change
    /// (`restrictToPageSize`).
    pub restrict_to_page_size: bool,
    /// If `auto_print_area` is true, the automatic area last calculated, saved for backward compatibility
    /// (`printAreaRectangle`).
    pub print_area_rectangle: RectangleF,
    /// Page width in 1/100th of an inch (`pageWidth`).
    pub page_width: i32,
    /// Page height in 1/100th of an inch (`pageHeight`).
    pub page_height: i32,
    /// Page margins in 1/100th of an inch (`pageMargins`).
    pub page_margins: i32,
    /// The page is landscape (`pageLandscape`).
    pub page_landscape: bool,
}

impl PrintArea {
    /// Creates a print area (`new PrintArea(auto, restrict, rectangle, scaleRatio)`); pass 1.0 for the default
    /// scale ratio. The page size is chosen through [`PrintArea::update_unknown_page_size`], which depends on
    /// the culture (metric or English paper); a culture name without a region is an error, as in C#.
    pub fn new(
        auto_print_area: bool,
        restrict_to_page_size: bool,
        print_area_rectangle: RectangleF,
        scale_ratio: f32,
        culture_name: &str,
    ) -> Result<PrintArea, DotNetError> {
        let mut area =
            PrintArea { auto_print_area, restrict_to_page_size, print_area_rectangle, ..PrintArea::default() };
        area.update_unknown_page_size(print_area_rectangle, scale_ratio, culture_name)?;
        Ok(area)
    }

    /// A print area with no paper size and `auto_print_area` set to true (`PrintArea.DefaultPrintArea`).
    pub fn default_print_area() -> PrintArea {
        PrintArea {
            auto_print_area: true,
            restrict_to_page_size: true,
            page_width: -1,
            page_height: -1,
            ..PrintArea::default()
        }
    }

    /// Updates the page size if it was not known (`UpdateUnknownPageSize`). Must be called after
    /// [`PrintArea::read_attributes_and_content`], once the scale ratio is known. The culture is only consulted
    /// when the page size is unknown.
    pub fn update_unknown_page_size(
        &mut self,
        map_bounds: RectangleF,
        scale_ratio: f32,
        culture_name: &str,
    ) -> Result<(), DotNetError> {
        if self.page_width <= 0 || self.page_height <= 0 {
            // For an automatic area the map bounds are the best that can be done for picking the page size.
            let print_area = if self.auto_print_area { map_bounds } else { self.print_area_rectangle };
            let page = core_map_util::get_default_page_size(print_area, scale_ratio, culture_name)?;
            self.page_width = page.page_width;
            self.page_height = page.page_height;
            self.page_margins = page.page_margin;
            self.page_landscape = page.landscape;
        }
        Ok(())
    }

    /// Writes a `print-area` element, with a `part` attribute when `part` is not -1
    /// (`WriteAttributesAndContent`).
    pub fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter, part: i32) -> Result<(), XmlWriterError> {
        xmloutput.write_start_element("print-area")?;
        if part != -1 {
            xmloutput.write_attribute_string("part", &xml_convert::to_string_i32(part))?;
        }
        xmloutput.write_attribute_string("automatic", &xml_convert::to_string_bool(self.auto_print_area))?;
        xmloutput.write_attribute_string(
            "restrict-to-page-size",
            &xml_convert::to_string_bool(self.restrict_to_page_size),
        )?;

        // Always saved for backward compatibility; top and bottom are reversed due to the map orientation.
        let rect = &self.print_area_rectangle;
        xmloutput.write_attribute_string("left", &xml_convert::to_string_f32(rect.left()))?;
        xmloutput.write_attribute_string("top", &xml_convert::to_string_f32(rect.bottom()))?;
        xmloutput.write_attribute_string("right", &xml_convert::to_string_f32(rect.right()))?;
        xmloutput.write_attribute_string("bottom", &xml_convert::to_string_f32(rect.top()))?;

        if self.page_width > 0 && self.page_height > 0 {
            xmloutput.write_attribute_string("page-width", &xml_convert::to_string_i32(self.page_width))?;
            xmloutput.write_attribute_string("page-height", &xml_convert::to_string_i32(self.page_height))?;
            xmloutput.write_attribute_string("page-margins", &xml_convert::to_string_i32(self.page_margins))?;
            xmloutput.write_attribute_string("page-landscape", &xml_convert::to_string_bool(self.page_landscape))?;
        }
        xmloutput.write_end_element()
    }

    /// Reads a `print-area` element and moves past it (`ReadAttributesAndContent`).
    pub fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.auto_print_area = xmlinput.get_attribute_bool_or("automatic", false)?;
        self.restrict_to_page_size = xmlinput.get_attribute_bool_or("restrict-to-page-size", false)?;

        let left = xmlinput.get_attribute_float_or("left", f32::NAN)?;
        let top = xmlinput.get_attribute_float_or("top", f32::NAN)?;
        let right = xmlinput.get_attribute_float_or("right", f32::NAN)?;
        let bottom = xmlinput.get_attribute_float_or("bottom", f32::NAN)?;
        if left.is_nan() || top.is_nan() || right.is_nan() || bottom.is_nan() {
            self.auto_print_area = true;
            self.print_area_rectangle = RectangleF::default();
        } else {
            // Top and bottom are reversed due to the map orientation.
            self.print_area_rectangle = RectangleF::from_ltrb(left, bottom, right, top);
        }

        self.page_width = xmlinput.get_attribute_int_or("page-width", -1)?;
        self.page_height = xmlinput.get_attribute_int_or("page-height", -1)?;
        self.page_margins = xmlinput.get_attribute_int_or("page-margins", 0)?;
        self.page_landscape = xmlinput.get_attribute_bool_or("page-landscape", false)?;

        xmlinput.skip()
    }
}

impl PartialEq for PrintArea {
    /// Equality of print areas (`PrintArea.Equals`): the rectangle only counts when the area is not automatic,
    /// and the margins and the orientation are ignored.
    fn eq(&self, other: &Self) -> bool {
        self.auto_print_area == other.auto_print_area
            && self.restrict_to_page_size == other.restrict_to_page_size
            && (self.auto_print_area || self.print_area_rectangle == other.print_area_rectangle)
            && self.page_width == other.page_width
            && self.page_height == other.page_height
    }
}
