//! A minimal GeoTIFF writer and reader for elevation grids (`GeoTiffWriter.cs`). Batch C (Sonnet).
//!
//! The file is written byte by byte, as in the C# code (no library), so that it can be identical.

use std::path::Path;

use crate::Error;
use crate::export::dem::{DemGrid, NO_DATA};

/// Value of `ProjectedCSType` for a user-defined coordinate system.
const USER_DEFINED: u16 = 32767;

/// What a GeoTIFF written by `write` contains (`GeoTiffInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct GeoTiffInfo {
    /// Number of columns.
    pub width: usize,
    /// Number of rows.
    pub height: usize,
    /// Size of a pixel, in ground units.
    pub pixel_size: f64,
    /// Easting of the left edge.
    pub left: f64,
    /// Northing of the top edge.
    pub top: f64,
    /// EPSG code of the projected coordinate system, or 32767 if user-defined.
    pub projected_cs: i32,
    /// The values, row by row from the top.
    pub values: Vec<f32>,
}

/// The EPSG code of a Proj4 string when it is UTM on WGS84; otherwise 0 (`GeoTiffWriter.EpsgOfProj4`).
pub fn epsg_of_proj4(proj4: Option<&str>) -> i32 {
    let Some(proj4) = proj4 else { return 0 };
    if proj4.is_empty() || !proj4.contains("+proj=utm") || !proj4.contains("+datum=WGS84") {
        return 0;
    }
    // The first match of the regular expression `\+zone=(\d+)`: the first "+zone=" followed by a digit.
    let mut zone_text = None;
    for (start, _) in proj4.match_indices("+zone=") {
        let digits: String = proj4[start + 6..].chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            zone_text = Some(digits);
            break;
        }
    }
    let Some(Ok(zone)) = zone_text.map(|digits| digits.parse::<i32>()) else { return 0 };
    if !(1..=60).contains(&zone) {
        return 0;
    }
    (if proj4.contains("+south") { 32700 } else { 32600 }) + zone
}

/// The data of a directory entry: an inline value, the strip offset (filled in later) or external bytes.
enum Payload {
    /// A value stored in the entry itself.
    Value(u32),
    /// The offset of the strip, known only once the layout is done.
    StripOffset,
    /// Data placed after the directory; the entry stores its offset.
    Data(Vec<u8>),
}

/// A directory entry: tag, type (3 short, 4 long, 12 double, 2 ASCII), count and payload.
struct Entry {
    /// The TIFF tag.
    tag: u16,
    /// The TIFF field type.
    kind: u16,
    /// The number of values.
    count: u32,
    /// The value or the external data.
    payload: Payload,
}

/// Creates a directory entry.
fn entry(tag: u16, kind: u16, count: u32, payload: Payload) -> Entry {
    Entry { tag, kind, count, payload }
}

/// Little-endian bytes of some doubles.
fn double_bytes(values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Little-endian bytes of some unsigned shorts.
fn short_bytes(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// ASCII bytes of a text, with the terminating zero; characters outside ASCII become a question mark, one per
/// UTF-16 unit, as `Encoding.ASCII` does in the C# code.
fn ascii_bytes(text: &str) -> Vec<u8> {
    let mut bytes: Vec<u8> = text.encode_utf16().map(|c| if c < 128 { c as u8 } else { b'?' }).collect();
    bytes.push(0);
    bytes
}

/// An error for a file that is not a TIFF of the kind `write` produces (`InvalidDataException`).
fn invalid(message: &str) -> Error {
    Error::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, message))
}

/// Converts a size to the 32-bit unsigned number of the TIFF format, failing for sizes that do not fit.
fn to_u32(value: usize) -> Result<u32, Error> {
    u32::try_from(value).map_err(|_| invalid("The grid is too large for a TIFF file."))
}

/// Writes a grid as a single precision GeoTIFF (`GeoTiffWriter.Write`).
pub fn write(grid: &DemGrid, proj4: Option<&str>, path: &Path) -> Result<(), Error> {
    let epsg = epsg_of_proj4(proj4);
    let proj4 = proj4.unwrap_or("");
    let citation = format!("{}|", if proj4.is_empty() { "local coordinates, no CRS" } else { proj4 });
    let citation_length = citation.encode_utf16().count();
    // The "0" format of the C# code: no decimals.
    let no_data = format!("{NO_DATA:.0}");

    // Geo keys: version header, then (key, location, count, value) for each key.
    let projected = u16::try_from(epsg).ok().filter(|&code| code != 0).unwrap_or(USER_DEFINED);
    let geo_keys: [u16; 20] = [
        1,
        1,
        0,
        4,
        1024,
        0,
        1,
        1, // GTModelType: projected
        1025,
        0,
        1,
        1, // GTRasterType: pixel is area
        1026,
        34737,
        citation_length as u16,
        0, // GTCitation: in the ASCII parameters
        3072,
        0,
        1,
        projected, // ProjectedCSType
    ];

    let width = to_u32(grid.width)?;
    let height = to_u32(grid.height)?;
    let strip_length = to_u32(grid.values.len().saturating_mul(4))?;
    let entries = [
        entry(256, 4, 1, Payload::Value(width)),
        entry(257, 4, 1, Payload::Value(height)),
        entry(258, 3, 1, Payload::Value(32)),
        entry(259, 3, 1, Payload::Value(1)),
        entry(262, 3, 1, Payload::Value(1)),
        entry(273, 4, 1, Payload::StripOffset),
        entry(277, 3, 1, Payload::Value(1)),
        entry(278, 4, 1, Payload::Value(height)),
        entry(279, 4, 1, Payload::Value(strip_length)),
        entry(284, 3, 1, Payload::Value(1)),
        entry(339, 3, 1, Payload::Value(3)),
        entry(33550, 12, 3, Payload::Data(double_bytes(&[grid.cell_size, grid.cell_size, 0.0]))),
        entry(33922, 12, 6, Payload::Data(double_bytes(&[0.0, 0.0, 0.0, grid.left, grid.top, 0.0]))),
        entry(34735, 3, geo_keys.len() as u32, Payload::Data(short_bytes(&geo_keys))),
        entry(34737, 2, to_u32(citation_length + 1)?, Payload::Data(ascii_bytes(&citation))),
        entry(42113, 2, to_u32(no_data.len() + 1)?, Payload::Data(ascii_bytes(&no_data))),
    ];

    let directory_offset = 8usize;
    let directory_size = 2 + entries.len() * 12 + 4;
    let data_offset = directory_offset + directory_size;

    let mut out: Vec<u8> = Vec::with_capacity(data_offset + 1024 + grid.values.len() * 4);
    out.extend_from_slice(b"II");
    out.extend_from_slice(&42u16.to_le_bytes());
    out.extend_from_slice(&(directory_offset as u32).to_le_bytes());

    // Lay out the external data of the entries, then the strip.
    let mut cursor = data_offset;
    let mut offsets = Vec::with_capacity(entries.len());
    for e in &entries {
        offsets.push(cursor);
        if let Payload::Data(data) = &e.payload {
            cursor += data.len() + (data.len() % 2);
        }
    }
    let strip_offset = to_u32(cursor)?;

    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (e, &offset) in entries.iter().zip(&offsets) {
        out.extend_from_slice(&e.tag.to_le_bytes());
        out.extend_from_slice(&e.kind.to_le_bytes());
        out.extend_from_slice(&e.count.to_le_bytes());
        let value = match &e.payload {
            Payload::Data(_) => {
                out.extend_from_slice(&to_u32(offset)?.to_le_bytes());
                continue;
            }
            Payload::Value(value) => *value,
            Payload::StripOffset => strip_offset,
        };
        if e.kind == 3 {
            out.extend_from_slice(&(value as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
        } else {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // no further directory

    for e in &entries {
        if let Payload::Data(data) = &e.payload {
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(0);
            }
        }
    }

    for value in &grid.values {
        out.extend_from_slice(&value.to_le_bytes());
    }
    std::fs::write(path, out)?;
    Ok(())
}

/// Reads a little-endian unsigned short at a position, or fails if the file is too short.
fn u16_at(file: &[u8], position: usize) -> Result<u16, Error> {
    let bytes: [u8; 2] = file
        .get(position..position.saturating_add(2))
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| invalid("The TIFF is truncated."))?;
    Ok(u16::from_le_bytes(bytes))
}

/// Reads a little-endian unsigned long at a position, or fails if the file is too short.
fn u32_at(file: &[u8], position: usize) -> Result<u32, Error> {
    let bytes: [u8; 4] = file
        .get(position..position.saturating_add(4))
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| invalid("The TIFF is truncated."))?;
    Ok(u32::from_le_bytes(bytes))
}

/// Reads a little-endian double at a position, or fails if the file is too short.
fn f64_at(file: &[u8], position: usize) -> Result<f64, Error> {
    let bytes: [u8; 8] = file
        .get(position..position.saturating_add(8))
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| invalid("The TIFF is truncated."))?;
    Ok(f64::from_le_bytes(bytes))
}

/// Reads a GeoTIFF written by `write` (`GeoTiffWriter.Read`).
pub fn read(path: &Path) -> Result<GeoTiffInfo, Error> {
    let file = std::fs::read(path)?;
    if file.len() < 8 || file[0] != b'I' || file[1] != b'I' || u16_at(&file, 2)? != 42 {
        return Err(invalid("Not a little-endian TIFF file."));
    }

    let mut info =
        GeoTiffInfo { width: 0, height: 0, pixel_size: 0.0, left: 0.0, top: 0.0, projected_cs: 0, values: Vec::new() };
    let directory = u32_at(&file, 4)? as usize;
    let count = usize::from(u16_at(&file, directory)?);
    let mut strip_offset = 0usize;
    let mut strip_bytes = 0usize;

    for i in 0..count {
        let entry = directory + 2 + i * 12;
        let tag = u16_at(&file, entry)?;
        let kind = u16_at(&file, entry + 2)?;
        let values = u32_at(&file, entry + 4)? as usize;
        let value_or_offset = if kind == 3 && values == 1 {
            usize::from(u16_at(&file, entry + 8)?)
        } else {
            u32_at(&file, entry + 8)? as usize
        };

        match tag {
            256 => info.width = value_or_offset,
            257 => info.height = value_or_offset,
            273 => strip_offset = value_or_offset,
            279 => strip_bytes = value_or_offset,
            33550 => info.pixel_size = f64_at(&file, value_or_offset)?,
            33922 => {
                info.left = f64_at(&file, value_or_offset + 24)?;
                info.top = f64_at(&file, value_or_offset + 32)?;
            }
            34735 => {
                let mut k = 4;
                while k + 3 < values {
                    if u16_at(&file, value_or_offset + k * 2)? == 3072 {
                        info.projected_cs = i32::from(u16_at(&file, value_or_offset + (k + 3) * 2)?);
                    }
                    k += 4;
                }
            }
            _ => {}
        }
    }

    let expected = info.width.checked_mul(info.height).and_then(|n| n.checked_mul(4));
    let strip = file.get(strip_offset..strip_offset.saturating_add(strip_bytes));
    let (true, Some(strip)) = (info.width > 0 && info.height > 0 && expected == Some(strip_bytes), strip) else {
        return Err(invalid("The TIFF does not have one strip of 32-bit floats."));
    };
    info.values = strip.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTM zones on WGS84 give EPSG codes; anything else gives 0.
    #[test]
    fn epsg_codes() {
        assert_eq!(epsg_of_proj4(Some("+proj=utm +zone=10 +datum=WGS84 +units=m")), 32610);
        assert_eq!(epsg_of_proj4(Some("+proj=utm +zone=33 +south +datum=WGS84")), 32733);
        assert_eq!(epsg_of_proj4(Some("+proj=utm +zone=61 +datum=WGS84")), 0);
        assert_eq!(epsg_of_proj4(Some("+proj=utm +zone=x +datum=WGS84")), 0);
        assert_eq!(epsg_of_proj4(Some("+proj=utm +zone=10")), 0);
        assert_eq!(epsg_of_proj4(None), 0);
    }

    /// A written grid is read back unchanged, and a missing or bad file is rejected.
    #[test]
    fn round_trip() -> Result<(), Error> {
        let grid = DemGrid {
            width: 3,
            height: 2,
            cell_size: 5.0,
            left: 100.0,
            top: 200.0,
            values: vec![1.0, 2.5, NO_DATA, 4.0, 5.0, 6.0],
            height_unit: "m".to_string(),
            min: 1.0,
            max: 6.0,
            valid_cells: 5,
        };
        let path = std::env::temp_dir().join("pp-terrain-geotiff-unit-test.tif");
        write(&grid, Some("+proj=utm +zone=10 +datum=WGS84"), &path)?;
        let info = read(&path);
        let _ = std::fs::remove_file(&path);
        let info = info?;
        assert_eq!((info.width, info.height, info.projected_cs), (3, 2, 32610));
        assert!((info.pixel_size - 5.0).abs() < f64::EPSILON);
        assert!((info.left - 100.0).abs() < f64::EPSILON && (info.top - 200.0).abs() < f64::EPSILON);
        assert_eq!(info.values, grid.values);
        assert!(read(Path::new("does-not-exist.tif")).is_err());
        Ok(())
    }
}
