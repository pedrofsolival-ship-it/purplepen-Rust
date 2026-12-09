//! The OCAD binary file layer of the map model (batch 5 of phase 3): the record structures
//! (`OcadFileFormat.cs`), the LZW compression (`LZWCompression.cs`), the helpers for binary data and strings
//! (`FastBinaryReader` and the string functions of `Util.cs`), the input and output descriptors
//! (`InputOutput.cs`) and the XML reader of the map model (`XmlInput.cs`). Batch 6 adds the importer
//! (`OcadImport.cs`), the encryption (`Encryptor` of `InputOutput.cs`), `ReadFile` and the index reader of
//! the terrain diagnostics (`OcdIndexReader.cs`).

pub mod binary;
pub mod dump;
pub mod encryption;
pub mod export;
pub mod format;
pub mod import;
pub mod index_reader;
pub mod io;
pub mod lzw;
pub mod param_string;
pub mod symbols;
pub mod xml_input;
