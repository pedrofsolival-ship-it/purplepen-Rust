//! `Event` of `EventDB.cs`: the description of the entire event (title, map, standards, print area of the all
//! controls view, numbering, punch card format, course appearance, custom symbol text, terrain settings).

use super::course_appearance::{CourseAppearance, ItemScaling, MapType, PurpleColorBlend};
use super::kinds::DescriptionKind;
use super::map_crop::MapCrop;
use super::print_area::PrintArea;
use super::punch::PunchcardFormat;
use super::util as event_db_util;
use super::validate::ValidateInfo;
use crate::appearance::punchcard_appearance;
use crate::core_map_util::{self, MapProbe};
use crate::errors::ApplicationException;
use crate::object_store::{Id, StorableObject};
use crate::symbol_text::SymbolText;
use crate::util;
use crate::xml_input::{XmlInput, XmlInputError, XmlNodeType};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::dictionary::Dictionary;
use pp_dotnet::error::DotNetError;
use pp_dotnet::xml_convert;
use std::path::Path;

/// Describes the entire event (`Event`). Only one of these should ever be in the event database at a time; if
/// none is, a default one is returned. `Event::default()` is `new Event()`.
#[derive(Debug, Clone)]
pub struct Event {
    /// Title of the event; shows in the title line (`title`).
    pub title: String,
    /// Notes (`notes`).
    pub notes: Option<String>,
    /// Type of the map (`mapType`).
    pub map_type: MapType,
    /// Full file name of the map, made relative on save (`mapFileName`).
    pub map_file_name: Option<String>,
    /// Scale of the map; 15000 means 1:15000 (`mapScale`).
    pub map_scale: f32,
    /// Dots per inch of a bitmap map (`mapDpi`).
    pub map_dpi: f32,
    /// Scale to print all controls at (`allControlsPrintScale`).
    pub all_controls_print_scale: f32,
    /// Description kind for all controls (`allControlsDescKind`).
    pub all_controls_desc_kind: DescriptionKind,
    /// Print area for all controls (`printArea`).
    pub print_area: PrintArea,
    /// True between [`StorableObject::read_attributes_and_content`] and
    /// [`Event::set_default_print_area_if_missing`] when the file had no `print-area` element (the C#
    /// `printArea == null` during `ReadAttributesAndContent`). Not part of the equality.
    pub print_area_missing: bool,
    /// The crop of the map for all controls and for the courses without a crop of their own (not in the C#).
    pub map_crop: Option<MapCrop>,
    /// Initial control code to use; the default is 31 (`firstControlCode`).
    pub first_control_code: i32,
    /// Disallow codes that can be read upside down, such as 161 (`disallowInvertibleCodes`).
    pub disallow_invertible_codes: bool,
    /// If true, do not warn about missing fonts in the map (`ignoreMissingFonts`).
    pub ignore_missing_fonts: bool,
    /// Format of punch cards (`punchcardFormat`).
    pub punchcard_format: PunchcardFormat,
    /// Appearance of courses (`courseAppearance`).
    pub course_appearance: CourseAppearance,
    /// For a backward compatibility bug; used only by the circle gap fix of the load
    /// (`itemScalingAppliedToCircleGaps`).
    pub item_scaling_applied_to_circle_gaps: bool,
    /// Language id for descriptions (`descriptionLangId`).
    pub description_lang_id: String,
    /// Description standard, either `2004` or `2018` (`descriptionStandard`).
    pub description_standard: String,
    /// Maps symbol ids to the list of custom symbol texts (`customSymbolText`).
    pub custom_symbol_text: Dictionary<String, Vec<SymbolText>>,
    /// Maps symbol ids to whether to display the key for this custom symbol (`customSymbolKey`).
    pub custom_symbol_key: Dictionary<String, bool>,
    /// The Livelox identifier of this event if it has been posted to Livelox (`liveloxImportableEventId`).
    pub livelox_importable_event_id: Option<String>,
    /// Contour interval of the map in metres, chosen by the user; 0 if not set (`contourInterval`).
    ///
    /// This field, `index_contour_every` and `terrain_roles` are the settings of the terrain model, which is no
    /// longer part of this program: they are only read and written back, so that saving an event keeps them.
    pub contour_interval: f32,
    /// Every n-th contour of the map is an index contour (`indexContourEvery`).
    pub index_contour_every: i32,
    /// Roles of the map symbols in the terrain model, as `id=Role;id=Role`; `None` to use the roles proposed
    /// from the map (`terrainRoles`).
    pub terrain_roles: Option<String>,
}

impl Default for Event {
    /// The field initializers and the constructor of the C# class (`new Event()`).
    fn default() -> Self {
        Event {
            title: String::new(),
            notes: None,
            map_type: MapType::None,
            map_file_name: None,
            map_scale: 0.0,
            map_dpi: 0.0,
            all_controls_print_scale: 0.0,
            all_controls_desc_kind: DescriptionKind::Symbols,
            print_area: PrintArea::default_print_area(),
            print_area_missing: false,
            map_crop: None,
            first_control_code: 0,
            disallow_invertible_codes: false,
            ignore_missing_fonts: false,
            punchcard_format: PunchcardFormat::default(),
            course_appearance: CourseAppearance::default(),
            item_scaling_applied_to_circle_gaps: false,
            description_lang_id: "en".to_string(),
            description_standard: "2004".to_string(),
            custom_symbol_text: Dictionary::new(),
            custom_symbol_key: Dictionary::new(),
            livelox_importable_event_id: None,
            contour_interval: 0.0,
            index_contour_every: 5,
            terrain_roles: None,
        }
    }
}

/// Changes all directory separators `/` or `\` to the directory separator of the platform
/// (`FixDirectorySeparators`).
fn fix_directory_separators(path: &str) -> String {
    let separator = std::path::MAIN_SEPARATOR;
    path.chars().map(|c| if c == '/' || c == '\\' { separator } else { c }).collect()
}

/// `string.Equals(a, b, StringComparison.OrdinalIgnoreCase)` for strings that may be null.
fn equals_ordinal_ignore_case(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.chars().flat_map(char::to_uppercase).eq(b.chars().flat_map(char::to_uppercase)),
        _ => false,
    }
}

impl Event {
    /// Checks that the event is consistent (`Validate`).
    pub fn validate(&self, id: Id<Event>, _validate_info: &ValidateInfo) -> Result<(), ApplicationException> {
        let fail = |what: &str| Err(ApplicationException::new(format!("Event '{id}' {what}")));
        if self.map_type == MapType::Bitmap && self.map_dpi <= 0.0 {
            return fail("has bad dpi");
        }
        // The comparisons are written as in C#, so that a NaN scale passes as it does there.
        if self.map_scale <= 0.0 {
            return fail("has bad map scale");
        }
        if self.all_controls_print_scale <= 0.0 {
            return fail("has bad allControlsPrintScale");
        }
        if self.description_lang_id.is_empty() {
            return fail("has bad description language");
        }
        if self.custom_symbol_key.len() != self.custom_symbol_text.len()
            || self.custom_symbol_text.keys().any(|key| !self.custom_symbol_key.contains_key(key))
        {
            return fail("has inconsistent custom symbols");
        }
        if self.description_standard != "2004" && self.description_standard != "2018" {
            return fail("has bad description standard");
        }
        Ok(())
    }

    /// Sets the default print area when the file had no `print-area` element (the end of the C#
    /// `ReadAttributesAndContent`, which calls `CoreMapUtil.GetDefaultPrintArea`). `EventDB::load` calls this
    /// right after reading the event, with the culture and the map probe that the C# takes from the thread and
    /// from the map file.
    pub fn set_default_print_area_if_missing(
        &mut self,
        culture_name: &str,
        map_probe: &dyn MapProbe,
    ) -> Result<(), DotNetError> {
        if self.print_area_missing {
            let scale_ratio = if self.map_scale > 0.0 && self.all_controls_print_scale > 0.0 {
                self.all_controls_print_scale / self.map_scale
            } else {
                1.0
            };
            self.print_area = core_map_util::get_default_print_area(
                self.map_file_name.as_deref(),
                scale_ratio,
                culture_name,
                map_probe,
            )?;
            self.print_area_missing = false;
        }
        Ok(())
    }

    /// Reads the `map` element.
    fn read_map(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.map_scale = xmlinput.get_attribute_float("scale")?;
        let kind_string = xmlinput.get_attribute_string("kind")?;
        self.map_type = match kind_string.as_str() {
            "none" => MapType::None,
            "OCAD" => MapType::OCAD,
            "bitmap" => MapType::Bitmap,
            "PDF" => MapType::PDF,
            _ => return Err(xmlinput.bad_xml(&format!("Invalid map kind '{kind_string}'"))),
        };
        self.map_dpi = if self.map_type == MapType::Bitmap { xmlinput.get_attribute_float("dpi")? } else { 0.0 };
        if self.map_type == MapType::OCAD {
            self.ignore_missing_fonts = xmlinput.get_attribute_bool_or("ignore-missing-fonts", false)?;
        }
        if self.map_type != MapType::None {
            let absolute_path =
                xmlinput.get_attribute_string("absolute-path").ok().map(|p| fix_directory_separators(&p));
            let relative = fix_directory_separators(&xmlinput.get_content_string()?);
            // The file name is relative to the XML file.
            let directory = Path::new(xmlinput.file_name()).parent().unwrap_or_else(|| Path::new(""));
            let mut map_file_name = util::get_full_path(&directory.join(relative).to_string_lossy());
            // Fall back to the absolute path if the relative path does not exist.
            if !Path::new(&map_file_name).is_file()
                && let Some(absolute) = absolute_path
                && Path::new(&absolute).is_file()
            {
                map_file_name = absolute;
            }
            self.map_file_name = Some(map_file_name);
        } else {
            self.map_file_name = None;
            xmlinput.skip()?;
        }
        Ok(())
    }

    /// Reads the `course-appearance` element.
    fn read_course_appearance(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let appearance = &mut self.course_appearance;
        appearance.control_circle_size = xmlinput.get_attribute_float_or("control-circle-size-ratio", 1.0)?;
        appearance.line_width = xmlinput.get_attribute_float_or("line-width-ratio", 1.0)?;
        appearance.center_dot_diameter = xmlinput.get_attribute_float_or("center-dot-diameter", 0.0)?;
        appearance.number_height = xmlinput.get_attribute_float_or("number-size-ratio", 1.0)?;
        let scaling = xmlinput.get_attribute_string_or("scale-sizes", "None");
        appearance.item_scaling = ItemScaling::parse(&scaling).ok_or_else(|| {
            XmlInputError::from(DotNetError::Argument(format!("Requested value '{scaling}' was not found.")))
        })?;
        self.item_scaling_applied_to_circle_gaps = xmlinput.get_attribute_bool_or("scale-sizes-circle-gaps", false)?;
        appearance.number_bold = xmlinput.get_attribute_bool_or("number-bold", false)?;
        appearance.number_roboto = xmlinput.get_attribute_string_or("number-font", "Roboto") == "Roboto";
        appearance.number_outline_width = xmlinput.get_attribute_float_or("number-outline-width", 0.0)?;
        appearance.auto_leg_gap_size = xmlinput.get_attribute_float_or("auto-leg-gap-size", 3.5)?;

        let blend_purple_text = xmlinput.get_attribute_string_or("blend-purple", "false");
        let blend_purple_style = xmlinput.get_attribute_string_or("blend-style", "blend");
        if blend_purple_text == "false" {
            appearance.purple_color_blend = PurpleColorBlend::None;
        } else if blend_purple_text == "true" {
            appearance.purple_color_blend = PurpleColorBlend::Blend;
            if blend_purple_style == "layer" {
                appearance.purple_color_blend = PurpleColorBlend::UpperLowerPurple;
                appearance.map_layer_for_lower_purple = xmlinput.get_attribute_int_or("lower-purple-layer", 0)?;
            }
        }

        appearance.purple_c = xmlinput.get_attribute_float_or("purple-cyan", -1.0)?;
        appearance.purple_m = xmlinput.get_attribute_float_or("purple-magenta", -1.0)?;
        appearance.purple_y = xmlinput.get_attribute_float_or("purple-yellow", -1.0)?;
        appearance.purple_k = xmlinput.get_attribute_float_or("purple-black", -1.0)?;
        if appearance.purple_c < 0.0
            || appearance.purple_m < 0.0
            || appearance.purple_y < 0.0
            || appearance.purple_k < 0.0
        {
            appearance.use_default_purple = true;
            appearance.purple_c = 1.0;
            appearance.purple_m = 1.0;
            appearance.purple_y = 1.0;
            appearance.purple_k = 1.0;
        } else {
            appearance.use_default_purple = false;
        }
        xmlinput.skip()
    }

    /// Reads a `custom-symbol-text` element, in the old style (text only) or the new style (`text` elements).
    fn read_custom_symbol_text(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        let iof_2004_id = xmlinput.get_attribute_string("iof-2004-ref")?;
        let key = xmlinput.get_attribute_bool_or("show-key", false)?;
        self.custom_symbol_key.insert(iof_2004_id.clone(), key);

        xmlinput.read()?;
        xmlinput.move_to_content()?;

        let mut texts = Vec::new();
        if xmlinput.node_type() == XmlNodeType::Text {
            // The old-style custom symbol text.
            let mut custom_text = xmlinput.read_string()?;
            if iof_2004_id.starts_with("8.") {
                // The old style for modifiers did not have the fill-in placeholder.
                custom_text.push_str(" {0}");
            }
            texts.push(SymbolText { lang: "en".to_string(), text: custom_text, ..SymbolText::default() });
        } else {
            // The new-style custom symbol text.
            while xmlinput.node_type() == XmlNodeType::Element && xmlinput.name() == "text" {
                let mut text = SymbolText::default();
                text.read_xml(xmlinput)?;
                texts.push(text);
                xmlinput.skip()?;
            }
        }
        self.custom_symbol_text.insert(iof_2004_id, texts);
        xmlinput.skip()
    }
}

impl PartialEq for Event {
    /// Equality of events (`Event.Equals`): the map file name compares without regard to case, the dpi only
    /// counts for bitmap maps, and `item_scaling_applied_to_circle_gaps` does not count.
    fn eq(&self, other: &Self) -> bool {
        other.title == self.title
            && other.notes == self.notes
            && other.map_type == self.map_type
            && other.map_scale == self.map_scale
            && (self.map_type != MapType::Bitmap || other.map_dpi == self.map_dpi)
            && other.all_controls_print_scale == self.all_controls_print_scale
            && other.all_controls_desc_kind == self.all_controls_desc_kind
            && equals_ordinal_ignore_case(other.map_file_name.as_deref(), self.map_file_name.as_deref())
            && self.first_control_code == other.first_control_code
            && self.disallow_invertible_codes == other.disallow_invertible_codes
            && self.ignore_missing_fonts == other.ignore_missing_fonts
            && self.punchcard_format == other.punchcard_format
            && self.course_appearance == other.course_appearance
            && self.print_area == other.print_area
            && self.map_crop == other.map_crop
            && other.description_lang_id == self.description_lang_id
            && other.description_standard == self.description_standard
            && other.livelox_importable_event_id == self.livelox_importable_event_id
            && other.contour_interval == self.contour_interval
            && other.index_contour_every == self.index_contour_every
            && other.terrain_roles == self.terrain_roles
            && self.custom_symbol_text.len() == other.custom_symbol_text.len()
            && self.custom_symbol_text.iter().all(|(id, texts)| other.custom_symbol_text.get(id) == Some(texts))
            && self.custom_symbol_key.len() == other.custom_symbol_key.len()
            && self.custom_symbol_key.iter().all(|(id, key)| other.custom_symbol_key.get(id) == Some(key))
    }
}

impl StorableObject for Event {
    /// The element name, `event` (`ElementName`).
    fn element_name(&self) -> &str {
        "event"
    }

    /// Reads the sub-elements of the `event` element (`ReadAttributesAndContent`). When there is no
    /// `print-area` element, `print_area_missing` is left true and the caller must call
    /// [`Event::set_default_print_area_if_missing`] (in C# this is the end of the same method; it needs the
    /// culture and the map file).
    fn read_attributes_and_content(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.first_control_code = 31;
        self.disallow_invertible_codes = true;
        // The default for existing events is no blending; blending for new events.
        self.course_appearance.purple_color_blend = PurpleColorBlend::None;
        self.print_area_missing = true;

        const NAMES: [&str; 15] = [
            "standards",
            "title",
            "notes",
            "map",
            "all-controls",
            "numbering",
            "punch-card",
            "course-appearance",
            "print-area",
            "map-crop",
            "descriptions",
            "ocad",
            "custom-symbol-text",
            "livelox",
            "terrain",
        ];
        let mut first = true;
        while xmlinput.find_sub_element(first, &NAMES)? {
            let name = xmlinput.name().to_string();
            match name.as_str() {
                "standards" => {
                    self.course_appearance.map_standard = xmlinput.get_attribute_string_or("map", "2000");
                    self.description_standard = xmlinput.get_attribute_string_or("description", "2004");
                    xmlinput.skip()?;
                }
                "title" => self.title = xmlinput.get_content_string()?,
                "notes" => self.notes = Some(xmlinput.get_content_string()?),
                "map" => self.read_map(xmlinput)?,
                "all-controls" => {
                    self.all_controls_print_scale = xmlinput.get_attribute_float_or("print-scale", 0.0)?;
                    self.all_controls_desc_kind = event_db_util::read_description_kind_attribute(xmlinput)?;
                    xmlinput.skip()?;
                }
                "numbering" => {
                    self.first_control_code = xmlinput.get_attribute_int_or("start", 31)?;
                    self.disallow_invertible_codes = xmlinput.get_attribute_bool_or("disallow-invertible", true)?;
                    xmlinput.skip()?;
                }
                "punch-card" => {
                    use punchcard_appearance as pa;
                    self.punchcard_format.boxes_down = xmlinput.get_attribute_int_or("rows", pa::DEFAULT_BOXES_DOWN)?;
                    self.punchcard_format.boxes_across =
                        xmlinput.get_attribute_int_or("columns", pa::DEFAULT_BOXES_ACROSS)?;
                    self.punchcard_format.left_to_right =
                        xmlinput.get_attribute_bool_or("left-to-right", pa::DEFAULT_LEFT_TO_RIGHT)?;
                    self.punchcard_format.top_to_bottom =
                        xmlinput.get_attribute_bool_or("top-to-bottom", pa::DEFAULT_TOP_TO_BOTTOM)?;
                    xmlinput.skip()?;
                }
                "course-appearance" => self.read_course_appearance(xmlinput)?,
                "print-area" => {
                    let mut print_area = PrintArea::default();
                    print_area.read_attributes_and_content(xmlinput)?;
                    self.print_area = print_area;
                    self.print_area_missing = false;
                }
                "map-crop" => self.map_crop = MapCrop::read_xml(xmlinput)?,
                "descriptions" => {
                    self.description_lang_id = xmlinput.get_attribute_string("lang")?;
                    let description_color = xmlinput.get_attribute_string_or("color", "black");
                    self.course_appearance.descriptions_purple = description_color.eq_ignore_ascii_case("purple");
                    xmlinput.skip()?;
                }
                "terrain" => {
                    self.contour_interval = xmlinput.get_attribute_float_or("contour-interval", 0.0)?;
                    self.index_contour_every = xmlinput.get_attribute_int_or("index-every", 5)?;
                    self.terrain_roles = xmlinput.get_attribute_string("roles").ok();
                    xmlinput.skip()?;
                }
                "ocad" => {
                    self.course_appearance.use_ocad_overprint =
                        xmlinput.get_attribute_bool_or("overprint-colors", false)?;
                    xmlinput.skip()?;
                }
                "custom-symbol-text" => self.read_custom_symbol_text(xmlinput)?,
                "livelox" => {
                    self.livelox_importable_event_id = Some(xmlinput.get_attribute_string("importable-event-id")?);
                    xmlinput.skip()?;
                }
                _ => {}
            }
            first = false;
        }

        if self.all_controls_print_scale == 0.0 {
            self.all_controls_print_scale = self.map_scale;
        }
        Ok(())
    }

    /// Writes the sub-elements of the `event` element (`WriteAttributesAndContent`).
    fn write_attributes_and_content(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        let bool_text = xml_convert::to_string_bool;
        let float_text = xml_convert::to_string_f32;
        let int_text = xml_convert::to_string_i32;
        let appearance = &self.course_appearance;

        xmloutput.write_element_string("title", &self.title)?;
        if let Some(notes) = &self.notes {
            xmloutput.write_element_string("notes", notes)?;
        }

        xmloutput.write_start_element("map")?;
        let kind = match self.map_type {
            MapType::None => "none",
            MapType::OCAD => "OCAD",
            MapType::Bitmap => "bitmap",
            MapType::PDF => "PDF",
        };
        xmloutput.write_attribute_string("kind", kind)?;
        xmloutput.write_attribute_string("scale", &float_text(self.map_scale))?;
        if self.map_type == MapType::Bitmap {
            xmloutput.write_attribute_string("dpi", &float_text(self.map_dpi))?;
        }
        if self.map_type == MapType::OCAD {
            xmloutput.write_attribute_string("ignore-missing-fonts", &bool_text(self.ignore_missing_fonts))?;
        }
        if self.map_type != MapType::None {
            let map_file_name = self.map_file_name.as_deref().ok_or_else(|| XmlWriterError {
                message: "The event has a map type but no map file name (ArgumentNullException)".to_string(),
            })?;
            xmloutput.write_attribute_string("absolute-path", &util::get_full_path(map_file_name))?;
            let relative = util::get_relative_file_name_for_writer(xmloutput, map_file_name);
            xmloutput.write_string(&relative)?;
        }
        xmloutput.write_end_element()?;

        xmloutput.write_start_element("standards")?;
        xmloutput.write_attribute_string("map", &appearance.map_standard)?;
        xmloutput.write_attribute_string("description", &self.description_standard)?;
        xmloutput.write_end_element()?;

        // Options for the all controls view.
        xmloutput.write_start_element("all-controls")?;
        xmloutput.write_attribute_string("print-scale", &float_text(self.all_controls_print_scale))?;
        event_db_util::write_description_kind_attribute(xmloutput, self.all_controls_desc_kind)?;
        xmloutput.write_end_element()?;

        self.print_area.write_attributes_and_content(xmloutput, -1)?;
        if let Some(crop) = &self.map_crop {
            crop.write_xml(xmloutput, -1)?;
        }

        xmloutput.write_start_element("numbering")?;
        xmloutput.write_attribute_string("start", &int_text(self.first_control_code))?;
        xmloutput.write_attribute_string("disallow-invertible", &bool_text(self.disallow_invertible_codes))?;
        xmloutput.write_end_element()?;

        xmloutput.write_start_element("punch-card")?;
        xmloutput.write_attribute_string("rows", &int_text(self.punchcard_format.boxes_down))?;
        xmloutput.write_attribute_string("columns", &int_text(self.punchcard_format.boxes_across))?;
        xmloutput.write_attribute_string("left-to-right", &bool_text(self.punchcard_format.left_to_right))?;
        xmloutput.write_attribute_string("top-to-bottom", &bool_text(self.punchcard_format.top_to_bottom))?;
        xmloutput.write_end_element()?;

        xmloutput.write_start_element("course-appearance")?;
        if appearance.control_circle_size != 1.0 {
            xmloutput
                .write_attribute_string("control-circle-size-ratio", &float_text(appearance.control_circle_size))?;
        }
        if appearance.line_width != 1.0 {
            xmloutput.write_attribute_string("line-width-ratio", &float_text(appearance.line_width))?;
        }
        if appearance.center_dot_diameter != 0.0 {
            xmloutput.write_attribute_string("center-dot-diameter", &float_text(appearance.center_dot_diameter))?;
        }
        if appearance.number_height != 1.0 {
            xmloutput.write_attribute_string("number-size-ratio", &float_text(appearance.number_height))?;
        }
        xmloutput.write_attribute_string("scale-sizes", appearance.item_scaling.name())?;
        // Marks that the circle gap scales have taken the item scaling into account.
        xmloutput.write_attribute_string("scale-sizes-circle-gaps", &bool_text(true))?;
        if appearance.number_bold {
            xmloutput.write_attribute_string("number-bold", &bool_text(appearance.number_bold))?;
        }
        xmloutput.write_attribute_string("number-font", if appearance.number_roboto { "Roboto" } else { "Arial" })?;
        if appearance.number_outline_width > 0.0 {
            xmloutput.write_attribute_string("number-outline-width", &float_text(appearance.number_outline_width))?;
        }
        xmloutput.write_attribute_string("auto-leg-gap-size", &float_text(appearance.auto_leg_gap_size))?;
        if !appearance.use_default_purple {
            xmloutput.write_attribute_string("purple-cyan", &float_text(appearance.purple_c))?;
            xmloutput.write_attribute_string("purple-magenta", &float_text(appearance.purple_m))?;
            xmloutput.write_attribute_string("purple-yellow", &float_text(appearance.purple_y))?;
            xmloutput.write_attribute_string("purple-black", &float_text(appearance.purple_k))?;
        }
        match appearance.purple_color_blend {
            PurpleColorBlend::None => xmloutput.write_attribute_string("blend-purple", "false")?,
            PurpleColorBlend::Blend => {
                xmloutput.write_attribute_string("blend-purple", "true")?;
                xmloutput.write_attribute_string("blend-style", "blend")?;
            }
            PurpleColorBlend::UpperLowerPurple => {
                xmloutput.write_attribute_string("blend-purple", "true")?;
                xmloutput.write_attribute_string("blend-style", "layer")?;
                xmloutput
                    .write_attribute_string("lower-purple-layer", &int_text(appearance.map_layer_for_lower_purple))?;
            }
        }
        xmloutput.write_end_element()?;

        xmloutput.write_start_element("descriptions")?;
        xmloutput.write_attribute_string("lang", &self.description_lang_id)?;
        xmloutput.write_attribute_string("color", if appearance.descriptions_purple { "purple" } else { "black" })?;
        xmloutput.write_end_element()?;

        xmloutput.write_start_element("ocad")?;
        xmloutput.write_attribute_string("overprint-colors", &bool_text(appearance.use_ocad_overprint))?;
        xmloutput.write_end_element()?;

        if self.contour_interval > 0.0 || self.terrain_roles.is_some() || self.index_contour_every != 5 {
            // Terrain model settings; left out when not set, so that files stay as before.
            xmloutput.write_start_element("terrain")?;
            xmloutput.write_attribute_string("contour-interval", &float_text(self.contour_interval))?;
            xmloutput.write_attribute_string("index-every", &int_text(self.index_contour_every))?;
            if let Some(roles) = &self.terrain_roles {
                xmloutput.write_attribute_string("roles", roles)?;
            }
            xmloutput.write_end_element()?;
        }

        for (iof_id, texts) in self.custom_symbol_text.iter() {
            xmloutput.write_start_element("custom-symbol-text")?;
            xmloutput.write_attribute_string("iof-2004-ref", iof_id)?;
            let key = self.custom_symbol_key.get(iof_id).copied().ok_or_else(|| XmlWriterError {
                message: format!("The given key '{iof_id}' was not present in the dictionary."),
            })?;
            xmloutput.write_attribute_string("show-key", &bool_text(key))?;
            for text in texts {
                text.write_xml(xmloutput)?;
            }
            xmloutput.write_end_element()?;
        }

        if let Some(livelox_id) = &self.livelox_importable_event_id {
            xmloutput.write_start_element("livelox")?;
            xmloutput.write_attribute_string("importable-event-id", livelox_id)?;
            xmloutput.write_end_element()?;
        }
        Ok(())
    }
}
