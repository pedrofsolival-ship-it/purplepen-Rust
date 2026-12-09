//! Binary reading and writing helpers of the OCAD format: `FastBinaryReader` (from `OcadImport.cs`), the
//! seekable `BinaryWriter` that the C# export uses, the string helpers of `Util.cs` (`ReadDelphiString`,
//! `ReadUnicodeFixedString`, `WriteDelphiString`, `WriteUnicodeFixedString`, `ReadByteArray`) and
//! `Util.GetDefaultOcadEncoding`.
//!
//! The code page is an explicit parameter (an [`Encoding`] of `encoding_rs`); the default is windows-1252,
//! which is what `GetDefaultOcadEncoding` falls back to on a system whose code page is UTF-8.
//! Deviation from .NET: a character that the code page cannot encode is written as `?`, as the .NET
//! replacement fallback does. Characters outside the Basic Multilingual Plane count as one character here
//! and as two UTF-16 units in .NET (not relevant for the single-byte and Asian code pages of OCAD files).

use encoding_rs::Encoding;
use std::fmt;

/// The error raised when an OCAD file cannot be read (`OcadFileFormatException`), including a file that is
/// truncated (where C# raises `IndexOutOfRangeException` or `ArgumentOutOfRangeException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcadFileFormatException {
    /// The message of the exception.
    pub message: String,
}

impl OcadFileFormatException {
    /// Creates an exception with a message.
    pub fn new(message: &str) -> OcadFileFormatException {
        OcadFileFormatException { message: message.to_string() }
    }

    /// The exception for data that ends before a field is complete.
    pub fn truncated() -> OcadFileFormatException {
        OcadFileFormatException::new("OCAD file ends unexpectedly.")
    }

    /// The exception for data whose sizes or counts are inconsistent.
    pub fn corrupt() -> OcadFileFormatException {
        OcadFileFormatException::new("OCAD file appears to be corrupt.")
    }
}

impl fmt::Display for OcadFileFormatException {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for OcadFileFormatException {}

/// The result of reading OCAD data.
pub type OcadResult<T> = Result<T, OcadFileFormatException>;

/// The default encoding of OCAD files (`Util.GetDefaultOcadEncoding`): windows-1252.
pub fn get_default_ocad_encoding() -> &'static Encoding {
    encoding_rs::WINDOWS_1252
}

/// The encoding of a Windows code page number, for the code pages that OCAD files use; `None` for others.
pub fn encoding_for_code_page(code_page: u32) -> Option<&'static Encoding> {
    match code_page {
        874 => Some(encoding_rs::WINDOWS_874),
        932 => Some(encoding_rs::SHIFT_JIS),
        936 => Some(encoding_rs::GBK),
        949 => Some(encoding_rs::EUC_KR),
        950 => Some(encoding_rs::BIG5),
        1250 => Some(encoding_rs::WINDOWS_1250),
        1251 => Some(encoding_rs::WINDOWS_1251),
        1252 => Some(encoding_rs::WINDOWS_1252),
        1253 => Some(encoding_rs::WINDOWS_1253),
        1254 => Some(encoding_rs::WINDOWS_1254),
        1255 => Some(encoding_rs::WINDOWS_1255),
        1256 => Some(encoding_rs::WINDOWS_1256),
        1257 => Some(encoding_rs::WINDOWS_1257),
        1258 => Some(encoding_rs::WINDOWS_1258),
        65001 => Some(encoding_rs::UTF_8),
        _ => None,
    }
}

/// Encodes characters with a code page; a character that cannot be encoded becomes `?`.
pub fn encode_chars(encoding: &'static Encoding, chars: &[char]) -> Vec<u8> {
    let mut out = Vec::with_capacity(chars.len());
    let mut utf8 = [0u8; 4];
    for &c in chars {
        if c.is_ascii() && encoding.is_ascii_compatible() {
            out.push(c as u8);
            continue;
        }
        let text: &str = c.encode_utf8(&mut utf8);
        let (bytes, _, had_unmappable) = encoding.encode(text);
        if had_unmappable {
            out.push(b'?');
        } else {
            out.extend_from_slice(&bytes);
        }
    }
    out
}

/// A reader of little-endian binary data over a byte slice, that reads the whole file at once
/// (`FastBinaryReader`). Reading past the end is an error instead of a panic.
pub struct FastBinaryReader<'a> {
    /// The bytes.
    bytes: &'a [u8],
    /// The code page of the characters.
    encoding: &'static Encoding,
    /// The current position.
    pos: usize,
}

impl<'a> FastBinaryReader<'a> {
    /// Creates a reader at position 0 (`new FastBinaryReader(bytes, encoding)`).
    pub fn new(bytes: &'a [u8], encoding: &'static Encoding) -> FastBinaryReader<'a> {
        FastBinaryReader { bytes, encoding, pos: 0 }
    }

    /// The code page of the characters.
    pub fn encoding(&self) -> &'static Encoding {
        self.encoding
    }

    /// The length of the data (`Length`).
    pub fn length(&self) -> usize {
        self.bytes.len()
    }

    /// The current position (`Position`).
    pub fn position(&self) -> usize {
        self.pos
    }

    /// The number of bytes after the current position (`Remaining`).
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    /// Moves to an absolute position (`Seek(delta, SeekOrigin.Begin)`); a position outside the data is an error.
    pub fn seek(&mut self, position: i64) -> OcadResult<usize> {
        if position < 0 || position > self.bytes.len() as i64 {
            return Err(OcadFileFormatException::new("OCAD file position is out of range."));
        }
        self.pos = position as usize;
        Ok(self.pos)
    }

    /// Moves relative to the current position (`Seek(delta, SeekOrigin.Current)`).
    pub fn seek_current(&mut self, delta: i64) -> OcadResult<usize> {
        self.seek(self.pos as i64 + delta)
    }

    /// Moves to the end of the data and returns the length (`Seek(0, SeekOrigin.End)`).
    pub fn seek_end(&mut self) -> usize {
        self.pos = self.bytes.len();
        self.pos
    }

    /// Takes the next `n` bytes.
    fn take(&mut self, n: usize) -> OcadResult<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or_else(OcadFileFormatException::truncated)?;
        let slice = self.bytes.get(self.pos..end).ok_or_else(OcadFileFormatException::truncated)?;
        self.pos = end;
        Ok(slice)
    }

    /// Takes the next `N` bytes as an array.
    fn take_array<const N: usize>(&mut self) -> OcadResult<[u8; N]> {
        let slice = self.take(N)?;
        let mut array = [0u8; N];
        array.copy_from_slice(slice);
        Ok(array)
    }

    /// Reads a byte (`ReadByte`).
    pub fn read_byte(&mut self) -> OcadResult<u8> {
        Ok(self.take_array::<1>()?[0])
    }

    /// Reads a boolean: a byte that is not 0 (`ReadBoolean`).
    pub fn read_boolean(&mut self) -> OcadResult<bool> {
        Ok(self.read_byte()? != 0)
    }

    /// Reads a signed 16-bit integer (`ReadInt16`).
    pub fn read_int16(&mut self) -> OcadResult<i16> {
        Ok(i16::from_le_bytes(self.take_array()?))
    }

    /// Reads an unsigned 16-bit integer (`ReadUInt16`).
    pub fn read_uint16(&mut self) -> OcadResult<u16> {
        Ok(u16::from_le_bytes(self.take_array()?))
    }

    /// Reads a signed 32-bit integer (`ReadInt32`).
    pub fn read_int32(&mut self) -> OcadResult<i32> {
        Ok(i32::from_le_bytes(self.take_array()?))
    }

    /// Reads an unsigned 32-bit integer (`ReadUInt32`).
    pub fn read_uint32(&mut self) -> OcadResult<u32> {
        Ok(u32::from_le_bytes(self.take_array()?))
    }

    /// Reads a signed 64-bit integer (`ReadInt64`).
    pub fn read_int64(&mut self) -> OcadResult<i64> {
        Ok(i64::from_le_bytes(self.take_array()?))
    }

    /// Reads a 64-bit floating point number (`ReadDouble`).
    pub fn read_double(&mut self) -> OcadResult<f64> {
        Ok(f64::from_le_bytes(self.take_array()?))
    }

    /// Reads `number_of_bytes` bytes and decodes them with the code page (`ReadChars`). A negative count is an
    /// error.
    pub fn read_chars(&mut self, number_of_bytes: i32) -> OcadResult<Vec<char>> {
        let n = usize::try_from(number_of_bytes).map_err(|_| OcadFileFormatException::corrupt())?;
        let slice = self.take(n)?;
        let (text, _) = self.encoding.decode_without_bom_handling(slice);
        Ok(text.chars().collect())
    }

    /// Reads `n_bytes` raw bytes (`Util.ReadByteArray`).
    pub fn read_byte_array(&mut self, n_bytes: usize) -> OcadResult<Vec<u8>> {
        Ok(self.take(n_bytes)?.to_vec())
    }

    /// Reads a Pascal string in a field of `n_bytes` bytes: a length byte, the characters, and padding
    /// (`Util.ReadDelphiString`).
    pub fn read_delphi_string(&mut self, n_bytes: usize) -> OcadResult<String> {
        let length = usize::from(self.read_byte()?);
        let bytes_to_read = n_bytes.min(length);
        let chars = self.read_chars(bytes_to_read as i32)?;
        self.seek_current((n_bytes - bytes_to_read) as i64)?;
        Ok(chars.into_iter().collect())
    }

    /// Reads a string of `n_chars` UTF-16 units that ends at the first 0 (`Util.ReadUnicodeFixedString`).
    pub fn read_unicode_fixed_string(&mut self, n_chars: usize) -> OcadResult<String> {
        let mut units: Vec<u16> = Vec::new();
        let mut end_found = false;
        for _ in 0..n_chars {
            let c = self.read_uint16()?;
            if c == 0 {
                end_found = true;
            }
            if !end_found {
                units.push(c);
            }
        }
        Ok(String::from_utf16_lossy(&units))
    }
}

/// A writer of little-endian binary data into memory, with seek and overwrite, as the `BinaryWriter` over a
/// `MemoryStream` that the C# export uses.
pub struct OcadWriter {
    /// The bytes written so far.
    buf: Vec<u8>,
    /// The current position.
    pos: usize,
    /// The code page of the characters.
    encoding: &'static Encoding,
}

impl OcadWriter {
    /// Creates an empty writer (`new BinaryWriter(stream, encoding)`).
    pub fn new(encoding: &'static Encoding) -> OcadWriter {
        OcadWriter { buf: Vec::new(), pos: 0, encoding }
    }

    /// The code page of the characters.
    pub fn encoding(&self) -> &'static Encoding {
        self.encoding
    }

    /// The current position (`Seek(0, SeekOrigin.Current)`).
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Moves to an absolute position (`Seek(pos, SeekOrigin.Begin)`); a position after the end is filled with
    /// zeros when something is written there.
    pub fn seek(&mut self, position: usize) {
        self.pos = position;
    }

    /// The bytes written (the `MemoryStream` content).
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// Consumes the writer and returns the bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// Writes raw bytes at the current position.
    pub fn write_bytes(&mut self, data: &[u8]) {
        let end = self.pos + data.len();
        if self.buf.len() < end {
            self.buf.resize(end, 0);
        }
        self.buf[self.pos..end].copy_from_slice(data);
        self.pos = end;
    }

    /// Writes a byte.
    pub fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    /// Writes a signed 16-bit integer.
    pub fn write_i16(&mut self, v: i16) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes an unsigned 16-bit integer.
    pub fn write_u16(&mut self, v: u16) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes a signed 32-bit integer.
    pub fn write_i32(&mut self, v: i32) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes an unsigned 32-bit integer.
    pub fn write_u32(&mut self, v: u32) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes a signed 64-bit integer.
    pub fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes a 64-bit floating point number.
    pub fn write_f64(&mut self, v: f64) {
        self.write_bytes(&v.to_le_bytes());
    }

    /// Writes a boolean as one byte, 1 or 0.
    pub fn write_bool(&mut self, v: bool) {
        self.write_u8(u8::from(v));
    }

    /// Writes characters with the code page (`Write(char[])`).
    pub fn write_chars(&mut self, chars: &[char]) {
        let bytes = encode_chars(self.encoding, chars);
        self.write_bytes(&bytes);
    }

    /// Writes a Pascal string in a field of `n_bytes` bytes (`Util.WriteDelphiString`): a length byte, the
    /// characters that fit once encoded, and zero padding. `None` writes `n_bytes + 1` zeros.
    pub fn write_delphi_string(&mut self, s: Option<&str>, n_bytes: usize) {
        let Some(s) = s else {
            for _ in 0..=n_bytes {
                self.write_u8(0);
            }
            return;
        };
        let mut chars: Vec<char> = s.chars().collect();
        loop {
            let length = chars.len().min(n_bytes);
            let encoded = encode_chars(self.encoding, &chars[..length]);
            if encoded.len() > n_bytes {
                // Did not fit once encoded (double byte code pages): try one character less.
                chars.truncate(length - 1);
                continue;
            }
            self.write_u8(encoded.len() as u8);
            self.write_bytes(&encoded);
            for _ in 0..(n_bytes - encoded.len()) {
                self.write_u8(0);
            }
            break;
        }
    }

    /// Writes a string as `n_chars` UTF-16 units, cut or padded with zeros (`Util.WriteUnicodeFixedString`).
    pub fn write_unicode_fixed_string(&mut self, s: Option<&str>, n_chars: usize) {
        let units: Vec<u16> = s.map(|s| s.encode_utf16().collect()).unwrap_or_default();
        let length = units.len().min(n_chars);
        for &u in &units[..length] {
            self.write_u16(u);
        }
        for _ in 0..(n_chars - length) {
            self.write_u16(0);
        }
    }
}
