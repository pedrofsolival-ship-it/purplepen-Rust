//! The part of `InputOutput.cs` that does not depend on the map or on AES: the file format descriptor
//! (`MapFileFormat`), the recognition of OCAD files and of the prefixes of encrypted files, and the layout of
//! an encrypted file (`Encryptor.TranslateStream`).
//!
//! Batch 6 adds [`read_file`] and [`read_file_bytes`] (`ReadFile`) for OCAD files, encrypted or not; the
//! encryption itself is in [`super::encryption`]. Batch 8 adds the Open Orienteering Mapper files to `ReadFile`
//! (`OpenMapperImport`, in [`crate::openmapper`]) and the content test [`is_open_mapper_file`].
//!
//! Batch 12a adds `WriteFile`, `WriteFileEncrypted`, `WriteToBytes` and `WriteToBytesEncrypted` for OCAD files, and
//! `EncryptFile` and `DecryptFile`; batch 12b adds the Open Orienteering Mapper formats to the four writers.

use super::binary::{OcadFileFormatException, OcadResult};

/// The prefix of an encrypted OCAD file (`encryptionPrefixOcad`).
pub const ENCRYPTION_PREFIX_OCAD: [u8; 8] = [b'E', b'M', b'O', b'C', 0, 0, 0, 0];
/// The prefix of an encrypted Open Orienteering Mapper file (`encryptionPrefixOpenMapper`).
pub const ENCRYPTION_PREFIX_OPEN_MAPPER: [u8; 8] = [b'E', b'M', b'O', b'C', 1, 0, 0, 0];
/// The size of the AES initialization vector that follows the prefix.
pub const AES_IV_SIZE: usize = 16;

/// The kind of a map file (`MapFileFormatKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapFileFormatKind {
    /// No format.
    #[default]
    None,
    /// An OCAD file.
    Ocad,
    /// An Open Orienteering Mapper file.
    OpenMapper,
}

/// The sub kind of an Open Orienteering Mapper file (`OpenMapperSubKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OpenMapperSubKind {
    /// Not an Open Orienteering Mapper file.
    #[default]
    None,
    /// A `.xmap` file.
    XMap,
    /// An `.omap` file.
    OMap,
}

/// The format of a file (`MapFileFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MapFileFormat {
    /// `kind`.
    pub kind: MapFileFormatKind,
    /// `subKind`.
    pub sub_kind: OpenMapperSubKind,
    /// `version`, of the OCAD or Open Orienteering Mapper file.
    pub version: i32,
}

impl MapFileFormat {
    /// Creates a format with a sub kind (`new MapFileFormat(kind, subKind, version)`).
    pub fn with_sub_kind(kind: MapFileFormatKind, sub_kind: OpenMapperSubKind, version: i32) -> MapFileFormat {
        MapFileFormat { kind, sub_kind, version }
    }

    /// Creates a format without a sub kind (`new MapFileFormat(kind, version)`).
    pub fn new(kind: MapFileFormatKind, version: i32) -> MapFileFormat {
        MapFileFormat { kind, sub_kind: OpenMapperSubKind::None, version }
    }
}

/// True when the bytes start with the four common bytes of the encrypted prefixes (the test of `ReadFile`).
pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && bytes[..4] == ENCRYPTION_PREFIX_OCAD[..4]
}

/// True when the bytes look like an OCAD file, encrypted or not (`IsOcadFile(byte[])`): the mark 0x0CAD, or
/// the first five bytes of the OCAD encryption prefix. Needs more than 5 bytes.
pub fn is_ocad_file(bytes: &[u8]) -> bool {
    if bytes.len() > 5 {
        (bytes[0] == 0xAD && bytes[1] == 0x0C) || bytes[..5] == ENCRYPTION_PREFIX_OCAD[..5]
    } else {
        false
    }
}

/// True when the bytes start with the encryption prefix of Open Orienteering Mapper files (first part of
/// `IsOpenMapperFile`).
pub fn has_open_mapper_encryption_prefix(bytes: &[u8]) -> bool {
    bytes.len() >= 5 && bytes[..5] == ENCRYPTION_PREFIX_OPEN_MAPPER[..5]
}

/// True when the bytes look like an Open Orienteering Mapper file (`IsOpenMapperFile(byte[])`): the prefix of the
/// encrypted files of that kind, or an XML document whose root element is `map`. Any problem reading is false.
pub fn is_open_mapper_file(bytes: &[u8]) -> bool {
    has_open_mapper_encryption_prefix(bytes) || crate::openmapper::import::is_open_mapper_content(bytes)
}

/// True when a file looks like an Open Orienteering Mapper file (`IsOpenMapperFile(string)`); false when the file
/// cannot be read.
pub fn is_open_mapper_file_path(filename: &str) -> bool {
    std::fs::read(filename).is_ok_and(|bytes| is_open_mapper_file(&bytes))
}

/// The parts of an encrypted file: prefix, initialization vector and encrypted data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedLayout<'a> {
    /// The 8 bytes of the prefix.
    pub prefix: &'a [u8],
    /// The 16 bytes of the initialization vector.
    pub iv: &'a [u8],
    /// The AES encrypted data (CBC, PKCS7 padding).
    pub data: &'a [u8],
}

/// Splits an encrypted file in prefix, vector and data, with the errors of `TranslateStream` when the file is
/// too short.
pub fn split_encrypted(bytes: &[u8]) -> OcadResult<EncryptedLayout<'_>> {
    let prefix_len = ENCRYPTION_PREFIX_OCAD.len();
    let prefix = bytes
        .get(..prefix_len)
        .ok_or_else(|| OcadFileFormatException::new("Failed to read prefix from input stream"))?;
    let iv = bytes
        .get(prefix_len..prefix_len + AES_IV_SIZE)
        .ok_or_else(|| OcadFileFormatException::new("Failed to read IV from input stream."))?;
    Ok(EncryptedLayout { prefix, iv, data: &bytes[prefix_len + AES_IV_SIZE..] })
}

/// Reads the bytes of a map file into a map and returns its format (`ReadFile(byte[], string, Map)`): an
/// encrypted file is decrypted first; an OCAD file is imported with [`super::import::OcadImport`] and an Open
/// Orienteering Mapper file with [`crate::openmapper::import::OpenMapperImport`]. The file name places the
/// templates.
pub fn read_file_bytes(bytes: &[u8], filename: &str, map: &mut crate::map::Map) -> OcadResult<MapFileFormat> {
    let decrypted;
    let bytes = if is_encrypted(bytes) {
        decrypted = super::encryption::decrypt(bytes)?.1;
        decrypted.as_slice()
    } else {
        bytes
    };
    if is_ocad_file(bytes) {
        let version = super::import::OcadImport::new(map).read_ocad_file(bytes, filename)?;
        // The import is one write of the map (`using (map.Write())` in C#): report its changes.
        map.finish_write();
        Ok(MapFileFormat::new(MapFileFormatKind::Ocad, version))
    } else if is_open_mapper_file(bytes) {
        let format = crate::openmapper::import::OpenMapperImport::new(map).read_open_mapper_file(bytes, filename)?;
        // The import is one write of the map (`using (map.Write())` in C#): report its changes.
        map.finish_write();
        Ok(format)
    } else {
        Err(OcadFileFormatException::new("File is not an OCAD or Open Orienteering Mapper file."))
    }
}

/// Reads a map file into a map and returns its format (`ReadFile(string, Map)`).
pub fn read_file(filename: &str, map: &mut crate::map::Map) -> OcadResult<MapFileFormat> {
    let bytes = std::fs::read(filename).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
    read_file_bytes(&bytes, filename, map)
}

/// Writes a map in a file format and returns the bytes (`WriteToBytes`). OCAD formats are written by
/// [`super::export::OcadExport`] and the Open Orienteering Mapper formats (batch 12b) by
/// [`crate::openmapper::export::OpenMapperExport`].
pub fn write_to_bytes(map: &crate::map::Map, filename: &str, file_format: MapFileFormat) -> OcadResult<Vec<u8>> {
    match file_format.kind {
        MapFileFormatKind::Ocad => super::export::OcadExport::write_map_to_bytes(map, filename, file_format.version),
        MapFileFormatKind::OpenMapper => {
            crate::openmapper::export::OpenMapperExport::write_map_to_bytes(map, filename, file_format)
        }
        MapFileFormatKind::None => Err(OcadFileFormatException::new("Bad file format")),
    }
}

/// A fresh initialization vector for an encrypted file (`Aes.GenerateIV` in C#): 16 bytes from the random number
/// generator of the operating system, through `getrandom` (decision D31, 2026-11-20). A failure of the generator is
/// an error of the write.
fn fresh_iv() -> OcadResult<[u8; AES_IV_SIZE]> {
    let mut iv = [0u8; AES_IV_SIZE];
    getrandom::getrandom(&mut iv)
        .map_err(|e| OcadFileFormatException::new(&format!("Cannot generate the initialization vector: {e}")))?;
    Ok(iv)
}

/// Writes a map in a file format, encrypted, and returns the bytes (`WriteToBytesEncrypted`).
pub fn write_to_bytes_encrypted(
    map: &crate::map::Map,
    filename: &str,
    file_format: MapFileFormat,
) -> OcadResult<Vec<u8>> {
    let prefix = match file_format.kind {
        MapFileFormatKind::Ocad => ENCRYPTION_PREFIX_OCAD,
        MapFileFormatKind::OpenMapper => ENCRYPTION_PREFIX_OPEN_MAPPER,
        MapFileFormatKind::None => return Err(OcadFileFormatException::new("Bad file format")),
    };
    let bytes = write_to_bytes(map, filename, file_format)?;
    super::encryption::encrypt(&bytes, &prefix, &fresh_iv()?)
}

/// Writes a map to a file, unencrypted (`WriteFile`).
pub fn write_file(filename: &str, map: &crate::map::Map, file_format: MapFileFormat) -> OcadResult<()> {
    let bytes = write_to_bytes(map, filename, file_format)?;
    std::fs::write(filename, bytes).map_err(|e| OcadFileFormatException::new(&e.to_string()))
}

/// Writes a map to a file, encrypted (`WriteFileEncrypted`).
pub fn write_file_encrypted(filename: &str, map: &crate::map::Map, file_format: MapFileFormat) -> OcadResult<()> {
    let bytes = write_to_bytes_encrypted(map, filename, file_format)?;
    std::fs::write(filename, bytes).map_err(|e| OcadFileFormatException::new(&e.to_string()))
}

/// Encrypts a file into a new file, with the prefix of OCAD files or of Open Orienteering Mapper files by the
/// content of the input (`EncryptFile`).
pub fn encrypt_file(input_file_name: &str, output_file_name: &str) -> OcadResult<()> {
    let bytes = std::fs::read(input_file_name).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
    let prefix = if is_ocad_file(&bytes) { ENCRYPTION_PREFIX_OCAD } else { ENCRYPTION_PREFIX_OPEN_MAPPER };
    let encrypted = super::encryption::encrypt(&bytes, &prefix, &fresh_iv()?)?;
    std::fs::write(output_file_name, encrypted).map_err(|e| OcadFileFormatException::new(&e.to_string()))
}

/// Decrypts a file into a new file; the format does not matter (`DecryptFile`).
pub fn decrypt_file(input_file_name: &str, output_file_name: &str) -> OcadResult<()> {
    let bytes = std::fs::read(input_file_name).map_err(|e| OcadFileFormatException::new(&e.to_string()))?;
    let (_, data) = super::encryption::decrypt(&bytes)?;
    std::fs::write(output_file_name, data).map_err(|e| OcadFileFormatException::new(&e.to_string()))
}
