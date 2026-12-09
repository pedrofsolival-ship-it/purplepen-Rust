//! The OCAD file dump of the debug code of the map model (`DebugCode/OcadDump.cs`, batch 12a): a text description
//! of the structures of an OCAD file, used by the tests to compare the files that the exporter writes with the
//! baseline dumps of the C# tests.
//!
//! Differences from the C# class: the file is given as bytes and the dump is returned as a `String` with `\n`
//! line ends (C# writes the line ends of the platform; the tests compare line by line). Numbers are formatted as
//! .NET does (`True` and `False`, hexadecimal in upper case, the shortest round-trip text of a double with an
//! exponent for the very large and very small ones). Like the C# class it prints at level 0 (without the values
//! that prevent good comparisons: positions, sizes of the file and extents).

use super::binary::{FastBinaryReader, OcadResult, get_default_ocad_encoding};
use super::format::{
    OcadColorInfo, OcadColorSep, OcadCoord, OcadFileHeader, OcadFileInfo, OcadGpsAdjust, OcadIndex, OcadIndexBlocks,
    OcadObject, OcadSetup, OcadStIndex, OcadStIndexBlocks, OcadSymbolBlocks, OcadSymbolHeader, OcadZoomRec,
};
use super::lzw::LzwCompression;
use super::param_string::OcadParamString;
use super::symbols::{
    OcadAreaSymbol, OcadLineSymbol, OcadLineTextSymbol, OcadPointSymbol, OcadRectSymbol, OcadSymbol, OcadSymbolElt,
    OcadSymbolKind, OcadTextSymbol,
};
use std::fmt::Write;

/// The format of the icon of a symbol (`IconFormat`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum IconFormat {
    Ocad6,
    Ocad8Compressed,
    Ocad9,
}

/// A bool as .NET writes it.
fn tf(v: bool) -> &'static str {
    if v { "True" } else { "False" }
}

/// A double as `double.ToString()` writes it: the shortest text that reads back, in scientific form for an
/// exponent of 15 or more and below -5.
pub fn dn(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let a = v.abs();
    if !(1e-5..1e15).contains(&a) {
        let s = format!("{v:e}");
        let (mantissa, exp) = s.split_once('e').unwrap_or((&s, "0"));
        let exp: i32 = exp.parse().unwrap_or(0);
        format!("{mantissa}E{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
    } else {
        format!("{v}")
    }
}

/// An optional string as `{0}` writes it (nothing for `null`).
fn os(s: &Option<String>) -> &str {
    s.as_deref().unwrap_or("")
}

/// The dump of an OCAD file (`OcadDump`).
pub struct OcadDump {
    /// The version of the OCAD file.
    version: i32,
    /// The test directory, replaced by a place holder in the paths (`testDirectory`).
    test_directory: Option<String>,
    /// The text so far.
    out: String,
}

impl OcadDump {
    /// A dump with no test directory (`new OcadDump()`).
    pub fn new() -> OcadDump {
        OcadDump { version: 0, test_directory: None, out: String::new() }
    }

    /// A dump that replaces a test directory by a place holder (`new OcadDump(string testDirectory)`).
    pub fn with_test_directory(test_directory: &str) -> OcadDump {
        OcadDump { version: 0, test_directory: Some(test_directory.to_string()), out: String::new() }
    }

    /// Replaces the test directory by a place holder (`RemoveTestDirectory`).
    fn remove_test_directory(&self, s: &str) -> String {
        match &self.test_directory {
            None => s.to_string(),
            Some(dir) => s.replace(dir.as_str(), "[[TESTDIR]]"),
        }
    }

    /// Writes a line.
    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    /// Writes text without a line end.
    fn put(&mut self, s: &str) {
        self.out.push_str(s);
    }

    /// Dumps an OCAD file and returns the text (`DumpFile`).
    pub fn dump_file(&mut self, bytes: &[u8]) -> OcadResult<String> {
        self.out.clear();
        let mut reader = FastBinaryReader::new(bytes, get_default_ocad_encoding());
        self.dump_ocad_file(&mut reader)?;
        Ok(std::mem::take(&mut self.out))
    }

    /// `DumpOcadFile`.
    fn dump_ocad_file(&mut self, reader: &mut FastBinaryReader) -> OcadResult<()> {
        let header = OcadFileHeader::read(reader)?;
        let version = i32::from(header.version);
        self.version = version;

        let mut symheader = None;
        if version <= 8 {
            symheader = Some(OcadSymbolHeader::read(reader)?);
        }
        let mut setup = None;
        if version <= 8 {
            setup = Some(OcadSetup::read(reader, header.setup_pos, i64::from(header.setup_size))?);
        }
        let mut info = None;
        if version <= 8 {
            info = Some(OcadFileInfo::read(reader, header.info_pos, header.info_size)?);
        }

        let symblocks = OcadSymbolBlocks::read(reader, header.first_sym_blk)?;
        let mut symbols = Vec::new();
        for &pos in &symblocks.filepositions {
            if pos != 0 {
                reader.seek(i64::from(pos))?;
                if let Some(sym) = OcadSymbol::read(reader, version)? {
                    symbols.push(sym);
                }
            }
        }
        let indexblocks = OcadIndexBlocks::read(reader, header.first_idx_blk, version)?;
        let stindexblocks = if header.first_st_index_blk != 0 {
            Some(OcadStIndexBlocks::read(reader, header.first_st_index_blk)?)
        } else {
            None
        };

        self.dump_file_header(&header);
        if let Some(sh) = &symheader {
            self.dump_symbol_header(sh);
        }
        if let Some(s) = &setup {
            self.dump_setup(s);
        }
        if let Some(i) = &info {
            self.line("Ocad File Info:");
            self.line(&format!("  {}", os(&i.info)));
            self.line("");
        }
        for sym in &symbols {
            self.dump_ocad_symbol(sym);
        }
        for index in &indexblocks.indexes {
            if index.sym != 0 {
                self.dump_ocad_index(index);
                reader.seek(i64::from(index.pos))?;
                let obj = OcadObject::read(reader, version)?;
                self.dump_ocad_object(&obj);
            }
        }
        if let Some(st) = &stindexblocks {
            for index in &st.indexes {
                if index.st_type != 0 {
                    self.dump_param_string_index(reader, index)?;
                }
            }
        }
        Ok(())
    }

    /// `DumpFileHeader`.
    fn dump_file_header(&mut self, fh: &OcadFileHeader) {
        self.line("OCAD File Header");
        self.line(&format!("  OCADMark=0x{:X}  SectionMark=0x{:X}", fh.ocad_mark as u16, fh.section_mark as u16));
        self.line(&format!("  Version={}", fh.version));
        self.line(&format!(
            "  Reserved2=0x{:X} Reserved3=0x{:X} Reserved4=0x{:X}",
            fh.reserved2 as u32, fh.reserved3 as u32, fh.reserved4 as u32
        ));
        self.line("");
    }

    /// `DumpSymbolHeader`.
    fn dump_symbol_header(&mut self, sh: &OcadSymbolHeader) {
        self.line("Symbol header: ");
        self.line(&format!("  nColors={}, nColorSep={}", sh.n_colors, sh.n_color_sep));
        self.line(&format!("  CyanFreq={}; CyanAng={}", sh.cyan_freq, sh.cyan_ang));
        self.line(&format!("  MagentaFreq={}; MagentaAng={}", sh.magenta_freq, sh.magenta_ang));
        self.line(&format!("  YellowFreq={}; YellowAng={}", sh.yellow_freq, sh.yellow_ang));
        self.line(&format!("  BlackFreq={}; BlackAng={}", sh.black_freq, sh.black_ang));
        self.line(&format!("  Reserved1=0x{:X} Reserved2=0x{:X}", sh.res1 as u16, sh.res2 as u16));
        self.line("");
        for i in 0..usize::try_from(sh.n_colors).unwrap_or(0) {
            if let Some(ci) = sh.a_color_info.get(i) {
                self.dump_color_info(ci);
            }
        }
        self.line("");
        for i in 0..usize::try_from(sh.n_color_sep).unwrap_or(0) {
            if let Some(cs) = sh.a_color_sep.get(i) {
                self.dump_color_sep(cs);
            }
        }
        self.line("");
    }

    /// `DumpOcadColorInfo`.
    fn dump_color_info(&mut self, ci: &OcadColorInfo) {
        self.put(&format!("Color #{}: ", ci.color_num));
        self.put(&format!("  name:  {}", os(&ci.color_name)));
        self.put(&format!("  overprint: {}", ci.overprint));
        self.line(&format!("  value: {}", ci.color.to_debug_string()));
    }

    /// `DumpOcadColorSep`.
    fn dump_color_sep(&mut self, cs: &OcadColorSep) {
        self.put(&format!("Color separation name: {}", os(&cs.sep_name)));
        self.put(&format!("  Color={}", cs.color.to_debug_string()));
        self.line(&format!("  RasterFreq={}, RasterAngle={}", cs.raster_freq, cs.raster_angle));
    }

    /// `DumpBitmap`.
    fn dump_bitmap(&mut self, array: &[u8], start: usize, n_bytes: usize) {
        for &by in array.iter().skip(start).take(n_bytes) {
            let mut by = by;
            for _ in 0..8 {
                let _ = write!(self.out, "{}", by & 1);
                by >>= 1;
            }
        }
        self.line("");
    }

    /// `DumpIcon`.
    fn dump_icon(&mut self, array: &[u8], format: IconFormat) {
        match format {
            IconFormat::Ocad8Compressed => {
                self.line("Compressed: ");
                for (i, b) in array.iter().enumerate() {
                    self.put(&format!("{b:>2X} "));
                    if i % 16 == 15 {
                        self.line("");
                    }
                }
                self.line("");
                let comp = array.get(16..).unwrap_or(&[]).to_vec();
                let mut uncompressed = vec![0u8; 22 * 22];
                let mut lzw = LzwCompression::new();
                let _ = lzw.expand(&comp, &mut uncompressed);
                self.line("Uncompressed:");
                for (i, b) in uncompressed.iter().enumerate() {
                    self.put(&format!("{b:>2X} "));
                    if i % 22 == 21 {
                        self.line("");
                    }
                }
                self.line("");
            }
            IconFormat::Ocad6 => {
                let mut i = 0;
                for _ in 0..22 {
                    self.put("    ");
                    for _ in (0..22).step_by(2) {
                        let b = array.get(i).copied().unwrap_or(0);
                        self.put(&format!("{:X} {:X} ", (b & 0xF0) >> 4, b & 0xF));
                        i += 1;
                    }
                    i += 1;
                    self.line("");
                }
            }
            IconFormat::Ocad9 => {
                let mut i = 0;
                for _ in 0..22 {
                    self.put("    ");
                    for _ in 0..22 {
                        let b = array.get(i).copied().unwrap_or(0);
                        self.put(&format!("{b:>2X} "));
                        i += 1;
                    }
                    self.line("");
                }
            }
        }
    }

    /// `DumpSetup`.
    fn dump_setup(&mut self, setup: &OcadSetup) {
        self.line("Setup structure:");
        self.line(&format!("  Offset={}, rGridDist={}", setup.offset.to_debug_string(), dn(setup.r_grid_dist)));
        self.line(&format!(
            "  WorkMode={}, LineMode={}, EditMode={}",
            setup.work_mode, setup.line_mode, setup.edit_mode
        ));
        self.line(&format!("  ActSym={}, MapScale={}", setup.act_sym, dn(setup.map_scale)));
        self.line(&format!(
            "  RealWorldOfsX={}, RealWorldOfsY={}, RealWorldAngle={}, RealWorldGrid={}",
            dn(setup.real_world_ofs_x),
            dn(setup.real_world_ofs_y),
            dn(setup.real_world_angle),
            dn(setup.real_world_grid)
        ));
        self.line(&format!("  GpsAngle={:.4}, nGpsAdjust={}", setup.gps_angle, setup.n_gps_adjust));
        for i in 0..usize::try_from(setup.n_gps_adjust).unwrap_or(0) {
            if let Some(g) = setup.a_gps_adjust.get(i) {
                self.dump_gps_adjust(g);
            }
        }
        self.line(&format!("  DraftScaleX={}, DraftScaleY={}", dn(setup.draft_scale_x), dn(setup.draft_scale_y)));
        let template_file = self.remove_test_directory(os(&setup.template_file_name));
        self.line(&format!("  TempOffset={}, TemplateFileName={}", setup.temp_offset.to_debug_string(), template_file));
        self.line(&format!(
            "  TemplateEnabled={}, TempResol={}, rTempAng={}",
            setup.template_enabled,
            setup.temp_resol,
            dn(setup.r_temp_ang)
        ));
        self.line(&format!("  Res1={}, Res2={}", setup.res1.to_debug_string(), dn(setup.res2)));
        self.line(&format!(
            "  PrLowerLeft={}, PrUpperRight={}",
            setup.pr_lower_left.to_debug_string(),
            setup.pr_upper_right.to_debug_string()
        ));
        self.line(&format!(
            "  PrGrid={}, PrGridColor={}, PrOverlapX={}, PrOverlapY={}",
            setup.pr_grid, setup.pr_grid_color, setup.pr_overlap_x, setup.pr_overlap_y
        ));
        self.line(&format!(
            "  PrintScale={}, PrIntensity={}, prLineWidth={}, PrReserved={}",
            dn(setup.print_scale),
            setup.pr_intensity,
            setup.pr_line_width,
            setup.pr_reserved
        ));
        self.line(&format!(
            "  PrStdFonts={}, PrReserved2={}, PrReserved3={}",
            setup.pr_std_fonts, setup.pr_reserved2, setup.pr_reserved3
        ));
        self.line(&format!(
            "  PartialLowerLeft={}, PartialLowerRight={}",
            setup.partial_lower_left.to_debug_string(),
            setup.partial_upper_right.to_debug_string()
        ));
        self.line(&format!("  Zoom={}, nZoomHist={}", dn(setup.zoom), setup.n_zoom_hist));
        for i in 0..usize::try_from(setup.n_zoom_hist).unwrap_or(0) {
            if let Some(z) = setup.zoom_hist.get(i) {
                self.dump_zoom_rec(z);
            }
        }
        self.line(&format!("  RealWorldCoord={}", setup.real_world_coord));
        self.line(&format!(
            "  HatchAreas={}, DimTemp={}, HideTemp={}, TempMode={}, TempColor={}",
            setup.hatch_areas, setup.dim_temp, setup.hide_temp, setup.temp_mode, setup.temp_color
        ));
        self.line("");
    }

    /// `DumpGpsAdjust`.
    fn dump_gps_adjust(&mut self, gps: &OcadGpsAdjust) {
        self.line(&format!("    Name={}, lpMap={}", os(&gps.name), gps.lp_map.to_debug_string()));
        self.line(&format!("    Lat={}, Long={}", dn(gps.lat), dn(gps.long)));
    }

    /// `DumpZoomRec`.
    fn dump_zoom_rec(&mut self, zoom: &OcadZoomRec) {
        self.line(&format!("    Zoom={}, Offset={}", dn(zoom.zoom), zoom.offset.to_debug_string()));
    }

    /// `DumpParamStringIndex`.
    fn dump_param_string_index(&mut self, reader: &mut FastBinaryReader, index: &OcadStIndex) -> OcadResult<()> {
        self.line(&format!("String of type {}", index.st_type));
        self.line(&format!("  ObjIndex={}", index.obj_index));
        let param = OcadParamString::read(reader, index)?;
        let first = self.remove_test_directory(os(&param.first_field));
        self.line(&format!("  firstField={first}"));
        for (i, code) in param.codes.iter().enumerate() {
            let value = param.values.get(i).and_then(|v| v.as_deref()).unwrap_or("");
            self.line(&format!("  code={code}, value={value}"));
        }
        self.line("");
        Ok(())
    }

    /// `DumpOcadSymbol`.
    fn dump_ocad_symbol(&mut self, sym: &OcadSymbol) {
        let version = self.version;
        if version <= 8 {
            self.line(&format!("Symbol definition for '{:.1}'", f64::from(sym.sym) / 10.0));
        } else {
            self.line(&format!("Symbol definition for '{}.{}'", sym.sym / 1000, sym.sym % 1000));
        }
        self.line(&format!(" {}': ", os(&sym.description)));
        self.line(&format!("  Size={}, Otp={}, SymTp={}, Flags={}", sym.size, sym.otp, sym.sym_tp, sym.flags));
        self.put("  ");
        self.put(&format!("  Status={}, Tool={}", sym.status, sym.tool));
        if version <= 8 {
            self.line(&format!(", FrWidth={}", sym.fr_width));
        } else {
            self.line("");
        }
        if version >= 9 {
            self.line(&format!(
                "  CsMode={}, CsObjType={}, CsCdFlags={}",
                sym.cs_mode, sym.cs_obj_type, sym.cs_cd_flags
            ));
        }
        if version <= 8 {
            self.put("  Colorset=");
            self.dump_bitmap(&sym.color_set, 0, 32);
        } else {
            self.put("  ColorsUsed=");
            for i in 0..usize::try_from(sym.n_colors).unwrap_or(0) {
                self.put(&format!("{} ", sym.colors_used.get(i).copied().unwrap_or(0)));
            }
            self.line("");
        }
        self.line("  Icon=");
        if version >= 9 {
            self.dump_icon(&sym.icon_bits, IconFormat::Ocad9);
        } else if sym.flags & 2 == 2 {
            self.dump_icon(&sym.icon_bits, IconFormat::Ocad8Compressed);
        } else {
            self.dump_icon(&sym.icon_bits, IconFormat::Ocad6);
        }
        match &sym.kind {
            OcadSymbolKind::Point(k) => self.dump_point_symbol(k),
            OcadSymbolKind::Line(k) => self.dump_line_symbol(k),
            OcadSymbolKind::LineText(k) => self.dump_line_text_symbol(k),
            OcadSymbolKind::Area(k) => self.dump_area_symbol(sym, k),
            OcadSymbolKind::Text(k) => self.dump_text_symbol(sym, k),
            OcadSymbolKind::Rect(k) => self.dump_rect_symbol(k),
        }
    }

    /// `DumpOcadPointSymbol`.
    fn dump_point_symbol(&mut self, sym: &OcadPointSymbol) {
        self.line(&format!("  DataSize={}", sym.data_size));
        self.line(&format!("  Reserved={}", sym.reserved));
        for elt in &sym.symbol_elts {
            self.dump_symbol_elt(elt);
        }
        self.line("");
    }

    /// `DumpOcadLineSymbol`.
    fn dump_line_symbol(&mut self, sym: &OcadLineSymbol) {
        self.line(&format!("  LineColor={}, LineWidth={}, LineEnds={}", sym.line_color, sym.line_width, sym.line_ends));
        self.line(&format!(
            "  DistFromStart={}, DistToEnd={}, MainLength={}, EndLength={}",
            sym.dist_from_start, sym.dist_to_end, sym.main_length, sym.end_length
        ));
        self.line(&format!("  MainGap={}, SecGap={}, EndGap={}", sym.main_gap, sym.sec_gap, sym.end_gap));
        self.line(&format!("  MinSym={}, nPrimSym={}, PrimSymDist={}", sym.min_sym, sym.n_prim_sym, sym.prim_sym_dist));
        self.line(&format!("  DblMode={}, DblFlags={}", sym.dbl_mode, sym.dbl_flags));
        self.line(&format!(
            "  DblFillColor={}, DblLeftColor={}, DblRightColor={}",
            sym.dbl_fill_color, sym.dbl_left_color, sym.dbl_right_color
        ));
        self.line(&format!(
            "  DblWidth={}, DblLeftWidth={}, DblRightWidth={}",
            sym.dbl_width, sym.dbl_left_width, sym.dbl_right_width
        ));
        self.line(&format!("  DblLength={}, DblGap={}", sym.dbl_length, sym.dbl_gap));
        self.line(&format!("  DecMode={}, DecLast={}", sym.dec_mode, sym.dec_last));
        self.put(&format!("  FrWidth = {}", sym.fr_width));
        if sym.fr_width > 0 {
            self.line(&format!(", FrColor={}, FrStyle={}", sym.fr_color, sym.fr_style));
        } else {
            // If the width is zero nothing is drawn, so the other fields are irrelevant.
            self.line("");
        }
        self.line(&format!("  DblRes=[{},{},{}]", sym.dbl_res[0], sym.dbl_res[1], sym.dbl_res[2]));
        self.line(&format!("  DecRes={}", sym.dec_res));

        for (title, elts) in [
            ("  PrimDElts:", &sym.prim_d_elts),
            ("  SecDElts:", &sym.sec_d_elts),
            ("  CornerDElts:", &sym.corner_d_elts),
            ("  StartDElts:", &sym.start_d_elts),
            ("  EndDElts:", &sym.end_d_elts),
        ] {
            if !elts.is_empty() {
                self.line(title);
                for elt in elts {
                    self.dump_symbol_elt(elt);
                }
            }
        }
        self.line(&format!("UseSymbolFlags:{}  Reserved:{}", sym.use_symbol_flags, sym.reserved));
        self.line("");
    }

    /// `DumpOcadLineTextSymbol`.
    fn dump_line_text_symbol(&mut self, sym: &OcadLineTextSymbol) {
        self.line(&format!(
            "  FontName={}, FontColor={}, FontSize={}",
            os(&sym.font_name),
            sym.font_color,
            sym.font_size
        ));
        self.line(&format!(
            "  Weight={}, Italic={}, CharSpace={}, WordSpace={}",
            sym.weight,
            tf(sym.italic),
            sym.char_space,
            sym.word_space
        ));
        self.line(&format!(
            "  FrMode={}, FrName={}, FrColor={}, FrSize={}",
            sym.fr_mode,
            os(&sym.fr_name),
            sym.fr_color,
            sym.fr_size
        ));
        self.line(&format!(
            "  FrWeight={}, FrItalic={}, FrOfX={}, FrOfY={}",
            sym.fr_weight,
            tf(sym.fr_italic),
            sym.fr_of_x,
            sym.fr_of_y
        ));
        self.line("");
    }

    /// `DumpOcadAreaSymbol` (`Flags` is the field of the base symbol).
    fn dump_area_symbol(&mut self, base: &OcadSymbol, sym: &OcadAreaSymbol) {
        self.line(&format!("  Flags={:X}, FillOn={}, FillColor={}", base.flags, tf(sym.fill_on), sym.fill_color));
        self.put(&format!("  HatchMode={}", sym.hatch_mode));
        if sym.hatch_mode > 0 {
            self.line(&format!(
                ", HatchColor={}, HatchLineWidth={}, HatchDist={}",
                sym.hatch_color, sym.hatch_line_width, sym.hatch_dist
            ));
        } else {
            self.line("");
        }
        self.line(&format!(
            "  HatchAngle1={}, HatchAngle2={}, HatchRes={}",
            sym.hatch_angle1, sym.hatch_angle2, sym.hatch_res
        ));
        self.line(&format!(
            "  StructMode={}, StructWidth={}, StructHeight={}, StructAngle={}",
            sym.struct_mode, sym.struct_width, sym.struct_height, sym.struct_angle
        ));
        if sym.data_size > 0 {
            self.line("  StructElts:");
            for elt in &sym.struct_elts {
                self.dump_symbol_elt(elt);
            }
        }
        self.line("");
    }

    /// `DumpOcadRectSymbol`.
    fn dump_rect_symbol(&mut self, sym: &OcadRectSymbol) {
        self.line(&format!("  LineColor={}, LineWidth={}, Radius={}", sym.line_color, sym.line_width, sym.radius));
        self.line(&format!(
            "  GridFlags={:X}, CellWidth={}, CellHeight={}",
            sym.grid_flags, sym.cell_width, sym.cell_height
        ));
        self.line(&format!(
            "  ResGridLineColor={}, ResGridLineWidth={}",
            sym.res_grid_line_color, sym.res_grid_line_width
        ));
        self.line(&format!("  UnnumCells={}, GridRes2={}", sym.unnum_cells, sym.grid_res2));
        self.line(&format!("  UnnumText={}", os(&sym.unnum_text)));
        self.line(&format!("  ResFontName={}", os(&sym.res_font_name)));
        self.line(&format!(
            "  ResFontColor={}, ResFontSize={}, ResWeight={}",
            sym.res_font_color, sym.font_size, sym.res_weight
        ));
        self.line(&format!("  ResItalic={}, ResOfsx={}, ResOfsY={}", tf(sym.res_italic), sym.res_ofs_x, sym.res_ofs_y));
        self.line("");
    }

    /// `DumpOcadTextSymbol`.
    fn dump_text_symbol(&mut self, _base: &OcadSymbol, sym: &OcadTextSymbol) {
        self.line(&format!(
            "  FontName={}, FontColor={}, FontSize={}",
            os(&sym.font_name),
            sym.font_color,
            sym.font_size
        ));
        self.line(&format!(
            "  Weight={}, Italic={}, CharSpace={}, WordSpace={}",
            sym.weight,
            tf(sym.italic),
            sym.char_space,
            sym.word_space
        ));
        self.line(&format!(
            "  Alignment={}, LineSpace={}, ParaSpace={}",
            sym.alignment, sym.line_space, sym.para_space
        ));
        self.line(&format!("  IndentFirst={}, IndentOther={}", sym.indent_first, sym.indent_other));
        self.put(&format!("  nTabs={}: ", sym.n_tabs));
        for i in 0..usize::try_from(sym.n_tabs).unwrap_or(0).min(32) {
            self.put(&format!("{} ", sym.tabs[i]));
        }
        self.line("");
        self.line(&format!(
            "  LBOn={}, LBColor={}, LBWidth={}, LBDist={}",
            tf(sym.lb_on),
            sym.lb_color,
            sym.lb_width,
            sym.lb_dist
        ));
        self.line(&format!(
            "  FrMode={}, FrName={}, FrColor={}, FrSize={}",
            sym.fr_mode,
            os(&sym.fr_name),
            sym.fr_color,
            sym.fr_size
        ));
        self.line(&format!(
            "  FrWeight={}, FrItalic={}, FrOfX={}, FrOfY={}",
            sym.fr_weight,
            tf(sym.fr_italic),
            sym.fr_of_x,
            sym.fr_of_y
        ));
        self.line("");
    }

    /// `DumpOcadSymbolElt`.
    fn dump_symbol_elt(&mut self, elt: &OcadSymbolElt) {
        self.put(&format!("  SymbolElement of type {} -- ", elt.st_type));
        match elt.st_type {
            1 => self.line("line"),
            2 => self.line("area"),
            3 => self.line("circle"),
            4 => self.line("dot"),
            _ => self.line("UNKNOWN"),
        }
        self.put("    ");
        // Only the values that are significant.
        if elt.st_type == 1 {
            self.put(&format!("stFlags={}  ", elt.st_flags));
        }
        self.put(&format!("stColor={}  ", elt.st_color));
        if elt.st_type == 1 || elt.st_type == 3 {
            self.put(&format!("stLineWidth={}  ", elt.st_line_width));
        }
        if elt.st_type == 3 || elt.st_type == 4 {
            self.put(&format!("stDiameter={}", elt.st_diameter));
        }
        self.line("");
        self.dump_coords(&elt.st_coords);
    }

    /// `DumpCoords`.
    fn dump_coords(&mut self, coords: &[OcadCoord]) {
        let mut i = 0;
        while i < coords.len() {
            self.put("    ");
            let mut cur_len = 4;
            while i < coords.len() && cur_len < 60 {
                let s = format!("{} ", coords[i].to_debug_string());
                cur_len += s.chars().count();
                self.put(&s);
                i += 1;
            }
            self.line("");
        }
    }

    /// `DumpOcadIndex`.
    fn dump_ocad_index(&mut self, index: &OcadIndex) {
        self.line(&format!("Index entry Sym={:.1}", f64::from(index.sym) / 10.0));
        if self.version >= 9 {
            self.line(&format!("  ObjType={}  Rex={}  Status={}", index.obj_type, index.rex, index.status));
            self.line(&format!("  ViewType={}  Color={}  ImpLayer={}", index.view_type, index.color, index.imp_layer));
        }
    }

    /// `DumpOcadObject`.
    fn dump_ocad_object(&mut self, obj: &OcadObject) {
        self.line(&format!("Object Sym={} Otp={}", dn(f64::from(obj.sym) / 10.0), obj.otp));
        self.line(&format!("  nItem={}, nText={}", obj.n_item, obj.n_text));
        self.line(&format!("  Ang={}", obj.ang));
        self.line(&format!("  Col={} (0x{:X})", obj.col, obj.col));
        self.line(&format!("  LineWidth={}  DiamFlags={}", obj.line_width, obj.diam_flags));
        if obj.n_text > 0 {
            self.line(&format!("  Text={}", os(&obj.text)));
        }
        if obj.n_object_string > 0 {
            self.line(&format!("  Object String={} (type={})", os(&obj.object_string), obj.object_string_type));
        }
        if obj.n_database_string > 0 {
            self.line(&format!("  Database string={}", os(&obj.database_string)));
        }
        self.dump_coords(&obj.coords);
        self.line("");
    }
}

impl Default for OcadDump {
    /// Same as [`OcadDump::new`].
    fn default() -> OcadDump {
        OcadDump::new()
    }
}
