//! The binary structures of the OCAD file format versions 6 to 12 and 2018 (`OcadFileFormat.cs`): file
//! header, file information, setup, symbol header and colors, symbol blocks, coordinates, object index
//! blocks, objects, string index blocks. The symbols are in [`crate::ocad::symbols`] and the parameter
//! strings in [`crate::ocad::param_string`].
//!
//! Layouts are little-endian and byte-exact with the C# `Read` and `Write` methods. Reading past the end of
//! the data is an [`OcadFileFormatException`] instead of a panic.

use super::binary::{FastBinaryReader, OcadFileFormatException, OcadResult, OcadWriter};
use pp_graphics::color::Color;
use std::collections::HashSet;

/// Convert an OCAD 4-bit bitmap icon to colors (`OcadConstants.ocadColorMap4Bit`).
pub const OCAD_COLOR_MAP_4_BIT: [Color; 16] = [
    Color::from_argb(255, 0, 0, 0),
    Color::from_argb(255, 128, 0, 0),
    Color::from_argb(255, 0, 128, 0),
    Color::from_argb(255, 128, 128, 0),
    Color::from_argb(255, 0, 0, 128),
    Color::from_argb(255, 128, 0, 128),
    Color::from_argb(255, 0, 128, 128),
    Color::from_argb(255, 192, 192, 192),
    Color::from_argb(255, 128, 128, 128),
    Color::from_argb(255, 255, 0, 0),
    Color::from_argb(255, 0, 255, 0),
    Color::from_argb(255, 255, 255, 0),
    Color::from_argb(255, 0, 0, 255),
    Color::from_argb(255, 255, 0, 255),
    Color::from_argb(255, 0, 255, 255),
    Color::from_argb(0, 255, 255, 255),
];

/// The color map of an OCAD 8-bit bitmap icon: a base-5 half-tone color cube of 125 entries, the last one
/// transparent white (`OcadConstants.ocadColorMap8Bit`).
pub fn ocad_color_map_8_bit() -> [Color; 125] {
    let mut map = [Color::from_argb(0, 255, 255, 255); 125];
    for (i, entry) in map.iter_mut().enumerate().take(124) {
        let r = ((i / 25) * 64).min(255) as u8;
        let g = (((i / 5) % 5) * 64).min(255) as u8;
        let b = ((i % 5) * 64).min(255) as u8;
        *entry = Color::from_argb(255, r, g, b);
    }
    map
}

/// The numbers of the OCAD string parameter types (`OcadStringParam`). The enum of C# has aliases
/// (`FirstSingleParam` equals `DisplayPar`), so they are constants here.
pub mod ocad_string_param {
    /// `CsObject`.
    pub const CS_OBJECT: i32 = 1;
    /// `Course`.
    pub const COURSE: i32 = 2;
    /// `Class`.
    pub const CLASS: i32 = 3;
    /// `DataSDet`.
    pub const DATA_S_DET: i32 = 4;
    /// `DbObject`.
    pub const DB_OBJECT: i32 = 5;
    /// `OimFile`.
    pub const OIM_FILE: i32 = 6;
    /// `PrevObj`.
    pub const PREV_OBJ: i32 = 7;
    /// `Template`.
    pub const TEMPLATE: i32 = 8;
    /// `Color`.
    pub const COLOR: i32 = 9;
    /// `SpotColor`.
    pub const SPOT_COLOR: i32 = 10;
    /// `FileInfo`.
    pub const FILE_INFO: i32 = 11;
    /// `Zoom`.
    pub const ZOOM: i32 = 12;
    /// `ImpLayer`.
    pub const IMP_LAYER: i32 = 13;
    /// `OimFind`.
    pub const OIM_FIND: i32 = 14;
    /// `SymTree`.
    pub const SYM_TREE: i32 = 15;
    /// `CryptInfo`.
    pub const CRYPT_INFO: i32 = 16;
    /// `Bookmark`.
    pub const BOOKMARK: i32 = 18;
    /// `Selection`.
    pub const SELECTION: i32 = 19;
    /// `GpsAdjustPar`.
    pub const GPS_ADJUST_PAR: i32 = 21;
    /// `GpsAdjustPoints`.
    pub const GPS_ADJUST_POINTS: i32 = 22;
    /// `Group`.
    pub const GROUP: i32 = 23;
    /// `RecentDocs`.
    pub const RECENT_DOCS: i32 = 24;
    /// `CsAutoCdAllocationTable`.
    pub const CS_AUTO_CD_ALLOCATION_TABLE: i32 = 25;
    /// `RulerGuidesList`.
    pub const RULER_GUIDES_LIST: i32 = 26;
    /// `LayoutObjects`.
    pub const LAYOUT_OBJECTS: i32 = 27;
    /// `LayoutFontAttributes`.
    pub const LAYOUT_FONT_ATTRIBUTES: i32 = 28;
    /// `PrintAndExportRectangleList`.
    pub const PRINT_AND_EXPORT_RECTANGLE_LIST: i32 = 29;
    /// `CountListParam`.
    pub const COUNT_LIST_PARAM: i32 = 30;
    /// `FirstSingleParam`, equal to `DisplayPar`.
    pub const FIRST_SINGLE_PARAM: i32 = 1024;
    /// `DisplayPar`.
    pub const DISPLAY_PAR: i32 = 1024;
    /// `OimPar`.
    pub const OIM_PAR: i32 = 1025;
    /// `PrintPar`.
    pub const PRINT_PAR: i32 = 1026;
    /// `CdPrintPar`.
    pub const CD_PRINT_PAR: i32 = 1027;
    /// `TemplatePar`.
    pub const TEMPLATE_PAR: i32 = 1028;
    /// `EpsPar`.
    pub const EPS_PAR: i32 = 1029;
    /// `ViewPar`.
    pub const VIEW_PAR: i32 = 1030;
    /// `CoursePar`.
    pub const COURSE_PAR: i32 = 1031;
    /// `TiffPar`.
    pub const TIFF_PAR: i32 = 1032;
    /// `TilesPar`.
    pub const TILES_PAR: i32 = 1033;
    /// `DbPar`.
    pub const DB_PAR: i32 = 1034;
    /// `ExportPar`.
    pub const EXPORT_PAR: i32 = 1035;
    /// `CourseSelPar`.
    pub const COURSE_SEL_PAR: i32 = 1036;
    /// `ExpCsTextPar`.
    pub const EXP_CS_TEXT_PAR: i32 = 1037;
    /// `ExpCsStatPar`.
    pub const EXP_CS_STAT_PAR: i32 = 1038;
    /// `ScalePar`.
    pub const SCALE_PAR: i32 = 1039;
    /// `DbCreateObjPar`.
    pub const DB_CREATE_OBJ_PAR: i32 = 1040;
    /// `SelectedSpotColors`.
    pub const SELECTED_SPOT_COLORS: i32 = 1041;
    /// `XmlScriptPar`.
    pub const XML_SCRIPT_PAR: i32 = 1042;
    /// `BackupPar`.
    pub const BACKUP_PAR: i32 = 1043;
    /// `ExportPartOfMapPar`.
    pub const EXPORT_PART_OF_MAP_PAR: i32 = 1044;
    /// `DemPar`.
    pub const DEM_PAR: i32 = 1045;
    /// `GpsImportFilePar`.
    pub const GPS_IMPORT_FILE_PAR: i32 = 1046;
    /// `ImportXyz`.
    pub const IMPORT_XYZ: i32 = 1047;
    /// `RelayCoursesDialog`.
    pub const RELAY_COURSES_DIALOG: i32 = 1048;
    /// `CsAutoControlDescriptio`.
    pub const CS_AUTO_CONTROL_DESCRIPTIO: i32 = 1049;
    /// `GpxExportPar`.
    pub const GPX_EXPORT_PAR: i32 = 1050;
    /// `KmiInfo`.
    pub const KMI_INFO: i32 = 1051;
    /// `GpsRouteAnalyzer`.
    pub const GPS_ROUTE_ANALYZER: i32 = 1052;
    /// `CoordinateSystemPar`.
    pub const COORDINATE_SYSTEM_PAR: i32 = 1053;
    /// `GraticulePar`.
    pub const GRATICULE_PAR: i32 = 1054;
    /// `si_GraticuleNameIndexPar`.
    pub const SI_GRATICULE_NAME_INDEX_PAR: i32 = 1055;
    /// `si_KmzExportPar`.
    pub const SI_KMZ_EXPORT_PAR: i32 = 1056;
    /// `si_LegendPar`.
    pub const SI_LEGEND_PAR: i32 = 1057;
    /// `si_RulersPar`.
    pub const SI_RULERS_PAR: i32 = 1058;
    /// `si_RulerGuidesPar`.
    pub const SI_RULER_GUIDES_PAR: i32 = 1059;
    /// `si_DbOptions`.
    pub const SI_DB_OPTIONS: i32 = 1060;
    /// `si_MapNotes`.
    pub const SI_MAP_NOTES: i32 = 1061;
    /// `si_SendFileByEmail`.
    pub const SI_SEND_FILE_BY_EMAIL: i32 = 1062;
    /// `si_MapGridPar`.
    pub const SI_MAP_GRID_PAR: i32 = 1063;
    /// `si_DemSlopePar`.
    pub const SI_DEM_SLOPE_PAR: i32 = 1064;
    /// `si_DemProfilePar`.
    pub const SI_DEM_PROFILE_PAR: i32 = 1065;
    /// `si_DemHillshadingPar`.
    pub const SI_DEM_HILLSHADING_PAR: i32 = 1066;
    /// `si_DemHypsometricMapPar`.
    pub const SI_DEM_HYPSOMETRIC_MAP_PAR: i32 = 1067;
    /// `si_DemClassifyVegetationPar`.
    pub const SI_DEM_CLASSIFY_VEGETATION_PAR: i32 = 1068;
    /// `si_ShapeExportPar`.
    pub const SI_SHAPE_EXPORT_PAR: i32 = 1069;
    /// `si_DxfExportPar`.
    pub const SI_DXF_EXPORT_PAR: i32 = 1070;
    /// `si_DemImportLasPar`.
    pub const SI_DEM_IMPORT_LAS_PAR: i32 = 1071;
    /// `si_MapRoutingPar`.
    pub const SI_MAP_ROUTING_PAR: i32 = 1072;
    /// `LastSingleParam`.
    pub const LAST_SINGLE_PARAM: i32 = 1073;
    /// `CountSingleParam`.
    pub const COUNT_SINGLE_PARAM: i32 = LAST_SINGLE_PARAM - FIRST_SINGLE_PARAM;
}

/// The header at the start of an OCAD file (`OcadFileHeader`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadFileHeader {
    /// `OCADMark`, 0x0CAD in an OCAD file.
    pub ocad_mark: i16,
    /// `SectionMark`.
    pub section_mark: i16,
    /// `Version`, the OCAD version (6 to 12; 12 is also OCAD 2018).
    pub version: i16,
    /// `Subversion`.
    pub subversion: i16,
    /// `FirstSymBlk`, position of the first symbol block.
    pub first_sym_blk: i32,
    /// `FirstIdxBlk`, position of the first object index block.
    pub first_idx_blk: i32,
    /// `SetupPos`.
    pub setup_pos: i32,
    /// `SetupSize`.
    pub setup_size: i32,
    /// `InfoPos`.
    pub info_pos: i32,
    /// `InfoSize`.
    pub info_size: i32,
    /// `FirstStIndexBlk`, position of the first string index block.
    pub first_st_index_blk: i32,
    /// `Reserved2`.
    pub reserved2: i32,
    /// `Reserved3`.
    pub reserved3: i32,
    /// `Reserved4`.
    pub reserved4: i32,
    /// `Reserved5`, only in version 12 and later.
    pub reserved5: i32,
    /// `Reserved6`, only in version 12 and later.
    pub reserved6: i32,
    /// `MrStartBlockPosition`, only in version 12 and later.
    pub mr_start_block_position: i32,
}

impl OcadFileHeader {
    /// Reads the header at the current position (`Read`); 28 bytes, 40 for version 12 and later.
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadFileHeader> {
        let mut h = OcadFileHeader {
            ocad_mark: reader.read_int16()?,
            section_mark: reader.read_int16()?,
            version: reader.read_int16()?,
            subversion: reader.read_int16()?,
            first_sym_blk: reader.read_int32()?,
            first_idx_blk: reader.read_int32()?,
            setup_pos: reader.read_int32()?,
            setup_size: reader.read_int32()?,
            info_pos: reader.read_int32()?,
            info_size: reader.read_int32()?,
            first_st_index_blk: reader.read_int32()?,
            reserved2: reader.read_int32()?,
            reserved3: reader.read_int32()?,
            reserved4: reader.read_int32()?,
            ..OcadFileHeader::default()
        };
        if h.version >= 12 {
            h.reserved5 = reader.read_int32()?;
            h.reserved6 = reader.read_int32()?;
            h.mr_start_block_position = reader.read_int32()?;
        }
        Ok(h)
    }

    /// Writes the header (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.ocad_mark);
        writer.write_i16(self.section_mark);
        writer.write_i16(self.version);
        writer.write_i16(self.subversion);
        writer.write_i32(self.first_sym_blk);
        writer.write_i32(self.first_idx_blk);
        writer.write_i32(self.setup_pos);
        writer.write_i32(self.setup_size);
        writer.write_i32(self.info_pos);
        writer.write_i32(self.info_size);
        writer.write_i32(self.first_st_index_blk);
        writer.write_i32(self.reserved2);
        writer.write_i32(self.reserved3);
        writer.write_i32(self.reserved4);
        if self.version >= 12 {
            writer.write_i32(self.reserved5);
            writer.write_i32(self.reserved6);
            writer.write_i32(self.mr_start_block_position);
        }
    }
}

/// The file information text of an OCAD file (`OcadFileInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadFileInfo {
    /// `Info`, `None` when empty.
    pub info: Option<String>,
}

impl OcadFileInfo {
    /// Reads the text at `info_pos` of `info_size` bytes, up to the first 0 (`Read`).
    pub fn read(reader: &mut FastBinaryReader, info_pos: i32, info_size: i32) -> OcadResult<OcadFileInfo> {
        let mut info = None;
        if info_size != 0 {
            reader.seek(i64::from(info_pos))?;
            let chars = reader.read_chars(info_size)?;
            let end = chars.iter().position(|&c| c == '\0').unwrap_or(chars.len());
            if end > 0 {
                info = Some(chars[..end].iter().collect());
            }
        }
        Ok(OcadFileInfo { info })
    }
}

/// A point of the map with the OCAD flags in the low byte of each coordinate (`OcadCoord`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OcadCoord {
    /// `x`: the coordinate in the high 24 bits, the flags in the low byte.
    pub x: i32,
    /// `y`: the coordinate in the high 24 bits, the flags in the low byte.
    pub y: i32,
}

impl OcadCoord {
    /// The size of a coordinate in the file (`SizeInBytes`).
    pub const SIZE_IN_BYTES: usize = 8;

    /// Creates a coordinate (`new OcadCoord(x, y)`).
    pub fn new(x: i32, y: i32) -> OcadCoord {
        OcadCoord { x, y }
    }

    /// Reads a coordinate (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadCoord> {
        Ok(OcadCoord { x: reader.read_int32()?, y: reader.read_int32()? })
    }

    /// Reads `n_coord` coordinates; a negative count or one larger than the data left is an error
    /// (`ReadCoords`).
    pub fn read_coords(reader: &mut FastBinaryReader, n_coord: i32) -> OcadResult<Vec<OcadCoord>> {
        let n = usize::try_from(n_coord).map_err(|_| OcadFileFormatException::corrupt())?;
        if n > reader.remaining() / OcadCoord::SIZE_IN_BYTES {
            return Err(OcadFileFormatException::corrupt());
        }
        let mut coords = Vec::with_capacity(n);
        for _ in 0..n {
            coords.push(OcadCoord::read(reader)?);
        }
        Ok(coords)
    }

    /// Writes the coordinate (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i32(self.x);
        writer.write_i32(self.y);
    }

    /// Writes coordinates (`WriteCoords`).
    pub fn write_coords(writer: &mut OcadWriter, coords: &[OcadCoord]) {
        for c in coords {
            c.write(writer);
        }
    }

    /// A text for debugging, with the coordinates in millimetres and the flags by name (`ToString`).
    pub fn to_debug_string(&self) -> String {
        let x_coord = f64::from(self.x >> 8) / 100.0;
        let y_coord = f64::from(self.y >> 8) / 100.0;
        let x_flags = self.x & 0xFF;
        let y_flags = self.y & 0xFF;
        let mut flags = String::new();
        for (bit, name) in [(1, ", Curve1"), (2, ", Curve2"), (4, ", NoLeft"), (8, ", Gap")] {
            if x_flags & bit != 0 {
                flags.push_str(name);
            }
        }
        for (bit, name) in [(1, ", Corner"), (2, ", Hole"), (4, ", NoRight"), (8, ", DashPt")] {
            if y_flags & bit != 0 {
                flags.push_str(name);
            }
        }
        format!("({x_coord:.2},{y_coord:.2}{flags})")
    }
}

/// A GPS adjustment point (`OcadGpsAdjust`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcadGpsAdjust {
    /// `lpMap`.
    pub lp_map: OcadCoord,
    /// `Lat`.
    pub lat: f64,
    /// `Long`.
    pub long: f64,
    /// `Name`.
    pub name: Option<String>,
}

impl OcadGpsAdjust {
    /// Reads the structure (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadGpsAdjust> {
        Ok(OcadGpsAdjust {
            lp_map: OcadCoord::read(reader)?,
            lat: reader.read_double()?,
            long: reader.read_double()?,
            name: Some(reader.read_delphi_string(15)?),
        })
    }

    /// Writes the structure (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        self.lp_map.write(writer);
        writer.write_f64(self.lat);
        writer.write_f64(self.long);
        writer.write_delphi_string(self.name.as_deref(), 15);
    }
}

/// An entry of the zoom history (`OcadZoomRec`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OcadZoomRec {
    /// `Zoom`.
    pub zoom: f64,
    /// `Offset`.
    pub offset: OcadCoord,
}

impl OcadZoomRec {
    /// Reads the structure (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadZoomRec> {
        Ok(OcadZoomRec { zoom: reader.read_double()?, offset: OcadCoord::read(reader)? })
    }

    /// Writes the structure (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_f64(self.zoom);
        self.offset.write(writer);
    }
}

/// The setup block of an OCAD file: scale, real world coordinates, template, print area (`OcadSetup`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcadSetup {
    /// `Offset`.
    pub offset: OcadCoord,
    /// `rGridDist`.
    pub r_grid_dist: f64,
    /// `WorkMode`.
    pub work_mode: i16,
    /// `LineMode`.
    pub line_mode: i16,
    /// `EditMode`.
    pub edit_mode: i16,
    /// `ActSym`.
    pub act_sym: i16,
    /// `MapScale`.
    pub map_scale: f64,
    /// `RealWorldOfsX`.
    pub real_world_ofs_x: f64,
    /// `RealWorldOfsY`.
    pub real_world_ofs_y: f64,
    /// `RealWorldAngle`.
    pub real_world_angle: f64,
    /// `RealWorldGrid`.
    pub real_world_grid: f64,
    /// `GpsAngle`.
    pub gps_angle: f64,
    /// `aGpsAdjust`, always 12 entries.
    pub a_gps_adjust: [OcadGpsAdjust; 12],
    /// `nGpsAdjust`.
    pub n_gps_adjust: i32,
    /// `DraftScaleX`.
    pub draft_scale_x: f64,
    /// `DraftScaleY`.
    pub draft_scale_y: f64,
    /// `TempOffset`.
    pub temp_offset: OcadCoord,
    /// `TemplateFileName`.
    pub template_file_name: Option<String>,
    /// `TemplateEnabled`.
    pub template_enabled: u16,
    /// `TempResol`.
    pub temp_resol: i16,
    /// `rTempAng`.
    pub r_temp_ang: f64,
    /// `Res1`.
    pub res1: OcadCoord,
    /// `Res2`.
    pub res2: f64,
    /// `PrLowerLeft`.
    pub pr_lower_left: OcadCoord,
    /// `PrUpperRight`.
    pub pr_upper_right: OcadCoord,
    /// `PrGrid`.
    pub pr_grid: u16,
    /// `PrGridColor`.
    pub pr_grid_color: i16,
    /// `PrOverlapX`.
    pub pr_overlap_x: i16,
    /// `PrOverlapY`.
    pub pr_overlap_y: i16,
    /// `PrintScale`.
    pub print_scale: f64,
    /// `PrIntensity`.
    pub pr_intensity: i16,
    /// `PrLineWidth`.
    pub pr_line_width: i16,
    /// `PrReserved`.
    pub pr_reserved: u16,
    /// `PrStdFonts`.
    pub pr_std_fonts: u16,
    /// `PrReserved2`.
    pub pr_reserved2: u16,
    /// `PrReserved3`.
    pub pr_reserved3: u16,
    /// `PartialLowerLeft`.
    pub partial_lower_left: OcadCoord,
    /// `PartialUpperRight`.
    pub partial_upper_right: OcadCoord,
    /// `Zoom`.
    pub zoom: f64,
    /// `ZoomHist`, always 9 entries.
    pub zoom_hist: [OcadZoomRec; 9],
    /// `nZoomHist`.
    pub n_zoom_hist: i32,
    /// `RealWorldCoord`.
    pub real_world_coord: u16,
    /// `FileName`.
    pub file_name: Option<String>,
    /// `HatchAreas`.
    pub hatch_areas: u16,
    /// `DimTemp`.
    pub dim_temp: u16,
    /// `HideTemp`.
    pub hide_temp: u16,
    /// `TempMode`.
    pub temp_mode: i16,
    /// `TempColor`.
    pub temp_color: i16,
}

impl OcadSetup {
    /// Reads the setup at `file_pos`; the block can be shorter than the full structure (older versions), and
    /// reading stops when `file_len` bytes have been read (`Read`).
    pub fn read(reader: &mut FastBinaryReader, file_pos: i32, file_len: i64) -> OcadResult<OcadSetup> {
        reader.seek(i64::from(file_pos))?;
        let mut s = OcadSetup::default();
        let start = i64::from(file_pos);
        // Checks whether the block has been read completely.
        macro_rules! done {
            () => {
                if reader.position() as i64 - start >= file_len {
                    return Ok(s);
                }
            };
        }
        s.offset = OcadCoord::read(reader)?;
        done!();
        s.r_grid_dist = reader.read_double()?;
        done!();
        s.work_mode = reader.read_int16()?;
        done!();
        s.line_mode = reader.read_int16()?;
        done!();
        s.edit_mode = reader.read_int16()?;
        done!();
        s.act_sym = reader.read_int16()?;
        done!();
        s.map_scale = reader.read_double()?;
        done!();
        s.real_world_ofs_x = reader.read_double()?;
        done!();
        s.real_world_ofs_y = reader.read_double()?;
        done!();
        s.real_world_angle = reader.read_double()?;
        done!();
        s.real_world_grid = reader.read_double()?;
        done!();
        s.gps_angle = reader.read_double()?;
        done!();
        for i in 0..12 {
            s.a_gps_adjust[i] = OcadGpsAdjust::read(reader)?;
        }
        s.n_gps_adjust = reader.read_int32()?;
        done!();
        s.draft_scale_x = reader.read_double()?;
        done!();
        s.draft_scale_y = reader.read_double()?;
        done!();
        s.temp_offset = OcadCoord::read(reader)?;
        done!();
        s.template_file_name = Some(reader.read_delphi_string(255)?);
        done!();
        s.template_enabled = reader.read_uint16()?;
        done!();
        s.temp_resol = reader.read_int16()?;
        done!();
        s.r_temp_ang = reader.read_double()?;
        done!();
        s.res1 = OcadCoord::read(reader)?;
        done!();
        s.res2 = reader.read_double()?;
        done!();
        s.pr_lower_left = OcadCoord::read(reader)?;
        done!();
        s.pr_upper_right = OcadCoord::read(reader)?;
        done!();
        s.pr_grid = reader.read_uint16()?;
        done!();
        s.pr_grid_color = reader.read_int16()?;
        done!();
        s.pr_overlap_x = reader.read_int16()?;
        done!();
        s.pr_overlap_y = reader.read_int16()?;
        done!();
        s.print_scale = reader.read_double()?;
        done!();
        s.pr_intensity = reader.read_int16()?;
        done!();
        s.pr_line_width = reader.read_int16()?;
        done!();
        s.pr_reserved = reader.read_uint16()?;
        done!();
        s.pr_std_fonts = reader.read_uint16()?;
        done!();
        s.pr_reserved2 = reader.read_uint16()?;
        done!();
        s.pr_reserved3 = reader.read_uint16()?;
        done!();
        s.partial_lower_left = OcadCoord::read(reader)?;
        done!();
        s.partial_upper_right = OcadCoord::read(reader)?;
        done!();
        s.zoom = reader.read_double()?;
        done!();
        for i in 0..9 {
            s.zoom_hist[i] = OcadZoomRec::read(reader)?;
        }
        s.n_zoom_hist = reader.read_int32()?;
        done!();
        s.real_world_coord = reader.read_uint16()?;
        done!();
        s.file_name = Some(reader.read_delphi_string(255)?);
        done!();
        s.hatch_areas = reader.read_uint16()?;
        done!();
        s.dim_temp = reader.read_uint16()?;
        done!();
        s.hide_temp = reader.read_uint16()?;
        done!();
        s.temp_mode = reader.read_int16()?;
        done!();
        s.temp_color = reader.read_int16()?;
        done!();
        Ok(s)
    }

    /// Writes the setup (`Write`); the fields after the zoom history only from version 7. A count of GPS
    /// adjustment points or zoom entries above the array size is limited to the array size.
    pub fn write(&self, writer: &mut OcadWriter, version: i32) {
        let empty_gps = OcadGpsAdjust::default();
        let empty_zoom = OcadZoomRec::default();
        self.offset.write(writer);
        writer.write_f64(self.r_grid_dist);
        writer.write_i16(self.work_mode);
        writer.write_i16(self.line_mode);
        writer.write_i16(self.edit_mode);
        writer.write_i16(self.act_sym);
        writer.write_f64(self.map_scale);
        writer.write_f64(self.real_world_ofs_x);
        writer.write_f64(self.real_world_ofs_y);
        writer.write_f64(self.real_world_angle);
        writer.write_f64(self.real_world_grid);
        writer.write_f64(self.gps_angle);
        let n_gps = self.n_gps_adjust.clamp(0, 12) as usize;
        for i in 0..12 {
            if i < n_gps { &self.a_gps_adjust[i] } else { &empty_gps }.write(writer);
        }
        writer.write_i32(self.n_gps_adjust);
        writer.write_f64(self.draft_scale_x);
        writer.write_f64(self.draft_scale_y);
        self.temp_offset.write(writer);
        writer.write_delphi_string(self.template_file_name.as_deref(), 255);
        writer.write_u16(self.template_enabled);
        writer.write_i16(self.temp_resol);
        writer.write_f64(self.r_temp_ang);
        self.res1.write(writer);
        writer.write_f64(self.res2);
        self.pr_lower_left.write(writer);
        self.pr_upper_right.write(writer);
        writer.write_u16(self.pr_grid);
        writer.write_i16(self.pr_grid_color);
        writer.write_i16(self.pr_overlap_x);
        writer.write_i16(self.pr_overlap_y);
        writer.write_f64(self.print_scale);
        writer.write_i16(self.pr_intensity);
        writer.write_i16(self.pr_line_width);
        writer.write_u16(self.pr_reserved);
        writer.write_u16(self.pr_std_fonts);
        writer.write_u16(self.pr_reserved2);
        writer.write_u16(self.pr_reserved3);
        self.partial_lower_left.write(writer);
        self.partial_upper_right.write(writer);
        writer.write_f64(self.zoom);
        let n_zoom = self.n_zoom_hist.clamp(0, 9) as usize;
        for i in 0..9 {
            if i < n_zoom { &self.zoom_hist[i] } else { &empty_zoom }.write(writer);
        }
        writer.write_i32(self.n_zoom_hist);
        if version >= 7 {
            writer.write_u16(self.real_world_coord);
            writer.write_delphi_string(self.file_name.as_deref(), 255);
            writer.write_u16(self.hatch_areas);
            writer.write_u16(self.dim_temp);
            writer.write_u16(self.hide_temp);
            writer.write_i16(self.temp_mode);
            writer.write_i16(self.temp_color);
        }
    }
}

/// A CMYK color of the symbol header, one byte per component (`OcadCmyk`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OcadCmyk {
    /// `cyan`.
    pub cyan: u8,
    /// `magenta`.
    pub magenta: u8,
    /// `yellow`.
    pub yellow: u8,
    /// `black`.
    pub black: u8,
}

impl OcadCmyk {
    /// Reads the color (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadCmyk> {
        Ok(OcadCmyk {
            cyan: reader.read_byte()?,
            magenta: reader.read_byte()?,
            yellow: reader.read_byte()?,
            black: reader.read_byte()?,
        })
    }

    /// Writes the color (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_u8(self.cyan);
        writer.write_u8(self.magenta);
        writer.write_u8(self.yellow);
        writer.write_u8(self.black);
    }

    /// A text for debugging (`ToString`).
    pub fn to_debug_string(&self) -> String {
        format!(" Cy={} Mg={} Yl={} Bk={}", self.cyan, self.magenta, self.yellow, self.black)
    }
}

/// A color of the map in the symbol header (`OcadColorInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadColorInfo {
    /// `ColorNum`.
    pub color_num: i16,
    /// `Overprint`.
    pub overprint: i16,
    /// `Color`.
    pub color: OcadCmyk,
    /// `ColorName`.
    pub color_name: Option<String>,
    /// `SepPercentage`, 32 bytes.
    pub sep_percentage: Vec<u8>,
}

impl Default for OcadColorInfo {
    /// A color with zero fields and 32 zero separation percentages.
    fn default() -> Self {
        OcadColorInfo {
            color_num: 0,
            overprint: 0,
            color: OcadCmyk::default(),
            color_name: None,
            sep_percentage: vec![0; 32],
        }
    }
}

impl OcadColorInfo {
    /// Reads the color (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadColorInfo> {
        Ok(OcadColorInfo {
            color_num: reader.read_int16()?,
            overprint: reader.read_int16()?,
            color: OcadCmyk::read(reader)?,
            color_name: Some(reader.read_delphi_string(31)?),
            sep_percentage: reader.read_byte_array(32)?,
        })
    }

    /// Writes the color (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.color_num);
        writer.write_i16(self.overprint);
        self.color.write(writer);
        writer.write_delphi_string(self.color_name.as_deref(), 31);
        writer.write_bytes(&self.sep_percentage);
    }
}

/// A color separation of the symbol header (`OcadColorSep`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadColorSep {
    /// `SepName`.
    pub sep_name: Option<String>,
    /// `Color`.
    pub color: OcadCmyk,
    /// `RasterFreq`.
    pub raster_freq: i16,
    /// `RasterAngle`.
    pub raster_angle: i16,
}

impl OcadColorSep {
    /// Reads the separation (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadColorSep> {
        Ok(OcadColorSep {
            sep_name: Some(reader.read_delphi_string(15)?),
            color: OcadCmyk::read(reader)?,
            raster_freq: reader.read_int16()?,
            raster_angle: reader.read_int16()?,
        })
    }

    /// Writes the separation (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_delphi_string(self.sep_name.as_deref(), 15);
        self.color.write(writer);
        writer.write_i16(self.raster_freq);
        writer.write_i16(self.raster_angle);
    }
}

/// The symbol header with the colors of OCAD versions up to 8 (`OcadSymbolHeader`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadSymbolHeader {
    /// `nColors`.
    pub n_colors: i16,
    /// `nColorSep`.
    pub n_color_sep: i16,
    /// `CyanFreq`.
    pub cyan_freq: i16,
    /// `CyanAng`.
    pub cyan_ang: i16,
    /// `MagentaFreq`.
    pub magenta_freq: i16,
    /// `MagentaAng`.
    pub magenta_ang: i16,
    /// `YellowFreq`.
    pub yellow_freq: i16,
    /// `YellowAng`.
    pub yellow_ang: i16,
    /// `BlackFreq`.
    pub black_freq: i16,
    /// `BlackAng`.
    pub black_ang: i16,
    /// `Res1`.
    pub res1: i16,
    /// `Res2`.
    pub res2: i16,
    /// `aColorInfo`, 256 entries.
    pub a_color_info: Vec<OcadColorInfo>,
    /// `aColorSep`, 32 entries.
    pub a_color_sep: Vec<OcadColorSep>,
}

impl Default for OcadSymbolHeader {
    /// A header with zero fields, 256 default colors and 32 default separations.
    fn default() -> Self {
        OcadSymbolHeader {
            n_colors: 0,
            n_color_sep: 0,
            cyan_freq: 0,
            cyan_ang: 0,
            magenta_freq: 0,
            magenta_ang: 0,
            yellow_freq: 0,
            yellow_ang: 0,
            black_freq: 0,
            black_ang: 0,
            res1: 0,
            res2: 0,
            a_color_info: vec![OcadColorInfo::default(); 256],
            a_color_sep: vec![OcadColorSep::default(); 32],
        }
    }
}

impl OcadSymbolHeader {
    /// Reads the header (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadSymbolHeader> {
        let mut h = OcadSymbolHeader {
            n_colors: reader.read_int16()?,
            n_color_sep: reader.read_int16()?,
            cyan_freq: reader.read_int16()?,
            cyan_ang: reader.read_int16()?,
            magenta_freq: reader.read_int16()?,
            magenta_ang: reader.read_int16()?,
            yellow_freq: reader.read_int16()?,
            yellow_ang: reader.read_int16()?,
            black_freq: reader.read_int16()?,
            black_ang: reader.read_int16()?,
            res1: reader.read_int16()?,
            res2: reader.read_int16()?,
            a_color_info: Vec::with_capacity(256),
            a_color_sep: Vec::with_capacity(32),
        };
        for _ in 0..256 {
            h.a_color_info.push(OcadColorInfo::read(reader)?);
        }
        for _ in 0..32 {
            h.a_color_sep.push(OcadColorSep::read(reader)?);
        }
        Ok(h)
    }

    /// Writes the header (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.n_colors);
        writer.write_i16(self.n_color_sep);
        writer.write_i16(self.cyan_freq);
        writer.write_i16(self.cyan_ang);
        writer.write_i16(self.magenta_freq);
        writer.write_i16(self.magenta_ang);
        writer.write_i16(self.yellow_freq);
        writer.write_i16(self.yellow_ang);
        writer.write_i16(self.black_freq);
        writer.write_i16(self.black_ang);
        writer.write_i16(self.res1);
        writer.write_i16(self.res2);
        for c in &self.a_color_info {
            c.write(writer);
        }
        for c in &self.a_color_sep {
            c.write(writer);
        }
    }
}

/// The positions of the symbols of a file, from the chain of symbol blocks (`OcadSymbolBlocks`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadSymbolBlocks {
    /// `filepositions`: the non-zero positions, in order.
    pub filepositions: Vec<i32>,
}

impl OcadSymbolBlocks {
    /// Reads the chain of blocks that starts at `first_block`; a block that was already read ends the chain
    /// (`Read`).
    pub fn read(reader: &mut FastBinaryReader, first_block: i32) -> OcadResult<OcadSymbolBlocks> {
        let mut filepositions = Vec::new();
        let mut visited: HashSet<i32> = HashSet::new();
        let mut next_block = first_block;
        while next_block != 0 {
            if !visited.insert(next_block) {
                break;
            }
            reader.seek(i64::from(next_block))?;
            next_block = reader.read_int32()?;
            for _ in 0..256 {
                let pos = reader.read_int32()?;
                if pos != 0 {
                    filepositions.push(pos);
                }
            }
        }
        Ok(OcadSymbolBlocks { filepositions })
    }
}

/// A block of 256 symbol positions to write (`OcadSymbolBlock`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadSymbolBlock {
    /// `NextBlock`.
    pub next_block: i32,
    /// `FilePos`, 256 entries.
    pub file_pos: Vec<i32>,
}

impl Default for OcadSymbolBlock {
    /// An empty block (`new OcadSymbolBlock()`).
    fn default() -> Self {
        OcadSymbolBlock { next_block: 0, file_pos: vec![0; 256] }
    }
}

impl OcadSymbolBlock {
    /// Writes the block (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i32(self.next_block);
        for &p in &self.file_pos {
            writer.write_i32(p);
        }
    }
}

/// An entry of the object index (`OcadIndex`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OcadIndex {
    /// `ObjectIndex`, counted from 1 over all the blocks.
    pub object_index: i32,
    /// `LowerLeft`.
    pub lower_left: OcadCoord,
    /// `UpperRight`.
    pub upper_right: OcadCoord,
    /// `Pos`.
    pub pos: i32,
    /// `Len`, whose meaning changes in OCAD 8.
    pub len: i32,
    /// `Sym`.
    pub sym: i32,
    /// `ObjType`.
    pub obj_type: u8,
    /// `Rex`.
    pub rex: u8,
    /// `Status`.
    pub status: u8,
    /// `ViewType`.
    pub view_type: u8,
    /// `Color`.
    pub color: i16,
    /// `Group`.
    pub group: i16,
    /// `ImpLayer`.
    pub imp_layer: i16,
    /// `LayoutFont`.
    pub layout_font: u8,
    /// `DbDatasetHash`.
    pub db_dataset_hash: u8,
    /// `DbKeyHash`.
    pub db_key_hash: u8,
}

impl OcadIndex {
    /// Reads an entry for the given version and object index (`Read`).
    pub fn read(reader: &mut FastBinaryReader, version: i32, object_index: i32) -> OcadResult<OcadIndex> {
        let mut i = OcadIndex { object_index, ..OcadIndex::default() };
        i.lower_left = OcadCoord::read(reader)?;
        i.upper_right = OcadCoord::read(reader)?;
        if version <= 8 {
            i.pos = reader.read_int32()?;
            i.len = i32::from(reader.read_int16()?);
            i.sym = i32::from(reader.read_int16()?);
        } else {
            i.pos = reader.read_int32()?;
            i.len = reader.read_int32()?;
            i.sym = reader.read_int32()?;
            i.obj_type = reader.read_byte()?;
            i.rex = reader.read_byte()?;
            i.status = reader.read_byte()?;
            i.view_type = reader.read_byte()?;
            i.color = reader.read_int16()?;
            if version >= 11 {
                i.group = reader.read_int16()?;
            } else {
                reader.read_int16()?;
            }
            i.imp_layer = reader.read_int16()?;
            if version >= 12 {
                i.db_dataset_hash = reader.read_byte()?;
                i.db_key_hash = reader.read_byte()?;
            } else {
                i.layout_font = reader.read_byte()?;
                reader.read_byte()?;
            }
        }
        Ok(i)
    }

    /// Writes an entry for the given version (`Write`).
    pub fn write(&self, writer: &mut OcadWriter, version: i32) {
        self.lower_left.write(writer);
        self.upper_right.write(writer);
        if version <= 8 {
            writer.write_i32(self.pos);
            writer.write_i16(self.len as i16);
            writer.write_i16(self.sym as i16);
        } else {
            writer.write_i32(self.pos);
            writer.write_i32(self.len);
            writer.write_i32(self.sym);
            writer.write_u8(self.obj_type);
            writer.write_u8(self.rex);
            writer.write_u8(self.status);
            writer.write_u8(self.view_type);
            writer.write_i16(self.color);
            if version >= 11 {
                writer.write_i16(self.group);
            } else {
                writer.write_i16(0);
            }
            writer.write_i16(self.imp_layer);
            if version >= 12 {
                writer.write_u8(self.db_dataset_hash);
                writer.write_u8(self.db_key_hash);
            } else {
                writer.write_u8(self.layout_font);
                writer.write_u8(0);
            }
        }
    }
}

/// A block of 256 object index entries to write (`OcadIndexBlock`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadIndexBlock {
    /// `NextBlock`.
    pub next_block: i32,
    /// `IndexArr`, 256 entries.
    pub index_arr: Vec<OcadIndex>,
}

impl Default for OcadIndexBlock {
    /// An empty block (`new OcadIndexBlock()`).
    fn default() -> Self {
        OcadIndexBlock { next_block: 0, index_arr: vec![OcadIndex::default(); 256] }
    }
}

impl OcadIndexBlock {
    /// Writes the block (`Write`).
    pub fn write(&self, writer: &mut OcadWriter, version: i32) {
        writer.write_i32(self.next_block);
        for i in &self.index_arr {
            i.write(writer, version);
        }
    }
}

/// The object index of a file, from the chain of index blocks (`OcadIndexBlocks`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadIndexBlocks {
    /// `indexes`: the entries whose symbol is not 0.
    pub indexes: Vec<OcadIndex>,
}

impl OcadIndexBlocks {
    /// Reads the chain of blocks that starts at `first_block`; stops at a position that is not inside the
    /// file or at a block already read (`Read`).
    pub fn read(reader: &mut FastBinaryReader, first_block: i32, version: i32) -> OcadResult<OcadIndexBlocks> {
        let file_length = reader.seek_end() as i64;
        let mut indexes = Vec::new();
        let mut visited: HashSet<i32> = HashSet::new();
        let mut next_block = first_block;
        let mut object_index = 1; // object indexes start at 1!
        while next_block > 0 && i64::from(next_block) < file_length {
            if !visited.insert(next_block) {
                break;
            }
            reader.seek(i64::from(next_block))?;
            next_block = reader.read_int32()?;
            for _ in 0..256 {
                let index = OcadIndex::read(reader, version, object_index)?;
                if index.sym != 0 {
                    indexes.push(index);
                }
                object_index += 1;
            }
        }
        Ok(OcadIndexBlocks { indexes })
    }
}

/// An object of the map (`OcadObject`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcadObject {
    /// `Sym`.
    pub sym: i32,
    /// `Otp`, the object type.
    pub otp: u8,
    /// `Unicode`.
    pub unicode: u8,
    /// `nItem`, the number of coordinates.
    pub n_item: i32,
    /// `nText`, the size of the text in units of 8 bytes.
    pub n_text: i16,
    /// `Ang`.
    pub ang: i16,
    /// `Col`.
    pub col: u32,
    /// `LineWidth`.
    pub line_width: i16,
    /// `DiamFlags`.
    pub diam_flags: i16,
    /// `ServerObjectId`.
    pub server_object_id: i32,
    /// `Height`.
    pub height: i32,
    /// `CreationDate`.
    pub creation_date: f64,
    /// `MultirepresentionId`.
    pub multirepresention_id: i32,
    /// `ModificationDate`.
    pub modification_date: f64,
    /// `nObjectString`.
    pub n_object_string: i16,
    /// `nDatabaseString`.
    pub n_database_string: i16,
    /// `ObjectStringType`.
    pub object_string_type: u8,
    /// `coords`.
    pub coords: Vec<OcadCoord>,
    /// `text`.
    pub text: Option<String>,
    /// `objectString`.
    pub object_string: Option<String>,
    /// `databaseString`.
    pub database_string: Option<String>,
}

impl OcadObject {
    /// Reads an object at the current position for the given version (`Read`).
    pub fn read(reader: &mut FastBinaryReader, version: i32) -> OcadResult<OcadObject> {
        let mut o = OcadObject::default();
        if version <= 8 {
            o.sym = i32::from(reader.read_int16()?);
            o.otp = reader.read_byte()?;
            o.unicode = reader.read_byte()?;
            o.n_item = i32::from(reader.read_int16()?);
            o.n_text = reader.read_int16()?;
            o.ang = reader.read_int16()?;
            reader.read_int16()?;
            reader.read_int32()?;
            reader.read_delphi_string(15)?;
            o.coords = OcadCoord::read_coords(reader, o.n_item)?;
        } else if version <= 11 {
            o.unicode = 1;
            o.sym = reader.read_int32()?;
            o.otp = reader.read_byte()?;
            reader.read_byte()?; // Res0
            o.ang = reader.read_int16()?;
            o.n_item = reader.read_int32()?;
            o.n_text = reader.read_int16()?;
            reader.read_int16()?;
            o.col = reader.read_uint32()?;
            o.line_width = reader.read_int16()?;
            o.diam_flags = reader.read_int16()?;
            if version >= 10 {
                o.server_object_id = reader.read_int32()?;
                o.height = reader.read_int32()?;
                o.creation_date = reader.read_double()?;
            } else {
                reader.read_int64()?;
                reader.read_int64()?;
            }
            o.coords = OcadCoord::read_coords(reader, o.n_item)?;
        } else {
            o.unicode = 1;
            o.sym = reader.read_int32()?;
            o.otp = reader.read_byte()?;
            reader.read_byte()?; // Res0
            o.ang = reader.read_int16()?;
            o.col = reader.read_uint32()?;
            o.line_width = reader.read_int16()?;
            o.diam_flags = reader.read_int16()?;
            o.server_object_id = reader.read_int32()?;
            o.height = reader.read_int32()?;
            o.creation_date = reader.read_double()?;
            o.multirepresention_id = reader.read_int32()?;
            o.modification_date = reader.read_double()?;
            o.n_item = reader.read_int32()?;
            o.n_text = reader.read_int16()?;
            o.n_object_string = reader.read_int16()?;
            o.n_database_string = reader.read_int16()?;
            o.object_string_type = reader.read_byte()?;
            reader.read_byte()?;
            o.coords = OcadCoord::read_coords(reader, o.n_item)?;
        }
        o.text = OcadObject::read_text(reader, i32::from(o.n_text), version > 8 || o.unicode != 0)?;
        if version >= 12 {
            o.object_string = OcadObject::read_text(reader, i32::from(o.n_object_string), true)?;
            o.database_string = OcadObject::read_text(reader, i32::from(o.n_database_string), true)?;
        }
        Ok(o)
    }

    /// Reads a text of `n_coord` units of 8 bytes, up to the first 0; `None` when `n_coord` is not positive
    /// (`ReadText`).
    fn read_text(reader: &mut FastBinaryReader, n_coord: i32, unicode: bool) -> OcadResult<Option<String>> {
        if n_coord <= 0 {
            return Ok(None);
        }
        if unicode {
            let mut units: Vec<u16> = Vec::new();
            let mut end_found = false;
            for _ in 0..(n_coord * 4) {
                let u = reader.read_uint16()?;
                if u == 0 {
                    end_found = true;
                }
                if !end_found {
                    units.push(u);
                }
            }
            Ok(Some(String::from_utf16_lossy(&units)))
        } else {
            let chars = reader.read_chars(n_coord * 8)?;
            let len = chars.iter().position(|&c| c == '\0').unwrap_or(chars.len());
            Ok(Some(chars[..len].iter().collect()))
        }
    }

    /// Writes the object for the given version (`Write`).
    pub fn write(&self, writer: &mut OcadWriter, version: i32) {
        if version <= 8 {
            writer.write_i16(self.sym as i16);
            writer.write_u8(self.otp);
            writer.write_u8(self.unicode);
            writer.write_i16(self.n_item as i16);
            writer.write_i16(self.n_text);
            writer.write_i16(self.ang);
            writer.write_i16(0);
            writer.write_i32(if version >= 8 { 0 } else { 1 });
            writer.write_delphi_string(Some(""), 15);
        } else if version <= 11 {
            writer.write_i32(self.sym);
            writer.write_u8(self.otp);
            writer.write_u8(0);
            writer.write_i16(self.ang);
            writer.write_i32(self.n_item);
            writer.write_i16(self.n_text);
            writer.write_i16(0);
            writer.write_u32(self.col);
            writer.write_i16(self.line_width);
            writer.write_i16(self.diam_flags);
            if version >= 10 {
                writer.write_i32(self.server_object_id);
                writer.write_i32(self.height);
                writer.write_f64(self.creation_date);
            } else {
                writer.write_i64(0);
                writer.write_i64(0);
            }
        } else {
            writer.write_i32(self.sym);
            writer.write_u8(self.otp);
            writer.write_u8(0);
            writer.write_i16(self.ang);
            writer.write_u32(self.col);
            writer.write_i16(self.line_width);
            writer.write_i16(self.diam_flags);
            writer.write_i32(self.server_object_id);
            writer.write_i32(self.height);
            writer.write_f64(self.creation_date);
            writer.write_i32(self.multirepresention_id);
            writer.write_f64(self.modification_date);
            writer.write_i32(self.n_item);
            writer.write_i16(self.n_text);
            writer.write_i16(self.n_object_string);
            writer.write_i16(self.n_database_string);
            writer.write_u8(self.object_string_type);
            writer.write_u8(0);
        }
        OcadCoord::write_coords(writer, &self.coords);
        OcadObject::write_text(writer, i32::from(self.n_text), self.text.as_deref(), version > 8 || self.unicode != 0);
        if version >= 12 {
            OcadObject::write_text(writer, i32::from(self.n_object_string), self.object_string.as_deref(), true);
            OcadObject::write_text(writer, i32::from(self.n_database_string), self.database_string.as_deref(), true);
        }
    }

    /// Writes a text in a field of `n_coords` units of 8 bytes: UTF-16 units padded with zeros, or characters
    /// of the code page padded with zeros; nothing when `n_coords` is not positive (`WriteText`). A missing
    /// text is written as zeros (C# would raise a null reference exception for a Unicode text).
    fn write_text(writer: &mut OcadWriter, n_coords: i32, text: Option<&str>, unicode: bool) {
        if n_coords <= 0 {
            return;
        }
        if unicode {
            let units: Vec<u16> = text.map(|t| t.encode_utf16().collect()).unwrap_or_default();
            for &u in &units {
                writer.write_u16(u);
            }
            for _ in units.len()..(n_coords as usize * 4) {
                writer.write_u16(0);
            }
        } else {
            let mut chars: Vec<char> = vec!['\0'; n_coords as usize * 8];
            if let Some(t) = text {
                for (slot, c) in chars.iter_mut().zip(t.chars()) {
                    *slot = c;
                }
            }
            writer.write_chars(&chars);
        }
    }
}

/// An entry of the string index (`OcadStIndex`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OcadStIndex {
    /// `Pos`.
    pub pos: i32,
    /// `Len`.
    pub len: i32,
    /// `StType`.
    pub st_type: i32,
    /// `ObjIndex`.
    pub obj_index: i32,
}

impl OcadStIndex {
    /// Reads an entry (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<OcadStIndex> {
        Ok(OcadStIndex {
            pos: reader.read_int32()?,
            len: reader.read_int32()?,
            st_type: reader.read_int32()?,
            obj_index: reader.read_int32()?,
        })
    }

    /// Writes an entry (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i32(self.pos);
        writer.write_i32(self.len);
        writer.write_i32(self.st_type);
        writer.write_i32(self.obj_index);
    }
}

/// A block of 256 string index entries to write (`OcadStIndexBlock`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadStIndexBlock {
    /// `NextBlock`.
    pub next_block: i32,
    /// `Table`, 256 entries.
    pub table: Vec<OcadStIndex>,
}

impl Default for OcadStIndexBlock {
    /// An empty block (`new OcadStIndexBlock()`).
    fn default() -> Self {
        OcadStIndexBlock { next_block: 0, table: vec![OcadStIndex::default(); 256] }
    }
}

impl OcadStIndexBlock {
    /// Writes the block (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i32(self.next_block);
        for s in &self.table {
            s.write(writer);
        }
    }
}

/// The string index of a file, from the chain of string index blocks (`OcadStIndexBlocks`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadStIndexBlocks {
    /// `indexes`: the entries whose type is not 0.
    pub indexes: Vec<OcadStIndex>,
}

impl OcadStIndexBlocks {
    /// Reads the chain of blocks that starts at `first_block` (`Read`).
    pub fn read(reader: &mut FastBinaryReader, first_block: i32) -> OcadResult<OcadStIndexBlocks> {
        let mut indexes = Vec::new();
        let mut visited: HashSet<i32> = HashSet::new();
        let mut next_block = first_block;
        while next_block != 0 {
            if !visited.insert(next_block) {
                break;
            }
            reader.seek(i64::from(next_block))?;
            next_block = reader.read_int32()?;
            for _ in 0..256 {
                let st = OcadStIndex::read(reader)?;
                if st.st_type != 0 {
                    indexes.push(st);
                }
            }
        }
        Ok(OcadStIndexBlocks { indexes })
    }
}
