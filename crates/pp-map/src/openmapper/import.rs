//! The Open Orienteering Mapper importer (`OpenMapperImport.cs`): reads an `.omap` or `.xmap` file of version 6
//! to 9 into a [`Map`]: colors, symbol definitions (point, line, area, text and combined), objects, templates,
//! scales, print area, real-world coordinates, notes, the visibility of templates, the missing fonts and the
//! objects that cannot be rendered.
//!
//! Differences from the C# class:
//!
//! - the text definitions and objects are the real ones since batch 11b. The recommended line spacing of a font
//!   comes from the text metrics of the map; when the metrics cannot be obtained, the font size stands in for it,
//!   and `SetRepeatingTabs` (the tab stops of 8 average characters) leaves the tab stops unset (C# throws);
//! - the transform between the coordinate system of a georeferenced template and that of the map
//!   (`ProjectionUtil.GetTransformBetweenProjections`, batch 9: [`crate::projection`]) is applied by
//!   [`crs_transform`]; a point that cannot be projected gives a NaN matrix where DotSpatial gives a meaningless
//!   one, and any other projection error ends the import, as the exception of C# does;
//! - the pixel size of a georeferenced template comes from the file loader of the map (`LoadBitmap`); without a
//!   file loader it is 0 by 0;
//! - `Debug.Fail` cases of C# are ignored, as in a release build: an unknown symbol id, an unknown symbol type
//!   (its element is skipped, where C# would read it again for ever) and a combined symbol with no part (C#
//!   fails with a `NullReferenceException` when it creates the delayed combined definitions);
//! - an object whose coordinates are missing or too few is ignored, where C# throws a
//!   `NullReferenceException` or an `IndexOutOfRangeException`;
//! - a hole in a line object is ignored (the `#if DEBUG` exception of C# is not made), and holes in an area
//!   whose paths are not closed are dropped, where `SymPathWithHoles` asserts;
//! - the error messages of the XML reader have the form of the `XmlReader` that `XmlInput.cs` creates (the
//!   file name and the message, with no line and column).

use super::format::{
    OpenMapperAreaSymbol, OpenMapperBorder, OpenMapperColor, OpenMapperCoord, OpenMapperCoordList,
    OpenMapperGeoreferencing, OpenMapperLineSymbol, OpenMapperObject, OpenMapperPattern, OpenMapperPointSymbol,
    OpenMapperPrint, OpenMapperSymbol, OpenMapperTemplate, OpenMapperTextSymbol, OpenMapperView, ReferenceSystem,
};
use crate::glyph::Glyph;
use crate::map::{Map, TemplateInfo};
use crate::ocad::binary::OcadFileFormatException;
use crate::ocad::import::{directory_name, full_path};
use crate::ocad::io::{MapFileFormat, MapFileFormatKind, OpenMapperSubKind};
use crate::ocad::xml_input::{XmlInput, XmlInputError};
use crate::sym_def::{
    AreaComboComponent, AreaComboSymDef, AreaSymDef, DashInfo, DoubleLineInfo, Framing, FramingStyle, GlyphInfo,
    GlyphLocation, HatchInfo, LineComboSymDef, LineStyle, LineSymDef, PatternFillMode, PatternInfo, PointSymDef,
    PreferredSymbolKind, RotateMode, ShortenInfo, SpacingMethod, SymDefHandle, SymDefId, TextFont, TextSymDef,
    TextSymDefHorizAlignment, TextSymDefVertAlignment, Underlining,
};
use crate::sym_path::{PointKind, SymPath, SymPathWithHoles};
use crate::symbol::{AreaSymbol, LineSymbol, PointSymbol, Symbol, TextSymbol};
use pp_dotnet::xml_convert::float_parse_invariant;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{PointF, RectangleF, move_distance};
use pp_graphics::graphics_target::TextEffects;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::{Matrix, MatrixOrder};
use pp_graphics::sym_color::SymColor;
use std::collections::HashMap;
use std::sync::Arc;

/// The result of an import.
pub type ImportResult<T> = Result<T, OcadFileFormatException>;

impl From<XmlInputError> for OcadFileFormatException {
    /// An error of the XML reader. The message of a file format error loses the line and column, which the
    /// `XmlReader` of the C# `XmlInput` does not give (`XmlFileFormatException`).
    fn from(e: XmlInputError) -> OcadFileFormatException {
        let message = e.to_string();
        if let XmlInputError::FileFormat(_) = e
            && let Some(start) = message.find("\r\nat line ")
            && let Some(offset) = message[start..].find(":\r\n")
        {
            let head = &message[..start];
            let tail = &message[start + offset + 3..];
            return OcadFileFormatException::new(&format!("{head}:\r\n{tail}"));
        }
        OcadFileFormatException::new(&message)
    }
}

/// Converts an error of the map model into an error of the import.
fn usage(e: MapUsageException) -> OcadFileFormatException {
    OcadFileFormatException::new(&e.message)
}

/// The options of the creation of a path (`PathImportOptions`).
#[derive(Debug, Clone, Copy, Default)]
struct PathImportOptions {
    /// Dash points become corners (`DashPointsToCorners`).
    dash_points_to_corners: bool,
    /// An open path is closed (`ForceClosedPath`).
    force_closed_path: bool,
}

/// The distance in mm of a distance in thousandths of a mm (`DistanceFromInt`).
fn distance_from_int(distance: i32) -> f32 {
    distance as f32 / 1000.0
}

/// The rotation in degrees of a rotation in radians (`ImportRotation`).
fn import_rotation(rotation_in_radians: f32) -> f32 {
    (f64::from(rotation_in_radians) * 180.0 / std::f64::consts::PI) as f32
}

/// The point of a coordinate: thousandths of a mm, with the Y axis inverted (`PointFromCoord`).
fn point_from_coord_xy(x: i32, y: i32) -> PointF {
    PointF::new(x as f32 / 1000.0, -(y as f32) / 1000.0)
}

/// The point of a coordinate (`PointFromCoord`).
fn point_from_coord(coord: OpenMapperCoord) -> PointF {
    point_from_coord_xy(coord.x, coord.y)
}

/// The join of a line (`ImportLineJoin`).
fn import_line_join(value: i32) -> LineJoinMode {
    match value {
        0 => LineJoinMode::Bevel,
        1 => LineJoinMode::Miter,
        _ => LineJoinMode::Round,
    }
}

/// The cap of a line (`ImportLineCap`).
fn import_line_cap(value: i32) -> LineCapMode {
    match value {
        1 => LineCapMode::Round,
        2 => LineCapMode::Square,
        _ => LineCapMode::Flat,
    }
}

/// The horizontal alignment of a text (`ImportHorizAlignment`).
fn import_horiz_alignment(value: i32) -> TextSymDefHorizAlignment {
    match value {
        1 => TextSymDefHorizAlignment::Center,
        2 => TextSymDefHorizAlignment::Right,
        _ => TextSymDefHorizAlignment::Left,
    }
}

/// The vertical alignment of a text (`ImportVertAlignment`).
fn import_vert_alignment(value: i32) -> TextSymDefVertAlignment {
    match value {
        0 => TextSymDefVertAlignment::Baseline,
        2 => TextSymDefVertAlignment::MidpointAllLines,
        3 => TextSymDefVertAlignment::BaselineLast,
        _ => TextSymDefVertAlignment::TopAscent,
    }
}

/// `ProjectionUtil.ProcessProj4`, now in [`crate::projection`] (re-exported here for the former callers).
pub use crate::projection::process_proj4;

/// The transform between the coordinate system of a template and the one of the map at a point
/// (`ProjectionUtil.GetTransformBetweenProjections`).
///
/// C# does not catch anything there: an exception of the projection code (a Proj4 string that DotSpatial cannot
/// read, an unknown projection) ends the import, and so does the error here, as an
/// [`OcadFileFormatException`] with the message of the projection error. A point that cannot be projected is
/// no exception in DotSpatial (the coordinates become infinite or NaN and the import goes on with a meaningless
/// matrix); it gives here a matrix whose elements are all NaN, and the import goes on likewise.
fn crs_transform(from_proj4: &str, to_proj4: &str, x: f32, y: f32) -> ImportResult<Matrix> {
    match crate::projection::transform_between_projections(from_proj4, to_proj4, f64::from(x), f64::from(y)) {
        Ok(m) => Ok(m),
        Err(e) if e.is_coordinate() => {
            Ok(Matrix::from_elements(f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN, f32::NAN))
        }
        Err(e) => Err(OcadFileFormatException::new(&e.to_string())),
    }
}

/// Whether the bytes are the text of an XML file whose root element is `map`
/// (`OpenMapperImport.IsOpenMapperFile(Stream)`): any problem reading the XML is `false`.
pub fn is_open_mapper_content(bytes: &[u8]) -> bool {
    let (text, _) = super::decode_xml_bytes(bytes);
    match XmlInput::from_text(&text, "") {
        Ok(xml) => xml.node_type() == crate::ocad::xml_input::XmlNodeType::Element && xml.name() == "map",
        Err(_) => false,
    }
}

/// A symbol definition read, with the line definition that it is when it is a plain one (a combination of
/// line definitions needs the components as `LineSymDef`).
#[derive(Debug, Clone)]
struct ImportedSymDef {
    /// The definition.
    handle: SymDefHandle,
    /// The definition as a `LineSymDef` when it is one.
    line: Option<Arc<LineSymDef>>,
}

impl ImportedSymDef {
    /// A definition that is not a plain line definition.
    fn other(handle: SymDefHandle) -> ImportedSymDef {
        ImportedSymDef { handle, line: None }
    }
}

/// A part of a combined symbol that may not have been read yet (`ComboComponent`).
#[derive(Debug, Clone)]
struct ComboComponent {
    /// The definition, when known.
    symdef: Option<ImportedSymDef>,
    /// The id to look up when the definition is needed.
    id: i32,
}

/// A combined symbol that is created after all the symbols have been read (`DelayedComboSymDef`).
#[derive(Debug, Clone)]
struct DelayedComboSymDef {
    /// The id of the symbol.
    id: i32,
    /// The name.
    name: String,
    /// The symbol number.
    code: String,
    /// Whether the symbol is hidden.
    is_hidden: bool,
    /// The parts.
    components: Vec<ComboComponent>,
    /// The definition, once created.
    symdef: Option<ImportedSymDef>,
    /// True while the definition is being created, to break a cycle of references.
    creating: bool,
}

/// The importer of Open Orienteering Mapper files (`OpenMapperImport`).
pub struct OpenMapperImport<'a> {
    /// The map to read into.
    map: &'a mut Map,
    /// The file name being read.
    filename: String,
    /// The file format version being read.
    version: i32,
    /// The colors by id (`mapColorIdToSymColor`).
    map_color_id_to_sym_color: HashMap<i32, Arc<SymColor>>,
    /// The definitions by symbol id (`mapSymbolIdToSymDef`).
    map_symbol_id_to_symdef: HashMap<i32, ImportedSymDef>,
    /// The fonts that are not installed, in order (`missingFontNames`).
    missing_font_names: Vec<String>,
    /// The definitions that cannot be rendered, with the reasons (`nonRenderableSymdefs`).
    non_renderable_symdefs: HashMap<SymDefId, Vec<String>>,
    /// The objects that cannot be rendered, with their counts, in order (`nonRenderableObjects`).
    non_renderable_objects: Vec<(String, i32)>,
    /// The combined definitions to create at the end (`delayedComboSymDefs`).
    delayed_combo_symdefs: Vec<DelayedComboSymDef>,
}

impl<'a> OpenMapperImport<'a> {
    /// An importer into a map (`new OpenMapperImport(map)`).
    pub fn new(map: &'a mut Map) -> OpenMapperImport<'a> {
        OpenMapperImport {
            map,
            filename: String::new(),
            version: 0,
            map_color_id_to_sym_color: HashMap::new(),
            map_symbol_id_to_symdef: HashMap::new(),
            missing_font_names: Vec::new(),
            non_renderable_symdefs: HashMap::new(),
            non_renderable_objects: Vec::new(),
            delayed_combo_symdefs: Vec::new(),
        }
    }

    /// Whether the bytes are an Open Orienteering Mapper file (`IsOpenMapperFile`).
    pub fn is_open_mapper_file(bytes: &[u8]) -> bool {
        is_open_mapper_content(bytes)
    }

    /// Reads a file into the map and returns its format (`ReadOpenMapperFile(string)`).
    pub fn read_open_mapper_file_path(&mut self, filename: &str) -> ImportResult<MapFileFormat> {
        let bytes = std::fs::read(filename).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
        self.read_open_mapper_file(&bytes, filename)
    }

    /// Reads the bytes of an Open Orienteering Mapper file into the map and returns its format
    /// (`ReadOpenMapperFile(byte[], string)`). The file name places the templates and gives the sub kind: `.xmap`
    /// or `.omap`.
    pub fn read_open_mapper_file(&mut self, bytes: &[u8], filename: &str) -> ImportResult<MapFileFormat> {
        let extension = extension_of(filename);
        let sub_kind =
            if extension.eq_ignore_ascii_case(".xmap") { OpenMapperSubKind::XMap } else { OpenMapperSubKind::OMap };

        let (text, had_errors) = super::decode_xml_bytes(bytes);
        if had_errors {
            return Err(OcadFileFormatException::new("Invalid character in the given encoding."));
        }
        let mut xml = XmlInput::from_text(&text, filename)?;
        // The map model reads with `IgnoreWhitespace = true` (`XmlInput.GetSettings`).
        xml.set_ignore_whitespace(true);

        self.map.clear();
        self.filename = filename.to_string();
        self.map.set_use_euclidean_metric(true);
        self.read_root_element(&mut xml)?;

        // The missing fonts and the objects that cannot be rendered.
        self.map.missing_fonts = std::mem::take(&mut self.missing_font_names);
        self.map.non_renderable_objects = self
            .non_renderable_objects
            .iter()
            .map(|(s, n)| format!("{s}{n} object{})", if *n >= 2 { "s" } else { "" }))
            .collect();

        Ok(MapFileFormat::with_sub_kind(MapFileFormatKind::OpenMapper, sub_kind, self.version))
    }

    /// The error of a file with a wrong format, with the file name (`XmlInput.BadXml`).
    fn bad_xml(&self, message: &str) -> OcadFileFormatException {
        OcadFileFormatException::new(&format!("File format error in file '{}':\r\n{}", self.filename, message))
    }

    /// The definition with a symbol id, `None` when there is none (`SymDefFromId`).
    fn symdef_from_id(&self, id: i32) -> Option<ImportedSymDef> {
        self.map_symbol_id_to_symdef.get(&id).cloned()
    }

    /// The color with an id (`SymColorFromId`): `None` for the ids that mean no color, an error for an unknown one.
    fn sym_color_from_id(&self, id: i32) -> ImportResult<Option<Arc<SymColor>>> {
        if id < 0 && id != OpenMapperColor::REGISTRATION_BLACK_ID {
            return Ok(None);
        }
        match self.map_color_id_to_sym_color.get(&id) {
            Some(color) => Ok(Some(Arc::clone(color))),
            None => Err(self.bad_xml(&format!("Color value is unknown: {id}"))),
        }
    }

    // ---- Paths ----

    /// The path of a coordinate list, the holes ignored (`SymPathFromCoordList`).
    fn sym_path_from_coord_list(
        coord_list: &OpenMapperCoordList,
        import_options: PathImportOptions,
    ) -> ImportResult<Option<SymPath>> {
        Ok(Self::sym_path_with_holes_parts(coord_list, import_options)?.map(|(main_path, _)| main_path))
    }

    /// The path with holes of a coordinate list (`SymPathWithHolesFromCoordList`).
    fn sym_path_with_holes_from_coord_list(
        coord_list: &OpenMapperCoordList,
        import_options: PathImportOptions,
    ) -> ImportResult<Option<SymPathWithHoles>> {
        let Some((main_path, holes)) = Self::sym_path_with_holes_parts(coord_list, import_options)? else {
            return Ok(None);
        };
        let holes_closed = main_path.is_closed_curve() && holes.iter().all(SymPath::is_closed_curve);
        if holes.is_empty() || !holes_closed {
            Ok(Some(SymPathWithHoles::new(main_path, None)))
        } else {
            Ok(Some(SymPathWithHoles::new(main_path, Some(holes))))
        }
    }

    /// The main path and the holes of a coordinate list, `None` when the main path is bad.
    fn sym_path_with_holes_parts(
        coord_list: &OpenMapperCoordList,
        import_options: PathImportOptions,
    ) -> ImportResult<Option<(SymPath, Vec<SymPath>)>> {
        let coords = &coord_list.coords;
        let mut start_index = 0;
        let mut end_index = Self::scan_coord_list_for_hole(coords, start_index);
        let Some(main_path) = Self::create_path(coords, start_index, end_index, import_options)? else {
            return Ok(None);
        };

        let mut holes = Vec::new();
        while end_index < coords.len() {
            start_index = end_index;
            end_index = Self::scan_coord_list_for_hole(coords, start_index);
            if let Some(hole_path) = Self::create_path(coords, start_index, end_index, import_options)? {
                holes.push(hole_path);
            }
        }
        Ok(Some((main_path, holes)))
    }

    /// Scans the coordinates for a hole flag or the end; returns the index just beyond
    /// (`ScanCoordListForHole`).
    fn scan_coord_list_for_hole(coords: &[OpenMapperCoord], start_index: usize) -> usize {
        let mut i = start_index;
        while i < coords.len() {
            if (coords[i].flags & OpenMapperCoord::HOLE_POINT) != 0 {
                return i + 1;
            }
            i += 1;
        }
        i
    }

    /// A path from a part of the coordinates, `None` for fewer than two (`CreatePath`).
    fn create_path(
        coords: &[OpenMapperCoord],
        start_index: usize,
        end_index: usize,
        import_options: PathImportOptions,
    ) -> ImportResult<Option<SymPath>> {
        let mut count = end_index - start_index;
        if count < 2 {
            return Ok(None);
        }

        let force_closed = import_options.force_closed_path
            && point_from_coord(coords[start_index]) != point_from_coord(coords[end_index - 1]);
        if force_closed {
            count += 1;
        }

        let mut points = vec![PointF::default(); count];
        let mut kinds = vec![PointKind::Normal; count];

        for (k, coord) in coords[start_index..end_index].iter().enumerate() {
            let i = start_index + k;
            points[k] = point_from_coord_xy(coord.x, coord.y);

            let flags = coord.flags;
            if (flags & OpenMapperCoord::DASH_POINT) != 0 && kinds[k] == PointKind::Normal {
                kinds[k] = if import_options.dash_points_to_corners { PointKind::Corner } else { PointKind::Dash };
            }

            if (flags & OpenMapperCoord::CURVE_START) != 0 {
                if i + 1 < end_index {
                    kinds[k + 1] = PointKind::BezierControl;
                }
                if i + 2 < end_index {
                    kinds[k + 2] = PointKind::BezierControl;
                }
            }
        }

        if force_closed {
            points[count - 1] = points[0];
            kinds[count - 1] = kinds[0];
        }

        SymPath::with_flags_synthesized(&points, &kinds, None, force_closed).map(Some).map_err(usage)
    }

    // ---- Objects that cannot be rendered ----

    /// Marks a definition as not renderable. The user is told only if symbols of that definition occur
    /// (`SymdefIsNotRenderable`).
    fn symdef_is_not_renderable(&mut self, symdef: &SymDefHandle, reason: &str) {
        self.non_renderable_symdefs.entry(symdef.sym_def().id()).or_default().push(reason.to_string());
    }

    /// Records a symbol whose definition is not renderable (`CheckSymbolRenderable`).
    fn check_symbol_renderable(&mut self, symdef: &SymDefHandle) {
        if let Some(reasons) = self.non_renderable_symdefs.get(&symdef.sym_def().id()).cloned() {
            for reason in reasons {
                self.symbol_not_renderable(&reason, Some(symdef));
            }
        }
    }

    /// Counts an object that cannot be rendered; objects of hidden definitions are ignored
    /// (`SymbolNotRenderable`).
    fn symbol_not_renderable(&mut self, reason: &str, symdef: Option<&SymDefHandle>) {
        let s = match symdef {
            None => format!("{reason} ("),
            Some(def) if self.map.is_symdef_visible(def) => {
                format!("{} ({}:{}, ", reason, def.sym_def().symbol_id(), def.sym_def().name())
            }
            Some(_) => return,
        };
        match self.non_renderable_objects.iter_mut().find(|(k, _)| *k == s) {
            Some((_, n)) => *n += 1,
            None => self.non_renderable_objects.push((s, 1)),
        }
    }

    /// Checks once whether a font is installed and records it when not (`CheckFont`).
    fn check_font(&mut self, font_name: &str) {
        if !self.missing_font_names.iter().any(|f| f == font_name)
            && !self.map.text_metrics_provider().text_face_is_installed(font_name)
        {
            self.missing_font_names.push(font_name.to_string());
        }
    }

    // ---- The elements of the file ----

    /// Reads the `map` element (`ReadRootElement`).
    fn read_root_element(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        xml.check_element("map")?;
        self.version = xml.get_attribute_int("version")?;
        if !(6..=9).contains(&self.version) {
            return Err(self.bad_xml(&format!(
                "OpenOrienteering file format version {} is not supported; only versions 6 through 9 are supported.",
                self.version
            )));
        }
        self.read_elements(xml)
    }

    /// Reads the children of the `map` or `barrier` element (`ReadElements`).
    fn read_elements(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut first = true;
        while xml.find_sub_element(
            first,
            &["notes", "georeferencing", "colors", "barrier", "symbols", "parts", "templates", "view", "print"],
        )? {
            let name = xml.name().to_string();
            match name.as_str() {
                "notes" => self.read_notes(xml)?,
                "colors" => self.read_colors(xml)?,
                "barrier" => self.read_barrier(xml)?,
                "symbols" => self.read_symbols(xml)?,
                "parts" => self.read_parts(xml)?,
                "georeferencing" => self.read_georeferencing(xml)?,
                "templates" => self.read_templates(xml)?,
                "view" => self.read_view(xml)?,
                "print" => self.read_print(xml)?,
                _ => {}
            }
            first = false;
        }
        Ok(())
    }

    /// Reads the `parts` element (`ReadParts`).
    fn read_parts(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut first = true;
        while xml.find_sub_element(first, &["part"])? {
            self.read_part(xml)?;
            first = false;
        }
        Ok(())
    }

    /// Reads a `part` element (`ReadPart`).
    fn read_part(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut first = true;
        while xml.find_sub_element(first, &["objects"])? {
            self.read_and_create_objects(xml)?;
            first = false;
        }
        Ok(())
    }

    /// Reads an `objects` element (`ReadAndCreateObjects`).
    fn read_and_create_objects(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut first = true;
        while xml.find_sub_element(first, &["object"])? {
            self.read_and_create_object(xml)?;
            first = false;
        }
        Ok(())
    }

    /// Reads an `object` element and adds the symbol (`ReadAndCreateObject`).
    fn read_and_create_object(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let obj = OpenMapperObject::read_from_xml(xml)?;
        let Some(symdef) = self.symdef_from_id(obj.symbol) else { return Ok(()) };
        let Some(coord_list) = obj.coord_list.as_ref().filter(|c| !c.coords.is_empty()) else { return Ok(()) };

        match &symdef.handle {
            SymDefHandle::Point(def) => {
                // Point object gaps are not supported in Open Orienteering Mapper.
                let sym = PointSymbol::new(
                    Arc::clone(def),
                    point_from_coord(coord_list.coords[0]),
                    import_rotation(obj.rotation),
                    None,
                );
                self.add_symbol(Box::new(sym))?;
            }
            SymDefHandle::Line(def) => {
                let import_options =
                    PathImportOptions { dash_points_to_corners: !def.has_dashes(), force_closed_path: false };
                if let Some(path) = Self::sym_path_from_coord_list(coord_list, import_options)? {
                    self.add_symbol(Box::new(LineSymbol::new(Arc::clone(def), path)))?;
                }
            }
            SymDefHandle::Area(def) => {
                let import_options =
                    PathImportOptions { dash_points_to_corners: !def.has_dashes(), force_closed_path: true };
                if let Some(path) = Self::sym_path_with_holes_from_coord_list(coord_list, import_options)? {
                    let sym = AreaSymbol::new(
                        Arc::clone(def),
                        path,
                        import_rotation(obj.rotation),
                        point_from_coord(obj.rotation_coord),
                    );
                    self.add_symbol(Box::new(sym))?;
                }
            }
            SymDefHandle::Text(def) => self.create_text_object(def, &obj, coord_list)?,
            _ => {}
        }
        Ok(())
    }

    /// Adds a symbol to the map and records it when its definition cannot be rendered (`map.AddSymbol` and
    /// `CheckSymbolRenderable`).
    fn add_symbol(&mut self, sym: Box<dyn Symbol>) -> ImportResult<()> {
        let def = sym.definition();
        self.map.add_symbol(sym).map_err(usage)?;
        self.check_symbol_renderable(&def);
        Ok(())
    }

    /// Creates a text object (`CreateTextObject`).
    fn create_text_object(
        &mut self,
        text_symdef: &Arc<TextSymDef>,
        obj: &OpenMapperObject,
        coord_list: &OpenMapperCoordList,
    ) -> ImportResult<()> {
        let text = obj.text.as_deref().unwrap_or("");
        let text_lines = split_text_lines(text);

        let horiz_alignment = import_horiz_alignment(i32::from(obj.h_align));
        let vert_alignment = import_vert_alignment(i32::from(obj.v_align));
        let rotation = import_rotation(obj.rotation);

        self.check_font(text_symdef.font_name());

        let coords = &coord_list.coords;
        let (location, width) = if coords.len() == 1 && obj.size.is_none() {
            (point_from_coord(coords[0]), 0.0)
        } else {
            // The first coordinate is the center, the size is the second coordinate or the size if given.
            let center = point_from_coord(coords[0]);
            let (width, height) = match &obj.size {
                Some(size) => (distance_from_int(size.width), distance_from_int(size.height)),
                None => {
                    let second = coords.get(1).copied().unwrap_or_default();
                    (distance_from_int(second.x), distance_from_int(second.y))
                }
            };
            let mut location = center;
            match horiz_alignment {
                TextSymDefHorizAlignment::Left => location = move_distance(location, -width / 2.0, rotation),
                TextSymDefHorizAlignment::Right => location = move_distance(location, width / 2.0, rotation),
                _ => {}
            }
            match vert_alignment {
                TextSymDefVertAlignment::TopAscent | TextSymDefVertAlignment::Baseline => {
                    location = move_distance(location, height / 2.0, rotation + 90.0);
                }
                TextSymDefVertAlignment::BaselineLast => {
                    location = move_distance(location, -height / 2.0, rotation + 90.0);
                }
                _ => {}
            }
            (location, width)
        };

        let sym = TextSymbol::new(
            Arc::clone(text_symdef),
            text_lines,
            location,
            rotation,
            width,
            horiz_alignment,
            vert_alignment,
        );
        self.add_symbol(Box::new(sym))
    }

    // ---- Symbols ----

    /// Reads a `symbols` element and then creates the combined definitions (`ReadSymbols`).
    fn read_symbols(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut first = true;
        while xml.find_sub_element(first, &["symbol"])? {
            self.read_and_create_symbol(xml)?;
            first = false;
        }

        // Now create the combined definitions at the end.
        for index in 0..self.delayed_combo_symdefs.len() {
            self.create_delayed_combo(index)?;
        }
        self.delayed_combo_symdefs.clear();
        Ok(())
    }

    /// Reads a `symbol` element and adds its definition to the map (`ReadAndCreateSymbol`).
    fn read_and_create_symbol(&mut self, xml: &mut XmlInput) -> ImportResult<Option<ImportedSymDef>> {
        let sym_type = xml.get_attribute_int("type")?;
        let id = xml.get_attribute_int_or("id", -1)?;
        let code = xml.get_attribute_string("code")?;
        let name = xml.get_attribute_string_or("name", "");

        let is_helper = xml.get_attribute_bool_or("is_helper_symbol", false)?;
        let is_hidden = xml.get_attribute_bool_or("is_hidden", false)?;
        let _is_protected = xml.get_attribute_bool_or("is_protected", false)?;

        let symdef = match sym_type {
            1 => self.read_point_symbol(xml, &name, &code)?,
            2 => self.read_line_symbol(xml, &name, &code)?,
            4 => self.read_area_symbol(xml, &name, &code)?,
            8 => self.read_text_symbol(xml, &name, &code)?,
            16 => {
                if let Some(combo) = self.read_combo_symbol(xml, id, &name, &code, is_hidden)? {
                    self.delayed_combo_symdefs.push(combo);
                }
                return Ok(None);
            }
            _ => {
                // An unknown symbol type (`Debug.Fail` in C#).
                xml.skip()?;
                return Ok(None);
            }
        };
        let Some(symdef) = symdef else { return Ok(None) };

        self.map.add_symdef(symdef.handle.clone()).map_err(usage)?;
        self.map_symbol_id_to_symdef.insert(id, symdef.clone());

        if is_hidden || is_helper {
            self.map.set_symdef_visible(&symdef.handle, false);
        }
        Ok(Some(symdef))
    }

    /// Reads a point symbol (`ReadPointSymbol`).
    fn read_point_symbol(
        &mut self,
        xml: &mut XmlInput,
        name: &str,
        code: &str,
    ) -> ImportResult<Option<ImportedSymDef>> {
        let mut first = true;
        let mut glyph = None;
        while xml.find_sub_element(first, &["point_symbol", "description"])? {
            if xml.name() == "description" {
                xml.skip()?;
            } else {
                glyph = Some(self.read_glyph_and_rotatable(xml)?);
            }
            first = false;
        }

        let Some((glyph, is_rotatable)) = glyph else { return Ok(None) };
        let symdef = PointSymDef::new(name, code, glyph, is_rotatable).map_err(usage)?;
        Ok(Some(ImportedSymDef::other(SymDefHandle::Point(Arc::new(symdef)))))
    }

    /// Reads a line symbol (`ReadLineSymbol`).
    fn read_line_symbol(&mut self, xml: &mut XmlInput, name: &str, code: &str) -> ImportResult<Option<ImportedSymDef>> {
        let mut first = true;
        let mut line_symbol = None;
        while xml.find_sub_element(first, &["line_symbol", "description"])? {
            if xml.name() == "description" {
                xml.skip()?;
            } else {
                line_symbol = Some(self.read_line_symbol_and_children(xml)?);
            }
            first = false;
        }

        let Some(parts) = line_symbol else { return Ok(None) };
        let LineSymbolParts { line_symbol, start_glyph, mid_glyph, end_glyph, dash_glyph, border, right_border } =
            parts;
        let mut import_dashes_as_corners = true;

        let mut line_symdef = LineSymDef::new(
            name,
            code,
            self.sym_color_from_id(line_symbol.color)?,
            distance_from_int(line_symbol.line_width),
            import_line_join(line_symbol.join_style),
            import_line_cap(line_symbol.cap_style),
        );

        if line_symbol.dashed {
            import_dashes_as_corners = false;

            let mut dash_info = DashInfo {
                spacing_method: SpacingMethod::OpenMapperDashes,
                dash_length: distance_from_int(line_symbol.dash_length),
                gap_length: distance_from_int(line_symbol.break_length),
                ..DashInfo::default()
            };

            if line_symbol.half_outer_dashes {
                dash_info.first_dash_length = dash_info.dash_length / 2.0;
                dash_info.last_dash_length = dash_info.first_dash_length;
                dash_info.half_end_dash_length_when_closed = false;
            } else {
                dash_info.first_dash_length = dash_info.dash_length;
                dash_info.last_dash_length = dash_info.dash_length;
                dash_info.half_end_dash_length_when_closed = line_symbol.dashes_in_group != 2;
            }

            if line_symbol.dashes_in_group >= 2 {
                dash_info.secondary_middle_gaps = line_symbol.dashes_in_group - 1;
                dash_info.secondary_end_gaps = line_symbol.dashes_in_group - 1;
                dash_info.secondary_middle_length = distance_from_int(line_symbol.in_group_break_length);
                dash_info.secondary_end_length = dash_info.secondary_middle_length;
                let group_length = dash_info.dash_length * line_symbol.dashes_in_group as f32
                    + dash_info.secondary_middle_length * (line_symbol.dashes_in_group - 1) as f32;
                dash_info.dash_length = group_length;
                dash_info.first_dash_length = group_length;
                dash_info.last_dash_length = group_length;
            }

            line_symdef.set_dash_info(dash_info).map_err(usage)?;
        }

        if line_symbol.start_offset > 0 || line_symbol.end_offset > 0 {
            // Shortened or pointed end.
            let shorten_start = distance_from_int(line_symbol.start_offset);
            let shorten_end = distance_from_int(line_symbol.end_offset);
            line_symdef
                .set_shortening(ShortenInfo {
                    pointy_ends: line_symbol.cap_style == 3,
                    shorten_beginning: shorten_start,
                    shorten_end,
                })
                .map_err(usage)?;
        } else if line_symbol.cap_style == 3 && line_symbol.pointed_cap_length > 0 {
            // Pointed cap.
            let pointed_length = distance_from_int(line_symbol.pointed_cap_length);
            line_symdef
                .set_shortening(ShortenInfo {
                    pointy_ends: true,
                    shorten_beginning: pointed_length,
                    shorten_end: pointed_length,
                })
                .map_err(usage)?;
        }

        // The reasons that the definition cannot be rendered, recorded when the definition is a handle.
        let mut reasons: Vec<&'static str> = Vec::new();

        if let Some(border) = border {
            let right_border = right_border.unwrap_or_else(|| border.clone());

            if border.width / 2 - border.shift != right_border.width / 2 - right_border.shift {
                reasons.push("Left and right border lines different distance from center");
            }
            if border.dashed
                && right_border.dashed
                && (border.dash_length != right_border.dash_length || border.break_length != right_border.break_length)
            {
                reasons.push("Left and right border lines have different dash patterns");
            }
            if border.dashed
                && line_symbol.dashed
                && (border.dash_length != line_symbol.dash_length || border.break_length != line_symbol.break_length)
            {
                reasons.push("Left and right border lines have different dash patterns");
            }
            if right_border.dashed
                && line_symbol.dashed
                && (right_border.dash_length != line_symbol.dash_length
                    || right_border.break_length != line_symbol.break_length)
            {
                reasons.push("Left and right border lines have different dash patterns");
            }

            let mut double_line_info = DoubleLineInfo {
                double_fill_color: None,
                double_fill_dashed: false,
                double_left_color: self.sym_color_from_id(border.color)?,
                double_right_color: self.sym_color_from_id(right_border.color)?,
                double_thick: distance_from_int(line_symbol.line_width) - distance_from_int(border.width) / 2.0
                    + distance_from_int(border.shift),
                double_left_width: distance_from_int(border.width),
                double_right_width: distance_from_int(right_border.width),
                ..DoubleLineInfo::default()
            };

            if line_symbol.dashed {
                // Use dashing from the main line.
                double_line_info.double_left_dashed = true;
                double_line_info.double_right_dashed = true;
                double_line_info.double_dashes = line_symdef.dashes();
            } else {
                double_line_info.double_left_dashed = border.dashed;
                double_line_info.double_right_dashed = right_border.dashed;
                let dashed_border =
                    if border.dashed { Some(&border) } else { right_border.dashed.then_some(&right_border) };
                if let Some(dashed) = dashed_border {
                    import_dashes_as_corners = false;
                    let dash_length = distance_from_int(dashed.dash_length);
                    double_line_info.double_dashes = DashInfo {
                        spacing_method: SpacingMethod::OpenMapperDashes,
                        dash_length,
                        first_dash_length: dash_length,
                        last_dash_length: dash_length,
                        gap_length: distance_from_int(dashed.break_length),
                        half_end_dash_length_when_closed: true,
                        ..DashInfo::default()
                    };
                }
            }

            line_symdef.set_double_lines(double_line_info).map_err(usage)?;
        }

        if start_glyph.is_some() || mid_glyph.is_some() || end_glyph.is_some() || dash_glyph.is_some() {
            let mut glyph_infos: Vec<GlyphInfo> = Vec::new();

            if let Some(glyph) = start_glyph {
                glyph_infos.push(GlyphInfo {
                    spacing_method: SpacingMethod::OpenMapperDashes,
                    glyph,
                    location: GlyphLocation::Start,
                    number: 1,
                    ..GlyphInfo::default()
                });
            }

            if let Some(glyph) = end_glyph {
                glyph_infos.push(GlyphInfo {
                    spacing_method: SpacingMethod::OpenMapperDashes,
                    glyph,
                    location: GlyphLocation::End,
                    number: 1,
                    ..GlyphInfo::default()
                });
            }

            if let Some(glyph) = dash_glyph {
                let location = match (import_dashes_as_corners, line_symbol.suppress_dash_symbol_at_ends) {
                    (true, true) => GlyphLocation::CornersIgnoreEnds,
                    (true, false) => GlyphLocation::Corners,
                    (false, true) => GlyphLocation::DashPointsIgnoreEnds,
                    (false, false) => GlyphLocation::DashPoints,
                };
                glyph_infos.push(GlyphInfo {
                    spacing_method: SpacingMethod::OpenMapperDashes,
                    location,
                    glyph,
                    number: 1,
                    no_scale_at_corners: !line_symbol.scale_dash_symbol,
                    ..GlyphInfo::default()
                });
            }

            if let Some(glyph) = mid_glyph
                && (0..=2).contains(&line_symbol.mid_symbol_placement)
            {
                let mut glyph_info = GlyphInfo {
                    glyph,
                    number: line_symbol.mid_symbols_per_spot,
                    spacing: distance_from_int(line_symbol.mid_symbol_distance),
                    ..GlyphInfo::default()
                };

                if line_symbol.dashed {
                    match line_symbol.mid_symbol_placement {
                        0 => {
                            // Center of dash.
                            glyph_info.location = GlyphLocation::DashCenters;
                            if line_symbol.dashes_in_group > 1 {
                                reasons.push("Mid-symbol placement in center of dashes with multiple dashes per group");
                            }
                        }
                        // Center of dash group.
                        1 => glyph_info.location = GlyphLocation::DashCenters,
                        // Center of main gap.
                        _ => glyph_info.location = GlyphLocation::GapCenters,
                    }
                    glyph_info.spacing_method = SpacingMethod::OpenMapperDashes;
                } else {
                    let per_spot = (line_symbol.mid_symbols_per_spot - 1) as f32;
                    let symbol_distance = distance_from_int(line_symbol.mid_symbol_distance);
                    glyph_info.spacing_method = SpacingMethod::OpenMapperMidSymbols;
                    glyph_info.location = GlyphLocation::Spaced;
                    glyph_info.distance =
                        f32::max(0.01, distance_from_int(line_symbol.segment_length) + per_spot * symbol_distance);
                    let end_distance = distance_from_int(line_symbol.end_length) + per_spot * symbol_distance / 2.0;
                    glyph_info.first_distance = end_distance;
                    glyph_info.last_distance = end_distance;
                    glyph_info.minimum = i32::from(line_symbol.show_at_least_one_symbol);
                }

                glyph_infos.push(glyph_info);
            }

            line_symdef.set_glyphs(Some(glyph_infos)).map_err(usage)?;
        }

        let line = Arc::new(line_symdef);
        let handle = SymDefHandle::Line(Arc::clone(&line) as Arc<dyn crate::sym_def::LineLikeSymDef>);
        for reason in reasons {
            self.symdef_is_not_renderable(&handle, reason);
        }
        Ok(Some(ImportedSymDef { handle, line: Some(line) }))
    }

    /// Reads a `line_symbol` element with its glyphs and borders (`ReadLineSymbolAndChildren`).
    fn read_line_symbol_and_children(&mut self, xml: &mut XmlInput) -> ImportResult<LineSymbolParts> {
        let mut parts = LineSymbolParts {
            line_symbol: OpenMapperLineSymbol::read_from_xml(xml)?,
            start_glyph: None,
            mid_glyph: None,
            end_glyph: None,
            dash_glyph: None,
            border: None,
            right_border: None,
        };

        let mut first = true;
        while xml.find_sub_element(first, &["start_symbol", "mid_symbol", "end_symbol", "dash_symbol", "borders"])? {
            let name = xml.name().to_string();
            match name.as_str() {
                "start_symbol" => parts.start_glyph = self.read_symbol_glyph_inside_current(xml)?,
                "mid_symbol" => parts.mid_glyph = self.read_symbol_glyph_inside_current(xml)?,
                "end_symbol" => parts.end_glyph = self.read_symbol_glyph_inside_current(xml)?,
                "dash_symbol" => parts.dash_glyph = self.read_symbol_glyph_inside_current(xml)?,
                "borders" => {
                    let (border, right_border) = Self::read_borders(xml)?;
                    parts.border = border;
                    parts.right_border = right_border;
                }
                _ => {}
            }
            first = false;
        }
        Ok(parts)
    }

    /// Reads a `borders` element: one or two borders, the second is the right one (`ReadBorders`).
    fn read_borders(xml: &mut XmlInput) -> ImportResult<(Option<OpenMapperBorder>, Option<OpenMapperBorder>)> {
        xml.check_element("borders")?;
        let mut first = true;
        let mut border = None;
        let mut right_border = None;
        while xml.find_sub_element(first, &["border"])? {
            if border.is_none() {
                border = Some(OpenMapperBorder::read_from_xml(xml)?);
            } else {
                right_border = Some(OpenMapperBorder::read_from_xml(xml)?);
            }
            xml.skip()?;
            first = false;
        }
        Ok((border, right_border))
    }

    /// Reads an area symbol (`ReadAreaSymbol`).
    fn read_area_symbol(&mut self, xml: &mut XmlInput, name: &str, code: &str) -> ImportResult<Option<ImportedSymDef>> {
        let mut first = true;
        let mut area = None;
        while xml.find_sub_element(first, &["area_symbol", "description"])? {
            if xml.name() == "description" {
                xml.skip()?;
            } else {
                area = Some(self.read_area_symbol_and_children(xml)?);
            }
            first = false;
        }

        let Some((area_symbol, patterns)) = area else { return Ok(None) };
        let mut symdef = AreaSymDef::new(name, code, self.sym_color_from_id(area_symbol.inner_color)?, None);

        for (pattern, pattern_glyph) in patterns {
            if pattern.pattern_type == 1 {
                if pattern.color >= 0 {
                    // Hatching.
                    let Some(hatch_color) = self.sym_color_from_id(pattern.color)? else { continue };
                    let hatch_angle = import_rotation(pattern.angle);
                    let mut hatch_offset = -distance_from_int(pattern.line_offset);
                    // Oddly, Open Orienteering Mapper inverts the hatch offset for angles >= 180.
                    if hatch_angle >= 179.999 {
                        hatch_offset = -hatch_offset;
                    }
                    symdef
                        .add_hatching(HatchInfo {
                            hatch_color,
                            hatch_width: distance_from_int(pattern.line_width),
                            hatch_spacing: distance_from_int(pattern.line_spacing),
                            hatch_angle,
                            hatch_offset,
                            hatch_rotate_mode: if pattern.rotatable { RotateMode::Always } else { RotateMode::Never },
                        })
                        .map_err(usage)?;
                }
            } else if let Some(glyph) = pattern_glyph {
                // Pattern.
                let pattern_angle = import_rotation(pattern.angle);
                let mut pattern_offset_x = -distance_from_int(pattern.offset_along_line);
                let mut pattern_offset_y = -distance_from_int(pattern.line_offset);
                let angle64 = f64::from(pattern_angle);

                // Oddly, Open Orienteering Mapper inverts the hatch offset for angles >= 180.
                if pattern_angle >= 179.999 {
                    pattern_offset_y = -pattern_offset_y;
                }

                // And similarly for pattern offset.
                if pattern_angle >= 90.001 && angle64 <= 270.001 {
                    pattern_offset_x = -pattern_offset_x;
                }

                // This is really weird. Angles directly at 0/180 do strange things also.
                if (pattern_angle >= 179.999 && angle64 <= 180.001)
                    || (-0.001..=0.001).contains(&pattern_angle)
                    || (359.999..=360.001).contains(&pattern_angle)
                {
                    pattern_offset_x = -pattern_offset_x;
                }

                let pattern_fill_mode = match pattern.no_clipping {
                    1 => PatternFillMode::CompletelyInside,
                    2 => PatternFillMode::CenterInside,
                    3 => PatternFillMode::PartiallyInside,
                    _ => PatternFillMode::Clip,
                };

                symdef
                    .add_pattern(PatternInfo {
                        offset_rows: false,
                        pattern_width: distance_from_int(pattern.point_distance),
                        pattern_height: distance_from_int(pattern.line_spacing),
                        pattern_angle,
                        pattern_offset_x,
                        pattern_offset_y,
                        pattern_glyph: glyph,
                        pattern_rotate_mode: if pattern.rotatable { RotateMode::Always } else { RotateMode::Never },
                        pattern_fill_mode,
                        irregular: false,
                        irregular_var_x: 0.0,
                        irregular_var_y: 0.0,
                        irregular_min_dist: 0.0,
                    })
                    .map_err(usage)?;
            }
        }

        Ok(Some(ImportedSymDef::other(SymDefHandle::Area(Arc::new(symdef)))))
    }

    /// Reads an `area_symbol` element with its patterns; the glyphs may be `None` for hatching
    /// (`ReadAreaSymbolAndChildren`).
    #[allow(clippy::type_complexity)]
    fn read_area_symbol_and_children(
        &mut self,
        xml: &mut XmlInput,
    ) -> ImportResult<(OpenMapperAreaSymbol, Vec<(OpenMapperPattern, Option<Glyph>)>)> {
        let area_symbol = OpenMapperAreaSymbol::read_from_xml(xml)?;
        let mut patterns = Vec::new();
        let mut first = true;
        while xml.find_sub_element(first, &["pattern"])? {
            let pattern = OpenMapperPattern::read_from_xml(xml)?;
            let glyph = self.read_symbol_glyph_inside_current(xml)?;
            patterns.push((pattern, glyph));
            first = false;
        }
        Ok((area_symbol, patterns))
    }

    /// Reads a text symbol (`ReadTextSymbol`).
    fn read_text_symbol(&mut self, xml: &mut XmlInput, name: &str, code: &str) -> ImportResult<Option<ImportedSymDef>> {
        let mut first = true;
        let mut text_symbol: Option<OpenMapperTextSymbol> = None;
        while xml.find_sub_element(first, &["text_symbol", "description"])? {
            if xml.name() == "description" {
                xml.skip()?;
            } else {
                text_symbol = Some(OpenMapperTextSymbol::read_from_xml(xml)?);
            }
            first = false;
        }
        let Some(text_symbol) = text_symbol else { return Ok(None) };

        let mut symdef = TextSymDef::new(name, code, PreferredSymbolKind::NormalText, None);

        let font_size = distance_from_int(text_symbol.font_size);
        let tabs: Option<Vec<f32>> =
            text_symbol.tab_stops.as_ref().map(|stops| stops.iter().map(|&t| distance_from_int(t)).collect());
        let no_tabs = tabs.is_none();

        let mut effects = TextEffects::REGULAR;
        if text_symbol.font_bold {
            effects = effects | TextEffects::BOLD;
        }
        if text_symbol.font_italic {
            effects = effects | TextEffects::ITALIC;
        }
        if text_symbol.font_underline {
            effects = effects | TextEffects::UNDERLINE;
        }

        // The font size stands in for the recommended line spacing when the metrics are not available.
        let recommended_line_spacing = match self.map.text_metrics_provider().get_text_face_metrics(
            &text_symbol.font_family,
            font_size,
            effects,
        ) {
            Ok(metrics) => metrics.recommended_line_spacing(),
            Err(_) => font_size,
        };

        let mut underlining = None;
        if text_symbol.line_below {
            let underline = Underlining {
                underline_on: true,
                underline_color: self.sym_color_from_id(text_symbol.line_below_color)?,
                underline_distance: distance_from_int(text_symbol.line_below_distance),
                underline_width: distance_from_int(text_symbol.line_below_width),
            };
            if underline.underline_color.is_some() {
                symdef.set_underline(underline.clone()).map_err(usage)?;
            }
            underlining = Some(underline);
        }

        let mut para_spacing = distance_from_int(text_symbol.para_spacing);
        if let Some(underline) = &underlining {
            // The paragraph spacing includes the underlining distances.
            para_spacing += underline.underline_distance + underline.underline_width;
        }
        symdef
            .set_font(TextFont {
                font_name: text_symbol.font_family.clone(),
                font_size,
                effects,
                font_color: self.sym_color_from_id(text_symbol.color)?,
                line_spacing: recommended_line_spacing * text_symbol.line_spacing,
                para_spacing,
                first_indent: 0.0,
                rest_indent: 0.0,
                tabs,
                char_spacing: text_symbol.char_spacing,
                word_spacing: 1.0,
                font_alignment: TextSymDefHorizAlignment::Left,
                vert_alignment: TextSymDefVertAlignment::TopAscent,
            })
            .map_err(usage)?;

        if no_tabs {
            // By default, OpenMapper uses 8 times the average character width for tabs, approximated by the width
            // of "aeiolnrs".
            symdef.set_repeating_tabs(self.map.text_metrics_provider().as_ref(), "aeiolnrs").map_err(usage)?;
        }

        if text_symbol.framing {
            let mut framing =
                Framing { framing_color: self.sym_color_from_id(text_symbol.framing_color)?, ..Framing::default() };
            if framing.framing_color.is_some() {
                if text_symbol.framing_mode == 1 {
                    framing.framing_style = FramingStyle::Line;
                    framing.line_width = distance_from_int(text_symbol.framing_line_half_width);
                    framing.line_style = LineStyle::Mitered;
                } else if text_symbol.framing_mode == 2 {
                    framing.framing_style = FramingStyle::Shadow;
                    framing.shadow_x = distance_from_int(text_symbol.shadow_x_offset);
                    framing.shadow_y = -distance_from_int(text_symbol.shadow_y_offset);
                }
                symdef.set_framing(framing).map_err(usage)?;
            }
        }

        Ok(Some(ImportedSymDef::other(SymDefHandle::Text(Arc::new(symdef)))))
    }

    /// Reads a combined symbol; its definition is created later (`ReadComboSymbol`).
    fn read_combo_symbol(
        &mut self,
        xml: &mut XmlInput,
        id: i32,
        name: &str,
        code: &str,
        is_hidden: bool,
    ) -> ImportResult<Option<DelayedComboSymDef>> {
        let mut first = true;
        let mut components: Option<Vec<ComboComponent>> = None;
        while xml.find_sub_element(first, &["combined_symbol", "description"])? {
            if xml.name() == "description" {
                xml.skip()?;
            } else {
                components = Some(self.read_combined_symbols(xml)?);
            }
            first = false;
        }

        match components {
            Some(components) if !components.is_empty() => Ok(Some(DelayedComboSymDef {
                id,
                name: name.to_string(),
                code: code.to_string(),
                is_hidden,
                components,
                symdef: None,
                creating: false,
            })),
            _ => Ok(None),
        }
    }

    /// Reads the parts of a combined symbol (`ReadCombinedSymbols`).
    fn read_combined_symbols(&mut self, xml: &mut XmlInput) -> ImportResult<Vec<ComboComponent>> {
        let mut parts = Vec::new();
        let mut first = true;
        while xml.find_sub_element(first, &["part"])? {
            parts.push(self.read_combo_part(xml)?);
            first = false;
        }
        Ok(parts)
    }

    /// Reads a part of a combined symbol (`ReadComboPart`).
    fn read_combo_part(&mut self, xml: &mut XmlInput) -> ImportResult<ComboComponent> {
        let private_part = xml.get_attribute_bool_or("private", false)?;
        if private_part {
            let mut first = true;
            let mut symdef = None;
            while xml.find_sub_element(first, &["symbol"])? {
                symdef = self.read_and_create_symbol(xml)?;
                first = false;
            }
            Ok(ComboComponent { symdef, id: 0 })
        } else {
            // A reference to another symbol, which might not have been read yet.
            let symbol_id = xml.get_attribute_int("symbol")?;
            xml.skip()?;
            Ok(ComboComponent { symdef: None, id: symbol_id })
        }
    }

    /// The definition of a part of a combined symbol (`ComboComponent.SymDef`).
    fn resolve_component(&mut self, component: &ComboComponent) -> ImportResult<Option<ImportedSymDef>> {
        if let Some(symdef) = &component.symdef {
            return Ok(Some(symdef.clone()));
        }
        if let Some(symdef) = self.map_symbol_id_to_symdef.get(&component.id) {
            return Ok(Some(symdef.clone()));
        }
        // The component was not found. Maybe it is a combined definition that is not created yet.
        match self.delayed_combo_symdefs.iter().position(|d| d.id == component.id) {
            Some(index) => self.create_delayed_combo(index),
            None => Ok(None),
        }
    }

    /// Creates a combined definition and adds it to the map; it is made once (`DelayedComboSymDef.CreateSymDef`).
    fn create_delayed_combo(&mut self, index: usize) -> ImportResult<Option<ImportedSymDef>> {
        let delayed = &self.delayed_combo_symdefs[index];
        if let Some(symdef) = &delayed.symdef {
            return Ok(Some(symdef.clone()));
        }
        if delayed.creating {
            return Ok(None);
        }
        let (id, name, code, is_hidden, components) =
            (delayed.id, delayed.name.clone(), delayed.code.clone(), delayed.is_hidden, delayed.components.clone());
        self.delayed_combo_symdefs[index].creating = true;

        let mut component_symdefs: Vec<ImportedSymDef> = Vec::new();
        for component in &components {
            if let Some(symdef) = self.resolve_component(component)? {
                component_symdefs.push(symdef);
            }
        }

        // If all the components are line definitions, then this is a line-like definition, else an area-like one.
        let all_line = component_symdefs.iter().all(|s| s.line.is_some());
        let symdef = if all_line {
            let lines: Vec<Arc<LineSymDef>> = component_symdefs.iter().filter_map(|s| s.line.clone()).collect();
            let combo = Arc::new(LineComboSymDef::new(&name, &code, lines));
            ImportedSymDef::other(SymDefHandle::Line(combo))
        } else {
            let area_components: Vec<AreaComboComponent> = component_symdefs
                .iter()
                .filter_map(|s| match &s.handle {
                    SymDefHandle::Line(line) => Some(AreaComboComponent::Line(Arc::clone(line))),
                    SymDefHandle::Area(area) => Some(AreaComboComponent::Area(Arc::clone(area))),
                    _ => None,
                })
                .collect();
            ImportedSymDef::other(SymDefHandle::Area(Arc::new(AreaComboSymDef::new(&name, &code, area_components))))
        };

        self.map.add_symdef(symdef.handle.clone()).map_err(usage)?;
        self.map_symbol_id_to_symdef.insert(id, symdef.clone());
        if is_hidden {
            self.map.set_symdef_visible(&symdef.handle, false);
        }

        let delayed = &mut self.delayed_combo_symdefs[index];
        delayed.symdef = Some(symdef.clone());
        delayed.creating = false;
        Ok(Some(symdef))
    }

    // ---- Glyphs ----

    /// Reads the `symbol` element inside the current element; `None` when there is no glyph or it is empty
    /// (`ReadSymbolGlyphInsideCurrent`).
    fn read_symbol_glyph_inside_current(&mut self, xml: &mut XmlInput) -> ImportResult<Option<Glyph>> {
        let mut glyph = None;
        let mut first = true;
        while xml.find_sub_element(first, &["symbol"])? {
            glyph = self.read_symbol_glyph(xml)?;
            first = false;
        }
        Ok(glyph)
    }

    /// Reads a `symbol` element outside a glyph; `None` when there is no glyph or it is empty
    /// (`ReadSymbolGlyph`).
    fn read_symbol_glyph(&mut self, xml: &mut XmlInput) -> ImportResult<Option<Glyph>> {
        xml.check_element("symbol")?;
        let mut glyph = None;
        let mut first = true;
        while xml.find_sub_element(first, &["point_symbol"])? {
            let (g, _) = self.read_glyph_and_rotatable(xml)?;
            glyph = if g.is_empty().map_err(usage)? { None } else { Some(g) };
            first = false;
        }
        Ok(glyph)
    }

    /// Reads a `point_symbol` element into a glyph, and whether the symbol is rotatable (`ReadGlyph`).
    fn read_glyph_and_rotatable(&mut self, xml: &mut XmlInput) -> ImportResult<(Glyph, bool)> {
        let mut glyph = Glyph::new();

        xml.check_element("point_symbol")?;
        let point_symbol = OpenMapperPointSymbol::read_from_xml(xml)?;
        let is_rotatable = point_symbol.is_rotatable;

        self.add_mapper_object_to_glyph(&mut glyph, Some(&OpenMapperSymbol::Point(point_symbol)), None)?;

        let mut first = true;
        while xml.find_sub_element(first, &["element"])? {
            self.read_element_into_glyph(xml, &mut glyph)?;
            first = false;
        }

        glyph.construction_complete().map_err(usage)?;
        Ok((glyph, is_rotatable))
    }

    /// Reads an `element` of a point symbol (`ReadElementIntoGlyph`).
    fn read_element_into_glyph(&mut self, xml: &mut XmlInput, glyph: &mut Glyph) -> ImportResult<()> {
        let mut mapper_symbol: Option<OpenMapperSymbol> = None;

        let mut first = true;
        while xml.find_sub_element(first, &["symbol", "object"])? {
            if xml.name() == "symbol" {
                xml.read()?;
                mapper_symbol = OpenMapperSymbol::read_from_xml(xml)?;
                xml.read_past_end_element()?;
            } else {
                let mapper_object = OpenMapperObject::read_from_xml(xml)?;
                self.add_mapper_object_to_glyph(glyph, mapper_symbol.as_ref(), Some(&mapper_object))?;
            }
            first = false;
        }
        Ok(())
    }

    /// Adds the shape of an object, made with a symbol, to a glyph (`AddMapperObjectToGlyph`).
    fn add_mapper_object_to_glyph(
        &mut self,
        glyph: &mut Glyph,
        mapper_symbol: Option<&OpenMapperSymbol>,
        mapper_object: Option<&OpenMapperObject>,
    ) -> ImportResult<()> {
        let coord_list = mapper_object.and_then(|o| o.coord_list.as_ref());
        match mapper_symbol {
            Some(OpenMapperSymbol::Point(point_symbol)) => {
                let (mut x, mut y) = (0, 0);
                if let Some(first) = coord_list.and_then(|c| c.coords.first()) {
                    x = first.x;
                    y = first.y;
                }
                if point_symbol.inner_color != -1
                    && point_symbol.inner_radius > 0
                    && let Some(color) = self.sym_color_from_id(point_symbol.inner_color)?
                {
                    glyph.add_filled_circle(
                        color,
                        point_from_coord_xy(x, y),
                        distance_from_int(point_symbol.inner_radius) * 2.0,
                    );
                }
                if point_symbol.outer_color != -1
                    && point_symbol.outer_width > 0
                    && let Some(color) = self.sym_color_from_id(point_symbol.outer_color)?
                {
                    glyph.add_circle(
                        color,
                        point_from_coord_xy(x, y),
                        distance_from_int(point_symbol.outer_width),
                        2.0 * distance_from_int(point_symbol.inner_radius + point_symbol.outer_width),
                    );
                }
            }
            Some(OpenMapperSymbol::Line(line_symbol)) => {
                if line_symbol.color != -1
                    && line_symbol.line_width > 0
                    && let Some(coord_list) = coord_list
                {
                    let options = PathImportOptions { dash_points_to_corners: true, force_closed_path: false };
                    if let Some(path) = Self::sym_path_from_coord_list(coord_list, options)?
                        && let Some(color) = self.sym_color_from_id(line_symbol.color)?
                    {
                        glyph.add_line(
                            color,
                            path,
                            distance_from_int(line_symbol.line_width),
                            import_line_join(line_symbol.join_style),
                            import_line_cap(line_symbol.cap_style),
                        );
                    }
                }
            }
            Some(OpenMapperSymbol::Area(area_symbol)) => {
                if area_symbol.inner_color != -1
                    && let Some(coord_list) = coord_list
                {
                    let options = PathImportOptions { dash_points_to_corners: true, force_closed_path: true };
                    if let Some(path) = Self::sym_path_with_holes_from_coord_list(coord_list, options)?
                        && let Some(color) = self.sym_color_from_id(area_symbol.inner_color)?
                    {
                        glyph.add_area(color, path);
                    }
                }
            }
            None => {}
        }
        Ok(())
    }

    // ---- Settings of the map ----

    /// Reads a `barrier` element: its content is read only when it requires version 0.6.0 (`ReadBarrier`).
    fn read_barrier(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let required = xml.get_attribute_string("required")?;
        if required != "0.6.0" {
            // We don't understand this part.
            xml.skip()?;
            Ok(())
        } else {
            self.read_elements(xml)
        }
    }

    /// Reads the `colors` element (`ReadColors`).
    fn read_colors(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        self.map_color_id_to_sym_color = HashMap::new();
        let mut colors: Vec<OpenMapperColor> = Vec::new();
        let mut first = true;

        // Read all the colors.
        while xml.find_sub_element(first, &["color"])? {
            xml.check_element("color")?;
            colors.push(OpenMapperColor::read_from_xml(xml)?);
            first = false;
        }

        // Sort in reverse order by priority.
        colors.sort_by_key(|c| std::cmp::Reverse(c.priority));

        // Add the colors to the map.
        for color in &colors {
            // Use the priority also as the OCAD id. Knockout in Open Orienteering Mapper is the opposite of
            // overprint in OCAD.
            let sym_color = self
                .map
                .add_color(
                    Some(color.name.clone()),
                    color.priority as i16,
                    color.c,
                    color.m,
                    color.y,
                    color.k,
                    !color.knockout,
                )
                .map_err(usage)?;
            self.map_color_id_to_sym_color.insert(color.priority, sym_color);
        }

        // Add the special registration black.
        let reg_black_id = (if colors.is_empty() { 1 } else { colors[0].priority.wrapping_add(1) }) as i16;
        let reg_black = self
            .map
            .add_color(Some("Registration black".to_string()), reg_black_id, 1.0, 1.0, 1.0, 1.0, false)
            .map_err(usage)?;
        self.map_color_id_to_sym_color.insert(OpenMapperColor::REGISTRATION_BLACK_ID, reg_black);
        Ok(())
    }

    /// Reads the `templates` element (`ReadTemplates`).
    fn read_templates(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let mut template_infos: Vec<TemplateInfo> = Vec::new();

        let mut first = true;
        let first_front_template = xml.get_attribute_int_or("first_front_template", 0)?;
        let mut i = 0;

        while xml.find_sub_element(first, &["template"])? {
            let template = OpenMapperTemplate::read_from_xml(xml)?;
            if let Some(info) = self.import_template_info(&template, i >= first_front_template)? {
                template_infos.push(info);
            }
            first = false;
            i += 1;
        }

        template_infos.reverse();
        self.map.set_templates(Some(template_infos));
        Ok(())
    }

    /// The template info of a template; closed templates are not imported (`ImportTemplateInfo`).
    fn import_template_info(
        &mut self,
        template: &OpenMapperTemplate,
        draw_above_map: bool,
    ) -> ImportResult<Option<TemplateInfo>> {
        // Templates that are not open are not kept.
        if !template.open {
            return Ok(None);
        }

        let absolute_file_name = if template.rel_path.trim().is_empty() {
            template.path.clone()
        } else {
            // A relative path with bad characters (or no directory) falls back to the path or the relative path.
            match full_path(directory_name(&self.filename), &template.rel_path) {
                Some(full) => full,
                _ => {
                    if template.path.trim().is_empty() {
                        template.rel_path.clone()
                    } else {
                        template.path.clone()
                    }
                }
            }
        };

        if template.georef {
            if let Some(world) = read_world_file(&absolute_file_name) {
                let (pixel_width, pixel_height) = self.bitmap_pixel_size(&absolute_file_name);
                let mut m = Matrix::from_elements(world[0], world[1], world[2], world[3], world[4], world[5]);

                // If the template is georeferenced with another coordinate system than the map, the transform
                // between them is applied. world[4], world[5] is the x, y of the upper left of the template.
                let real_world = self.map.real_world_coords();
                if let (Some(crs_spec), Some(proj4)) = (template.crs_spec.as_deref(), real_world.proj4_string())
                    && crs_spec != proj4
                {
                    let crs = crs_transform(crs_spec, proj4, world[4], world[5])?;
                    m.multiply_order(&crs, MatrixOrder::Append);
                }

                let real_to_map =
                    self.map.real_world_to_map_transform().map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
                m.multiply_order(&real_to_map, MatrixOrder::Append);

                // We need the transform based on the center of the bitmap.
                let mut top_left_to_center = Matrix::new();
                top_left_to_center.translate(pixel_width as f32 / 2.0, pixel_height as f32 / 2.0);
                m.multiply_order(&top_left_to_center, MatrixOrder::Prepend);

                Ok(Some(TemplateInfo::from_transform_elements(
                    Some(absolute_file_name),
                    &m.elements(),
                    true,
                    None,
                    draw_above_map,
                )))
            } else {
                // The world file could not be read.
                Ok(Some(TemplateInfo::with_scale_and_loader(
                    Some(absolute_file_name),
                    PointF::default(),
                    300.0,
                    0.0,
                    1.0,
                    1.0,
                    0.0,
                    true,
                    None,
                    draw_above_map,
                )))
            }
        } else {
            let offset = point_from_coord_xy(template.x, template.y);
            let (mut scale_x, mut scale_y, mut dpi) = (1.0f32, 1.0f32, 96.0f32);
            let angle = import_rotation(template.rotation as f32);
            let shear_angle = angle;
            let pixel_x = template.scale_x as f32;
            let pixel_y = template.scale_y as f32;
            if pixel_x != 0.0 && pixel_y != 0.0 {
                dpi = 25.4 / pixel_x;
                scale_x = 1.0;
                scale_y = pixel_y / pixel_x;
            }

            Ok(Some(TemplateInfo::with_scale_and_loader(
                Some(absolute_file_name),
                offset,
                dpi,
                angle,
                scale_x,
                scale_y,
                shear_angle,
                true,
                None,
                draw_above_map,
            )))
        }
    }

    /// The size in pixels of a bitmap, 0 by 0 when it cannot be loaded (`BitmapPixelSize`).
    fn bitmap_pixel_size(&self, image_file_path: &str) -> (i32, i32) {
        match self.map.file_loader().and_then(|loader| loader.load_bitmap(image_file_path, true)) {
            Some(bitmap) => (bitmap.pixel_width(), bitmap.pixel_height()),
            None => (0, 0),
        }
    }

    /// Reads the `notes` element (`ReadNotes`).
    fn read_notes(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let map_notes = super::format::content_string(xml)?;
        if !map_notes.is_empty() {
            self.map.set_file_information(Some(map_notes.replace('\n', "\r\n")));
        }
        Ok(())
    }

    /// Reads the `view` element: only the visibility of the templates is kept (`ReadView`).
    fn read_view(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let view = OpenMapperView::read_from_xml(xml)?;

        // Update the template visibilities.
        if let Some(visibilities) = view.template_visibilities.filter(|v| !v.is_empty()) {
            let mut templates = self.map.templates();
            for visibility in &visibilities {
                if visibility.template_ref >= 0 && (visibility.template_ref as usize) < templates.len() {
                    let index = templates.len() - 1 - visibility.template_ref as usize;
                    templates[index] = templates[index].update_visible(visibility.template_visible);
                }
            }
            self.map.set_templates(Some(templates));
        }
        Ok(())
    }

    /// Reads the `print` element (`ReadPrint`).
    fn read_print(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let print = OpenMapperPrint::read_from_xml(xml)?;

        if print.scale > 0.0 {
            self.map.set_print_scale(print.scale);
        }

        if print.print_area_height > 0.0 && print.print_area_width > 0.0 {
            // The coordinates are not translated here as they normally are. Y is still inverted.
            self.map.set_print_area(RectangleF::new(
                print.print_area_left,
                -print.print_area_top,
                print.print_area_width,
                print.print_area_height,
            ));
        }
        Ok(())
    }

    /// Reads the `georeferencing` element (`ReadGeoreferencing`).
    fn read_georeferencing(&mut self, xml: &mut XmlInput) -> ImportResult<()> {
        let projection = OpenMapperGeoreferencing::read_from_xml(xml)?;

        let map_scale = projection.scale;
        self.map.set_map_scale(map_scale as f32);
        self.map.set_print_scale(map_scale as f32);

        // Check if any real-world coordinate system is being used. The grid scale factor is stored as it is.
        if projection.grid_ref_system != ReferenceSystem::Local
            || projection.grivation != 0.0
            || projection.grid_ref_x != 0.0
            || projection.grid_ref_y != 0.0
        {
            let mut real_world = self.map.real_world_coords();

            real_world.real_world_on = true;
            real_world.real_world_angle = projection.grivation;
            let scale = projection.grid_scale * map_scale / 1000.0;
            let x = -projection.paper_ref_x * scale;
            let y = projection.paper_ref_y * scale;
            let ang = (-projection.grivation * std::f64::consts::PI) / 180.0;
            real_world.real_world_offset_x = x * ang.cos() - y * ang.sin() + projection.grid_ref_x;
            real_world.real_world_offset_y = x * ang.sin() + y * ang.cos() + projection.grid_ref_y;
            real_world.real_world_local_offset_x = 0.0;
            real_world.real_world_local_offset_y = 0.0;
            real_world.grid_scale_factor = projection.grid_scale;

            real_world.set_real_world_grid_and_zone(0);
            if projection.grid_ref_system == ReferenceSystem::Utm {
                let utm_params: Vec<&str> =
                    projection.grid_ref_parameter.split([' ', '\t']).filter(|s| !s.is_empty()).collect();
                if utm_params.len() == 2 {
                    let utm_zone = parse_zone(utm_params[0])?;
                    let utm_south = utm_params[1].chars().next().is_some_and(|c| c.to_uppercase().next() == Some('S'));
                    real_world.set_real_world_grid_and_zone(if utm_south {
                        -(2000 + utm_zone)
                    } else {
                        2000 + utm_zone
                    });
                } else if utm_params.len() == 1 {
                    // No "N" or "S" means north.
                    real_world.set_real_world_grid_and_zone(2000 + parse_zone(utm_params[0])?);
                }
            } else if projection.grid_ref_system == ReferenceSystem::Epsg {
                if let Ok(epsg_code) = projection.grid_ref_parameter.trim().parse::<i32>() {
                    real_world.set_epsg(epsg_code);
                }
            } else if projection.grid_ref_spec_language == "PROJ.4" {
                real_world.set_proj4_string(Some(process_proj4(&projection.grid_ref_spec)));
            }

            self.map.set_real_world_coords(real_world);
        }
        Ok(())
    }
}

/// The parts of a line symbol element (the output parameters of `ReadLineSymbolAndChildren`).
struct LineSymbolParts {
    /// The line symbol.
    line_symbol: OpenMapperLineSymbol,
    /// The start symbol.
    start_glyph: Option<Glyph>,
    /// The mid symbol.
    mid_glyph: Option<Glyph>,
    /// The end symbol.
    end_glyph: Option<Glyph>,
    /// The dash symbol.
    dash_glyph: Option<Glyph>,
    /// The first (left) border.
    border: Option<OpenMapperBorder>,
    /// The second (right) border.
    right_border: Option<OpenMapperBorder>,
}

/// The UTM zone number of a parameter (`int.Parse`).
fn parse_zone(text: &str) -> ImportResult<i32> {
    text.trim()
        .parse::<i32>()
        .map_err(|_| OcadFileFormatException::new(&format!("Input string was not in a correct format: '{text}'")))
}

/// The extension of a file name with its dot, empty when there is none (`Path.GetExtension`).
fn extension_of(file_name: &str) -> &str {
    let name_start = file_name.rfind(['\\', '/']).map_or(0, |i| i + 1);
    let name = &file_name[name_start..];
    match name.rfind('.') {
        Some(index) if index + 1 < name.len() => &name[index..],
        _ => "",
    }
}

/// A file name with another extension (`Path.ChangeExtension`).
fn change_extension(file_name: &str, new_extension: &str) -> String {
    let old = extension_of(file_name);
    let stem = &file_name[..file_name.len() - old.len()];
    if new_extension.is_empty() {
        stem.to_string()
    } else if new_extension.starts_with('.') {
        format!("{stem}{new_extension}")
    } else {
        format!("{stem}.{new_extension}")
    }
}

/// Splits a text into lines at `\r\n`, `\r` and `\n` (`Split(newlines, None)`).
fn split_text_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut current));
            }
            '\n' => lines.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    lines.push(current);
    lines
}

/// Reads the world file of an image file; `None` when it does not exist or fails (`ReadWorldFile`).
fn read_world_file(image_file_path_name: &str) -> Option<[f32; 6]> {
    let extension = extension_of(image_file_path_name);
    if extension.chars().count() < 3 {
        return None;
    }
    let chars: Vec<char> = extension.chars().collect();

    // Extension convention 1: the first and last letters, then "w".
    let convention1 = format!(".{}{}w", chars[1], chars[chars.len() - 1]);
    // Extension convention 2: append "w". Convention 3: "wld".
    let convention2 = format!("{extension}w");
    [convention1, convention2, ".wld".to_string()]
        .iter()
        .find_map(|new_extension| read_world_file_with_extension(image_file_path_name, new_extension))
}

/// Reads the world file with another extension; `None` when it does not exist or fails
/// (`ReadWorldFile(string, string)`).
fn read_world_file_with_extension(image_file_path_name: &str, new_extension: &str) -> Option<[f32; 6]> {
    let path = change_extension(image_file_path_name, new_extension);
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
    let lines: Vec<&str> = text.split("\r\n").flat_map(|s| s.split(['\r', '\n'])).collect();
    if lines.len() < 6 {
        return None;
    }
    let mut result = [0.0f32; 6];
    for (slot, line) in result.iter_mut().zip(&lines) {
        *slot = float_parse_invariant(line).ok()?;
    }
    Some(result)
}
