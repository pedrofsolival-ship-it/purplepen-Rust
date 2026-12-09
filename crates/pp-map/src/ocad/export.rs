//! The OCAD exporter (`OcadExport.cs`, batch 12a): writes a [`Map`] as an OCAD file of version 6, 7, 8, 9, 10,
//! 11, 12 or 2018, with the binary records of [`super::format`] and [`super::symbols`].
//!
//! Differences from the C# class:
//!
//! - the exporter writes into memory ([`OcadExport::write_map_to_bytes`]); [`super::io`] writes the bytes to a
//!   file or encrypts them;
//! - errors (a bad version, a symbol definition that OCAD cannot hold, a string that does not fit) are
//!   [`OcadFileFormatException`]s; C# throws `ArgumentException` or fails an assertion;
//! - the combined definitions ([`crate::sym_def::LineComboSymDef`] and [`crate::sym_def::AreaComboSymDef`]) have no OCAD
//!   form: C# fails a `Debug.Fail` and writes nothing for them, here the export returns an error;
//! - floating-point numbers are written with the shortest text that reads back to the same value (Rust
//!   `Display`), where .NET can write an exponent (`1E-07`); both are read by the importer.

use super::binary::{OcadFileFormatException, OcadResult, OcadWriter, get_default_ocad_encoding};
use super::format::{
    OCAD_COLOR_MAP_4_BIT, OcadColorInfo, OcadColorSep, OcadCoord, OcadFileHeader, OcadIndex, OcadIndexBlock,
    OcadObject, OcadSetup, OcadStIndexBlock, OcadSymbolBlock, OcadSymbolHeader, ocad_color_map_8_bit,
    ocad_string_param as sp,
};
use super::io::is_ocad_file;
use super::lzw::LzwCompression;
use super::param_string::OcadParamString;
use super::symbols::{
    OcadAreaSymbol, OcadLineSymbol, OcadLineTextSymbol, OcadPointSymbol, OcadRectSymbol, OcadSymbol, OcadSymbolElt,
    OcadSymbolKind, OcadTextSymbol,
};
use crate::glyph::{Glyph, GlyphPart, GlyphPartKind};
use crate::map::{GpsReferenceInfo, Map, TemplateInfo};
use crate::sym_def::{
    AreaSymDef, GlyphInfo, GlyphLocation, LineLikeSymDef, LineStyle, LineSymDef, PatternFillMode, PointSymDef,
    PreferredSymbolKind, RectangleSymDef, SymDef, SymDefHandle, SymDefId, TextSymDef, TextSymDefHorizAlignment,
    TextSymDefVertAlignment, utf16_len,
};
use crate::sym_path::{PointKind, SymPath, SymPathWithHoles};
use crate::symbol::{
    AreaSymbol, GraphicsAreaSymbol, GraphicsLineSymbol, ImageAreaSymbol, ImageLineSymbol, LineSymbol, PointSymbol,
    RectangleSymbol, Symbol,
};
use crate::symbol::{ImageBitmapSymbol, ImageTextSymbol, LineTextSymbol, TextSymbol};
use crate::toolbox_icon::ToolboxIcon;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::color::Color;
use pp_graphics::geometry::{PointF, RectangleF, SizeF, points_from_mm};
use pp_graphics::graphics_target::TextEffects;
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::{SymColor, SymLayer};
use pp_graphics::util::color_distance;
use std::collections::HashMap;
use std::sync::Arc;

/// `float.ToString(CultureInfo.InvariantCulture)`: the shortest round-trip digits, with an exponent below 0.0001
/// and from 1E+09 (for example "-7.6293945E-06"), which Rust's `to_string` writes without exponent.
fn dn_f32(value: f32) -> String {
    pp_dotnet::round_trip::format_f32(value)
}

/// `double.ToString(CultureInfo.InvariantCulture)`: as `dn_f32`, from 1E+17 for large values.
fn dn_f64(value: f64) -> String {
    pp_dotnet::round_trip::format_f64(value)
}

/// Converts a length in millimetres to OCAD units of 0.01 mm (`ToOcadDimensions`).
pub fn to_ocad_dimensions(world_dimen: f32) -> i32 {
    (f64::from(world_dimen) * 100.0).round_ties_even() as i32
}

/// Converts a length in millimetres to a 16-bit OCAD value (`(short) ToOcadDimensions(...)`).
fn dim16(world_dimen: f32) -> i16 {
    to_ocad_dimensions(world_dimen) as i16
}

/// Converts degrees to OCAD angle units of 0.1 degree (`AngleToOcad`).
fn angle_to_ocad(degrees: f32) -> i16 {
    f64::from(degrees * 10.0f32).round_ties_even() as i32 as i16
}

/// The OCAD coordinate of a point (`OcadCoordFromPoint`): hundredths of a millimetre shifted by 8 bits.
fn ocad_coord_from_point(pt: PointF) -> OcadCoord {
    OcadCoord { x: to_ocad_dimensions(pt.x) << 8, y: to_ocad_dimensions(pt.y) << 8 }
}

/// The OCAD number of a color, 0 for none (`NumberOfColor`).
fn number_of_color(color: Option<&Arc<SymColor>>) -> i16 {
    color.map_or(0, |c| c.ocad_id())
}

/// The OCAD line style of a join and a cap (`OcadLineStyle(LineJoinMode, LineCapMode)`).
fn ocad_line_style(line_join: LineJoinMode, line_cap: LineCapMode) -> i16 {
    if line_cap == LineCapMode::Round {
        1
    } else if line_join == LineJoinMode::Bevel || line_join == LineJoinMode::Round {
        0
    } else {
        4
    }
}

/// The OCAD line style of a [`LineStyle`] (`OcadLineStyle(LineStyle)`, kept for the nearest color tests and the
/// framing; not used by the symbol writers).
pub fn ocad_line_style_of(line_style: LineStyle) -> i16 {
    match line_style {
        LineStyle::Rounded => 1,
        LineStyle::Mitered => 4,
        LineStyle::Beveled | LineStyle::FlatRounded => 0,
    }
}

/// The index in the OCAD color map nearest to a color, by the slow search of all the entries
/// (`NearestOcadColorSlow`).
pub fn nearest_ocad_color_slow(col: Color, use_8bit: bool) -> i32 {
    let color_map: Vec<Color> = if use_8bit { ocad_color_map_8_bit().to_vec() } else { OCAD_COLOR_MAP_4_BIT.to_vec() };
    let mut best_index = 0;
    let mut best_dist = f64::INFINITY;
    for (index, c) in color_map.iter().enumerate() {
        let dist = f64::from(color_distance(col, *c));
        if dist < best_dist {
            best_index = index as i32;
            best_dist = dist;
        }
    }
    best_index
}

/// The index in the OCAD color map nearest to a color: a computation for the 8-bit map, a search for the 4-bit
/// map (`NearestOcadColor`).
pub fn nearest_ocad_color(col: Color, use_8bit: bool) -> i32 {
    if use_8bit {
        let r_quintile = (i32::from(col.r) + 31) / 64;
        let g_quintile = (i32::from(col.g) + 31) / 64;
        let b_quintile = (i32::from(col.b) + 31) / 64;
        r_quintile * 25 + g_quintile * 5 + b_quintile
    } else {
        let mut best_index = 0;
        let mut best_dist = i32::MAX;
        for (index, c) in OCAD_COLOR_MAP_4_BIT.iter().enumerate() {
            let dist = color_distance(col, *c);
            if dist < best_dist {
                best_index = index as i32;
                best_dist = dist;
            }
        }
        best_index
    }
}

/// The icon of a symbol in OCAD form (`ToolboxIconToOcadIcon`).
fn toolbox_icon_to_ocad_icon(icon: &ToolboxIcon, version: i32) -> OcadResult<Vec<u8>> {
    if version <= 7 {
        // OCAD 6, 7: 4 bit color.
        let mut array = vec![0u8; 264];
        for row in 1..=22usize {
            for col in (1..=22usize).step_by(2) {
                let color_index1 = nearest_ocad_color(icon.get_pixel(col, row), false);
                let color_index2 = nearest_ocad_color(icon.get_pixel(col + 1, row), false);
                array[(22 - row) * 12 + (col - 1) / 2] = ((color_index1 << 4) + color_index2) as u8;
            }
        }
        Ok(array)
    } else {
        // OCAD 8, 9 and later: 8 bit color.
        let mut uncompressed = vec![0u8; 22 * 22];
        for row in 1..=22usize {
            for col in 1..=22usize {
                let color_index = nearest_ocad_color(icon.get_pixel(col, row), true);
                uncompressed[(22 - row) * 22 + (col - 1)] = if color_index > 128 { 0 } else { color_index as u8 };
            }
        }
        if version == 8 {
            // OCAD 8: compressed.
            let mut array = vec![0u8; 264];
            let mut compressed = vec![0xFFu8; 264 - 16];
            let mut compressor = LzwCompression::new();
            compressor
                .compress(&uncompressed, &mut compressed)
                .map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
            array[16..].copy_from_slice(&compressed);
            for b in array.iter_mut().take(16) {
                *b = 0xFF;
            }
            Ok(array)
        } else {
            // OCAD 9 and later: uncompressed.
            Ok(uncompressed)
        }
    }
}

/// Base64 text of bytes (`Convert.ToBase64String`).
fn to_base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(ALPHABET[(n >> 18) as usize & 63]));
        out.push(char::from(ALPHABET[(n >> 12) as usize & 63]));
        out.push(if chunk.len() > 1 { char::from(ALPHABET[(n >> 6) as usize & 63]) } else { '=' });
        out.push(if chunk.len() > 2 { char::from(ALPHABET[n as usize & 63]) } else { '=' });
    }
    out
}

/// The OCAD alignment code of a text alignment (`OcadTextAlignment`).
fn ocad_text_alignment(version: i32, horiz: TextSymDefHorizAlignment, vert: TextSymDefVertAlignment) -> i16 {
    use TextSymDefHorizAlignment as H;
    use TextSymDefVertAlignment as V;
    if version <= 9 {
        match horiz {
            H::Left => 0,
            H::Center => 1,
            H::Right => 2,
            H::Justified => 3,
            H::Default => 0,
        }
    } else {
        match horiz {
            H::Left => match vert {
                V::TopAscent => 8,
                V::Midpoint | V::MidpointAllLines => 4,
                _ => 0,
            },
            H::Right => match vert {
                V::TopAscent => 10,
                V::Midpoint | V::MidpointAllLines => 6,
                _ => 2,
            },
            H::Center => match vert {
                V::TopAscent => 9,
                V::Midpoint | V::MidpointAllLines => 5,
                V::Baseline | V::Bottom => 1,
                _ => 0,
            },
            H::Justified => 3,
            H::Default => 0,
        }
    }
}

/// The framing fields of a text symbol (the out parameters of `WriteFraming`).
struct FramingFields {
    mode: u8,
    flags: u8,
    name: String,
    color: i16,
    width: i16,
    size: i16,
    weight: i16,
    italic: bool,
    of_x: i16,
    of_y: i16,
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

/// The text of a text object, with the blank line rule of OCAD (`ExportTextSymbolLines`).
fn export_text_symbol_lines(lines: &[String]) -> String {
    let mut text = lines.join("\r\n");
    if lines.first().is_some_and(String::is_empty) {
        text.insert_str(0, "\r\n");
    }
    text
}

/// The sines and cosines of the C# text coordinate code use `(angle + 90.0) / 360.0 * 2 * Math.PI`.
fn rad90(angle: f32) -> f64 {
    (f64::from(angle) + 90.0) / 360.0 * 2.0 * std::f64::consts::PI
}

/// A layout object to write as a parameter string (`LayoutObject`).
struct LayoutObject<'a> {
    object_index: i32,
    symbol: &'a dyn Symbol,
}

/// A font of the layout objects of OCAD 11 (`LayoutObjectFont`).
#[derive(Debug, Clone, PartialEq)]
struct LayoutObjectFont {
    font_name: String,
    font_size: f32,
}

/// The exporter of OCAD files (`OcadExport`).
pub struct OcadExport<'a> {
    map: &'a Map,
    version: i32,
    writer: OcadWriter,
    filename: String,
    /// For OCAD 9 and later, the single color that a definition uses, -1 for none (`mapSymdefToSingleColor`).
    symdef_to_single_color: HashMap<SymDefId, i16>,
    layout_objects: Vec<LayoutObject<'a>>,
    layout_fonts: Vec<LayoutObjectFont>,
    symdef_to_id: HashMap<SymDefId, i32>,
}

impl<'a> OcadExport<'a> {
    /// Writes a map as an OCAD file of a version (6 to 12 or 2018) and returns the bytes
    /// (`WriteMap(Map, Stream, string, int, bool)`). `filename` is stored in the setup of OCAD 6 to 8. The saved
    /// OCAD information (setup and symbol header) is always used, as in `InputOutput.WriteFile`.
    pub fn write_map_to_bytes(map: &'a Map, filename: &str, version: i32) -> OcadResult<Vec<u8>> {
        if version < 6 || (version > 12 && version < 2018) || version > 2018 {
            return Err(OcadFileFormatException::new("Bad version number"));
        }
        let mut export = OcadExport {
            map,
            version,
            writer: OcadWriter::new(get_default_ocad_encoding()),
            filename: filename.to_string(),
            symdef_to_single_color: HashMap::new(),
            layout_objects: Vec::new(),
            layout_fonts: Vec::new(),
            symdef_to_id: HashMap::new(),
        };
        export.write_map()?;
        Ok(export.writer.into_bytes())
    }

    /// The body of `WriteMap`.
    fn write_map(&mut self) -> OcadResult<()> {
        let version = self.version;
        let mut header = OcadFileHeader {
            ocad_mark: 3245,
            section_mark: match version {
                7 => 7,
                8 => 2,
                _ => 0,
            },
            version: version as i16,
            subversion: match version {
                11 => 770,
                12 => 256,
                _ => 0,
            },
            ..OcadFileHeader::default()
        };
        header.write(&mut self.writer);

        if version <= 8 {
            self.write_symbol_header()?;
            let (pos, size) = self.write_setup()?;
            header.setup_pos = pos;
            header.setup_size = size;
        }
        header.first_sym_blk = self.write_symbols()?;
        header.first_idx_blk = self.write_objects()?;
        if version >= 8 {
            header.first_st_index_blk = self.write_string_parameters()?;
        }
        if version <= 8
            && let Some(info) = self.map.file_information().filter(|i| !i.is_empty())
        {
            let pos = self.writer.position();
            let chars: Vec<char> = info.chars().collect();
            self.writer.write_chars(&chars);
            header.info_pos = pos as i32;
            header.info_size = (self.writer.position() - pos) as i32;
        }
        self.writer.seek(0);
        header.write(&mut self.writer);
        Ok(())
    }

    /// Writes the setup structure; returns its position and size (`WriteSetup`).
    fn write_setup(&mut self) -> OcadResult<(i32, i32)> {
        let version = self.version;
        let map = self.map;
        let pos = self.writer.position();

        let mut setup = match map.ocad_setup_structure() {
            Some(s) => s.clone(),
            None => {
                let mut s = OcadSetup { r_grid_dist: 10.0, map_scale: 15000.0, ..OcadSetup::default() };
                if version < 8 {
                    s.draft_scale_x = s.map_scale;
                    s.draft_scale_y = s.map_scale;
                }
                s.print_scale = s.map_scale;
                s.zoom = 4.0;
                s
            }
        };

        setup.file_name = Some(self.filename.clone());
        setup.map_scale = f64::from(map.map_scale());
        setup.print_scale =
            if map.print_scale() != 0.0 { f64::from(map.print_scale()) } else { f64::from(map.map_scale()) };

        let print_area = map.print_area();
        if print_area != RectangleF::default() {
            // Note: bottom and top switched due to the Y-positive coordinate system.
            setup.pr_lower_left = ocad_coord_from_point(PointF { x: print_area.left(), y: print_area.top() });
            setup.pr_upper_right = ocad_coord_from_point(PointF { x: print_area.right(), y: print_area.bottom() });
        }

        let rw = map.real_world_coords();
        setup.real_world_ofs_x = rw.real_world_offset_x;
        setup.real_world_ofs_y = rw.real_world_offset_y;
        setup.real_world_angle = rw.real_world_angle;
        setup.real_world_grid = rw.real_world_grid_distance;
        setup.r_grid_dist = rw.paper_grid_distance;
        setup.real_world_coord = u16::from(rw.real_world_on);

        // The template of OCAD 7 and before; OCAD 8 and later use parameter strings. OCAD 7 supports one template.
        let templates = map.templates();
        if !templates.is_empty() && version <= 7 {
            let template = &templates[0];
            let file_name = template.absolute_file_name.clone().unwrap_or_default();
            let is_ocad_file_flag = match std::fs::read(&file_name) {
                Ok(bytes) => is_ocad_file(&bytes),
                Err(_) => std::path::Path::new(&file_name).extension().is_some_and(|e| e == "ocd"),
            };
            setup.template_enabled = if version == 7 && is_ocad_file_flag { 2 } else { 1 };
            setup.draft_scale_x = f64::from(map.map_scale());
            setup.draft_scale_y = f64::from(map.map_scale());
            setup.template_file_name = Some(file_name);
            setup.temp_offset = ocad_coord_from_point(template.center_point);
            setup.r_temp_ang = f64::from(template.angle) / 180.0 * std::f64::consts::PI;
            setup.temp_resol = f64::from(template.dpi).round_ties_even() as i32 as i16;
            setup.hide_temp = if template.visible && !map.hide_templates() { 0 } else { 1 };
        }

        setup.write(&mut self.writer, version);
        let size = self.writer.position() - pos;
        Ok((pos as i32, size as i32))
    }

    /// Writes the symbol header with the colors (`WriteSymbolHeader`).
    fn write_symbol_header(&mut self) -> OcadResult<()> {
        let mut symheader = match self.map.ocad_symbol_header_structure() {
            Some(h) => h.clone(),
            None => OcadSymbolHeader {
                black_ang: 450,
                black_freq: 1500,
                cyan_ang: 150,
                cyan_freq: 1500,
                magenta_ang: 750,
                magenta_freq: 1500,
                yellow_ang: 0,
                yellow_freq: 1500,
                a_color_sep: vec![OcadColorSep::default(); 32],
                ..OcadSymbolHeader::default()
            },
        };

        let colors = self.map.all_colors();
        if colors.len() > symheader.a_color_info.len() {
            return Err(OcadFileFormatException::new("Too many colors for this OCAD version."));
        }
        symheader.n_colors = colors.len() as i16;
        let mut i = colors.len();
        for color in &colors {
            i -= 1;
            let (cyan, magenta, yellow, black) = color.get_cmyk().unwrap_or((0.0, 0.0, 0.0, 0.0));
            let byte = |v: f32| f64::from(200.0f32 * v).round_ties_even() as u8;
            symheader.a_color_info[i] = OcadColorInfo {
                color_num: color.ocad_id(),
                color_name: Some(color.name().unwrap_or("").to_string()),
                color: super::format::OcadCmyk {
                    cyan: byte(cyan),
                    magenta: byte(magenta),
                    yellow: byte(yellow),
                    black: byte(black),
                },
                overprint: if color.overprint() { -1 } else { 0 },
                sep_percentage: vec![255; 32],
            };
        }
        for slot in symheader.a_color_info.iter_mut().skip(colors.len()) {
            *slot = OcadColorInfo::default();
        }
        symheader.write(&mut self.writer);
        Ok(())
    }

    /// Writes all the symbol definitions; returns the position of the first symbol block (`WriteSymbols`).
    fn write_symbols(&mut self) -> OcadResult<i32> {
        let mut first_symbol_block = 0;
        let mut offset_prev_block = 0usize;
        let mut curr_block = OcadSymbolBlock::default();
        let symdefs: Vec<SymDefHandle> = self.map.all_symdefs().to_vec();
        let total = symdefs.len();
        let mut index = 0usize;
        let mut count = 0usize;
        for symdef in &symdefs {
            count += 1;
            // Graphics and image definitions are not written to the OCAD file.
            if !matches!(symdef, SymDefHandle::Graphics(_) | SymDefHandle::Image(_)) {
                curr_block.file_pos[index] = self.writer.position() as i32;
                self.write_symbol_def(symdef)?;
                index += 1;
            }
            if index == 256 || count == total {
                index = 0;
                let current = self.writer.position();
                if offset_prev_block == 0 {
                    first_symbol_block = current as i32;
                } else {
                    self.writer.seek(offset_prev_block);
                    self.writer.write_i32(current as i32);
                    self.writer.seek(current);
                }
                curr_block.write(&mut self.writer);
                offset_prev_block = current;
                curr_block = OcadSymbolBlock::default();
            }
        }
        Ok(first_symbol_block)
    }

    /// Writes one definition (`WriteSymbolDef`).
    fn write_symbol_def(&mut self, symdef: &SymDefHandle) -> OcadResult<()> {
        match symdef {
            SymDefHandle::Line(d) => match Arc::clone(d).into_line_sym_def() {
                Some(line) => self.write_line_sym_def(&line),
                None => Err(OcadFileFormatException::new("A combined line symbol cannot be written to an OCAD file.")),
            },
            SymDefHandle::Point(d) => self.write_point_sym_def(d),
            SymDefHandle::Area(d) => match Arc::clone(d).into_area_sym_def() {
                Some(area) => self.write_area_sym_def(&area),
                None => Err(OcadFileFormatException::new("A combined area symbol cannot be written to an OCAD file.")),
            },
            SymDefHandle::Text(d) => {
                if d.preferred_kind() == PreferredSymbolKind::LineText {
                    self.write_line_text_sym_def(d)
                } else {
                    self.write_text_sym_def(d)
                }
            }
            SymDefHandle::Rectangle(d) => self.write_rectangle_sym_def(d),
            SymDefHandle::Graphics(_) | SymDefHandle::Image(_) | SymDefHandle::Hole => {
                Err(OcadFileFormatException::new("Unknown symbol definition kind."))
            }
        }
    }

    /// The OCAD number of a definition (`OcadIdFromSymdef`).
    fn ocad_id_from_symdef(&mut self, symdef: &dyn SymDef) -> i32 {
        if let Some(&id) = self.symdef_to_id.get(&symdef.id()) {
            return id;
        }
        let id = match self.parse_ocad_id_from_string(symdef.symbol_id()) {
            Some(id) => id,
            None => self.find_unused_ocad_id(),
        };
        self.symdef_to_id.insert(symdef.id(), id);
        id
    }

    /// The OCAD number of a symbol id for the version, `None` when there is none (`ParseOcadIdFromString`).
    fn parse_ocad_id_from_string(&self, symbol_id: &str) -> Option<i32> {
        // `AllowLeadingSign`: an optional sign and digits.
        fn parse_signed(s: &str) -> Option<i32> {
            let digits = s.strip_prefix(['-', '+']).unwrap_or(s);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse::<i32>().ok()
        }
        // `NumberStyles.None`: digits only.
        fn parse_unsigned(s: &str) -> Option<i32> {
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            s.parse::<i32>().ok()
        }
        let parts: Vec<&str> = symbol_id.split('.').collect();
        if parts.len() == 1 {
            let int_part = parse_signed(parts[0])?;
            if int_part < 0 {
                Some(int_part)
            } else if self.version >= 9 {
                Some(int_part.wrapping_mul(1000))
            } else if int_part <= 999 {
                Some(int_part * 10)
            } else {
                None
            }
        } else if parts.len() == 2 {
            let int_part = parse_unsigned(parts[0])?;
            let frac_part = parse_unsigned(parts[1])?;
            if self.version >= 9 {
                Some(int_part.wrapping_mul(1000).wrapping_add(frac_part))
            } else if int_part <= 999 {
                Some(int_part * 10 + frac_part)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// An OCAD number that no definition uses, from 920 (`FindUnusedOcadId`).
    fn find_unused_ocad_id(&self) -> i32 {
        let mut integer_part = 920;
        let mut frac_part = 0;
        loop {
            let id_string = format!("{integer_part}.{frac_part}");
            let ocad_id =
                if self.version >= 9 { integer_part * 1000 + frac_part } else { integer_part * 10 + frac_part };
            if self.map.symdef_from_symbol_id(&id_string).is_none()
                && !self.symdef_to_id.values().any(|&v| v == ocad_id)
            {
                return ocad_id;
            }
            frac_part += 1;
            if frac_part >= 10 {
                integer_part += 1;
                frac_part = 0;
            }
        }
    }

    /// A symbol with the common parts filled in (`FillInCommonSymdef`) and the kind-specific part given.
    fn common_symbol(&mut self, symdef: &dyn SymDef, kind: OcadSymbolKind) -> OcadResult<OcadSymbol> {
        let version = self.version;
        let mut symbol = OcadSymbol {
            size: 0,
            sym: self.ocad_id_from_symdef(symdef),
            otp: 0,
            sym_tp: 0,
            flags: 0,
            extent: 0,
            selected: false,
            status: 0,
            tool: 0,
            fr_width: 0,
            cs_mode: 0,
            cs_obj_type: 0,
            cs_cd_flags: 0,
            file_pos: 0,
            group: 0,
            color_set: vec![0; 32],
            n_colors: 0,
            colors_used: Vec::new(),
            description: None,
            icon_bits: Vec::new(),
            symbol_tree_group: None,
            kind,
        };

        let mut colors_used: Vec<i16> = Vec::with_capacity(2);
        for symcolor in self.map.all_colors() {
            if symdef.has_color(&symcolor) {
                let colorid = i32::from(number_of_color(Some(&symcolor)));
                if version <= 8 && (0..=255).contains(&colorid) {
                    symbol.color_set[(colorid / 8) as usize] |= 1 << (colorid % 8);
                }
                if version >= 9 {
                    colors_used.push(colorid as i16);
                }
            }
        }
        if version >= 9 {
            symbol.n_colors = colors_used.len() as i16;
            let single = if colors_used.len() == 1 { colors_used[0] } else { -1 };
            self.symdef_to_single_color.insert(symdef.id(), single);
            symbol.colors_used = colors_used;
        }

        symbol.description = Some(symdef.name().to_string());
        symbol.icon_bits = toolbox_icon_to_ocad_icon(&symdef.base().toolbox_image(), version)?;
        if version == 8 {
            symbol.flags |= 2;
        }
        let visible = match self.map.all_symdefs().iter().find(|d| d.sym_def().id() == symdef.id()) {
            Some(handle) => self.map.is_symdef_visible(handle),
            None => true,
        };
        if !visible {
            symbol.status = 2;
        }
        Ok(symbol)
    }

    /// Writes a line definition (`WriteLineSymDef`).
    fn write_line_sym_def(&mut self, symdef: &LineSymDef) -> OcadResult<()> {
        let version = self.version;
        let mut s = OcadLineSymbol::default();

        let line_ends = ocad_line_style(symdef.main_line_join(), symdef.main_line_cap()) as u16;
        s.line_color = symdef.line_color().map_or(0, |c| c.ocad_id());
        s.line_width = dim16(symdef.line_thickness());
        s.dist_from_start = 0;
        s.dist_to_end = 0;
        s.line_ends = line_ends;

        let glyphs: Vec<GlyphInfo> = symdef.glyphs().unwrap_or_default();
        let mut start_glyph: Option<usize> = None;
        let mut end_glyph: Option<usize> = None;
        let mut corner_glyph: Option<usize> = None;
        let mut dash_centered_glyph: Option<usize> = None;
        let mut gap_centered_glyph: Option<usize> = None;
        let mut spaced_glyph: Option<usize> = None;
        let mut spaced_offset_glyph: Option<usize> = None;
        let secondary_glyph: Option<usize> = None;

        for (i, g) in glyphs.iter().enumerate() {
            match g.location {
                GlyphLocation::Corners | GlyphLocation::CornersIgnoreEnds => corner_glyph = Some(i),
                GlyphLocation::DashCenters => dash_centered_glyph = Some(i),
                GlyphLocation::End => end_glyph = Some(i),
                GlyphLocation::GapCenters => gap_centered_glyph = Some(i),
                GlyphLocation::Spaced | GlyphLocation::SpacedDecrease => spaced_glyph = Some(i),
                GlyphLocation::SpacedOffset => spaced_offset_glyph = Some(i),
                GlyphLocation::Start => start_glyph = Some(i),
                _ => {}
            }
        }

        let dash_info = if symdef.is_dashed() { symdef.dashes() } else { Default::default() };
        if symdef.is_dashed() {
            s.main_length = dim16(dash_info.dash_length);
            s.end_length = dim16(dash_info.first_dash_length);
            s.main_gap = dim16(dash_info.gap_length);
            s.min_sym = (dash_info.min_gaps - 1) as i16;
            s.sec_gap = if dash_info.secondary_middle_gaps > 0 { dim16(dash_info.secondary_middle_length) } else { 0 };
            s.end_gap = if dash_info.secondary_end_gaps > 0 { dim16(dash_info.secondary_end_length) } else { 0 };
        } else {
            s.main_length = 0;
            s.end_length = 0;
            s.main_gap = 0;
            s.sec_gap = 0;
            s.min_sym = 0;
        }

        // The primary glyph is the one centered on gaps.
        let mut prim_glyph = gap_centered_glyph;

        let spaced_is_decrease = spaced_glyph.is_some_and(|i| glyphs[i].location == GlyphLocation::SpacedDecrease);
        if let (Some(i), true) = (spaced_glyph, spaced_is_decrease) {
            // Decreasing symbol.
            s.main_length = dim16(glyphs[i].distance);
            s.end_length = dim16(glyphs[i].first_distance);
            s.min_sym = (glyphs[i].minimum - 1) as i16;
            s.dec_mode = if glyphs[i].decrease_both_ends { 2 } else { 1 };
            s.dec_last = (f64::from(glyphs[i].decrease_limit * 100.0f32)).round_ties_even() as i32 as i16;
            prim_glyph = Some(i);
        } else if let (Some(i), true) = (spaced_glyph, !symdef.is_dashed() || symdef.line_thickness() == 0.0) {
            // The spaced glyph is the primary one, since there are no dashes.
            s.main_length = dim16(glyphs[i].distance);
            s.end_length = dim16(glyphs[i].first_distance);
            s.main_gap = 0;
            s.sec_gap = 0;
            s.min_sym = (glyphs[i].minimum - 1) as i16;
            prim_glyph = Some(i);
        } else if let (Some(i), true) = (spaced_offset_glyph, !symdef.is_dashed() || symdef.line_thickness() == 0.0) {
            // The spaced offset glyph is the primary one, since there are no dashes.
            s.main_length = dim16(glyphs[i].distance);
            s.end_length = dim16(glyphs[i].first_distance);
            s.main_gap = 0;
            s.sec_gap = 0;
            s.min_sym = (glyphs[i].minimum - 1) as i16;
        } else if let (Some(i), true) = (
            dash_centered_glyph,
            gap_centered_glyph.is_none()
                && symdef.is_dashed()
                && dash_info.secondary_middle_gaps == 0
                && dash_info.secondary_end_gaps == 0,
        ) {
            // Use the secondary gaps to represent the primary gaps.
            s.min_sym = s.min_sym.wrapping_add(1);
            s.main_length = s.main_length.wrapping_add(s.main_gap);
            s.sec_gap = s.main_gap;
            s.main_gap = 0;
            s.end_length = ((i32::from(s.main_length) + 1) / 2) as i16;
            prim_glyph = Some(i);
        }

        if symdef.has_second_line() {
            s.fr_color = number_of_color(symdef.second_line_color());
            s.fr_width = dim16(symdef.second_thickness());
            s.fr_style = ocad_line_style(symdef.second_line_join(), symdef.second_line_cap());
        }

        if symdef.is_double_line() {
            let d = symdef.double_lines();
            s.dbl_mode = 1; // may be changed below.
            s.dbl_width = dim16(d.double_thick);
            if d.double_fill_color.is_some() {
                s.dbl_flags |= 1;
                s.dbl_fill_color = number_of_color(d.double_fill_color.as_ref());
            }
            if d.double_left_color.is_some() {
                s.dbl_left_color = number_of_color(d.double_left_color.as_ref());
                s.dbl_left_width = dim16(d.double_left_width);
            }
            if d.double_right_color.is_some() {
                s.dbl_right_color = number_of_color(d.double_right_color.as_ref());
                s.dbl_right_width = dim16(d.double_right_width);
            }
            if d.double_left_dashed || d.double_right_dashed || d.double_fill_dashed {
                s.dbl_length = dim16(d.double_dashes.dash_length);
                s.dbl_gap = dim16(d.double_dashes.gap_length);
                s.dbl_mode = if d.double_fill_dashed {
                    4
                } else if d.double_right_dashed {
                    3
                } else {
                    2
                };
            }
        }

        if symdef.is_shortened() {
            let sh = symdef.shortening();
            s.dist_from_start = dim16(sh.shorten_beginning);
            s.dist_to_end = dim16(sh.shorten_end);
            if sh.pointy_ends {
                s.line_ends |= 2;
            }
        }

        if let Some(i) = prim_glyph {
            let g = &glyphs[i];
            s.n_prim_sym = g.number as i16;
            s.prim_sym_dist = dim16(g.spacing);
            let (elts, size) = self.symbol_elts_from_glyph(&g.glyph);
            s.prim_d_elts = elts;
            s.prim_d_size = size;
        }

        let mut ocad11_flags: i32 = 1;
        if let Some(i) = spaced_offset_glyph {
            let (elts, size) = self.symbol_elts_from_glyph(&glyphs[i].glyph);
            s.sec_d_elts = elts;
            s.sec_d_size = size;
            ocad11_flags |= OcadLineSymbol::SYMBOL_FLAG_SEC;
        }
        if let Some(i) = secondary_glyph {
            let (elts, size) = self.symbol_elts_from_glyph(&glyphs[i].glyph);
            s.sec_d_elts = elts;
            s.sec_d_size = size;
            ocad11_flags |= OcadLineSymbol::SYMBOL_FLAG_SEC;
        }
        if let Some(i) = start_glyph {
            let (elts, size) = self.symbol_elts_from_glyph(&glyphs[i].glyph);
            s.start_d_elts = elts;
            s.start_d_size = size;
            ocad11_flags |= OcadLineSymbol::SYMBOL_FLAG_START;
        }
        if let Some(i) = end_glyph {
            let (elts, size) = self.symbol_elts_from_glyph(&glyphs[i].glyph);
            s.end_d_elts = elts;
            s.end_d_size = size;
            ocad11_flags |= OcadLineSymbol::SYMBOL_FLAG_END;
        }
        if let Some(i) = corner_glyph {
            let (elts, size) = self.symbol_elts_from_glyph(&glyphs[i].glyph);
            s.corner_d_elts = elts;
            s.corner_d_size = size;
            ocad11_flags |= OcadLineSymbol::SYMBOL_FLAG_CORNER;
        }
        if version >= 11 {
            s.use_symbol_flags = ocad11_flags as u8;
        }

        let mut symbol = self.common_symbol(symdef, OcadSymbolKind::Line(Box::new(s)))?;
        symbol.otp = 2;
        symbol.sym_tp = 0;
        symbol.extent = i32::from(dim16(symdef.max_thickness() / 2.0));
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// Writes a point definition (`WritePointSymDef`).
    fn write_point_sym_def(&mut self, symdef: &PointSymDef) -> OcadResult<()> {
        let version = self.version;
        let (elts, size) = self.symbol_elts_from_glyph(symdef.glyph());
        let kind = OcadSymbolKind::Point(OcadPointSymbol { data_size: size, reserved: 0, symbol_elts: elts });
        let mut symbol = self.common_symbol(symdef, kind)?;
        symbol.otp = 1;
        symbol.sym_tp = 0;
        symbol.extent = i32::from(dim16(symdef.radius()));
        if symdef.allow_rotation() {
            symbol.flags |= 1;
        }
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// Writes an area definition (`WriteAreaSymDef`).
    fn write_area_sym_def(&mut self, symdef: &AreaSymDef) -> OcadResult<()> {
        let version = self.version;
        let mut s = OcadAreaSymbol { fill_on: symdef.fill_color().is_some(), ..OcadAreaSymbol::default() };
        if let Some(c) = symdef.fill_color() {
            s.fill_color = c.ocad_id();
        }

        if let Some(border) = symdef.border_symdef() {
            // A border symbol: supported directly in OCAD 9; emulated by additional objects in 6 to 8, which is
            // not done (as in C#).
            if version >= 9 {
                s.border_on = true;
                s.border_sym = self.ocad_id_from_symdef(border.as_ref());
            }
        }

        if symdef.has_hatching() {
            // Only the first two hatchings, and the second only if it matches the first in all but angle.
            let hatchings = symdef.get_hatchings();
            s.hatch_mode = 1;
            s.hatch_color = hatchings[0].hatch_color.ocad_id();
            s.hatch_line_width = dim16(hatchings[0].hatch_width);
            s.hatch_dist = if version >= 9 {
                dim16(hatchings[0].hatch_spacing)
            } else {
                dim16(hatchings[0].hatch_spacing - hatchings[0].hatch_width)
            };
            s.hatch_angle1 = angle_to_ocad(hatchings[0].hatch_angle);
            if hatchings.len() > 1
                && Arc::ptr_eq(&hatchings[1].hatch_color, &hatchings[0].hatch_color)
                && hatchings[1].hatch_width == hatchings[0].hatch_width
                && hatchings[1].hatch_spacing == hatchings[0].hatch_spacing
            {
                s.hatch_mode = 2;
                s.hatch_angle2 = angle_to_ocad(hatchings[1].hatch_angle);
            }
        } else {
            s.hatch_mode = 0;
        }

        if symdef.has_pattern() {
            // Only the first pattern.
            let p = &symdef.get_patterns()[0];
            s.struct_mode = if p.offset_rows { 2 } else { 1 };
            s.struct_width = dim16(p.pattern_width);
            s.struct_height = dim16(p.pattern_height);
            s.struct_angle = angle_to_ocad(p.pattern_angle);
            let (elts, size) = self.symbol_elts_from_glyph(&p.pattern_glyph);
            s.struct_elts = elts;
            s.data_size = size;
            if version >= 12 {
                s.struct_draw = match p.pattern_fill_mode {
                    PatternFillMode::Clip => 0,
                    PatternFillMode::CompletelyInside => 1,
                    PatternFillMode::CenterInside => 2,
                    PatternFillMode::PartiallyInside => 3,
                };
                if p.irregular {
                    s.struct_irregular_var_x = (100.0 * f64::from(p.irregular_var_x)).round_ties_even() as i32 as u8;
                    s.struct_irregular_var_y = (100.0 * f64::from(p.irregular_var_y)).round_ties_even() as i32 as u8;
                    s.struct_irregular_min_dist = dim16(p.irregular_min_dist);
                } else {
                    s.struct_irregular_var_x = 0;
                    s.struct_irregular_var_y = 0;
                    s.struct_irregular_min_dist = 0;
                }
            } else {
                s.struct_draw = 0;
            }
        } else {
            s.struct_mode = 0;
        }

        let mut symbol = self.common_symbol(symdef, OcadSymbolKind::Area(s))?;
        symbol.otp = 3;
        symbol.sym_tp = 0;
        symbol.extent = 0;
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// Writes a rectangle definition (`WriteRectangleSymDef`).
    fn write_rectangle_sym_def(&mut self, symdef: &RectangleSymDef) -> OcadResult<()> {
        let version = self.version;
        let mut s = OcadRectSymbol {
            line_color: symdef.line_color().map_or(0, |c| c.ocad_id()),
            line_width: dim16(symdef.line_thickness()),
            radius: dim16(symdef.corner_radius()),
            grid_flags: symdef.grid_flags(),
            cell_width: dim16(symdef.cell_width()),
            cell_height: dim16(symdef.cell_height()),
            unnum_cells: symdef.unnumbered_cells() as i16,
            unnum_text: symdef.unnumbered_text().map(str::to_string),
            ..OcadRectSymbol::default()
        };
        if version >= 10 {
            s.font_size = (f64::from(points_from_mm(symdef.text_size())) * 10.0).round_ties_even() as i32 as i16;
        }
        let mut symbol = self.common_symbol(symdef, OcadSymbolKind::Rect(s))?;
        symbol.otp = if version >= 9 { 7 } else { 5 };
        symbol.sym_tp = 0;
        symbol.extent = i32::from(dim16(symdef.line_thickness() / 2.0));
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// The framing fields of a text definition (`WriteFraming`).
    fn framing_fields(&self, symdef: &TextSymDef) -> FramingFields {
        use crate::sym_def::FramingStyle;
        let version = self.version;
        let framing = symdef.framing();
        let mut f = FramingFields {
            mode: 0,
            flags: 0,
            name: String::new(),
            color: 0,
            width: 0,
            size: 0,
            weight: 400,
            italic: false,
            of_x: 0,
            of_y: 0,
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let color = number_of_color(framing.framing_color.as_ref());
        match framing.framing_style {
            FramingStyle::None => {}
            FramingStyle::Line => {
                if version >= 7 {
                    f.mode = 2;
                    if version == 7 {
                        f.width = dim16(framing.line_width);
                    } else {
                        f.size = dim16(framing.line_width);
                    }
                    f.color = color;
                    f.flags = match framing.line_style {
                        LineStyle::Rounded => 1,
                        LineStyle::Beveled => 2,
                        _ => 3,
                    };
                }
            }
            FramingStyle::Shadow => {
                if version >= 9 {
                    f.mode = 1;
                    f.color = color;
                    f.of_x = dim16(framing.shadow_x);
                    f.of_y = dim16(framing.shadow_y);
                } else if version <= 7 {
                    f.mode = 1;
                    f.color = color;
                    f.of_x = dim16(framing.shadow_x);
                    f.of_y = dim16(framing.shadow_y);
                    f.name = symdef.font_name().to_string();
                    f.italic = symdef.text_effects().contains(TextEffects::ITALIC);
                    f.weight = if symdef.text_effects().contains(TextEffects::BOLD) { 700 } else { 400 };
                    f.size =
                        (f64::from(points_from_mm(symdef.font_em_height())) * 10.0).round_ties_even() as i32 as i16;
                }
            }
            FramingStyle::Rectangle => {
                if version >= 9 {
                    f.mode = 3;
                    f.color = color;
                    f.left = dim16(framing.rect_border_left);
                    f.top = dim16(framing.rect_border_top);
                    f.right = dim16(framing.rect_border_right);
                    f.bottom = dim16(framing.rect_border_bottom);
                }
            }
        }
        f
    }

    /// Writes a text definition (`WriteTextSymDef`).
    fn write_text_sym_def(&mut self, symdef: &TextSymDef) -> OcadResult<()> {
        let version = self.version;
        let mut s = OcadTextSymbol::default();
        if let Some(c) = symdef.font_color() {
            s.font_color = c.ocad_id();
        }
        s.italic = symdef.text_effects().contains(TextEffects::ITALIC);
        s.weight = if symdef.text_effects().contains(TextEffects::BOLD) { 700 } else { 400 };
        s.alignment = ocad_text_alignment(version, symdef.font_alignment(), symdef.vert_alignment());
        s.font_size = (f64::from(points_from_mm(symdef.font_em_height())) * 10.0).round_ties_even() as i32 as i16;
        s.font_name = Some(symdef.font_name().to_string());
        s.line_space =
            (f64::from(symdef.line_spacing() * 100.0f32 / symdef.font_em_height())).round_ties_even() as i32 as i16;
        let underline = symdef.underline();
        s.para_space = if underline.underline_on {
            dim16(symdef.para_spacing() - underline.underline_distance - underline.underline_width)
        } else {
            dim16(symdef.para_spacing())
        };
        s.indent_first = dim16(symdef.first_indent());
        s.indent_other = dim16(symdef.rest_indent());
        s.char_space = (f64::from(symdef.char_spacing() * 100.0f32)).round_ties_even() as i32 as i16;
        s.word_space = (f64::from(symdef.word_spacing() * 100.0f32)).round_ties_even() as i32 as i16;

        if let Some(tabs) = symdef.tabs().filter(|t| !t.is_empty()) {
            s.n_tabs = tabs.len().min(32) as i16;
            for (slot, tab) in s.tabs.iter_mut().zip(tabs).take(s.n_tabs as usize) {
                *slot = i32::from(dim16(*tab));
            }
        }

        let f = self.framing_fields(symdef);
        s.fr_mode = f.mode;
        s.fr_flags = f.flags;
        s.fr_name = Some(f.name);
        s.fr_color = f.color;
        s.fr_size = f.size;
        s.fr_weight = f.weight;
        s.fr_italic = f.italic;
        s.fr_of_x = f.of_x;
        s.fr_of_y = f.of_y;
        let fr_width = f.width;
        s.fr_left = f.left;
        s.fr_top = f.top;
        s.fr_right = f.right;
        s.fr_bottom = f.bottom;

        if underline.underline_on {
            s.lb_on = true;
            s.lb_color = number_of_color(underline.underline_color.as_ref());
            s.lb_dist = dim16(underline.underline_distance);
            s.lb_width = dim16(underline.underline_width);
        }

        if let Some(center) = symdef.center_point_symdef() {
            // A center point symbol: supported directly in OCAD 10 and later; not emulated before.
            if version >= 10 {
                s.point_sym_on = true;
                s.point_sym = self.ocad_id_from_symdef(center.as_ref());
            }
        }

        let mut symbol = self.common_symbol(symdef, OcadSymbolKind::Text(Box::new(s)))?;
        symbol.otp = 4;
        symbol.sym_tp = 1;
        symbol.fr_width = fr_width;
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// Writes a line text definition (`WriteLineTextSymDef`).
    fn write_line_text_sym_def(&mut self, symdef: &TextSymDef) -> OcadResult<()> {
        let version = self.version;
        let mut s = OcadLineTextSymbol::default();
        if let Some(c) = symdef.font_color() {
            s.font_color = c.ocad_id();
        }
        s.italic = symdef.text_effects().contains(TextEffects::ITALIC);
        s.weight = if symdef.text_effects().contains(TextEffects::BOLD) { 700 } else { 400 };
        s.alignment = ocad_text_alignment(version, symdef.font_alignment(), symdef.vert_alignment());
        s.font_size = (f64::from(points_from_mm(symdef.font_em_height())) * 10.0).round_ties_even() as i32 as i16;
        s.font_name = Some(symdef.font_name().to_string());
        s.char_space = (f64::from(symdef.char_spacing() * 100.0f32)).round_ties_even() as i32 as i16;
        s.word_space = (f64::from(symdef.word_spacing() * 100.0f32)).round_ties_even() as i32 as i16;

        let f = self.framing_fields(symdef);
        s.fr_mode = f.mode;
        s.fr_flags = f.flags;
        s.fr_name = Some(f.name);
        s.fr_color = f.color;
        s.fr_size = f.size;
        s.fr_weight = f.weight;
        s.fr_italic = f.italic;
        s.fr_of_x = f.of_x;
        s.fr_of_y = f.of_y;
        let fr_width = f.width;

        let mut symbol = self.common_symbol(symdef, OcadSymbolKind::LineText(s))?;
        symbol.fr_width = fr_width;
        if version < 9 {
            symbol.otp = 2;
            symbol.sym_tp = 1;
        } else {
            symbol.otp = 6;
            symbol.sym_tp = 0;
        }
        symbol.write(&mut self.writer, version);
        Ok(())
    }

    /// The elements of a glyph and their total size in units of 8 bytes (`SymbolEltsFromGlyph`).
    fn symbol_elts_from_glyph(&self, glyph: &Glyph) -> (Vec<OcadSymbolElt>, i16) {
        let mut datasize: i16 = 0;
        let mut elts = Vec::new();
        for part in glyph.get_parts() {
            let elt = self.symbol_elt_from_glyph_part(part);
            datasize = datasize.wrapping_add((2 + i32::from(elt.st_n_poly)) as i16);
            elts.push(elt);
        }
        (elts, datasize)
    }

    /// One element of a glyph (`SymbolEltFromGlyphPart`).
    fn symbol_elt_from_glyph_part(&self, part: &GlyphPart) -> OcadSymbolElt {
        let mut elt = OcadSymbolElt { st_color: part.color.ocad_id(), ..OcadSymbolElt::default() };
        match part.kind {
            GlyphPartKind::Area => {
                elt.st_type = 2;
                elt.st_coords =
                    part.area_path.as_ref().map(|p| self.coords_from_sym_path_with_holes(p)).unwrap_or_default();
            }
            GlyphPartKind::Line => {
                elt.st_type = 1;
                elt.st_flags = ocad_line_style(part.line_join, part.line_cap) as u16;
                elt.st_line_width = dim16(part.line_width);
                elt.st_coords = part.path.as_ref().map(|p| self.coords_from_sym_path(p)).unwrap_or_default();
            }
            GlyphPartKind::Circle => {
                elt.st_type = 3;
                elt.st_line_width = dim16(part.line_width);
                elt.st_diameter =
                    if self.version > 8 { dim16(part.circle_diam - part.line_width) } else { dim16(part.circle_diam) };
                elt.st_coords = vec![ocad_coord_from_point(part.point)];
            }
            GlyphPartKind::FilledCircle => {
                elt.st_type = 4;
                elt.st_diameter = dim16(part.circle_diam);
                elt.st_coords = vec![ocad_coord_from_point(part.point)];
            }
        }
        elt.st_n_poly = elt.st_coords.len() as i16;
        elt
    }

    /// The OCAD coordinates of a path, with the flags of the point kinds (`CoordsFromSymPath`).
    fn coords_from_sym_path(&self, path: &SymPath) -> Vec<OcadCoord> {
        let points = path.points();
        let kinds = path.point_kinds();
        let flags = path.start_stop_flags();
        let mut length = points.len();
        if path.last_point_synthesized() {
            length -= 1;
        }
        let mut coords = Vec::with_capacity(length);
        for i in 0..length {
            let mut c = ocad_coord_from_point(points[i]);
            match kinds[i] {
                PointKind::Normal | PointKind::Interpolated => {}
                PointKind::Dash => {
                    if self.version >= 7 {
                        c.y |= 8;
                    }
                }
                PointKind::Corner => c.y |= 1,
                PointKind::BezierControl => {
                    if i > 0 && kinds[i - 1] == PointKind::BezierControl {
                        c.x |= 2;
                    } else {
                        c.x |= 1;
                    }
                }
            }
            if let Some(flags) = flags
                && i < flags.len()
            {
                if flags[i] & SymPath::DOUBLE_LEFT_STARTSTOPFLAG != 0 {
                    c.x |= 4;
                }
                if flags[i] & SymPath::DOUBLE_RIGHT_STARTSTOPFLAG != 0 {
                    c.y |= 4;
                }
                if flags[i] & SymPath::MAIN_STARTSTOPFLAG != 0 {
                    c.x |= 8;
                }
            }
            coords.push(c);
        }
        coords
    }

    /// The OCAD coordinates of an area path: the main path, then each hole marked at its first point
    /// (`CoordsFromSymPathWithHoles`).
    fn coords_from_sym_path_with_holes(&self, path: &SymPathWithHoles) -> Vec<OcadCoord> {
        let mut coords = self.coords_from_sym_path(path.main_path());
        if let Some(holes) = path.holes() {
            for hole in holes {
                let start = coords.len();
                coords.extend(self.coords_from_sym_path(hole));
                if let Some(first) = coords.get_mut(start) {
                    first.y |= 2; // the beginning of a hole.
                }
            }
        }
        coords
    }

    /// Writes all the objects; returns the position of the first index block (`WriteObjects`).
    fn write_objects(&mut self) -> OcadResult<i32> {
        let version = self.version;
        let map = self.map;
        let mut first_index_block = 0;
        let mut offset_prev_block = 0usize;
        let mut curr_block = OcadIndexBlock::default();
        let mut index = 0usize;
        let mut count = 0i32;

        for sym in map.all_symbols() {
            let sym: &dyn Symbol = sym.as_ref();
            let any = sym.as_any();
            let is_graphics_or_image_vector = any.is_some_and(|a| {
                a.is::<GraphicsAreaSymbol>()
                    || a.is::<GraphicsLineSymbol>()
                    || a.is::<ImageAreaSymbol>()
                    || a.is::<ImageLineSymbol>()
            });
            if version < 9 && is_graphics_or_image_vector {
                continue; // image and graphics objects are not supported in OCAD 6 to 8.
            }
            if any.is_some_and(|a| a.is::<ImageBitmapSymbol>()) {
                // Image bitmap symbols have no index.
                self.layout_objects.push(LayoutObject { object_index: 0, symbol: sym });
                continue;
            }

            let mut ocad_index = OcadIndex { pos: self.writer.position() as i32, ..OcadIndex::default() };
            let bounds = sym.bounding_box();
            ocad_index.lower_left = ocad_coord_from_point(PointF { x: bounds.left(), y: bounds.top() });
            ocad_index.upper_right = ocad_coord_from_point(PointF { x: bounds.right(), y: bounds.bottom() });
            let symdef = sym.definition();
            ocad_index.sym = self.ocad_id_from_symdef(symdef.sym_def());

            let (ocad_obj, n_items, layout_font_index) = self.write_symbol(sym)?;

            // The index must contain all the coordinates, otherwise OCAD thinks the object is corrupt.
            for c in &ocad_obj.coords {
                ocad_index.lower_left.x = ocad_index.lower_left.x.min(c.x);
                ocad_index.upper_right.x = ocad_index.upper_right.x.max(c.x);
                ocad_index.lower_left.y = ocad_index.lower_left.y.min(c.y);
                ocad_index.upper_right.y = ocad_index.upper_right.y.max(c.y);
            }

            if version >= 9 {
                ocad_index.obj_type = ocad_obj.otp;
                ocad_index.status = 1;
                ocad_index.view_type = 0;
                ocad_index.color = if ocad_obj.sym == -2 {
                    ocad_obj.col as i16
                } else if ocad_obj.sym == -3 || ocad_obj.sym == -4 {
                    -1
                } else {
                    self.symdef_to_single_color.get(&symdef.sym_def().id()).copied().unwrap_or(-1)
                };
                ocad_index.imp_layer = 0;
                if version == 11 {
                    ocad_index.layout_font = layout_font_index as u8;
                }
            }

            if version >= 11
                && let SymDefHandle::Image(image) = &symdef
                && image.layer() == SymLayer::Layout
            {
                // Remember the layout objects for later; object indexes start at 1.
                self.layout_objects.push(LayoutObject { object_index: count + 1, symbol: sym });
            }

            ocad_index.len = if version == 8 {
                i32::from(n_items as i16)
            } else if version >= 12 {
                i32::from((56 + 8 * n_items) as i16)
            } else if version >= 9 {
                i32::from((40 + 8 * n_items) as i16)
            } else {
                i32::from((32 + 8 * n_items) as i16)
            };

            curr_block.index_arr[index] = ocad_index;
            index += 1;
            count += 1;
            if index == 256 {
                index = 0;
                let current = self.writer.position();
                if offset_prev_block == 0 {
                    first_index_block = current as i32;
                } else {
                    self.writer.seek(offset_prev_block);
                    self.writer.write_i32(current as i32);
                    self.writer.seek(current);
                }
                curr_block.write(&mut self.writer, version);
                offset_prev_block = current;
                curr_block = OcadIndexBlock::default();
            }
        }

        let current_pos = self.writer.position();
        if offset_prev_block == 0 {
            first_index_block = current_pos as i32;
        } else {
            self.writer.seek(offset_prev_block);
            self.writer.write_i32(current_pos as i32);
            self.writer.seek(current_pos);
        }
        curr_block.write(&mut self.writer, version);
        Ok(first_index_block)
    }

    /// The corner points of a text object (`GetAnyTextObjectCoords`).
    #[allow(clippy::too_many_arguments)]
    fn any_text_object_coords(
        &self,
        mut location: PointF,
        size: SizeF,
        angle: f32,
        width: f32,
        top_adjust: f32,
        left_adjust: f32,
        horiz_alignment: TextSymDefHorizAlignment,
        vert_alignment: TextSymDefVertAlignment,
        font_em_height: f32,
        font_w_height: f32,
        font_ascent: f32,
        font_descent: f32,
    ) -> Vec<OcadCoord> {
        let a90 = rad90(angle);
        let a0 = f64::from(angle) / 360.0 * 2.0 * std::f64::consts::PI;
        let (sin90, cos90) = (a90.sin(), a90.cos());
        let (sin0, cos0) = (a0.sin(), a0.cos());
        // The C# code subtracts or adds `(float)(distance * trig)` to a float coordinate.
        let dy = |loc: &mut PointF, v: f64| loc.y += v as f32;
        let dx = |loc: &mut PointF, v: f64| loc.x += v as f32;
        let mut points: Vec<PointF>;

        if width > 0.0 {
            // Formatted text.
            let height = size.height + font_em_height - font_ascent;
            let (w, h) = (f64::from(width), f64::from(height));
            dy(&mut location, -(f64::from(top_adjust) * sin90));
            dx(&mut location, -(f64::from(top_adjust) * cos90));
            dy(&mut location, -(f64::from(left_adjust) * sin0));
            dx(&mut location, -(f64::from(left_adjust) * cos0));
            points = vec![PointF::default(); 4];
            points[3] = location;
            dy(&mut location, -(w * cos90));
            dx(&mut location, w * sin90);
            points[2] = location;
            dy(&mut location, -(h * sin90));
            dx(&mut location, -(h * cos90));
            points[1] = location;
            dy(&mut location, w * cos90);
            dx(&mut location, -(w * sin90));
            points[0] = location;
        } else {
            // Unformatted text.
            points = vec![PointF::default(); 5];
            let sw = f64::from(size.width);
            dy(&mut location, -(f64::from(top_adjust) * sin90));
            dx(&mut location, -(f64::from(top_adjust) * cos90));
            points[0] = location;
            if self.version >= 10 {
                if vert_alignment == TextSymDefVertAlignment::TopAscent {
                    dy(&mut location, -(f64::from(font_w_height) * sin90));
                    dx(&mut location, -(f64::from(font_w_height) * cos90));
                } else if vert_alignment == TextSymDefVertAlignment::Midpoint {
                    dy(&mut location, -(f64::from(font_w_height / 2.0) * sin90));
                    dx(&mut location, -(f64::from(font_w_height / 2.0) * cos90));
                }
            }
            dy(&mut location, -(f64::from(font_descent) * sin90));
            dx(&mut location, -(f64::from(font_descent) * cos90));
            if horiz_alignment == TextSymDefHorizAlignment::Right {
                dy(&mut location, sw * cos90);
                dx(&mut location, -(sw * sin90));
            } else if horiz_alignment == TextSymDefHorizAlignment::Center {
                dy(&mut location, f64::from(size.width / 2.0) * cos90);
                dx(&mut location, -(f64::from(size.width / 2.0) * sin90));
            }
            points[1] = location;
            dy(&mut location, -(sw * cos90));
            dx(&mut location, sw * sin90);
            points[2] = location;
            let dh = f64::from(font_descent + font_em_height);
            dy(&mut location, dh * sin90);
            dx(&mut location, dh * cos90);
            points[3] = location;
            dy(&mut location, sw * cos90);
            dx(&mut location, -(sw * sin90));
            points[4] = location;
        }
        points.into_iter().map(ocad_coord_from_point).collect()
    }

    /// The compressed CMYK value of an image color (`CompressedCMYKFromColor`).
    fn compressed_cmyk_from_color(color: CmykColor) -> u32 {
        let q = |v: f32| f64::from(v * 255.0f32).round_ties_even() as u32;
        q(color.cyan)
            .wrapping_add(q(color.magenta) << 8)
            .wrapping_add(q(color.yellow) << 16)
            .wrapping_add(q(color.black) << 24)
    }

    /// Writes an object; returns it, its number of items and the layout font index (`WriteSymbol`).
    fn write_symbol(&mut self, sym: &dyn Symbol) -> OcadResult<(OcadObject, i32, i32)> {
        let version = self.version;
        let symdef = sym.definition();
        let mut obj = OcadObject { sym: self.ocad_id_from_symdef(symdef.sym_def()), ..OcadObject::default() };
        let mut layout_font_index = 0;
        let any = sym.as_any();

        if let Some(p) = any.and_then(|a| a.downcast_ref::<PointSymbol>()) {
            obj.otp = 1;
            obj.ang = angle_to_ocad(p.rotation());
            let point_coord = ocad_coord_from_point(p.location());
            match p.gaps() {
                None => obj.coords = vec![point_coord],
                Some(gaps) => {
                    obj.coords = vec![OcadCoord::default(); 1 + gaps.len() / 2];
                    obj.coords[0] = point_coord;
                    for i in (0..gaps.len()).step_by(2) {
                        obj.coords[i / 2 + 1].x = i32::from(angle_to_ocad(gaps[i]));
                        obj.coords[i / 2 + 1].y = i32::from(angle_to_ocad(gaps[i + 1]));
                    }
                }
            }
        } else if let Some(l) = any.and_then(|a| a.downcast_ref::<LineSymbol>()) {
            obj.otp = 2;
            obj.coords = self.coords_from_sym_path(crate::symbol::LineLikeSymbol::path(l));
        } else if let Some(a) = any.and_then(|a| a.downcast_ref::<AreaSymbol>()) {
            obj.otp = 3;
            obj.coords = self.coords_from_sym_path_with_holes(&crate::symbol::AreaLikeSymbol::path(a));
            obj.ang = angle_to_ocad(a.angle());
        } else if let Some(t) = any.and_then(|a| a.downcast_ref::<TextSymbol>()) {
            obj.otp = if t.width() > 0.0 { 5 } else { 4 };
            obj.text = Some(export_text_symbol_lines(t.text()));
            obj.ang = angle_to_ocad(t.rotation());
            let def = t.text_def();
            let top_adjust = def.get_ocad_top_adjustment(t.width() > 0.0, version);
            let left_adjust = if t.width() > 0.0 { def.get_ocad_formatted_horiz_adjustment(t.width()) } else { 0.0 };
            obj.coords = self.any_text_object_coords(
                t.location(),
                t.text_size(),
                t.rotation(),
                t.width(),
                top_adjust,
                left_adjust,
                def.font_alignment(),
                def.vert_alignment(),
                def.font_em_height(),
                def.w_height(),
                def.font_ascent(),
                def.font_descent(),
            );
        } else if let Some(t) = any.and_then(|a| a.downcast_ref::<ImageTextSymbol>()) {
            obj.otp = if t.width() > 0.0 { 5 } else { 4 };
            obj.text = Some(export_text_symbol_lines(t.text()));
            obj.ang = angle_to_ocad(t.rotation());
            let metrics = crate::sym_def::map_face_metrics_or_fallback(
                sym.containing_map(),
                t.font_name(),
                t.font_size(),
                TextEffects::REGULAR,
            );
            let top_adjust = match &symdef {
                SymDefHandle::Image(d) => d.get_ocad_top_adjustment(t.font_name(), t.font_size(), t.width() > 0.0),
                _ => 0.0,
            };
            obj.coords = self.any_text_object_coords(
                t.location(),
                t.text_size(),
                t.rotation(),
                t.width(),
                top_adjust,
                0.0,
                TextSymDefHorizAlignment::Left,
                TextSymDefVertAlignment::Baseline,
                metrics.em_height(),
                metrics.cap_height(),
                metrics.ascent(),
                metrics.descent(),
            );
            obj.col = Self::compressed_cmyk_from_color(t.text_color());
            if version == 11 {
                layout_font_index = self.get_layout_font_index(t.font_name(), t.font_size());
            } else if version >= 12 {
                let ps = OcadParamString {
                    st_type: sp::LAYOUT_FONT_ATTRIBUTES, // not actually used
                    first_field: Some(t.font_name().to_string()),
                    codes: vec!['o', 's', 'b', 'i', 'a'],
                    values: vec![
                        Some("100".to_string()),
                        Some(dn_f32(t.font_size() / 25.4f32 * 72.0f32)),
                        Some("0".to_string()), // bold: not supported.
                        Some("0".to_string()), // italic: not supported.
                        Some("0".to_string()), // alignment: not supported.
                    ],
                    ..OcadParamString::default()
                };
                obj.object_string = Some(ps.as_string()?);
                obj.object_string_type = 3;
            }
        } else if let Some(lt) = any.and_then(|a| a.downcast_ref::<LineTextSymbol>()) {
            obj.otp = if version <= 8 { 2 } else { 6 };
            obj.text = Some(lt.text().to_string());
            obj.ang = 0;
            obj.coords = self.coords_from_sym_path(crate::symbol::LineLikeSymbol::path(lt));
        } else if let Some(g) = any.and_then(|a| a.downcast_ref::<GraphicsLineSymbol>()) {
            obj.sym = -2;
            obj.otp = 2;
            obj.coords = self.coords_from_sym_path(crate::symbol::LineLikeSymbol::path(g));
            obj.col = i32::from(number_of_color(g.line_color())) as u32;
            obj.line_width = dim16(g.thickness());
            obj.diam_flags = ocad_line_style(g.line_join_mode(), g.line_cap_mode());
        } else if let Some(i) = any.and_then(|a| a.downcast_ref::<ImageLineSymbol>()) {
            obj.otp = 2;
            obj.coords = self.coords_from_sym_path(crate::symbol::LineLikeSymbol::path(i));
            obj.col = Self::compressed_cmyk_from_color(i.line_color());
            obj.line_width = dim16(i.thickness());
            obj.diam_flags = ocad_line_style(i.line_join_mode(), i.line_cap_mode());
        } else if let Some(g) = any.and_then(|a| a.downcast_ref::<GraphicsAreaSymbol>()) {
            obj.sym = -2;
            obj.otp = 3;
            obj.coords = self.coords_from_sym_path_with_holes(&crate::symbol::AreaLikeSymbol::path(g));
            obj.col = i32::from(number_of_color(g.fill_color())) as u32;
        } else if let Some(i) = any.and_then(|a| a.downcast_ref::<ImageAreaSymbol>()) {
            obj.otp = 3;
            obj.coords = self.coords_from_sym_path_with_holes(&crate::symbol::AreaLikeSymbol::path(i));
            obj.col = Self::compressed_cmyk_from_color(i.fill_color());
        } else if let Some(r) = any.and_then(|a| a.downcast_ref::<RectangleSymbol>()) {
            obj.otp = if version >= 9 { 7 } else { 5 };
            obj.ang = angle_to_ocad(r.rotation());
            obj.coords = self.coords_from_sym_path(&crate::symbol::RectLikeSymbol::path(r));
        } else {
            return Err(OcadFileFormatException::new("Unexpected symbol type"));
        }

        obj.n_item = obj.coords.len() as i32;
        if let Some(text) = &obj.text {
            let len = utf16_len(text);
            obj.n_text = if version >= 9 || obj.unicode != 0 { (len / 4 + 1) as i16 } else { (len / 8 + 1) as i16 };
        }
        if let Some(s) = &obj.object_string {
            obj.n_object_string = (utf16_len(s) / 4 + 1) as i16;
        }
        if let Some(s) = &obj.database_string {
            obj.n_database_string = (utf16_len(s) / 4 + 1) as i16;
        }

        obj.write(&mut self.writer, version);
        let n_items =
            obj.n_item + i32::from(obj.n_text) + i32::from(obj.n_object_string) + i32::from(obj.n_database_string);
        Ok((obj, n_items, layout_font_index))
    }

    /// The parameter strings of the templates (`CreateTemplateStringParameters`).
    fn create_template_string_parameters(&self, templates: &[TemplateInfo]) -> Vec<OcadParamString> {
        let mut result = Vec::with_capacity(templates.len());
        for template in templates {
            let mm_per_pixel = if template.dpi > 0.0 { 25.4f32 / template.dpi } else { 0.0 };
            let output_shear = template.shear_angle != template.angle;
            let visible = if template.visible { "1" } else { "0" };
            let mut center_x = template.center_point.x;
            let mut center_y = template.center_point.y;
            if self.version == 8 {
                // OCAD 8 stores the center at 100 times.
                center_x *= 100.0;
                center_y *= 100.0;
            }
            let mut pixel_x = mm_per_pixel * template.scale_x;
            let mut pixel_y = mm_per_pixel * template.scale_y;
            if self.version == 8 {
                // OCAD 8 stores the pixel size at 100 times.
                pixel_x *= 100.0;
                pixel_y *= 100.0;
            }
            let mut codes = vec!['r', 's', 'x', 'y', 'a', 'u', 'v'];
            let mut values = vec![
                Some(visible.to_string()),
                Some(visible.to_string()),
                Some(dn_f32(center_x)),
                Some(dn_f32(center_y)),
                Some(dn_f32(template.angle)),
                Some(dn_f32(pixel_x)),
                Some(dn_f32(pixel_y)),
            ];
            if output_shear {
                codes.push('b');
                values.push(Some(dn_f32(template.shear_angle)));
            }
            result.push(OcadParamString {
                st_type: sp::TEMPLATE,
                obj_index: 0,
                first_field: Some(template.absolute_file_name.clone().unwrap_or_default()),
                codes,
                values,
            });
        }
        result
    }

    /// The parameter strings of the GPS reference points (`CreateGpsReferenceInfoStringParameters`). As in C#,
    /// the second field of the first string ('n', the number of points) has no value, and the third ('a') has the
    /// angle.
    fn create_gps_reference_info_string_parameters(info: &GpsReferenceInfo) -> Vec<OcadParamString> {
        let points = info.reference_points.clone().unwrap_or_default();
        let mut result = Vec::with_capacity(points.len() + 1);
        result.push(OcadParamString {
            st_type: sp::GPS_ADJUST_PAR,
            obj_index: 0,
            first_field: None,
            codes: vec!['m', 'n', 'a'],
            values: vec![
                Some(if info.gps_reference_on { "1" } else { "0" }.to_string()),
                None,
                Some(dn_f32(info.angle)),
            ],
        });
        for p in &points {
            result.push(OcadParamString {
                st_type: sp::GPS_ADJUST_POINTS,
                obj_index: 0,
                first_field: p.name.clone(),
                codes: vec!['x', 'y', 'h', 'v', 'c'],
                values: vec![
                    Some(dn_f32(p.map_coord.x)),
                    Some(dn_f32(p.map_coord.y)),
                    Some(dn_f64(p.longitude)),
                    Some(dn_f64(p.latitude)),
                    Some(if p.active { "1" } else { "0" }.to_string()),
                ],
            });
        }
        result
    }

    /// The parameter strings of the colors, in reverse order (`CreateColorStringParameters`).
    fn create_color_string_parameters(&self) -> Vec<OcadParamString> {
        let colors = self.map.all_colors();
        let mut result = Vec::with_capacity(colors.len());
        for color in colors.iter().rev() {
            let (c, m, y, k) = color.get_cmyk().unwrap_or((0.0, 0.0, 0.0, 0.0));
            result.push(OcadParamString {
                st_type: sp::COLOR,
                obj_index: 0,
                first_field: color.name().map(str::to_string),
                codes: vec!['n', 'c', 'm', 'y', 'k', 'o'],
                values: vec![
                    Some(color.ocad_id().to_string()),
                    Some(dn_f32(c * 100.0f32)),
                    Some(dn_f32(m * 100.0f32)),
                    Some(dn_f32(y * 100.0f32)),
                    Some(dn_f32(k * 100.0f32)),
                    Some(if color.overprint() { "1" } else { "0" }.to_string()),
                ],
            });
        }
        result
    }

    /// The parameter strings of the file information, one per line (`CreateFileInformationStringParameters`).
    fn create_file_information_string_parameters(&self) -> Vec<OcadParamString> {
        let mut result = Vec::new();
        let mut file_info = self.map.file_information().map(str::to_string);
        if let Some(info) = &mut file_info
            && info.ends_with("\r\n")
        {
            info.truncate(info.len() - 2);
        }
        if let Some(info) = file_info.filter(|i| !i.is_empty()) {
            let normalized = info.replace("\r\n", "\n").replace('\r', "\n");
            for line in normalized.split('\n') {
                result.push(OcadParamString {
                    st_type: sp::FILE_INFO,
                    first_field: Some(line.to_string()),
                    ..OcadParamString::default()
                });
            }
        }
        result
    }

    /// The parameter string of the scale and the real world coordinates (`CreateScaleParameter`).
    fn create_scale_parameter(&self) -> OcadParamString {
        let rw = self.map.real_world_coords();
        let mut codes = vec!['m', 'g', 'r', 'x', 'y', 'a', 'd'];
        let mut values = vec![
            Some(dn_f32(self.map.map_scale())),
            Some(dn_f64(rw.paper_grid_distance)),
            Some(if rw.real_world_on { "1" } else { "0" }.to_string()),
            Some(dn_f64(rw.real_world_offset_x)),
            Some(dn_f64(rw.real_world_offset_y)),
            Some(dn_f64(rw.real_world_angle)),
            Some(dn_f64(rw.real_world_grid_distance)),
        ];
        if self.version >= 10 {
            codes.push('b');
            values.push(Some(dn_f64(rw.real_world_local_offset_x)));
            codes.push('c');
            values.push(Some(dn_f64(rw.real_world_local_offset_y)));
        }
        if rw.real_world_grid_and_zone() != 0 {
            codes.push('i');
            values.push(Some(rw.real_world_grid_and_zone().to_string()));
        }
        OcadParamString { st_type: sp::SCALE_PAR, obj_index: 0, first_field: None, codes, values }
    }

    /// The parameter string of the print area (`CreatePrintParameter`).
    fn create_print_parameter(&self) -> OcadParamString {
        let a = self.map.print_area();
        let entire_map = a.left() == 0.0 && a.right() == 0.0 && a.top() == 0.0 && a.bottom() == 0.0;
        // `float.ToString(CultureInfo.InvariantCulture)`: the shortest round-trip digits, with an exponent below
        // 0.0001 (for example "-7.6293945E-06" for the left of the print area of a PDF map, batch 4.4), which
        // Rust's `to_string` writes without exponent.
        let text = pp_dotnet::round_trip::format_f32;
        let mut codes = vec!['a', 'r'];
        let mut values = vec![Some(text(self.map.print_scale())), Some(if entire_map { "0" } else { "1" }.to_string())];
        if !entire_map {
            // Note: bottom and top switched due to the Y-positive coordinate system.
            codes.extend(['L', 'B', 'R', 'T']);
            values.push(Some(text(a.left())));
            values.push(Some(text(a.top())));
            values.push(Some(text(a.right())));
            values.push(Some(text(a.bottom())));
        }
        OcadParamString { st_type: sp::PRINT_PAR, obj_index: 0, first_field: None, codes, values }
    }

    /// The parameter string of the view (`CreateViewParameters`).
    fn create_view_parameters(&self) -> OcadParamString {
        let mut codes = vec!['d', 'l'];
        let mut values = vec![
            Some(if self.map.hide_templates() { "1" } else { "0" }.to_string()),
            Some(if self.map.hide_layout() { "1" } else { "0" }.to_string()),
        ];
        if self.version >= 11 {
            codes.push('p');
            values.push(Some(if self.map.use_euclidean_metric() { "0" } else { "1" }.to_string()));
        }
        OcadParamString { st_type: sp::VIEW_PAR, obj_index: 0, first_field: None, codes, values }
    }

    /// The index of a layout font, added when new (`GetLayoutFontIndex`).
    fn get_layout_font_index(&mut self, font_name: &str, font_size: f32) -> i32 {
        let font = LayoutObjectFont { font_name: font_name.to_string(), font_size };
        if let Some(index) = self.layout_fonts.iter().position(|f| *f == font) {
            index as i32
        } else {
            self.layout_fonts.push(font);
            (self.layout_fonts.len() - 1) as i32
        }
    }

    /// The parameter strings of the layout objects and fonts (`CreateLayoutObjectParameters`).
    fn create_layout_object_parameters(&mut self) -> Vec<OcadParamString> {
        // The top objects first (inverse sort order).
        self.layout_objects.sort_by_key(|lo| std::cmp::Reverse(lo.symbol.sort_order()));
        let mut result = Vec::new();

        for lo in &self.layout_objects {
            let sym = lo.symbol;
            let any = sym.as_any();
            let mut ps =
                OcadParamString { st_type: sp::LAYOUT_OBJECTS, obj_index: lo.object_index, ..Default::default() };
            let bitmap = any.and_then(|a| a.downcast_ref::<ImageBitmapSymbol>());
            if let Some(bm) = bitmap {
                ps.first_field = bm.file_name().map(str::to_string);
                ps.codes = vec!['r', 's', 'x', 'y', 'u', 'v'];
                ps.values = vec![
                    Some("1".to_string()),
                    Some(if sym.is_visible() { "1" } else { "0" }.to_string()),
                    Some(dn_f32(bm.location().x)),
                    Some(dn_f32(bm.location().y)),
                    Some(dn_f32(bm.mm_per_pix_x())),
                    Some(dn_f32(bm.mm_per_pix_y())),
                ];
                if let Some(data) = bm.embedded_data() {
                    ps.codes.push('F');
                    ps.values.push(Some(to_base64(data)));
                }
            } else {
                if any.is_some_and(|a| a.is::<ImageLineSymbol>()) {
                    ps.first_field = Some("Line object".to_string());
                } else if any.is_some_and(|a| a.is::<ImageAreaSymbol>()) {
                    ps.first_field = Some("Area object".to_string());
                } else if let Some(t) = any.and_then(|a| a.downcast_ref::<ImageTextSymbol>()) {
                    ps.first_field = Some(format!("Text object ({})", t.text().join("")));
                }
                ps.codes = vec!['r', 's', 'n'];
                ps.values = vec![
                    Some("0".to_string()),
                    Some(if sym.is_visible() { "1" } else { "0" }.to_string()),
                    Some(lo.object_index.to_string()),
                ];
            }
            result.push(ps);
        }

        // Only version 11 uses the layout font attributes.
        if self.version == 11 {
            for font in &self.layout_fonts {
                result.push(OcadParamString {
                    st_type: sp::LAYOUT_FONT_ATTRIBUTES,
                    first_field: Some(font.font_name.clone()),
                    codes: vec!['s'],
                    values: vec![Some(dn_f32(font.font_size / 25.4f32 * 72.0f32))],
                    ..OcadParamString::default()
                });
            }
        }
        result
    }

    /// Writes all the string parameters; returns the position of the first block (`WriteStringParameters`).
    fn write_string_parameters(&mut self) -> OcadResult<i32> {
        let version = self.version;
        let map = self.map;
        let mut param_strings: Vec<OcadParamString> = Vec::new();

        if version >= 9 {
            param_strings.extend(self.create_color_string_parameters());
            param_strings.push(self.create_scale_parameter());
            param_strings.push(self.create_print_parameter());
            param_strings.push(self.create_view_parameters());
            param_strings.extend(self.create_file_information_string_parameters());
        }
        if version >= 11 {
            param_strings.extend(self.create_layout_object_parameters());
        }
        let templates = map.templates();
        if !templates.is_empty() {
            param_strings.extend(self.create_template_string_parameters(&templates));
        }
        let gps = map.gps_reference_info();
        if gps.reference_points.as_ref().is_some_and(|p| !p.is_empty()) {
            param_strings.extend(Self::create_gps_reference_info_string_parameters(&gps));
        }

        let mut first_st_index_block = 0;
        let mut offset_prev_block = 0usize;
        let mut curr_block = OcadStIndexBlock::default();
        let total = param_strings.len();
        let mut index = 0usize;
        let mut count = 0usize;
        for ps in &param_strings {
            let len = (ps.character_count() + 2) & !1; // add 1 for the terminating nul, pad to even.
            let entry = &mut curr_block.table[index];
            entry.pos = self.writer.position() as i32;
            entry.len = len as i32;
            entry.obj_index = ps.obj_index;
            entry.st_type = ps.st_type;
            ps.write(&mut self.writer, len)?;

            index += 1;
            count += 1;
            if index == 256 || count == total {
                index = 0;
                let current = self.writer.position();
                if offset_prev_block == 0 {
                    first_st_index_block = current as i32;
                } else {
                    self.writer.seek(offset_prev_block);
                    self.writer.write_i32(current as i32);
                    self.writer.seek(current);
                }
                curr_block.write(&mut self.writer);
                offset_prev_block = current;
                curr_block = OcadStIndexBlock::default();
            }
        }
        Ok(first_st_index_block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_graphics::graphics_target::{GraphicsError, GraphicsResult, TextFaceMetrics, TextMetrics};

    /// Text metrics for the maps of the tests: nothing is measured, every font is installed.
    struct NoMetrics;

    impl TextMetrics for NoMetrics {
        /// Not used by these tests.
        fn get_text_face_metrics(&self, _: &str, _: f32, _: TextEffects) -> GraphicsResult<Box<dyn TextFaceMetrics>> {
            Err(GraphicsError::InvalidOperation("no metrics".to_string()))
        }

        /// Every font is installed.
        fn text_face_is_installed(&self, _: &str) -> bool {
            true
        }
    }

    /// An exporter of a map, to call the parameter builders.
    fn exporter(map: &Map, version: i32) -> OcadExport<'_> {
        OcadExport {
            map,
            version,
            writer: OcadWriter::new(get_default_ocad_encoding()),
            filename: String::new(),
            symdef_to_single_color: HashMap::new(),
            layout_objects: Vec::new(),
            layout_fonts: Vec::new(),
            symdef_to_id: HashMap::new(),
        }
    }

    /// The text of the value of a code of a parameter string.
    fn value_of(ps: &OcadParamString, code: char) -> String {
        let i = ps.codes.iter().position(|&c| c == code).expect("code");
        ps.values[i].clone().expect("value")
    }

    /// The values of the scale, template and GPS parameters use .NET's `ToString(InvariantCulture)`: an exponent
    /// below 0.0001 and from 1E+09 (`float`) or 1E+17 (`double`), where Rust's `to_string` has none.
    #[test]
    fn small_and_large_floats_use_dotnet_text() {
        let mut map = Map::new(Arc::new(NoMetrics));
        map.set_map_scale(2.5e10f32);
        let mut rw = crate::map::RealWorldCoords::default();
        rw.real_world_offset_x = 1.5e-5f64;
        rw.real_world_offset_y = 3.0e20f64;
        rw.paper_grid_distance = 7.6293945e-6f64;
        map.set_real_world_coords(rw);
        let e = exporter(&map, 10);
        let scale = e.create_scale_parameter();
        assert_eq!(value_of(&scale, 'm'), "2.5E+10");
        assert_eq!(value_of(&scale, 'x'), "1.5E-05");
        assert_eq!(value_of(&scale, 'y'), "3E+20");
        assert_eq!(value_of(&scale, 'g'), "7.6293945E-06");

        let template = TemplateInfo {
            absolute_file_name: Some("t.jpg".to_string()),
            center_point: PointF { x: -3.0e10f32, y: 5.0f32 },
            dpi: 0.0,
            angle: 1.0e-5f32,
            scale_x: 1.0,
            scale_y: 1.0,
            shear_angle: -2.5e-6f32,
            visible: true,
            draw_above_map: false,
            file_loader: None,
        };
        let ps = e.create_template_string_parameters(&[template]);
        assert_eq!(value_of(&ps[0], 'x'), "-3E+10");
        assert_eq!(value_of(&ps[0], 'y'), "5");
        assert_eq!(value_of(&ps[0], 'a'), "1E-05");
        assert_eq!(value_of(&ps[0], 'b'), "-2.5E-06");

        let info = GpsReferenceInfo {
            gps_reference_on: true,
            angle: 6.0e-5f32,
            reference_points: Some(vec![crate::map::GpsReferencePoint {
                name: Some("p".to_string()),
                map_coord: PointF { x: 1.0e-6f32, y: 4.0e9f32 },
                longitude: 2.0e-7f64,
                latitude: 45.5f64,
                active: true,
            }]),
        };
        let gps = OcadExport::create_gps_reference_info_string_parameters(&info);
        assert_eq!(value_of(&gps[0], 'a'), "6E-05");
        assert_eq!(value_of(&gps[1], 'x'), "1E-06");
        assert_eq!(value_of(&gps[1], 'y'), "4E+09");
        assert_eq!(value_of(&gps[1], 'h'), "2E-07");
        assert_eq!(value_of(&gps[1], 'v'), "45.5");
    }
}
