//! The symbol records of the OCAD file format (`OcadSymbol` and its subclasses, `OcadSymbolElt`, from
//! `OcadFileFormat.cs`). The C# class hierarchy is a struct with the common fields ([`OcadSymbol`]) and an
//! enum of the kinds ([`OcadSymbolKind`]).

use super::binary::{FastBinaryReader, OcadFileFormatException, OcadResult, OcadWriter};
use super::format::OcadCoord;

/// An element of a symbol: a line, an area, a circle or a dot of the symbol definition (`OcadSymbolElt`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadSymbolElt {
    /// `stType`.
    pub st_type: i16,
    /// `stFlags`.
    pub st_flags: u16,
    /// `stColor`.
    pub st_color: i16,
    /// `stLineWidth`.
    pub st_line_width: i16,
    /// `stDiameter`.
    pub st_diameter: i16,
    /// `stnPoly`, the number of coordinates.
    pub st_n_poly: i16,
    /// `stRes1`.
    pub st_res1: i16,
    /// `stRes2`.
    pub st_res2: i16,
    /// `stCoords`.
    pub st_coords: Vec<OcadCoord>,
}

impl OcadSymbolElt {
    /// Reads one element; returns it and its size in units of 8 bytes (`Read`).
    pub fn read(reader: &mut FastBinaryReader) -> OcadResult<(OcadSymbolElt, i32)> {
        let mut e = OcadSymbolElt {
            st_type: reader.read_int16()?,
            st_flags: reader.read_uint16()?,
            st_color: reader.read_int16()?,
            st_line_width: reader.read_int16()?,
            st_diameter: reader.read_int16()?,
            st_n_poly: reader.read_int16()?,
            st_res1: reader.read_int16()?,
            st_res2: reader.read_int16()?,
            st_coords: Vec::new(),
        };
        e.st_coords = OcadCoord::read_coords(reader, i32::from(e.st_n_poly))?;
        let size = 2 + i32::from(e.st_n_poly);
        Ok((e, size))
    }

    /// Reads the elements that fill `data_size` units of 8 bytes; an inconsistent size is an error
    /// (`ReadElements`).
    pub fn read_elements(reader: &mut FastBinaryReader, data_size: i32) -> OcadResult<Vec<OcadSymbolElt>> {
        let mut data_size = i64::from(data_size);
        let mut list = Vec::new();
        while data_size > 0 && reader.remaining() as i64 >= data_size {
            let (elt, size) = OcadSymbolElt::read(reader)?;
            data_size -= i64::from(size);
            list.push(elt);
        }
        if data_size != 0 {
            return Err(OcadFileFormatException::corrupt());
        }
        Ok(list)
    }

    /// Writes the element (`Write`).
    pub fn write(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.st_type);
        writer.write_u16(self.st_flags);
        writer.write_i16(self.st_color);
        writer.write_i16(self.st_line_width);
        writer.write_i16(self.st_diameter);
        writer.write_i16(self.st_n_poly);
        writer.write_i16(self.st_res1);
        writer.write_i16(self.st_res2);
        OcadCoord::write_coords(writer, &self.st_coords);
    }

    /// Writes elements (`WriteElements`).
    pub fn write_elements(writer: &mut OcadWriter, elts: &[OcadSymbolElt]) {
        for e in elts {
            e.write(writer);
        }
    }
}

/// The kind-specific part of a symbol.
#[derive(Debug, Clone, PartialEq)]
pub enum OcadSymbolKind {
    /// A point symbol (`OcadPointSymbol`).
    Point(OcadPointSymbol),
    /// A line symbol (`OcadLineSymbol`).
    Line(Box<OcadLineSymbol>),
    /// A line text symbol (`OcadLineTextSymbol`).
    LineText(OcadLineTextSymbol),
    /// An area symbol (`OcadAreaSymbol`).
    Area(OcadAreaSymbol),
    /// A text symbol (`OcadTextSymbol`).
    Text(Box<OcadTextSymbol>),
    /// A rectangle symbol (`OcadRectSymbol`).
    Rect(OcadRectSymbol),
}

/// A symbol of the map: the common fields of `OcadSymbol` and the part of its subclass.
#[derive(Debug, Clone, PartialEq)]
pub struct OcadSymbol {
    /// `Size`, the size of the record in bytes.
    pub size: i32,
    /// `Sym`, with a different meaning in version 8 and below and in version 9 and above.
    pub sym: i32,
    /// `Otp`, the object type of the symbol.
    pub otp: i16,
    /// `SymTp`.
    pub sym_tp: u8,
    /// `Flags`.
    pub flags: u8,
    /// `Extent`.
    pub extent: i32,
    /// `Selected`.
    pub selected: bool,
    /// `Status`.
    pub status: u8,
    /// `Tool`.
    pub tool: i16,
    /// `FrWidth`.
    pub fr_width: i16,
    /// `CsMode`.
    pub cs_mode: u8,
    /// `CsObjType`.
    pub cs_obj_type: u8,
    /// `CsCdFlags`.
    pub cs_cd_flags: u8,
    /// `FilePos`, the position of the record in the file.
    pub file_pos: i32,
    /// `Group`.
    pub group: i16,
    /// `ColorSet`, 32 bytes, version 8 and below.
    pub color_set: Vec<u8>,
    /// `nColors`, version 9 and above.
    pub n_colors: i16,
    /// `ColorsUsed`, `n_colors` entries, version 9 and above.
    pub colors_used: Vec<i16>,
    /// `Description`.
    pub description: Option<String>,
    /// `IconBits`.
    pub icon_bits: Vec<u8>,
    /// `SymbolTreeGroup`, with the trailing zeros removed; `None` when empty.
    pub symbol_tree_group: Option<Vec<u16>>,
    /// The part of the subclass.
    pub kind: OcadSymbolKind,
}

impl OcadSymbol {
    /// Reads a symbol at the current position for the given version; `None` when the object type is unknown
    /// (`Read`).
    pub fn read(reader: &mut FastBinaryReader, version: i32) -> OcadResult<Option<OcadSymbol>> {
        let size;
        let sym;
        let otp: i16;
        let mut sym_tp = 0u8;
        if version <= 8 {
            size = i32::from(reader.read_int16()?);
            sym = i32::from(reader.read_int16()?);
            otp = reader.read_int16()?;
            sym_tp = reader.read_byte()?;
        } else {
            size = reader.read_int32()?;
            sym = reader.read_int32()?;
            otp = i16::from(reader.read_byte()?);
        }
        let flags = reader.read_byte()?;
        let kind = match (otp, sym_tp) {
            (1, _) => OcadSymbolKind::Point(OcadPointSymbol::default()),
            (2, 0) => OcadSymbolKind::Line(Box::default()),
            (2, 1) => OcadSymbolKind::LineText(OcadLineTextSymbol::default()),
            (3, _) => OcadSymbolKind::Area(OcadAreaSymbol::default()),
            (4, _) => OcadSymbolKind::Text(Box::default()),
            (5 | 7, _) => OcadSymbolKind::Rect(OcadRectSymbol::default()),
            (6, _) => OcadSymbolKind::LineText(OcadLineTextSymbol::default()),
            _ => return Ok(None),
        };
        let mut s = OcadSymbol {
            size,
            sym,
            otp,
            sym_tp,
            flags,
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
        if version <= 8 {
            s.extent = i32::from(reader.read_int16()?);
        }
        s.selected = reader.read_byte()? != 0;
        s.status = reader.read_byte()?;
        if version <= 8 {
            s.tool = reader.read_int16()?;
            s.fr_width = reader.read_int16()?;
        } else {
            s.tool = i16::from(reader.read_byte()?);
            s.cs_mode = reader.read_byte()?;
            s.cs_obj_type = reader.read_byte()?;
            s.cs_cd_flags = reader.read_byte()?;
            s.extent = reader.read_int32()?;
        }
        s.file_pos = reader.read_int32()?;
        if version <= 8 {
            s.color_set = reader.read_byte_array(32)?;
        } else {
            s.group = reader.read_int16()?;
            s.n_colors = reader.read_int16()?;
            let n = usize::try_from(s.n_colors).map_err(|_| OcadFileFormatException::corrupt())?;
            s.colors_used = vec![0; n];
            for i in 0..14 {
                let color_id = reader.read_int16()?;
                if i < n {
                    s.colors_used[i] = color_id;
                }
            }
        }
        s.description =
            Some(if version <= 10 { reader.read_delphi_string(31)? } else { reader.read_unicode_fixed_string(64)? });
        s.icon_bits = reader.read_byte_array(if version <= 8 { 264 } else { 484 })?;
        if version >= 11 {
            let mut groups = Vec::with_capacity(64);
            for _ in 0..64 {
                groups.push(reader.read_uint16()?);
            }
            while groups.last() == Some(&0) {
                groups.pop();
            }
            s.symbol_tree_group = if groups.is_empty() { None } else { Some(groups) };
        }
        match &mut s.kind {
            OcadSymbolKind::Point(k) => k.read_extra(reader)?,
            OcadSymbolKind::Line(k) => k.read_extra(reader, version)?,
            OcadSymbolKind::LineText(k) => k.read_extra(reader)?,
            OcadSymbolKind::Area(k) => k.read_extra(reader, version)?,
            OcadSymbolKind::Text(k) => k.read_extra(reader, version)?,
            OcadSymbolKind::Rect(k) => k.read_extra(reader)?,
        }
        Ok(Some(s))
    }

    /// Writes the common fields (`OcadSymbol.Write`); sets `file_pos` to the position of the record.
    fn write_base(&mut self, writer: &mut OcadWriter, version: i32) {
        self.file_pos = writer.position() as i32;
        if version <= 8 {
            writer.write_i16(self.size as i16);
            writer.write_i16(self.sym as i16);
            writer.write_i16(self.otp);
            writer.write_u8(self.sym_tp);
            writer.write_u8(self.flags);
            writer.write_i16(self.extent as i16);
        } else {
            writer.write_i32(self.size);
            writer.write_i32(self.sym);
            writer.write_u8(self.otp as u8);
            writer.write_u8(self.flags);
        }
        writer.write_u8(u8::from(self.selected));
        writer.write_u8(self.status);
        if version <= 8 {
            writer.write_i16(self.tool);
            writer.write_i16(self.fr_width);
        } else {
            writer.write_u8(self.tool as u8);
            writer.write_u8(self.cs_mode);
            writer.write_u8(self.cs_obj_type);
            writer.write_u8(self.cs_cd_flags);
            writer.write_i32(self.extent);
        }
        writer.write_i32(self.file_pos);
        if version <= 8 {
            writer.write_bytes(&self.color_set);
        } else {
            writer.write_i16(self.group);
            writer.write_i16(self.n_colors);
            for i in 0..14 {
                let used = if (i as i64) < i64::from(self.n_colors) {
                    self.colors_used.get(i).copied().unwrap_or(0)
                } else {
                    0
                };
                writer.write_i16(used);
            }
        }
        if version <= 10 {
            writer.write_delphi_string(self.description.as_deref(), 31);
        } else {
            writer.write_unicode_fixed_string(self.description.as_deref(), 64);
        }
        writer.write_bytes(&self.icon_bits);
        if version >= 11 {
            for i in 0..64 {
                let g = self.symbol_tree_group.as_ref().and_then(|v| v.get(i)).copied().unwrap_or(0);
                writer.write_u16(g);
            }
        }
    }

    /// Updates the first two bytes of the size field with the length written so far (`UpdateSize`).
    fn update_size(&self, writer: &mut OcadWriter) {
        let current = writer.position();
        let start = self.file_pos as usize;
        writer.seek(start);
        writer.write_u16(current.wrapping_sub(start) as u16);
        writer.seek(current);
    }

    /// Writes the symbol for the given version (`Write`); sets `file_pos`. The size field is updated after
    /// writing, except for a rectangle symbol, as in C#.
    pub fn write(&mut self, writer: &mut OcadWriter, version: i32) {
        self.write_base(writer, version);
        let mut kind = std::mem::replace(&mut self.kind, OcadSymbolKind::Point(OcadPointSymbol::default()));
        match &mut kind {
            OcadSymbolKind::Point(k) => k.write_extra(writer),
            OcadSymbolKind::Line(k) => k.write_extra(writer, version),
            OcadSymbolKind::LineText(k) => k.write_extra(writer),
            OcadSymbolKind::Area(k) => k.write_extra(writer, version),
            OcadSymbolKind::Text(k) => k.write_extra(writer, version),
            OcadSymbolKind::Rect(k) => k.write_extra(writer),
        }
        let is_rect = matches!(kind, OcadSymbolKind::Rect(_));
        self.kind = kind;
        if !is_rect {
            self.update_size(writer);
        }
    }
}

/// The part of a point symbol (`OcadPointSymbol`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadPointSymbol {
    /// `DataSize`, in units of 8 bytes.
    pub data_size: i16,
    /// `Reserved`.
    pub reserved: i16,
    /// `symbolElts`.
    pub symbol_elts: Vec<OcadSymbolElt>,
}

impl OcadPointSymbol {
    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader) -> OcadResult<()> {
        self.data_size = reader.read_int16()?;
        self.reserved = reader.read_int16()?;
        self.symbol_elts = OcadSymbolElt::read_elements(reader, i32::from(self.data_size))?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.data_size);
        writer.write_i16(self.reserved);
        OcadSymbolElt::write_elements(writer, &self.symbol_elts);
    }
}

/// The part of a line symbol (`OcadLineSymbol`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadLineSymbol {
    /// `LineColor`.
    pub line_color: i16,
    /// `LineWidth`.
    pub line_width: i16,
    /// `LineEnds`.
    pub line_ends: u16,
    /// `DistFromStart`.
    pub dist_from_start: i16,
    /// `DistToEnd`.
    pub dist_to_end: i16,
    /// `MainLength`.
    pub main_length: i16,
    /// `EndLength`.
    pub end_length: i16,
    /// `MainGap`.
    pub main_gap: i16,
    /// `SecGap`.
    pub sec_gap: i16,
    /// `EndGap`.
    pub end_gap: i16,
    /// `MinSym`.
    pub min_sym: i16,
    /// `nPrimSym`.
    pub n_prim_sym: i16,
    /// `PrimSymDist`.
    pub prim_sym_dist: i16,
    /// `DblMode`.
    pub dbl_mode: u16,
    /// `DblFlags`.
    pub dbl_flags: u16,
    /// `DblFillColor`.
    pub dbl_fill_color: i16,
    /// `DblLeftColor`.
    pub dbl_left_color: i16,
    /// `DblRightColor`.
    pub dbl_right_color: i16,
    /// `DblWidth`.
    pub dbl_width: i16,
    /// `DblLeftWidth`.
    pub dbl_left_width: i16,
    /// `DblRightWidth`.
    pub dbl_right_width: i16,
    /// `DblLength`.
    pub dbl_length: i16,
    /// `DblGap`.
    pub dbl_gap: i16,
    /// `DblRes`, three values.
    pub dbl_res: [i16; 3],
    /// `DecMode`.
    pub dec_mode: u16,
    /// `DecLast`.
    pub dec_last: i16,
    /// `DecRes`, version 11 and below.
    pub dec_res: i16,
    /// `DecSymbolSize`.
    pub dec_symbol_size: i16,
    /// `DecSymbolDistance`: true when read from version 11 and below.
    pub dec_symbol_distance: bool,
    /// `DecSymbolWidth`.
    pub dec_symbol_width: bool,
    /// `FrColor`.
    pub fr_color: i16,
    /// `FrWidth` of the line symbol (hides the common one in C#).
    pub fr_width: i16,
    /// `FrStyle`.
    pub fr_style: i16,
    /// `PrimDSize`.
    pub prim_d_size: i16,
    /// `SecDSize`.
    pub sec_d_size: i16,
    /// `CornerDSize`.
    pub corner_d_size: i16,
    /// `StartDSize`.
    pub start_d_size: i16,
    /// `EndDSize`.
    pub end_d_size: i16,
    /// `UseSymbolFlags`.
    pub use_symbol_flags: u8,
    /// `Reserved`.
    pub reserved: u8,
    /// `PrimDElts`.
    pub prim_d_elts: Vec<OcadSymbolElt>,
    /// `SecDElts`.
    pub sec_d_elts: Vec<OcadSymbolElt>,
    /// `CornerDElts`.
    pub corner_d_elts: Vec<OcadSymbolElt>,
    /// `StartDElts`.
    pub start_d_elts: Vec<OcadSymbolElt>,
    /// `EndDElts`.
    pub end_d_elts: Vec<OcadSymbolElt>,
}

impl OcadLineSymbol {
    /// Flag of `UseSymbolFlags`: end symbol (`SymbolFlagEnd`).
    pub const SYMBOL_FLAG_END: i32 = 1;
    /// Flag of `UseSymbolFlags`: start symbol (`SymbolFlagStart`).
    pub const SYMBOL_FLAG_START: i32 = 2;
    /// Flag of `UseSymbolFlags`: corner symbol (`SymbolFlagCorner`).
    pub const SYMBOL_FLAG_CORNER: i32 = 4;
    /// Flag of `UseSymbolFlags`: secondary symbol (`SymbolFlagSec`).
    pub const SYMBOL_FLAG_SEC: i32 = 8;

    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader, version: i32) -> OcadResult<()> {
        self.line_color = reader.read_int16()?;
        self.line_width = reader.read_int16()?;
        self.line_ends = reader.read_uint16()?;
        self.dist_from_start = reader.read_int16()?;
        self.dist_to_end = reader.read_int16()?;
        self.main_length = reader.read_int16()?;
        self.end_length = reader.read_int16()?;
        self.main_gap = reader.read_int16()?;
        self.sec_gap = reader.read_int16()?;
        self.end_gap = reader.read_int16()?;
        self.min_sym = reader.read_int16()?;
        self.n_prim_sym = reader.read_int16()?;
        self.prim_sym_dist = reader.read_int16()?;
        self.dbl_mode = reader.read_uint16()?;
        self.dbl_flags = reader.read_uint16()?;
        self.dbl_fill_color = reader.read_int16()?;
        self.dbl_left_color = reader.read_int16()?;
        self.dbl_right_color = reader.read_int16()?;
        self.dbl_width = reader.read_int16()?;
        self.dbl_left_width = reader.read_int16()?;
        self.dbl_right_width = reader.read_int16()?;
        self.dbl_length = reader.read_int16()?;
        self.dbl_gap = reader.read_int16()?;
        for i in 0..3 {
            self.dbl_res[i] = reader.read_int16()?;
        }
        self.dec_mode = reader.read_uint16()?;
        self.dec_last = reader.read_int16()?;
        if version >= 12 {
            self.dec_symbol_distance = reader.read_byte()? != 0;
            self.dec_symbol_width = reader.read_byte()? != 0;
        } else {
            self.dec_res = reader.read_int16()?;
            self.dec_symbol_width = false;
            self.dec_symbol_distance = true;
        }
        self.fr_color = reader.read_int16()?;
        self.fr_width = reader.read_int16()?;
        self.fr_style = reader.read_int16()?;
        self.prim_d_size = reader.read_int16()?;
        self.sec_d_size = reader.read_int16()?;
        self.corner_d_size = reader.read_int16()?;
        self.start_d_size = reader.read_int16()?;
        self.end_d_size = reader.read_int16()?;
        self.use_symbol_flags = reader.read_byte()?;
        self.reserved = reader.read_byte()?;
        self.prim_d_elts = OcadSymbolElt::read_elements(reader, i32::from(self.prim_d_size))?;
        self.sec_d_elts = OcadSymbolElt::read_elements(reader, i32::from(self.sec_d_size))?;
        self.corner_d_elts = OcadSymbolElt::read_elements(reader, i32::from(self.corner_d_size))?;
        self.start_d_elts = OcadSymbolElt::read_elements(reader, i32::from(self.start_d_size))?;
        self.end_d_elts = OcadSymbolElt::read_elements(reader, i32::from(self.end_d_size))?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter, version: i32) {
        writer.write_i16(self.line_color);
        writer.write_i16(self.line_width);
        writer.write_u16(self.line_ends);
        writer.write_i16(self.dist_from_start);
        writer.write_i16(self.dist_to_end);
        writer.write_i16(self.main_length);
        writer.write_i16(self.end_length);
        writer.write_i16(self.main_gap);
        writer.write_i16(self.sec_gap);
        writer.write_i16(self.end_gap);
        writer.write_i16(self.min_sym);
        writer.write_i16(self.n_prim_sym);
        writer.write_i16(self.prim_sym_dist);
        writer.write_u16(self.dbl_mode);
        writer.write_u16(self.dbl_flags);
        writer.write_i16(self.dbl_fill_color);
        writer.write_i16(self.dbl_left_color);
        writer.write_i16(self.dbl_right_color);
        writer.write_i16(self.dbl_width);
        writer.write_i16(self.dbl_left_width);
        writer.write_i16(self.dbl_right_width);
        writer.write_i16(self.dbl_length);
        writer.write_i16(self.dbl_gap);
        for s in self.dbl_res {
            writer.write_i16(s);
        }
        writer.write_u16(self.dec_mode);
        writer.write_i16(self.dec_last);
        if version >= 12 {
            writer.write_u8(u8::from(self.dec_symbol_distance));
            writer.write_u8(u8::from(self.dec_symbol_width));
        } else {
            writer.write_i16(0);
        }
        writer.write_i16(self.fr_color);
        writer.write_i16(self.fr_width);
        writer.write_i16(self.fr_style);
        writer.write_i16(self.prim_d_size);
        writer.write_i16(self.sec_d_size);
        writer.write_i16(self.corner_d_size);
        writer.write_i16(self.start_d_size);
        writer.write_i16(self.end_d_size);
        writer.write_u8(self.use_symbol_flags);
        writer.write_u8(self.reserved);
        OcadSymbolElt::write_elements(writer, &self.prim_d_elts);
        OcadSymbolElt::write_elements(writer, &self.sec_d_elts);
        OcadSymbolElt::write_elements(writer, &self.corner_d_elts);
        OcadSymbolElt::write_elements(writer, &self.start_d_elts);
        OcadSymbolElt::write_elements(writer, &self.end_d_elts);
    }
}

/// The part of a line text symbol (`OcadLineTextSymbol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadLineTextSymbol {
    /// `FontName`.
    pub font_name: Option<String>,
    /// `FontColor`.
    pub font_color: i16,
    /// `FontSize`.
    pub font_size: i16,
    /// `Weight`, 400 by default.
    pub weight: i16,
    /// `Italic`.
    pub italic: bool,
    /// `CharSet`.
    pub char_set: u8,
    /// `CharSpace`.
    pub char_space: i16,
    /// `WordSpace`.
    pub word_space: i16,
    /// `Alignment`.
    pub alignment: i16,
    /// `FrMode`.
    pub fr_mode: u8,
    /// `FrFlags`.
    pub fr_flags: u8,
    /// `FrName`.
    pub fr_name: Option<String>,
    /// `FrColor`.
    pub fr_color: i16,
    /// `FrSize`.
    pub fr_size: i16,
    /// `FrWeight`, 400 by default.
    pub fr_weight: i16,
    /// `FrItalic`.
    pub fr_italic: bool,
    /// `FrOfX`.
    pub fr_of_x: i16,
    /// `FrOfY`.
    pub fr_of_y: i16,
}

impl Default for OcadLineTextSymbol {
    /// The field values of a new C# object (weights 400).
    fn default() -> Self {
        OcadLineTextSymbol {
            font_name: None,
            font_color: 0,
            font_size: 0,
            weight: 400,
            italic: false,
            char_set: 0,
            char_space: 0,
            word_space: 0,
            alignment: 0,
            fr_mode: 0,
            fr_flags: 0,
            fr_name: None,
            fr_color: 0,
            fr_size: 0,
            fr_weight: 400,
            fr_italic: false,
            fr_of_x: 0,
            fr_of_y: 0,
        }
    }
}

impl OcadLineTextSymbol {
    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader) -> OcadResult<()> {
        self.font_name = Some(reader.read_delphi_string(31)?);
        self.font_color = reader.read_int16()?;
        self.font_size = reader.read_int16()?;
        self.weight = reader.read_int16()?;
        self.italic = reader.read_byte()? != 0;
        self.char_set = reader.read_byte()?;
        self.char_space = reader.read_int16()?;
        self.word_space = reader.read_int16()?;
        self.alignment = reader.read_int16()?;
        self.fr_mode = reader.read_byte()?;
        self.fr_flags = reader.read_byte()?;
        self.fr_name = Some(reader.read_delphi_string(31)?);
        self.fr_color = reader.read_int16()?;
        self.fr_size = reader.read_int16()?;
        self.fr_weight = reader.read_int16()?;
        self.fr_italic = reader.read_uint16()? != 0;
        self.fr_of_x = reader.read_int16()?;
        self.fr_of_y = reader.read_int16()?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter) {
        writer.write_delphi_string(self.font_name.as_deref(), 31);
        writer.write_i16(self.font_color);
        writer.write_i16(self.font_size);
        writer.write_i16(self.weight);
        writer.write_u8(u8::from(self.italic));
        writer.write_u8(self.char_set);
        writer.write_i16(self.char_space);
        writer.write_i16(self.word_space);
        writer.write_i16(self.alignment);
        writer.write_u8(self.fr_mode);
        writer.write_u8(self.fr_flags);
        writer.write_delphi_string(self.fr_name.as_deref(), 31);
        writer.write_i16(self.fr_color);
        writer.write_i16(self.fr_size);
        writer.write_i16(self.fr_weight);
        writer.write_u16(u16::from(self.fr_italic));
        writer.write_i16(self.fr_of_x);
        writer.write_i16(self.fr_of_y);
    }
}

/// The part of an area symbol (`OcadAreaSymbol`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadAreaSymbol {
    /// `BorderSym`.
    pub border_sym: i32,
    /// `AreaFlags`.
    pub area_flags: u16,
    /// `FillOn`.
    pub fill_on: bool,
    /// `BorderOn`.
    pub border_on: bool,
    /// `FillColor`.
    pub fill_color: i16,
    /// `HatchMode`.
    pub hatch_mode: i16,
    /// `HatchColor`.
    pub hatch_color: i16,
    /// `HatchLineWidth`.
    pub hatch_line_width: i16,
    /// `HatchDist`.
    pub hatch_dist: i16,
    /// `HatchAngle1`.
    pub hatch_angle1: i16,
    /// `HatchAngle2`.
    pub hatch_angle2: i16,
    /// `HatchRes`.
    pub hatch_res: i16,
    /// `StructMode`.
    pub struct_mode: u8,
    /// `StructDraw`.
    pub struct_draw: u8,
    /// `StructWidth`.
    pub struct_width: i16,
    /// `StructHeight`.
    pub struct_height: i16,
    /// `StructAngle`.
    pub struct_angle: i16,
    /// `StructIrregularVarX`.
    pub struct_irregular_var_x: u8,
    /// `StructIrregularVarY`.
    pub struct_irregular_var_y: u8,
    /// `StructIrregularMinDist`.
    pub struct_irregular_min_dist: i16,
    /// `StructRes`.
    pub struct_res: i16,
    /// `DataSize`.
    pub data_size: i16,
    /// `StructElts`.
    pub struct_elts: Vec<OcadSymbolElt>,
}

impl OcadAreaSymbol {
    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader, version: i32) -> OcadResult<()> {
        if version <= 8 {
            self.area_flags = reader.read_uint16()?;
            self.fill_on = reader.read_uint16()? != 0;
        } else {
            self.border_sym = reader.read_int32()?;
        }
        self.fill_color = reader.read_int16()?;
        self.hatch_mode = reader.read_int16()?;
        self.hatch_color = reader.read_int16()?;
        self.hatch_line_width = reader.read_int16()?;
        self.hatch_dist = reader.read_int16()?;
        self.hatch_angle1 = reader.read_int16()?;
        self.hatch_angle2 = reader.read_int16()?;
        if version <= 8 {
            self.hatch_res = reader.read_int16()?;
        } else {
            self.fill_on = reader.read_byte()? != 0;
            self.border_on = reader.read_byte()? != 0;
        }
        if version <= 11 {
            self.struct_mode = reader.read_int16()? as u8;
        } else {
            self.struct_mode = reader.read_byte()?;
            self.struct_draw = reader.read_byte()?;
        }
        self.struct_width = reader.read_int16()?;
        self.struct_height = reader.read_int16()?;
        self.struct_angle = reader.read_int16()?;
        if version >= 12 {
            self.struct_irregular_var_x = reader.read_byte()?;
            self.struct_irregular_var_y = reader.read_byte()?;
            self.struct_irregular_min_dist = reader.read_int16()?;
        }
        self.struct_res = reader.read_int16()?;
        self.data_size = reader.read_int16()?;
        self.struct_elts = OcadSymbolElt::read_elements(reader, i32::from(self.data_size))?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter, version: i32) {
        if version <= 8 {
            writer.write_u16(self.area_flags);
            writer.write_i16(i16::from(self.fill_on));
        } else {
            writer.write_i32(self.border_sym);
        }
        writer.write_i16(self.fill_color);
        writer.write_i16(self.hatch_mode);
        writer.write_i16(self.hatch_color);
        writer.write_i16(self.hatch_line_width);
        writer.write_i16(self.hatch_dist);
        writer.write_i16(self.hatch_angle1);
        writer.write_i16(self.hatch_angle2);
        if version <= 8 {
            writer.write_i16(self.hatch_res);
        } else {
            writer.write_u8(u8::from(self.fill_on));
            writer.write_u8(u8::from(self.border_on));
        }
        if version <= 11 {
            writer.write_i16(i16::from(self.struct_mode));
        } else {
            writer.write_u8(self.struct_mode);
            writer.write_u8(self.struct_draw);
        }
        writer.write_i16(self.struct_width);
        writer.write_i16(self.struct_height);
        writer.write_i16(self.struct_angle);
        if version >= 12 {
            writer.write_u8(self.struct_irregular_var_x);
            writer.write_u8(self.struct_irregular_var_y);
            writer.write_i16(self.struct_irregular_min_dist);
        }
        writer.write_i16(self.struct_res);
        writer.write_i16(self.data_size);
        OcadSymbolElt::write_elements(writer, &self.struct_elts);
    }
}

/// The part of a text symbol (`OcadTextSymbol`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadTextSymbol {
    /// `FontName`.
    pub font_name: Option<String>,
    /// `FontColor`.
    pub font_color: i16,
    /// `FontSize`.
    pub font_size: i16,
    /// `Weight`, 400 by default.
    pub weight: i16,
    /// `Italic`.
    pub italic: bool,
    /// `CharSet`.
    pub char_set: u8,
    /// `CharSpace`.
    pub char_space: i16,
    /// `WordSpace`.
    pub word_space: i16,
    /// `Alignment`.
    pub alignment: i16,
    /// `LineSpace`.
    pub line_space: i16,
    /// `ParaSpace`.
    pub para_space: i16,
    /// `IndentFirst`.
    pub indent_first: i16,
    /// `IndentOther`.
    pub indent_other: i16,
    /// `nTabs`.
    pub n_tabs: i16,
    /// `Tabs`, 32 values.
    pub tabs: [i32; 32],
    /// `LBOn`.
    pub lb_on: bool,
    /// `LBColor`.
    pub lb_color: i16,
    /// `LBWidth`.
    pub lb_width: i16,
    /// `LBDist`.
    pub lb_dist: i16,
    /// `Res4`.
    pub res4: i16,
    /// `FrMode`.
    pub fr_mode: u8,
    /// `FrFlags`.
    pub fr_flags: u8,
    /// `PointSymOn`.
    pub point_sym_on: bool,
    /// `PointSym`.
    pub point_sym: i32,
    /// `FrName`, only read in version 8 and below.
    pub fr_name: Option<String>,
    /// `FrLeft`.
    pub fr_left: i16,
    /// `FrBottom`.
    pub fr_bottom: i16,
    /// `FrRight`.
    pub fr_right: i16,
    /// `FrTop`.
    pub fr_top: i16,
    /// `FrColor`.
    pub fr_color: i16,
    /// `FrSize`.
    pub fr_size: i16,
    /// `FrWeight`, 400 by default.
    pub fr_weight: i16,
    /// `FrItalic`.
    pub fr_italic: bool,
    /// `FrOfX`.
    pub fr_of_x: i16,
    /// `FrOfY`.
    pub fr_of_y: i16,
}

impl Default for OcadTextSymbol {
    /// The field values of a new C# object (weights 400).
    fn default() -> Self {
        OcadTextSymbol {
            font_name: None,
            font_color: 0,
            font_size: 0,
            weight: 400,
            italic: false,
            char_set: 0,
            char_space: 0,
            word_space: 0,
            alignment: 0,
            line_space: 0,
            para_space: 0,
            indent_first: 0,
            indent_other: 0,
            n_tabs: 0,
            tabs: [0; 32],
            lb_on: false,
            lb_color: 0,
            lb_width: 0,
            lb_dist: 0,
            res4: 0,
            fr_mode: 0,
            fr_flags: 0,
            point_sym_on: false,
            point_sym: 0,
            fr_name: None,
            fr_left: 0,
            fr_bottom: 0,
            fr_right: 0,
            fr_top: 0,
            fr_color: 0,
            fr_size: 0,
            fr_weight: 400,
            fr_italic: false,
            fr_of_x: 0,
            fr_of_y: 0,
        }
    }
}

impl OcadTextSymbol {
    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader, version: i32) -> OcadResult<()> {
        self.font_name = Some(reader.read_delphi_string(31)?);
        self.font_color = reader.read_int16()?;
        self.font_size = reader.read_int16()?;
        self.weight = reader.read_int16()?;
        self.italic = reader.read_byte()? != 0;
        self.char_set = reader.read_byte()?;
        self.char_space = reader.read_int16()?;
        self.word_space = reader.read_int16()?;
        self.alignment = reader.read_int16()?;
        self.line_space = reader.read_int16()?;
        self.para_space = reader.read_int16()?;
        self.indent_first = reader.read_int16()?;
        self.indent_other = reader.read_int16()?;
        self.n_tabs = reader.read_int16()?;
        for i in 0..32 {
            self.tabs[i] = reader.read_int32()?;
        }
        self.lb_on = reader.read_uint16()? != 0;
        self.lb_color = reader.read_int16()?;
        self.lb_width = reader.read_int16()?;
        self.lb_dist = reader.read_int16()?;
        self.res4 = reader.read_int16()?;
        if version <= 8 {
            self.fr_mode = reader.read_byte()?;
            self.fr_flags = reader.read_byte()?;
            self.fr_name = Some(reader.read_delphi_string(31)?);
        } else if version <= 9 {
            self.fr_mode = reader.read_byte()?;
            self.fr_flags = reader.read_byte()?;
            reader.read_delphi_string(23)?;
            self.read_frame_box(reader)?;
        } else {
            self.fr_mode = reader.read_byte()?;
            self.fr_flags = reader.read_byte()?;
            self.point_sym_on = reader.read_boolean()?;
            self.point_sym = reader.read_int32()?;
            reader.read_delphi_string(18)?;
            self.read_frame_box(reader)?;
        }
        self.fr_color = reader.read_int16()?;
        self.fr_size = reader.read_int16()?;
        self.fr_weight = reader.read_int16()?;
        self.fr_italic = reader.read_uint16()? != 0;
        self.fr_of_x = reader.read_int16()?;
        self.fr_of_y = reader.read_int16()?;
        Ok(())
    }

    /// Reads the four framing margins of versions 9 and later.
    fn read_frame_box(&mut self, reader: &mut FastBinaryReader) -> OcadResult<()> {
        self.fr_left = reader.read_int16()?;
        self.fr_bottom = reader.read_int16()?;
        self.fr_right = reader.read_int16()?;
        self.fr_top = reader.read_int16()?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter, version: i32) {
        writer.write_delphi_string(self.font_name.as_deref(), 31);
        writer.write_i16(self.font_color);
        writer.write_i16(self.font_size);
        writer.write_i16(self.weight);
        writer.write_u8(u8::from(self.italic));
        writer.write_u8(self.char_set);
        writer.write_i16(self.char_space);
        writer.write_i16(self.word_space);
        writer.write_i16(self.alignment);
        writer.write_i16(self.line_space);
        writer.write_i16(self.para_space);
        writer.write_i16(self.indent_first);
        writer.write_i16(self.indent_other);
        writer.write_i16(self.n_tabs);
        for t in self.tabs {
            writer.write_i32(t);
        }
        writer.write_u16(u16::from(self.lb_on));
        writer.write_i16(self.lb_color);
        writer.write_i16(self.lb_width);
        writer.write_i16(self.lb_dist);
        writer.write_i16(self.res4);
        writer.write_u8(self.fr_mode);
        writer.write_u8(self.fr_flags);
        if version >= 10 {
            writer.write_bool(self.point_sym_on);
            writer.write_i32(self.point_sym);
            writer.write_delphi_string(self.fr_name.as_deref(), 18);
            self.write_frame_box(writer);
        } else if version >= 9 {
            writer.write_delphi_string(self.fr_name.as_deref(), 23);
            self.write_frame_box(writer);
        } else {
            writer.write_delphi_string(self.fr_name.as_deref(), 31);
        }
        writer.write_i16(self.fr_color);
        writer.write_i16(self.fr_size);
        writer.write_i16(self.fr_weight);
        writer.write_u16(u16::from(self.fr_italic));
        writer.write_i16(self.fr_of_x);
        writer.write_i16(self.fr_of_y);
    }

    /// Writes the four framing margins of versions 9 and later.
    fn write_frame_box(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.fr_left);
        writer.write_i16(self.fr_bottom);
        writer.write_i16(self.fr_right);
        writer.write_i16(self.fr_top);
    }
}

/// The part of a rectangle symbol (`OcadRectSymbol`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcadRectSymbol {
    /// `LineColor`.
    pub line_color: i16,
    /// `LineWidth`.
    pub line_width: i16,
    /// `Radius`.
    pub radius: i16,
    /// `GridFlags`.
    pub grid_flags: u16,
    /// `CellWidth`.
    pub cell_width: i16,
    /// `CellHeight`.
    pub cell_height: i16,
    /// `ResGridLineColor`.
    pub res_grid_line_color: i16,
    /// `ResGridLineWidth`.
    pub res_grid_line_width: i16,
    /// `UnnumCells`.
    pub unnum_cells: i16,
    /// `UnnumText`.
    pub unnum_text: Option<String>,
    /// `GridRes2`.
    pub grid_res2: i16,
    /// `ResFontName`.
    pub res_font_name: Option<String>,
    /// `ResFontColor`.
    pub res_font_color: i16,
    /// `FontSize`.
    pub font_size: i16,
    /// `ResWeight`.
    pub res_weight: i16,
    /// `ResItalic`.
    pub res_italic: bool,
    /// `ResOfsX`.
    pub res_ofs_x: i16,
    /// `ResOfsY`.
    pub res_ofs_y: i16,
}

impl OcadRectSymbol {
    /// Reads the part after the common fields (`ReadExtra`).
    fn read_extra(&mut self, reader: &mut FastBinaryReader) -> OcadResult<()> {
        self.line_color = reader.read_int16()?;
        self.line_width = reader.read_int16()?;
        self.radius = reader.read_int16()?;
        self.grid_flags = reader.read_uint16()?;
        self.cell_width = reader.read_int16()?;
        self.cell_height = reader.read_int16()?;
        self.res_grid_line_color = reader.read_int16()?;
        self.res_grid_line_width = reader.read_int16()?;
        self.unnum_cells = reader.read_int16()?;
        self.unnum_text = Some(reader.read_delphi_string(3)?);
        self.grid_res2 = reader.read_int16()?;
        self.res_font_name = Some(reader.read_delphi_string(31)?);
        self.res_font_color = reader.read_int16()?;
        self.font_size = reader.read_int16()?;
        self.res_weight = reader.read_int16()?;
        self.res_italic = reader.read_uint16()? != 0;
        self.res_ofs_x = reader.read_int16()?;
        self.res_ofs_y = reader.read_int16()?;
        Ok(())
    }

    /// Writes the part after the common fields (`Write`).
    fn write_extra(&self, writer: &mut OcadWriter) {
        writer.write_i16(self.line_color);
        writer.write_i16(self.line_width);
        writer.write_i16(self.radius);
        writer.write_u16(self.grid_flags);
        writer.write_i16(self.cell_width);
        writer.write_i16(self.cell_height);
        writer.write_i16(self.res_grid_line_color);
        writer.write_i16(self.res_grid_line_width);
        writer.write_i16(self.unnum_cells);
        writer.write_delphi_string(self.unnum_text.as_deref(), 3);
        writer.write_i16(self.grid_res2);
        writer.write_delphi_string(self.res_font_name.as_deref(), 31);
        writer.write_i16(self.res_font_color);
        writer.write_i16(self.font_size);
        writer.write_i16(self.res_weight);
        writer.write_u16(u16::from(self.res_italic));
        writer.write_i16(self.res_ofs_x);
        writer.write_i16(self.res_ofs_y);
    }
}
