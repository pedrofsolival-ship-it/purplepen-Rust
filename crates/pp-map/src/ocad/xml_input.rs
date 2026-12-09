//! A reader of XML files on top of `quick-xml`, shared by the data core (`PurplePenCore/XmlInput.cs`, `XmlTextReader`)
//! and the map model (`MapModel/XmlInput.cs`, `XmlReader` with `IgnoreWhitespace`), with the behaviour of the
//! C# class: see [`XmlInput::set_ignore_whitespace`] for the one setting in which the two differ. The color
//! attribute of the data core lives in `pp_core::xml_input` (it needs `SpecialColor`).
//!
//! Choices that follow `XmlTextReader` with its default settings: the text of the file is not normalized (a
//! `\r\n` in the text stays `\r\n`, a tab in an attribute stays a tab); entity and character references are
//! expanded; the byte order mark and the declared encoding select how the bytes are decoded (UTF-8, UTF-16,
//! ISO-8859-1, US-ASCII and windows-1252 are supported). Differences: a reference to an undeclared entity is an
//! error here (`XmlTextReader` reports an entity reference node); the text of the error messages of
//! malformed XML differs from .NET (the type of error, line and column are kept).

use pp_dotnet::error::DotNetError;
use pp_dotnet::xml_convert;
use quick_xml::events::{BytesStart, Event};
use std::fmt;
use std::io::Cursor;

/// The error raised when the XML of a file has a wrong format (`XmlFileFormatException`). The message includes
/// the file name, line and column when they are known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlFileFormatException {
    /// The message of the exception.
    pub message: String,
}

impl fmt::Display for XmlFileFormatException {
    /// Writes the message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for XmlFileFormatException {}

/// The error raised by the XML parser when the document is not well formed (`XmlException`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlException {
    /// The message of the exception.
    pub message: String,
    /// The line where the problem was found, starting at 1 (0 when unknown).
    pub line_number: usize,
    /// The column where the problem was found, starting at 1 (0 when unknown).
    pub line_position: usize,
}

impl fmt::Display for XmlException {
    /// Writes the message with line and column.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} Line {}, position {}.", self.message, self.line_number, self.line_position)
    }
}

impl std::error::Error for XmlException {}

/// The errors of [`XmlInput`].
#[derive(Debug, Clone, PartialEq)]
pub enum XmlInputError {
    /// The file format is wrong: a missing attribute, an unexpected element, ... (`XmlFileFormatException`).
    FileFormat(XmlFileFormatException),
    /// The XML is not well formed (`XmlException`), or a reader method was used on the wrong kind of node.
    Xml(XmlException),
    /// A number or boolean in an attribute is badly formed (`FormatException`, `OverflowException`).
    Convert(DotNetError),
    /// The file could not be read (`IOException`).
    Io(String),
}

impl fmt::Display for XmlInputError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            XmlInputError::FileFormat(e) => write!(f, "{e}"),
            XmlInputError::Xml(e) => write!(f, "{e}"),
            XmlInputError::Convert(e) => write!(f, "{e}"),
            XmlInputError::Io(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for XmlInputError {}

impl From<DotNetError> for XmlInputError {
    /// A conversion error of a number or boolean.
    fn from(e: DotNetError) -> Self {
        XmlInputError::Convert(e)
    }
}

/// The kind of the current node (`XmlNodeType`, only the kinds that the reader produces).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlNodeType {
    /// No node: before the first read or after the end of the document.
    None,
    /// An element start tag, or an empty element.
    Element,
    /// Text.
    Text,
    /// A CDATA section.
    CData,
    /// A processing instruction.
    ProcessingInstruction,
    /// A comment.
    Comment,
    /// A document type declaration.
    DocumentType,
    /// Text that is only white space.
    Whitespace,
    /// An element end tag.
    EndElement,
    /// The XML declaration.
    XmlDeclaration,
}

/// The current node of the reader.
#[derive(Debug, Clone)]
struct Node {
    /// The kind of node.
    node_type: XmlNodeType,
    /// The qualified name of an element or end element; empty for other nodes.
    name: String,
    /// The text of a text, CDATA or whitespace node.
    value: String,
    /// The attributes of an element, in document order, with expanded values.
    attributes: Vec<(String, String)>,
    /// True for an element written as `<a/>`.
    is_empty_element: bool,
    /// Nesting depth (the root element is 0).
    depth: usize,
    /// Byte offset in the text where the parser reports the position of the node.
    position_offset: usize,
}

impl Node {
    /// The state before the first node and after the last.
    fn none() -> Node {
        Node {
            node_type: XmlNodeType::None,
            name: String::new(),
            value: String::new(),
            attributes: Vec::new(),
            is_empty_element: false,
            depth: 0,
            position_offset: 0,
        }
    }
}

/// What the parser produced, converted to owned data.
enum Raw {
    /// A start tag or an empty element.
    Start { name: String, attributes: Vec<(String, String)>, empty: bool, offset: usize },
    /// An end tag.
    End { name: String, offset: usize },
    /// Text, or a resolved entity or character reference.
    Text { value: String, offset: usize },
    /// A CDATA section.
    CData { value: String, offset: usize },
    /// A comment.
    Comment { offset: usize },
    /// A processing instruction.
    ProcessingInstruction { offset: usize },
    /// The XML declaration.
    Declaration { offset: usize },
    /// A document type declaration.
    DocType { offset: usize },
    /// The end of the document.
    Eof { offset: usize },
}

/// A helper to read XML (`XmlInput`).
pub struct XmlInput {
    /// The file name used in error messages.
    file_name: String,
    /// The decoded text of the document, kept to compute line and column.
    text: String,
    /// The parser.
    reader: quick_xml::Reader<Cursor<Vec<u8>>>,
    /// The parser's buffer.
    buf: Vec<u8>,
    /// A parsed item that was read ahead (to find the end of a run of text).
    lookahead: Option<Raw>,
    /// The names of the open elements.
    stack: Vec<String>,
    /// True once the root element has been seen.
    root_seen: bool,
    /// True once the end of the document was reached.
    at_eof: bool,
    /// The current node.
    node: Node,
    /// Whether whitespace-only text is left out of element content (see [`XmlInput::set_ignore_whitespace`]).
    ignore_whitespace: bool,
}

impl XmlInput {
    /// Creates an `XmlInput` that reads a file (`new XmlInput(filename)`), and moves to the first content
    /// node. The file is read completely and closed at once.
    pub fn from_file(filename: &str) -> Result<XmlInput, XmlInputError> {
        let bytes =
            std::fs::read(filename).map_err(|e| XmlInputError::Io(format!("Could not read file '{filename}': {e}")))?;
        let text = decode_xml_bytes(&bytes)
            .map_err(|message| XmlInputError::Xml(XmlException { message, line_number: 0, line_position: 0 }))?;
        XmlInput::from_decoded(text, filename)
    }

    /// Creates an `XmlInput` that reads the bytes of an XML document (an embedded resource, read like a file:
    /// the encoding is detected as for [`XmlInput::from_file`]); the file name is only used in messages.
    pub fn from_bytes(bytes: &[u8], filename: &str) -> Result<XmlInput, XmlInputError> {
        let text = decode_xml_bytes(bytes)
            .map_err(|message| XmlInputError::Xml(XmlException { message, line_number: 0, line_position: 0 }))?;
        XmlInput::from_decoded(text, filename)
    }

    /// Creates an `XmlInput` that reads XML text (`new XmlInput(TextReader, filename)`); the file name is only
    /// used in messages. Moves to the first content node. A declared encoding is ignored, as for a `TextReader`.
    pub fn from_text(text: &str, filename: &str) -> Result<XmlInput, XmlInputError> {
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        XmlInput::from_decoded(text.to_string(), filename)
    }

    /// Common part of the constructors.
    fn from_decoded(text: String, filename: &str) -> Result<XmlInput, XmlInputError> {
        let mut reader = quick_xml::Reader::from_reader(Cursor::new(text.clone().into_bytes()));
        reader.config_mut().check_end_names = true;
        let mut input = XmlInput {
            file_name: filename.to_string(),
            text,
            reader,
            buf: Vec::new(),
            lookahead: None,
            stack: Vec::new(),
            root_seen: false,
            at_eof: false,
            node: Node::none(),
            ignore_whitespace: false,
        };
        input.move_to_content()?;
        Ok(input)
    }

    /// Sets whether whitespace-only text is left out of the content read by [`XmlInput::get_content_string`].
    /// The default (false) is the `XmlTextReader` of the data core; the map model reads with an `XmlReader`
    /// with `IgnoreWhitespace = true` (`XmlInput.GetSettings` of `MapModel/XmlInput.cs`), so its callers set it
    /// to true: a `text` element that holds only a tab then gives "" (found by batch 11b in an OpenMapper text
    /// object).
    pub fn set_ignore_whitespace(&mut self, ignore: bool) {
        self.ignore_whitespace = ignore;
    }

    /// The file name (`FileName`).
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Finishes with the input and releases it (`Dispose`). The file was already closed when it was read.
    pub fn dispose(self) {}

    /// The name of the current element or end element, empty for other nodes (`Name`).
    pub fn name(&self) -> &str {
        &self.node.name
    }

    /// The kind of the current node (`Reader.NodeType`).
    pub fn node_type(&self) -> XmlNodeType {
        self.node.node_type
    }

    /// True when the current node is an element written as `<a/>` (`Reader.IsEmptyElement`).
    pub fn is_empty_element(&self) -> bool {
        self.node.is_empty_element
    }

    /// The nesting depth of the current node, 0 for the root element (`Reader.Depth`).
    pub fn depth(&self) -> usize {
        self.node.depth
    }

    /// The line of the current node, starting at 1 (`Reader.LineNumber`).
    pub fn line_number(&self) -> usize {
        self.position().0
    }

    /// The column of the current node, starting at 1 (`Reader.LinePosition`).
    pub fn line_position(&self) -> usize {
        self.position().1
    }

    /// Line and column of the current node.
    fn position(&self) -> (usize, usize) {
        line_and_column(&self.text, self.node.position_offset)
    }

    /// Creates the error that says the file format was wrong, with the file name, line and column
    /// (`BadXml`). The caller returns it: `return Err(xmlinput.bad_xml("Missing attribute 'x'"))`.
    pub fn bad_xml(&self, message: &str) -> XmlInputError {
        let (line, column) = self.position();
        XmlInputError::FileFormat(XmlFileFormatException {
            message: format!(
                "File format error in file '{}'\r\nat line {line}, column {column}:\r\n{message}",
                self.file_name
            ),
        })
    }

    /// Creates an `XmlException` for a parser problem at a byte offset.
    fn xml_error(&self, message: impl Into<String>, offset: usize) -> XmlInputError {
        let (line_number, line_position) = line_and_column(&self.text, offset);
        XmlInputError::Xml(XmlException { message: message.into(), line_number, line_position })
    }

    /// Takes the next item from the parser.
    fn pull(&mut self) -> Result<Raw, XmlInputError> {
        if let Some(raw) = self.lookahead.take() {
            return Ok(raw);
        }
        self.buf.clear();
        let offset = usize::try_from(self.reader.buffer_position()).unwrap_or(usize::MAX);
        let converted = match self.reader.read_event_into(&mut self.buf) {
            Ok(event) => convert_event(event, offset),
            Err(e) => Err(e.to_string()),
        };
        converted.map_err(|message| self.xml_error(message, offset))
    }

    /// Reads the next node of any kind (`Reader.Read`); false at the end of the document.
    fn read_node(&mut self) -> Result<bool, XmlInputError> {
        if self.at_eof {
            return Ok(false);
        }
        let raw = self.pull()?;
        match raw {
            Raw::Text { value, offset } => {
                let mut text = value;
                loop {
                    let next = self.pull()?;
                    match next {
                        Raw::Text { value, .. } => text.push_str(&value),
                        other => {
                            self.lookahead = Some(other);
                            break;
                        }
                    }
                }
                let whitespace = text.chars().all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
                if self.stack.is_empty() && !whitespace {
                    return Err(self.xml_error("Data at the root level is invalid.", offset));
                }
                self.node = Node {
                    node_type: if whitespace { XmlNodeType::Whitespace } else { XmlNodeType::Text },
                    name: String::new(),
                    value: text,
                    attributes: Vec::new(),
                    is_empty_element: false,
                    depth: self.stack.len(),
                    position_offset: offset,
                };
            }
            Raw::CData { value, offset } => {
                if self.stack.is_empty() {
                    return Err(self.xml_error("Data at the root level is invalid.", offset));
                }
                self.node = Node {
                    node_type: XmlNodeType::CData,
                    name: String::new(),
                    value,
                    attributes: Vec::new(),
                    is_empty_element: false,
                    depth: self.stack.len(),
                    position_offset: offset + 9,
                };
            }
            Raw::Start { name, attributes, empty, offset } => {
                if self.stack.is_empty() {
                    if self.root_seen {
                        return Err(self.xml_error("There are multiple root elements.", offset));
                    }
                    self.root_seen = true;
                }
                let depth = self.stack.len();
                if !empty {
                    self.stack.push(name.clone());
                }
                self.node = Node {
                    node_type: XmlNodeType::Element,
                    name,
                    value: String::new(),
                    attributes,
                    is_empty_element: empty,
                    depth,
                    position_offset: offset + 1,
                };
            }
            Raw::End { name, offset } => {
                match self.stack.pop() {
                    Some(open) if open == name => {}
                    Some(open) => {
                        return Err(self.xml_error(
                            format!("The '{open}' start tag does not match the end tag of '{name}'."),
                            offset,
                        ));
                    }
                    None => return Err(self.xml_error("Data at the root level is invalid.", offset)),
                }
                self.node = Node {
                    node_type: XmlNodeType::EndElement,
                    name,
                    value: String::new(),
                    attributes: Vec::new(),
                    is_empty_element: false,
                    depth: self.stack.len(),
                    position_offset: offset + 2,
                };
            }
            Raw::Comment { offset } => self.set_simple(XmlNodeType::Comment, offset + 4),
            Raw::ProcessingInstruction { offset } => self.set_simple(XmlNodeType::ProcessingInstruction, offset + 2),
            Raw::Declaration { offset } => self.set_simple(XmlNodeType::XmlDeclaration, offset + 2),
            Raw::DocType { offset } => self.set_simple(XmlNodeType::DocumentType, offset + 2),
            Raw::Eof { offset } => {
                self.at_eof = true;
                self.node = Node::none();
                self.node.position_offset = offset;
                if let Some(open) = self.stack.last() {
                    return Err(self.xml_error(
                        format!("Unexpected end of file has occurred. The following elements are not closed: {open}."),
                        offset,
                    ));
                }
                if !self.root_seen {
                    return Err(self.xml_error("Root element is missing.", offset));
                }
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Sets a node that has no name or value.
    fn set_simple(&mut self, node_type: XmlNodeType, position_offset: usize) {
        self.node = Node {
            node_type,
            name: String::new(),
            value: String::new(),
            attributes: Vec::new(),
            is_empty_element: false,
            depth: self.stack.len(),
            position_offset,
        };
    }

    /// Reads to the next content node: skips the declaration, comments, processing instructions and white
    /// space (`MoveToContent`). Returns the type of the node it stops on.
    pub fn move_to_content(&mut self) -> Result<XmlNodeType, XmlInputError> {
        loop {
            match self.node.node_type {
                XmlNodeType::Element | XmlNodeType::EndElement | XmlNodeType::CData | XmlNodeType::Text => {
                    return Ok(self.node.node_type);
                }
                _ => {}
            }
            if !self.read_node()? {
                return Ok(self.node.node_type);
            }
        }
    }

    /// Reads to the next content node (`Read`); false at the end of the document.
    pub fn read(&mut self) -> Result<bool, XmlInputError> {
        let more = self.read_node()?;
        if more {
            self.move_to_content()?;
        }
        Ok(more)
    }

    /// Skips the children of the current node and moves to the next content node (`Skip`): past the end tag
    /// of the current element, or just on to the next node for other kinds of node.
    pub fn skip(&mut self) -> Result<(), XmlInputError> {
        self.skip_subtree()?;
        self.move_to_content()?;
        Ok(())
    }

    /// `XmlReader.Skip`: does nothing before the first node and after the last.
    fn skip_subtree(&mut self) -> Result<(), XmlInputError> {
        if self.at_eof || (self.node.node_type == XmlNodeType::None && !self.root_seen) {
            return Ok(());
        }
        if self.node.node_type == XmlNodeType::Element && !self.node.is_empty_element {
            let depth = self.node.depth;
            while self.read_node()? && depth < self.node.depth {}
            if self.node.node_type == XmlNodeType::EndElement {
                self.read_node()?;
            }
        } else {
            self.read_node()?;
        }
        Ok(())
    }

    /// Reads the text of the current element, or of the text node it is on, up to the next markup
    /// (`Reader.ReadString`).
    pub fn read_string(&mut self) -> Result<String, XmlInputError> {
        if self.at_eof {
            return Ok(String::new());
        }
        if self.node.node_type == XmlNodeType::Element {
            if self.node.is_empty_element {
                return Ok(String::new());
            }
            if !self.read_node()? {
                return Err(self.xml_error("Invalid operation.", self.node.position_offset));
            }
            if self.node.node_type == XmlNodeType::EndElement {
                return Ok(String::new());
            }
        }
        let mut result = String::new();
        while matches!(self.node.node_type, XmlNodeType::Text | XmlNodeType::CData | XmlNodeType::Whitespace) {
            result.push_str(&self.node.value);
            if !self.read_node()? {
                break;
            }
        }
        Ok(result)
    }

    /// Checks that the current node is an element with the given name (`CheckElement`); otherwise the
    /// `XmlFileFormatException` error.
    pub fn check_element(&self, element_name: &str) -> Result<(), XmlInputError> {
        if self.node.node_type != XmlNodeType::Element || self.node.name != element_name {
            return Err(self.bad_xml(&format!("Unexpected item '{}'; expected '{}'", self.node.name, element_name)));
        }
        Ok(())
    }

    /// The value of an attribute of the current element, or `None` (`Reader.GetAttribute`).
    fn attribute(&self, name: &str) -> Option<&str> {
        if self.node.node_type != XmlNodeType::Element {
            return None;
        }
        self.node.attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// The value of an attribute when present and not empty.
    fn attribute_or_none(&self, name: &str) -> Option<String> {
        match self.attribute(name) {
            Some(value) if !value.is_empty() => Some(value.to_string()),
            _ => None,
        }
    }

    /// The value of a required attribute, or the missing attribute error.
    fn required_attribute(&self, name: &str) -> Result<String, XmlInputError> {
        self.attribute_or_none(name).ok_or_else(|| self.bad_xml(&format!("Missing attribute '{name}'")))
    }

    /// Gets an optional string attribute; the default when missing or empty (`GetAttributeString(name, defValue)`).
    pub fn get_attribute_string_or(&self, name: &str, def_value: &str) -> String {
        self.attribute_or_none(name).unwrap_or_else(|| def_value.to_string())
    }

    /// Gets a required string attribute (`GetAttributeString(name)`); missing or empty is a format error.
    pub fn get_attribute_string(&self, name: &str) -> Result<String, XmlInputError> {
        self.required_attribute(name)
    }

    /// Gets an optional float attribute (`GetAttributeFloat(name, defValue)`).
    pub fn get_attribute_float_or(&self, name: &str, def_value: f32) -> Result<f32, XmlInputError> {
        match self.attribute_or_none(name) {
            Some(value) => Ok(xml_convert::to_single(&value)?),
            None => Ok(def_value),
        }
    }

    /// Gets a required float attribute (`GetAttributeFloat(name)`).
    pub fn get_attribute_float(&self, name: &str) -> Result<f32, XmlInputError> {
        Ok(xml_convert::to_single(&self.required_attribute(name)?)?)
    }

    /// Gets an optional string attribute; `None` when missing or empty (`GetAttributeString(name, null)`).
    pub fn get_attribute_string_option(&self, name: &str) -> Option<String> {
        self.attribute_or_none(name)
    }

    /// Gets an optional double attribute (`GetAttributeDouble(name, defValue)`).
    pub fn get_attribute_double_or(&self, name: &str, def_value: f64) -> Result<f64, XmlInputError> {
        match self.attribute_or_none(name) {
            Some(value) => Ok(xml_convert::to_double(&value)?),
            None => Ok(def_value),
        }
    }

    /// Gets a required double attribute (`GetAttributeDouble(name)`).
    pub fn get_attribute_double(&self, name: &str) -> Result<f64, XmlInputError> {
        Ok(xml_convert::to_double(&self.required_attribute(name)?)?)
    }

    /// Reads past the next end element of the current level (`ReadPastEndElement`): reads until an end
    /// element node, then moves beyond it. Stops without error at the end of the document, where the C# loop
    /// would never end.
    pub fn read_past_end_element(&mut self) -> Result<(), XmlInputError> {
        while self.node.node_type != XmlNodeType::EndElement {
            if !self.read()? {
                return Ok(());
            }
        }
        self.read()?;
        Ok(())
    }

    /// Gets an optional int attribute (`GetAttributeInt(name, defValue)`).
    pub fn get_attribute_int_or(&self, name: &str, def_value: i32) -> Result<i32, XmlInputError> {
        match self.attribute_or_none(name) {
            Some(value) => Ok(xml_convert::to_int32(&value)?),
            None => Ok(def_value),
        }
    }

    /// Gets a required int attribute (`GetAttributeInt(name)`).
    pub fn get_attribute_int(&self, name: &str) -> Result<i32, XmlInputError> {
        Ok(xml_convert::to_int32(&self.required_attribute(name)?)?)
    }

    /// Gets an optional bool attribute (`GetAttributeBool(name, defValue)`).
    pub fn get_attribute_bool_or(&self, name: &str, def_value: bool) -> Result<bool, XmlInputError> {
        match self.attribute_or_none(name) {
            Some(value) => Ok(xml_convert::to_boolean(&value)?),
            None => Ok(def_value),
        }
    }

    /// Gets a required bool attribute (`GetAttributeBool(name)`).
    pub fn get_attribute_bool(&self, name: &str) -> Result<bool, XmlInputError> {
        Ok(xml_convert::to_boolean(&self.required_attribute(name)?)?)
    }

    /// Gets the content of the current element as a string and moves past its end tag (`GetContentString`,
    /// `ReadElementContentAsString`). An element that contains child elements is an error. Whitespace-only text
    /// is left out when [`XmlInput::set_ignore_whitespace`] is on.
    pub fn get_content_string(&mut self) -> Result<String, XmlInputError> {
        if self.node.node_type != XmlNodeType::Element {
            return Err(self.xml_error(
                format!("'{:?}' is an invalid XmlNodeType.", self.node.node_type),
                self.node.position_offset,
            ));
        }
        let was_empty = self.node.is_empty_element;
        self.read_node()?;
        if was_empty {
            return Ok(String::new());
        }
        let mut value = String::new();
        loop {
            match self.node.node_type {
                XmlNodeType::Text | XmlNodeType::CData => {
                    value.push_str(&self.node.value);
                    self.read_node()?;
                }
                XmlNodeType::Whitespace => {
                    if !self.ignore_whitespace {
                        value.push_str(&self.node.value);
                    }
                    self.read_node()?;
                }
                XmlNodeType::Comment | XmlNodeType::ProcessingInstruction => {
                    self.read_node()?;
                }
                _ => break,
            }
        }
        if self.node.node_type != XmlNodeType::EndElement {
            return Err(self.xml_error(
                format!("'{:?}' is an invalid XmlNodeType.", self.node.node_type),
                self.node.position_offset,
            ));
        }
        self.read_node()?;
        Ok(value)
    }

    /// Gets the content of the current element decoded from base64 and moves past its end tag
    /// (`GetContentBase64`, `ReadElementContentAsBase64`).
    pub fn get_content_base64(&mut self) -> Result<Vec<u8>, XmlInputError> {
        let text = self.get_content_string()?;
        base64_decode(&text)
            .ok_or_else(|| self.xml_error("The content of the element is not valid base64.", self.node.position_offset))
    }

    /// Searches for an element with one of the given names. If found, true is returned and the reader is on
    /// that sub-element's start tag. If not found before the end of this element, false is returned and the
    /// reader is just beyond the end tag. `first` is true on the first call, when the reader is on the
    /// parent element (`FindSubElement`).
    pub fn find_sub_element(&mut self, first: bool, names: &[&str]) -> Result<bool, XmlInputError> {
        if first {
            if self.node.is_empty_element {
                self.read()?;
                return Ok(false);
            }
            if !self.read()? {
                return Ok(false);
            }
        }
        loop {
            match self.node.node_type {
                XmlNodeType::EndElement => {
                    self.read()?;
                    return Ok(false);
                }
                XmlNodeType::Element => {
                    if names.contains(&self.node.name.as_str()) {
                        return Ok(true);
                    }
                    self.skip()?;
                }
                _ => {
                    if !self.read()? {
                        return Ok(false);
                    }
                }
            }
        }
    }
}

/// Converts a parser event to owned data. `Err` carries the message of a problem.
fn convert_event(event: Event<'_>, offset: usize) -> Result<Raw, String> {
    match event {
        Event::Start(e) => convert_start(&e, false, offset),
        Event::Empty(e) => convert_start(&e, true, offset),
        other => convert_other(other, offset),
    }
}

/// Converts a start tag or an empty element, expanding the references in the attribute values and rejecting
/// duplicate attribute names.
fn convert_start(e: &BytesStart<'_>, empty: bool, offset: usize) -> Result<Raw, String> {
    let qname = e.name();
    let name: &str = qname.as_ref();
    let mut attributes: Vec<(String, String)> = Vec::new();
    for attribute in e.attributes() {
        let attribute = attribute.map_err(|err| err.to_string())?;
        let key: &str = attribute.key.as_ref();
        if attributes.iter().any(|(k, _)| k == key) {
            return Err(format!("'{key}' is a duplicate attribute name."));
        }
        attributes.push((key.to_string(), unescape_attribute(&attribute.value)?));
    }
    Ok(Raw::Start { name: name.to_string(), attributes, empty, offset })
}

/// Converts the events that are not start tags.
fn convert_other(event: Event<'_>, offset: usize) -> Result<Raw, String> {
    match event {
        Event::End(e) => {
            let qname = e.name();
            let name: &str = qname.as_ref();
            Ok(Raw::End { name: name.to_string(), offset })
        }
        Event::Text(t) => Ok(Raw::Text { value: t.to_string(), offset }),
        Event::CData(c) => Ok(Raw::CData { value: c.to_string(), offset }),
        Event::Comment(_) => Ok(Raw::Comment { offset }),
        Event::Decl(_) => Ok(Raw::Declaration { offset }),
        Event::PI(_) => Ok(Raw::ProcessingInstruction { offset }),
        Event::DocType(_) => Ok(Raw::DocType { offset }),
        Event::GeneralRef(r) => {
            let content: &str = &r;
            Ok(Raw::Text { value: resolve_reference(content)?, offset })
        }
        Event::Eof => Ok(Raw::Eof { offset }),
        Event::Start(_) | Event::Empty(_) => Err("unexpected start tag".to_string()),
    }
}

/// Resolves the name between `&` and `;`: the five predefined entities and decimal and hexadecimal character
/// references.
pub fn resolve_reference(content: &str) -> Result<String, String> {
    if let Some(number) = content.strip_prefix('#') {
        let code = match number.strip_prefix('x') {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse::<u32>(),
        };
        return match code.ok().and_then(char::from_u32) {
            Some(c) if c != '\0' => Ok(c.to_string()),
            _ => Err(format!("'{content}' is an invalid character reference.")),
        };
    }
    match content {
        "lt" => Ok("<".to_string()),
        "gt" => Ok(">".to_string()),
        "amp" => Ok("&".to_string()),
        "quot" => Ok("\"".to_string()),
        "apos" => Ok("'".to_string()),
        _ => Err(format!("Reference to undeclared entity '{content}'.")),
    }
}

/// Expands the references in the raw value of an attribute.
pub fn unescape_attribute(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find(';') else {
            return Err("An attribute value contains a '&' that is not a reference.".to_string());
        };
        out.push_str(&resolve_reference(&after[..end])?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Line and column (both from 1) of a byte offset; `\n`, `\r\n` and `\r` each end a line, columns count
/// characters.
fn line_and_column(text: &str, offset: usize) -> (usize, usize) {
    let end = offset.min(text.len());
    let mut line = 1;
    let mut column = 1;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if index >= end {
            break;
        }
        if c == '\r' {
            if let Some(&(_, '\n')) = chars.peek() {
                chars.next();
            }
            line += 1;
            column = 1;
        } else if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

/// Decodes the bytes of an XML file to text, using the byte order mark or the declared encoding.
pub fn decode_xml_bytes(bytes: &[u8]) -> Result<String, String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(rest).into_owned());
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return Ok(decode_utf16(rest, true));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return Ok(decode_utf16(rest, false));
    }
    if bytes.starts_with(&[b'<', 0, b'?', 0]) {
        return Ok(decode_utf16(bytes, true));
    }
    if bytes.starts_with(&[0, b'<', 0, b'?']) {
        return Ok(decode_utf16(bytes, false));
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(256)]).to_ascii_lowercase();
    let declared = head.find("encoding").and_then(|i| head[i + 8..].trim_start().strip_prefix('=')).and_then(|s| {
        let s = s.trim_start();
        let quote = s.chars().next().filter(|&q| q == '"' || q == '\'')?;
        let inner = &s[1..];
        inner.find(quote).map(|end| inner[..end].to_string())
    });
    match declared.as_deref() {
        None | Some("utf-8") | Some("utf8") => Ok(String::from_utf8_lossy(bytes).into_owned()),
        Some("iso-8859-1") | Some("latin1") | Some("us-ascii") | Some("ascii") => {
            Ok(bytes.iter().map(|&b| char::from(b)).collect())
        }
        Some("windows-1252") | Some("cp1252") => Ok(bytes.iter().map(|&b| windows_1252(b)).collect()),
        Some(other) => Err(format!("System does not support '{other}' encoding.")),
    }
}

/// Decodes UTF-16 bytes.
fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|pair| {
        if little_endian { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) }
    });
    char::decode_utf16(units).map(|r| r.unwrap_or('\u{FFFD}')).collect()
}

/// The character of a windows-1252 byte.
fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}',
        '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}',
        '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}',
        '\u{153}', '\u{9D}', '\u{17E}', '\u{178}',
    ];
    if (0x80..0xA0).contains(&b) { HIGH[usize::from(b - 0x80)] } else { char::from(b) }
}

/// Decodes base64, ignoring white space; `None` for characters outside the alphabet or a bad length.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut accumulator: u32 = 0;
    let mut bits = 0;
    let mut padding = 0;
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        let value = match c {
            'A'..='Z' => u32::from(c) - u32::from('A'),
            'a'..='z' => u32::from(c) - u32::from('a') + 26,
            '0'..='9' => u32::from(c) - u32::from('0') + 52,
            '+' => 62,
            '/' => 63,
            '=' => {
                padding += 1;
                continue;
            }
            _ => return None,
        };
        if padding > 0 {
            return None;
        }
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from((accumulator >> bits) & 0xFF).ok()?);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The structure of `xmlinput.xml` as the `Read1` test of `XmlInputTests` reads it.
    const SAMPLE: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<rootsym>\n\t<!-- This is a comment -->\n\t<fiddle x=\"foo\" y=\"1\" z=\"false\"></fiddle>\n\t<faddle x=\"3.4\" q=\"\">\n\t\t<zing>This is the zing</zing>\n\t\t<ziddle>\n\t\t\tThis is ziddle.\n\t\t</ziddle>\n\t\t<zang r=\"1\" z=\"froogle\"/>\n\t\t<!-- This is a comment -->\n\t\t<zung>\n\t\t\t<!-- comment -->\n\t\t\t<diddle/>\n\t\t</zung>\n\t\t<zang r=\"1\" z=\"froogle\" q=\"12\">This is zang.</zang>\n\t</faddle>\n</rootsym>";

    /// The `Read1` test.
    #[test]
    fn read1_of_xml_input_tests() {
        let mut x = XmlInput::from_text(SAMPLE, "xmlinput.xml").unwrap();
        x.check_element("rootsym").unwrap();
        assert!(matches!(x.check_element("fiddle"), Err(XmlInputError::FileFormat(_))));
        assert!(x.read().unwrap());
        x.check_element("fiddle").unwrap();
        assert_eq!(x.get_attribute_int("y").unwrap(), 1);
        assert!(!x.get_attribute_bool("z").unwrap());
        assert_eq!(x.get_attribute_string("x").unwrap(), "foo");
        x.skip().unwrap();

        x.check_element("faddle").unwrap();
        assert_eq!(x.get_attribute_float("x").unwrap(), 3.4);
        assert!(matches!(x.get_attribute_string("q"), Err(XmlInputError::FileFormat(_))));

        let mut i = 0;
        let mut first = true;
        while x.find_sub_element(first, &["hello", "zung", "zang", "zing"]).unwrap() {
            i += 1;
            first = false;
            match x.name() {
                "zing" => {
                    assert_eq!(x.get_attribute_int_or("why", 5).unwrap(), 5);
                    assert!(x.get_attribute_bool_or("why", true).unwrap());
                    assert_eq!(x.get_attribute_float_or("why", 5.7).unwrap(), 5.7);
                    assert_eq!(x.get_attribute_string_or("why", "Whazzzle"), "Whazzzle");
                    assert_eq!(x.get_content_string().unwrap(), "This is the zing");
                }
                "zang" => {
                    assert!(x.get_attribute_bool("r").unwrap());
                    assert!(x.get_attribute_bool("z").is_err());
                    x.skip().unwrap();
                }
                "zung" => {
                    x.read().unwrap();
                    x.check_element("diddle").unwrap();
                    x.skip().unwrap();
                    x.skip().unwrap();
                }
                other => panic!("shouldn't get here: {other}"),
            }
        }
        assert_eq!(i, 4);
    }

    /// The `TextReader` test, and positions in error messages.
    #[test]
    fn text_reader_and_error_message() {
        let input = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<rootsym>\r\n\t<!-- This is a comment -->\r\n\t<fiddle x=\"foo\" y=\"1\" z=\"false\"></fiddle>\r\n</rootsym>";
        let mut x = XmlInput::from_text(input, "teststring").unwrap();
        x.check_element("rootsym").unwrap();
        assert_eq!((x.line_number(), x.line_position()), (2, 2));
        x.read().unwrap();
        x.check_element("fiddle").unwrap();
        assert_eq!((x.line_number(), x.line_position()), (4, 3));
        assert_eq!(x.get_attribute_int("y").unwrap(), 1);
        assert_eq!(x.get_attribute_string("x").unwrap(), "foo");
        x.skip().unwrap();
        let error = x.check_element("other").unwrap_err();
        assert_eq!(
            error.to_string(),
            "File format error in file 'teststring'\r\nat line 5, column 3:\r\nUnexpected item 'rootsym'; expected 'other'"
        );
    }

    /// Node types, positions and text details, as observed with `XmlTextReader` on .NET 10.
    #[test]
    fn nodes_positions_and_text() {
        let xml = "<?xml version=\"1.0\"?>\r\n<root a=\"1\">\r\n  <!-- c -->\n  <e x=\"y\"  z=\"2\" />\r  <f>text &amp; more<![CDATA[cd]]></f>\n\t<g></g>\n</root>";
        let mut x = XmlInput::from_text(xml, "f").unwrap();
        assert_eq!((x.node_type(), x.name(), x.line_number(), x.line_position()), (XmlNodeType::Element, "root", 2, 2));
        x.read().unwrap();
        assert_eq!(
            (x.node_type(), x.name(), x.is_empty_element(), x.line_number(), x.line_position(), x.depth()),
            (XmlNodeType::Element, "e", true, 4, 4, 1)
        );
        x.read().unwrap();
        assert_eq!((x.name(), x.line_number(), x.line_position()), ("f", 5, 4));
        assert_eq!(x.get_content_string().unwrap(), "text & morecd");
        // The reader is left on the node after the end tag, which here is white space.
        assert_eq!(x.node_type(), XmlNodeType::Whitespace);
        x.move_to_content().unwrap();
        assert_eq!((x.node_type(), x.name()), (XmlNodeType::Element, "g"));
        assert_eq!(x.get_content_string().unwrap(), "");
        x.move_to_content().unwrap();
        assert_eq!(
            (x.node_type(), x.name(), x.line_number(), x.line_position()),
            (XmlNodeType::EndElement, "root", 7, 3)
        );
        assert!(!x.read().unwrap());
        assert_eq!(x.node_type(), XmlNodeType::None);

        // Text keeps its line breaks, attributes keep tabs and expand references.
        let mut x =
            XmlInput::from_text("<a x=\"p\tq&#10;r&amp;&lt;&gt;&quot;&apos;\">t\r\nu\rv\n&#13;&#10;</a>", "f").unwrap();
        assert_eq!(x.get_attribute_string("x").unwrap(), "p\tq\nr&<>\"'");
        assert_eq!(x.get_content_string().unwrap(), "t\r\nu\rv\n\r\n");
    }

    /// `ReadString`, `ReadElementContentAsString` on mixed content, base64.
    #[test]
    fn strings_and_base64() {
        let mut x =
            XmlInput::from_text("<a><b>old style text</b><c> <!--c--> x </c><d>AAEC Aw==</d><e><f/></e></a>", "f")
                .unwrap();
        x.read().unwrap();
        x.read().unwrap(); // on the text of b
        assert_eq!(x.node_type(), XmlNodeType::Text);
        assert_eq!(x.read_string().unwrap(), "old style text");
        assert_eq!(x.node_type(), XmlNodeType::EndElement);
        x.skip().unwrap();
        assert_eq!(x.name(), "c");
        assert_eq!(x.get_content_string().unwrap(), "  x ");
        assert_eq!(x.name(), "d");
        assert_eq!(x.get_content_base64().unwrap(), vec![0, 1, 2, 3]);
        assert_eq!(x.name(), "e");
        assert!(matches!(x.get_content_string(), Err(XmlInputError::Xml(_))));
    }

    /// Ill-formed documents are `XmlException` errors.
    #[test]
    fn malformed_documents() {
        for bad in [
            "<a><b></a>",
            "<a x=\"1\" x=\"2\"/>",
            "<a",
            "",
            "text",
            "<a/><b/>",
            "<a x=1/>",
            "<a>&unk;</a>",
            "<a>x</a>y",
        ] {
            let result = XmlInput::from_text(bad, "f").and_then(|mut x| {
                while x.read()? {}
                Ok(())
            });
            assert!(matches!(result, Err(XmlInputError::Xml(_))), "document {bad:?}: {result:?}");
        }
        let ok = XmlInput::from_text("<a>&#1;</a>", "f");
        assert!(ok.is_ok());
    }

    /// Reading a file with a byte order mark and one with a declared Latin-1 encoding; the file is released.
    #[test]
    fn files_and_encodings() {
        let dir = std::env::temp_dir().join(format!("pp-core-xml-input-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let utf8 = dir.join("utf8.xml");
        std::fs::write(&utf8, b"\xEF\xBB\xBF<?xml version=\"1.0\" encoding=\"utf-8\"?><r a=\"\xC3\xA9\">\xC3\xA9</r>")
            .unwrap();
        let latin1 = dir.join("latin1.xml");
        std::fs::write(&latin1, b"<?xml version=\"1.0\" encoding=\"iso-8859-1\"?><r>\xE9</r>").unwrap();
        let utf16 = dir.join("utf16.xml");
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "<r>\u{e9}</r>".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        std::fs::write(&utf16, bytes).unwrap();

        let mut x = XmlInput::from_file(utf8.to_str().unwrap()).unwrap();
        x.check_element("r").unwrap();
        assert_eq!(x.get_attribute_string("a").unwrap(), "\u{e9}");
        assert_eq!(x.file_name(), utf8.to_str().unwrap());
        assert_eq!(x.get_content_string().unwrap(), "\u{e9}");
        x.dispose();
        let mut x = XmlInput::from_file(latin1.to_str().unwrap()).unwrap();
        assert_eq!(x.get_content_string().unwrap(), "\u{e9}");
        let mut x = XmlInput::from_file(utf16.to_str().unwrap()).unwrap();
        assert_eq!(x.get_content_string().unwrap(), "\u{e9}");
        // The file is closed after reading, so it can be deleted at once (the CloseFile test).
        std::fs::remove_file(&utf8).unwrap();
        assert!(matches!(XmlInput::from_file(dir.join("missing.xml").to_str().unwrap()), Err(XmlInputError::Io(_))));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whitespace-only content: kept by default (`XmlTextReader`), left out with `set_ignore_whitespace`
    /// (`XmlReader` with `IgnoreWhitespace` of the map model).
    #[test]
    fn ignore_whitespace_in_content() {
        let mut x = XmlInput::from_text("<a><t>\t</t><u> x </u></a>", "f").unwrap();
        x.read().unwrap();
        assert_eq!(x.get_content_string().unwrap(), "\t");
        let mut x = XmlInput::from_text("<a><t>\t</t><u> x </u></a>", "f").unwrap();
        x.set_ignore_whitespace(true);
        x.read().unwrap();
        assert_eq!(x.get_content_string().unwrap(), "");
        assert_eq!(x.get_content_string().unwrap(), " x ");
    }
}
