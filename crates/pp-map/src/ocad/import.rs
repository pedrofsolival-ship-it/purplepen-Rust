//! The OCAD importer (`OcadImport.cs`, batch 6 of phase 3): reads an OCAD file of version 6 to 12 or 2018 into a
//! [`Map`]: colors, symbols (definitions), objects (symbols), templates, scales, print area, real-world
//! coordinates, view settings, file information, layout objects and the version specifics.
//!
//! Differences from the C# class:
//!
//! - the text definitions and the text and bitmap objects are the real ones since batch 11b; the adjustments of
//!   their positions use the text metrics of the map (see [`crate::sym_def::FallbackTextFaceMetrics`] when it has
//!   none);
//! - the `#if DEBUG` exceptions of C# (an unknown object type, an unknown border symbol) follow the release
//!   behaviour: the element is ignored;
//! - a damaged file is an [`OcadFileFormatException`], never a panic, where C# may also throw an
//!   `IndexOutOfRangeException` (icons too short, color tables shorter than their count);
//! - the grid scale factor of the pseudo-Mercator grids (64000 and 65000) comes from
//!   [`crate::projection::calc_grid_scale_factor`] (batch 9); a projection error ends the read as the exception of
//!   C# does, except a point that cannot be projected, which gives a NaN factor as DotSpatial does
//!   ([`grid_scale_factor`]);
//! - the file name of a template is made absolute with the rules of `Path.GetFullPath` on Windows
//!   ([`full_path`]), on the current platform.

use super::binary::{FastBinaryReader, OcadFileFormatException, OcadResult, get_default_ocad_encoding};
use super::encryption::from_base64;
use super::format::{
    OCAD_COLOR_MAP_4_BIT, OcadCoord, OcadFileHeader, OcadFileInfo, OcadIndex, OcadIndexBlocks, OcadObject, OcadSetup,
    OcadStIndexBlocks, OcadSymbolBlocks, OcadSymbolHeader, ocad_color_map_8_bit, ocad_string_param as sp,
};
use super::lzw::LzwCompression;
use super::param_string::OcadParamString;
use super::symbols::{
    OcadAreaSymbol, OcadLineSymbol, OcadLineTextSymbol, OcadPointSymbol, OcadRectSymbol, OcadSymbol, OcadSymbolElt,
    OcadSymbolKind, OcadTextSymbol,
};
use crate::glyph::Glyph;
use crate::map::{Map, RealWorldCoords, TemplateInfo};
use crate::sym_def::{
    AreaSymDef, DashInfo, DoubleLineInfo, Framing, FramingStyle, GlyphInfo, GlyphLocation, GraphicsSymDef, HatchInfo,
    ImageSymDef, LineStyle, LineSymDef, PatternFillMode, PatternInfo, PointSymDef, PreferredSymbolKind,
    RectangleSymDef, RotateMode, ShortenInfo, SpacingMethod, SymDefHandle, SymDefId, TextFont, TextSymDef,
    TextSymDefHorizAlignment, TextSymDefVertAlignment, Underlining,
};
use crate::sym_path::{PointKind, SymPath, SymPathWithHoles};
use crate::symbol::{
    AreaSymbol, GraphicsAreaSymbol, GraphicsLineSymbol, ImageAreaSymbol, ImageBitmapSymbol, ImageLineSymbol,
    ImageTextSymbol, LineSymbol, LineTextSymbol, PointSymbol, RectangleSymbol, Symbol, TextSymbol,
};
use crate::toolbox_icon::ToolboxIcon;
use pp_dotnet::xml_convert::{double_parse_invariant, float_parse_invariant};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::color::Color;
use pp_graphics::errors::MapUsageException;
use pp_graphics::geometry::{PointF, RectangleF, SizeF, angle, distance_f, mm_from_points};
use pp_graphics::graphics_target::TextEffects;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::{SymColor, SymLayer};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// `Color.Transparent` of .NET.
const TRANSPARENT: Color = Color::from_argb(0, 255, 255, 255);
/// `Color.White` of .NET.
const WHITE: Color = Color::from_argb(255, 255, 255, 255);

/// Converts an error of the map model into an error of the import.
fn usage(e: MapUsageException) -> OcadFileFormatException {
    OcadFileFormatException::new(&e.message)
}

/// Converts OCAD coordinates (integers in units of 0.01 mm) to mm (`ToWorldDimensions`).
fn to_world_dimensions(ocad_dimen: i32) -> f32 {
    (f64::from(ocad_dimen) / 100.0) as f32
}

/// Converts an OCAD angle (0.1 degree) to degrees (`AngleToDegrees`).
fn angle_to_degrees(ocad_angle: i32) -> f32 {
    (ocad_angle % 3600) as f32 * 0.1
}

/// Moves the location of an OCAD text by a top adjustment (perpendicular to the text, up) and a left adjustment
/// (along the text), as `CreateTextSymbol` and `CreateTextImageObject` do (in double, each step rounded to float).
fn adjust_text_location(location: PointF, top_adjust: f32, left_adjust: f32, angle: f32) -> PointF {
    let (top, left, angle) = (f64::from(top_adjust), f64::from(left_adjust), f64::from(angle));
    let up = (angle + 90.0) / 360.0 * 2.0 * std::f64::consts::PI;
    let along = angle / 360.0 * 2.0 * std::f64::consts::PI;
    let mut location = location;
    location.y += (top * up.sin()) as f32;
    location.x += (top * up.cos()) as f32;
    location.y += (left * along.sin()) as f32;
    location.x += (left * along.cos()) as f32;
    location
}

/// The point of an OCAD coordinate (`PointFromOcadCoord`).
fn point_from_ocad_coord(coord: OcadCoord) -> PointF {
    PointF::new(to_world_dimensions(coord.x >> 8), to_world_dimensions(coord.y >> 8))
}

/// The kind of point of an OCAD coordinate (`PointKindFromOcadCoord`).
fn point_kind_from_ocad_coord(coord: OcadCoord) -> PointKind {
    if (coord.x & 3) != 0 {
        PointKind::BezierControl
    } else if (coord.y & 1) != 0 {
        PointKind::Corner
    } else if (coord.y & 8) != 0 {
        PointKind::Dash
    } else {
        PointKind::Normal
    }
}

/// Whether the coordinate starts a hole (`IsOcadCoordHoleStart`).
fn is_hole_start(coord: OcadCoord) -> bool {
    (coord.y & 2) != 0
}

/// Whether the coordinate is a Bezier control point (`IsOcadCoordBezierControl`).
fn is_bezier_control(coord: OcadCoord) -> bool {
    (coord.x & 3) != 0
}

/// Whether the coordinate starts a cut out of any line (`IsOcadCoordAnyCutOut`).
fn is_any_cut_out(coord: OcadCoord) -> bool {
    (coord.x & 0xC) != 0 || (coord.y & 4) != 0
}

/// The start/stop flags of a path segment from the cut out flags of its first coordinate
/// (`StartStopFlagsFromCoord`).
fn start_stop_flags_from_coord(coord: OcadCoord) -> u8 {
    let mut b = 0u8;
    if (coord.x & 4) != 0 {
        b |= SymPath::DOUBLE_LEFT_STARTSTOPFLAG;
    }
    if (coord.y & 4) != 0 {
        b |= SymPath::DOUBLE_RIGHT_STARTSTOPFLAG;
    }
    if (coord.x & 8) != 0 {
        b |= SymPath::MAIN_STARTSTOPFLAG;
    }
    b
}

/// The result of [`fix_ocad_coords`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedOcadCoords<'a> {
    /// The coordinates: borrowed (the argument itself, `Assert.AreSame` in the C# test) when nothing was wrong.
    pub coords: Cow<'a, [OcadCoord]>,
    /// The number of holes, when holes are allowed.
    pub num_holes: i32,
    /// Whether any coordinate has a cut out flag.
    pub any_cutouts: bool,
}

/// Fixes the coordinates of a path (`FixOcadCoords`, `internal` under `TEST` in C#): Bezier control points not
/// exactly two in a row, a path that starts or ends with control points, and holes where none are allowed.
/// Counts the holes and finds the cut outs.
pub fn fix_ocad_coords(coords: &[OcadCoord], allow_holes: bool) -> FixedOcadCoords<'_> {
    let mut found_problem = false;
    let mut num_bezier_controls = 0;
    let mut num_holes = 0;
    let mut any_cutouts = false;

    if coords.is_empty() {
        return FixedOcadCoords { coords: Cow::Borrowed(coords), num_holes, any_cutouts };
    }
    if is_bezier_control(coords[0]) {
        found_problem = true;
    }
    for (i, &coord) in coords.iter().enumerate() {
        if is_any_cut_out(coord) {
            any_cutouts = true;
        }
        if i >= 1 && is_hole_start(coord) {
            if is_bezier_control(coord) || num_bezier_controls != 0 {
                found_problem = true;
            }
            if !allow_holes {
                found_problem = true;
            } else {
                num_holes += 1;
            }
        }
        if is_bezier_control(coord) {
            num_bezier_controls += 1;
        } else {
            if num_bezier_controls != 0 && num_bezier_controls != 2 {
                found_problem = true;
            }
            num_bezier_controls = 0;
        }
    }
    if num_bezier_controls != 0 {
        found_problem = true;
    }
    if found_problem {
        FixedOcadCoords { coords: Cow::Owned(patch_up_ocad_coords(coords, allow_holes)), num_holes, any_cutouts }
    } else {
        FixedOcadCoords { coords: Cow::Borrowed(coords), num_holes, any_cutouts }
    }
}

/// Builds the fixed coordinates (`PatchUpOcadCoords`).
fn patch_up_ocad_coords(coords: &[OcadCoord], allow_holes: bool) -> Vec<OcadCoord> {
    let mut num_bezier_controls = 0usize;
    let mut at_start = true;
    let mut list: Vec<OcadCoord> = Vec::new();

    for &original in coords {
        let mut coord = original;
        if is_hole_start(coord) {
            if num_bezier_controls != 0 {
                list.truncate(list.len() - num_bezier_controls);
                num_bezier_controls = 0;
            }
            at_start = true;
            if !allow_holes {
                break;
            }
        }
        if is_bezier_control(coord) {
            if !at_start {
                num_bezier_controls += 1;
                list.push(coord);
            }
        } else {
            if num_bezier_controls != 0 && num_bezier_controls != 2 {
                list.truncate(list.len() - num_bezier_controls);
            }
            num_bezier_controls = 0;
            if at_start && !list.is_empty() {
                coord.y |= 2;
            }
            list.push(coord);
            at_start = false;
        }
    }
    if num_bezier_controls != 0 {
        list.truncate(list.len() - num_bezier_controls);
    }
    list
}

/// A path from coordinates, `None` when fewer than two remain after fixing (`CreateSymPath`).
fn create_sym_path(coords: &[OcadCoord]) -> OcadResult<Option<SymPath>> {
    let fixed = fix_ocad_coords(coords, false);
    let coords = fixed.coords.as_ref();
    if coords.len() < 2 {
        return Ok(None);
    }
    let points: Vec<PointF> = coords.iter().map(|c| point_from_ocad_coord(*c)).collect();
    let kinds: Vec<PointKind> = coords.iter().map(|c| point_kind_from_ocad_coord(*c)).collect();
    let flags: Option<Vec<u8>> =
        fixed.any_cutouts.then(|| coords[..coords.len() - 1].iter().map(|c| start_stop_flags_from_coord(*c)).collect());
    SymPath::with_flags_synthesized(&points, &kinds, flags.as_deref(), false).map(Some).map_err(usage)
}

/// A closed path with holes from coordinates, `None` when there is no main path (`CreateAreaSymPath`).
fn create_area_sym_path(coords: &[OcadCoord]) -> OcadResult<Option<SymPathWithHoles>> {
    let fixed = fix_ocad_coords(coords, true);
    let coords = fixed.coords.as_ref();
    if coords.len() < 2 {
        return Ok(None);
    }
    let mut holes: Option<Vec<Option<SymPath>>> =
        (fixed.num_holes > 0).then(|| vec![None; usize::try_from(fixed.num_holes).unwrap_or(0)]);
    let mut path: Option<SymPath> = None;
    let mut start_index = 0usize;
    let mut hole_number: i64 = -1;

    for i in 1..=coords.len() {
        if i == coords.len() || is_hole_start(coords[i]) {
            let size = i - start_index;
            let closed =
                size <= 1 || point_from_ocad_coord(coords[i - 1]) != point_from_ocad_coord(coords[start_index]);
            let array_size = if closed { size + 1 } else { size };
            let mut points: Vec<PointF> = coords[start_index..i].iter().map(|c| point_from_ocad_coord(*c)).collect();
            let mut kinds: Vec<PointKind> =
                coords[start_index..i].iter().map(|c| point_kind_from_ocad_coord(*c)).collect();
            let flags: Option<Vec<u8>> = fixed.any_cutouts.then(|| {
                let mut f = vec![0u8; array_size - 1];
                for (index, slot) in f.iter_mut().enumerate().take(size) {
                    *slot = start_stop_flags_from_coord(coords[index + start_index]);
                }
                f
            });
            if closed {
                points.push(point_from_ocad_coord(coords[start_index]));
                kinds.push(point_kind_from_ocad_coord(coords[start_index]));
            }
            let p = if points.len() < 2 {
                None
            } else {
                Some(SymPath::with_flags_synthesized(&points, &kinds, flags.as_deref(), closed).map_err(usage)?)
            };
            let p_is_none = p.is_none();
            if hole_number == -1 {
                path = p;
            } else if let Some(slot) = holes.as_mut().and_then(|h| h.get_mut(hole_number as usize)) {
                *slot = p;
            }
            if !(hole_number >= 0 && p_is_none) {
                hole_number += 1;
            }
            start_index = i;
        }
    }

    let Some(path) = path else { return Ok(None) };
    let holes: Option<Vec<SymPath>> = holes.and_then(|h| {
        let kept: Vec<SymPath> = h.into_iter().take(usize::try_from(hole_number).unwrap_or(0)).flatten().collect();
        if kept.is_empty() { None } else { Some(kept) }
    });
    Ok(Some(SymPathWithHoles::new(path, holes)))
}

/// The line join of OCAD line end flags (`ImportLineJoin`).
fn import_line_join(line_ends: i32) -> LineJoinMode {
    if (line_ends & 1) == 1 {
        LineJoinMode::Round
    } else if (line_ends & 4) == 4 {
        LineJoinMode::Miter
    } else {
        LineJoinMode::Bevel
    }
}

/// The line cap of OCAD line end flags (`ImportLineCap`).
fn import_line_cap(line_ends: i32) -> LineCapMode {
    if (line_ends & 1) == 1 { LineCapMode::Round } else { LineCapMode::Flat }
}

/// A toolbox icon from a 4-bit OCAD 6 to 8 icon (`ConvertOcadIcon`).
fn convert_ocad_icon(bytes: &[u8]) -> OcadResult<ToolboxIcon> {
    let mut icon = ToolboxIcon::new();
    for i in 0..24usize {
        for j in 0..24usize {
            let color = if i == 0 || i == 23 || j == 0 || j == 23 {
                TRANSPARENT
            } else {
                let (x, y) = (i - 1, 22 - j);
                let byte = *bytes.get(y * 12 + x / 2).ok_or_else(OcadFileFormatException::corrupt)?;
                let pixel = if (x & 1) == 0 { byte >> 4 } else { byte & 0xF };
                OCAD_COLOR_MAP_4_BIT[usize::from(pixel)]
            };
            icon.set_pixel(i, j, color).map_err(|e| OcadFileFormatException::new(&e.message))?;
        }
    }
    Ok(icon)
}

/// A toolbox icon from an 8-bit OCAD 9 icon (`ConvertOcad9Icon`).
fn convert_ocad9_icon(bytes: &[u8]) -> OcadResult<ToolboxIcon> {
    let map = ocad_color_map_8_bit();
    let mut icon = ToolboxIcon::new();
    for i in 0..24usize {
        for j in 0..24usize {
            let color = if i == 0 || i == 23 || j == 0 || j == 23 {
                TRANSPARENT
            } else {
                let (x, y) = (i - 1, 22 - j);
                let pixel = *bytes.get(y * 22 + x).ok_or_else(OcadFileFormatException::corrupt)?;
                map.get(usize::from(pixel)).copied().unwrap_or(WHITE)
            };
            icon.set_pixel(i, j, color).map_err(|e| OcadFileFormatException::new(&e.message))?;
        }
    }
    Ok(icon)
}

/// A toolbox icon from an LZW compressed OCAD 8 icon; a damaged icon gives an empty one
/// (`ConvertCompressedOcadIcon`).
fn convert_compressed_ocad_icon(bytes: &[u8]) -> OcadResult<ToolboxIcon> {
    let compressed = bytes.get(16..16 + 248).ok_or_else(OcadFileFormatException::corrupt)?;
    let mut uncompressed = vec![0u8; 22 * 22];
    if LzwCompression::new().expand(compressed, &mut uncompressed).is_err() {
        return Ok(ToolboxIcon::new());
    }
    convert_ocad9_icon(&uncompressed)
}

/// The value of a parameter code, the first field for `'\0'`, `None` when absent (`GetParamString`).
pub fn get_param_string(param_string: Option<&OcadParamString>, code: char) -> Option<&str> {
    let p = param_string?;
    if code == '\0' {
        return p.first_field.as_deref();
    }
    p.codes.iter().position(|c| *c == code).and_then(|i| p.values.get(i)).and_then(|v| v.as_deref())
}

/// An integer parameter, or the default when absent or not a number (`GetParamInt`).
pub fn get_param_int(param_string: Option<&OcadParamString>, code: char, default_value: i32) -> i32 {
    get_param_string(param_string, code).and_then(|s| s.trim().parse::<i32>().ok()).unwrap_or(default_value)
}

/// A float parameter, or the default when absent or not a number (`GetParamFloat`).
pub fn get_param_float(param_string: Option<&OcadParamString>, code: char, default_value: f32) -> f32 {
    get_param_string(param_string, code).and_then(|s| float_parse_invariant(s).ok()).unwrap_or(default_value)
}

/// The grid scale factor of real-world coordinates at their offset (`ProjectionUtil.CalcGridScaleFactor` called by
/// `ReadStringParameters` for the grids 64000 and 65000).
///
/// C# does not catch there: an exception of the projection code ends the read, and so does the error here (an
/// [`OcadFileFormatException`] with its message; C# gives a `NullReferenceException` when there is no Proj4
/// string, which the table of grids rules out for 64000 and 65000). A point that cannot be projected is no
/// exception in DotSpatial: the factor becomes NaN and the read goes on, as here.
fn grid_scale_factor(rw: &RealWorldCoords) -> OcadResult<f64> {
    let Some(proj4) = rw.proj4_string() else {
        return Err(OcadFileFormatException::new("no Proj4 string for the grid scale factor"));
    };
    match crate::projection::calc_grid_scale_factor(proj4, rw.real_world_offset_x, rw.real_world_offset_y) {
        Ok(factor) => Ok(factor),
        Err(e) if e.is_coordinate() => Ok(f64::NAN),
        Err(e) => Err(OcadFileFormatException::new(&e.to_string())),
    }
}

/// A double parameter, or the default when absent or not a number (`GetParamDouble`).
pub fn get_param_double(param_string: Option<&OcadParamString>, code: char, default_value: f64) -> f64 {
    get_param_string(param_string, code).and_then(|s| double_parse_invariant(s).ok()).unwrap_or(default_value)
}

/// Whether a character separates the parts of a path (both separators, as on Windows).
fn is_separator(c: char) -> bool {
    c == '\\' || c == '/'
}

/// The directory of a file name, empty when there is none (`Path.GetDirectoryName`).
pub fn directory_name(file_name: &str) -> &str {
    match file_name.rfind(is_separator) {
        Some(index) => &file_name[..index],
        None => "",
    }
}

/// The absolute file name of a name relative to a directory, with the rules of
/// `Path.GetFullPath(Path.Combine(directory, name))` on Windows: a rooted name (a drive letter or a leading
/// separator) is kept, a relative one is joined to the directory (or to the current directory when the result
/// is still relative), and the `.` and `..` parts are resolved. The separator of the result is the one of the
/// platform. `None` for a name that `GetFullPath` refuses (an empty name or one with a control character).
pub fn full_path(directory: &str, name: &str) -> Option<String> {
    if name.is_empty() || name.chars().any(|c| c < ' ' || c == '"' || c == '<' || c == '>' || c == '|') {
        return None;
    }
    let has_drive = |s: &str| s.len() >= 2 && s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_alphabetic();
    let rooted = |s: &str| has_drive(s) || s.starts_with(is_separator);
    let combined = if rooted(name) || directory.is_empty() { name.to_string() } else { format!("{directory}\\{name}") };
    let absolute = if rooted(&combined) {
        combined
    } else {
        let current = std::env::current_dir().ok()?;
        format!("{}\\{combined}", current.to_string_lossy())
    };
    let (prefix, rest) = if has_drive(&absolute) { absolute.split_at(2) } else { ("", absolute.as_str()) };
    let unc = prefix.is_empty() && rest.starts_with("\\\\");
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split(is_separator) {
        match part {
            "" | "." => {}
            ".." => {
                if !(unc && parts.len() <= 2) {
                    parts.pop();
                }
            }
            p => parts.push(p),
        }
    }
    let sep = std::path::MAIN_SEPARATOR;
    let lead = if unc { format!("{sep}{sep}") } else { sep.to_string() };
    Some(format!("{prefix}{lead}{}", parts.join(&sep.to_string())))
}

/// The lines of a text, without a first blank line, which OCAD ignores (`ImportTextSymbolLines` with
/// `Util.SplitLines`: lines end at `\r`, and `\n` characters are removed).
fn import_text_symbol_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut pending = false;
    for c in text.chars() {
        pending = true;
        if c == '\r' {
            lines.push(std::mem::take(&mut current));
            pending = false;
        } else if c != '\n' {
            current.push(c);
        }
    }
    if pending {
        lines.push(current);
    }
    if lines.first().is_some_and(String::is_empty) {
        lines.remove(0);
    }
    lines
}

/// A color from the compressed CMYK of an image object (`ColorFromCompressedCMYK`).
fn color_from_compressed_cmyk(cmyk: u32) -> CmykColor {
    let k = ((cmyk & 0xFF00_0000) >> 24) as f32 / 255.0;
    let y = ((cmyk & 0x00FF_0000) >> 16) as f32 / 255.0;
    let m = ((cmyk & 0x0000_FF00) >> 8) as f32 / 255.0;
    let c = (cmyk & 0x0000_00FF) as f32 / 255.0;
    CmykColor::from_cmyk(c, m, y, k)
}

/// The visibility and sort order of a layout object (`LayoutObjectInfo`).
#[derive(Debug, Clone, Copy)]
struct LayoutObjectInfo {
    /// `IsVisible`.
    is_visible: bool,
    /// `SortOrder`.
    sort_order: i32,
}

/// The font of layout texts of OCAD 11 (`LayoutFontInfo`).
#[derive(Debug, Clone)]
struct LayoutFontInfo {
    /// `FontName`.
    font_name: String,
    /// `FontSize`, in points.
    font_size: f32,
}

/// A bitmap of the layout layer (`LayoutBitmapInfo`).
#[derive(Debug, Clone)]
struct LayoutBitmapInfo {
    /// `IsVisible`.
    is_visible: bool,
    /// `SortOrder`.
    sort_order: i32,
    /// `Path`.
    path: Option<String>,
    /// `Position`.
    position: PointF,
    /// `MmPerPixX`.
    mm_per_pix_x: f32,
    /// `MmPerPixY`.
    mm_per_pix_y: f32,
    /// `embeddedData`.
    embedded_data: Option<Vec<u8>>,
}

/// The string parameters of a file: the single ones by type and the lists by type.
struct StringParameters {
    /// The single parameters, indexed by type minus `FirstSingleParam`.
    simple: Vec<Option<OcadParamString>>,
    /// The lists, indexed by type.
    lists: Vec<Option<Vec<OcadParamString>>>,
}

impl StringParameters {
    /// The single parameter of a type.
    fn single(&self, st_type: i32) -> Option<&OcadParamString> {
        usize::try_from(st_type - sp::FIRST_SINGLE_PARAM).ok().and_then(|i| self.simple.get(i)).and_then(Option::as_ref)
    }

    /// The list of a type.
    fn list(&self, st_type: i32) -> Option<&Vec<OcadParamString>> {
        usize::try_from(st_type).ok().and_then(|i| self.lists.get(i)).and_then(Option::as_ref)
    }
}

/// Reads an OCAD file into a map (`OcadImport`).
pub struct OcadImport<'a> {
    /// The map that receives the file.
    map: &'a mut Map,
    /// The file name, for the templates.
    filename: String,
    /// The OCAD version.
    version: i32,
    /// The total length of the file, for checking positions.
    total_file_size: i64,
    /// The colors by OCAD number (`mapOcadIdToSymColor`).
    map_ocad_id_to_sym_color: HashMap<i32, Arc<SymColor>>,
    /// The definitions by symbol number (`symdefids`).
    symdefids: HashMap<String, SymDefHandle>,
    /// The one graphics definition, created on demand (`graphicsSymDef`).
    graphics_symdef: Option<Arc<GraphicsSymDef>>,
    /// The sort order of image objects (`imageObjectSortOrder`).
    image_object_sort_order: i32,
    /// The layout object information by object index (`layoutObjectInfos`).
    layout_object_infos: Option<HashMap<i32, LayoutObjectInfo>>,
    /// The layout bitmaps (`layoutBitmaps`).
    layout_bitmaps: Vec<LayoutBitmapInfo>,
    /// The layout fonts of OCAD 11 (`layoutFontAttributes`).
    layout_font_attributes: Option<Vec<LayoutFontInfo>>,
    /// The fonts that are not installed, in order (`missingFontNames`).
    missing_font_names: Vec<String>,
    /// The fonts already checked (`checkedFontNames`).
    checked_font_names: HashSet<String>,
    /// The reasons why definitions cannot be rendered (`nonRenderableSymdefs`).
    non_renderable_symdefs: HashMap<SymDefId, Vec<String>>,
    /// The messages of objects that cannot be rendered and their counts, in order (`nonRenderableObjects`).
    non_renderable_objects: Vec<(String, i32)>,
}

impl<'a> OcadImport<'a> {
    /// An importer into a map (`new OcadImport(map)`).
    pub fn new(map: &'a mut Map) -> OcadImport<'a> {
        OcadImport {
            map,
            filename: String::new(),
            version: 0,
            total_file_size: 0,
            map_ocad_id_to_sym_color: HashMap::new(),
            symdefids: HashMap::new(),
            graphics_symdef: None,
            image_object_sort_order: 0,
            layout_object_infos: None,
            layout_bitmaps: Vec::new(),
            layout_font_attributes: None,
            missing_font_names: Vec::new(),
            checked_font_names: HashSet::new(),
            non_renderable_symdefs: HashMap::new(),
            non_renderable_objects: Vec::new(),
        }
    }

    /// Reads a file into the map and returns its version (`ReadOcadFile(string)`).
    pub fn read_ocad_file_path(&mut self, filename: &str) -> OcadResult<i32> {
        let bytes = std::fs::read(filename).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
        self.read_ocad_file(&bytes, filename)
    }

    /// Reads the bytes of an OCAD file into the map and returns its version (`ReadOcadFile(byte[], string)`).
    /// The file name places the templates.
    pub fn read_ocad_file(&mut self, bytes: &[u8], filename: &str) -> OcadResult<i32> {
        self.filename = filename.to_string();
        let mut reader = FastBinaryReader::new(bytes, get_default_ocad_encoding());
        self.total_file_size = reader.length() as i64;

        let byte1 = reader.read_byte()?;
        let byte2 = reader.read_byte()?;
        reader.seek(0)?;
        if !(byte1 == 0xAD && byte2 == 0x0C) {
            return Err(OcadFileFormatException::new("File is not an OCAD file"));
        }

        self.map.clear();
        let header = OcadFileHeader::read(&mut reader)?;
        let version = i32::from(header.version);
        self.version = version;
        if version < 6 || (version > 12 && version < 2018) || version > 2018 {
            return Err(OcadFileFormatException::new(&format!(
                "File is in OCAD {version} format. Only OCAD formats 6, 7, 8, 9, 10, 11, 12, and 2018 are supported."
            )));
        }

        if version <= 8 {
            self.read_setup_and_colors(&mut reader, &header)?;
        }
        if version >= 8 {
            let params = Self::read_string_parameters(&mut reader, header.first_st_index_blk)?;
            if version >= 9 {
                self.read_version9_parameters(&params)?;
            }
            if let Some(templates) = params.list(sp::TEMPLATE) {
                let infos = self.read_template_infos(templates);
                self.map.set_templates(infos);
            }
            if version >= 11
                && let Some(list) = params.list(sp::LAYOUT_OBJECTS)
            {
                let (infos, bitmaps) = Self::read_layout_object_infos(list);
                self.layout_object_infos = Some(infos);
                self.layout_bitmaps = bitmaps;
            }
            if version == 11
                && let Some(list) = params.list(sp::LAYOUT_FONT_ATTRIBUTES)
            {
                self.layout_font_attributes = Some(
                    list.iter()
                        .map(|p| LayoutFontInfo {
                            font_name: p.first_field.clone().unwrap_or_default(),
                            font_size: get_param_float(Some(p), 's', 10.0),
                        })
                        .collect(),
                );
            }
        }

        // The symbols (definitions).
        let symblocks = OcadSymbolBlocks::read(&mut reader, header.first_sym_blk)?;
        let mut symbols = Vec::new();
        for &pos in &symblocks.filepositions {
            if pos > 0 && i64::from(pos) <= self.total_file_size {
                reader.seek(i64::from(pos))?;
                if let Some(sym) = OcadSymbol::read(&mut reader, version)? {
                    symbols.push(sym);
                }
            }
        }
        self.create_symdefs(&symbols)?;

        // The objects (symbols).
        let index_blocks = OcadIndexBlocks::read(&mut reader, header.first_idx_blk, version)?;
        for index in &index_blocks.indexes {
            if index.sym != 0
                && (version <= 8 || index.status == 1)
                && index.pos > 0
                && i64::from(index.pos) <= self.total_file_size
            {
                reader.seek(i64::from(index.pos))?;
                let obj = OcadObject::read(&mut reader, version)?;
                self.create_object(index, &obj)?;
            }
        }

        // The layout bitmaps are not in the index blocks.
        let layout = self.map.get_layout_symdef().map_err(usage)?;
        self.create_layout_bitmaps(&layout)?;

        self.map.missing_fonts = std::mem::take(&mut self.missing_font_names);
        self.map.non_renderable_objects = self
            .non_renderable_objects
            .iter()
            .map(|(s, n)| format!("{s}{n} object{})", if *n >= 2 { "s" } else { "" }))
            .collect();
        Ok(version)
    }

    /// The symbol header, setup, file information, template and colors of OCAD 6 to 8.
    fn read_setup_and_colors(&mut self, reader: &mut FastBinaryReader, header: &OcadFileHeader) -> OcadResult<()> {
        let mut symheader = OcadSymbolHeader::read(reader)?;
        let setup = OcadSetup::read(reader, header.setup_pos, i64::from(header.setup_size))?;

        self.map.set_map_scale(setup.map_scale as f32);
        self.map.set_print_scale(setup.print_scale as f32);

        let mut rw = RealWorldCoords::new();
        rw.real_world_offset_x = setup.real_world_ofs_x;
        rw.real_world_offset_y = setup.real_world_ofs_y;
        rw.real_world_angle = setup.real_world_angle;
        rw.real_world_grid_distance = setup.real_world_grid;
        rw.paper_grid_distance = setup.r_grid_dist;
        rw.real_world_on = setup.real_world_coord != 0;
        self.map.set_real_world_coords(rw);

        let ll = point_from_ocad_coord(setup.pr_lower_left);
        let ur = point_from_ocad_coord(setup.pr_upper_right);
        self.map.set_print_area(RectangleF::from_ltrb(ll.x, ll.y, ur.x, ur.y));

        let file_info = OcadFileInfo::read(reader, header.info_pos, header.info_size)?;
        self.map.set_file_information(file_info.info);

        if self.version <= 7
            && let Some(template) = self.read_template_info_from_setup(&setup)
        {
            self.map.set_templates(Some(vec![template]));
        }

        for i in (0..usize::try_from(symheader.n_colors).unwrap_or(0)).rev() {
            let info = symheader.a_color_info.get(i).ok_or_else(OcadFileFormatException::corrupt)?;
            let color = self
                .map
                .add_color(
                    info.color_name.clone(),
                    info.color_num,
                    f32::from(info.color.cyan) / 200.0,
                    f32::from(info.color.magenta) / 200.0,
                    f32::from(info.color.yellow) / 200.0,
                    f32::from(info.color.black) / 200.0,
                    info.overprint != 0,
                )
                .map_err(usage)?;
            self.map_ocad_id_to_sym_color.insert(i32::from(info.color_num), color);
        }

        // Kept for round trips, without the colors.
        for info in symheader.a_color_info.iter_mut() {
            *info = Default::default();
        }
        symheader.n_colors = 0;
        self.map.set_ocad_symbol_header_structure(Some(symheader));
        self.map.set_ocad_setup_structure(Some(setup));
        Ok(())
    }

    /// The scale, real-world coordinates, print settings, colors, view settings and file information of the
    /// string parameters of OCAD 9 and later.
    fn read_version9_parameters(&mut self, params: &StringParameters) -> OcadResult<()> {
        if let Some(p) = params.single(sp::SCALE_PAR) {
            let p = Some(p);
            let mut rw = RealWorldCoords::new();
            self.map.set_map_scale(get_param_float(p, 'm', 10000.0));
            rw.paper_grid_distance = get_param_double(p, 'g', rw.paper_grid_distance);
            rw.real_world_offset_x = get_param_double(p, 'x', rw.real_world_offset_x);
            rw.real_world_offset_y = get_param_double(p, 'y', rw.real_world_offset_y);
            rw.real_world_angle = get_param_double(p, 'a', rw.real_world_angle);
            rw.real_world_grid_distance = get_param_double(p, 'd', rw.real_world_grid_distance);
            rw.real_world_on = get_param_int(p, 'r', 0) != 0;
            rw.real_world_local_offset_x = get_param_double(p, 'b', rw.real_world_local_offset_x);
            rw.real_world_local_offset_y = get_param_double(p, 'c', rw.real_world_local_offset_y);
            rw.set_real_world_grid_and_zone(get_param_int(p, 'i', 0));
            if rw.real_world_grid_and_zone() == 64000 || rw.real_world_grid_and_zone() == 65000 {
                // Pseudo-Mercator has a grid scale factor other than 1. Figure it out.
                rw.grid_scale_factor = grid_scale_factor(&rw)?;
            }
            self.map.set_real_world_coords(rw);
        }

        if let Some(p) = params.single(sp::PRINT_PAR) {
            let p = Some(p);
            self.map.set_print_scale(get_param_float(p, 'a', self.map.map_scale()));
            let l = get_param_float(p, 'L', 0.0);
            let t = get_param_float(p, 'B', 0.0); // note reversed Y
            let r = get_param_float(p, 'R', 0.0);
            let b = get_param_float(p, 'T', 0.0); // note reversed Y
            self.map.set_print_area(RectangleF::from_ltrb(l, t, r, b));
        }

        if let Some(list) = params.list(sp::COLOR) {
            for p in list.iter().rev() {
                let p = Some(p);
                let name = get_param_string(p, '\0').map(str::to_string);
                let num = get_param_int(p, 'n', 0);
                let color = self
                    .map
                    .add_color(
                        name,
                        num as i16,
                        get_param_float(p, 'c', 0.0) / 100.0,
                        get_param_float(p, 'm', 0.0) / 100.0,
                        get_param_float(p, 'y', 0.0) / 100.0,
                        get_param_float(p, 'k', 0.0) / 100.0,
                        get_param_int(p, 'o', 0) != 0,
                    )
                    .map_err(usage)?;
                self.map_ocad_id_to_sym_color.insert(num, color);
            }
        }

        if let Some(p) = params.single(sp::VIEW_PAR) {
            let p = Some(p);
            self.map.set_hide_templates(get_param_int(p, 'd', 0) != 0);
            self.map.set_hide_layout(get_param_int(p, 'l', 0) != 0);
            if self.version >= 11 {
                self.map.set_use_euclidean_metric(get_param_int(p, 'p', 0) == 0);
            }
        }

        let file_information = match params.list(sp::FILE_INFO) {
            Some(list) => {
                let mut s = String::new();
                for p in list {
                    s.push_str(p.first_field.as_deref().unwrap_or(""));
                    s.push_str("\r\n");
                }
                s
            }
            None => String::new(),
        };
        self.map.set_file_information(Some(file_information));
        Ok(())
    }

    /// The template of the setup of OCAD 6 and 7, `None` when there is none (`ReadTemplateInfo(OcadSetup)`).
    fn read_template_info_from_setup(&self, setup: &OcadSetup) -> Option<TemplateInfo> {
        let name = setup.template_file_name.as_deref().filter(|n| !n.is_empty())?;
        if setup.template_enabled == 0 {
            return None;
        }
        let absolute = full_path(directory_name(&self.filename), name);
        Some(TemplateInfo::new(
            absolute,
            point_from_ocad_coord(setup.temp_offset),
            f32::from(setup.temp_resol),
            (setup.r_temp_ang * 180.0 / std::f64::consts::PI) as f32,
            setup.hide_temp == 0,
        ))
    }

    /// The template of a string parameter (`ReadTemplateInfo(OcadParamString)`).
    fn read_template_info(&self, param_string: &OcadParamString) -> TemplateInfo {
        let p = Some(param_string);
        let relative = param_string.first_field.clone();
        let absolute =
            relative.as_deref().and_then(|r| full_path(directory_name(&self.filename), r)).or_else(|| relative.clone());

        let mut offset_x = get_param_float(p, 'x', 0.0);
        let mut offset_y = get_param_float(p, 'y', 0.0);
        if self.version == 8 {
            offset_x /= 100.0;
            offset_y /= 100.0;
        }
        let angle = get_param_float(p, 'a', 0.0);
        let shear_angle = get_param_float(p, 'b', angle);
        let mut dpi = 0.0;
        let mut scale_x = 1.0;
        let mut scale_y = 1.0;
        let mut pixel_x = get_param_float(p, 'u', 0.0);
        let mut pixel_y = get_param_float(p, 'v', 0.0);
        if self.version == 8 {
            pixel_x /= 100.0;
            pixel_y /= 100.0;
        }
        if pixel_x != 0.0 && pixel_y != 0.0 {
            dpi = 25.4 / pixel_x;
            scale_x = 1.0;
            scale_y = pixel_y / pixel_x;
        }
        let enabled = get_param_int(p, 's', 1) != 0;
        TemplateInfo::with_scale(
            absolute,
            PointF::new(offset_x, offset_y),
            dpi,
            angle,
            scale_x,
            scale_y,
            shear_angle,
            enabled,
        )
    }

    /// The templates of the string parameters, `None` for an empty list (`ReadTemplateInfos`).
    fn read_template_infos(&self, param_strings: &[OcadParamString]) -> Option<Vec<TemplateInfo>> {
        if param_strings.is_empty() {
            return None;
        }
        Some(param_strings.iter().map(|p| self.read_template_info(p)).collect())
    }

    /// Reads all the string parameters (`ReadStringParameters`).
    fn read_string_parameters(reader: &mut FastBinaryReader, first_st_index_blk: i32) -> OcadResult<StringParameters> {
        let mut params = StringParameters {
            simple: vec![None; usize::try_from(sp::COUNT_SINGLE_PARAM).unwrap_or(0)],
            lists: vec![None; usize::try_from(sp::COUNT_LIST_PARAM).unwrap_or(0)],
        };
        if first_st_index_blk == 0 {
            return Ok(params);
        }
        let blocks = OcadStIndexBlocks::read(reader, first_st_index_blk)?;
        for index in &blocks.indexes {
            let param = OcadParamString::read(reader, index)?;
            let st_type = param.st_type;
            if st_type <= 0 {
                continue;
            }
            if st_type < sp::COUNT_LIST_PARAM {
                if let Some(slot) = usize::try_from(st_type).ok().and_then(|i| params.lists.get_mut(i)) {
                    slot.get_or_insert_with(Vec::new).push(param);
                }
            } else if (sp::FIRST_SINGLE_PARAM..sp::LAST_SINGLE_PARAM).contains(&st_type)
                && let Some(slot) =
                    usize::try_from(st_type - sp::FIRST_SINGLE_PARAM).ok().and_then(|i| params.simple.get_mut(i))
            {
                *slot = Some(param);
            }
        }
        Ok(params)
    }

    /// The layout objects and bitmaps of the string parameters (`ReadLayoutObjectInfos`).
    fn read_layout_object_infos(
        param_strings: &[OcadParamString],
    ) -> (HashMap<i32, LayoutObjectInfo>, Vec<LayoutBitmapInfo>) {
        let mut dict = HashMap::new();
        let mut bitmaps = Vec::new();
        let mut sort_order = 0;
        for p in param_strings {
            sort_order -= 1;
            let ps = Some(p);
            let vis = get_param_int(ps, 's', 1) != 0;
            let obj_index = get_param_int(ps, 'n', p.obj_index);
            let bitmap = get_param_int(ps, 'r', 0) != 0;
            if bitmap {
                let x = (f64::from(get_param_float(ps, 'x', 0.0)) * 100.0).round_ties_even() / 100.0;
                let y = (f64::from(get_param_float(ps, 'y', 0.0)) * 100.0).round_ties_even() / 100.0;
                let embedded_data = get_param_string(ps, 'F').and_then(from_base64);
                bitmaps.push(LayoutBitmapInfo {
                    is_visible: vis,
                    sort_order,
                    path: p.first_field.clone(),
                    position: PointF::new(x as f32, y as f32),
                    mm_per_pix_x: get_param_float(ps, 'u', 0.1),
                    mm_per_pix_y: get_param_float(ps, 'v', 0.1),
                    embedded_data,
                });
            } else {
                dict.insert(obj_index, LayoutObjectInfo { is_visible: vis, sort_order });
            }
        }
        (dict, bitmaps)
    }

    /// The color with an OCAD number, `None` when there is none (`GetColor`).
    fn get_color(&self, ocad_id: i32) -> Option<Arc<SymColor>> {
        self.map_ocad_id_to_sym_color.get(&ocad_id).cloned()
    }

    /// The symbol number as text: `xxx.y` up to OCAD 8, `xxx.yyy` from OCAD 9 (`SymbolIdFromOcadSymbolNumber`).
    fn symbol_id_from_ocad_symbol_number(&self, number: i32) -> String {
        let divisor = if self.version >= 9 { 1000 } else { 10 };
        let integer_part = number / divisor;
        format!("{}.{}", integer_part, number - integer_part * divisor)
    }

    /// Creates the definitions, the area and text ones last because they depend on others (`CreateSymdefs`).
    fn create_symdefs(&mut self, symbols: &[OcadSymbol]) -> OcadResult<()> {
        for sym in symbols.iter().filter(|s| s.otp != 3 && s.otp != 4) {
            self.create_symdef(sym)?;
        }
        for sym in symbols.iter().filter(|s| s.otp == 3 || s.otp == 4) {
            self.create_symdef(sym)?;
        }
        Ok(())
    }

    /// Creates one definition and adds it to the map (`CreateSymdef`).
    fn create_symdef(&mut self, ocad_sym: &OcadSymbol) -> OcadResult<()> {
        let symid = self.symbol_id_from_ocad_symbol_number(ocad_sym.sym);
        let name = ocad_sym.description.clone().unwrap_or_default();
        let symdef = match &ocad_sym.kind {
            OcadSymbolKind::Point(p) => {
                SymDefHandle::Point(Arc::new(self.create_point_symdef(&name, &symid, ocad_sym, p)?))
            }
            OcadSymbolKind::Line(l) => {
                let def = Arc::new(self.create_line_symdef(&name, &symid, l)?);
                SymDefHandle::Line(def)
            }
            OcadSymbolKind::LineText(l) => {
                SymDefHandle::Text(Arc::new(self.create_line_text_symdef(&name, &symid, ocad_sym, l)?))
            }
            OcadSymbolKind::Area(a) => {
                SymDefHandle::Area(Arc::new(self.create_area_symdef(&name, &symid, ocad_sym, a)?))
            }
            OcadSymbolKind::Text(t) => {
                SymDefHandle::Text(Arc::new(self.create_text_symdef(&name, &symid, ocad_sym, t)?))
            }
            OcadSymbolKind::Rect(r) => {
                SymDefHandle::Rectangle(Arc::new(self.create_rectangle_symdef(&name, &symid, r)))
            }
        };

        let icon = if self.version >= 9 {
            convert_ocad9_icon(&ocad_sym.icon_bits)?
        } else if (ocad_sym.flags & 2) != 0 {
            convert_compressed_ocad_icon(&ocad_sym.icon_bits)?
        } else {
            convert_ocad_icon(&ocad_sym.icon_bits)?
        };
        symdef.sym_def().base().set_toolbox_image(icon).map_err(usage)?;

        self.map.add_symdef(symdef.clone()).map_err(usage)?;
        self.symdefids.insert(symid, symdef.clone());
        if (ocad_sym.status & 2) != 0 {
            self.map.set_symdef_visible(&symdef, false);
        }
        Ok(())
    }

    /// A glyph from symbol elements (`CreateGlyph`).
    fn create_glyph(&self, elts: &[OcadSymbolElt]) -> OcadResult<Glyph> {
        let mut glyph = Glyph::new();
        for elt in elts {
            let Some(color) = self.get_color(i32::from(elt.st_color)) else { continue };
            match elt.st_type {
                1 => {
                    if let Some(path) = create_sym_path(&elt.st_coords)? {
                        let flags = i32::from(elt.st_flags as i16);
                        glyph.add_line(
                            color,
                            path,
                            to_world_dimensions(i32::from(elt.st_line_width)),
                            import_line_join(flags),
                            import_line_cap(flags),
                        );
                    }
                }
                2 => {
                    if let Some(area) = create_area_sym_path(&elt.st_coords)? {
                        glyph.add_area(color, area);
                    }
                }
                3 => {
                    if let Some(&center) = elt.st_coords.first() {
                        let width = to_world_dimensions(i32::from(elt.st_line_width));
                        let mut diameter = to_world_dimensions(i32::from(elt.st_diameter));
                        if self.version >= 9 && diameter > width {
                            diameter += width;
                        }
                        glyph.add_circle(color, point_from_ocad_coord(center), width, diameter);
                    }
                }
                4 => {
                    if let Some(&center) = elt.st_coords.first() {
                        glyph.add_filled_circle(
                            color,
                            point_from_ocad_coord(center),
                            to_world_dimensions(i32::from(elt.st_diameter)),
                        );
                    }
                }
                _ => {}
            }
        }
        glyph.construction_complete().map_err(usage)?;
        Ok(glyph)
    }

    /// A point definition (`CreatePointSymdef`).
    fn create_point_symdef(
        &self,
        name: &str,
        symbol_id: &str,
        ocad_sym: &OcadSymbol,
        point: &OcadPointSymbol,
    ) -> OcadResult<PointSymDef> {
        let allow_rotation = (ocad_sym.flags & 1) != 0;
        let glyph = self.create_glyph(&point.symbol_elts)?;
        PointSymDef::new(name, symbol_id, glyph, allow_rotation).map_err(usage)
    }

    /// A line definition (`CreateLineSymdef`).
    fn create_line_symdef(&mut self, name: &str, symbol_id: &str, l: &OcadLineSymbol) -> OcadResult<LineSymDef> {
        let wd = |v: i16| to_world_dimensions(i32::from(v));
        let width = wd(l.line_width);
        let color = if width > 0.0 { self.get_color(i32::from(l.line_color)) } else { None };
        let line_ends = i32::from(l.line_ends as i16);
        let mut symdef =
            LineSymDef::new(name, symbol_id, color, width, import_line_join(line_ends), import_line_cap(line_ends));

        if l.dist_from_start != 0 || l.dist_to_end != 0 {
            symdef
                .set_shortening(ShortenInfo {
                    shorten_beginning: wd(l.dist_from_start),
                    shorten_end: wd(l.dist_to_end),
                    pointy_ends: (l.line_ends & 2) != 0,
                })
                .map_err(usage)?;
        }

        if l.fr_width > 0 {
            let style = i32::from(l.fr_style);
            symdef
                .set_second_line(
                    self.get_color(i32::from(l.fr_color)),
                    wd(l.fr_width),
                    import_line_join(style),
                    import_line_cap(style),
                )
                .map_err(usage)?;
        }

        if l.dbl_mode > 0 {
            let mut d = DoubleLineInfo {
                double_fill_color: if (l.dbl_flags & 1) != 0 {
                    self.get_color(i32::from(l.dbl_fill_color))
                } else {
                    None
                },
                double_left_color: self.get_color(i32::from(l.dbl_left_color)),
                double_right_color: self.get_color(i32::from(l.dbl_right_color)),
                double_thick: wd(l.dbl_width),
                double_left_width: wd(l.dbl_left_width),
                double_right_width: wd(l.dbl_right_width),
                ..DoubleLineInfo::default()
            };
            if l.dbl_mode > 1 {
                if l.dbl_mode == 2 {
                    d.double_left_dashed = true;
                    d.double_fill_dashed = false;
                    d.double_right_dashed = false;
                } else if l.dbl_mode == 3 {
                    d.double_left_dashed = true;
                    d.double_right_dashed = true;
                    d.double_fill_dashed = false;
                } else {
                    d.double_fill_dashed = true;
                    d.double_left_dashed = true;
                    d.double_right_dashed = true;
                }
                let length = wd(l.dbl_length);
                d.double_dashes = DashInfo {
                    dash_length: length,
                    first_dash_length: length,
                    last_dash_length: length,
                    gap_length: wd(l.dbl_gap),
                    min_gaps: 1,
                    secondary_end_gaps: 0,
                    secondary_end_length: 0.0,
                    secondary_middle_gaps: 0,
                    secondary_middle_length: 0.0,
                    half_end_dash_length_when_closed: false,
                    spacing_method: SpacingMethod::Ocad,
                };
            }
            symdef.set_double_lines(d).map_err(usage)?;
        }

        if l.main_gap > 0 || l.sec_gap > 0 {
            let mut dash = DashInfo {
                spacing_method: SpacingMethod::Ocad,
                dash_length: wd(l.main_length),
                first_dash_length: wd(l.end_length),
                last_dash_length: wd(l.end_length),
                gap_length: wd(l.main_gap),
                min_gaps: i32::from(l.min_sym) + 1,
                ..DashInfo::default()
            };
            if l.sec_gap > 0 {
                dash.secondary_middle_gaps = 1;
                dash.secondary_middle_length = wd(l.sec_gap);
            }
            if l.end_gap > 0 {
                dash.secondary_end_gaps = 1;
                dash.secondary_end_length = wd(l.end_gap);
            }
            symdef.set_dash_info(dash).map_err(usage)?;
        }

        let prim_glyph = !l.prim_d_elts.is_empty();
        let mut sec_glyph = !l.sec_d_elts.is_empty();
        let mut corner_glyph = !l.corner_d_elts.is_empty();
        let mut start_glyph = !l.start_d_elts.is_empty();
        let mut end_glyph = !l.end_d_elts.is_empty();
        if self.version >= 11 {
            let flags = i32::from(l.use_symbol_flags);
            if (flags & OcadLineSymbol::SYMBOL_FLAG_SEC) == 0 {
                sec_glyph = false;
            }
            if (flags & OcadLineSymbol::SYMBOL_FLAG_CORNER) == 0 {
                corner_glyph = false;
            }
            if (flags & OcadLineSymbol::SYMBOL_FLAG_START) == 0 {
                start_glyph = false;
            }
            if (flags & OcadLineSymbol::SYMBOL_FLAG_END) == 0 {
                end_glyph = false;
            }
        }

        let spaced_distance = to_world_dimensions(i32::from(l.main_length) + i32::from(l.main_gap));
        let end_distance = wd(l.end_length) + wd(l.main_gap) / 2.0;
        let spaced_minimum = (i32::from(l.min_sym) + 1).max(1);
        let mut glyphs: Vec<GlyphInfo> = Vec::new();
        let mut not_renderable: Vec<&str> = Vec::new();

        if prim_glyph {
            let mut g = GlyphInfo {
                spacing_method: SpacingMethod::Ocad,
                glyph: self.create_glyph(&l.prim_d_elts)?,
                number: i32::from(l.n_prim_sym),
                spacing: wd(l.prim_sym_dist),
                ..GlyphInfo::default()
            };
            if l.dec_mode > 0 {
                g.location = GlyphLocation::SpacedDecrease;
                g.distance = spaced_distance;
                g.first_distance = end_distance;
                g.last_distance = end_distance;
                g.minimum = spaced_minimum;
                g.decrease_limit = f32::from(l.dec_last) / 100.0;
                g.decrease_both_ends = l.dec_mode == 2;
                if l.dec_mode == 3 {
                    not_renderable.push("OCAD 12 feature: line decrease toward beginning of line");
                } else if !l.dec_symbol_distance {
                    not_renderable.push("OCAD 12 feature: line decrease where symbol distances do not decrease");
                } else if l.dec_symbol_width {
                    not_renderable.push("OCAD 12 feature: line decrease where symbol widths decrease");
                }
            } else if (width > 0.0 && l.main_gap > 0) || l.sec_gap > 0 {
                g.location = GlyphLocation::GapCenters;
                g.minimum = 1;
            } else {
                g.location = GlyphLocation::Spaced;
                g.distance = spaced_distance;
                g.first_distance = end_distance;
                g.last_distance = end_distance;
                g.minimum = spaced_minimum;
            }
            glyphs.push(g);
        }
        if sec_glyph {
            glyphs.push(GlyphInfo {
                spacing_method: SpacingMethod::Ocad,
                glyph: self.create_glyph(&l.sec_d_elts)?,
                number: 1,
                location: GlyphLocation::SpacedOffset,
                offset: wd(l.main_length) / 2.0,
                distance: spaced_distance,
                first_distance: end_distance,
                last_distance: end_distance,
                minimum: spaced_minimum,
                ..GlyphInfo::default()
            });
        }
        if corner_glyph {
            glyphs.push(GlyphInfo {
                glyph: self.create_glyph(&l.corner_d_elts)?,
                number: 1,
                location: GlyphLocation::Corners,
                ..GlyphInfo::default()
            });
        }
        if start_glyph {
            glyphs.push(GlyphInfo {
                spacing_method: SpacingMethod::Ocad,
                glyph: self.create_glyph(&l.start_d_elts)?,
                number: 1,
                location: GlyphLocation::Start,
                ..GlyphInfo::default()
            });
        }
        if end_glyph {
            glyphs.push(GlyphInfo {
                spacing_method: SpacingMethod::Ocad,
                glyph: self.create_glyph(&l.end_d_elts)?,
                number: 1,
                location: GlyphLocation::End,
                ..GlyphInfo::default()
            });
        }
        if !glyphs.is_empty() {
            symdef.set_glyphs(Some(glyphs)).map_err(usage)?;
        }
        for reason in not_renderable {
            self.symdef_is_not_renderable(crate::sym_def::SymDef::id(&symdef), reason);
        }
        Ok(symdef)
    }

    /// A rectangle definition (`CreateRectangleSymdef`).
    fn create_rectangle_symdef(&self, name: &str, symbol_id: &str, r: &OcadRectSymbol) -> RectangleSymDef {
        let wd = |v: i16| to_world_dimensions(i32::from(v));
        let text_size = if self.version >= 10 && r.font_size > 0 {
            mm_from_points(f32::from(r.font_size) / 10.0)
        } else {
            15.0 / 72.0 * 25.4
        };
        RectangleSymDef::new(
            name,
            symbol_id,
            self.get_color(i32::from(r.line_color)),
            wd(r.line_width),
            wd(r.radius),
            r.grid_flags,
            wd(r.cell_width),
            wd(r.cell_height),
            text_size,
            i32::from(r.unnum_cells),
            r.unnum_text.clone(),
        )
    }

    /// An area definition (`CreateAreaSymdef`).
    fn create_area_symdef(
        &self,
        name: &str,
        symbol_id: &str,
        ocad_sym: &OcadSymbol,
        a: &OcadAreaSymbol,
    ) -> OcadResult<AreaSymDef> {
        let wd = |v: i32| to_world_dimensions(v);
        let color = if a.fill_on { self.get_color(i32::from(a.fill_color)) } else { None };
        let mut border: Option<Arc<LineSymDef>> = None;
        if a.border_on {
            let border_id = self.symbol_id_from_ocad_symbol_number(a.border_sym);
            if let Some(SymDefHandle::Line(line)) = self.symdefids.get(&border_id) {
                border = Arc::clone(line).into_line_sym_def();
            }
        }
        let mut symdef = AreaSymDef::new(name, symbol_id, color, border);
        let rotate_mode = if (ocad_sym.flags & 1) != 0 { RotateMode::Always } else { RotateMode::ManualOnly };

        if a.hatch_mode > 0
            && let Some(hatch_color) = self.get_color(i32::from(a.hatch_color))
        {
            let spacing = if self.version <= 8 {
                i32::from(a.hatch_line_width) + i32::from(a.hatch_dist)
            } else {
                i32::from(a.hatch_dist)
            };
            let mut hatch = HatchInfo {
                hatch_color,
                hatch_width: wd(i32::from(a.hatch_line_width)),
                hatch_spacing: wd(spacing),
                hatch_angle: angle_to_degrees(i32::from(a.hatch_angle1)),
                hatch_offset: 0.0,
                hatch_rotate_mode: rotate_mode,
            };
            symdef.add_hatching(hatch.clone()).map_err(usage)?;
            if a.hatch_mode == 2 {
                hatch.hatch_angle = angle_to_degrees(i32::from(a.hatch_angle2));
                symdef.add_hatching(hatch).map_err(usage)?;
            }
        }

        if a.struct_mode > 0 && a.struct_width > 0 && a.struct_height > 0 {
            let mut pattern = PatternInfo {
                offset_rows: a.struct_mode == 2,
                pattern_width: wd(i32::from(a.struct_width)),
                pattern_height: wd(i32::from(a.struct_height)),
                pattern_angle: angle_to_degrees(i32::from(a.struct_angle)),
                pattern_glyph: self.create_glyph(&a.struct_elts)?,
                pattern_offset_x: 0.0,
                pattern_offset_y: 0.0,
                pattern_rotate_mode: rotate_mode,
                ..PatternInfo::default()
            };
            if self.version >= 12 {
                pattern.pattern_fill_mode = match a.struct_draw {
                    1 => PatternFillMode::CompletelyInside,
                    2 => PatternFillMode::CenterInside,
                    3 => PatternFillMode::PartiallyInside,
                    _ => PatternFillMode::Clip,
                };
                pattern.irregular = a.struct_irregular_var_x > 0 && a.struct_irregular_var_y > 0;
                pattern.irregular_var_x = f32::from(a.struct_irregular_var_x) / 100.0;
                pattern.irregular_var_y = f32::from(a.struct_irregular_var_y) / 100.0;
                pattern.irregular_min_dist = wd(i32::from(a.struct_irregular_min_dist));
            } else {
                pattern.pattern_fill_mode = PatternFillMode::Clip;
                pattern.irregular = false;
            }
            symdef.add_pattern(pattern).map_err(usage)?;
        }
        Ok(symdef)
    }

    /// The horizontal and vertical alignments of an OCAD alignment (`DecodeAlignment`).
    fn decode_alignment(&self, ocad_alignment: i16) -> (TextSymDefHorizAlignment, TextSymDefVertAlignment) {
        use TextSymDefHorizAlignment as H;
        use TextSymDefVertAlignment as V;
        let new = self.version > 9;
        match ocad_alignment {
            1 => (H::Center, V::Baseline),
            2 => (H::Right, V::Baseline),
            3 => (H::Justified, V::Baseline),
            4 if new => (H::Left, V::Midpoint),
            5 if new => (H::Center, V::Midpoint),
            6 if new => (H::Right, V::Midpoint),
            8 if new => (H::Left, V::TopAscent),
            9 if new => (H::Center, V::TopAscent),
            10 if new => (H::Right, V::TopAscent),
            _ => (H::Left, V::Baseline),
        }
    }

    /// The framing of a text definition (`ReadFraming`).
    #[allow(clippy::too_many_arguments)]
    fn read_framing(
        &self,
        fr_mode: u8,
        fr_flags: u8,
        fr_color: i16,
        fr_width: i16,
        fr_size: i16,
        fr_of_x: i16,
        fr_of_y: i16,
        borders: [i16; 4],
    ) -> Option<Framing> {
        let wd = |v: i16| to_world_dimensions(i32::from(v));
        let color = self.get_color(i32::from(fr_color));
        let framing = if fr_mode == 2 && self.version >= 7 {
            let line_style = match fr_flags {
                1 => LineStyle::Rounded,
                2 => LineStyle::Beveled,
                0 | 3 => LineStyle::Mitered,
                _ => LineStyle::default(),
            };
            Framing {
                framing_style: FramingStyle::Line,
                line_width: if self.version == 7 { wd(fr_width) } else { wd(fr_size) },
                framing_color: color,
                line_style,
                ..Framing::default()
            }
        } else if fr_mode == 1 && (self.version >= 9 || self.version <= 7) {
            Framing {
                framing_style: FramingStyle::Shadow,
                framing_color: color,
                shadow_x: wd(fr_of_x),
                shadow_y: wd(fr_of_y),
                ..Framing::default()
            }
        } else if fr_mode == 3 && self.version >= 9 {
            let [left, top, right, bottom] = borders;
            Framing {
                framing_style: FramingStyle::Rectangle,
                framing_color: color,
                rect_border_left: wd(left),
                rect_border_right: wd(right),
                rect_border_top: wd(top),
                rect_border_bottom: wd(bottom),
                ..Framing::default()
            }
        } else {
            return None;
        };
        framing.framing_color.is_some().then_some(framing)
    }

    /// A text definition (`CreateTextSymdef`).
    fn create_text_symdef(
        &self,
        name: &str,
        symbol_id: &str,
        ocad_sym: &OcadSymbol,
        t: &OcadTextSymbol,
    ) -> OcadResult<TextSymDef> {
        let wd = |v: i32| to_world_dimensions(v);
        let (font_alignment, vert_alignment) = self.decode_alignment(t.alignment);
        let font_size = mm_from_points(f32::from(t.font_size) / 10.0);
        let mut para_spacing = wd(i32::from(t.para_space));
        if t.lb_on {
            para_spacing += wd(i32::from(t.lb_dist) + i32::from(t.lb_width));
        }
        let tabs = (t.n_tabs > 0)
            .then(|| t.tabs.iter().take(usize::try_from(t.n_tabs).unwrap_or(0)).map(|v| wd(*v)).collect::<Vec<f32>>());
        let mut center_point = None;
        if self.version >= 10 && t.point_sym_on {
            let point_id = self.symbol_id_from_ocad_symbol_number(t.point_sym);
            if let Some(SymDefHandle::Point(p)) = self.symdefids.get(&point_id) {
                center_point = Some(Arc::clone(p));
            }
        }
        let mut symdef = TextSymDef::new(name, symbol_id, PreferredSymbolKind::NormalText, center_point);
        symdef
            .set_font(TextFont {
                font_name: t.font_name.clone().unwrap_or_default(),
                font_size,
                effects: text_effects(t.weight, t.italic),
                font_color: self.get_color(i32::from(t.font_color)),
                line_spacing: font_size * f32::from(t.line_space) / 100.0,
                para_spacing,
                first_indent: wd(i32::from(t.indent_first)),
                rest_indent: wd(i32::from(t.indent_other)),
                tabs,
                char_spacing: f32::from(t.char_space) / 100.0,
                word_spacing: f32::from(t.word_space) / 100.0,
                font_alignment,
                vert_alignment,
            })
            .map_err(usage)?;
        if let Some(framing) = self.read_framing(
            t.fr_mode,
            t.fr_flags,
            t.fr_color,
            ocad_sym.fr_width,
            t.fr_size,
            t.fr_of_x,
            t.fr_of_y,
            [t.fr_left, t.fr_top, t.fr_right, t.fr_bottom],
        ) {
            symdef.set_framing(framing).map_err(usage)?;
        }
        if t.lb_on {
            symdef
                .set_underline(Underlining {
                    underline_on: true,
                    underline_color: self.get_color(i32::from(t.lb_color)),
                    underline_distance: wd(i32::from(t.lb_dist)),
                    underline_width: wd(i32::from(t.lb_width)),
                })
                .map_err(usage)?;
        }
        Ok(symdef)
    }

    /// A line text definition (`CreateLineTextSymdef`).
    fn create_line_text_symdef(
        &self,
        name: &str,
        symbol_id: &str,
        ocad_sym: &OcadSymbol,
        t: &OcadLineTextSymbol,
    ) -> OcadResult<TextSymDef> {
        let (font_alignment, vert_alignment) = self.decode_alignment(t.alignment);
        let font_size = mm_from_points(f32::from(t.font_size) / 10.0);
        let mut symdef = TextSymDef::new(name, symbol_id, PreferredSymbolKind::LineText, None);
        symdef
            .set_font(TextFont {
                font_name: t.font_name.clone().unwrap_or_default(),
                font_size,
                effects: text_effects(t.weight, t.italic),
                font_color: self.get_color(i32::from(t.font_color)),
                line_spacing: font_size,
                para_spacing: 0.0,
                first_indent: 0.0,
                rest_indent: 0.0,
                tabs: None,
                char_spacing: f32::from(t.char_space) / 100.0,
                word_spacing: f32::from(t.word_space) / 100.0,
                font_alignment,
                vert_alignment,
            })
            .map_err(usage)?;
        if let Some(framing) = self.read_framing(
            t.fr_mode,
            t.fr_flags,
            t.fr_color,
            ocad_sym.fr_width,
            t.fr_size,
            t.fr_of_x,
            t.fr_of_y,
            [0; 4],
        ) {
            symdef.set_framing(framing).map_err(usage)?;
        }
        Ok(symdef)
    }

    /// The one graphics definition of the map, created and added on first use (`GetGraphicsSymDef`).
    fn get_graphics_symdef(&mut self) -> OcadResult<Arc<GraphicsSymDef>> {
        if let Some(def) = &self.graphics_symdef {
            return Ok(Arc::clone(def));
        }
        let def = Arc::new(GraphicsSymDef::new());
        self.map.add_symdef(SymDefHandle::Graphics(Arc::clone(&def))).map_err(usage)?;
        self.graphics_symdef = Some(Arc::clone(&def));
        Ok(def)
    }

    /// Creates the symbol of an object and adds it to the map (`CreateObject`).
    fn create_object(&mut self, index: &OcadIndex, obj: &OcadObject) -> OcadResult<()> {
        if self.version >= 9 {
            match obj.sym {
                -1 => return Ok(()),
                -2 => return self.create_graphics_object(obj),
                -3 => return self.create_image_object(index, obj, SymLayer::Image),
                -4 => return self.create_image_object(index, obj, SymLayer::Layout),
                _ => {}
            }
        }
        let symid = self.symbol_id_from_ocad_symbol_number(obj.sym);
        let Some(symdef) = self.symdefids.get(&symid).cloned() else { return Ok(()) };

        let sym: Option<Box<dyn Symbol>> = match (obj.otp, &symdef) {
            (1, SymDefHandle::Point(def)) => self.create_point_symbol(obj, def).map(|s| Box::new(s) as Box<dyn Symbol>),
            (2, SymDefHandle::Line(def)) => create_sym_path_if_long(&obj.coords)?
                .map(|path| Box::new(LineSymbol::new(Arc::clone(def), path)) as Box<dyn Symbol>),
            (2 | 6, SymDefHandle::Text(_)) => self.create_line_text_symbol(obj, &symdef)?,
            (3, SymDefHandle::Area(def)) => create_area_sym_path(&obj.coords)?.map(|path| {
                Box::new(AreaSymbol::new(
                    Arc::clone(def),
                    path,
                    angle_to_degrees(i32::from(obj.ang)),
                    PointF::default(),
                )) as Box<dyn Symbol>
            }),
            (4, SymDefHandle::Text(_)) => self.create_text_symbol(obj, &symdef, false),
            (5 | 7, SymDefHandle::Text(_)) => self.create_text_symbol(obj, &symdef, true),
            (5 | 7, SymDefHandle::Rectangle(def)) => {
                Self::create_rectangle_symbol(obj, def).map(|s| Box::new(s) as Box<dyn Symbol>)
            }
            _ => None,
        };
        if let Some(sym) = sym {
            self.add_symbol(sym)?;
        }
        Ok(())
    }

    /// Adds a symbol to the map and records it when its definition cannot be rendered
    /// (`map.AddSymbol` and `CheckSymbolRenderable`).
    fn add_symbol(&mut self, sym: Box<dyn Symbol>) -> OcadResult<()> {
        let def = sym.definition();
        self.map.add_symbol(sym).map_err(usage)?;
        if let Some(reasons) = self.non_renderable_symdefs.get(&def.sym_def().id()).cloned() {
            for reason in reasons {
                self.symbol_not_renderable(&reason, Some(&def));
            }
        }
        Ok(())
    }

    /// Creates a graphics object, from an object broken apart with the To Graphics command
    /// (`CreateGraphicsObject`).
    fn create_graphics_object(&mut self, obj: &OcadObject) -> OcadResult<()> {
        let def = self.get_graphics_symdef()?;
        let color = self.get_color(obj.col as i32);
        let sym: Option<Box<dyn Symbol>> = match obj.otp {
            3 => create_area_sym_path(&obj.coords)?
                .map(|path| Box::new(GraphicsAreaSymbol::new(def, path, color)) as Box<dyn Symbol>),
            2 => create_sym_path_if_long(&obj.coords)?.map(|path| {
                let flags = i32::from(obj.diam_flags);
                Box::new(GraphicsLineSymbol::new(
                    def,
                    path,
                    color,
                    to_world_dimensions(i32::from(obj.line_width)),
                    import_line_join(flags),
                    import_line_cap(flags),
                )) as Box<dyn Symbol>
            }),
            _ => None,
        };
        if let Some(sym) = sym {
            self.add_symbol(sym)?;
        }
        Ok(())
    }

    /// Creates an image or layout object (`CreateImageObject`).
    fn create_image_object(&mut self, index: &OcadIndex, obj: &OcadObject, layer: SymLayer) -> OcadResult<()> {
        let def = if layer == SymLayer::Image { self.map.get_image_symdef() } else { self.map.get_layout_symdef() }
            .map_err(usage)?;
        let sym: Option<Box<dyn Symbol>> = match obj.otp {
            3 => {
                let (visible, order) = self.get_image_object_info(index.object_index, layer);
                create_area_sym_path(&obj.coords)?.map(|path| {
                    Box::new(ImageAreaSymbol::new(
                        Arc::clone(&def),
                        path,
                        color_from_compressed_cmyk(obj.col),
                        visible,
                        order,
                    )) as Box<dyn Symbol>
                })
            }
            2 => {
                let (visible, order) = self.get_image_object_info(index.object_index, layer);
                create_sym_path_if_long(&obj.coords)?.map(|path| {
                    let flags = i32::from(obj.diam_flags);
                    Box::new(ImageLineSymbol::new(
                        Arc::clone(&def),
                        path,
                        color_from_compressed_cmyk(obj.col),
                        to_world_dimensions(i32::from(obj.line_width)),
                        import_line_join(flags),
                        import_line_cap(flags),
                        visible,
                        order,
                    )) as Box<dyn Symbol>
                })
            }
            4 => self.create_text_image_object(index, obj, &def, layer, false),
            5 => self.create_text_image_object(index, obj, &def, layer, true),
            _ => None,
        };

        if self.version >= 12 && obj.n_object_string > 0 {
            let p = OcadParamString::create_from_string(1, 0, obj.object_string.as_deref().unwrap_or(""));
            if get_param_int(Some(&p), 'o', 100) != 100 {
                self.symbol_not_renderable("OCAD 12 feature: opacity < 100% for layout layer", None);
            }
        }
        if let Some(sym) = sym {
            self.add_symbol(sym)?;
        }
        Ok(())
    }

    /// The point symbol of an object, `None` for a damaged one (`CreatePointSymbol`).
    fn create_point_symbol(&self, obj: &OcadObject, symdef: &Arc<PointSymDef>) -> Option<PointSymbol> {
        let first = *obj.coords.first()?;
        let gaps = (obj.coords.len() > 1).then(|| {
            obj.coords[1..].iter().flat_map(|g| [angle_to_degrees(g.x), angle_to_degrees(g.y)]).collect::<Vec<f32>>()
        });
        Some(PointSymbol::new(
            Arc::clone(symdef),
            point_from_ocad_coord(first),
            angle_to_degrees(i32::from(obj.ang)),
            gaps,
        ))
    }

    /// The rectangle symbol of an object, `None` for a damaged or empty one (`CreateRectangleSymbol`).
    fn create_rectangle_symbol(obj: &OcadObject, symdef: &Arc<RectangleSymDef>) -> Option<RectangleSymbol> {
        if obj.coords.len() < 4 {
            return None;
        }
        let pts: Vec<PointF> = obj.coords[..4].iter().map(|c| point_from_ocad_coord(*c)).collect();
        let size = SizeF::new(distance_f(pts[0], pts[1]), distance_f(pts[0], pts[3]));
        if size.width == 0.0 && size.height == 0.0 {
            return None;
        }
        Some(RectangleSymbol::new(Arc::clone(symdef), pts[0], size, angle(pts[0], pts[1])))
    }

    /// A line text object (`CreateLineTextSymbol`); `None` for a definition that is not a text definition or a
    /// path that is too short.
    fn create_line_text_symbol(
        &mut self,
        obj: &OcadObject,
        symdef: &SymDefHandle,
    ) -> OcadResult<Option<Box<dyn Symbol>>> {
        let SymDefHandle::Text(t) = symdef else { return Ok(None) };
        let Some(path) = create_sym_path_if_long(&obj.coords)? else { return Ok(None) };
        let text = obj.text.clone().unwrap_or_default();
        self.check_font(t.font_name());
        Ok(Some(Box::new(LineTextSymbol::new(
            Arc::clone(t),
            path,
            text,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        ))))
    }

    /// A text object, formatted or not (`CreateTextSymbol`): the location is adjusted for the way OCAD aligns
    /// text (`GetOcadTopAdjustment`, `GetOcadFormattedHorizAdjustment`).
    fn create_text_symbol(
        &mut self,
        obj: &OcadObject,
        symdef: &SymDefHandle,
        formatted: bool,
    ) -> Option<Box<dyn Symbol>> {
        let SymDefHandle::Text(t) = symdef else { return None };
        if obj.coords.len() < if formatted { 4 } else { 1 } {
            return None;
        }
        let angle = angle_to_degrees(i32::from(obj.ang));
        let (location, width, top_adjust, left_adjust) = if formatted {
            let location = point_from_ocad_coord(obj.coords[3]);
            let width = distance_f(location, point_from_ocad_coord(obj.coords[2]));
            // OCAD adds an extra internal leading (incorrectly).
            (
                location,
                width,
                t.get_ocad_top_adjustment(true, self.version),
                t.get_ocad_formatted_horiz_adjustment(width),
            )
        } else {
            // OCAD top align uses the W height, while we use the font ascent: adjust for the small difference.
            (point_from_ocad_coord(obj.coords[0]), 0.0, t.get_ocad_top_adjustment(false, self.version), 0.0)
        };
        let location = adjust_text_location(location, top_adjust, left_adjust, angle);
        let lines = import_text_symbol_lines(obj.text.as_deref().unwrap_or(""));
        self.check_font(t.font_name());
        Some(Box::new(TextSymbol::new(
            Arc::clone(t),
            lines,
            location,
            angle,
            width,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        )))
    }

    /// A text of the image or layout layer (`CreateTextImageObject`).
    fn create_text_image_object(
        &mut self,
        index: &OcadIndex,
        obj: &OcadObject,
        symdef: &Arc<ImageSymDef>,
        layer: SymLayer,
        formatted: bool,
    ) -> Option<Box<dyn Symbol>> {
        let (is_visible, sort_order) = self.get_image_object_info(index.object_index, layer);
        if obj.coords.len() < if formatted { 4 } else { 1 } {
            return None;
        }
        let (font_name, font_size) = if self.version >= 12 && obj.object_string.is_some() && obj.object_string_type == 3
        {
            let p = OcadParamString::create_from_string(1, 0, obj.object_string.as_deref().unwrap_or(""));
            let ps = Some(&p);
            let name = p.first_field.clone().unwrap_or_default();
            let size = get_param_float(ps, 's', 27.0);
            if get_param_int(ps, 'b', 0) != 0 {
                self.symbol_not_renderable("OCAD 12 feature: text in layout layer with bold font", None);
            }
            if get_param_int(ps, 'i', 0) != 0 {
                self.symbol_not_renderable("OCAD 12 feature: text in layout layer with italic font", None);
            }
            if get_param_int(ps, 'a', 0) != 0 {
                self.symbol_not_renderable(
                    "OCAD 12 feature: text in layout layer with alignment other than left",
                    None,
                );
            }
            (name, size)
        } else if let Some(font) =
            self.layout_font_attributes.as_ref().and_then(|f| f.get(usize::from(index.layout_font)))
        {
            (font.font_name.clone(), font.font_size)
        } else {
            ("Arial".to_string(), 27.0)
        };
        let font_size = mm_from_points(font_size);
        let angle = angle_to_degrees(i32::from(obj.ang));
        let (location, width) = if formatted {
            let location = point_from_ocad_coord(obj.coords[3]);
            (location, distance_f(location, point_from_ocad_coord(obj.coords[2])))
        } else {
            (point_from_ocad_coord(obj.coords[0]), 0.0)
        };
        // OCAD top align uses the W height, while we use the font ascent; formatted text has an extra internal
        // leading (incorrectly).
        let top_adjust = symdef.get_ocad_top_adjustment(&font_name, font_size, formatted);
        let location = adjust_text_location(location, top_adjust, 0.0, angle);
        let lines = import_text_symbol_lines(obj.text.as_deref().unwrap_or(""));
        self.check_font(&font_name);
        Some(Box::new(ImageTextSymbol::new(
            Arc::clone(symdef),
            lines,
            color_from_compressed_cmyk(obj.col),
            &font_name,
            font_size,
            location,
            angle,
            width,
            is_visible,
            sort_order,
        )))
    }

    /// Adds the bitmaps of the layout layer (`CreateLayoutBitmaps` and `CreateImageBitmapObject`), loaded by the
    /// file loader of the map.
    fn create_layout_bitmaps(&mut self, symdef: &Arc<ImageSymDef>) -> OcadResult<()> {
        let loader = self.map.file_loader().cloned();
        for b in std::mem::take(&mut self.layout_bitmaps) {
            let sym = ImageBitmapSymbol::new(
                Arc::clone(symdef),
                b.path,
                b.position,
                b.mm_per_pix_x,
                b.mm_per_pix_y,
                b.embedded_data,
                b.is_visible,
                b.sort_order,
                loader.clone(),
            );
            self.map.add_symbol(Box::new(sym)).map_err(usage)?;
        }
        Ok(())
    }

    /// The visibility and sort order of an image or layout object (`GetImageObjectInfo`).
    fn get_image_object_info(&mut self, obj_index: i32, layer: SymLayer) -> (bool, i32) {
        let mut is_visible = true;
        let mut sort_order = self.image_object_sort_order;
        self.image_object_sort_order += 1;
        if layer == SymLayer::Layout {
            match self.layout_object_infos.as_ref().and_then(|d| d.get(&obj_index)) {
                Some(info) => {
                    is_visible = info.is_visible;
                    sort_order = info.sort_order;
                }
                None => {
                    is_visible = false;
                    sort_order = -1;
                }
            }
        }
        (is_visible, sort_order)
    }

    /// Records a reason why a definition cannot be rendered; reported only when objects use it
    /// (`SymdefIsNotRenderable`).
    fn symdef_is_not_renderable(&mut self, symdef: SymDefId, reason: &str) {
        self.non_renderable_symdefs.entry(symdef).or_default().push(reason.to_string());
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

    /// Checks once whether a font is installed, and records it when not (`CheckFont`).
    fn check_font(&mut self, font_name: &str) {
        if self.checked_font_names.insert(font_name.to_string())
            && !self.map.text_metrics_provider().text_face_is_installed(font_name)
        {
            self.missing_font_names.push(font_name.to_string());
        }
    }
}

/// A path for a line object: `None` with fewer than two coordinates or after fixing (the checks of
/// `CreateLineSymbol` and its siblings).
fn create_sym_path_if_long(coords: &[OcadCoord]) -> OcadResult<Option<SymPath>> {
    if coords.len() < 2 {
        return Ok(None);
    }
    create_sym_path(coords)
}

/// Bold for a weight of 500 or more, and italic.
fn text_effects(weight: i16, italic: bool) -> TextEffects {
    let mut effects = TextEffects::REGULAR.0;
    if weight >= 500 {
        effects |= TextEffects::BOLD.0;
    }
    if italic {
        effects |= TextEffects::ITALIC.0;
    }
    TextEffects(effects)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `FixOcadCoords` keeps good coordinates and the fixed ones of the C# test.
    #[test]
    fn fix_coords() {
        let coords = [OcadCoord::new(0, 0), OcadCoord::new(1, 0), OcadCoord::new(2, 0), OcadCoord::new(0, 0)];
        let fixed = fix_ocad_coords(&coords, false);
        assert!(matches!(fixed.coords, Cow::Borrowed(_)));
        assert_eq!(fixed.num_holes, 0);
    }

    /// The text lines drop the first blank line.
    #[test]
    fn text_lines() {
        assert_eq!(import_text_symbol_lines("\r\nab\r\ncd"), vec!["ab".to_string(), "cd".to_string()]);
        assert_eq!(import_text_symbol_lines("ab\r"), vec!["ab".to_string()]);
        assert!(import_text_symbol_lines("").is_empty());
    }

    /// Template paths follow `Path.GetFullPath`.
    #[test]
    fn template_paths() {
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(full_path("C:\\a\\b", "..\\c.jpg"), Some(format!("C:{sep}a{sep}c.jpg")));
        assert_eq!(full_path("C:\\a", "D:\\x\\y.bmp"), Some(format!("D:{sep}x{sep}y.bmp")));
        assert_eq!(full_path("C:\\a", ""), None);
    }
}
