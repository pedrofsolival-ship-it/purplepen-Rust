//! `Special`: a special object that is not a control (first aid, water, boundaries, text, images and so on).

use super::course::Course;
use super::course_designator::CourseDesignator;
use super::validate::ValidateInfo;
use crate::errors::ApplicationException;
use crate::geometry::PointF;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::object_store::{Id, StorableObject};
use crate::special_color::SpecialColor;
use crate::util;
use crate::xml_input::XmlInputColor;
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::color::Color;
use pp_graphics::graphics_target::{GraphicsBitmap, GraphicsBitmapLoader, GraphicsKey, GraphicsResult};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::fmt;
use std::sync::{Arc, OnceLock};

/// The different kinds of special objects (`SpecialKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum SpecialKind {
    /// First aid point (point).
    #[default]
    FirstAid,
    /// Water point (point).
    Water,
    /// Optional crossing point (point).
    OptCrossing,
    /// Forbidden route mark (point).
    Forbidden,
    /// Registration mark.
    RegMark,
    /// A boundary (line).
    Boundary,
    /// Out of bounds (area).
    Oob,
    /// Dangerous area (area).
    Dangerous,
    /// White out area (area).
    WhiteOut,
    /// Arbitrary text, with replacements (rectangle).
    Text,
    /// Control description sheet (rectangle of the first square).
    Descriptions,
    /// A bitmap image.
    Image,
    /// A line.
    Line,
    /// A rectangle.
    Rectangle,
    /// An ellipse or circle.
    Ellipse,
    /// Temporary construction area.
    Construction,
}

impl SpecialKind {
    /// The kinds that can be turned around their center (not in the C#): rectangles, ellipses, texts, images.
    pub fn can_turn(self) -> bool {
        matches!(self, SpecialKind::Rectangle | SpecialKind::Ellipse | SpecialKind::Text | SpecialKind::Image)
    }
}

/// Kinds of a line; the order must match the combo box order in the line properties dialog (`LineKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum LineKind {
    /// A single line.
    #[default]
    Single,
    /// A double line.
    Double,
    /// A dashed line.
    Dashed,
}

/// An image embedded in the event file. The C# `IGraphicsBitmap` is replaced by the original bytes and the
/// detected format; the bytes are written back unchanged (the C# re-encodes the bitmap).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedImage {
    /// The bytes of the image file as they were embedded.
    pub bytes: Vec<u8>,
    /// The format of the bytes (`GetOriginalFormat`).
    pub format: GraphicsBitmapFormat,
    /// The decoded bitmap, kept from its first use (the C# keeps only the decoded bitmap).
    decoded: DecodedCell,
}

/// The bitmap decoded from the bytes of an [`EmbeddedImage`]. A clone starts empty (the bytes of the clone can be
/// changed) and equality ignores the cell, which only holds what the bytes say.
#[derive(Default)]
struct DecodedCell(OnceLock<Arc<dyn GraphicsBitmap>>);

impl Clone for DecodedCell {
    /// An empty cell.
    fn clone(&self) -> DecodedCell {
        DecodedCell::default()
    }
}

impl PartialEq for DecodedCell {
    /// Always equal: the bytes are what is compared.
    fn eq(&self, _other: &DecodedCell) -> bool {
        true
    }
}

impl Eq for DecodedCell {}

impl fmt::Debug for DecodedCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0.get().is_some() { "decoded" } else { "not decoded" })
    }
}

/// The side in pixels of the bitmap shown in the place of an image that cannot be decoded.
const PLACEHOLDER_SIZE: i32 = 64;

/// The bitmap shown in the place of an image that cannot be decoded: a light gray square with a border and a cross.
fn placeholder_bitmap(loader: &dyn GraphicsBitmapLoader) -> GraphicsResult<Arc<dyn GraphicsBitmap>> {
    let background = Color::from_rgb(230, 230, 230);
    let mut bitmap = loader.create_empty_bitmap(PLACEHOLDER_SIZE, PLACEHOLDER_SIZE, Some(background))?;
    if bitmap.must_copy_bits_for_graphics_target() {
        return Ok(Arc::from(bitmap)); // only the gray square.
    }
    let mut g = bitmap.get_graphics_target(false, None)?;
    let pen = GraphicsKey::new();
    let gray = CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.6);
    g.create_pen(pen, gray, 2.0, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
    let (low, high) = (1.0, PLACEHOLDER_SIZE as f32 - 1.0);
    let corners = [PointF::new(low, low), PointF::new(high, low), PointF::new(high, high), PointF::new(low, high)];
    g.draw_polygon(pen, &corners)?;
    g.draw_line(pen, corners[0], corners[2])?;
    g.draw_line(pen, corners[1], corners[3])?;
    Ok(Arc::from(g.finish_bitmap()?))
}

impl EmbeddedImage {
    /// Creates an image from its bytes and format.
    pub fn new(bytes: Vec<u8>, format: GraphicsBitmapFormat) -> EmbeddedImage {
        EmbeddedImage { bytes, format, decoded: DecodedCell::default() }
    }

    /// Creates an image from bytes whose format is detected from the signature at their start (as
    /// `Image.FromStream` auto-detects); `None` if the signature is not one of a known image format.
    pub fn from_bytes(bytes: Vec<u8>) -> Option<EmbeddedImage> {
        let format = sniff_format(&bytes)?;
        Some(EmbeddedImage::new(bytes, format))
    }

    /// The decoded bitmap. It is decoded on the first call and the same bitmap is given from then on, so that the
    /// objects of two formattings of a course share it and compare equal, as in the C#. An image that cannot be
    /// decoded (for example a compressed TIFF file) gives a placeholder, so that it does not prevent the rest of
    /// the course from being drawn; its bytes are kept.
    pub fn decoded(&self, loader: &dyn GraphicsBitmapLoader) -> GraphicsResult<Arc<dyn GraphicsBitmap>> {
        if let Some(bitmap) = self.decoded.0.get() {
            return Ok(Arc::clone(bitmap));
        }
        let bitmap: Arc<dyn GraphicsBitmap> = match loader.read_bitmap_from_stream(&self.bytes) {
            Ok(Some(bitmap)) => Arc::from(bitmap),
            Ok(None) | Err(_) => placeholder_bitmap(loader)?,
        };
        Ok(Arc::clone(self.decoded.0.get_or_init(|| bitmap)))
    }
}

/// Detects the image format from the signature at the start of the bytes.
fn sniff_format(bytes: &[u8]) -> Option<GraphicsBitmapFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some(GraphicsBitmapFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(GraphicsBitmapFormat::Jpeg)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some(GraphicsBitmapFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(GraphicsBitmapFormat::Bmp)
    } else if bytes.starts_with(&[b'I', b'I', 0x2A, 0x00]) || bytes.starts_with(&[b'M', b'M', 0x00, 0x2A]) {
        Some(GraphicsBitmapFormat::Tiff)
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some(GraphicsBitmapFormat::WebP)
    } else {
        None
    }
}

/// A special describes a special additional object that isn't a control and doesn't fit into the normal
/// control hierarchy. Specials are often shared among all the courses (`Special`).
#[derive(Debug, Clone)]
pub struct Special {
    /// The kind of special (`kind`).
    pub kind: SpecialKind,
    /// The locations: one or more coordinates, two for a rectangle (`locations`).
    pub locations: Vec<PointF>,
    /// The orientation in degrees (`orientation`): of crossing points in the C#; here also the rotation of
    /// rectangles, ellipses, texts and images around their center, counterclockwise (0 when not turned).
    pub orientation: f32,
    /// For crossing points only, the mm of stretch, 0.0 being the default (`stretch`).
    pub stretch: f32,
    /// If true, the special is in all courses (`allCourses`).
    pub all_courses: bool,
    /// If `all_courses` is false, the course designators this special is in; `None` when `all_courses` is true
    /// (`courses`).
    pub courses: Option<Vec<CourseDesignator>>,
    /// For text, line, rectangle and ellipse, the color; `None` for the other kinds (`color`).
    pub color: Option<SpecialColor>,
    /// For line and rectangle, the kind of line (`lineKind`).
    pub line_kind: LineKind,
    /// For line and rectangle, the width of the line (`lineWidth`).
    pub line_width: f32,
    /// For line and rectangle, either the gap in dashes or the gap between double lines (`gapSize`).
    pub gap_size: f32,
    /// For line and rectangle, the length of the dashes (`dashSize`).
    pub dash_size: f32,
    /// For rectangle, the corner radius (`cornerRadius`).
    pub corner_radius: f32,
    /// For text objects, the text (`text`).
    pub text: Option<String>,
    /// For text objects, the font name (`fontName`).
    pub font_name: Option<String>,
    /// For text objects, the bold font style (`fontBold`).
    pub font_bold: bool,
    /// For text objects, the italic font style (`fontItalic`).
    pub font_italic: bool,
    /// For text objects, the font height (digit height, not em height), or -1 for auto, the old style
    /// (`fontHeight`).
    pub font_height: f32,
    /// For description objects, the number of columns (`numColumns`).
    pub num_columns: i32,
    /// For image objects, the embedded image (`imageBitmap`). The C# compares bitmaps by reference; here the
    /// images are shared through `Rc` and compared by identity too, so a clone is equal and a re-read image
    /// is not.
    pub image_bitmap: Option<Arc<EmbeddedImage>>,
}

impl Default for Special {
    /// A special as made by the C# default constructor: font height -1 and one column, everything else zero.
    fn default() -> Self {
        Special {
            kind: SpecialKind::default(),
            locations: Vec::new(),
            orientation: 0.0,
            stretch: 0.0,
            all_courses: false,
            courses: None,
            color: None,
            line_kind: LineKind::default(),
            line_width: 0.0,
            gap_size: 0.0,
            dash_size: 0.0,
            corner_radius: 0.0,
            text: None,
            font_name: None,
            font_bold: false,
            font_italic: false,
            font_height: -1.0,
            num_columns: 1,
            image_bitmap: None,
        }
    }
}

impl Special {
    /// Creates a special in all courses (`new Special(kind, locations)`).
    pub fn new(kind: SpecialKind, locations: &[PointF]) -> Special {
        Special { kind, locations: locations.to_vec(), all_courses: true, ..Special::default() }
    }

    /// Checks the special (`Validate`): the first rule that is broken is returned as an
    /// `ApplicationException`. Records the courses that use a description block.
    pub fn validate(&self, id: Id<Special>, validate_info: &mut ValidateInfo) -> Result<(), ApplicationException> {
        let err = |message: String| Err(ApplicationException::new(message));
        let count = self.locations.len();
        match self.kind {
            SpecialKind::FirstAid
            | SpecialKind::Water
            | SpecialKind::OptCrossing
            | SpecialKind::Forbidden
            | SpecialKind::RegMark => {
                if count != 1 {
                    return err(format!("Special point object {id} should have exactly 1 coordinate"));
                }
            }
            SpecialKind::Boundary | SpecialKind::Line => {
                if count < 2 {
                    return err(format!("Special line object {id} should have 2 or more coordinates"));
                }
            }
            SpecialKind::Oob | SpecialKind::Dangerous | SpecialKind::Construction | SpecialKind::WhiteOut => {
                if count < 2 {
                    return err(format!("Special line object {id} should have 3 or more coordinates"));
                }
            }
            SpecialKind::Text
            | SpecialKind::Descriptions
            | SpecialKind::Image
            | SpecialKind::Rectangle
            | SpecialKind::Ellipse => {
                if count != 2 {
                    return err(format!("Text or descriptions object {id} should have 2 coordinates"));
                }
            }
        }

        if self.kind == SpecialKind::Text && self.text.is_none() {
            return err(format!("Text object {id} should have non-null text"));
        }

        if self.kind == SpecialKind::Text {
            if self.font_name.as_deref().is_none_or(str::is_empty) {
                return err(format!("Text object {id} should have non-null font name"));
            }
            if self.color.is_none() {
                return err(format!("Text object {id} should have non-null color"));
            }
        }

        if matches!(self.kind, SpecialKind::Line | SpecialKind::Rectangle | SpecialKind::Ellipse)
            && self.color.is_none()
        {
            return err(format!("Text object {id} should have non-null color"));
        }

        if self.kind == SpecialKind::Descriptions && (self.num_columns < 1 || self.num_columns > 100) {
            return err(format!("Description object {id} should have 1-100 columns"));
        }

        if self.kind == SpecialKind::Image {
            if self.image_bitmap.is_none() {
                return err(format!("Image object {id} should have a non-null image"));
            }
        } else if self.image_bitmap.is_some() {
            return err(format!("Non-Image object {id} should have a null image"));
        }

        if self.all_courses {
            if self.courses.is_some() {
                return err(format!("Special {id} should have null courses array"));
            }

            if self.kind == SpecialKind::Descriptions {
                // All the courses have used a description block.
                for course_id in validate_info.db()?.all_course_ids() {
                    let designator = CourseDesignator::new(course_id);
                    if validate_info.used_description_courses.contains_key(&designator) {
                        return err(format!("Course {course_id} has multiple descriptions (special {id})"));
                    }
                    validate_info.used_description_courses.insert(designator, true);
                }
            }
        } else {
            // It is ok to have a zero-length array, if the special is in all controls but not on any course.
            let Some(courses) = &self.courses else {
                return err(format!("Special {id} should have real courses array"));
            };
            for course_designator in courses {
                if course_designator.is_not_all_controls() {
                    validate_info.db()?.check_course_id(course_designator.course_id())?;
                }

                if self.kind == SpecialKind::Descriptions {
                    // Mark off the courses that use this description block.
                    if validate_info.used_description_courses.contains_key(course_designator) {
                        return err(format!("{course_designator} has multiple descriptions (special {id})"));
                    }

                    // Enforce the constraint: all parts and specific parts cannot be mixed for descriptions on
                    // the same course.
                    if !course_designator.all_parts()
                        && validate_info
                            .used_description_courses
                            .contains_key(&CourseDesignator::new(course_designator.course_id()))
                    {
                        return err(format!(
                            "{course_designator} has conflict with all parts description (special {id})"
                        ));
                    }
                    if course_designator.all_parts() {
                        // Check if any specific parts of this course already have descriptions.
                        for used_course in validate_info.used_description_courses.keys() {
                            if used_course.course_id() == course_designator.course_id() && !used_course.all_parts() {
                                return err(format!(
                                    "{course_designator} has conflict with part-specific description (special {id})"
                                ));
                            }
                        }
                    }

                    validate_info.used_description_courses.insert(course_designator.clone(), true);
                }
            }
        }
        Ok(())
    }

    /// The `kind` attribute text of a special kind.
    fn kind_text(kind: SpecialKind) -> &'static str {
        match kind {
            SpecialKind::FirstAid => "first-aid",
            SpecialKind::Water => "water",
            SpecialKind::OptCrossing => "optional-crossing-point",
            SpecialKind::RegMark => "registration-mark",
            SpecialKind::Forbidden => "forbidden-route",
            SpecialKind::Boundary => "boundary",
            SpecialKind::Oob => "out-of-bounds",
            SpecialKind::Dangerous => "dangerous-area",
            SpecialKind::Construction => "temporary-construction",
            SpecialKind::WhiteOut => "white-out",
            SpecialKind::Text => "text",
            SpecialKind::Descriptions => "descriptions",
            SpecialKind::Image => "image",
            SpecialKind::Line => "line",
            SpecialKind::Rectangle => "rectangle",
            SpecialKind::Ellipse => "ellipse",
        }
    }
}

impl PartialEq for Special {
    /// Field by field (`Equals`); the images are compared by identity, as the C# compares references.
    fn eq(&self, other: &Self) -> bool {
        let same_image = match (&self.image_bitmap, &other.image_bitmap) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        other.kind == self.kind
            && other.orientation == self.orientation
            && other.stretch == self.stretch
            && other.all_courses == self.all_courses
            && other.color == self.color
            && other.line_kind == self.line_kind
            && other.line_width == self.line_width
            && other.gap_size == self.gap_size
            && other.dash_size == self.dash_size
            && other.corner_radius == self.corner_radius
            && other.text == self.text
            && other.font_name == self.font_name
            && other.font_bold == self.font_bold
            && other.font_italic == self.font_italic
            && other.font_height == self.font_height
            && other.num_columns == self.num_columns
            && same_image
            && other.courses == self.courses
            && other.locations == self.locations
    }
}

impl StorableObject for Special {
    /// The element name, `special-object`.
    fn element_name(&self) -> &str {
        "special-object"
    }

    /// Reads the attributes and the sub-elements of a `special-object` element (`ReadAttributesAndContent`).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let kind_text = xmlinput.get_attribute_string("kind")?;
        self.kind = match kind_text.as_str() {
            "first-aid" => SpecialKind::FirstAid,
            "water" => SpecialKind::Water,
            "optional-crossing-point" => SpecialKind::OptCrossing,
            "forbidden-route" => SpecialKind::Forbidden,
            "registration-mark" => SpecialKind::RegMark,
            "boundary" => SpecialKind::Boundary,
            "out-of-bounds" => SpecialKind::Oob,
            "dangerous-area" => SpecialKind::Dangerous,
            "temporary-construction" => SpecialKind::Construction,
            "white-out" => SpecialKind::WhiteOut,
            "text" => SpecialKind::Text,
            "descriptions" => SpecialKind::Descriptions,
            "image" => SpecialKind::Image,
            "line" => SpecialKind::Line,
            "rectangle" => SpecialKind::Rectangle,
            "ellipse" => SpecialKind::Ellipse,
            _ => return Err(xmlinput.bad_xml(&format!("Invalid special-object kind '{kind_text}'"))),
        };

        if self.kind == SpecialKind::OptCrossing {
            self.orientation = xmlinput.get_attribute_float("orientation")?;
            self.stretch = xmlinput.get_attribute_float_or("stretch", 0.0)?;
        } else if self.kind.can_turn() {
            // Not in the C#, which ignores the attribute on these kinds.
            self.orientation = xmlinput.get_attribute_float_or("orientation", 0.0)?;
        }

        self.text = None;
        self.all_courses = true;
        self.courses = None;
        self.image_bitmap = None;
        let mut location_list: Vec<PointF> = Vec::new();

        let has_color =
            matches!(self.kind, SpecialKind::Text | SpecialKind::Line | SpecialKind::Rectangle | SpecialKind::Ellipse);
        if has_color {
            self.color = Some(SpecialColor::UPPER_PURPLE); // default color is upper purple.
        }

        let mut first = true;
        while xmlinput.find_sub_element(first, &["text", "font", "location", "appearance", "courses", "image-data"])? {
            let element = xmlinput.name().to_string();
            match element.as_str() {
                "text" => {
                    self.text = Some(xmlinput.get_content_string()?);
                }

                "image-data" => {
                    // The format attribute is ignored, since the format is detected from the bytes.
                    let bytes = xmlinput.get_content_base64()?;
                    match EmbeddedImage::from_bytes(bytes) {
                        Some(image) => self.image_bitmap = Some(Arc::new(image)),
                        None => return Err(xmlinput.bad_xml("Image data could not be loaded")),
                    }
                }

                "font" => {
                    self.font_name = Some(xmlinput.get_attribute_string("name")?);
                    self.font_bold = xmlinput.get_attribute_bool("bold")?;
                    self.font_italic = xmlinput.get_attribute_bool("italic")?;
                    self.font_height = xmlinput.get_attribute_float_or("height", -1.0)?;
                    xmlinput.skip()?;
                }

                "location" => {
                    let x = xmlinput.get_attribute_float("x")?;
                    let y = xmlinput.get_attribute_float("y")?;
                    location_list.push(PointF::new(x, y));
                    xmlinput.skip()?;
                }

                "appearance" => {
                    self.num_columns = xmlinput.get_attribute_int_or("columns", 1)?;

                    if has_color {
                        self.color = Some(xmlinput.get_attribute_color("color", SpecialColor::UPPER_PURPLE)?);
                    }

                    match xmlinput.get_attribute_string_or("line-kind", "").as_str() {
                        "single" => self.line_kind = LineKind::Single,
                        "double" => self.line_kind = LineKind::Double,
                        "dashed" => self.line_kind = LineKind::Dashed,
                        _ => {}
                    }

                    self.line_width = xmlinput.get_attribute_float_or("line-width", 0.0)?;
                    self.gap_size = xmlinput.get_attribute_float_or("gap-size", 0.0)?;
                    self.dash_size = xmlinput.get_attribute_float_or("dash-size", 0.0)?;
                    if self.kind == SpecialKind::Rectangle {
                        self.corner_radius = xmlinput.get_attribute_float_or("corner-radius", 0.0)?;
                    }

                    xmlinput.skip()?;
                }

                "courses" => {
                    self.all_courses = xmlinput.get_attribute_bool_or("all", false)?;
                    if !self.all_courses {
                        let mut course_id_list: Vec<CourseDesignator> = Vec::new();
                        xmlinput.move_to_content()?;

                        let mut first_course = true;
                        while xmlinput.find_sub_element(first_course, &["course"])? {
                            let id = xmlinput.get_attribute_int("course")?;
                            let part = xmlinput.get_attribute_int_or("part", -1)?;
                            if part >= 0 {
                                course_id_list.push(CourseDesignator::with_part(Id::<Course>::new(id), part));
                            } else {
                                course_id_list.push(CourseDesignator::new(Id::<Course>::new(id)));
                            }
                            xmlinput.skip()?;
                            first_course = false;
                        }

                        self.courses = Some(course_id_list);
                    } else {
                        xmlinput.skip()?;
                    }
                }

                _ => {}
            }

            first = false;
        }

        if location_list.is_empty() {
            return Err(xmlinput.bad_xml("missing 'location' element"));
        }
        if self.kind == SpecialKind::Text && self.font_name.is_none() {
            return Err(xmlinput.bad_xml("missing 'font' element"));
        }
        if self.kind == SpecialKind::Image && self.image_bitmap.is_none() {
            return Err(xmlinput.bad_xml("Missing 'image-data' element"));
        }
        self.locations = location_list;
        Ok(())
    }

    /// Writes the attributes and the sub-elements of a `special-object` element (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        xmloutput.write_attribute_string("kind", Special::kind_text(self.kind))?;

        if self.kind == SpecialKind::OptCrossing {
            xmloutput.write_attribute_string("orientation", &xml_convert::to_string_f32(self.orientation))?;
            if self.stretch > 0.0 {
                xmloutput.write_attribute_string("stretch", &xml_convert::to_string_f32(self.stretch))?;
            }
        } else if self.kind.can_turn() && self.orientation != 0.0 {
            xmloutput.write_attribute_string("orientation", &xml_convert::to_string_f32(self.orientation))?;
        }

        if let Some(text) = &self.text {
            xmloutput.write_element_string("text", text)?;
        }

        if let Some(image) = &self.image_bitmap {
            let image_format = match image.format {
                GraphicsBitmapFormat::None | GraphicsBitmapFormat::Unknown | GraphicsBitmapFormat::Other => {
                    GraphicsBitmapFormat::Png
                }
                format => format,
            };
            xmloutput.write_start_element("image-data")?;
            xmloutput.write_attribute_string("format", util::image_format_text(image_format))?;
            xmloutput.write_base64(&image.bytes)?;
            xmloutput.write_end_element()?;
        }

        if self.kind == SpecialKind::Descriptions && self.num_columns > 1 {
            xmloutput.write_start_element("appearance")?;
            xmloutput.write_attribute_string("columns", &xml_convert::to_string_i32(self.num_columns))?;
            xmloutput.write_end_element()?;
        }

        if matches!(self.kind, SpecialKind::Text | SpecialKind::Line | SpecialKind::Rectangle | SpecialKind::Ellipse) {
            // The color is required for these kinds (the C# fails with a null reference otherwise).
            if self.color.is_none() {
                return Err(XmlWriterError {
                    message: "A special of this kind needs a color to be written.".to_string(),
                });
            }
        }

        if self.kind == SpecialKind::Text {
            xmloutput.write_start_element("font")?;
            xmloutput.write_attribute_string("name", self.font_name.as_deref().unwrap_or(""))?;
            xmloutput.write_attribute_string("bold", &xml_convert::to_string_bool(self.font_bold))?;
            xmloutput.write_attribute_string("italic", &xml_convert::to_string_bool(self.font_italic))?;
            if self.font_height > 0.0 {
                xmloutput.write_attribute_string("height", &xml_convert::to_string_f32(self.font_height))?;
            }
            xmloutput.write_end_element()?;
            xmloutput.write_start_element("appearance")?;
            if let Some(color) = &self.color {
                xmloutput.write_attribute_string("color", &color.to_string())?;
            }
            xmloutput.write_end_element()?;
        }

        if matches!(self.kind, SpecialKind::Line | SpecialKind::Rectangle | SpecialKind::Ellipse) {
            xmloutput.write_start_element("appearance")?;
            let line_kind_text = match self.line_kind {
                LineKind::Single => "single",
                LineKind::Double => "double",
                LineKind::Dashed => "dashed",
            };
            xmloutput.write_attribute_string("line-kind", line_kind_text)?;
            if let Some(color) = &self.color {
                xmloutput.write_attribute_string("color", &color.to_string())?;
            }
            xmloutput.write_attribute_string("line-width", &xml_convert::to_string_f32(self.line_width))?;
            if self.line_kind == LineKind::Double || self.line_kind == LineKind::Dashed {
                xmloutput.write_attribute_string("gap-size", &xml_convert::to_string_f32(self.gap_size))?;
            }
            if self.line_kind == LineKind::Dashed {
                xmloutput.write_attribute_string("dash-size", &xml_convert::to_string_f32(self.dash_size))?;
            }
            if self.kind == SpecialKind::Rectangle {
                xmloutput.write_attribute_string("corner-radius", &xml_convert::to_string_f32(self.corner_radius))?;
            }
            xmloutput.write_end_element()?;
        }

        for location in &self.locations {
            xmloutput.write_start_element("location")?;
            xmloutput.write_attribute_string("x", &xml_convert::to_string_f32(location.x))?;
            xmloutput.write_attribute_string("y", &xml_convert::to_string_f32(location.y))?;
            xmloutput.write_end_element()?;
        }

        xmloutput.write_start_element("courses")?;
        if self.all_courses {
            xmloutput.write_attribute_string("all", &xml_convert::to_string_bool(true))?;
        } else if let Some(courses) = &self.courses {
            for course_designator in courses {
                xmloutput.write_start_element("course")?;
                xmloutput
                    .write_attribute_string("course", &xml_convert::to_string_i32(course_designator.course_id().id))?;
                if !course_designator.all_parts() {
                    xmloutput.write_attribute_string("part", &xml_convert::to_string_i32(course_designator.part()))?;
                }
                xmloutput.write_end_element()?;
            }
        }
        xmloutput.write_end_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::CmykColor;
    use crate::xml_output::Formatting;

    /// Writes a special as a `special-object` element and reads it back (`RoundTripSpecials`, one object).
    fn round_trip(sp: &Special) -> (String, Special) {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(None).unwrap();
        w.write_start_element("specials").unwrap();
        w.write_start_element(sp.element_name()).unwrap();
        w.write_attribute_string("id", "1").unwrap();
        sp.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();

        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        input.read().unwrap();
        input.move_to_content().unwrap();
        assert_eq!(input.name(), "special-object");
        let mut read = Special::default();
        read.read_attributes_and_content(&mut input).unwrap();
        (text, read)
    }

    /// A shorthand for a point.
    fn pt(x: f32, y: f32) -> PointF {
        PointF::new(x, y)
    }

    /// A shorthand for a designator of a course.
    fn designator(n: i32) -> CourseDesignator {
        CourseDesignator::new(Id::new(n))
    }

    /// The rotation of a rectangle, an ellipse, a text or an image survives write and read; it is not written
    /// when it is zero (the files stay as the C# writes them).
    #[test]
    fn turned_rectangles_keep_their_rotation() {
        let mut sp = Special::new(SpecialKind::Rectangle, &[pt(0.0, 10.0), pt(20.0, 0.0)]);
        sp.color = Some(SpecialColor::UPPER_PURPLE);
        sp.font_name = Some("Arial".to_string());
        let (text, read) = round_trip(&sp);
        assert!(!text.contains("orientation"), "{text}");
        assert_eq!(read.orientation, 0.0);

        for kind in [SpecialKind::Rectangle, SpecialKind::Ellipse, SpecialKind::Text] {
            sp.kind = kind;
            sp.orientation = 32.5;
            let (text, read) = round_trip(&sp);
            assert!(text.contains("orientation=\"32.5\""), "{text}");
            assert_eq!(read.orientation, 32.5);
        }
    }

    /// The specials of `RoundTripSpecials` (without the image) survive write and read.
    #[test]
    fn round_trip_specials() {
        let mut list = vec![Special::new(SpecialKind::FirstAid, &[pt(4.5, 1.2)])];

        let mut sp = Special::new(SpecialKind::OptCrossing, &[pt(-4.2, 1.7)]);
        sp.all_courses = false;
        sp.courses = Some(vec![designator(1), designator(2), designator(3), CourseDesignator::all_controls()]);
        sp.orientation = 45.0;
        sp.stretch = 1.4;
        list.push(sp);

        list.push(Special::new(SpecialKind::Boundary, &[pt(8.0, 7.0), pt(1.0, 2.0)]));
        list.push(Special::new(SpecialKind::Oob, &[pt(3.0, 7.0), pt(11.0, 2.0), pt(0.0, -1.0), pt(-12.0, -3.0)]));

        let mut sp = Special::new(SpecialKind::Text, &[pt(3.0, 7.0), pt(11.0, 4.0)]);
        sp.text = Some("Hello".to_string());
        sp.font_name = Some("Tahoma".to_string());
        sp.font_bold = true;
        sp.font_height = 6.5;
        sp.all_courses = false;
        sp.color = Some(SpecialColor::new_cmyk(0.2, 0.5, 0.3, 0.0));
        sp.courses = Some(vec![designator(2), CourseDesignator::with_part(Id::new(3), 1)]);
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Descriptions, &[pt(5.0, 6.0), pt(11.0, 6.0)]);
        sp.num_columns = 2;
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Text, &[pt(8.0, 7.0), pt(18.0, 5.0)]);
        sp.font_name = Some("Courier New".to_string());
        sp.font_italic = true;
        sp.text = Some("$(CourseName)".to_string());
        sp.color = Some(SpecialColor::UPPER_PURPLE);
        list.push(sp);

        list.push(Special::new(
            SpecialKind::WhiteOut,
            &[pt(13.0, 17.0), pt(21.0, 12.0), pt(10.0, -1.0), pt(-2.0, 7.0)],
        ));

        let mut sp = Special::new(SpecialKind::Line, &[pt(8.0, 7.0), pt(1.0, 2.0), pt(5.0, 12.0)]);
        sp.color = Some(SpecialColor::BLACK);
        sp.line_kind = LineKind::Single;
        sp.line_width = 0.1;
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Line, &[pt(8.0, 7.0), pt(1.0, 2.0), pt(5.0, 12.0)]);
        sp.color = Some(SpecialColor::new_cmyk(1.0, 0.66, 0.45, 0.83));
        sp.line_kind = LineKind::Double;
        sp.line_width = 0.1;
        sp.gap_size = 0.15;
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Line, &[pt(8.0, 7.0), pt(1.0, 2.0)]);
        sp.color = Some(SpecialColor::LOWER_PURPLE);
        sp.line_kind = LineKind::Dashed;
        sp.line_width = 0.1;
        sp.gap_size = 0.15;
        sp.dash_size = 0.44;
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Rectangle, &[pt(8.0, 7.0), pt(1.0, 2.0)]);
        sp.color = Some(SpecialColor::UPPER_PURPLE);
        sp.line_width = 0.1;
        sp.corner_radius = 0.23;
        list.push(sp);

        let mut sp = Special::new(SpecialKind::Ellipse, &[pt(5.0, 6.0), pt(1.0, 3.0)]);
        sp.color = Some(SpecialColor::new_custom(CmykColor::from_cmyk(0.8, 0.3, 0.2, 0.1)));
        sp.line_kind = LineKind::Double;
        sp.line_width = 0.25;
        list.push(sp);

        for sp in list {
            let (xml, read) = round_trip(&sp);
            assert_eq!(read, sp, "{xml}");
            assert_eq!(round_trip(&read).0, xml);
        }
    }

    /// An image keeps its bytes and format; a re-read image is a different object, so it only compares equal
    /// once the image is shared again (as `RoundTripSpecials` does).
    #[test]
    fn round_trip_image_special() {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        bytes.extend((0..200u8).map(|b| b.wrapping_mul(7)));
        let image = Arc::new(EmbeddedImage::from_bytes(bytes.clone()).unwrap());
        assert_eq!(image.format, GraphicsBitmapFormat::Png);

        let mut sp = Special::new(SpecialKind::Image, &[pt(18.0, 17.0), pt(28.0, 15.0)]);
        sp.image_bitmap = Some(image.clone());
        sp.text = Some("testimage.png".to_string());

        let (xml, mut read) = round_trip(&sp);
        assert!(xml.contains("<image-data format=\"png\">"), "{xml}");
        let loaded = read.image_bitmap.clone().unwrap();
        assert_eq!(loaded.bytes, bytes);
        assert_eq!(loaded.format, GraphicsBitmapFormat::Png);
        assert_ne!(read, sp);
        read.image_bitmap = Some(image);
        assert_eq!(read, sp);
        assert_eq!(sp.clone(), sp);
    }

    /// Data that is not an image is a file format error.
    #[test]
    fn bad_image_data_is_an_error() {
        let mut sp = Special::new(SpecialKind::Image, &[pt(1.0, 1.0), pt(2.0, 2.0)]);
        sp.image_bitmap = Some(Arc::new(EmbeddedImage::new(vec![1, 2, 3, 4], GraphicsBitmapFormat::Png)));
        let mut w = XmlTextWriter::new("utf-16");
        w.write_start_document(None).unwrap();
        w.write_start_element("special-object").unwrap();
        sp.write_attributes_and_content(&mut w).unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let text = w.into_string();
        let mut input = XmlInput::from_text(&text, "test.xml").unwrap();
        input.move_to_content().unwrap();
        let mut read = Special::default();
        assert!(read.read_attributes_and_content(&mut input).is_err());
    }
}
