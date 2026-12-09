//! The Open Orienteering Mapper file layer of the map model (batch 8 of phase 3): the structures of the file
//! and their XML reading ([`format`], `OpenMapperFileFormat.cs`), and the importer into a
//! [`Map`](crate::map::Map) ([`import`], `OpenMapperImport.cs`). `ReadFile` and the content test of
//! `IsOpenMapperFile` of `InputOutput.cs` are in [`crate::ocad::io`].
//!
//! Batch 12b adds the export ([`export`], `OpenMapperExport.cs`), the `write_to_xml` methods of the structures and
//! a writer with the text of the .NET `XmlWriter` ([`xml_writer`]). The transform between the coordinate
//! systems of a georeferenced template and of the map uses [`crate::projection`] (batch 9). The text objects and
//! the tab stops that need the width of a text are complete since batch 11b.

pub mod export;
pub mod format;
pub mod import;
pub mod xml_writer;

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE};

/// Decodes the bytes of an XML file as `XmlReader` does for a stream: the byte order mark, else the encoding of
/// the XML declaration, else UTF-8. The flag is true when a byte sequence is not valid in the encoding.
pub(crate) fn decode_xml_bytes(bytes: &[u8]) -> (String, bool) {
    let (encoding, content): (&'static Encoding, &[u8]) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (UTF_8, rest)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (UTF_16LE, rest)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (UTF_16BE, rest)
    } else {
        (declared_encoding(bytes).unwrap_or(UTF_8), bytes)
    };
    let (text, had_errors) = encoding.decode_without_bom_handling(content);
    (text.into_owned(), had_errors)
}

/// The encoding named in the XML declaration at the start of the bytes, if any.
fn declared_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    let head: String = bytes.iter().take(200).map(|&b| char::from(b)).collect();
    if !head.starts_with("<?xml") {
        return None;
    }
    let declaration = &head[..head.find("?>")?];
    let after = &declaration[declaration.find("encoding")? + "encoding".len()..];
    let after = after.trim_start().strip_prefix('=')?.trim_start();
    let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let label = after[1..].split(quote).next()?;
    Encoding::for_label(label.as_bytes())
}
