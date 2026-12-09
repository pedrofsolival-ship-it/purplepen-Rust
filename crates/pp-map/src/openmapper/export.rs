//! The Open Orienteering Mapper exporter (`OpenMapperExport.cs`, batch 12b): writes a [`Map`] as an `.xmap` file
//! (indented XML) or an `.omap` file (compact XML, coordinates as text) of version 6 to 9.
//!
//! The text is the one of the C# exporter: the same elements, attributes, values and order, written by the
//! [`XmlWriter`] that reproduces the text of the .NET `XmlWriter` (self-closing tags with a space, indentation of
//! 4 spaces, the number format of `XmlConvert`).
//!
//! Differences from the C# class:
//!
//! - the exporter writes into memory ([`OpenMapperExport::write_map_to_bytes`]); [`crate::ocad::io`] writes the
//!   bytes to a file or encrypts them;
//! - a color that is not in the color table of the map, which makes C# throw `KeyNotFoundException`, is an
//!   [`OcadFileFormatException`] at the end of the export (the first one found);
//! - when the font metrics of a text definition are not available, the font size stands in for the recommended
//!   line spacing, as the importer does (C# throws);
//! - an arc of a cut circle that has no length (`CreateArcPath` gives `null`, which makes C# throw
//!   `NullReferenceException`) is not written;
//! - a template that is identified by its position in the list of templates, where C# uses the reference of
//!   the `TemplateInfo`;
//! - the relative path of a template is computed with the rules of `Uri.MakeRelativeUri` for local files (segments
//!   compared without regard to case, a different drive gives the `file:\\\` form), without the other cases of
//!   `Uri` (UNC names, escapes).
//!
//! Not handled, as in C# (its `TODO` list): private symbols of combined symbols become public, georeferencing is
//! limited to what `Map.RealWorldCoords` holds, a rectangle definition cannot be exported (it is written as an empty
//! symbol of type 0), and an area pattern with offset rows is written as a normal pattern.

use super::format::{
    OpenMapperAreaSymbol, OpenMapperBorder, OpenMapperColor, OpenMapperCoord, OpenMapperCoordList,
    OpenMapperGeoreferencing, OpenMapperLineSymbol, OpenMapperPattern, OpenMapperPointSymbol, OpenMapperPrint,
    OpenMapperSize, OpenMapperTemplate, OpenMapperTextSymbol, OpenMapperView, ReferenceSystem, TemplateVisibility,
};
use super::xml_writer::XmlWriter;
use crate::glyph::{Glyph, GlyphPart, GlyphPartKind};
use crate::map::Map;
use crate::ocad::binary::{OcadFileFormatException, OcadResult};
use crate::ocad::io::{MapFileFormat, OpenMapperSubKind};
use crate::sym_def::{
    AreaSymDef, FramingStyle, GlyphLocation, LineSymDef, PatternFillMode, PointSymDef, RotateMode, SymDef,
    SymDefHandle, SymDefId, TextSymDef, TextSymDefHorizAlignment, TextSymDefVertAlignment,
};
use crate::sym_path::{PointKind, SymPath, SymPathWithHoles};
use crate::symbol::{AreaLikeSymbol, AreaSymbol, LineLikeSymbol, LineSymbol, PointSymbol, Symbol, TextSymbol};
use pp_graphics::geometry::{PointF, ieee_remainder, move_distance};
use pp_graphics::graphics_target::TextEffects;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use std::collections::HashMap;
use std::sync::Arc;

/// The exporter of Open Orienteering Mapper files (`OpenMapperExport`).
pub struct OpenMapperExport<'a> {
    map: &'a Map,
    file_format: MapFileFormat,
    filename: String,
    w: XmlWriter,
    /// The ids that the definitions use (`mapSymdefToId`).
    symdef_to_id: HashMap<SymDefId, i32>,
    /// The ids that the definitions use for cut circles (`mapSymdefToCircleCutId`).
    symdef_to_circle_cut_id: HashMap<SymDefId, i32>,
    /// The ids that the colors use (`mapSymColorToId`), by the address of the color.
    color_to_id: HashMap<usize, i32>,
    /// The id of each template for the view, by position in the list of templates (`templateInfoRefs`).
    template_refs: Vec<i32>,
    /// The first problem found, reported when the export ends.
    error: Option<String>,
}

/// Whether the subkind is `.omap`: the coordinates are written as text.
fn text_form(file_format: MapFileFormat) -> bool {
    file_format.sub_kind == OpenMapperSubKind::OMap
}

/// The distance in thousandths of a mm, rounded to even (`IntDistance`).
fn int_distance(distance: f32) -> i32 {
    f64::from(distance * 1000.0f32).round_ties_even() as i32
}

/// A rotation in radians (`ExportRotation`).
fn export_rotation(rotation_in_degrees: f32) -> f32 {
    (f64::from(rotation_in_degrees) * std::f64::consts::PI / 180.0) as f32
}

/// The join style of Open Orienteering Mapper (`ExportJoinStyle`).
fn export_join_style(line_join: LineJoinMode) -> i32 {
    match line_join {
        LineJoinMode::Bevel => 0,
        LineJoinMode::Round => 2,
        _ => 1,
    }
}

/// The cap style of Open Orienteering Mapper (`ExportCapStyle`).
fn export_cap_style(line_cap: LineCapMode) -> i32 {
    match line_cap {
        LineCapMode::Round => 1,
        LineCapMode::Square => 2,
        LineCapMode::Flat => 0,
    }
}

/// The coordinate of a point: thousandths of a mm, with the Y axis inverted (`CoordFromPointF`).
fn coord_from_point(pt: PointF) -> OpenMapperCoord {
    OpenMapperCoord::new(int_distance(pt.x), -int_distance(pt.y), 0)
}

/// The coordinates of a path, with the flags of the point kinds (`CoordsFromSymPath`).
fn coords_from_sym_path(path: &SymPath) -> Vec<OpenMapperCoord> {
    let pts = path.points();
    let kinds = path.point_kinds();
    let mut coords: Vec<OpenMapperCoord> = pts.iter().map(|&p| coord_from_point(p)).collect();

    for i in 0..pts.len() {
        let kind = kinds[i];
        if kind == PointKind::Corner || kind == PointKind::Dash {
            coords[i].flags |= OpenMapperCoord::DASH_POINT;
        }
        if kind == PointKind::BezierControl && i > 0 && kinds[i - 1] != PointKind::BezierControl {
            coords[i - 1].flags |= OpenMapperCoord::CURVE_START;
        }
    }

    if path.is_closed_curve()
        && let Some(last) = coords.last_mut()
    {
        last.flags |= OpenMapperCoord::CLOSE_POINT;
    }
    coords
}

/// The coordinates of an area path: the main path, then the holes, each marked by a hole flag on the last
/// coordinate before it (`CoordsFromSymPathWithHoles`).
fn coords_from_sym_path_with_holes(path: &SymPathWithHoles) -> Vec<OpenMapperCoord> {
    let mut coords = coords_from_sym_path(path.main_path());
    let Some(holes) = path.holes().filter(|h| !h.is_empty()) else {
        return coords;
    };
    for hole in holes {
        if let Some(last) = coords.last_mut() {
            last.flags |= OpenMapperCoord::HOLE_POINT;
        }
        coords.extend(coords_from_sym_path(hole));
    }
    coords
}

/// A coordinate list of one point (`CoordListFromPointF`).
fn coord_list_from_point(pt: PointF) -> OpenMapperCoordList {
    OpenMapperCoordList::new(vec![coord_from_point(pt)])
}

/// The angle brought into the range 0 to 360 (`MapAngle`).
fn map_angle(ang: f32) -> f32 {
    let mut x = ieee_remainder(f64::from(ang), 360.0);
    if x < 0.0 {
        x += 360.0;
    }
    x as f32
}

/// The symbol type of a definition in the file (`GetSymbolType`).
fn symbol_type(handle: &SymDefHandle) -> i32 {
    match handle {
        SymDefHandle::Point(_) => 1,
        SymDefHandle::Line(d) => {
            if d.combo_component_ids().is_some() {
                16
            } else {
                2
            }
        }
        SymDefHandle::Area(d) => {
            if d.combo_component_ids().is_some() {
                16
            } else {
                4
            }
        }
        SymDefHandle::Text(_) => 8,
        _ => 0,
    }
}

/// The relative path from a directory to a file, with the rules of `Uri.MakeRelativeUri` for local files
/// (`Util.GetRelativePathTo`), with `\` as separator.
pub fn relative_path_to(from_directory: &str, to_file: &str) -> String {
    let split =
        |s: &str| -> Vec<String> { s.split(['\\', '/']).filter(|p| !p.is_empty()).map(str::to_string).collect() };
    let from = split(from_directory);
    let to = split(to_file);
    let same_root = match (from.first(), to.first()) {
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        _ => true,
    };
    if !same_root {
        return format!("file:\\\\\\{}", to.join("\\"));
    }
    let common = from.iter().zip(&to).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    // The file name is never a common segment, only directories are.
    let common = common.min(to.len().saturating_sub(1));
    let mut parts: Vec<String> = vec!["..".to_string(); from.len() - common];
    parts.extend(to[common..].iter().cloned());
    parts.join("\\")
}

impl<'a> OpenMapperExport<'a> {
    /// Writes a map as an Open Orienteering Mapper file of a format and returns the bytes
    /// (`WriteMap(Map, Stream, string, MapFileFormat)`). `filename` places the relative paths of the templates.
    pub fn write_map_to_bytes(map: &'a Map, filename: &str, file_format: MapFileFormat) -> OcadResult<Vec<u8>> {
        let mut export = OpenMapperExport {
            map,
            file_format,
            filename: filename.to_string(),
            w: XmlWriter::new(file_format.sub_kind == OpenMapperSubKind::XMap),
            symdef_to_id: HashMap::new(),
            symdef_to_circle_cut_id: HashMap::new(),
            color_to_id: HashMap::new(),
            template_refs: Vec::new(),
            error: None,
        };
        export.write_map_element();
        match export.error {
            Some(message) => Err(OcadFileFormatException::new(&message)),
            None => Ok(export.w.into_string().into_bytes()),
        }
    }

    /// The version of the format.
    fn version(&self) -> i32 {
        self.file_format.version
    }

    /// Records the first problem.
    fn fail(&mut self, message: String) {
        if self.error.is_none() {
            self.error = Some(message);
        }
    }

    /// The root element (`WriteMapElement`).
    fn write_map_element(&mut self) {
        self.w.start_element("map");
        self.w.attribute("xmlns", "http://openorienteering.org/apps/mapper/xml/v2");
        self.w.attribute_i32("version", self.version());

        self.write_notes_element();
        self.write_georeferencing_element();
        self.write_colors_element();

        self.w.start_element("barrier");
        self.w.attribute("version", "6");
        self.w.attribute("required", "0.6.0");

        self.write_symbols_element();
        self.write_parts_element();
        self.write_templates_element();
        self.write_view_element();
        self.write_print_element();

        self.w.end_element(); // </barrier>
        self.w.end_element(); // </map>
    }

    /// The notes: the file information with `\n` line ends (`WriteNotesElement`).
    fn write_notes_element(&mut self) {
        let notes = self.map.file_information().unwrap_or("").replace("\r\n", "\n");
        self.w.start_element("notes");
        self.w.string(&notes);
        self.w.full_end_element();
    }

    /// The georeferencing (`WriteGeoreferencingElement`).
    fn write_georeferencing_element(&mut self) {
        let map = self.map;
        let mut georef = OpenMapperGeoreferencing {
            scale: f64::from(map.map_scale()),
            grid_scale: 1.0,
            grid_ref_system: ReferenceSystem::Local,
            ..OpenMapperGeoreferencing::default()
        };

        let rw = map.real_world_coords();
        if rw.real_world_on {
            let zone = rw.real_world_grid_and_zone();

            georef.declination = rw.real_world_angle;
            georef.grivation = rw.real_world_angle;
            georef.grid_scale = rw.grid_scale_factor;
            georef.grid_ref_x = rw.real_world_offset_x;
            georef.grid_ref_y = rw.real_world_offset_y;

            if (-2060..=-2001).contains(&zone) || (2001..=2060).contains(&zone) {
                // UTM coordinate system.
                georef.grid_ref_system = ReferenceSystem::Utm;
                let utm_zone = zone.abs() - 2000;
                let utm_south = zone < 0;
                georef.grid_ref_parameter = format!("{utm_zone} {}", if utm_south { "S" } else { "N" });
                georef.grid_ref_spec_language = "PROJ.4".to_string();
                georef.grid_ref_spec = format!("+proj=utm +datum=WGS84 +zone={utm_zone}");
                if utm_south {
                    georef.grid_ref_spec.push_str(" +south");
                }
            } else if rw.epsg() != 0 {
                // EPSG coordinate system.
                georef.grid_ref_system = ReferenceSystem::Epsg;
                georef.grid_ref_parameter = rw.epsg().to_string();
                georef.grid_ref_spec_language = "PROJ.4".to_string();
                georef.grid_ref_spec = format!("+init=epsg:{}", rw.epsg());
            } else if let Some(proj4) = rw.proj4_string() {
                georef.grid_ref_system = ReferenceSystem::Proj4;
                georef.grid_ref_parameter = String::new();
                georef.grid_ref_spec_language = "PROJ.4".to_string();
                georef.grid_ref_spec = proj4.to_string();
            }
        }

        georef.write_to_xml(&mut self.w);
    }

    /// Whether a color is the registration black of the last position of the color table.
    fn is_registration_black(colors: &[Arc<SymColor>], i: usize) -> bool {
        if i + 1 != colors.len() {
            return false;
        }
        colors[i].cmyk_color().is_some_and(|c| c.cyan == 1.0 && c.magenta == 1.0 && c.yellow == 1.0 && c.black == 1.0)
    }

    /// The colors, in reverse order; the registration black is not written (`WriteColorsElement`).
    fn write_colors_element(&mut self) {
        let colors = self.map.all_colors();
        let count = (0..colors.len()).filter(|&i| !Self::is_registration_black(&colors, i)).count();

        self.w.start_element("colors");
        self.w.attribute_i32("count", count as i32);

        for i in (0..colors.len()).rev() {
            let color = &colors[i];
            let key = Arc::as_ptr(color) as usize;
            if Self::is_registration_black(&colors, i) {
                // Open Orienteering Mapper uses -900 as the special registration black, not written to the file.
                self.color_to_id.insert(key, OpenMapperColor::REGISTRATION_BLACK_ID);
            } else {
                let id = (colors.len() - 1 - i) as i32;
                self.color_to_id.insert(key, id);

                let cmyk = color.cmyk_color();
                let om_color = OpenMapperColor {
                    priority: id,
                    name: color.name().unwrap_or("").to_string(),
                    c: cmyk.map_or(0.0, |c| c.cyan),
                    m: cmyk.map_or(0.0, |c| c.magenta),
                    y: cmyk.map_or(0.0, |c| c.yellow),
                    k: cmyk.map_or(0.0, |c| c.black),
                    opacity: cmyk.map_or(1.0, |c| c.alpha),
                    // Knockout is the opposite of overprint.
                    knockout: !color.overprint(),
                };
                om_color.write_to_xml(&mut self.w);
            }
        }

        self.w.end_element(); // </colors>
    }

    /// The id of a color, -1 for none (`IdFromSymColor`).
    fn id_from_sym_color(&mut self, color: Option<&Arc<SymColor>>) -> i32 {
        match color {
            None => -1,
            Some(c) => match self.color_to_id.get(&(Arc::as_ptr(c) as usize)) {
                Some(&id) => id,
                None => {
                    self.fail(format!("The color {:?} is not in the color table of the map.", c.name()));
                    -1
                }
            },
        }
    }

    /// The id of a definition, -1 for none or unknown (`IdFromSymDef`).
    fn id_from_sym_def(&self, id: Option<SymDefId>) -> i32 {
        id.and_then(|i| self.symdef_to_id.get(&i).copied()).unwrap_or(-1)
    }

    /// The id of the cut circle definition of a definition, -1 for none (`CutCircleIdFromSymDef`).
    fn cut_circle_id_from_sym_def(&self, id: SymDefId) -> i32 {
        self.symdef_to_circle_cut_id.get(&id).copied().unwrap_or(-1)
    }

    /// The symbol definitions (`WriteSymbolsElement`).
    fn write_symbols_element(&mut self) {
        let map = self.map;
        // Graphics definitions and image definitions are not written to the file.
        let symdefs: Vec<&SymDefHandle> = map
            .all_symdefs()
            .iter()
            .filter(|d| !matches!(d, SymDefHandle::Graphics(_) | SymDefHandle::Image(_)))
            .collect();

        let cut_circles: Vec<bool> = symdefs.iter().map(|d| self.requires_cut_circle_symbol(d)).collect();
        let count = symdefs.len() + cut_circles.iter().filter(|&&b| b).count();

        self.w.start_element("symbols");
        self.w.attribute_i32("count", count as i32);

        // The ids of all must be known first: for example, for the references to border symbols of areas.
        for (i, d) in symdefs.iter().enumerate() {
            self.symdef_to_id.insert(d.sym_def().id(), i as i32);
        }

        for (i, d) in symdefs.iter().enumerate() {
            self.write_symbol_element(d, i as i32);
        }

        // The additional symbols for the cut circles; see `requires_cut_circle_symbol`.
        let mut current_id = symdefs.len() as i32;
        for (d, &needed) in symdefs.iter().zip(&cut_circles) {
            if needed {
                self.symdef_to_circle_cut_id.insert(d.sym_def().id(), current_id);
                self.write_cut_circle_symbol(d, current_id);
                current_id += 1;
            }
        }

        self.w.end_element(); // </symbols>
    }

    /// One definition (`WriteSymbolElement`).
    fn write_symbol_element(&mut self, handle: &SymDefHandle, id: i32) {
        let map = self.map;
        if let SymDefHandle::Area(d) = handle
            && let Some(area) = Arc::clone(d).into_area_sym_def()
            && area.border_symdef().is_some()
        {
            // An area symbol with a border must be written as a combined symbol: this can never occur when
            // reading a file, but it can occur when writing the map symbol of the temporary construction.
            self.write_area_with_border_symbol_element(&area, id);
            return;
        }

        let sym_def = handle.sym_def();
        self.w.start_element("symbol");
        self.w.attribute_i32("type", symbol_type(handle));
        self.w.attribute_i32("id", id);
        self.w.attribute("code", sym_def.symbol_id());
        self.w.attribute("name", sym_def.name());

        if !map.is_symdef_visible(handle) {
            self.w.attribute_bool("is_hidden", true);
        }

        match handle {
            SymDefHandle::Point(d) => self.write_point_symbol_element(d),
            SymDefHandle::Line(d) => match Arc::clone(d).into_line_sym_def() {
                Some(line) => self.write_line_symbol_element(&line),
                None => self.write_combo_symbol_element(d.combo_component_ids()),
            },
            SymDefHandle::Area(d) => match Arc::clone(d).into_area_sym_def() {
                Some(area) => self.write_area_symbol_element(&area),
                None => self.write_combo_symbol_element(d.combo_component_ids()),
            },
            SymDefHandle::Text(d) => self.write_text_symbol_element(d),
            // A rectangle definition cannot be exported: an empty symbol of type 0.
            _ => {}
        }

        self.w.end_element();
    }

    /// An area definition with a border, as a combined symbol of the area (private) and the border
    /// (`WriteAreaWithBorderSymbolElement`).
    fn write_area_with_border_symbol_element(&mut self, sym_def: &Arc<AreaSymDef>, id: i32) {
        let border_id = self.id_from_sym_def(sym_def.border_symdef().map(|b| b.id()));

        self.w.start_element("symbol");
        self.w.attribute_i32("type", 16); // a combined symbol.
        self.w.attribute_i32("id", id);
        self.w.attribute("code", sym_def.symbol_id());
        self.w.attribute("name", sym_def.name());

        self.w.start_element("combined_symbol");

        // The first part is the main symbol.
        self.w.start_element("part");
        self.w.attribute_bool("private", true);

        self.w.start_element("symbol");
        self.w.attribute_i32("type", 4); // an area symbol.
        self.w.attribute("code", sym_def.symbol_id());
        self.w.attribute("name", sym_def.name());

        self.write_area_symbol_element(sym_def);

        self.w.end_element(); // </symbol>
        self.w.end_element(); // </part>

        // The second part is the border symbol.
        self.w.start_element("part");
        self.w.attribute_i32("symbol", border_id);
        self.w.end_element(); // </part>

        self.w.end_element(); // </combined_symbol>
        self.w.end_element(); // </symbol>
    }

    /// Whether a point definition needs the extra line symbol for cut circles. Open Orienteering Mapper does not
    /// support point objects with a cut circle, which Purple Pen uses for the control circles with gaps; they are
    /// written as Bezier curves with a special line symbol. This is done only for a point definition that is a
    /// circle or several, all with center 0,0 and the same width and color, of which an object has gaps
    /// (`RequiresCutCircleSymbol`).
    fn requires_cut_circle_symbol(&self, handle: &SymDefHandle) -> bool {
        let SymDefHandle::Point(point) = handle else {
            return false;
        };

        let parts = point.glyph().get_parts();
        if parts.is_empty() {
            return false;
        }
        let first = &parts[0];
        for part in parts {
            if part.kind != GlyphPartKind::Circle {
                return false;
            }
            if part.point.x != 0.0 || part.point.y != 0.0 {
                return false;
            }
            if first.line_width != part.line_width || !Arc::ptr_eq(&first.color, &part.color) {
                return false;
            }
        }

        // Is there an object with gaps?
        self.map.symbols_of(handle).iter().any(|sym| {
            sym.as_any()
                .and_then(|a| a.downcast_ref::<PointSymbol>())
                .is_some_and(|p| p.gaps().is_some_and(|g| !g.is_empty()))
        })
    }

    /// The extra line definition of a cut circle (`WriteCutCircleSymbol`).
    fn write_cut_circle_symbol(&mut self, handle: &SymDefHandle, id: i32) {
        let SymDefHandle::Point(point) = handle else {
            return;
        };
        let map = self.map;
        let part = &point.glyph().get_parts()[0];

        let line_symbol = OpenMapperLineSymbol {
            color: self.id_from_sym_color(Some(&part.color)),
            line_width: int_distance(part.line_width),
            join_style: export_join_style(LineJoinMode::Round),
            cap_style: export_cap_style(LineCapMode::Flat),
            dashed: false,
            ..OpenMapperLineSymbol::default()
        };

        self.w.start_element("symbol");
        self.w.attribute_i32("type", 2); // a line.
        self.w.attribute_i32("id", id);
        self.w.attribute("code", &format!("{}.1", point.symbol_id()));
        self.w.attribute("name", point.name());

        if !map.is_symdef_visible(handle) {
            self.w.attribute_bool("is_hidden", true);
        }

        line_symbol.write_start_element_to_xml(&mut self.w, self.file_format.version);
        self.w.end_element(); // </line_symbol>
        self.w.end_element(); // </symbol>
    }

    /// A point definition (`WritePointSymbolElement`).
    fn write_point_symbol_element(&mut self, sym_def: &PointSymDef) {
        self.write_glyph(sym_def.glyph(), sym_def.allow_rotation());
    }

    /// A line definition (`WriteLineSymbolElement`).
    fn write_line_symbol_element(&mut self, sym_def: &LineSymDef) {
        let mut left_border: Option<OpenMapperBorder> = None;
        let mut right_border: Option<OpenMapperBorder> = None;
        let (mut start_glyph, mut mid_glyph, mut end_glyph, mut dash_glyph) = (None, None, None, None);

        let mut line = OpenMapperLineSymbol {
            color: self.id_from_sym_color(sym_def.line_color()),
            line_width: int_distance(sym_def.line_thickness()),
            join_style: export_join_style(sym_def.main_line_join()),
            cap_style: export_cap_style(sym_def.main_line_cap()),
            dashed: sym_def.is_dashed(),
            ..OpenMapperLineSymbol::default()
        };
        if sym_def.is_dashed() {
            let dash_info = sym_def.dashes();
            let middle_gaps = dash_info.secondary_middle_gaps;

            line.dash_length = int_distance(
                (dash_info.dash_length - dash_info.secondary_middle_length * middle_gaps as f32)
                    / (middle_gaps + 1) as f32,
            );
            line.break_length = int_distance(dash_info.gap_length);
            line.dashes_in_group = middle_gaps + 1;
            line.in_group_break_length = int_distance(dash_info.secondary_middle_length);

            if dash_info.first_dash_length < dash_info.dash_length * 0.75f32
                && dash_info.last_dash_length < dash_info.dash_length * 0.75f32
            {
                line.half_outer_dashes = true;
            }
        }

        if sym_def.is_shortened() {
            let short_info = sym_def.shortening();
            line.start_offset = int_distance(short_info.shorten_beginning);
            line.end_offset = int_distance(short_info.shorten_end);
            if short_info.pointy_ends {
                line.cap_style = 3;
                line.pointed_cap_length =
                    int_distance((short_info.shorten_beginning + short_info.shorten_end) / 2.0f32);
            }
        }

        if sym_def.is_double_line() {
            let d = sym_def.double_lines();
            let mut left = OpenMapperBorder::default();
            let mut right = OpenMapperBorder::default();

            left.color = self.id_from_sym_color(d.double_left_color.as_ref());
            right.color = self.id_from_sym_color(d.double_right_color.as_ref());
            left.width = int_distance(d.double_left_width);
            right.width = int_distance(d.double_right_width);
            left.shift = int_distance(d.double_thick - sym_def.line_thickness() + d.double_left_width / 2.0f32);
            right.shift = int_distance(d.double_thick - sym_def.line_thickness() + d.double_right_width / 2.0f32);

            if !sym_def.is_dashed() && d.double_left_dashed {
                left.dashed = true;
                left.dash_length = int_distance(d.double_dashes.dash_length);
                left.break_length = int_distance(d.double_dashes.gap_length);
            }
            if !sym_def.is_dashed() && d.double_right_dashed {
                right.dashed = true;
                right.dash_length = int_distance(d.double_dashes.dash_length);
                right.break_length = int_distance(d.double_dashes.gap_length);
            }

            // When the right border is the same as the left, only one is written.
            let same = right == left;
            left_border = Some(left);
            right_border = if same { None } else { Some(right) };
        }

        line.scale_dash_symbol = true;

        if let Some(glyphs) = sym_def.glyphs() {
            for info in &glyphs {
                match info.location {
                    GlyphLocation::Start => start_glyph = Some(info.glyph.clone()),
                    GlyphLocation::End => end_glyph = Some(info.glyph.clone()),
                    GlyphLocation::Corners | GlyphLocation::DashPoints => {
                        dash_glyph = Some(info.glyph.clone());
                        line.suppress_dash_symbol_at_ends = false;
                        line.scale_dash_symbol = !info.no_scale_at_corners;
                    }
                    GlyphLocation::CornersIgnoreEnds | GlyphLocation::DashPointsIgnoreEnds => {
                        dash_glyph = Some(info.glyph.clone());
                        line.suppress_dash_symbol_at_ends = true;
                        line.scale_dash_symbol = !info.no_scale_at_corners;
                    }
                    GlyphLocation::DashCenters => {
                        mid_glyph = Some(info.glyph.clone());
                        line.mid_symbols_per_spot = info.number;
                        line.mid_symbol_distance = int_distance(info.spacing);
                        line.mid_symbol_placement = 1;
                    }
                    GlyphLocation::GapCenters => {
                        mid_glyph = Some(info.glyph.clone());
                        line.mid_symbols_per_spot = info.number;
                        line.mid_symbol_distance = int_distance(info.spacing);
                        line.mid_symbol_placement = 2;
                    }
                    GlyphLocation::Spaced => {
                        mid_glyph = Some(info.glyph.clone());
                        line.show_at_least_one_symbol = info.minimum > 0;
                        line.mid_symbols_per_spot = info.number;
                        line.mid_symbol_distance = int_distance(info.spacing);
                        line.segment_length = int_distance(info.distance - ((info.number - 1) as f32 * info.spacing));
                        line.end_length =
                            int_distance(info.first_distance - ((info.number - 1) as f32 * (info.spacing / 2.0f32)));
                    }
                    // Not handled by the C# exporter either.
                    GlyphLocation::SpacedOffset | GlyphLocation::SpacedDecrease => {}
                }
            }
        }

        // All the data structures are accumulated; now they are written.
        line.write_start_element_to_xml(&mut self.w, self.file_format.version);

        if let Some(g) = &start_glyph {
            self.write_line_glyph(g, "start_symbol", "Start symbol");
        }
        if let Some(g) = &mid_glyph {
            self.write_line_glyph(g, "mid_symbol", "Mid symbol");
        }
        if let Some(g) = &end_glyph {
            self.write_line_glyph(g, "end_symbol", "End symbol");
        }
        if let Some(g) = &dash_glyph {
            self.write_line_glyph(g, "dash_symbol", "Dash symbol");
        }

        if let Some(left) = &left_border {
            self.w.start_element("borders");
            left.write_to_xml(&mut self.w);
            if let Some(right) = &right_border {
                right.write_to_xml(&mut self.w);
            }
            self.w.end_element(); // </borders>
        }

        self.w.end_element(); // </line_symbol>
    }

    /// A glyph of a line, as a point symbol inside an element of the line (`WriteLineGlyph`).
    fn write_line_glyph(&mut self, glyph: &Glyph, element_name: &str, symbol_name: &str) {
        self.w.start_element(element_name);

        self.w.start_element("symbol");
        self.w.attribute_i32("type", 1);
        self.w.attribute("code", "");
        self.w.attribute("name", symbol_name);

        self.write_glyph(glyph, true);

        self.w.end_element(); // </symbol>
        self.w.end_element(); // </elementName>
    }

    /// An area definition (`WriteAreaSymbolElement`).
    fn write_area_symbol_element(&mut self, sym_def: &AreaSymDef) {
        let mut patterns: Vec<OpenMapperPattern> = Vec::new();
        // The glyphs of the patterns, in the order of the patterns; `None` for a hatching.
        let mut glyphs: Vec<Option<Glyph>> = Vec::new();

        let area = OpenMapperAreaSymbol { inner_color: self.id_from_sym_color(sym_def.fill_color()) };

        if sym_def.has_hatching() || sym_def.has_pattern() {
            for hatch in sym_def.get_hatchings() {
                let mut pattern = OpenMapperPattern {
                    pattern_type: 1, // hatching.
                    color: self.id_from_sym_color(Some(&hatch.hatch_color)),
                    line_width: int_distance(hatch.hatch_width),
                    line_spacing: int_distance(hatch.hatch_spacing),
                    angle: export_rotation(hatch.hatch_angle),
                    line_offset: -int_distance(hatch.hatch_offset),
                    rotatable: hatch.hatch_rotate_mode != RotateMode::Never,
                    ..OpenMapperPattern::default()
                };

                // Oddly, Open Orienteering Mapper inverts the hatch offset for angles of 180 or more.
                if hatch.hatch_angle >= 179.999f32 {
                    pattern.line_offset = -pattern.line_offset;
                }

                patterns.push(pattern);
                glyphs.push(None);
            }

            for info in sym_def.get_patterns() {
                let mut pattern = OpenMapperPattern {
                    pattern_type: 2,
                    point_distance: int_distance(info.pattern_width),
                    line_spacing: int_distance(info.pattern_height),
                    angle: export_rotation(info.pattern_angle),
                    offset_along_line: -int_distance(info.pattern_offset_x),
                    line_offset: -int_distance(info.pattern_offset_y),
                    rotatable: info.pattern_rotate_mode != RotateMode::Never,
                    ..OpenMapperPattern::default()
                };
                let angle = info.pattern_angle;

                // Oddly, Open Orienteering Mapper inverts the hatch offset for angles of 180 or more.
                if angle >= 179.999f32 {
                    pattern.line_offset = -pattern.line_offset;
                }

                // And similarly for the offset along the line.
                if angle >= 90.001f32 && f64::from(angle) <= 270.001 {
                    pattern.offset_along_line = -pattern.offset_along_line;
                }

                // Really weird: the angles directly at 0 and 180 do strange things also.
                if (angle >= 179.999f32 && f64::from(angle) <= 180.001)
                    || (-0.001f32..=0.001f32).contains(&angle)
                    || (359.999f32..=360.001f32).contains(&angle)
                {
                    pattern.offset_along_line = -pattern.offset_along_line;
                }

                pattern.no_clipping = match info.pattern_fill_mode {
                    PatternFillMode::Clip => 0,
                    PatternFillMode::CompletelyInside => 1,
                    PatternFillMode::CenterInside => 2,
                    PatternFillMode::PartiallyInside => 3,
                };

                // Offset rows are not handled (as in C#): they would need a second pattern with the same glyph,
                // twice the line spacing and a changed offset along the line.

                patterns.push(pattern);
                glyphs.push(Some(info.pattern_glyph.clone()));
            }
        }

        // All the data structures are accumulated; now they are written.
        area.write_start_element_to_xml(&mut self.w, self.file_format.version);

        if patterns.is_empty() {
            self.w.attribute_i32("patterns", 0);
        } else {
            self.w.attribute_i32("patterns", patterns.len() as i32);
            for (pattern, glyph) in patterns.iter().zip(&glyphs) {
                pattern.write_start_element_to_xml(&mut self.w);

                if let Some(glyph) = glyph {
                    self.w.start_element("symbol");
                    self.w.attribute_i32("type", 1);
                    self.w.attribute("code", "");
                    self.w.attribute("name", "1");
                    self.write_glyph(glyph, true);
                    self.w.end_element(); // </symbol>
                }

                self.w.end_element(); // </pattern>
            }
        }

        self.w.end_element(); // </area_symbol>
    }

    /// A text definition (`WriteTextSymbolElement`).
    fn write_text_symbol_element(&mut self, sym_def: &TextSymDef) {
        let effects = sym_def.text_effects();
        // The font size stands in for the recommended line spacing when the metrics are not available.
        let recommended_line_spacing = match self.map.text_metrics_provider().get_text_face_metrics(
            sym_def.font_name(),
            sym_def.font_em_height(),
            effects,
        ) {
            Ok(metrics) => metrics.recommended_line_spacing(),
            Err(_) => sym_def.font_em_height(),
        };

        let mut text = OpenMapperTextSymbol {
            font_family: sym_def.font_name().to_string(),
            font_size: int_distance(sym_def.font_em_height()),
            font_bold: effects.contains(TextEffects::BOLD),
            font_italic: effects.contains(TextEffects::ITALIC),
            font_underline: effects.contains(TextEffects::UNDERLINE),
            color: self.id_from_sym_color(sym_def.font_color()),
            line_spacing: sym_def.line_spacing() / recommended_line_spacing,
            para_spacing: int_distance(sym_def.para_spacing()),
            char_spacing: sym_def.char_spacing(),
            ..OpenMapperTextSymbol::default()
        };
        if let Some(tabs) = sym_def.tabs().filter(|t| !t.is_empty()) {
            text.tab_stops = Some(tabs.iter().map(|&t| int_distance(t)).collect());
        }

        let framing = sym_def.framing();
        match framing.framing_style {
            FramingStyle::Line => {
                text.framing = true;
                text.framing_mode = 1;
                text.framing_color = self.id_from_sym_color(framing.framing_color.as_ref());
                text.framing_line_half_width = int_distance(framing.line_width);
            }
            FramingStyle::Shadow => {
                text.framing = true;
                text.framing_mode = 2;
                text.framing_color = self.id_from_sym_color(framing.framing_color.as_ref());
                text.shadow_x_offset = int_distance(framing.shadow_x);
                text.shadow_y_offset = -int_distance(framing.shadow_y);
            }
            FramingStyle::None | FramingStyle::Rectangle => {}
        }

        let underline = sym_def.underline();
        if underline.underline_on {
            text.line_below = true;
            text.line_below_color = self.id_from_sym_color(underline.underline_color.as_ref());
            text.line_below_distance = int_distance(underline.underline_distance);
            text.line_below_width = int_distance(underline.underline_width);
            text.para_spacing -= text.line_below_distance + text.line_below_width;
        }

        text.write_to_xml(&mut self.w, self.file_format.version);
    }

    /// A combined definition: its parts are references to other definitions (`WriteComboSymbolElement`).
    fn write_combo_symbol_element(&mut self, components: Option<Vec<SymDefId>>) {
        let components = components.unwrap_or_default();
        self.w.start_element("combined_symbol");
        self.w.attribute_i32("parts", components.len() as i32);

        for component in components {
            self.w.start_element("part");
            self.w.attribute_i32("symbol", self.id_from_sym_def(Some(component)));
            self.w.end_element();
        }

        self.w.end_element(); // </combined_symbol>
    }

    /// A glyph as a point symbol: a circle at the origin becomes the point symbol itself, the other parts are
    /// elements (`WriteGlyph`).
    fn write_glyph(&mut self, glyph: &Glyph, allow_rotation: bool) {
        let mut parts: Vec<&GlyphPart> = glyph.get_parts().iter().collect();

        // A circle or filled circle at 0,0 becomes part of the point symbol; otherwise one with no color and
        // no width is used.
        let mut header: Option<OpenMapperPointSymbol> = None;
        if let Some(i) = parts.iter().position(|p| {
            (p.kind == GlyphPartKind::Circle || p.kind == GlyphPartKind::FilledCircle)
                && p.point.x == 0.0
                && p.point.y == 0.0
        }) {
            let part = parts.remove(i);
            header = Some(self.point_symbol_from_glyph_part(part));
        }
        let mut header = header.unwrap_or(OpenMapperPointSymbol {
            is_rotatable: false,
            inner_radius: 1000, // it does not matter what this is.
            inner_color: -1,
            outer_width: 0,
            outer_color: -1,
        });
        header.is_rotatable = allow_rotation;

        header.write_start_element_to_xml(&mut self.w, self.file_format.version);

        if !parts.is_empty() {
            self.w.attribute_i32("elements", parts.len() as i32);
            for part in &parts {
                self.write_glyph_part_as_element(part);
            }
        }

        self.w.end_element(); // </point_symbol>
    }

    /// One part of a glyph as an element of the point symbol (`WriteGlyphPartAsElement`).
    fn write_glyph_part_as_element(&mut self, part: &GlyphPart) {
        let version = self.version();
        let (symbol_type, object_type, coord_list, symbol) = match part.kind {
            GlyphPartKind::Circle | GlyphPartKind::FilledCircle => (
                1,
                0,
                coord_list_from_point(part.point),
                crate::openmapper::format::OpenMapperSymbol::Point(self.point_symbol_from_glyph_part(part)),
            ),
            GlyphPartKind::Line => (
                2,
                1,
                OpenMapperCoordList::new(part.path.as_ref().map(coords_from_sym_path).unwrap_or_default()),
                crate::openmapper::format::OpenMapperSymbol::Line(OpenMapperLineSymbol {
                    color: self.id_from_sym_color(Some(&part.color)),
                    line_width: int_distance(part.line_width),
                    join_style: export_join_style(part.line_join),
                    cap_style: export_cap_style(part.line_cap),
                    dashed: false,
                    ..OpenMapperLineSymbol::default()
                }),
            ),
            GlyphPartKind::Area => (
                4,
                1,
                OpenMapperCoordList::new(
                    part.area_path.as_ref().map(coords_from_sym_path_with_holes).unwrap_or_default(),
                ),
                crate::openmapper::format::OpenMapperSymbol::Area(OpenMapperAreaSymbol {
                    inner_color: self.id_from_sym_color(Some(&part.color)),
                }),
            ),
        };

        self.w.start_element("element");

        self.w.start_element("symbol");
        self.w.attribute_i32("type", symbol_type);
        self.w.attribute("code", "");

        symbol.write_start_element_to_xml(&mut self.w, version);
        self.w.end_element(); // the symbol element of the glyph part

        self.w.end_element(); // </symbol>

        self.w.start_element("object");
        self.w.attribute_i32("type", object_type);
        coord_list.write_to_xml(&mut self.w, text_form(self.file_format));
        self.w.end_element(); // </object>

        self.w.end_element(); // </element>
    }

    /// The point symbol of a circle or filled circle of a glyph (`OpenMapperPointSymbolFromGlyphPart`).
    fn point_symbol_from_glyph_part(&mut self, part: &GlyphPart) -> OpenMapperPointSymbol {
        if part.kind == GlyphPartKind::Circle {
            OpenMapperPointSymbol {
                is_rotatable: false,
                inner_color: -1,
                inner_radius: int_distance((part.circle_diam / 2.0f32 - part.line_width).max(0.0)),
                outer_color: self.id_from_sym_color(Some(&part.color)),
                outer_width: int_distance(part.line_width),
            }
        } else {
            OpenMapperPointSymbol {
                is_rotatable: false,
                inner_color: self.id_from_sym_color(Some(&part.color)),
                inner_radius: int_distance(part.circle_diam / 2.0f32),
                outer_color: -1,
                outer_width: 0,
            }
        }
    }

    /// The view, with the default values for the grid and the view, since the map has neither
    /// (`WriteViewElement`).
    fn write_view_element(&mut self) {
        let map = self.map;
        let mut view = OpenMapperView {
            grid_color: "#646464".to_string(),
            grid_display: 0,
            grid_alignment: 0,
            grid_additional_rotation: 0.0,
            grid_unit: 1,
            grid_h_spacing: 500.0,
            grid_v_spacing: 500.0,
            grid_h_offset: 0.0,
            grid_v_offset: 0.0,
            grid_snapping_enabled: true,
            // The view parameters are not stored.
            map_zoom: 1.0,
            map_rotation: 0.0,
            map_x_position: 0,
            map_y_position: 0,
            // The map is always fully visible.
            map_opacity: 1.0,
            map_visible: true,
            ..OpenMapperView::default()
        };

        // The visibility of the templates.
        let templates = map.templates();
        if !templates.is_empty() {
            view.template_visibilities = Some(
                templates
                    .iter()
                    .enumerate()
                    .map(|(i, t)| TemplateVisibility {
                        template_ref: self.template_refs.get(i).copied().unwrap_or(0),
                        template_opacity: 1.0,
                        template_visible: t.visible,
                    })
                    .collect(),
            );
        }

        view.write_to_xml(&mut self.w);
    }

    /// The print settings, with defaults for the page (`WritePrintElement`).
    fn write_print_element(&mut self) {
        let map = self.map;
        let area = map.print_area();
        let print = OpenMapperPrint {
            mode: "vector".to_string(),
            resolution: 600.0,
            paper_size: "Letter".to_string(),
            orientation_landscape: false,
            h_overlap: 5.0,
            v_overlap: 5.0,
            dimension_width: 279.400f32,
            page_rect_width: 279.400f32,
            dimension_height: 215.900f32,
            page_rect_height: 215.900f32,
            page_rect_left: 0.0,
            page_rect_top: 0.0,
            print_area_left: area.x,
            print_area_top: -area.y,
            print_area_width: area.width,
            print_area_height: area.height,
            scale: map.print_scale(),
            ..OpenMapperPrint::default()
        };
        print.write_to_xml(&mut self.w);
    }

    /// The templates: first those below the map, then those above, each in reverse order
    /// (`WriteTemplatesElement`).
    fn write_templates_element(&mut self) {
        let map = self.map;
        let templates = map.templates();
        let count_below_map = templates.iter().filter(|t| !t.draw_above_map).count();

        self.w.start_element("templates");
        self.w.attribute_i32("count", templates.len() as i32);
        self.w.attribute_i32("first_front_template", count_below_map as i32);

        self.template_refs = vec![0; templates.len()];
        let mut ref_id = 0;

        for above in [false, true] {
            for i in (0..templates.len()).rev() {
                if templates[i].draw_above_map == above {
                    self.write_template(&templates[i]);
                    self.template_refs[i] = ref_id; // the "ref id" for the view element.
                    ref_id += 1;
                }
            }
        }

        self.w.end_element(); // </templates>
    }

    /// One template (`WriteTemplate`).
    fn write_template(&mut self, info: &crate::map::TemplateInfo) {
        let absolute = info.absolute_file_name.clone().unwrap_or_default();
        let map_directory = match self.filename.rfind(['\\', '/']) {
            Some(i) => self.filename[..i].to_string(),
            None => String::new(),
        };

        let coord = coord_from_point(info.center_point);
        let mm_per_pixel = if info.dpi > 0.0 { 25.4f32 / info.dpi } else { 1.0 };
        let template = OpenMapperTemplate {
            open: true,
            name: absolute.rsplit(['\\', '/']).next().unwrap_or("").to_string(),
            path: absolute.clone(),
            rel_path: relative_path_to(&map_directory, &absolute),
            x: coord.x,
            y: coord.y,
            rotation: f64::from(export_rotation(info.angle)),
            scale_x: f64::from(mm_per_pixel * info.scale_x),
            scale_y: f64::from(mm_per_pixel * info.scale_y),
            ..OpenMapperTemplate::default()
        };

        template.write_to_xml(&mut self.w);
    }

    /// The parts: one part with all the objects (`WritePartsElement`).
    fn write_parts_element(&mut self) {
        self.w.start_element("parts");
        self.w.attribute_i32("count", 1);
        self.w.attribute_i32("current", 0);

        self.w.start_element("part");
        self.w.attribute("name", "default part");

        self.write_objects();

        self.w.end_element(); // </part>
        self.w.end_element(); // </parts>
    }

    /// The objects (`WriteObjects`).
    fn write_objects(&mut self) {
        let map = self.map;
        let symbols = map.all_symbols();

        self.w.start_element("objects");
        self.w.attribute_i32("count", symbols.len() as i32);
        for symbol in symbols {
            self.write_object(symbol.as_ref());
        }

        self.w.end_element(); // </objects>
    }

    /// One object; the kinds that are not point, line, area or text are not written (`WriteObject`).
    fn write_object(&mut self, symbol: &dyn Symbol) {
        let Some(any) = symbol.as_any() else {
            return;
        };
        if let Some(p) = any.downcast_ref::<PointSymbol>() {
            self.write_point_object(p);
        } else if let Some(l) = any.downcast_ref::<LineSymbol>() {
            self.write_line_object(l);
        } else if let Some(a) = any.downcast_ref::<AreaSymbol>() {
            self.write_area_object(a);
        } else if let Some(t) = any.downcast_ref::<TextSymbol>() {
            self.write_text_object(t);
        }
    }

    /// A point object (`WritePointObject`).
    fn write_point_object(&mut self, point: &PointSymbol) {
        let def_id = point.definition().sym_def().id();
        if point.gaps().is_some_and(|g| !g.is_empty()) && self.cut_circle_id_from_sym_def(def_id) >= 0 {
            self.write_cut_circle_point_object(point);
            return;
        }

        self.w.start_element("object");
        self.w.attribute_i32("type", 0);
        self.w.attribute_i32("symbol", self.id_from_sym_def(Some(def_id)));
        self.w.attribute_f32("rotation", export_rotation(point.rotation()));

        coord_list_from_point(point.location()).write_to_xml(&mut self.w, text_form(self.file_format));

        self.w.end_element(); // </object>
    }

    /// A cut circle as a series of Bezier curves with the extra line symbol (`WriteCutCirclePointObject`).
    fn write_cut_circle_point_object(&mut self, point: &PointSymbol) {
        let def_id = point.definition().sym_def().id();
        for path in self.cut_circles_paths(point) {
            self.w.start_element("object");
            self.w.attribute_i32("type", 1);
            self.w.attribute_i32("symbol", self.cut_circle_id_from_sym_def(def_id));

            OpenMapperCoordList::new(coords_from_sym_path(&path))
                .write_to_xml(&mut self.w, text_form(self.file_format));

            self.w.end_element(); // </object>
        }
    }

    /// The paths to draw for a point symbol that is cut (`GetCutCirclesPaths`).
    fn cut_circles_paths(&self, point: &PointSymbol) -> Vec<SymPath> {
        let mut paths = Vec::new();
        let SymDefHandle::Point(def) = point.definition() else {
            return paths;
        };
        let angle = point.rotation();
        let gaps = point.gaps().unwrap_or(&[]);

        for part in def.glyph().get_parts() {
            let radius = (part.circle_diam - part.line_width) / 2.0f32;
            let mut i = 1;
            while i < gaps.len() {
                let start_arc = angle + gaps[i];
                let end_arc = angle + if i == gaps.len() - 1 { gaps[0] } else { gaps[i + 1] };
                if let Ok(Some(path)) = SymPath::create_arc_path(
                    point.location(),
                    radius,
                    f64::from(map_angle(start_arc)),
                    f64::from(map_angle(end_arc - start_arc)),
                ) {
                    paths.push(path);
                }
                i += 2;
            }
        }
        paths
    }

    /// A line object (`WriteLineObject`).
    fn write_line_object(&mut self, line: &LineSymbol) {
        self.w.start_element("object");
        self.w.attribute_i32("type", 1);
        self.w.attribute_i32("symbol", self.id_from_sym_def(Some(line.definition().sym_def().id())));

        OpenMapperCoordList::new(coords_from_sym_path(LineLikeSymbol::path(line)))
            .write_to_xml(&mut self.w, text_form(self.file_format));

        self.w.end_element(); // </object>
    }

    /// An area object (`WriteAreaObject`).
    fn write_area_object(&mut self, area: &AreaSymbol) {
        self.w.start_element("object");
        self.w.attribute_i32("type", 1);
        self.w.attribute_i32("symbol", self.id_from_sym_def(Some(area.definition().sym_def().id())));

        OpenMapperCoordList::new(coords_from_sym_path_with_holes(&AreaLikeSymbol::path(area)))
            .write_to_xml(&mut self.w, text_form(self.file_format));

        self.w.start_element("pattern");
        self.w.attribute_f32("rotation", export_rotation(area.angle()));
        coord_from_point(area.rotation_center()).write_to_xml(&mut self.w);
        self.w.end_element(); // </pattern>

        self.w.end_element(); // </object>
    }

    /// A text object (`WriteTextObject`).
    fn write_text_object(&mut self, text: &TextSymbol) {
        let h_align = match Self::horizontal_alignment(text) {
            TextSymDefHorizAlignment::Center => 1,
            TextSymDefHorizAlignment::Right => 2,
            _ => 0,
        };
        let v_align = match Self::vertical_alignment(text) {
            TextSymDefVertAlignment::Baseline => 0,
            TextSymDefVertAlignment::Midpoint | TextSymDefVertAlignment::MidpointAllLines => 2,
            TextSymDefVertAlignment::Bottom | TextSymDefVertAlignment::BaselineLast => 3,
            _ => 1,
        };

        self.w.start_element("object");
        self.w.attribute_i32("type", 4);
        self.w.attribute_i32("symbol", self.id_from_sym_def(Some(text.definition().sym_def().id())));

        self.w.attribute_f32("rotation", export_rotation(text.rotation()));

        self.w.attribute_i32("h_align", h_align);
        self.w.attribute_i32("v_align", v_align);

        let coord_list = Self::text_symbol_coords(text);
        coord_list.write_to_xml(&mut self.w, text_form(self.file_format));

        if self.version() >= 9 && coord_list.coords.len() > 1 {
            // The size is in the second coordinate.
            OpenMapperSize::new(coord_list.coords[1].x, coord_list.coords[1].y).write_to_xml(&mut self.w);
        }

        self.w.element_string("text", &text.text().join("\n"));

        self.w.end_element(); // </object>
    }

    /// The coordinates of a text object: the location, or the center and the size of a formatted text
    /// (`GetTextSymbolCoords`).
    fn text_symbol_coords(text: &TextSymbol) -> OpenMapperCoordList {
        if text.width() == 0.0 {
            // Unformatted text.
            return coord_list_from_point(text.location());
        }

        // Formatted text.
        let width = text.width();
        let height = text.text_size().height;
        let mut location = text.location();
        let rotation = text.rotation();

        // The alignment moves the location to the center.
        match Self::horizontal_alignment(text) {
            TextSymDefHorizAlignment::Left => location = move_distance(location, width / 2.0f32, rotation),
            TextSymDefHorizAlignment::Right => location = move_distance(location, -width / 2.0f32, rotation),
            _ => {}
        }

        match Self::vertical_alignment(text) {
            TextSymDefVertAlignment::TopAscent | TextSymDefVertAlignment::Baseline => {
                location = move_distance(location, -height / 2.0f32, rotation + 90.0);
            }
            TextSymDefVertAlignment::BaselineLast => {
                location = move_distance(location, height / 2.0f32, rotation + 90.0);
            }
            _ => {}
        }

        OpenMapperCoordList::new(vec![coord_from_point(location), coord_from_point(PointF::new(width, -height))])
    }

    /// The horizontal alignment of a text object; never `Default` (`GetHorizontalAlignment`).
    fn horizontal_alignment(text: &TextSymbol) -> TextSymDefHorizAlignment {
        let mut align = text.horizontal_alignment();
        if align == TextSymDefHorizAlignment::Default {
            align = text.text_def().font_alignment();
        }
        if align == TextSymDefHorizAlignment::Default {
            align = TextSymDefHorizAlignment::Left;
        }
        align
    }

    /// The vertical alignment of a text object; never `Default` (`GetVerticalAlignment`).
    fn vertical_alignment(text: &TextSymbol) -> TextSymDefVertAlignment {
        let mut align = text.vertical_alignment();
        if align == TextSymDefVertAlignment::Default {
            align = text.text_def().vert_alignment();
        }
        if align == TextSymDefVertAlignment::Default {
            align = TextSymDefVertAlignment::TopAscent;
        }
        align
    }
}
