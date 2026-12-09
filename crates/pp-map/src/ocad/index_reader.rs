//! A minimal reader of the object index of an OCAD file (`OcdIndexReader.cs` of `TerrainModel/Diagnostics`): it
//! reads only the file header and the chain of object index blocks, and counts the objects of each symbol,
//! independently of the importer, as a cross check of its counts.
//!
//! Layout: the header has the mark 0x0CAD, the section mark, the version, the subversion, the first symbol
//! block and the first object index block. An index block is the position of the next block and 256 entries
//! of 24 bytes up to OCAD 8 (bounding box, position, length and symbol as `int16`), or 40 bytes from OCAD 9
//! (bounding box, position, length and symbol as `int32`, object type, a byte, the status: 1 normal, 2 hidden,
//! 0 and 3 deleted).

use super::binary::{OcadFileFormatException, OcadResult};
use std::collections::{BTreeMap, HashSet};

/// The number of entries of an index block.
const ENTRIES_PER_BLOCK: i64 = 256;

/// The object counts read from the object index of an OCAD file (`OcdIndexCounts`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OcdIndexCounts {
    /// The OCAD version (`Version`).
    pub version: i32,
    /// The OCAD subversion (`Subversion`).
    pub subversion: i32,
    /// The number of normal objects of each symbol number, such as "101.0" (`NormalBySymbol`).
    pub normal_by_symbol: BTreeMap<String, i32>,
    /// The number of hidden objects (status 2) of each symbol number; empty up to OCAD 8 (`HiddenBySymbol`).
    pub hidden_by_symbol: BTreeMap<String, i32>,
    /// The number of normal objects without a symbol: imported, graphics, image and layout objects
    /// (`NormalWithoutSymbol`).
    pub normal_without_symbol: i32,
    /// The number of entries of deleted objects (`Deleted`).
    pub deleted: i32,
    /// The number of index blocks read (`Blocks`).
    pub blocks: i32,
}

impl OcdIndexCounts {
    /// The number of normal objects with a symbol (`TotalNormalWithSymbol`).
    pub fn total_normal_with_symbol(&self) -> i32 {
        self.normal_by_symbol.values().sum()
    }

    /// Adds one index entry to the counts (`CountEntry`).
    fn count_entry(&mut self, symbol: i32, status: i32, pos: i32, file_length: i64) {
        if symbol == 0 && pos == 0 {
            return;
        }
        if symbol == 0 || pos <= 0 || i64::from(pos) > file_length || (status != 1 && status != 2) {
            self.deleted += 1;
            return;
        }
        if symbol < 0 {
            if status == 1 {
                self.normal_without_symbol += 1;
            }
            return;
        }
        let divisor = if self.version >= 9 { 1000 } else { 10 };
        let id = format!("{}.{}", symbol / divisor, symbol % divisor);
        let target = if status == 1 { &mut self.normal_by_symbol } else { &mut self.hidden_by_symbol };
        *target.entry(id).or_insert(0) += 1;
    }
}

/// Little-endian reads at a position of the bytes.
fn i16_at(bytes: &[u8], pos: usize) -> Option<i16> {
    bytes.get(pos..pos + 2).map(|b| i16::from_le_bytes([b[0], b[1]]))
}

/// A little-endian `int32` at a position of the bytes.
fn i32_at(bytes: &[u8], pos: usize) -> Option<i32> {
    bytes.get(pos..pos + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Counts the objects of the bytes of an OCAD file from its object index (`OcdIndexReader.Read`). An error
/// (`InvalidDataException` in C#) when the file is too short or has no OCAD mark.
pub fn read_index_counts(bytes: &[u8]) -> OcadResult<OcdIndexCounts> {
    let truncated = OcadFileFormatException::truncated;
    let file_length = bytes.len() as i64;
    if file_length < 16 {
        return Err(OcadFileFormatException::new("File is too short to be an OCAD file."));
    }
    if bytes[0] != 0xAD || bytes[1] != 0x0C {
        return Err(OcadFileFormatException::new("File does not have the OCAD mark."));
    }
    let mut counts = OcdIndexCounts {
        version: i32::from(i16_at(bytes, 4).ok_or_else(truncated)?),
        subversion: i32::from(i16_at(bytes, 6).ok_or_else(truncated)?),
        ..OcdIndexCounts::default()
    };
    let mut next_block = i32_at(bytes, 12).ok_or_else(truncated)?;
    let old_format = counts.version <= 8;
    let entry_size: i64 = if old_format { 24 } else { 40 };
    let mut visited = HashSet::new();

    while next_block > 0
        && i64::from(next_block) + 4 + ENTRIES_PER_BLOCK * entry_size <= file_length
        && visited.insert(next_block)
    {
        let block = next_block as usize;
        next_block = i32_at(bytes, block).ok_or_else(truncated)?;
        counts.blocks += 1;
        for i in 0..ENTRIES_PER_BLOCK as usize {
            let entry = block + 4 + i * entry_size as usize;
            let pos = i32_at(bytes, entry + 16).ok_or_else(truncated)?;
            let (symbol, status) = if old_format {
                (i32::from(i16_at(bytes, entry + 22).ok_or_else(truncated)?), 1)
            } else {
                (
                    i32_at(bytes, entry + 24).ok_or_else(truncated)?,
                    i32::from(*bytes.get(entry + 30).ok_or_else(truncated)?),
                )
            };
            counts.count_entry(symbol, status, pos, file_length);
        }
    }
    Ok(counts)
}

/// Counts the objects of an OCAD file (`OcdIndexReader.Read(path)`).
pub fn read_index_counts_file(path: &str) -> OcadResult<OcdIndexCounts> {
    let bytes = std::fs::read(path).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
    read_index_counts(&bytes)
}
