//! A small XML writer that produces the text of the .NET `XmlWriter` as `OpenMapperExport.cs` configures it
//! (UTF-8 without byte order mark, `\n` line ends, no line end normalization; indentation of 4 spaces for `.xmap`
//! files and none for `.omap` files).
//!
//! The approved `quick-xml` writer is not used because its text differs from that of `XmlWriter` in ways that
//! matter for a byte comparison with the C# files: an empty element is written `<a />` (with a space), a start
//! tag stays open until the next call so that attributes can be added after children of the structure writers
//! (`WriteStartElementToXml`), and `WriteFullEndElement` and `WriteElementString` differ for empty content.
//!
//! The rules ported from `XmlEncodedRawTextWriterIndent`:
//!
//! - an element that has text written in it (`WriteString`, even an empty one) is "mixed": its content and end tag
//!   are not indented, and neither are its descendants;
//! - otherwise a start tag begins on a new line, indented by the depth, and an end tag is on a new line when the
//!   element had content;
//! - `WriteEndElement` of an element without content gives `<a />`, `WriteFullEndElement` gives `<a></a>`.

use pp_dotnet::xml_convert;

/// An element that is open.
#[derive(Debug)]
struct OpenElement {
    /// The name, for the end tag.
    name: String,
    /// Text was written in the element: its end tag is not indented.
    mixed: bool,
    /// Something was written after the start tag.
    has_content: bool,
}

/// The XML writer.
#[derive(Debug)]
pub struct XmlWriter {
    /// The text written so far.
    out: String,
    /// Indent with 4 spaces (`.xmap`).
    indent: bool,
    /// The open elements, the innermost last.
    stack: Vec<OpenElement>,
    /// The start tag of the innermost element is not closed yet (attributes may be added).
    tag_open: bool,
}

impl XmlWriter {
    /// Starts a document with the XML declaration `<?xml version="1.0" encoding="utf-8"?>`.
    pub fn new(indent: bool) -> XmlWriter {
        XmlWriter {
            out: "<?xml version=\"1.0\" encoding=\"utf-8\"?>".to_string(),
            indent,
            stack: Vec::new(),
            tag_open: false,
        }
    }

    /// The text of the document.
    pub fn into_string(self) -> String {
        self.out
    }

    /// Closes the start tag of the innermost element with `>` if it is open.
    fn close_start_tag(&mut self) {
        if self.tag_open {
            self.out.push('>');
            self.tag_open = false;
        }
    }

    /// Whether the innermost element is mixed (text was written in it or in an ancestor).
    fn in_mixed_content(&self) -> bool {
        self.stack.iter().any(|e| e.mixed)
    }

    /// Writes a new line and the indentation of a depth.
    fn write_indent(&mut self, depth: usize) {
        self.out.push('\n');
        for _ in 0..depth {
            self.out.push_str("    ");
        }
    }

    /// `WriteStartElement(name)`.
    pub fn start_element(&mut self, name: &str) {
        self.close_start_tag();
        if let Some(parent) = self.stack.last_mut() {
            parent.has_content = true;
        }
        if self.indent && !self.in_mixed_content() {
            let depth = self.stack.len();
            self.write_indent(depth);
        }
        self.out.push('<');
        self.out.push_str(name);
        self.stack.push(OpenElement { name: name.to_string(), mixed: false, has_content: false });
        self.tag_open = true;
    }

    /// `WriteAttributeString(name, value)`; the start tag must be open.
    pub fn attribute(&mut self, name: &str, value: &str) {
        debug_assert!(self.tag_open, "attribute outside a start tag");
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        for c in value.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                '"' => self.out.push_str("&quot;"),
                _ => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    /// `WriteAttributeString(name, XmlConvert.ToString(int))`.
    pub fn attribute_i32(&mut self, name: &str, value: i32) {
        self.attribute(name, &xml_convert::to_string_i32(value));
    }

    /// `WriteAttributeString(name, XmlConvert.ToString(float))`.
    pub fn attribute_f32(&mut self, name: &str, value: f32) {
        self.attribute(name, &xml_convert::to_string_f32(value));
    }

    /// `WriteAttributeString(name, XmlConvert.ToString(double))`.
    pub fn attribute_f64(&mut self, name: &str, value: f64) {
        self.attribute(name, &xml_convert::to_string_f64(value));
    }

    /// `WriteAttributeString(name, XmlConvert.ToString(bool))`.
    pub fn attribute_bool(&mut self, name: &str, value: bool) {
        self.attribute(name, &xml_convert::to_string_bool(value));
    }

    /// `WriteString(text)`: the element becomes mixed, even for an empty text.
    pub fn string(&mut self, text: &str) {
        self.close_start_tag();
        if let Some(element) = self.stack.last_mut() {
            element.mixed = true;
            element.has_content = true;
        }
        for c in text.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                _ => self.out.push(c),
            }
        }
    }

    /// `WriteElementString(name, text)`: the text is written only when it is not empty, and the element is closed
    /// with `WriteEndElement`.
    pub fn element_string(&mut self, name: &str, text: &str) {
        self.start_element(name);
        if !text.is_empty() {
            self.string(text);
        }
        self.end_element();
    }

    /// `WriteEndElement()`: `<a />` when the element has no content.
    pub fn end_element(&mut self) {
        let Some(element) = self.stack.pop() else {
            return;
        };
        if self.tag_open {
            self.out.push_str(" />");
            self.tag_open = false;
            return;
        }
        self.write_end_tag(&element);
    }

    /// `WriteFullEndElement()`: `<a></a>` when the element has no content.
    pub fn full_end_element(&mut self) {
        let Some(element) = self.stack.pop() else {
            return;
        };
        self.close_start_tag();
        self.write_end_tag(&element);
    }

    /// Writes `</name>`, on a new line when the indentation applies.
    fn write_end_tag(&mut self, element: &OpenElement) {
        let ancestors_mixed = self.in_mixed_content();
        if self.indent && !element.mixed && !ancestors_mixed && element.has_content {
            let depth = self.stack.len();
            self.write_indent(depth);
        }
        self.out.push_str("</");
        self.out.push_str(&element.name);
        self.out.push('>');
    }
}

#[cfg(test)]
mod tests {
    use super::XmlWriter;

    /// The empty and full end elements, the indentation and the mixed content of `XmlWriter`.
    #[test]
    fn indentation_rules() {
        let mut w = XmlWriter::new(true);
        w.start_element("a");
        w.attribute("x", "1<\"&");
        w.start_element("b");
        w.end_element();
        w.start_element("c");
        w.string("t&>");
        w.end_element();
        w.start_element("d");
        w.string("");
        w.full_end_element();
        w.element_string("e", "");
        w.start_element("f");
        w.full_end_element();
        w.end_element();
        assert_eq!(
            w.into_string(),
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<a x=\"1&lt;&quot;&amp;\">\n    <b />\n    <c>t&amp;&gt;</c>\n    \
             <d></d>\n    <e />\n    <f></f>\n</a>"
        );
        let mut w = XmlWriter::new(false);
        w.start_element("a");
        w.start_element("b");
        w.end_element();
        w.end_element();
        assert_eq!(w.into_string(), "<?xml version=\"1.0\" encoding=\"utf-8\"?><a><b /></a>");
    }
}
