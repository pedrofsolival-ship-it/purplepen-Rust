//! A reader of PDF objects for the copied pages (`PdfImporter.cs` and the page import of PDFsharp,
//! `PdfReader.Open(fileName, PdfDocumentOpenMode.Import)`, `PdfDocument.AddPage(PdfPage)` and `XPdfForm`), written
//! for batch 4.3 and completed in batch 4.4, because PDFium (through `pdfium-render`) can rasterize and edit pages
//! but cannot hand their objects to `pdf-writer`, and no other PDF reader crate is approved.
//!
//! What it reads:
//! - the cross-reference sections of the file, following the `/Prev` chain of incremental updates: classic tables
//!   with their trailer, cross-reference streams (PDF 1.5, `/Type /XRef`, with the `/W` widths and `/Index`
//!   subsections) and the `/XRefStm` streams of hybrid files (read after the table of their section and before
//!   `/Prev`, so that the newest entry of an object wins);
//! - objects stored in object streams (`/Type /ObjStm`), decoded once per stream and kept;
//! - the page tree (with the inherited `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate`), and every object
//!   reachable from the resources and contents of a page, which it copies into the document being written with
//!   new object ids. Streams are copied with their filters, undecoded.
//!
//! Decoding (cross-reference and object streams, and content streams that must be joined into one form XObject):
//! no filter, or `FlateDecode` with the PNG predictors (10 to 15) or the TIFF predictor 2 of `/DecodeParms`.
//!
//! Not supported (an error [`PdfError::InvalidArgument`] with the reason, where PDFsharp would read the file):
//! encrypted files (PDFsharp decrypts files whose user password is empty; no file of the test corpus is
//! encrypted), and filters other than Flate for the streams that must be decoded. `PdfWriter::can_read_pdf_page`
//! answers false for such files, so that `CoursePdf` draws the map instead, as C# does for files PDFsharp cannot
//! read.
//!
//! Malformed or hostile files (G4 review, I1): C# catches every exception of PDFsharp in `CanReadPdfPage`; in Rust
//! a stack overflow or a failed allocation cannot be caught, so the reader never panics, recurses or allocates
//! without a bound on the data of a file. Arrays and dictionaries nest at most `MAX_NESTING` (256) deep; objects being
//! read at once (an indirect `/Length`, the object stream of an object) form a chain checked for cycles; page tree
//! nodes are visited once each; declared counts and lengths (`/N`, `/First`, `/Length`, `/Columns`, offsets and
//! object numbers) are checked against the data before anything is reserved, with checked arithmetic. Each of
//! these is an error. The inflated size of a Flate stream is bounded by the format itself (about 1032 times its
//! compressed size).

use crate::error::{PdfError, PdfResult};
use pdf_writer::{Finish, Name, Null, Obj, Pdf, Ref, Str};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::Read;
use std::sync::{Arc, Mutex};

/// A PDF object.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A real number.
    Real(f64),
    /// A name, decoded (without the slash).
    Name(Vec<u8>),
    /// A string, decoded.
    Str(Vec<u8>),
    /// An array.
    Array(Vec<Value>),
    /// A dictionary, in file order.
    Dict(Vec<(Vec<u8>, Value)>),
    /// A reference (object number, generation).
    Ref(u32, u16),
    /// A stream: its dictionary and its raw (encoded) data.
    Stream(Vec<(Vec<u8>, Value)>, Vec<u8>),
}

impl Value {
    /// The entry of a dictionary or of the dictionary of a stream.
    pub(crate) fn get(&self, key: &[u8]) -> Option<&Value> {
        match self {
            Value::Dict(d) | Value::Stream(d, _) => d.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The number of an integer or real.
    pub(crate) fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Real(r) => Some(*r),
            _ => None,
        }
    }
}

/// Whether a byte is PDF white space.
fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t' | b'\x0c' | b'\0')
}

/// Whether a byte is a PDF delimiter.
fn is_delimiter(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

/// The error of a malformed file.
fn malformed(what: &str, at: usize) -> PdfError {
    PdfError::InvalidArgument(format!("cannot read the PDF file: {what} at byte {at}"))
}

/// The deepest nesting of arrays and dictionaries that is read (deviation from C#: PDFsharp reads them recursively
/// without a limit; here a deeper nesting is an error, so that `CanReadPdfPage` answers false instead of the
/// process overflowing its stack).
const MAX_NESTING: usize = 256;

/// The longest chain of objects being read at once (an indirect `/Length`, the object stream of an object): a
/// cycle, such as a stream whose `/Length` is the stream itself, is an error instead of an endless recursion.
const MAX_RESOLVING: usize = 32;

/// The most nodes of a page tree that are visited (each node is an object of the file, so a real file has far
/// fewer; a tree whose `/Kids` repeat a node would otherwise be visited an exponential number of times).
const MAX_PAGE_TREE_NODES: usize = 1 << 20;

/// A parser over the bytes of the file.
struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
    /// The nesting of arrays and dictionaries at `pos`.
    depth: usize,
}

impl<'a> Parser<'a> {
    /// A parser of `data` from the byte `pos` (which may be past the end: every read then fails).
    fn new(data: &'a [u8], pos: usize) -> Parser<'a> {
        Parser { data, pos, depth: 0 }
    }

    /// Skips white space and comments.
    fn skip_white(&mut self) {
        while let Some(&b) = self.data.get(self.pos) {
            if is_white(b) {
                self.pos += 1;
            } else if b == b'%' {
                while let Some(&c) = self.data.get(self.pos) {
                    if c == b'\n' || c == b'\r' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    /// The regular characters of a keyword or number.
    fn token(&mut self) -> &'a [u8] {
        self.skip_white();
        let start = self.pos;
        while let Some(&b) = self.data.get(self.pos) {
            if is_white(b) || is_delimiter(b) {
                break;
            }
            self.pos += 1;
        }
        // Empty when the parser starts past the end of the data (a wrong offset of the file).
        self.data.get(start..self.pos).unwrap_or_default()
    }

    /// An unsigned integer token.
    fn integer(&mut self) -> Option<u64> {
        std::str::from_utf8(self.token()).ok()?.parse().ok()
    }

    /// Whether the next token is `keyword` (consumed when it is).
    fn keyword(&mut self, keyword: &[u8]) -> bool {
        let save = self.pos;
        if self.token() == keyword {
            true
        } else {
            self.pos = save;
            false
        }
    }

    /// Enters an array or dictionary that starts at `at`: an error when that nests them deeper than
    /// [`MAX_NESTING`].
    fn enter(&mut self, at: usize) -> PdfResult<()> {
        if self.depth >= MAX_NESTING {
            return Err(malformed("arrays or dictionaries nested too deeply", at));
        }
        self.depth += 1;
        Ok(())
    }

    /// One object (a reference is read as such, not resolved).
    fn value(&mut self) -> PdfResult<Value> {
        self.skip_white();
        let at = self.pos;
        let Some(&b) = self.data.get(self.pos) else {
            return Err(malformed("end of file", at));
        };
        match b {
            b'/' => {
                self.pos += 1;
                let start = self.pos;
                while let Some(&c) = self.data.get(self.pos) {
                    if is_white(c) || is_delimiter(c) {
                        break;
                    }
                    self.pos += 1;
                }
                Ok(Value::Name(decode_name(&self.data[start..self.pos])))
            }
            b'(' => self.literal_string(),
            b'<' if self.data.get(self.pos + 1) == Some(&b'<') => {
                self.pos += 2;
                self.enter(at)?;
                let mut dict = Vec::new();
                loop {
                    self.skip_white();
                    if self.data.get(self.pos..self.pos + 2) == Some(b">>") {
                        self.pos += 2;
                        break;
                    }
                    match self.value()? {
                        Value::Name(key) => {
                            let value = self.value()?;
                            dict.push((key, value));
                        }
                        _ => return Err(malformed("dictionary key", self.pos)),
                    }
                }
                self.depth -= 1;
                Ok(Value::Dict(dict))
            }
            b'<' => {
                self.pos += 1;
                let mut digits = Vec::new();
                while let Some(&c) = self.data.get(self.pos) {
                    self.pos += 1;
                    if c == b'>' {
                        break;
                    }
                    if c.is_ascii_hexdigit() {
                        digits.push(c);
                    }
                }
                if digits.len() % 2 == 1 {
                    digits.push(b'0');
                }
                let bytes = digits
                    .chunks(2)
                    .map(|p| {
                        let h = |c: u8| (c as char).to_digit(16).unwrap_or(0) as u8;
                        h(p[0]) * 16 + h(p[1])
                    })
                    .collect();
                Ok(Value::Str(bytes))
            }
            b'[' => {
                self.pos += 1;
                self.enter(at)?;
                let mut items = Vec::new();
                loop {
                    self.skip_white();
                    if self.data.get(self.pos) == Some(&b']') {
                        self.pos += 1;
                        break;
                    }
                    if self.pos >= self.data.len() {
                        return Err(malformed("unterminated array", at));
                    }
                    items.push(self.value()?);
                }
                self.depth -= 1;
                Ok(Value::Array(items))
            }
            _ => {
                let token = self.token();
                if token.is_empty() {
                    return Err(malformed("unexpected delimiter", at));
                }
                match token {
                    b"null" => return Ok(Value::Null),
                    b"true" => return Ok(Value::Bool(true)),
                    b"false" => return Ok(Value::Bool(false)),
                    _ => {}
                }
                let text = std::str::from_utf8(token).map_err(|_| malformed("token", at))?;
                if let Ok(i) = text.parse::<i64>() {
                    // A reference: "n g R".
                    let save = self.pos;
                    if let Some(generation) = self.integer()
                        && self.keyword(b"R")
                    {
                        return Ok(Value::Ref(i as u32, generation as u16));
                    }
                    self.pos = save;
                    return Ok(Value::Int(i));
                }
                text.parse::<f64>().map(Value::Real).map_err(|_| malformed("unknown token", at))
            }
        }
    }

    /// A literal string, decoded.
    fn literal_string(&mut self) -> PdfResult<Value> {
        let at = self.pos;
        self.pos += 1;
        let mut depth = 1;
        let mut out = Vec::new();
        while let Some(&c) = self.data.get(self.pos) {
            self.pos += 1;
            match c {
                b'(' => {
                    depth += 1;
                    out.push(c);
                }
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(Value::Str(out));
                    }
                    out.push(c);
                }
                b'\\' => {
                    let Some(&e) = self.data.get(self.pos) else { break };
                    self.pos += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'\r' => {
                            if self.data.get(self.pos) == Some(&b'\n') {
                                self.pos += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut v = u32::from(e - b'0');
                            for _ in 0..2 {
                                match self.data.get(self.pos) {
                                    Some(&d @ b'0'..=b'7') => {
                                        v = v * 8 + u32::from(d - b'0');
                                        self.pos += 1;
                                    }
                                    _ => break,
                                }
                            }
                            out.push((v & 0xff) as u8);
                        }
                        other => out.push(other),
                    }
                }
                _ => out.push(c),
            }
        }
        Err(malformed("unterminated string", at))
    }
}

/// A name with its `#xx` escapes decoded.
fn decode_name(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'#'
            && let Some(hex) = raw.get(i + 1..i + 3)
            && let Ok(s) = std::str::from_utf8(hex)
            && let Ok(v) = u8::from_str_radix(s, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

/// Where an object is stored, from the cross-reference sections.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum XrefEntry {
    /// A free entry (the object does not exist; it reads as `null`).
    Free,
    /// An object at a byte offset of the file.
    Offset(usize),
    /// An object stored in an object stream: the number of the stream and the index of the object in it.
    Compressed {
        /// The object number of the object stream.
        stream: u32,
        /// The index of the object in the stream.
        index: usize,
    },
}

/// An object stream (`/Type /ObjStm`), decoded.
struct ObjectStream {
    /// The decoded data.
    data: Vec<u8>,
    /// The offset of the first object (`/First`).
    first: usize,
    /// The object number and the offset (from `first`) of each object, in stream order.
    objects: Vec<(u32, usize)>,
}

/// A PDF file opened for importing pages (`PdfImporter`).
pub(crate) struct PdfFile {
    /// The bytes of the file.
    data: Vec<u8>,
    /// Where each object is (the newest entry of each object number).
    entries: HashMap<u32, XrefEntry>,
    /// The trailer dictionary (of the last update).
    trailer: Value,
    /// The object streams decoded so far, by object number.
    object_streams: Mutex<HashMap<u32, Arc<ObjectStream>>>,
}

/// A page of an imported file with its inherited attributes.
#[derive(Debug, Clone)]
pub(crate) struct ImportedPage {
    /// `/MediaBox` (llx, lly, urx, ury).
    pub(crate) media_box: [f32; 4],
    /// `/CropBox`, when given.
    pub(crate) crop_box: Option<[f32; 4]>,
    /// `/BleedBox`, `/TrimBox` and `/ArtBox`, when given (name and value).
    pub(crate) other_boxes: Vec<(&'static [u8], Value)>,
    /// `/Rotate`, when given.
    pub(crate) rotate: Option<i64>,
    /// `/Resources` (possibly a reference).
    pub(crate) resources: Option<Value>,
    /// The content streams, as references or direct streams.
    pub(crate) contents: Vec<Value>,
}

impl ImportedPage {
    /// The size of the media box in points.
    pub(crate) fn media_size(&self) -> (f32, f32) {
        (self.media_box[2] - self.media_box[0], self.media_box[3] - self.media_box[1])
    }
}

impl PdfFile {
    /// Opens a file (`PdfReader.Open(fileName, PdfDocumentOpenMode.Import)`).
    pub(crate) fn open(path: &std::path::Path) -> PdfResult<PdfFile> {
        PdfFile::parse(std::fs::read(path)?)
    }

    /// Reads the cross-reference tables and the trailer of the bytes of a file.
    pub(crate) fn parse(data: Vec<u8>) -> PdfResult<PdfFile> {
        let tail_start = data.len().saturating_sub(2048);
        let tail = &data[tail_start..];
        let startxref = tail
            .windows(9)
            .rposition(|w| w == b"startxref")
            .map(|p| p + tail_start + 9)
            .ok_or_else(|| malformed("no startxref", data.len()))?;
        let mut parser = Parser::new(&data, startxref);
        let mut file = PdfFile {
            data: Vec::new(),
            entries: HashMap::new(),
            trailer: Value::Null,
            object_streams: Mutex::new(HashMap::new()),
        };
        let mut next = parser.integer().map(|v| v as usize);
        let mut trailer = None;
        let mut visited = HashSet::new();
        while let Some(at) = next.take() {
            if !visited.insert(at) || at >= data.len() {
                break;
            }
            let mut p = Parser::new(&data, at);
            let dict = if p.keyword(b"xref") {
                file.read_xref_table(&mut p)?;
                let dict = p.value()?;
                // A hybrid file: the cross-reference stream of the same section comes after the table.
                if let Some(stream_at) = dict.get(b"XRefStm").and_then(Value::as_f64) {
                    let stream_at = stream_at as usize;
                    if visited.insert(stream_at) {
                        file.read_xref_stream(&data, stream_at)?;
                    }
                }
                dict
            } else {
                file.read_xref_stream(&data, at)?
            };
            if dict.get(b"Encrypt").is_some() {
                return Err(PdfError::InvalidArgument("encrypted PDF files are not supported".to_string()));
            }
            next = dict.get(b"Prev").and_then(Value::as_f64).map(|v| v as usize);
            if trailer.is_none() {
                trailer = Some(dict);
            }
        }
        file.trailer = trailer.ok_or_else(|| malformed("no trailer", startxref))?;
        file.data = data;
        Ok(file)
    }

    /// Records an entry unless a newer section already gave one for the object.
    fn add_entry(&mut self, number: u32, entry: XrefEntry) {
        self.entries.entry(number).or_insert(entry);
    }

    /// Reads the subsections of a classic cross-reference table, after the `xref` keyword, up to and including
    /// the `trailer` keyword.
    fn read_xref_table(&mut self, p: &mut Parser<'_>) -> PdfResult<()> {
        loop {
            let save = p.pos;
            if p.keyword(b"trailer") {
                return Ok(());
            }
            p.pos = save;
            let (Some(first), Some(count)) = (p.integer(), p.integer()) else {
                return Err(malformed("cross-reference subsection", p.pos));
            };
            for i in 0..count {
                let offset = p.integer().ok_or_else(|| malformed("cross-reference entry", p.pos))?;
                let _generation = p.integer();
                let kind = p.token();
                let number = object_number(first, i, p.pos)?;
                let entry = if kind == b"n" { XrefEntry::Offset(offset as usize) } else { XrefEntry::Free };
                self.add_entry(number, entry);
            }
        }
    }

    /// Reads the cross-reference stream at a byte offset (`/Type /XRef`) and returns its dictionary, which is the
    /// trailer of its section.
    fn read_xref_stream(&mut self, data: &[u8], at: usize) -> PdfResult<Value> {
        let stream = object_at(data, at, &mut |_| Ok(Value::Null))?;
        let Value::Stream(dict, raw) = &stream else {
            return Err(malformed("cross-reference table or stream", at));
        };
        if stream.get(b"Type") != Some(&Value::Name(b"XRef".to_vec())) {
            return Err(malformed("cross-reference stream type", at));
        }
        let decoded = decode_stream(dict, raw)?;
        let int_array = |key: &[u8]| -> Vec<u64> {
            match stream.get(key) {
                Some(Value::Array(items)) => items.iter().map(|v| v.as_f64().unwrap_or(0.0).max(0.0) as u64).collect(),
                _ => Vec::new(),
            }
        };
        let widths = int_array(b"W");
        if widths.len() < 3 || widths.iter().any(|&w| w > 8) {
            return Err(malformed("cross-reference stream widths", at));
        }
        let (w0, w1, w2) = (widths[0] as usize, widths[1] as usize, widths[2] as usize);
        let row = w0 + w1 + w2;
        let mut index = int_array(b"Index");
        if index.is_empty() {
            let size = stream.get(b"Size").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as u64;
            index = vec![0, size];
        }
        let field = |bytes: &[u8]| bytes.iter().fold(0u64, |acc, &b| (acc << 8) | u64::from(b));
        let mut rows = decoded.chunks_exact(row.max(1));
        for &[first, count] in index.as_chunks::<2>().0 {
            for i in 0..count {
                let Some(entry) = rows.next() else {
                    return Err(malformed("cross-reference stream data", at));
                };
                // The type is 1 when its field is absent.
                let kind = if w0 == 0 { 1 } else { field(&entry[..w0]) };
                let second = field(&entry[w0..w0 + w1]);
                let third = field(&entry[w0 + w1..]);
                let number = object_number(first, i, at)?;
                let entry = match kind {
                    1 => XrefEntry::Offset(second as usize),
                    2 => XrefEntry::Compressed { stream: second as u32, index: third as usize },
                    // Type 0 is free; other types are to be ignored (PDF 32000-1, 7.5.8.3), so read as null.
                    _ => XrefEntry::Free,
                };
                self.add_entry(number, entry);
            }
        }
        Ok(Value::Dict(dict.clone()))
    }

    /// The object of a number (with the data of a stream), `Null` when it is not in the file.
    pub(crate) fn object(&self, number: u32) -> PdfResult<Value> {
        self.object_in(number, &mut Vec::new())
    }

    /// Records that the object `number` is being read on top of the objects of `resolving` (an error when it is
    /// already being read, which is a cycle, or when the chain is too long), runs `f`, and removes it again.
    fn resolving<T>(
        number: u32,
        resolving: &mut Vec<u32>,
        f: impl FnOnce(&mut Vec<u32>) -> PdfResult<T>,
    ) -> PdfResult<T> {
        if resolving.contains(&number) || resolving.len() >= MAX_RESOLVING {
            return Err(malformed(&format!("reference cycle through object {number}"), 0));
        }
        resolving.push(number);
        let result = f(resolving);
        resolving.pop();
        result
    }

    /// [`PdfFile::object`] while the objects of `resolving` are being read.
    fn object_in(&self, number: u32, resolving: &mut Vec<u32>) -> PdfResult<Value> {
        PdfFile::resolving(number, resolving, |resolving| self.object_unguarded(number, resolving))
    }

    /// [`PdfFile::object_in`] once `number` is recorded as being read.
    fn object_unguarded(&self, number: u32, resolving: &mut Vec<u32>) -> PdfResult<Value> {
        match self.entries.get(&number) {
            None | Some(XrefEntry::Free) => Ok(Value::Null),
            Some(XrefEntry::Offset(offset)) => object_at(&self.data, *offset, &mut |n| self.object_in(n, resolving)),
            Some(XrefEntry::Compressed { stream, index }) => {
                let objects = self.object_stream(*stream, resolving)?;
                // The entry gives the index; the number is checked, and looked for when it does not match.
                let offset = match objects.objects.get(*index) {
                    Some(&(n, offset)) if n == number => Some(offset),
                    _ => objects.objects.iter().find(|(n, _)| *n == number).map(|&(_, offset)| offset),
                };
                let Some(offset) = offset else {
                    return Ok(Value::Null);
                };
                let at = objects.first.checked_add(offset).ok_or_else(|| malformed("object stream offset", 0))?;
                let mut p = Parser::new(&objects.data, at);
                p.value()
            }
        }
    }

    /// The decoded object stream of a number, decoded on first use, while the objects of `resolving` are being
    /// read (its `/Length` may be indirect).
    fn object_stream(&self, number: u32, resolving: &mut Vec<u32>) -> PdfResult<Arc<ObjectStream>> {
        if let Some(stream) = self.object_streams.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&number)
        {
            return Ok(Arc::clone(stream));
        }
        // An object stream is never itself in an object stream.
        let stream = match self.entries.get(&number) {
            Some(XrefEntry::Offset(offset)) => PdfFile::resolving(number, resolving, |resolving| {
                object_at(&self.data, *offset, &mut |n| self.object_in(n, resolving))
            })?,
            _ => return Err(malformed("object stream", 0)),
        };
        let Value::Stream(dict, raw) = &stream else {
            return Err(malformed("object stream", 0));
        };
        let data = decode_stream(dict, raw)?;
        let count = stream.get(b"N").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
        let first = stream.get(b"First").and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
        let mut p = Parser::new(&data, 0);
        // A declared count larger than the data can hold (each entry takes at least two bytes) is not reserved: the
        // loop below fails at the end of the data instead.
        let mut objects = Vec::with_capacity(count.min(data.len() / 2));
        for _ in 0..count {
            let (Some(n), Some(offset)) = (p.integer(), p.integer()) else {
                return Err(malformed("object stream header", 0));
            };
            objects.push((n as u32, offset as usize));
        }
        let decoded = Arc::new(ObjectStream { data, first, objects });
        self.object_streams
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(number, Arc::clone(&decoded));
        Ok(decoded)
    }

    /// A value with a reference resolved (one level).
    pub(crate) fn resolve(&self, value: &Value) -> PdfResult<Value> {
        match value {
            Value::Ref(n, _) => self.object(*n),
            other => Ok(other.clone()),
        }
    }

    /// The number of pages.
    #[cfg(test)]
    pub(crate) fn page_count(&self) -> PdfResult<usize> {
        let mut pages = Vec::new();
        self.collect_pages(&mut pages)?;
        Ok(pages.len())
    }

    /// The page dictionaries in order, each with its inherited attributes (from the root to the page).
    fn collect_pages(&self, pages: &mut Vec<Vec<Arc<Value>>>) -> PdfResult<()> {
        let root = self.resolve(self.trailer.get(b"Root").unwrap_or(&Value::Null))?;
        let tree = self.resolve(root.get(b"Pages").unwrap_or(&Value::Null))?;
        let mut stack = vec![(Arc::new(tree), Vec::new(), 0usize)];
        // The nodes met so far, by object number: a node listed twice (in a cycle, or twice in `/Kids`) is an
        // error, as a page tree is a tree (deviation from C#: how PDFsharp reads such a tree is not ported; here
        // the file answers false to `CanReadPdfPage` instead of looping or exhausting the memory).
        let mut visited = HashSet::new();
        if let Some(Value::Ref(n, _)) = root.get(b"Pages") {
            visited.insert(*n);
        }
        let mut nodes = 0usize;
        while let Some((node, ancestors, depth)) = stack.pop() {
            nodes += 1;
            if depth > 64 || nodes > MAX_PAGE_TREE_NODES {
                return Err(malformed("page tree too deep or too large", 0));
            }
            let mut chain = ancestors;
            chain.push(node);
            let Some(node) = chain.last() else { continue };
            match node.get(b"Kids") {
                Some(kids) => {
                    let Value::Array(kids) = self.resolve(kids)? else { continue };
                    for kid in kids.iter().rev() {
                        if let Value::Ref(n, _) = kid
                            && !visited.insert(*n)
                        {
                            return Err(malformed(&format!("page tree node {n} listed twice"), 0));
                        }
                        stack.push((Arc::new(self.resolve(kid)?), chain.clone(), depth + 1));
                    }
                }
                None => pages.push(chain),
            }
        }
        Ok(())
    }

    /// A page (0-based) with its inherited attributes (`PdfImporter.GetPage`).
    pub(crate) fn page(&self, page_number: usize) -> PdfResult<ImportedPage> {
        let mut pages = Vec::new();
        self.collect_pages(&mut pages)?;
        let chain = pages.get(page_number).ok_or_else(|| {
            PdfError::InvalidArgument(format!("page {page_number} of a file of {} pages", pages.len()))
        })?;
        let inherited = |key: &[u8]| chain.iter().rev().find_map(|d| d.get(key).cloned());
        let page = chain.last().map_or(Value::Null, |p| Value::clone(p));
        let rect = |v: Option<Value>| -> PdfResult<Option<[f32; 4]>> {
            let Some(v) = v else { return Ok(None) };
            let Value::Array(items) = self.resolve(&v)? else { return Ok(None) };
            let mut r = [0.0f32; 4];
            for (slot, item) in r.iter_mut().zip(&items) {
                *slot = self.resolve(item)?.as_f64().unwrap_or(0.0) as f32;
            }
            // Normalized: lower left, upper right.
            Ok(Some([r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]))
        };
        let media_box = rect(inherited(b"MediaBox"))?.unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let crop_box = rect(inherited(b"CropBox"))?;
        let mut other_boxes = Vec::new();
        for key in [&b"BleedBox"[..], b"TrimBox", b"ArtBox"] {
            if let Some(v) = page.get(key) {
                other_boxes.push((key, self.resolve(v)?));
            }
        }
        let rotate =
            inherited(b"Rotate").and_then(|v| self.resolve(&v).ok()).and_then(|v| v.as_f64()).map(|v| v as i64);
        let contents = match page.get(b"Contents") {
            None => Vec::new(),
            Some(Value::Array(items)) => items.clone(),
            Some(v @ Value::Ref(..)) => match self.resolve(v)? {
                Value::Array(items) => items,
                _ => vec![v.clone()],
            },
            Some(other) => vec![other.clone()],
        };
        Ok(ImportedPage { media_box, crop_box, other_boxes, rotate, resources: inherited(b"Resources"), contents })
    }

    /// The decoded data of a content stream (only Flate or no filter).
    pub(crate) fn decoded_stream(&self, value: &Value) -> PdfResult<Vec<u8>> {
        let Value::Stream(mut dict, data) = self.resolve(value)? else {
            return Err(malformed("content stream", 0));
        };
        // The filter and its parameters may be indirect.
        for (key, v) in dict.iter_mut() {
            if matches!(key.as_slice(), b"Filter" | b"DecodeParms") {
                *v = self.resolve(v)?;
            }
        }
        decode_stream(&dict, &data)
    }
}

/// The object number `first + i` of an entry of a cross-reference subsection starting at `first`; an error (at
/// byte `at`) when it does not fit an object number.
fn object_number(first: u64, i: u64, at: usize) -> PdfResult<u32> {
    first
        .checked_add(i)
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| malformed("cross-reference object number", at))
}

/// The indirect object `n g obj ... endobj` at a byte offset of the file data (with the data of a stream);
/// `resolve` gives the object of an indirect `/Length`.
fn object_at(data: &[u8], offset: usize, resolve: &mut dyn FnMut(u32) -> PdfResult<Value>) -> PdfResult<Value> {
    let mut p = Parser::new(data, offset);
    let (Some(_), Some(_)) = (p.integer(), p.integer()) else {
        return Err(malformed("object header", offset));
    };
    if !p.keyword(b"obj") {
        return Err(malformed("obj", offset));
    }
    let value = p.value()?;
    if let Value::Dict(dict) = &value
        && p.keyword(b"stream")
    {
        // The data starts after the end of line that follows the keyword.
        if data.get(p.pos) == Some(&b'\r') {
            p.pos += 1;
        }
        if data.get(p.pos) == Some(&b'\n') {
            p.pos += 1;
        }
        let length = match value.get(b"Length") {
            Some(Value::Ref(n, _)) => resolve(*n)?.as_f64(),
            Some(v) => v.as_f64(),
            None => None,
        }
        .ok_or_else(|| malformed("stream length", offset))? as usize;
        let bytes = p
            .pos
            .checked_add(length)
            .and_then(|end| data.get(p.pos..end))
            .ok_or_else(|| malformed("stream data", p.pos))?;
        return Ok(Value::Stream(dict.clone(), bytes.to_vec()));
    }
    Ok(value)
}

/// The decoded data of a stream with direct `/Filter` and `/DecodeParms`: no filter, or `FlateDecode` (alone or
/// as the only element of an array) with its predictor.
fn decode_stream(dict: &[(Vec<u8>, Value)], data: &[u8]) -> PdfResult<Vec<u8>> {
    let get = |key: &[u8]| dict.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    let flate = Value::Name(b"FlateDecode".to_vec());
    let parms = match get(b"DecodeParms") {
        Some(Value::Array(items)) => items.first(),
        other => other,
    };
    match get(b"Filter") {
        None => Ok(data.to_vec()),
        Some(Value::Array(a)) if a.is_empty() => Ok(data.to_vec()),
        Some(f) if *f == flate => unpredict(inflate(data)?, parms),
        Some(Value::Array(a)) if a.len() == 1 && a[0] == flate => unpredict(inflate(data)?, parms),
        Some(other) => {
            Err(PdfError::InvalidArgument(format!("the stream filter {other:?} is not supported by the page importer")))
        }
    }
}

/// Inflates zlib data. As PDF readers do, data after a damaged or missing end of the zlib stream is ignored when
/// something was inflated.
fn inflate(data: &[u8]) -> PdfResult<Vec<u8>> {
    let mut out = Vec::new();
    match flate2::read::ZlibDecoder::new(data).read_to_end(&mut out) {
        Ok(_) => Ok(out),
        Err(_) if !out.is_empty() => Ok(out),
        Err(e) => Err(e.into()),
    }
}

/// Undoes the predictor of `/DecodeParms` (`/Predictor`, `/Colors`, `/BitsPerComponent`, `/Columns`): 1 is none,
/// 2 the TIFF predictor (8 bits per component), 10 to 15 the PNG predictors (each row starts with its filter type).
fn unpredict(data: Vec<u8>, parms: Option<&Value>) -> PdfResult<Vec<u8>> {
    let int =
        |key: &[u8], default: i64| parms.and_then(|p| p.get(key)).and_then(Value::as_f64).map_or(default, |v| v as i64);
    let predictor = int(b"Predictor", 1);
    if predictor < 2 || data.is_empty() {
        return Ok(data);
    }
    let colors = int(b"Colors", 1).clamp(1, 32) as usize;
    let bits = int(b"BitsPerComponent", 8).clamp(1, 16) as usize;
    let columns = int(b"Columns", 1).max(1) as usize;
    let bpp = (colors * bits).div_ceil(8).max(1);
    // A row longer than the data is refused before anything is reserved: `/Columns` is read from the file.
    let row_len = (colors * bits)
        .checked_mul(columns)
        .map(|b| b.div_ceil(8))
        .filter(|&len| len <= data.len())
        .ok_or_else(|| malformed("predictor columns larger than the data", 0))?;
    if predictor == 2 {
        if bits != 8 {
            return Err(PdfError::InvalidArgument(format!("TIFF predictor with {bits} bits per component")));
        }
        let mut out = data;
        for row in out.chunks_mut(row_len) {
            for i in bpp..row.len() {
                row[i] = row[i].wrapping_add(row[i - bpp]);
            }
        }
        return Ok(out);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut previous = vec![0u8; row_len];
    for chunk in data.chunks(row_len + 1) {
        let (kind, encoded) = (chunk[0], &chunk[1..]);
        let mut row = encoded.to_vec();
        row.resize(row_len, 0);
        for i in 0..row_len {
            let left = if i >= bpp { row[i - bpp] } else { 0 };
            let up = previous[i];
            let up_left = if i >= bpp { previous[i - bpp] } else { 0 };
            row[i] = row[i].wrapping_add(match kind {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, up_left),
                _ => return Err(PdfError::InvalidArgument(format!("PNG predictor row type {kind}"))),
            });
        }
        out.extend_from_slice(&row[..encoded.len().min(row_len)]);
        previous = row;
    }
    Ok(out)
}

/// The Paeth predictor of PNG.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Copies objects of an imported file into the document being written, each object once, with new ids.
pub(crate) struct Copier<'f> {
    /// The imported file.
    file: &'f PdfFile,
    /// The new id of each object number copied or queued.
    ids: BTreeMap<u32, Ref>,
    /// The objects queued for writing.
    queue: VecDeque<u32>,
}

impl<'f> Copier<'f> {
    /// A copier of a file.
    pub(crate) fn new(file: &'f PdfFile) -> Copier<'f> {
        Copier { file, ids: BTreeMap::new(), queue: VecDeque::new() }
    }

    /// The value with its references renumbered (the objects they point to are queued, with ids from
    /// `allocate`).
    pub(crate) fn map(&mut self, value: &Value, allocate: &mut dyn FnMut() -> Ref) -> Value {
        match value {
            Value::Ref(n, _) => {
                let id = match self.ids.get(n) {
                    Some(id) => *id,
                    None => {
                        let id = allocate();
                        self.ids.insert(*n, id);
                        self.queue.push_back(*n);
                        id
                    }
                };
                Value::Ref(id.get() as u32, 0)
            }
            Value::Array(items) => Value::Array(items.iter().map(|v| self.map(v, allocate)).collect()),
            Value::Dict(d) => Value::Dict(d.iter().map(|(k, v)| (k.clone(), self.map(v, allocate))).collect()),
            Value::Stream(d, data) => {
                Value::Stream(d.iter().map(|(k, v)| (k.clone(), self.map(v, allocate))).collect(), data.clone())
            }
            other => other.clone(),
        }
    }

    /// Reads every queued object (and those they reach) without writing them, as [`Copier::write_queued`] reads
    /// them: an error when one of them cannot be read (`PdfDocumentWriter.TestReadingPage`).
    pub(crate) fn read_queued(&mut self, allocate: &mut dyn FnMut() -> Ref) -> PdfResult<()> {
        while let Some(n) = self.queue.pop_front() {
            let value = self.file.object(n)?;
            self.map(&value, allocate);
        }
        Ok(())
    }

    /// Writes every queued object (and those they reach) into `pdf`.
    pub(crate) fn write_queued(&mut self, pdf: &mut Pdf, allocate: &mut dyn FnMut() -> Ref) -> PdfResult<()> {
        while let Some(n) = self.queue.pop_front() {
            let id = self.ids[&n];
            let value = self.file.object(n)?;
            let mapped = self.map(&value, allocate);
            write_indirect(pdf, id, &mapped);
        }
        Ok(())
    }
}

/// Writes a value as the indirect object `id` (a stream with its dictionary but `/Length`).
pub(crate) fn write_indirect(pdf: &mut Pdf, id: Ref, value: &Value) {
    match value {
        Value::Stream(dict, data) => {
            let mut stream = pdf.stream(id, data);
            for (k, v) in dict.iter().filter(|(k, _)| k != b"Length") {
                write_value(stream.insert(Name(k)), v);
            }
            stream.finish();
        }
        other => write_value(pdf.indirect(id), other),
    }
}

/// Writes a direct value.
pub(crate) fn write_value(obj: Obj<'_>, value: &Value) {
    match value {
        Value::Null | Value::Stream(..) => obj.primitive(Null),
        Value::Bool(b) => obj.primitive(*b),
        Value::Int(i) => match i32::try_from(*i) {
            Ok(i) => obj.primitive(i),
            Err(_) => obj.primitive(*i as f32),
        },
        Value::Real(r) => obj.primitive(*r as f32),
        Value::Name(n) => obj.primitive(Name(n)),
        Value::Str(s) => obj.primitive(Str(s)),
        Value::Ref(n, _) => obj.primitive(Ref::new(*n as i32)),
        Value::Array(items) => {
            let mut array = obj.array();
            for item in items {
                write_value(array.push(), item);
            }
            array.finish();
        }
        Value::Dict(d) => {
            let mut dict = obj.dict();
            for (k, v) in d {
                write_value(dict.insert(Name(k)), v);
            }
            dict.finish();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn parses_values() {
        let data = b"<< /A 1 /B [2 0 R 3.5 (x\\(y\\)\\101) <414>] /C#20D true /E null >>";
        let mut p = Parser::new(data, 0);
        let v = p.value().unwrap();
        assert_eq!(v.get(b"A"), Some(&Value::Int(1)));
        assert_eq!(
            v.get(b"B"),
            Some(&Value::Array(vec![
                Value::Ref(2, 0),
                Value::Real(3.5),
                Value::Str(b"x(y)A".to_vec()),
                Value::Str(vec![0x41, 0x40]),
            ]))
        );
        assert_eq!(v.get(b"C D"), Some(&Value::Bool(true)));
        assert_eq!(v.get(b"E"), Some(&Value::Null));
    }

    #[test]
    fn reads_a_file_written_by_pdf_writer() {
        let mut pdf = Pdf::new();
        pdf.catalog(Ref::new(1)).pages(Ref::new(2));
        pdf.pages(Ref::new(2)).kids([Ref::new(3)]).count(1);
        pdf.page(Ref::new(3))
            .parent(Ref::new(2))
            .media_box(pdf_writer::Rect::new(0.0, 0.0, 100.0, 50.0))
            .contents(Ref::new(4));
        pdf.stream(Ref::new(4), b"0 0 m 10 10 l S");
        let file = PdfFile::parse(pdf.finish()).unwrap();
        assert_eq!(file.page_count().unwrap(), 1);
        let page = file.page(0).unwrap();
        assert_eq!(page.media_box, [0.0, 0.0, 100.0, 50.0]);
        assert_eq!(page.contents, vec![Value::Ref(4, 0)]);
        assert_eq!(file.decoded_stream(&page.contents[0]).unwrap(), b"0 0 m 10 10 l S".to_vec());
        assert!(file.page(1).is_err());
    }

    /// A PDF 1.5 file: the page dictionary in an object stream, the cross-reference stream compressed with the PNG
    /// Up predictor (`/W [1 2 1]`), and an older classic section reached by `/Prev` whose entry of object 4 is
    /// replaced by the newer stream.
    fn xref_stream_file() -> Vec<u8> {
        let mut out = b"%PDF-1.5\n".to_vec();
        let mut offsets = std::collections::BTreeMap::new();
        fn add(out: &mut Vec<u8>, offsets: &mut std::collections::BTreeMap<u32, usize>, n: u32, body: &[u8]) {
            offsets.insert(n, out.len());
            out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        // The old section: object 4 is a content stream that the newer section replaces.
        add(&mut out, &mut offsets, 4, b"<< /Length 3 >>\nstream\nold\nendstream");
        let old_xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 1\n0000000000 65535 f \n4 1\n{:010} 00000 n \ntrailer\n<< /Size 5 >>\n", offsets[&4])
                .as_bytes(),
        );
        add(&mut out, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
        add(&mut out, &mut offsets, 2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 100] >>");
        let content = crate::deflate(b"0 0 m 5 5 l S").unwrap();
        let mut stream = b"<< /Length 6 0 R /Filter /FlateDecode >>\nstream\n".to_vec();
        stream.extend_from_slice(&content);
        stream.extend_from_slice(b"\nendstream");
        let content_at = out.len();
        add(&mut out, &mut offsets, 4, &stream);
        add(&mut out, &mut offsets, 6, content.len().to_string().as_bytes());
        let objects = b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Rotate 90 >>";
        let header = b"3 0 ";
        let mut objstm = format!("<< /Type /ObjStm /N 1 /First {} /Length {} >>\nstream\n", header.len(), {
            header.len() + objects.len()
        })
        .into_bytes();
        objstm.extend_from_slice(header);
        objstm.extend_from_slice(objects);
        objstm.extend_from_slice(b"\nendstream");
        add(&mut out, &mut offsets, 5, &objstm);
        // Rows of the cross-reference stream for objects 0 to 7: type, offset or stream (2 bytes), index.
        let xref_at = out.len();
        let entries: Vec<[u8; 4]> = (0u32..8)
            .map(|n| match n {
                3 => [2, 0, 5, 0],
                7 => {
                    let o = xref_at as u16;
                    [1, (o >> 8) as u8, o as u8, 0]
                }
                0 => [0, 0, 0, 255],
                _ => {
                    let o = if n == 4 { content_at } else { offsets[&n] } as u16;
                    [1, (o >> 8) as u8, o as u8, 0]
                }
            })
            .collect();
        // The PNG Up predictor: each row is the difference with the previous one, after the filter type 2.
        let mut predicted = Vec::new();
        let mut previous = [0u8; 4];
        for row in &entries {
            predicted.push(2);
            predicted.extend(row.iter().zip(previous).map(|(a, b)| a.wrapping_sub(b)));
            previous = *row;
        }
        let data = crate::deflate(&predicted).unwrap();
        let mut xref = format!(
            "<< /Type /XRef /Size 8 /W [1 2 1] /Root 1 0 R /Prev {old_xref} /Filter /FlateDecode \
             /DecodeParms << /Predictor 12 /Columns 4 >> /Length {} >>\nstream\n",
            data.len()
        )
        .into_bytes();
        xref.extend_from_slice(&data);
        xref.extend_from_slice(b"\nendstream");
        add(&mut out, &mut offsets, 7, &xref);
        out.extend_from_slice(format!("startxref\n{xref_at}\n%%EOF\n").as_bytes());
        out
    }

    #[test]
    fn reads_cross_reference_and_object_streams() {
        let file = PdfFile::parse(xref_stream_file()).unwrap();
        assert_eq!(file.page_count().unwrap(), 1);
        let page = file.page(0).unwrap();
        assert_eq!(page.media_box, [0.0, 0.0, 200.0, 100.0]);
        assert_eq!(page.rotate, Some(90));
        // The newest entry of object 4 wins over the classic section of /Prev.
        assert_eq!(page.contents, vec![Value::Ref(4, 0)]);
        assert_eq!(file.decoded_stream(&page.contents[0]).unwrap(), b"0 0 m 5 5 l S".to_vec());
        // The free entry of object 0 and an unknown object read as null.
        assert_eq!(file.object(0).unwrap(), Value::Null);
        assert_eq!(file.object(99).unwrap(), Value::Null);
    }

    #[test]
    fn undoes_the_predictors() {
        let parms =
            |p: i64| Value::Dict(vec![(b"Predictor".to_vec(), Value::Int(p)), (b"Columns".to_vec(), Value::Int(3))]);
        // PNG rows: None, Sub, Up, Average, Paeth.
        let data = vec![0, 1, 2, 3, 1, 1, 1, 1, 2, 1, 1, 1, 3, 0, 0, 0, 4, 0, 0, 0];
        let decoded = unpredict(data, Some(&parms(12))).unwrap();
        assert_eq!(decoded, vec![1, 2, 3, 1, 2, 3, 2, 3, 4, 1, 2, 3, 1, 2, 3]);
        // TIFF predictor 2.
        assert_eq!(unpredict(vec![1, 1, 1, 5, 0, 1], Some(&parms(2))).unwrap(), vec![1, 2, 3, 5, 5, 6]);
        assert_eq!(unpredict(vec![7, 8], None).unwrap(), vec![7, 8]);
    }

    #[test]
    fn refuses_encrypted_files() {
        let mut pdf = Pdf::new();
        pdf.catalog(Ref::new(1)).pages(Ref::new(2));
        pdf.pages(Ref::new(2)).count(0);
        let mut bytes = pdf.finish();
        let at = bytes.windows(7).rposition(|w| w == b"trailer").unwrap() + 7;
        bytes.splice(at..at, b"\n<< /Encrypt << /Filter /Standard >> /Size 3 /Root 1 0 R >>".iter().copied());
        // The trailer of the file now starts with the dictionary that names an encryption.
        let error = PdfFile::parse(bytes).err().unwrap().to_string();
        assert!(error.contains("encrypted"), "{error}");
    }

    /// A file with the objects `(number, body)` at their offsets, an uncompressed cross-reference stream (object
    /// `xref_number`, `/W [1 4 2]`) that also lists `compressed` objects `(number, object stream, index)`, and the
    /// extra entries `trailer` in the dictionary of the cross-reference stream.
    pub(crate) fn file_with_xref_stream(
        objects: &[(u32, Vec<u8>)],
        compressed: &[(u32, u32, u16)],
        xref_number: u32,
        trailer: &str,
    ) -> Vec<u8> {
        let mut out = b"%PDF-1.5\n".to_vec();
        let mut rows = BTreeMap::new();
        for (n, body) in objects {
            rows.insert(*n, (1u8, out.len() as u32, 0u16));
            out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        for &(n, stream, index) in compressed {
            rows.insert(n, (2, stream, index));
        }
        let xref_at = out.len();
        rows.insert(xref_number, (1, xref_at as u32, 0));
        let size = rows.keys().max().map_or(1, |m| m + 1);
        let mut data = Vec::new();
        for n in 0..size {
            let (kind, second, third) = rows.get(&n).copied().unwrap_or((0, 0, 0));
            data.push(kind);
            data.extend_from_slice(&second.to_be_bytes());
            data.extend_from_slice(&third.to_be_bytes());
        }
        out.extend_from_slice(
            format!(
                "{xref_number} 0 obj\n<< /Type /XRef /Size {size} /W [1 4 2] {trailer} /Length {} >>\nstream\n",
                data.len()
            )
            .as_bytes(),
        );
        out.extend_from_slice(&data);
        out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{xref_at}\n%%EOF\n").as_bytes());
        out
    }

    /// A file with a classic cross-reference table of the objects `(number, body)` and the extra entries
    /// `trailer` in its trailer.
    pub(crate) fn file_with_xref_table(objects: &[(u32, Vec<u8>)], trailer: &str) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = BTreeMap::new();
        for (n, body) in objects {
            offsets.insert(*n, out.len());
            out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_at = out.len();
        let size = offsets.keys().max().map_or(1, |m| m + 1);
        out.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
        for n in 0..size {
            let line = match offsets.get(&n) {
                Some(o) => format!("{o:010} 00000 n \n"),
                None => "0000000000 65535 f \n".to_string(),
            };
            out.extend_from_slice(line.as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size {size} {trailer} >>\nstartxref\n{xref_at}\n%%EOF\n").as_bytes(),
        );
        out
    }

    /// The body of a page tree with one page (objects 1 to 3) whose page has `page_extra` in its dictionary.
    pub(crate) fn one_page(page_extra: &str) -> Vec<(u32, Vec<u8>)> {
        vec![
            (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
            (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 100] >>".to_vec()),
            (3, format!("<< /Type /Page /Parent 2 0 R {page_extra} >>").into_bytes()),
        ]
    }

    /// The message of an error, which must be one.
    fn error_of<T>(result: PdfResult<T>) -> String {
        match result {
            Ok(_) => panic!("a malformed file must be an error"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn a_stream_whose_length_is_itself_is_an_error() {
        let mut objects = one_page("/Contents 4 0 R");
        objects.push((4, b"<< /Length 4 0 R >>\nstream\nabc\nendstream".to_vec()));
        let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        let error = error_of(file.object(4));
        assert!(error.contains("cycle"), "{error}");
        // Two streams whose lengths are each other.
        let mut objects = one_page("/Contents 4 0 R");
        objects.push((4, b"<< /Length 5 0 R >>\nstream\nabc\nendstream".to_vec()));
        objects.push((5, b"<< /Length 4 0 R >>\nstream\nabc\nendstream".to_vec()));
        let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        assert!(error_of(file.object(4)).contains("cycle"));
        assert!(error_of(file.object(5)).contains("cycle"));
    }

    #[test]
    fn an_object_stream_whose_length_is_inside_it_is_an_error() {
        // Object 6 (the /Length of the object stream 5) is stored in the object stream 5 itself.
        let inner = b"6 0 12";
        let mut objects = one_page("");
        let mut objstm = b"<< /Type /ObjStm /N 1 /First 4 /Length 6 0 R >>\nstream\n".to_vec();
        objstm.extend_from_slice(inner);
        objstm.extend_from_slice(b"\nendstream");
        objects.push((5, objstm));
        let file = PdfFile::parse(file_with_xref_stream(&objects, &[(6, 5, 0)], 7, "/Root 1 0 R")).unwrap();
        assert!(error_of(file.object(6)).contains("cycle"));
        // The page tree is still read (objects 1 to 3 are not in the object stream).
        assert_eq!(file.page_count().unwrap(), 1);
    }

    #[test]
    fn deeply_nested_values_are_an_error() {
        // A hundred thousand nested arrays (and dictionaries) would overflow the stack of a recursive reader.
        for open in [&b"["[..], b"<< /A "] {
            let mut body = open.repeat(100_000);
            body.extend_from_slice(b"1");
            let mut objects = one_page("/Contents 4 0 R");
            objects.push((4, body));
            let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
            assert!(error_of(file.object(4)).contains("nested too deeply"));
        }
        // In the trailer itself.
        let mut bytes = file_with_xref_table(&one_page(""), "/Root 1 0 R");
        let at = bytes.windows(7).rposition(|w| w == b"trailer").unwrap() + 7;
        bytes.splice(at..at, b"\n<< /X ".repeat(50_000));
        assert!(PdfFile::parse(bytes).is_err());
        // A nesting within the limit is read.
        let mut value = b"[".repeat(MAX_NESTING);
        value.extend(b"]".repeat(MAX_NESTING));
        assert!(Parser::new(&value, 0).value().is_ok());
        let mut value = b"[".repeat(MAX_NESTING + 1);
        value.extend(b"]".repeat(MAX_NESTING + 1));
        assert!(Parser::new(&value, 0).value().is_err());
    }

    #[test]
    fn huge_declared_counts_and_lengths_are_errors_without_allocating() {
        // /N of an object stream far larger than its data.
        let mut objects = one_page("");
        objects.push((
            5,
            b"<< /Type /ObjStm /N 1000000000000000 /First 4 /Length 6 >>\nstream\n6 0 12\nendstream".to_vec(),
        ));
        let file = PdfFile::parse(file_with_xref_stream(&objects, &[(6, 5, 0)], 7, "/Root 1 0 R")).unwrap();
        assert!(error_of(file.object(6)).contains("object stream header"));
        // /First and offsets that overflow.
        let mut objects = one_page("");
        objects.push((
            5,
            [
                &b"<< /Type /ObjStm /N 1 /First 18446744073709551615 /Length 25 >>\nstream\n"[..],
                b"6 18446744073709551615\nendstream",
            ]
            .concat(),
        ));
        let file = PdfFile::parse(file_with_xref_stream(&objects, &[(6, 5, 0)], 7, "/Root 1 0 R")).unwrap();
        assert!(file.object(6).is_err());
        // A stream /Length far beyond the end of the file, and one that overflows the position.
        for length in ["1000000000000", "18446744073709551615", "1e300", "-5"] {
            let mut objects = one_page("/Contents 4 0 R");
            objects.push((4, format!("<< /Length {length} >>\nstream\nabc\nendstream").into_bytes()));
            let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
            // A negative length reads as an empty stream; the others are errors.
            assert_eq!(file.object(4).is_err(), length != "-5", "{length}");
        }
        // /Columns of a predictor far larger than the data, or overflowing.
        for columns in [1_000_000_000_000_i64, i64::MAX] {
            let parms = Value::Dict(vec![
                (b"Predictor".to_vec(), Value::Int(12)),
                (b"Columns".to_vec(), Value::Int(columns)),
                (b"Colors".to_vec(), Value::Int(32)),
                (b"BitsPerComponent".to_vec(), Value::Int(16)),
            ]);
            assert!(unpredict(vec![2, 0, 0, 0], Some(&parms)).is_err(), "{columns}");
        }
        // An empty stream with a predictor is empty.
        let parms = Value::Dict(vec![(b"Predictor".to_vec(), Value::Int(12))]);
        assert_eq!(unpredict(Vec::new(), Some(&parms)).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn object_numbers_that_overflow_are_errors() {
        // A classic subsection starting at the largest number.
        let mut bytes = file_with_xref_table(&one_page(""), "/Root 1 0 R");
        let at = bytes.windows(5).position(|w| w == b"xref\n").unwrap() + 5;
        let end = at + bytes[at..].iter().position(|&b| b == b'\n').unwrap();
        bytes.splice(at..end, b"18446744073709551615 4".iter().copied());
        let error = error_of(PdfFile::parse(bytes));
        assert!(error.contains("object number"), "{error}");
        // A cross-reference stream whose /Index goes past the largest object number.
        let bytes = file_with_xref_stream(&one_page(""), &[], 7, "/Root 1 0 R /Index [4294967295 2]");
        assert!(error_of(PdfFile::parse(bytes)).contains("object number"));
    }

    #[test]
    fn cyclic_or_repeated_page_trees_are_errors() {
        // A /Pages node that lists itself, and one that lists the same child twice in each of many levels
        // (2^64 visits without the check).
        let mut objects = one_page("");
        objects[1] = (2, b"<< /Type /Pages /Kids [2 0 R 3 0 R] /Count 1 >>".to_vec());
        let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        assert!(error_of(file.page_count()).contains("listed twice"));
        assert!(file.page(0).is_err());
        let mut objects = vec![(1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec())];
        for n in 2..66 {
            objects.push((n, format!("<< /Type /Pages /Kids [{0} 0 R {0} 0 R] >>", n + 1).into_bytes()));
        }
        objects.push((66, b"<< /Type /Page >>".to_vec()));
        let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        assert!(error_of(file.page_count()).contains("listed twice"));
        // Two nodes that list each other.
        let objects = vec![
            (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
            (2, b"<< /Type /Pages /Kids [3 0 R] >>".to_vec()),
            (3, b"<< /Type /Pages /Kids [2 0 R] >>".to_vec()),
        ];
        let file = PdfFile::parse(file_with_xref_table(&objects, "/Root 1 0 R")).unwrap();
        assert!(file.page_count().is_err());
    }

    #[test]
    fn wrong_offsets_are_errors() {
        // An object whose offset is past the end of the file, or in the middle of another object.
        let mut bytes = file_with_xref_table(&one_page("/Contents 4 0 R"), "/Root 1 0 R");
        let at = bytes.windows(20).rposition(|w| w.ends_with(b" 00000 n \n")).unwrap();
        bytes.splice(at..at + 10, b"9999999999".iter().copied());
        let file = PdfFile::parse(bytes).unwrap();
        assert!(file.object(3).is_err());
        assert!(file.page(0).is_err());
        let mut bytes = file_with_xref_table(&one_page(""), "/Root 1 0 R");
        let at = bytes.windows(20).rposition(|w| w.ends_with(b" 00000 n \n")).unwrap();
        bytes.splice(at..at + 10, b"0000000003".iter().copied());
        assert!(PdfFile::parse(bytes).unwrap().object(3).is_err());
        // A cross-reference stream entry with the largest offset.
        let mut bytes = file_with_xref_stream(&one_page(""), &[], 7, "/Root 1 0 R");
        let xref_dict = bytes.windows(11).position(|w| w == b"/Type /XRef").unwrap();
        let xref_data = xref_dict + bytes[xref_dict..].windows(7).position(|w| w == b"stream\n").unwrap() + 7;
        // Row of object 3: type 1, offset 0xFFFFFFFF.
        bytes[xref_data + 3 * 7 + 1..xref_data + 3 * 7 + 5].copy_from_slice(&[0xff; 4]);
        assert!(PdfFile::parse(bytes).unwrap().object(3).is_err());
        // startxref past the end of the file, or not a number.
        for startxref in ["99999999999999999999", "-1", "x"] {
            let mut bytes = file_with_xref_table(&one_page(""), "/Root 1 0 R");
            let at = bytes.windows(10).rposition(|w| w == b"startxref\n").unwrap() + 10;
            let end = at + bytes[at..].iter().position(|&b| b == b'\n').unwrap();
            bytes.splice(at..end, startxref.bytes());
            assert!(PdfFile::parse(bytes).is_err(), "{startxref}");
        }
        // Truncated files.
        let bytes = file_with_xref_table(&one_page(""), "/Root 1 0 R");
        for len in [0, 1, 10, bytes.len() / 2, bytes.len() - 8] {
            let _ = PdfFile::parse(bytes[..len].to_vec()).and_then(|f| f.page(0));
        }
    }

    #[test]
    fn every_truncation_and_byte_change_of_a_small_file_reads_without_panicking() {
        // A small fuzz: every prefix of the file, and the file with each byte replaced by a few values, are read
        // (page tree, objects, page contents) without a panic; errors are expected.
        let mut objects = one_page("/Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >>");
        objects.push((4, b"<< /Length 3 >>\nstream\nabc\nendstream".to_vec()));
        objects.push((5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Widths [1 2 [3]] >>".to_vec()));
        let bytes = file_with_xref_table(&objects, "/Root 1 0 R");
        let read = |bytes: Vec<u8>| {
            if let Ok(file) = PdfFile::parse(bytes) {
                for n in 0..8 {
                    let _ = file.object(n);
                }
                if let Ok(page) = file.page(0) {
                    for content in &page.contents {
                        let _ = file.decoded_stream(content);
                    }
                }
            }
        };
        for len in 0..bytes.len() {
            read(bytes[..len].to_vec());
        }
        for i in 0..bytes.len() {
            for b in [b'[', b'<', b'(', b'9', b'R', b' ', 0] {
                let mut changed = bytes.clone();
                changed[i] = b;
                read(changed);
            }
        }
        read(bytes);
    }
}
