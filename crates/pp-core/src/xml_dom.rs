//! A small XML document object model, the part of `System.Xml.XmlDocument` (with `PreserveWhitespace = true`)
//! that the localization of the symbols file uses ([`crate::description_localize`]): load, navigate, create,
//! insert, remove and replace nodes, import a node from another document, and save.
//!
//! Nodes live in an arena of the document and are named by [`NodeId`]; a removed node stays in the arena,
//! detached. The XPath queries of the C# code are written as plain functions by the caller over
//! [`XmlDocument::child_elements`] and [`XmlDocument::descendant_elements`].
//!
//! As `XmlDocument`, loading normalizes the line ends of text to `\n` and keeps white space as nodes
//! ([`NodeKind::Whitespace`] for white space read from a file, [`NodeKind::Text`] for a text node created by
//! code). Saving writes UTF-8 with a byte order mark, the declaration, comments and white space as they are,
//! empty elements as `<name ... />`, and escapes `&`, `<`, `>` in text and `&`, `<`, `>`, `"` in attribute values.
//! The saved bytes are read back by the symbol database; they are not compared byte for byte with the C# output.

use crate::xml_input::{decode_xml_bytes, resolve_reference, unescape_attribute};
use quick_xml::events::Event;

/// The index of a node in its document.
pub type NodeId = usize;

/// The kind and content of a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    /// The document node (index 0).
    Document,
    /// An element with its attributes in order; `is_empty` when written as `<name/>`.
    Element {
        /// The name.
        name: String,
        /// The attributes, in order.
        attributes: Vec<(String, String)>,
        /// Written without an end tag (`IsEmpty`), as long as it has no children.
        is_empty: bool,
    },
    /// Text (`XmlText`).
    Text(String),
    /// White space read from a document (`XmlWhitespace`).
    Whitespace(String),
    /// A CDATA section.
    CData(String),
    /// A comment.
    Comment(String),
    /// The XML declaration: version, encoding and standalone.
    Declaration {
        /// The version.
        version: String,
        /// The encoding, if declared.
        encoding: Option<String>,
        /// The standalone value, if declared.
        standalone: Option<String>,
    },
    /// A processing instruction (its content).
    ProcessingInstruction(String),
    /// A document type declaration (its content).
    DocType(String),
}

/// One node of the arena.
#[derive(Debug, Clone)]
struct NodeData {
    /// The kind and content.
    kind: NodeKind,
    /// The parent, `None` for the document and detached nodes.
    parent: Option<NodeId>,
    /// The children, in order.
    children: Vec<NodeId>,
}

/// An XML document (`XmlDocument` with `PreserveWhitespace = true`).
#[derive(Debug, Clone)]
pub struct XmlDocument {
    /// The nodes; index 0 is the document.
    nodes: Vec<NodeData>,
}

impl Default for XmlDocument {
    fn default() -> Self {
        XmlDocument::new()
    }
}

/// `\r\n` and `\r` to `\n`, as an XML parser does.
fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

impl XmlDocument {
    /// An empty document.
    pub fn new() -> XmlDocument {
        XmlDocument { nodes: vec![NodeData { kind: NodeKind::Document, parent: None, children: Vec::new() }] }
    }

    /// The document node.
    pub fn document(&self) -> NodeId {
        0
    }

    /// Loads a file (`Load(filename)`).
    pub fn load(filename: &str) -> Result<XmlDocument, String> {
        let bytes = std::fs::read(filename).map_err(|e| format!("Could not read file '{filename}': {e}"))?;
        XmlDocument::load_bytes(&bytes)
    }

    /// Loads the bytes of a document; the encoding is detected as for a file.
    pub fn load_bytes(bytes: &[u8]) -> Result<XmlDocument, String> {
        let text = decode_xml_bytes(bytes)?;
        XmlDocument::parse(&text)
    }

    /// Parses the text of a document.
    pub fn parse(text: &str) -> Result<XmlDocument, String> {
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
        let mut doc = XmlDocument::new();
        let mut reader = quick_xml::Reader::from_str(text);
        reader.config_mut().check_end_names = true;
        let mut stack: Vec<NodeId> = vec![0];
        loop {
            let event = reader.read_event().map_err(|e| e.to_string())?;
            let parent = *stack.last().unwrap_or(&0);
            match event {
                Event::Start(e) => {
                    let id = doc.add_node(start_kind(&e, false)?);
                    doc.append_child(parent, id);
                    stack.push(id);
                }
                Event::Empty(e) => {
                    let id = doc.add_node(start_kind(&e, true)?);
                    doc.append_child(parent, id);
                }
                Event::End(_) => {
                    stack.pop();
                }
                Event::Text(t) => {
                    let value = normalize_newlines(&t);
                    doc.append_text(parent, &value, true);
                }
                Event::GeneralRef(r) => {
                    let content: &str = &r;
                    let value = resolve_reference(content)?;
                    doc.append_text(parent, &value, false);
                }
                Event::CData(c) => {
                    let id = doc.add_node(NodeKind::CData((*c).to_string()));
                    doc.append_child(parent, id);
                }
                Event::Comment(c) => {
                    let id = doc.add_node(NodeKind::Comment(normalize_newlines(&c)));
                    doc.append_child(parent, id);
                }
                Event::Decl(d) => {
                    let version = d.version().map_err(|e| e.to_string())?.into_owned();
                    let encoding = d.encoding().transpose().map_err(|e| e.to_string())?.map(|c| c.into_owned());
                    let standalone = d.standalone().transpose().map_err(|e| e.to_string())?.map(|c| c.into_owned());
                    let id = doc.add_node(NodeKind::Declaration { version, encoding, standalone });
                    doc.append_child(parent, id);
                }
                Event::PI(p) => {
                    let id = doc.add_node(NodeKind::ProcessingInstruction((*p).to_string()));
                    doc.append_child(parent, id);
                }
                Event::DocType(d) => {
                    let id = doc.add_node(NodeKind::DocType((*d).to_string()));
                    doc.append_child(parent, id);
                }
                Event::Eof => break,
            }
        }
        if stack.len() != 1 {
            return Err("Unexpected end of file: an element is not closed.".to_string());
        }
        if doc.document_element().is_none() {
            return Err("Root element is missing.".to_string());
        }
        Ok(doc)
    }

    /// Appends text read from the document to a parent: joined to a previous text node, as one node.
    /// `may_be_white` is false for text that came from a reference (never white space).
    fn append_text(&mut self, parent: NodeId, value: &str, may_be_white: bool) {
        let is_white = may_be_white && value.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'));
        if let Some(&last) = self.nodes[parent].children.last() {
            let merged = match &self.nodes[last].kind {
                NodeKind::Text(t) => Some(NodeKind::Text(format!("{t}{value}"))),
                NodeKind::Whitespace(t) if is_white => Some(NodeKind::Whitespace(format!("{t}{value}"))),
                NodeKind::Whitespace(t) => Some(NodeKind::Text(format!("{t}{value}"))),
                _ => None,
            };
            if let Some(kind) = merged {
                self.nodes[last].kind = kind;
                return;
            }
        }
        if value.is_empty() {
            return;
        }
        let kind = if is_white { NodeKind::Whitespace(value.to_string()) } else { NodeKind::Text(value.to_string()) };
        let id = self.add_node(kind);
        self.append_child(parent, id);
    }

    /// Adds a detached node to the arena.
    fn add_node(&mut self, kind: NodeKind) -> NodeId {
        self.nodes.push(NodeData { kind, parent: None, children: Vec::new() });
        self.nodes.len() - 1
    }

    /// The root element (`DocumentElement`).
    pub fn document_element(&self) -> Option<NodeId> {
        self.nodes[0].children.iter().copied().find(|&c| matches!(self.nodes[c].kind, NodeKind::Element { .. }))
    }

    /// The kind and content of a node.
    pub fn kind(&self, id: NodeId) -> &NodeKind {
        &self.nodes[id].kind
    }

    /// The name of an element, empty for other nodes (`Name`).
    pub fn name(&self, id: NodeId) -> &str {
        match &self.nodes[id].kind {
            NodeKind::Element { name, .. } => name,
            _ => "",
        }
    }

    /// The parent of a node (`ParentNode`).
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id].parent
    }

    /// The children of a node (`ChildNodes`).
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id].children
    }

    /// The previous sibling of a node (`PreviousSibling`).
    pub fn previous_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes[id].parent?;
        let siblings = &self.nodes[parent].children;
        let index = siblings.iter().position(|&c| c == id)?;
        index.checked_sub(1).map(|i| siblings[i])
    }

    /// The child elements of a node with a name (the XPath step `name`).
    pub fn child_elements(&self, id: NodeId, name: &str) -> Vec<NodeId> {
        self.nodes[id].children.iter().copied().filter(|&c| self.name(c) == name && self.is_element(c)).collect()
    }

    /// All the elements below a node, in document order (the XPath `//*` from the document).
    pub fn descendant_elements(&self, id: NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();
        let mut stack: Vec<NodeId> = self.nodes[id].children.iter().rev().copied().collect();
        while let Some(n) = stack.pop() {
            if self.is_element(n) {
                result.push(n);
                stack.extend(self.nodes[n].children.iter().rev().copied());
            }
        }
        result
    }

    /// Whether a node is an element.
    pub fn is_element(&self, id: NodeId) -> bool {
        matches!(self.nodes[id].kind, NodeKind::Element { .. })
    }

    /// The value of an attribute, empty when missing (`GetAttribute`).
    pub fn get_attribute(&self, id: NodeId, name: &str) -> String {
        self.attribute(id, name).unwrap_or_default().to_string()
    }

    /// The value of an attribute, or `None` (`Attributes[name]`).
    pub fn attribute(&self, id: NodeId, name: &str) -> Option<&str> {
        match &self.nodes[id].kind {
            NodeKind::Element { attributes, .. } => attributes.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()),
            _ => None,
        }
    }

    /// Sets an attribute, replacing its value or appending it (`SetAttribute`).
    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &str) {
        if let NodeKind::Element { attributes, .. } = &mut self.nodes[id].kind {
            match attributes.iter_mut().find(|(n, _)| n == name) {
                Some(attribute) => attribute.1 = value.to_string(),
                None => attributes.push((name.to_string(), value.to_string())),
            }
        }
    }

    /// The concatenated text of a node and its descendants (`InnerText`).
    pub fn inner_text(&self, id: NodeId) -> String {
        let mut out = String::new();
        self.collect_text(id, &mut out);
        out
    }

    /// Appends the text of a node and its descendants.
    fn collect_text(&self, id: NodeId, out: &mut String) {
        match &self.nodes[id].kind {
            NodeKind::Text(t) | NodeKind::Whitespace(t) | NodeKind::CData(t) => out.push_str(t),
            _ => {
                for &c in &self.nodes[id].children {
                    self.collect_text(c, out);
                }
            }
        }
    }

    /// A new detached element (`CreateElement`).
    pub fn create_element(&mut self, name: &str) -> NodeId {
        self.add_node(NodeKind::Element { name: name.to_string(), attributes: Vec::new(), is_empty: true })
    }

    /// A new detached text node (`CreateTextNode`).
    pub fn create_text_node(&mut self, text: &str) -> NodeId {
        self.add_node(NodeKind::Text(text.to_string()))
    }

    /// Detaches a node from its parent, if any.
    fn detach(&mut self, id: NodeId) {
        if let Some(parent) = self.nodes[id].parent.take() {
            self.nodes[parent].children.retain(|&c| c != id);
        }
    }

    /// Inserts a node into the children of a parent at an index, detaching it first.
    fn insert_at(&mut self, parent: NodeId, index: usize, new_child: NodeId) {
        self.detach(new_child);
        let index = index.min(self.nodes[parent].children.len());
        self.nodes[parent].children.insert(index, new_child);
        self.nodes[new_child].parent = Some(parent);
        if let NodeKind::Element { is_empty, .. } = &mut self.nodes[parent].kind {
            *is_empty = false;
        }
    }

    /// Appends a child (`AppendChild`).
    pub fn append_child(&mut self, parent: NodeId, new_child: NodeId) {
        let len = self.nodes[parent].children.len();
        self.insert_at(parent, len, new_child);
    }

    /// Inserts a child first (`PrependChild`).
    pub fn prepend_child(&mut self, parent: NodeId, new_child: NodeId) {
        self.insert_at(parent, 0, new_child);
    }

    /// Inserts a node before a child of its parent (`parent.InsertBefore(newChild, refChild)`); `None` as the
    /// reference appends, as in .NET.
    pub fn insert_before(
        &mut self,
        parent: NodeId,
        new_child: NodeId,
        ref_child: Option<NodeId>,
    ) -> Result<(), String> {
        match ref_child {
            None => {
                self.append_child(parent, new_child);
                Ok(())
            }
            Some(r) => {
                let index = self.index_in(parent, r)?;
                self.insert_at(parent, index, new_child);
                Ok(())
            }
        }
    }

    /// Inserts a node after a child of its parent (`parent.InsertAfter(newChild, refChild)`); `None` as the
    /// reference inserts first, as in .NET.
    pub fn insert_after(&mut self, parent: NodeId, new_child: NodeId, ref_child: Option<NodeId>) -> Result<(), String> {
        match ref_child {
            None => {
                self.prepend_child(parent, new_child);
                Ok(())
            }
            Some(r) => {
                if r == new_child {
                    return Ok(());
                }
                self.detach(new_child);
                let index = self.index_in(parent, r)?;
                self.insert_at(parent, index + 1, new_child);
                Ok(())
            }
        }
    }

    /// The index of a child in its parent, or the .NET error.
    fn index_in(&self, parent: NodeId, child: NodeId) -> Result<usize, String> {
        self.nodes[parent]
            .children
            .iter()
            .position(|&c| c == child)
            .ok_or_else(|| "The reference node is not a child of this node.".to_string())
    }

    /// Removes a child (`RemoveChild`).
    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) -> Result<(), String> {
        self.index_in(parent, child)?;
        self.detach(child);
        Ok(())
    }

    /// Replaces a child by a new node (`ReplaceChild(newChild, oldChild)`).
    pub fn replace_child(&mut self, parent: NodeId, new_child: NodeId, old_child: NodeId) -> Result<(), String> {
        self.detach(new_child);
        let index = self.index_in(parent, old_child)?;
        self.detach(old_child);
        self.insert_at(parent, index, new_child);
        Ok(())
    }

    /// A deep copy of a node of another document, detached in this one (`ImportNode(node, true)`).
    pub fn import_node(&mut self, other: &XmlDocument, id: NodeId) -> NodeId {
        let copy = self.add_node(other.nodes[id].kind.clone());
        for &child in &other.nodes[id].children {
            let c = self.import_node(other, child);
            self.nodes[c].parent = Some(copy);
            self.nodes[copy].children.push(c);
        }
        copy
    }

    /// The document as UTF-8 bytes with a byte order mark (`Save`).
    pub fn save_to_bytes(&self) -> Vec<u8> {
        let mut out = String::new();
        for &c in &self.nodes[0].children {
            self.write_node(c, &mut out);
        }
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(out.as_bytes());
        bytes
    }

    /// Saves the document to a file (`Save(filename)`).
    pub fn save(&self, filename: &str) -> Result<(), String> {
        std::fs::write(filename, self.save_to_bytes()).map_err(|e| format!("Could not write file '{filename}': {e}"))
    }

    /// Writes a node and its children.
    fn write_node(&self, id: NodeId, out: &mut String) {
        match &self.nodes[id].kind {
            NodeKind::Document => {
                for &c in &self.nodes[id].children {
                    self.write_node(c, out);
                }
            }
            NodeKind::Element { name, attributes, is_empty } => {
                out.push('<');
                out.push_str(name);
                for (n, v) in attributes {
                    out.push(' ');
                    out.push_str(n);
                    out.push_str("=\"");
                    out.push_str(&escape(v, true));
                    out.push('"');
                }
                if *is_empty && self.nodes[id].children.is_empty() {
                    out.push_str(" />");
                } else {
                    out.push('>');
                    for &c in &self.nodes[id].children {
                        self.write_node(c, out);
                    }
                    out.push_str("</");
                    out.push_str(name);
                    out.push('>');
                }
            }
            NodeKind::Text(t) | NodeKind::Whitespace(t) => out.push_str(&escape(t, false)),
            NodeKind::CData(t) => {
                out.push_str("<![CDATA[");
                out.push_str(t);
                out.push_str("]]>");
            }
            NodeKind::Comment(t) => {
                out.push_str("<!--");
                out.push_str(t);
                out.push_str("-->");
            }
            NodeKind::Declaration { version, encoding, standalone } => {
                out.push_str(&format!("<?xml version=\"{version}\""));
                if let Some(encoding) = encoding {
                    out.push_str(&format!(" encoding=\"{encoding}\""));
                }
                if let Some(standalone) = standalone {
                    out.push_str(&format!(" standalone=\"{standalone}\""));
                }
                out.push_str("?>");
            }
            NodeKind::ProcessingInstruction(t) => {
                out.push_str("<?");
                out.push_str(t);
                out.push_str("?>");
            }
            NodeKind::DocType(t) => {
                out.push_str("<!DOCTYPE ");
                out.push_str(t);
                out.push('>');
            }
        }
    }
}

/// Escapes text (`&`, `<`, `>`) or an attribute value (also `"`).
fn escape(text: &str, attribute: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// The kind of a start or empty tag, with its attributes expanded.
fn start_kind(e: &quick_xml::events::BytesStart<'_>, empty: bool) -> Result<NodeKind, String> {
    let qname = e.name();
    let name: &str = qname.as_ref();
    let mut attributes: Vec<(String, String)> = Vec::new();
    for attribute in e.attributes() {
        let attribute = attribute.map_err(|err| err.to_string())?;
        let key: &str = attribute.key.as_ref();
        if attributes.iter().any(|(k, _)| k == key) {
            return Err(format!("'{key}' is a duplicate attribute name."));
        }
        let raw: &str = &attribute.value;
        let value = unescape_attribute(&normalize_newlines(raw))?;
        // Attribute value normalization: white space characters become spaces.
        let value = value.replace(['\n', '\t'], " ");
        attributes.push((key.to_string(), value));
    }
    Ok(NodeKind::Element { name: name.to_string(), attributes, is_empty: empty })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse, change and save keep the document structure.
    #[test]
    fn round_trip_and_edit() {
        let text =
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n<a x=\"1 &amp; 2\">\r\n  <b/>\r\n  <c>t&lt;</c>\r\n</a>";
        let mut doc = XmlDocument::parse(text).unwrap();
        let root = doc.document_element().unwrap();
        assert_eq!(doc.name(root), "a");
        assert_eq!(doc.get_attribute(root, "x"), "1 & 2");
        assert_eq!(doc.get_attribute(root, "y"), "");
        let c = doc.child_elements(root, "c")[0];
        assert_eq!(doc.inner_text(c), "t<");
        let b = doc.child_elements(root, "b")[0];
        assert!(matches!(doc.kind(doc.previous_sibling(b).unwrap()), NodeKind::Whitespace(_)));
        let d = doc.create_element("d");
        doc.insert_after(root, d, Some(b)).unwrap();
        doc.remove_child(root, c).unwrap();
        let saved = String::from_utf8(doc.save_to_bytes()[3..].to_vec()).unwrap();
        assert_eq!(saved, "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<a x=\"1 &amp; 2\">\n  <b /><d />\n  \n</a>");
        assert_eq!(doc.descendant_elements(0), vec![root, b, d]);
    }
}
