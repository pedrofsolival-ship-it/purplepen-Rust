//! A writer of XML text that reproduces `System.Xml.XmlTextWriter` with `Formatting.Indented` and
//! `Namespaces = false`, the output form of `ObjectStore.Save` and `EventDB.Save` (ported later).
//!
//! Reproduced behaviours, all checked against .NET 10: the declaration `<?xml version="1.0"
//! encoding="..."?>`; indentation of 2 spaces per level and `\r\n` line ends (settable); an element without
//! content closes as `<a />` (with a space); text content turns the element into mixed content, so no
//! indentation is added inside it; `WriteFullEndElement` always writes an end tag; escaping of `&`, `<` and `>`
//! in text, additionally `"` and the line breaks (`&#xA;`, `&#xD;`) in attributes, and control characters as
//! `&#x1;`. The writer builds the text in memory; [`XmlTextWriter::to_utf8_bytes`] gives the bytes with the
//! byte order mark of `new XmlTextWriter(path, Encoding.UTF8)`.

use std::fmt;

/// Whether the output is indented (`Formatting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formatting {
    /// No indentation and no line breaks added.
    None,
    /// Elements indented one level per nesting depth.
    Indented,
}

/// The error of a call that would produce an invalid XML document (`InvalidOperationException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlWriterError {
    /// The message.
    pub message: String,
}

impl fmt::Display for XmlWriterError {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for XmlWriterError {}

/// Creates the error for an operation that is not valid in the current state.
fn invalid(token: &str, state: &str) -> XmlWriterError {
    XmlWriterError { message: format!("Token {token} in state {state} would result in an invalid XML document.") }
}

/// An element that has been started and not yet ended.
struct OpenElement {
    /// The element name.
    name: String,
    /// True once text was written in it: no more indentation inside.
    mixed: bool,
}

/// An XML text writer with the behaviour of `XmlTextWriter`.
pub struct XmlTextWriter {
    /// The text written so far.
    out: String,
    /// The encoding named in the declaration (`utf-16` for a `StringWriter`, `utf-8` for files).
    encoding: String,
    /// The formatting.
    formatting: Formatting,
    /// Number of spaces per nesting level.
    indentation: usize,
    /// The line end written by the indentation.
    new_line: String,
    /// The open elements, outermost first.
    stack: Vec<OpenElement>,
    /// True while the start tag of the innermost element is still open, so attributes can be written.
    start_tag_open: bool,
    /// True once anything was written (the root element is then preceded by a line break).
    started: bool,
    /// True once the root element has been closed.
    root_closed: bool,
    /// The name of the file the writer writes to, if any (`BaseStream.Name`).
    base_file_name: Option<String>,
}

impl XmlTextWriter {
    /// Creates a writer that declares the given encoding name (`utf-16` is what a `StringWriter` gives,
    /// `utf-8` what a file with `Encoding.UTF8` gives). Formatting starts as `None`.
    pub fn new(encoding: &str) -> XmlTextWriter {
        XmlTextWriter {
            out: String::new(),
            encoding: encoding.to_string(),
            formatting: Formatting::None,
            indentation: 2,
            new_line: "\r\n".to_string(),
            stack: Vec::new(),
            start_tag_open: false,
            started: false,
            root_closed: false,
            base_file_name: None,
        }
    }

    /// Creates a writer for a file: encoding `utf-8`, and the file name remembered for relative paths
    /// ([`XmlTextWriter::base_file_name`]).
    pub fn for_file(file_name: &str) -> XmlTextWriter {
        let mut writer = XmlTextWriter::new("utf-8");
        writer.base_file_name = Some(file_name.to_string());
        writer
    }

    /// Sets the formatting (`Formatting = ...`).
    pub fn set_formatting(&mut self, formatting: Formatting) {
        self.formatting = formatting;
    }

    /// Sets the number of spaces per level (`Indentation`).
    pub fn set_indentation(&mut self, indentation: usize) {
        self.indentation = indentation;
    }

    /// Sets the line end used by the indentation (`TextWriter.NewLine`); the default is `\r\n`.
    pub fn set_new_line(&mut self, new_line: &str) {
        self.new_line = new_line.to_string();
    }

    /// The name of the file this writer writes to, if it was created for a file (what `Util.GetRelativeFileName`
    /// reads from `BaseStream`).
    pub fn base_file_name(&self) -> Option<&str> {
        self.base_file_name.as_deref()
    }

    /// True when output is indented.
    fn indented(&self) -> bool {
        self.formatting == Formatting::Indented
    }

    /// Writes a line break and the indentation of the current depth.
    fn write_indent(&mut self) {
        self.out.push_str(&self.new_line);
        for _ in 0..(self.stack.len() * self.indentation) {
            self.out.push(' ');
        }
    }

    /// Finishes the start tag of the innermost element, if it is open.
    fn close_start_tag(&mut self) {
        if self.start_tag_open {
            self.out.push('>');
            self.start_tag_open = false;
        }
    }

    /// Writes the XML declaration, with the optional `standalone` value (`WriteStartDocument`).
    pub fn write_start_document(&mut self, standalone: Option<bool>) -> Result<(), XmlWriterError> {
        if self.started {
            return Err(invalid("XmlDeclaration", "Content"));
        }
        self.out.push_str(&format!("<?xml version=\"1.0\" encoding=\"{}\"", self.encoding));
        if let Some(standalone) = standalone {
            self.out.push_str(if standalone { " standalone=\"yes\"" } else { " standalone=\"no\"" });
        }
        self.out.push_str("?>");
        self.started = true;
        Ok(())
    }

    /// Starts an element (`WriteStartElement`).
    pub fn write_start_element(&mut self, name: &str) -> Result<(), XmlWriterError> {
        if self.root_closed {
            return Err(invalid("StartElement", "Epilog"));
        }
        self.close_start_tag();
        let parent_mixed = self.stack.last().is_some_and(|e| e.mixed);
        if self.indented() && self.started && !parent_mixed {
            self.write_indent();
        }
        self.out.push('<');
        self.out.push_str(name);
        // An element inside mixed content is itself mixed: no indentation is added inside it either. This reproduces the
        // legacy `XmlTextWriter` (not `XmlWriter.Create`, which does not propagate); the C# expected file
        // `TestReport_expected.html` (written with `XmlTextWriter`) requires it, so `reports::tests::test_report` fails otherwise.
        self.stack.push(OpenElement { name: name.to_string(), mixed: parent_mixed });
        self.start_tag_open = true;
        self.started = true;
        Ok(())
    }

    /// Writes an attribute of the element just started (`WriteAttributeString`). The value is escaped.
    pub fn write_attribute_string(&mut self, name: &str, value: &str) -> Result<(), XmlWriterError> {
        if !self.start_tag_open {
            return Err(invalid("StartAttribute", "Content"));
        }
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        escape_into(&mut self.out, value, true);
        self.out.push('"');
        Ok(())
    }

    /// Writes text content (`WriteString`). Non-empty text makes the element mixed content.
    pub fn write_string(&mut self, text: &str) -> Result<(), XmlWriterError> {
        if self.stack.is_empty() {
            return Err(invalid("Content", if self.root_closed { "Epilog" } else { "Start" }));
        }
        if text.is_empty() {
            return Ok(());
        }
        self.close_start_tag();
        if let Some(element) = self.stack.last_mut() {
            element.mixed = true;
        }
        escape_into(&mut self.out, text, false);
        Ok(())
    }

    /// Writes an element with only text content (`WriteElementString`); empty text gives `<a />`.
    pub fn write_element_string(&mut self, name: &str, text: &str) -> Result<(), XmlWriterError> {
        self.write_start_element(name)?;
        self.write_string(text)?;
        self.write_end_element()
    }

    /// Writes bytes as base64 text content, on one line (`WriteBase64`).
    pub fn write_base64(&mut self, bytes: &[u8]) -> Result<(), XmlWriterError> {
        self.write_string(&base64_encode(bytes))
    }

    /// Ends the innermost element; an element without content is written as `<a />` (`WriteEndElement`).
    pub fn write_end_element(&mut self) -> Result<(), XmlWriterError> {
        self.end_element(false)
    }

    /// Ends the innermost element with a full end tag even when it is empty (`WriteFullEndElement`).
    pub fn write_full_end_element(&mut self) -> Result<(), XmlWriterError> {
        self.end_element(true)
    }

    /// Common part of the two ways of ending an element.
    fn end_element(&mut self, full: bool) -> Result<(), XmlWriterError> {
        let Some(element) = self.stack.pop() else {
            return Err(invalid("EndElement", "Start"));
        };
        if self.start_tag_open && !full {
            self.out.push_str(" />");
            self.start_tag_open = false;
        } else {
            self.close_start_tag();
            if self.indented() && !element.mixed {
                self.write_indent();
            }
            self.out.push_str("</");
            self.out.push_str(&element.name);
            self.out.push('>');
        }
        if self.stack.is_empty() {
            self.root_closed = true;
        }
        Ok(())
    }

    /// Closes all open elements (`WriteEndDocument`).
    pub fn write_end_document(&mut self) -> Result<(), XmlWriterError> {
        while !self.stack.is_empty() {
            self.write_end_element()?;
        }
        Ok(())
    }

    /// Closes the writer: ends open elements like `Close()` does.
    pub fn close(&mut self) -> Result<(), XmlWriterError> {
        self.write_end_document()
    }

    /// The text written so far.
    pub fn as_str(&self) -> &str {
        &self.out
    }

    /// The text written, consuming the writer (what a `StringWriter` holds).
    pub fn into_string(self) -> String {
        self.out
    }

    /// The UTF-8 bytes of the text, with the byte order mark that `XmlTextWriter(path, Encoding.UTF8)` writes
    /// when `with_bom` is true.
    pub fn to_utf8_bytes(&self, with_bom: bool) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.out.len() + 3);
        if with_bom {
            bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        }
        bytes.extend_from_slice(self.out.as_bytes());
        bytes
    }
}

/// Appends text with the escaping of `XmlTextWriter`. In attributes `"` and the line breaks are also escaped.
fn escape_into(out: &mut String, text: &str, in_attribute: bool) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if in_attribute => out.push_str("&quot;"),
            '\n' if in_attribute => out.push_str("&#xA;"),
            '\r' if in_attribute => out.push_str("&#xD;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {
                out.push_str(&format!("&#x{:X};", c as u32))
            }
            c => out.push(c),
        }
    }
}

/// Standard base64 with padding, on one line.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(chunk.get(1).copied().unwrap_or(0));
        let b2 = u32::from(chunk.get(2).copied().unwrap_or(0));
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(char::from(ALPHABET[((n >> 18) & 63) as usize]));
        out.push(char::from(ALPHABET[((n >> 12) & 63) as usize]));
        out.push(if chunk.len() > 1 { char::from(ALPHABET[((n >> 6) & 63) as usize]) } else { '=' });
        out.push(if chunk.len() > 2 { char::from(ALPHABET[(n & 63) as usize]) } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Makes line ends visible.
    fn vis(s: &str) -> String {
        s.replace("\r\n", "<CRLF>").replace('\n', "<LF>").replace('\r', "<CR>")
    }

    /// An element inside mixed content is not indented, nor are its children (`<strong><u>x</u></strong>` of
    /// `Reports.CreateTestReport`, checked against `TestReport_expected.html`).
    #[test]
    fn children_of_mixed_content_are_not_indented() {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_element("p").unwrap();
        w.write_string("a ").unwrap();
        w.write_start_element("b").unwrap();
        w.write_start_element("u").unwrap();
        w.write_string("x").unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        assert_eq!(w.as_str(), "<p>a <b><u>x</u></b></p>");
    }

    /// The document of the `ObjectStoreTests.Save` test, and the output observed on .NET 10 for the rest.
    #[test]
    fn indentation_and_mixed_content_match_dotnet() {
        let mut w = XmlTextWriter::new("utf-16");
        w.set_formatting(Formatting::Indented);
        w.write_start_document(Some(true)).unwrap();
        w.write_start_element("root").unwrap();
        w.write_start_element("empty").unwrap();
        w.write_end_element().unwrap();
        w.write_start_element("emptyfull").unwrap();
        w.write_full_end_element().unwrap();
        w.write_start_element("mixed").unwrap();
        w.write_string("hi").unwrap();
        w.write_start_element("inner").unwrap();
        w.write_start_element("deep").unwrap();
        w.write_end_element().unwrap();
        w.write_element_string("deep2", "x").unwrap();
        w.write_end_element().unwrap();
        w.write_start_element("i3").unwrap();
        w.write_end_element().unwrap();
        w.write_end_element().unwrap();
        w.write_start_element("after").unwrap();
        w.write_element_string("es", "val").unwrap();
        w.write_element_string("es2", "").unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        w.close().unwrap();
        let expected = concat!(
            "<?xml version=\"1.0\" encoding=\"utf-16\" standalone=\"yes\"?><CRLF>",
            "<root><CRLF>",
            "  <empty /><CRLF>",
            "  <emptyfull><CRLF>",
            "  </emptyfull><CRLF>",
            "  <mixed>hi<inner><deep /><deep2>x</deep2></inner><i3 /></mixed><CRLF>",
            "  <after><CRLF>",
            "    <es>val</es><CRLF>",
            "    <es2 /><CRLF>",
            "  </after><CRLF>",
            "</root>"
        );
        assert_eq!(vis(w.as_str()), expected);
    }

    /// Escaping in text and in attributes, observed on .NET 10.
    #[test]
    fn escaping_matches_dotnet() {
        let mut w = XmlTextWriter::new("utf-8");
        w.set_formatting(Formatting::Indented);
        w.write_start_element("root").unwrap();
        w.write_attribute_string("a", "x&y<z>\"q'r\n\r\n\r\t \u{e9} \u{1} end").unwrap();
        w.write_start_element("t").unwrap();
        w.write_string("a&b<c>d\"e'f\ng\r\nh\ri\tj \u{e9} \u{1} k").unwrap();
        w.write_end_element().unwrap();
        w.write_start_element("b64").unwrap();
        w.write_base64(&[0, 0, 0, 0]).unwrap();
        w.write_end_element().unwrap();
        w.write_start_element("e").unwrap();
        w.write_attribute_string("k", "").unwrap();
        w.write_end_element().unwrap();
        w.write_end_document().unwrap();
        let expected = concat!(
            "<root a=\"x&amp;y&lt;z&gt;&quot;q'r&#xA;&#xD;&#xA;&#xD;\t \u{e9} &#x1; end\"><CRLF>",
            "  <t>a&amp;b&lt;c&gt;d\"e'f<LF>g<CRLF>h<CR>i\tj \u{e9} &#x1; k</t><CRLF>",
            "  <b64>AAAAAA==</b64><CRLF>",
            "  <e k=\"\" /><CRLF>",
            "</root>"
        );
        assert_eq!(vis(w.as_str()), expected);
    }

    /// Without the declaration the output of a file starts with the byte order mark and the root element; invalid
    /// calls are errors.
    #[test]
    fn bytes_and_errors() {
        let mut w = XmlTextWriter::for_file("c:\\x\\out.xml");
        w.set_formatting(Formatting::Indented);
        w.write_start_element("r").unwrap();
        w.write_start_element("e").unwrap();
        w.write_end_element().unwrap();
        w.close().unwrap();
        assert_eq!(w.to_utf8_bytes(true), b"\xEF\xBB\xBF<r>\r\n  <e />\r\n</r>".to_vec());
        assert_eq!(w.base_file_name(), Some("c:\\x\\out.xml"));
        assert!(w.write_start_element("second").is_err());
        let mut w = XmlTextWriter::new("utf-8");
        assert!(w.write_string("x").is_err());
        assert!(w.write_end_element().is_err());
        w.write_start_element("a").unwrap();
        w.write_string("t").unwrap();
        assert!(w.write_attribute_string("k", "v").is_err());
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
    }
}
