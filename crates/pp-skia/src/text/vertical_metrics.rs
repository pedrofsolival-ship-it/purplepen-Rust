//! `FontVerticalMetrics` (`Map_SkiaStd/FontVerticalMetrics.cs`): the vertical metrics of a font (ascent, descent,
//! leading) read directly from its `OS/2` and `hhea` tables, in em units.
//!
//! `SKFont.Metrics` is not platform independent: Skia asks the platform scaler, and DirectWrite reads `OS/2`
//! `usWinAscent` while FreeType and CoreText read `hhea.ascender` (both read the `sTypo*` values when the font sets
//! `USE_TYPO_METRICS`). This type reproduces the Windows (DirectWrite / GDI+) result on every platform, which is
//! the value Purple Pen preserves (the GDI+ back end and OCAD use `usWinAscent`).

use skia_safe as sk;

/// The vertical metrics of a font in em units (`FontVerticalMetrics`); multiply by the em height to get the
/// metrics at a size.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FontVerticalMetrics {
    /// Distance from the baseline to the top of the text, in em units (positive).
    pub ascent: f32,
    /// Distance from the baseline to the bottom of the text, in em units (positive).
    pub descent: f32,
    /// Extra space between lines beyond ascent + descent, in em units.
    pub leading: f32,
}

/// The `OS/2` table tag.
const TAG_OS2: sk::typeface::FontTableTag = 0x4F53_2F32;
/// The `hhea` table tag.
const TAG_HHEA: sk::typeface::FontTableTag = 0x6868_6561;
/// Minimum length of the `OS/2` table for the fields read here.
const MIN_OS2_LENGTH: usize = 78;
/// Minimum length of the `hhea` table for the fields read here.
const MIN_HHEA_LENGTH: usize = 10;

/// Reads a big-endian unsigned 16-bit value at an offset (the caller checked the length).
fn read_u16(table: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([table[offset], table[offset + 1]])
}

/// Reads a big-endian signed 16-bit value at an offset (the caller checked the length).
fn read_i16(table: &[u8], offset: usize) -> i16 {
    i16::from_be_bytes([table[offset], table[offset + 1]])
}

impl FontVerticalMetrics {
    /// `FromTypeface`: the metrics of a typeface, from its `OS/2` and `hhea` tables and its units per em.
    pub fn from_typeface(typeface: &sk::Typeface) -> FontVerticalMetrics {
        let os2 = typeface.copy_table_data(TAG_OS2);
        let hhea = typeface.copy_table_data(TAG_HHEA);
        FontVerticalMetrics::from_tables(
            os2.as_ref().map(|d| d.as_bytes()),
            hhea.as_ref().map(|d| d.as_bytes()),
            typeface.units_per_em().unwrap_or(0),
        )
    }

    /// `FromTables`: the metrics from the raw contents of the `OS/2` and `hhea` tables (either may be missing or
    /// too short; the remaining information is used) and the units per em of the `head` table (1000 when not
    /// positive).
    pub fn from_tables(os2_table: Option<&[u8]>, hhea_table: Option<&[u8]>, units_per_em: i32) -> FontVerticalMetrics {
        let units_per_em = if units_per_em <= 0 { 1000 } else { units_per_em };

        let (mut hhea_ascender, mut hhea_descender, mut hhea_line_gap) = (0i16, 0i16, 0i16);
        if let Some(hhea) = hhea_table.filter(|t| t.len() >= MIN_HHEA_LENGTH) {
            hhea_ascender = read_i16(hhea, 4);
            hhea_descender = read_i16(hhea, 6);
            hhea_line_gap = read_i16(hhea, 8);
        }

        let os2 = os2_table.filter(|t| t.len() >= MIN_OS2_LENGTH && read_u16(t, 0) != 0xFFFF);

        let (ascent, descent, leading): (i32, i32, i32) = match os2 {
            // fsSelection bit 7 (USE_TYPO_METRICS): the sTypo* values are the ones to use.
            Some(os2) if read_u16(os2, 62) & (1 << 7) != 0 => {
                (i32::from(read_i16(os2, 68)), -i32::from(read_i16(os2, 70)), i32::from(read_i16(os2, 72)))
            }
            // The normal case: the Windows metrics, with the GDI external leading formula (the line gap is
            // reduced by however much taller the usWin cell is than the hhea cell, floored at zero).
            Some(os2) => {
                let ascent = i32::from(read_u16(os2, 74));
                let descent = i32::from(read_u16(os2, 76));
                let win_cell_height = ascent + descent;
                let hhea_cell_height = i32::from(hhea_ascender) - i32::from(hhea_descender);
                let leading = 0.max(i32::from(hhea_line_gap) - (win_cell_height - hhea_cell_height));
                (ascent, descent, leading)
            }
            // No usable OS/2 table (it is optional): the hhea values.
            None => (i32::from(hhea_ascender), -i32::from(hhea_descender), i32::from(hhea_line_gap)),
        };

        let units = units_per_em as f32;
        FontVerticalMetrics {
            ascent: ascent as f32 / units,
            descent: descent as f32 / units,
            leading: leading as f32 / units,
        }
    }
}
