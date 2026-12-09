//! The structures of an Open Orienteering Mapper file and their XML reading (`OpenMapperFileFormat.cs`).
//!
//! Every structure has a `read_from_xml` that follows the protocol of the C# method it ports: it starts on the
//! element of the structure, reads its attributes and children, and leaves the reader on the next node after
//! the element (the C# `FindSubElement` and `Skip` conventions of [`XmlInput`]).
//!
//! Since batch 12b the structures also have the `write_to_xml` and `write_start_element_to_xml` methods
//! (`WriteToXml` and `WriteStartElementToXml`), which write with the [`XmlWriter`](super::xml_writer::XmlWriter).
//!
//! Differences from C#:
//!
//! - the text of an element (`GetContentString`) has its line ends normalized to `\n`, as the `XmlReader` of
//!   `XmlInput.cs` does;
//! - a coordinate list in text form that is malformed is an error ([`XmlInputError`]), where C# throws
//!   `IndexOutOfRangeException` or `FormatException`, and it cannot loop forever.

use super::xml_writer::XmlWriter;
use crate::ocad::xml_input::{XmlInput, XmlInputError, XmlNodeType};

/// The result of reading XML.
pub type XmlResult<T> = Result<T, XmlInputError>;

/// The text of the current element with the line ends of the XML specification (`\r\n` and `\r` become `\n`),
/// and moves past the element (`GetContentString` of an `XmlReader`).
pub fn content_string(xml: &mut XmlInput) -> XmlResult<String> {
    let text = xml.get_content_string()?;
    Ok(normalize_line_ends(&text))
}

/// Replaces `\r\n` and `\r` by `\n`.
fn normalize_line_ends(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_string();
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A color (`OpenMapperColor`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperColor {
    /// `priority`: the order, also used as the color id.
    pub priority: i32,
    /// `c`: cyan.
    pub c: f32,
    /// `m`: magenta.
    pub m: f32,
    /// `y`: yellow.
    pub y: f32,
    /// `k`: black.
    pub k: f32,
    /// `opacity`.
    pub opacity: f32,
    /// `name`.
    pub name: String,
    /// `knockout` (the opposite of overprint).
    pub knockout: bool,
}

impl OpenMapperColor {
    /// The number that is used for registration black (`RegistrationBlackId`).
    pub const REGISTRATION_BLACK_ID: i32 = -900;

    /// Reads a `color` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperColor> {
        let mut color = OpenMapperColor {
            priority: xml.get_attribute_int("priority")?,
            name: xml.get_attribute_string_or("name", ""),
            c: xml.get_attribute_float("c")?,
            m: xml.get_attribute_float("m")?,
            y: xml.get_attribute_float("y")?,
            k: xml.get_attribute_float("k")?,
            opacity: xml.get_attribute_float_or("opacity", 1.0)?,
            knockout: false,
        };

        let mut first = true;
        while xml.find_sub_element(first, &["cmyk", "rgb", "spotcolors"])? {
            if xml.name() == "spotcolors" {
                color.knockout = xml.get_attribute_bool_or("knockout", false)?;
            }
            xml.skip()?;
            first = false;
        }
        Ok(color)
    }
}

/// A template (`OpenMapperTemplate`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperTemplate {
    /// `open`.
    pub open: bool,
    /// `name`.
    pub name: String,
    /// `relpath`.
    pub rel_path: String,
    /// `path`.
    pub path: String,
    /// The `x` of the active transformation.
    pub x: i32,
    /// The `y` of the active transformation.
    pub y: i32,
    /// The `scale_x` of the active transformation.
    pub scale_x: f64,
    /// The `scale_y` of the active transformation.
    pub scale_y: f64,
    /// The `rotation` of the active transformation, in radians.
    pub rotation: f64,
    /// `georef`.
    pub georef: bool,
    /// The content of `crs_spec`, `None` when the element is missing.
    pub crs_spec: Option<String>,
}

impl OpenMapperTemplate {
    /// Reads a `template` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperTemplate> {
        let mut template = OpenMapperTemplate {
            open: xml.get_attribute_bool_or("open", false)?,
            name: xml.get_attribute_string_or("name", ""),
            path: xml.get_attribute_string_or("path", ""),
            rel_path: xml.get_attribute_string_or("relpath", ""),
            georef: xml.get_attribute_bool_or("georef", false)?,
            ..OpenMapperTemplate::default()
        };

        let mut first = true;
        while xml.find_sub_element(first, &["transformations", "crs_spec"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "transformations" => {
                    let mut first_transformation = true;
                    while xml.find_sub_element(first_transformation, &["transformation"])? {
                        let role = xml.get_attribute_string_or("role", "");
                        if role.eq_ignore_ascii_case("active") {
                            template.x = xml.get_attribute_int_or("x", 0)?;
                            template.y = xml.get_attribute_int_or("y", 0)?;
                            template.scale_x = xml.get_attribute_double_or("scale_x", 1.0)?;
                            template.scale_y = xml.get_attribute_double_or("scale_y", 1.0)?;
                            template.rotation = xml.get_attribute_double_or("rotation", 0.0)?;
                        }
                        xml.skip()?;
                        first_transformation = false;
                    }
                }
                "crs_spec" => template.crs_spec = Some(content_string(xml)?),
                _ => {}
            }
            first = false;
        }
        Ok(template)
    }
}

/// The visibility of a template in the view (`OpenMapperView.TemplateVisibility`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemplateVisibility {
    /// `template`: the index of the template.
    pub template_ref: i32,
    /// `opacity`.
    pub template_opacity: f32,
    /// `visible`.
    pub template_visible: bool,
}

/// The view of the map (`OpenMapperView`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperView {
    /// The `color` of the `grid`.
    pub grid_color: String,
    /// The `display` of the `grid`.
    pub grid_display: i32,
    /// The `alignment` of the `grid`.
    pub grid_alignment: i32,
    /// The `additional_rotation` of the `grid`.
    pub grid_additional_rotation: f64,
    /// The `unit` of the `grid`.
    pub grid_unit: i32,
    /// The `h_spacing` of the `grid`.
    pub grid_h_spacing: f64,
    /// The `v_spacing` of the `grid`.
    pub grid_v_spacing: f64,
    /// The `h_offset` of the `grid`.
    pub grid_h_offset: f64,
    /// The `v_offset` of the `grid`.
    pub grid_v_offset: f64,
    /// The `snapping_enabled` of the `grid`.
    pub grid_snapping_enabled: bool,
    /// The `zoom` of the `map_view`.
    pub map_zoom: f64,
    /// The `rotation` of the `map_view`.
    pub map_rotation: f64,
    /// The `position_x` of the `map_view`.
    pub map_x_position: i32,
    /// The `position_y` of the `map_view`.
    pub map_y_position: i32,
    /// The `grid` of the `map_view`.
    pub map_grid_visible: bool,
    /// The `overprinting_simulation_enabled` of the `map_view`.
    pub map_overprint_simulation: bool,
    /// The `opacity` of the `map` of the view.
    pub map_opacity: f32,
    /// The `visible` of the `map` of the view.
    pub map_visible: bool,
    /// The `templates` of the view, `None` when the element is missing.
    pub template_visibilities: Option<Vec<TemplateVisibility>>,
}

impl OpenMapperView {
    /// Reads a `view` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperView> {
        let mut view = OpenMapperView::default();
        let mut first = true;
        while xml.find_sub_element(first, &["grid", "map_view"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "grid" => {
                    view.grid_color = xml.get_attribute_string_or("color", "");
                    view.grid_display = xml.get_attribute_int_or("display", 0)?;
                    view.grid_alignment = xml.get_attribute_int_or("alignment", 0)?;
                    view.grid_additional_rotation = xml.get_attribute_double_or("additional_rotation", 0.0)?;
                    view.grid_unit = xml.get_attribute_int_or("unit", 0)?;
                    view.grid_h_spacing = xml.get_attribute_double_or("h_spacing", 0.0)?;
                    view.grid_v_spacing = xml.get_attribute_double_or("v_spacing", 0.0)?;
                    view.grid_h_offset = xml.get_attribute_double_or("h_offset", 0.0)?;
                    view.grid_v_offset = xml.get_attribute_double_or("v_offset", 0.0)?;
                    view.grid_snapping_enabled = xml.get_attribute_bool_or("snapping_enabled", false)?;
                    xml.skip()?;
                }
                "map_view" => {
                    view.map_zoom = xml.get_attribute_double_or("zoom", 0.0)?;
                    view.map_rotation = xml.get_attribute_double_or("rotation", 0.0)?;
                    view.map_x_position = xml.get_attribute_int_or("position_x", 0)?;
                    view.map_y_position = xml.get_attribute_int_or("position_y", 0)?;
                    view.map_grid_visible = xml.get_attribute_bool_or("grid", false)?;
                    view.map_overprint_simulation =
                        xml.get_attribute_bool_or("overprinting_simulation_enabled", false)?;

                    let mut map_view_first = true;
                    while xml.find_sub_element(map_view_first, &["map", "templates"])? {
                        if xml.name() == "map" {
                            view.map_opacity = xml.get_attribute_float_or("opacity", 1.0)?;
                            view.map_visible = xml.get_attribute_bool_or("visible", false)?;
                            xml.skip()?;
                        } else {
                            view.template_visibilities = Some(Self::read_template_visibilities(xml)?);
                        }
                        map_view_first = false;
                    }
                }
                _ => {}
            }
            first = false;
        }
        Ok(view)
    }

    /// Reads the `templates` element of the view (`ReadTemplateVisibilitiesFromXml`).
    fn read_template_visibilities(xml: &mut XmlInput) -> XmlResult<Vec<TemplateVisibility>> {
        let mut visibilities = Vec::new();
        let mut first = true;
        while xml.find_sub_element(first, &["ref"])? {
            visibilities.push(TemplateVisibility {
                template_ref: xml.get_attribute_int_or("template", 0)?,
                template_opacity: xml.get_attribute_float_or("opacity", 1.0)?,
                template_visible: xml.get_attribute_bool_or("visible", false)?,
            });
            xml.skip()?;
            first = false;
        }
        Ok(visibilities)
    }
}

/// The print settings (`OpenMapperPrint`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperPrint {
    /// `scale`, -1 when missing.
    pub scale: f32,
    /// `resolution`, -1 when missing.
    pub resolution: f32,
    /// `templates_visible`.
    pub show_templates: bool,
    /// `grid_visible`.
    pub show_grid: bool,
    /// `mode`.
    pub mode: String,
    /// `color_mode`.
    pub color_mode: String,
    /// The `paper_size` of the `page_format`.
    pub paper_size: String,
    /// Whether the `orientation` of the `page_format` is landscape.
    pub orientation_landscape: bool,
    /// The `h_overlap` of the `page_format`.
    pub h_overlap: f32,
    /// The `v_overlap` of the `page_format`.
    pub v_overlap: f32,
    /// The `width` of the `dimensions`.
    pub dimension_width: f32,
    /// The `height` of the `dimensions`.
    pub dimension_height: f32,
    /// The `left` of the `page_rect`.
    pub page_rect_left: f32,
    /// The `top` of the `page_rect`.
    pub page_rect_top: f32,
    /// The `width` of the `page_rect`.
    pub page_rect_width: f32,
    /// The `height` of the `page_rect`.
    pub page_rect_height: f32,
    /// The `left` of the `print_area`.
    pub print_area_left: f32,
    /// The `top` of the `print_area`.
    pub print_area_top: f32,
    /// The `width` of the `print_area`.
    pub print_area_width: f32,
    /// The `height` of the `print_area`.
    pub print_area_height: f32,
}

impl OpenMapperPrint {
    /// Reads a `print` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperPrint> {
        let mut print = OpenMapperPrint {
            scale: xml.get_attribute_float_or("scale", -1.0)?,
            resolution: xml.get_attribute_float_or("resolution", -1.0)?,
            show_templates: xml.get_attribute_bool_or("templates_visible", false)?,
            show_grid: xml.get_attribute_bool_or("grid_visible", false)?,
            mode: xml.get_attribute_string_or("mode", ""),
            color_mode: xml.get_attribute_string_or("color_mode", ""),
            ..OpenMapperPrint::default()
        };

        let mut first = true;
        while xml.find_sub_element(first, &["page_format", "print_area"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "page_format" => {
                    print.paper_size = xml.get_attribute_string_or("paper_size", "");
                    let orientation = xml.get_attribute_string_or("orientation", "portrait");
                    print.orientation_landscape = orientation == "landscape";
                    print.h_overlap = xml.get_attribute_float_or("h_overlap", 0.0)?;
                    print.v_overlap = xml.get_attribute_float_or("v_overlap", 0.0)?;

                    let mut first_child = true;
                    while xml.find_sub_element(first_child, &["dimensions", "page_rect"])? {
                        if xml.name() == "dimensions" {
                            print.dimension_width = xml.get_attribute_float_or("width", 0.0)?;
                            print.dimension_height = xml.get_attribute_float_or("height", 0.0)?;
                        } else {
                            print.page_rect_left = xml.get_attribute_float_or("left", 0.0)?;
                            print.page_rect_top = xml.get_attribute_float_or("top", 0.0)?;
                            print.page_rect_width = xml.get_attribute_float_or("width", 0.0)?;
                            print.page_rect_height = xml.get_attribute_float_or("height", 0.0)?;
                        }
                        xml.skip()?;
                        first_child = false;
                    }
                }
                "print_area" => {
                    print.print_area_left = xml.get_attribute_float_or("left", 0.0)?;
                    print.print_area_top = xml.get_attribute_float_or("top", 0.0)?;
                    print.print_area_width = xml.get_attribute_float_or("width", 0.0)?;
                    print.print_area_height = xml.get_attribute_float_or("height", 0.0)?;
                    xml.skip()?;
                }
                _ => {}
            }
            first = false;
        }
        Ok(print)
    }
}

/// The kind of reference system of the grid (`OpenMapperGeoreferencing.ReferenceSystem`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReferenceSystem {
    /// A local system.
    #[default]
    Local,
    /// UTM.
    Utm,
    /// Gauss-Krueger, datum Potsdam.
    GaussKrueger,
    /// An EPSG code.
    Epsg,
    /// A Proj4 string.
    Proj4,
}

/// The georeferencing (`OpenMapperGeoreferencing`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperGeoreferencing {
    /// `scale`.
    pub scale: f64,
    /// `grid_scale_factor`.
    pub grid_scale: f64,
    /// `declination`.
    pub declination: f64,
    /// `grivation`.
    pub grivation: f64,
    /// The `x` of the `ref_point` on paper.
    pub paper_ref_x: f64,
    /// The `y` of the `ref_point` on paper.
    pub paper_ref_y: f64,
    /// The `x` of the `ref_point` of the projected system.
    pub grid_ref_x: f64,
    /// The `y` of the `ref_point` of the projected system.
    pub grid_ref_y: f64,
    /// The reference system of the grid.
    pub grid_ref_system: ReferenceSystem,
    /// The `parameter` of the projected system (UTM zone, EPSG code, Proj4 string).
    pub grid_ref_parameter: String,
    /// The `language` of the `spec`.
    pub grid_ref_spec_language: String,
    /// The content of the `spec`.
    pub grid_ref_spec: String,
}

impl OpenMapperGeoreferencing {
    /// Reads a `georeferencing` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperGeoreferencing> {
        let mut projection = OpenMapperGeoreferencing {
            scale: xml.get_attribute_double("scale")?,
            grid_scale: xml.get_attribute_double_or("grid_scale_factor", 1.0)?,
            declination: xml.get_attribute_double_or("declination", 0.0)?,
            grivation: xml.get_attribute_double_or("grivation", 0.0)?,
            ..OpenMapperGeoreferencing::default()
        };

        let mut first = true;
        while xml.find_sub_element(first, &["ref_point", "projected_crs", "geographic_crs"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "ref_point" => {
                    projection.paper_ref_x = xml.get_attribute_double_or("x", 0.0)?;
                    projection.paper_ref_y = xml.get_attribute_double_or("y", 0.0)?;
                    xml.skip()?;
                }
                "projected_crs" => Self::read_projected_crs(xml, &mut projection)?,
                // Not read: it can all be recomputed.
                _ => xml.skip()?,
            }
            first = false;
        }
        Ok(projection)
    }

    /// Reads a `projected_crs` element (`ReadProjectedCrs`).
    fn read_projected_crs(xml: &mut XmlInput, projection: &mut OpenMapperGeoreferencing) -> XmlResult<()> {
        projection.grid_ref_parameter = String::new();
        projection.grid_ref_x = 0.0;
        projection.grid_ref_y = 0.0;
        projection.grid_ref_spec = String::new();
        projection.grid_ref_spec_language = String::new();

        let id = xml.get_attribute_string_or("id", "");
        projection.grid_ref_system = match id.as_str() {
            "Local" => ReferenceSystem::Local,
            "UTM" => ReferenceSystem::Utm,
            "Gauss-Krueger, datum: Potsdam" => ReferenceSystem::GaussKrueger,
            "EPSG" => ReferenceSystem::Epsg,
            "PROJ.4" | "" => ReferenceSystem::Proj4,
            _ => return Err(xml.bad_xml(&format!("Unknown projected coordinate system: '{id}'"))),
        };

        let mut first = true;
        while xml.find_sub_element(first, &["ref_point", "parameter", "spec"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "ref_point" => {
                    projection.grid_ref_x = xml.get_attribute_double_or("x", 0.0)?;
                    projection.grid_ref_y = xml.get_attribute_double_or("y", 0.0)?;
                    xml.skip()?;
                }
                "parameter" => projection.grid_ref_parameter = content_string(xml)?,
                "spec" => {
                    projection.grid_ref_spec_language = xml.get_attribute_string_or("language", "");
                    projection.grid_ref_spec = content_string(xml)?;
                }
                _ => {}
            }
            first = false;
        }
        Ok(())
    }
}

/// A point symbol (`OpenMapperPointSymbol`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperPointSymbol {
    /// `rotatable`.
    pub is_rotatable: bool,
    /// `inner_radius`.
    pub inner_radius: i32,
    /// `inner_color`.
    pub inner_color: i32,
    /// `outer_width`.
    pub outer_width: i32,
    /// `outer_color`.
    pub outer_color: i32,
}

impl OpenMapperPointSymbol {
    /// Reads the attributes of a `point_symbol` element; it does not move (`ReadFromXml`).
    pub fn read_from_xml(xml: &XmlInput) -> XmlResult<OpenMapperPointSymbol> {
        Ok(OpenMapperPointSymbol {
            is_rotatable: xml.get_attribute_bool_or("rotatable", false)?,
            inner_radius: xml.get_attribute_int_or("inner_radius", 0)?,
            inner_color: xml.get_attribute_int_or("inner_color", -1)?,
            outer_width: xml.get_attribute_int_or("outer_width", 0)?,
            outer_color: xml.get_attribute_int_or("outer_color", -1)?,
        })
    }
}

/// A line symbol (`OpenMapperLineSymbol`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperLineSymbol {
    /// `color`.
    pub color: i32,
    /// `line_width`.
    pub line_width: i32,
    /// `minimum_length`.
    pub minimum_length: i32,
    /// `join_style`.
    pub join_style: i32,
    /// `cap_style`.
    pub cap_style: i32,
    /// `pointed_cap_length`.
    pub pointed_cap_length: i32,
    /// `start_offset`.
    pub start_offset: i32,
    /// `end_offset`.
    pub end_offset: i32,
    /// `dashed`.
    pub dashed: bool,
    /// `segment_length`.
    pub segment_length: i32,
    /// `end_length`.
    pub end_length: i32,
    /// `show_at_least_one_symbol`.
    pub show_at_least_one_symbol: bool,
    /// `minimum_mid_symbol_count`.
    pub min_mid_symbol_count: i32,
    /// `minimum_mid_symbol_count_when_closed`.
    pub min_mid_symbol_count_when_closed: i32,
    /// `dash_length`.
    pub dash_length: i32,
    /// `break_length`.
    pub break_length: i32,
    /// `dashes_in_group`.
    pub dashes_in_group: i32,
    /// `in_group_break_length`.
    pub in_group_break_length: i32,
    /// `half_outer_dashes`.
    pub half_outer_dashes: bool,
    /// `mid_symbols_per_spot`.
    pub mid_symbols_per_spot: i32,
    /// `mid_symbol_distance`.
    pub mid_symbol_distance: i32,
    /// `mid_symbol_placement`.
    pub mid_symbol_placement: i32,
    /// `suppress_dash_symbol_at_ends`.
    pub suppress_dash_symbol_at_ends: bool,
    /// `scale_dash_symbol`, true when missing.
    pub scale_dash_symbol: bool,
}

impl OpenMapperLineSymbol {
    /// Reads the attributes of a `line_symbol` element; it does not move (`ReadFromXml`).
    pub fn read_from_xml(xml: &XmlInput) -> XmlResult<OpenMapperLineSymbol> {
        let int = |name: &str, def: i32| xml.get_attribute_int_or(name, def);
        let boolean = |name: &str, def: bool| xml.get_attribute_bool_or(name, def);
        Ok(OpenMapperLineSymbol {
            color: int("color", -1)?,
            line_width: int("line_width", 0)?,
            minimum_length: int("minimum_length", 0)?,
            join_style: int("join_style", 0)?,
            cap_style: int("cap_style", 0)?,
            pointed_cap_length: int("pointed_cap_length", 0)?,
            start_offset: int("start_offset", 0)?,
            end_offset: int("end_offset", 0)?,
            dashed: boolean("dashed", false)?,
            segment_length: int("segment_length", 0)?,
            end_length: int("end_length", 0)?,
            show_at_least_one_symbol: boolean("show_at_least_one_symbol", false)?,
            min_mid_symbol_count: int("minimum_mid_symbol_count", 0)?,
            min_mid_symbol_count_when_closed: int("minimum_mid_symbol_count_when_closed", 0)?,
            dash_length: int("dash_length", 0)?,
            break_length: int("break_length", 0)?,
            dashes_in_group: int("dashes_in_group", 0)?,
            in_group_break_length: int("in_group_break_length", 0)?,
            half_outer_dashes: boolean("half_outer_dashes", false)?,
            mid_symbols_per_spot: int("mid_symbols_per_spot", 0)?,
            mid_symbol_distance: int("mid_symbol_distance", 0)?,
            mid_symbol_placement: int("mid_symbol_placement", 0)?,
            suppress_dash_symbol_at_ends: boolean("suppress_dash_symbol_at_ends", false)?,
            scale_dash_symbol: boolean("scale_dash_symbol", true)?,
        })
    }
}

/// An area symbol (`OpenMapperAreaSymbol`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperAreaSymbol {
    /// `inner_color`.
    pub inner_color: i32,
}

impl OpenMapperAreaSymbol {
    /// Reads the attributes of an `area_symbol` element; it does not move (`ReadFromXml`).
    pub fn read_from_xml(xml: &XmlInput) -> XmlResult<OpenMapperAreaSymbol> {
        Ok(OpenMapperAreaSymbol { inner_color: xml.get_attribute_int_or("inner_color", -1)? })
    }
}

/// A point, line or area symbol inside a glyph (`OpenMapperSymbol` and its subclasses).
#[derive(Debug, Clone, PartialEq)]
pub enum OpenMapperSymbol {
    /// A point symbol.
    Point(OpenMapperPointSymbol),
    /// A line symbol.
    Line(OpenMapperLineSymbol),
    /// An area symbol.
    Area(OpenMapperAreaSymbol),
}

impl OpenMapperSymbol {
    /// Reads the symbol at the current element and skips the element; `None` for an element that is not a
    /// point, line or area symbol (`ReadFromXml` of `OpenMapperSymbol`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<Option<OpenMapperSymbol>> {
        let symbol = match xml.name() {
            "point_symbol" => Some(OpenMapperSymbol::Point(OpenMapperPointSymbol::read_from_xml(xml)?)),
            "line_symbol" => Some(OpenMapperSymbol::Line(OpenMapperLineSymbol::read_from_xml(xml)?)),
            "area_symbol" => Some(OpenMapperSymbol::Area(OpenMapperAreaSymbol::read_from_xml(xml)?)),
            _ => None,
        };
        xml.skip()?;
        Ok(symbol)
    }
}

/// A text symbol (`OpenMapperTextSymbol`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperTextSymbol {
    /// The `family` of the `font`.
    pub font_family: String,
    /// The `size` of the `font`.
    pub font_size: i32,
    /// The `bold` of the `font`.
    pub font_bold: bool,
    /// The `italic` of the `font`.
    pub font_italic: bool,
    /// The `underline` of the `font`.
    pub font_underline: bool,
    /// The `color` of the `text`.
    pub color: i32,
    /// The `line_spacing` of the `text`.
    pub line_spacing: f32,
    /// The `paragraph_spacing` of the `text`.
    pub para_spacing: i32,
    /// The `character_spacing` of the `text`.
    pub char_spacing: f32,
    /// The `kerning` of the `text`.
    pub kerning: bool,
    /// Whether there is a `framing` element.
    pub framing: bool,
    /// The `color` of the `framing`.
    pub framing_color: i32,
    /// The `mode` of the `framing`.
    pub framing_mode: i32,
    /// The `line_half_width` of the `framing`.
    pub framing_line_half_width: i32,
    /// The `shadow_x_offset` of the `framing`.
    pub shadow_x_offset: i32,
    /// The `shadow_y_offset` of the `framing`.
    pub shadow_y_offset: i32,
    /// Whether there is a `line_below` element.
    pub line_below: bool,
    /// The `color` of the `line_below`.
    pub line_below_color: i32,
    /// The `width` of the `line_below`.
    pub line_below_width: i32,
    /// The `distance` of the `line_below`.
    pub line_below_distance: i32,
    /// The `tabs`, `None` when there is no `tabs` element.
    pub tab_stops: Option<Vec<i32>>,
}

impl OpenMapperTextSymbol {
    /// Reads a `text_symbol` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperTextSymbol> {
        let mut text = OpenMapperTextSymbol::default();
        let mut first = true;
        while xml.find_sub_element(first, &["font", "text", "framing", "line_below", "tabs"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "font" => {
                    text.font_family = xml.get_attribute_string_or("family", "Arial");
                    text.font_size = xml.get_attribute_int_or("size", 4000)?;
                    text.font_bold = xml.get_attribute_bool_or("bold", false)?;
                    text.font_italic = xml.get_attribute_bool_or("italic", false)?;
                    text.font_underline = xml.get_attribute_bool_or("underline", false)?;
                    xml.skip()?;
                }
                "text" => {
                    text.color = xml.get_attribute_int_or("color", -1)?;
                    text.line_spacing = xml.get_attribute_float_or("line_spacing", 1.0)?;
                    text.para_spacing = xml.get_attribute_int_or("paragraph_spacing", 0)?;
                    text.char_spacing = xml.get_attribute_float_or("character_spacing", 0.0)?;
                    text.kerning = xml.get_attribute_bool_or("kerning", false)?;
                    xml.skip()?;
                }
                "framing" => {
                    text.framing = true;
                    text.framing_color = xml.get_attribute_int_or("color", -1)?;
                    text.framing_mode = xml.get_attribute_int("mode")?;
                    text.framing_line_half_width = xml.get_attribute_int_or("line_half_width", 0)?;
                    text.shadow_x_offset = xml.get_attribute_int_or("shadow_x_offset", 0)?;
                    text.shadow_y_offset = xml.get_attribute_int_or("shadow_y_offset", 0)?;
                    xml.skip()?;
                }
                "line_below" => {
                    text.line_below = true;
                    text.line_below_color = xml.get_attribute_int_or("color", -1)?;
                    text.line_below_width = xml.get_attribute_int_or("width", 0)?;
                    text.line_below_distance = xml.get_attribute_int_or("distance", 0)?;
                    xml.skip()?;
                }
                "tabs" => {
                    let mut tabs = Vec::new();
                    let mut first_tab = true;
                    while xml.find_sub_element(first_tab, &["tab"])? {
                        let content = content_string(xml)?;
                        let tab = pp_dotnet::xml_convert::to_int32(&content)?;
                        tabs.push(tab);
                        first_tab = false;
                    }
                    text.tab_stops = Some(tabs);
                }
                _ => {}
            }
            first = false;
        }
        Ok(text)
    }
}

/// A border of a line symbol (`OpenMapperBorder`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperBorder {
    /// `color`.
    pub color: i32,
    /// `width`.
    pub width: i32,
    /// `shift`.
    pub shift: i32,
    /// `dashed`.
    pub dashed: bool,
    /// `dash_length`.
    pub dash_length: i32,
    /// `break_length`.
    pub break_length: i32,
}

impl OpenMapperBorder {
    /// Reads the attributes of a `border` element; it does not move (`ReadFromXml`).
    pub fn read_from_xml(xml: &XmlInput) -> XmlResult<OpenMapperBorder> {
        Ok(OpenMapperBorder {
            color: xml.get_attribute_int("color")?,
            width: xml.get_attribute_int("width")?,
            shift: xml.get_attribute_int_or("shift", 0)?,
            dashed: xml.get_attribute_bool_or("dashed", false)?,
            dash_length: xml.get_attribute_int_or("dash_length", 0)?,
            break_length: xml.get_attribute_int_or("break_length", 0)?,
        })
    }
}

/// A pattern of an area symbol (`OpenMapperPattern`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenMapperPattern {
    /// `type`: 1 is hatching, 2 a pattern.
    pub pattern_type: i32,
    /// `angle`, in radians.
    pub angle: f32,
    /// `rotatable`.
    pub rotatable: bool,
    /// `line_spacing`.
    pub line_spacing: i32,
    /// `line_offset`.
    pub line_offset: i32,
    /// `offset_along_line`.
    pub offset_along_line: i32,
    /// `color`, hatching only.
    pub color: i32,
    /// `line_width`, hatching only.
    pub line_width: i32,
    /// `point_distance`, pattern only.
    pub point_distance: i32,
    /// `no_clipping`, pattern only.
    pub no_clipping: i32,
}

impl OpenMapperPattern {
    /// Reads the attributes of a `pattern` element; it does not move (`ReadFromXml`).
    pub fn read_from_xml(xml: &XmlInput) -> XmlResult<OpenMapperPattern> {
        let mut pattern = OpenMapperPattern {
            pattern_type: xml.get_attribute_int("type")?,
            angle: xml.get_attribute_float_or("angle", 0.0)?,
            rotatable: xml.get_attribute_bool_or("rotatable", false)?,
            line_spacing: xml.get_attribute_int("line_spacing")?,
            line_offset: xml.get_attribute_int_or("line_offset", 0)?,
            offset_along_line: xml.get_attribute_int_or("offset_along_line", 0)?,
            ..OpenMapperPattern::default()
        };
        if pattern.pattern_type == 1 {
            pattern.color = xml.get_attribute_int("color")?;
            pattern.line_width = xml.get_attribute_int("line_width")?;
        } else {
            pattern.point_distance = xml.get_attribute_int("point_distance")?;
            pattern.no_clipping = xml.get_attribute_int_or("no_clipping", 0)?;
        }
        Ok(pattern)
    }
}

/// A coordinate of an object (`OpenMapperCoord`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenMapperCoord {
    /// `x`, in thousandths of a mm.
    pub x: i32,
    /// `y`, in thousandths of a mm, with the Y axis down.
    pub y: i32,
    /// `flags`.
    pub flags: i32,
}

impl OpenMapperCoord {
    /// The first point of a curve (`CurveStart`).
    pub const CURVE_START: i32 = 1 << 0;
    /// The last point of a closed path (`ClosePoint`).
    pub const CLOSE_POINT: i32 = 1 << 1;
    /// A gap point (`GapPoint`).
    pub const GAP_POINT: i32 = 1 << 2;
    /// The end of a part of an area: the next part is a hole (`HolePoint`).
    pub const HOLE_POINT: i32 = 1 << 4;
    /// A dash point (`DashPoint`).
    pub const DASH_POINT: i32 = 1 << 5;

    /// A coordinate (`new OpenMapperCoord(x, y, flags)`).
    pub fn new(x: i32, y: i32, flags: i32) -> OpenMapperCoord {
        OpenMapperCoord { x, y, flags }
    }

    /// Reads a `coord` element and skips it (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperCoord> {
        xml.check_element("coord")?;
        let coord = OpenMapperCoord {
            x: xml.get_attribute_int("x")?,
            y: xml.get_attribute_int("y")?,
            flags: xml.get_attribute_int_or("flags", 0)?,
        };
        xml.skip()?;
        Ok(coord)
    }
}

/// The coordinates of an object (`OpenMapperCoordList`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenMapperCoordList {
    /// The coordinates.
    pub coords: Vec<OpenMapperCoord>,
}

impl OpenMapperCoordList {
    /// Reads a `coords` element, in element form (`coord` children) or in text form (`x y flags;` items)
    /// (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperCoordList> {
        xml.check_element("coords")?;
        let count = xml.get_attribute_int("count")?;
        let count = usize::try_from(count).map_err(|_| xml.bad_xml("The count of the coordinates is negative."))?;
        let mut coords = vec![OpenMapperCoord::default(); count];

        if count == 0 {
            xml.skip()?;
        } else {
            xml.read()?;
            if xml.node_type() == XmlNodeType::Text {
                let text = xml.read_string()?;
                Self::read_from_text(xml, &text, &mut coords)?;
            } else {
                for slot in coords.iter_mut() {
                    if xml.node_type() == XmlNodeType::Element && xml.name() == "coord" {
                        *slot = OpenMapperCoord::read_from_xml(xml)?;
                    }
                }
            }
            // `ReadEndElement` and `MoveToContent`.
            xml.move_to_content()?;
            if xml.node_type() != XmlNodeType::EndElement {
                return Err(xml.bad_xml(&format!("Unexpected item '{}'; expected the end of 'coords'", xml.name())));
            }
            xml.read()?;
        }
        Ok(OpenMapperCoordList { coords })
    }

    /// Reads the text form of the coordinates (`ReadFromText`).
    fn read_from_text(xml: &XmlInput, text: &str, coords: &mut [OpenMapperCoord]) -> XmlResult<()> {
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0usize;
        let mut coord_index = 0usize;

        while coord_index < coords.len() {
            Self::scan_white_space(&chars, &mut i);
            let x = Self::scan_int(xml, &chars, &mut i)?;
            Self::scan_white_space(&chars, &mut i);
            let y = Self::scan_int(xml, &chars, &mut i)?;
            Self::scan_white_space(&chars, &mut i);
            let mut flags = 0;
            if i < chars.len() && chars[i] != ';' {
                flags = Self::scan_int(xml, &chars, &mut i)?;
            }
            Self::scan_white_space(&chars, &mut i);
            if i < chars.len() && chars[i] == ';' {
                i += 1;
                coords[coord_index] = OpenMapperCoord::new(x, y, flags);
                coord_index += 1;
            } else {
                return Err(xml.bad_xml("Bad format of the text of the coordinates: ';' expected."));
            }
        }
        Ok(())
    }

    /// Reads an integer with an optional minus sign (`ScanInt`).
    fn scan_int(xml: &XmlInput, chars: &[char], i: &mut usize) -> XmlResult<i32> {
        let mut digits = String::new();
        while *i < chars.len() && (chars[*i] == '-' || chars[*i].is_ascii_digit()) {
            digits.push(chars[*i]);
            *i += 1;
        }
        if *i >= chars.len() && digits.is_empty() {
            return Err(xml.bad_xml("The text of the coordinates ends unexpectedly."));
        }
        digits
            .parse::<i32>()
            .map_err(|_| xml.bad_xml(&format!("Bad number in the text of the coordinates: '{digits}'")))
    }

    /// Skips white space (`ScanWhiteSpace`).
    fn scan_white_space(chars: &[char], i: &mut usize) {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1;
        }
    }
}

/// A size (`OpenMapperSize`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpenMapperSize {
    /// `width`.
    pub width: i32,
    /// `height`.
    pub height: i32,
}

impl OpenMapperSize {
    /// Reads a `size` element and skips it (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperSize> {
        xml.check_element("size")?;
        let size = OpenMapperSize { width: xml.get_attribute_int("width")?, height: xml.get_attribute_int("height")? };
        xml.skip()?;
        Ok(size)
    }
}

/// An object (`OpenMapperObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct OpenMapperObject {
    /// `type`, -1 when unknown (a signed byte in C#).
    pub object_type: i8,
    /// `h_align`.
    pub h_align: i8,
    /// `v_align`.
    pub v_align: i8,
    /// `symbol`: the id of the symbol, -1 for none.
    pub symbol: i32,
    /// The `coords`, `None` when the element is missing.
    pub coord_list: Option<OpenMapperCoordList>,
    /// `rotation`, in radians.
    pub rotation: f32,
    /// The `coord` of the `pattern` (the rotation center of an area).
    pub rotation_coord: OpenMapperCoord,
    /// The content of `text`, `None` when the element is missing.
    pub text: Option<String>,
    /// The `size`, `None` when the element is missing.
    pub size: Option<OpenMapperSize>,
}

impl OpenMapperObject {
    /// Reads an `object` element (`ReadFromXml`).
    pub fn read_from_xml(xml: &mut XmlInput) -> XmlResult<OpenMapperObject> {
        let mut obj = OpenMapperObject {
            object_type: xml.get_attribute_int("type")? as i8,
            h_align: 0,
            v_align: 0,
            symbol: xml.get_attribute_int_or("symbol", -1)?,
            coord_list: None,
            rotation: xml.get_attribute_float_or("rotation", 0.0)?,
            rotation_coord: OpenMapperCoord::default(),
            text: None,
            size: None,
        };
        obj.h_align = xml.get_attribute_int_or("h_align", 0)? as i8;
        obj.v_align = xml.get_attribute_int_or("v_align", 0)? as i8;

        let mut first = true;
        while xml.find_sub_element(first, &["coords", "pattern", "text", "size"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "coords" => obj.coord_list = Some(OpenMapperCoordList::read_from_xml(xml)?),
                "pattern" => {
                    obj.rotation = xml.get_attribute_float("rotation")?;
                    xml.find_sub_element(true, &["coord"])?;
                    obj.rotation_coord = OpenMapperCoord::read_from_xml(xml)?;
                    xml.read_past_end_element()?;
                }
                "text" => obj.text = Some(content_string(xml)?),
                "size" => obj.size = Some(OpenMapperSize::read_from_xml(xml)?),
                _ => {}
            }
            first = false;
        }
        Ok(obj)
    }
}

// ---- The XML writing (`WriteToXml` and `WriteStartElementToXml`, batch 12b) ----

impl OpenMapperColor {
    /// Writes the `color` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("color");
        w.attribute_i32("priority", self.priority);
        w.attribute("name", &self.name);
        w.attribute_f32("c", self.c);
        w.attribute_f32("m", self.m);
        w.attribute_f32("y", self.y);
        w.attribute_f32("k", self.k);
        w.attribute_f32("opacity", self.opacity);

        if self.knockout {
            w.start_element("spotcolors");
            w.attribute_bool("knockout", self.knockout);
            w.full_end_element();
        }

        w.start_element("cmyk");
        w.attribute("method", "custom");
        w.end_element();

        w.start_element("rgb");
        w.attribute("method", "cmyk");
        w.end_element();

        w.full_end_element();
    }
}

impl OpenMapperTemplate {
    /// Writes the `template` element with its active transformation (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("template");
        w.attribute_bool("open", self.open);
        w.attribute("name", &self.name);
        w.attribute("path", &self.path);
        w.attribute("relpath", &self.rel_path);

        w.start_element("transformations");
        w.start_element("transformation");
        w.attribute("role", "active");
        w.attribute_i32("x", self.x);
        w.attribute_i32("y", self.y);
        w.attribute_f64("scale_x", self.scale_x);
        w.attribute_f64("scale_y", self.scale_y);
        w.attribute_f64("rotation", self.rotation);

        w.end_element(); // </transformation>
        w.end_element(); // </transformations>
        w.end_element(); // </template>
    }
}

impl OpenMapperView {
    /// Writes the `view` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("view");

        w.start_element("grid");
        w.attribute("color", &self.grid_color);
        w.attribute_i32("display", self.grid_display);
        w.attribute_i32("alignment", self.grid_alignment);
        w.attribute_f64("additional_rotation", self.grid_additional_rotation);
        w.attribute_i32("unit", self.grid_unit);
        w.attribute_f64("h_spacing", self.grid_h_spacing);
        w.attribute_f64("v_spacing", self.grid_v_spacing);
        w.attribute_f64("h_offset", self.grid_h_offset);
        w.attribute_f64("v_offset", self.grid_v_offset);
        w.attribute_bool("snapping_enabled", self.grid_snapping_enabled);
        w.end_element(); // </grid>

        w.start_element("map_view");
        w.attribute_f64("zoom", self.map_zoom);
        w.attribute_f64("rotation", self.map_rotation);
        w.attribute_i32("position_x", self.map_x_position);
        w.attribute_i32("position_y", self.map_y_position);
        w.attribute_bool("grid", self.map_grid_visible);
        w.attribute_bool("overprinting_simulation_enabled", self.map_overprint_simulation);

        w.start_element("map");
        w.attribute_f32("opacity", self.map_opacity);
        w.attribute_bool("visible", self.map_visible);
        w.end_element(); // </map>

        let visibilities = self.template_visibilities.as_deref().unwrap_or(&[]);
        w.start_element("templates");
        w.attribute_i32("count", visibilities.len() as i32);
        for v in visibilities {
            w.start_element("ref");
            w.attribute_i32("template", v.template_ref);
            w.attribute_f32("opacity", v.template_opacity);
            w.attribute_bool("visible", v.template_visible);
            w.end_element(); // </ref>
        }
        w.end_element(); // </templates>

        w.end_element(); // </map_view>
        w.end_element(); // </view>
    }
}

impl OpenMapperPrint {
    /// Writes the `print` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("print");

        w.attribute_f32("scale", self.scale);
        w.attribute_f32("resolution", self.resolution);
        if self.show_templates {
            w.attribute_bool("templates_visible", self.show_templates);
        }
        if self.show_grid {
            w.attribute_bool("grid_visible", self.show_grid);
        }
        w.attribute("mode", &self.mode);
        if !self.color_mode.is_empty() {
            w.attribute("color_mode", &self.color_mode);
        }

        w.start_element("page_format");
        w.attribute("paper_size", &self.paper_size);
        w.attribute("orientation", if self.orientation_landscape { "landscape" } else { "portrait" });
        w.attribute_f32("h_overlap", self.h_overlap);
        w.attribute_f32("v_overlap", self.v_overlap);

        w.start_element("dimensions");
        w.attribute_f32("width", self.dimension_width);
        w.attribute_f32("height", self.dimension_height);
        w.end_element(); // </dimensions>

        w.start_element("page_rect");
        w.attribute_f32("left", self.page_rect_left);
        w.attribute_f32("top", self.page_rect_top);
        w.attribute_f32("width", self.page_rect_width);
        w.attribute_f32("height", self.page_rect_height);
        w.end_element(); // </page_rect>

        w.end_element(); // </page_format>

        w.start_element("print_area");
        w.attribute_f32("left", self.print_area_left);
        w.attribute_f32("top", self.print_area_top);
        w.attribute_f32("width", self.print_area_width);
        w.attribute_f32("height", self.print_area_height);
        w.end_element(); // </print_area>

        w.end_element(); // </print>
    }
}

impl OpenMapperGeoreferencing {
    /// Writes the `georeferencing` element (`WriteToXml`); the `geographic_crs` is not written, as in C#.
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("georeferencing");

        w.attribute_f64("scale", self.scale);
        w.attribute_f64("grid_scale_factor", self.grid_scale);
        w.attribute_f64("declination", self.declination);
        w.attribute_f64("grivation", self.grivation);

        w.start_element("ref_point");
        w.attribute_f64("x", self.paper_ref_x);
        w.attribute_f64("y", self.paper_ref_y);
        w.end_element(); // </ref_point>

        w.start_element("projected_crs");
        w.attribute(
            "id",
            match self.grid_ref_system {
                ReferenceSystem::Local => "Local",
                ReferenceSystem::Utm => "UTM",
                ReferenceSystem::GaussKrueger => "Gauss-Krueger, datum: Potsdam",
                ReferenceSystem::Epsg => "EPSG",
                ReferenceSystem::Proj4 => "PROJ.4",
            },
        );

        if !self.grid_ref_spec_language.trim().is_empty() {
            w.start_element("spec");
            w.attribute("language", &self.grid_ref_spec_language);
            w.string(&self.grid_ref_spec);
            w.end_element(); // </spec>
        }

        if !self.grid_ref_parameter.trim().is_empty() {
            w.element_string("parameter", &self.grid_ref_parameter);
        }

        w.start_element("ref_point");
        w.attribute_f64("x", self.grid_ref_x);
        w.attribute_f64("y", self.grid_ref_y);
        w.end_element(); // </ref_point>
        w.end_element(); // </projected_crs>

        w.end_element(); // </georeferencing>
    }
}

impl OpenMapperPointSymbol {
    /// Starts the `point_symbol` element and writes its attributes; the element stays open
    /// (`WriteStartElementToXml`).
    pub fn write_start_element_to_xml(&self, w: &mut XmlWriter, _version: i32) {
        w.start_element("point_symbol");
        if self.is_rotatable {
            w.attribute_bool("rotatable", self.is_rotatable);
        }
        w.attribute_i32("inner_radius", self.inner_radius);
        w.attribute_i32("inner_color", self.inner_color);
        w.attribute_i32("outer_width", self.outer_width);
        w.attribute_i32("outer_color", self.outer_color);
    }
}

impl OpenMapperLineSymbol {
    /// Starts the `line_symbol` element and writes its attributes; the element stays open
    /// (`WriteStartElementToXml`). The attributes new in version 8 are written only for version 8 and later.
    pub fn write_start_element_to_xml(&self, w: &mut XmlWriter, version: i32) {
        w.start_element("line_symbol");
        w.attribute_i32("color", self.color);
        w.attribute_i32("line_width", self.line_width);
        w.attribute_i32("minimum_length", self.minimum_length);
        w.attribute_i32("join_style", self.join_style);
        w.attribute_i32("cap_style", self.cap_style);
        w.attribute_i32("pointed_cap_length", self.pointed_cap_length);
        if version >= 8 {
            w.attribute_i32("start_offset", self.start_offset);
            w.attribute_i32("end_offset", self.end_offset);
        }
        w.attribute_bool("dashed", self.dashed);
        w.attribute_i32("segment_length", self.segment_length);
        w.attribute_i32("end_length", self.end_length);
        w.attribute_bool("show_at_least_one_symbol", self.show_at_least_one_symbol);
        w.attribute_i32("minimum_mid_symbol_count", self.min_mid_symbol_count);
        w.attribute_i32("minimum_mid_symbol_count_when_closed", self.min_mid_symbol_count_when_closed);
        w.attribute_i32("dash_length", self.dash_length);
        w.attribute_i32("break_length", self.break_length);
        w.attribute_i32("dashes_in_group", self.dashes_in_group);
        w.attribute_i32("in_group_break_length", self.in_group_break_length);
        w.attribute_bool("half_outer_dashes", self.half_outer_dashes);
        w.attribute_i32("mid_symbols_per_spot", self.mid_symbols_per_spot);
        w.attribute_i32("mid_symbol_distance", self.mid_symbol_distance);
        if version >= 8 {
            w.attribute_i32("mid_symbol_placement", self.mid_symbol_placement);
        }
        w.attribute_bool("suppress_dash_symbol_at_ends", self.suppress_dash_symbol_at_ends);
        if !self.scale_dash_symbol {
            w.attribute_bool("scale_dash_symbol", self.scale_dash_symbol);
        }
    }
}

impl OpenMapperAreaSymbol {
    /// Starts the `area_symbol` element and writes its attribute; the element stays open
    /// (`WriteStartElementToXml`).
    pub fn write_start_element_to_xml(&self, w: &mut XmlWriter, _version: i32) {
        w.start_element("area_symbol");
        w.attribute_i32("inner_color", self.inner_color);
    }
}

impl OpenMapperSymbol {
    /// Starts the element of the symbol and writes its attributes; the element stays open
    /// (`WriteStartElementToXml`).
    pub fn write_start_element_to_xml(&self, w: &mut XmlWriter, version: i32) {
        match self {
            OpenMapperSymbol::Point(s) => s.write_start_element_to_xml(w, version),
            OpenMapperSymbol::Line(s) => s.write_start_element_to_xml(w, version),
            OpenMapperSymbol::Area(s) => s.write_start_element_to_xml(w, version),
        }
    }
}

impl OpenMapperTextSymbol {
    /// Writes the `text_symbol` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter, _version: i32) {
        w.start_element("text_symbol");
        w.attribute("icon_text", "A");

        w.start_element("font");
        w.attribute("family", &self.font_family);
        w.attribute_i32("size", self.font_size);
        if self.font_bold {
            w.attribute_bool("bold", self.font_bold);
        }
        if self.font_italic {
            w.attribute_bool("italic", self.font_italic);
        }
        if self.font_underline {
            w.attribute_bool("underline", self.font_underline);
        }
        w.end_element(); // </font>

        w.start_element("text");
        w.attribute_i32("color", self.color);
        w.attribute_f32("line_spacing", self.line_spacing);
        w.attribute_i32("paragraph_spacing", self.para_spacing);
        w.attribute_f32("character_spacing", self.char_spacing);
        if self.kerning {
            w.attribute_bool("kerning", self.kerning);
        }
        w.end_element(); // </text>

        if self.framing {
            w.start_element("framing");
            w.attribute_i32("color", self.framing_color);
            w.attribute_i32("mode", self.framing_mode);
            w.attribute_i32("line_half_width", self.framing_line_half_width);
            w.attribute_i32("shadow_x_offset", self.shadow_x_offset);
            w.attribute_i32("shadow_y_offset", self.shadow_y_offset);
            w.end_element(); // </framing>
        }

        if self.line_below {
            w.start_element("line_below");
            w.attribute_i32("color", self.line_below_color);
            w.attribute_i32("width", self.line_below_width);
            w.attribute_i32("distance", self.line_below_distance);
            w.end_element(); // </line_below>
        }

        if let Some(tabs) = self.tab_stops.as_deref().filter(|t| !t.is_empty()) {
            w.start_element("tabs");
            for tab in tabs {
                w.element_string("tab", &tab.to_string());
            }
            w.end_element(); // </tabs>
        }

        w.end_element(); // </text_symbol>
    }
}

impl OpenMapperBorder {
    /// Writes the `border` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("border");
        w.attribute_i32("color", self.color);
        w.attribute_i32("width", self.width);
        w.attribute_i32("shift", self.shift);
        if self.dashed {
            w.attribute_bool("dashed", self.dashed);
            w.attribute_i32("dash_length", self.dash_length);
            w.attribute_i32("break_length", self.break_length);
        }
        w.end_element(); // </border>
    }
}

impl OpenMapperPattern {
    /// Starts the `pattern` element and writes its attributes; the element stays open
    /// (`WriteStartElementToXml`).
    pub fn write_start_element_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("pattern");

        w.attribute_i32("type", self.pattern_type);
        w.attribute_f32("angle", self.angle);
        if self.rotatable {
            w.attribute_bool("rotatable", self.rotatable);
        }
        w.attribute_i32("line_spacing", self.line_spacing);
        w.attribute_i32("line_offset", self.line_offset);
        w.attribute_i32("offset_along_line", self.offset_along_line);

        if self.pattern_type == 1 {
            w.attribute_i32("color", self.color);
            w.attribute_i32("line_width", self.line_width);
        } else {
            w.attribute_i32("point_distance", self.point_distance);
            if self.no_clipping != 0 {
                w.attribute_i32("no_clipping", self.no_clipping);
            }
        }
    }
}

impl OpenMapperCoord {
    /// Writes the `coord` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("coord");
        w.attribute_i32("x", self.x);
        w.attribute_i32("y", self.y);
        if self.flags != 0 {
            w.attribute_i32("flags", self.flags);
        }
        w.end_element(); // </coord>
    }
}

impl OpenMapperCoordList {
    /// A list of coordinates (`new OpenMapperCoordList(coords)`).
    pub fn new(coords: Vec<OpenMapperCoord>) -> OpenMapperCoordList {
        OpenMapperCoordList { coords }
    }

    /// Writes the `coords` element, as text (`x y flags;` items, `.omap`) or as `coord` elements (`.xmap`)
    /// (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter, text_form: bool) {
        w.start_element("coords");
        w.attribute_i32("count", self.coords.len() as i32);

        if text_form {
            let mut text = String::new();
            for coord in &self.coords {
                text.push_str(&coord.x.to_string());
                text.push(' ');
                text.push_str(&coord.y.to_string());
                if coord.flags != 0 {
                    text.push(' ');
                    text.push_str(&coord.flags.to_string());
                }
                text.push(';');
            }
            w.string(&text);
        } else {
            for coord in &self.coords {
                coord.write_to_xml(w);
            }
        }

        w.end_element(); // </coords>
    }
}

impl OpenMapperSize {
    /// A size (`new OpenMapperSize(width, height)`).
    pub fn new(width: i32, height: i32) -> OpenMapperSize {
        OpenMapperSize { width, height }
    }

    /// Writes the `size` element (`WriteToXml`).
    pub fn write_to_xml(&self, w: &mut XmlWriter) {
        w.start_element("size");
        w.attribute_i32("width", self.width);
        w.attribute_i32("height", self.height);
        w.end_element(); // </size>
    }
}
