//! `DescriptionLocalize.cs` (phase 3, batch 16a): changes to the symbols file of a symbol database for
//! localization (add or replace a language, customize the names and texts of symbols, merge the texts of a
//! language from another symbols file), each saved to the file and followed by a reload of the database. Also
//! `SymbolLanguage.CreateXmlNode` of `SymbolDB.cs`.
//!
//! The document is a [`XmlDocument`] (`System.Xml.XmlDocument` with `PreserveWhitespace`); the XPath queries of
//! the C# code are written as functions over it.
//!
//! Deviations:
//! - **Query results are snapshots**: C# iterates the lazy result of `SelectNodes` while it removes nodes from the
//!   document (`MergeSymbolsFile`), whose outcome depends on the XPath navigator; here every query is evaluated
//!   completely first, so every matching node is handled.
//! - **The caller's texts are not changed**: `AddOneSymbolName` sets `Plural = false` and `Gender = ""` on the
//!   caller's `SymbolText` objects in C#; here on a copy, with the same file written.
//! - **Embedded symbols**: a database read from the embedded symbols file has no file to change; that is an error.
//! - **Errors returned**: the exceptions of C# (null references, bad files) are error values.

use crate::symbol_db::{DescriptionError, DescriptionResult, SymbolDB, SymbolLanguage};
use crate::symbol_text::SymbolText;
use crate::xml_dom::{NodeId, NodeKind, XmlDocument};
use pp_dotnet::culture::compare_strings;
use pp_dotnet::xml_convert;
use std::collections::HashSet;

impl SymbolLanguage {
    /// Creates a `language` element for the language, detached in the document (`CreateXmlNode`). As in C#, the
    /// case flag is written as `case-modifers`.
    pub fn create_xml_node(&self, doc: &mut XmlDocument) -> NodeId {
        let element = doc.create_element("language");
        doc.set_attribute(element, "lang", &self.lang_id);
        doc.set_attribute(element, "plural-nouns", &xml_convert::to_string_bool(self.plural_nouns));
        doc.set_attribute(element, "plural-modifiers", &xml_convert::to_string_bool(self.plural_modifiers));
        doc.set_attribute(element, "gender-modifiers", &xml_convert::to_string_bool(self.gender_modifiers));
        doc.set_attribute(element, "case-modifers", &xml_convert::to_string_bool(self.case_modifiers));
        if let Some(genders) = self.genders.as_ref().filter(|g| !g.is_empty()) {
            doc.set_attribute(element, "genders", &genders.join(","));
        }
        if let Some(cases) = self.cases.as_ref().filter(|c| !c.is_empty()) {
            doc.set_attribute(element, "cases", &cases.join(","));
        }
        let content = doc.create_text_node(&self.name);
        doc.append_child(element, content);
        element
    }
}

/// A DOM error of the C# code (`XmlException`, `ArgumentException`, `NullReferenceException`).
fn dom_error(message: String) -> DescriptionError {
    DescriptionError::InvalidOperation(message)
}

/// A null reference of the C# code.
fn null_reference(what: &str) -> DescriptionError {
    DescriptionError::NullReference(format!("Object reference not set to an instance of an object ({what})."))
}

/// Changes the symbols file of a symbol database for localization (`DescriptionLocalize`).
#[derive(Debug)]
pub struct DescriptionLocalize<'a> {
    /// The database whose file is changed and reloaded (`symbolDB`).
    symbol_db: &'a mut SymbolDB,
}

/// The loaded symbols file (`xmldoc` and `root`).
struct Loaded {
    /// The document.
    doc: XmlDocument,
    /// Its root element.
    root: NodeId,
}

impl Loaded {
    /// The `symbols` root, if the root element has that name (the first step of the absolute XPaths).
    fn symbols_root(&self) -> Option<NodeId> {
        (self.doc.name(self.root) == "symbols").then_some(self.root)
    }

    /// `/symbols/language`.
    fn language_nodes(&self) -> Vec<NodeId> {
        self.symbols_root().map(|r| self.doc.child_elements(r, "language")).unwrap_or_default()
    }

    /// `/symbols/symbol[pred]`.
    fn symbol_nodes(&self, pred: impl Fn(&XmlDocument, NodeId) -> bool) -> Vec<NodeId> {
        self.symbols_root()
            .map(|r| self.doc.child_elements(r, "symbol").into_iter().filter(|&s| pred(&self.doc, s)).collect())
            .unwrap_or_default()
    }

    /// `/symbols/symbol[@id='id']`.
    fn symbols_with_id(&self, id: &str) -> Vec<NodeId> {
        self.symbol_nodes(|doc, s| doc.attribute(s, "id") == Some(id))
    }

    /// The children named `child` (with `lang` equal to the given language, when one is given) of the symbols.
    fn children_of(&self, symbols: &[NodeId], child: &str, lang: Option<&str>) -> Vec<NodeId> {
        symbols
            .iter()
            .flat_map(|&s| self.doc.child_elements(s, child))
            .filter(|&n| lang.is_none_or(|l| self.doc.attribute(n, "lang") == Some(l)))
            .collect()
    }
}

impl<'a> DescriptionLocalize<'a> {
    /// A localizer of the file of a symbol database (`new DescriptionLocalize(symbolDB)`).
    pub fn new(symbol_db: &'a mut SymbolDB) -> DescriptionLocalize<'a> {
        DescriptionLocalize { symbol_db }
    }

    /// The symbol database (reloaded after each change).
    pub fn symbol_db(&self) -> &SymbolDB {
        self.symbol_db
    }

    /// The file of the database, or an error for the embedded file.
    fn file_name(&self) -> DescriptionResult<String> {
        self.symbol_db.file_name().map(str::to_string).ok_or_else(|| {
            DescriptionError::InvalidOperation("The embedded symbols file cannot be changed.".to_string())
        })
    }

    /// Loads the symbols file (`LoadXmlDocument`).
    fn load_xml_document(&self) -> DescriptionResult<Loaded> {
        let doc = XmlDocument::load(&self.file_name()?).map_err(DescriptionError::Io)?;
        let root = doc.document_element().ok_or_else(|| null_reference("DocumentElement"))?;
        Ok(Loaded { doc, root })
    }

    /// Saves the symbols file and reloads the database (`SaveXmlDocument`).
    fn save_xml_document(&mut self, loaded: &Loaded) -> DescriptionResult<()> {
        loaded.doc.save(&self.file_name()?).map_err(DescriptionError::Io)?;
        self.symbol_db.reload()
    }

    /// Adds a language, or replaces the language with the same id (`AddLanguage`). A new language gets copies of
    /// the names and texts of the language `lang_id_copy_texts_from`.
    pub fn add_language(
        &mut self,
        symbol_language: &SymbolLanguage,
        lang_id_copy_texts_from: &str,
    ) -> DescriptionResult<()> {
        let mut l = self.load_xml_document()?;
        let new_node = symbol_language.create_xml_node(&mut l.doc);
        let mut replaced = false;

        // Replace the existing language node, if the language already exists.
        let language_nodes = l.language_nodes();
        for &lang_node in &language_nodes {
            if l.doc.get_attribute(lang_node, "lang") == symbol_language.lang_id {
                let parent = l.doc.parent(lang_node).ok_or_else(|| null_reference("ParentNode"))?;
                l.doc.replace_child(parent, new_node, lang_node).map_err(dom_error)?;
                replaced = true;
                break;
            }
        }

        // Add a new language node.
        if !replaced {
            let root = l.root;
            l.doc.insert_after(root, new_node, language_nodes.last().copied()).map_err(dom_error)?;
            let ws = l.doc.create_text_node("\r\n\t");
            l.doc.insert_before(root, ws, Some(new_node)).map_err(dom_error)?;

            // Copy all the names and texts of another language to the new one.
            Self::copy_all_names(&mut l, lang_id_copy_texts_from, &symbol_language.lang_id)?;
            Self::copy_all_texts(&mut l, lang_id_copy_texts_from, &symbol_language.lang_id)?;
        }

        self.save_xml_document(&l)
    }

    /// Adds or changes the names of symbols, by symbol id in order (`CustomizeDescriptionNames`): the names of each
    /// given language are removed first.
    pub fn customize_description_names(&mut self, symbol_names: &[(String, Vec<SymbolText>)]) -> DescriptionResult<()> {
        let mut l = self.load_xml_document()?;
        for (symbol_id, texts) in symbol_names {
            for symbol_text in texts {
                Self::remove_symbol_name(&mut l, symbol_id, &symbol_text.lang)?;
            }
        }
        for (symbol_id, texts) in symbol_names {
            for symbol_text in texts {
                Self::add_one_symbol_name(&mut l, symbol_id, symbol_text)?;
            }
        }
        self.save_xml_document(&l)
    }

    /// Removes the names of a symbol in a language (`RemoveSymbolName`).
    fn remove_symbol_name(l: &mut Loaded, symbol_id: &str, lang_id: &str) -> DescriptionResult<()> {
        let symbols = l.symbols_with_id(symbol_id);
        for node in l.children_of(&symbols, "name", Some(lang_id)) {
            let parent = l.doc.parent(node).ok_or_else(|| null_reference("ParentNode"))?;
            l.doc.remove_child(parent, node).map_err(dom_error)?;
        }
        Ok(())
    }

    /// Adds one name to every symbol node of an id, first in the symbol (`AddOneSymbolName`); the name is written
    /// singular and without gender.
    fn add_one_symbol_name(l: &mut Loaded, symbol_id: &str, symbol_text: &SymbolText) -> DescriptionResult<()> {
        let symbol_text = SymbolText { plural: false, gender: String::new(), ..symbol_text.clone() };
        // There may be several symbol nodes for an id, one per standard.
        for symbol_node in l.symbols_with_id(symbol_id) {
            let new_node = symbol_text.create_xml_element(&mut l.doc, "name");
            l.doc.prepend_child(symbol_node, new_node);
            let ws = l.doc.create_text_node("\r\n\t\t");
            l.doc.insert_before(symbol_node, ws, Some(new_node)).map_err(dom_error)?;
        }
        Ok(())
    }

    /// Adds or changes the texts of symbols, by symbol id in order (`CustomizeDescriptionTexts`): the texts of each
    /// given language are removed first.
    pub fn customize_description_texts(
        &mut self,
        description_text: &[(String, Vec<SymbolText>)],
    ) -> DescriptionResult<()> {
        let mut l = self.load_xml_document()?;
        for (symbol_id, texts) in description_text {
            for symbol_text in texts {
                Self::remove_description_text(&mut l, symbol_id, &symbol_text.lang)?;
            }
        }
        for (symbol_id, texts) in description_text {
            for symbol_text in texts {
                Self::add_one_description_text(&mut l, symbol_id, symbol_text)?;
            }
        }
        self.save_xml_document(&l)
    }

    /// Removes the texts of a symbol in a language (`RemoveDescriptionText`).
    fn remove_description_text(l: &mut Loaded, symbol_id: &str, lang_id: &str) -> DescriptionResult<()> {
        let symbols = l.symbols_with_id(symbol_id);
        for node in l.children_of(&symbols, "text", Some(lang_id)) {
            let parent = l.doc.parent(node).ok_or_else(|| null_reference("ParentNode"))?;
            l.doc.remove_child(parent, node).map_err(dom_error)?;
        }
        Ok(())
    }

    /// Adds one text to every symbol node of an id, after its last name (`AddOneDescriptionText`).
    fn add_one_description_text(l: &mut Loaded, symbol_id: &str, symbol_text: &SymbolText) -> DescriptionResult<()> {
        for symbol_node in l.symbols_with_id(symbol_id) {
            let new_node = symbol_text.create_xml_element(&mut l.doc, "text");
            let last_name_node = l
                .doc
                .child_elements(symbol_node, "name")
                .last()
                .copied()
                .ok_or_else(|| null_reference("lastNameNode"))?;
            let parent = l.doc.parent(last_name_node).ok_or_else(|| null_reference("ParentNode"))?;
            l.doc.insert_after(parent, new_node, Some(last_name_node)).map_err(dom_error)?;
            let ws = l.doc.create_text_node("\r\n\t\t");
            l.doc.insert_before(parent, ws, Some(new_node)).map_err(dom_error)?;
        }
        Ok(())
    }

    /// Copies all the texts of one language to another (`CopyAllTexts`). A text equal to one already copied (any
    /// symbol) is not copied again, as in C#.
    fn copy_all_texts(l: &mut Loaded, lang_id_from: &str, lang_id_to: &str) -> DescriptionResult<()> {
        let symbols = l.symbol_nodes(|_, _| true);
        let all_texts = l.children_of(&symbols, "text", Some(lang_id_from));
        let mut handled: HashSet<SymbolText> = HashSet::new();
        for node in all_texts {
            let mut sym_text = SymbolText::default();
            sym_text.read_from_xml_element_node(&l.doc, node)?;
            sym_text.lang = lang_id_to.to_string();
            let parent = l.doc.parent(node).ok_or_else(|| null_reference("ParentNode"))?;
            let symbol_id = l.doc.get_attribute(parent, "id");
            if !handled.contains(&sym_text) {
                Self::add_one_description_text(l, &symbol_id, &sym_text)?;
                handled.insert(sym_text);
            }
        }
        Ok(())
    }

    /// Copies all the names of one language to another, once per symbol id (`CopyAllNames`).
    fn copy_all_names(l: &mut Loaded, lang_id_from: &str, lang_id_to: &str) -> DescriptionResult<()> {
        let symbols = l.symbol_nodes(|_, _| true);
        let all_names = l.children_of(&symbols, "name", Some(lang_id_from));
        let mut handled: HashSet<String> = HashSet::new();
        for node in all_names {
            let mut sym_text = SymbolText::default();
            sym_text.read_from_xml_element_node(&l.doc, node)?;
            sym_text.lang = lang_id_to.to_string();
            let parent = l.doc.parent(node).ok_or_else(|| null_reference("ParentNode"))?;
            let symbol_id = l.doc.get_attribute(parent, "id");
            if !handled.contains(&symbol_id) {
                Self::add_one_symbol_name(l, &symbol_id, &sym_text)?;
                handled.insert(symbol_id);
            }
        }
        Ok(())
    }

    /// Replaces everything of a language (the language, names and texts) by that of another symbols file
    /// (`MergeSymbolsFile`).
    pub fn merge_symbols_file(&mut self, file_to_merge: &str, lang_id: &str) -> DescriptionResult<()> {
        let mut l = self.load_xml_document()?;
        let doc_to_merge = XmlDocument::load(file_to_merge).map_err(DescriptionError::Io)?;

        // Remove all the nodes of the language (`//*[@lang='lang']`), and the white space before each.
        let to_remove: Vec<NodeId> = l
            .doc
            .descendant_elements(l.doc.document())
            .into_iter()
            .filter(|&n| l.doc.attribute(n, "lang") == Some(lang_id))
            .collect();
        for node in to_remove {
            let previous_sibling = l.doc.previous_sibling(node);
            let parent = l.doc.parent(node).ok_or_else(|| null_reference("ParentNode"))?;
            l.doc.remove_child(parent, node).map_err(dom_error)?;

            // Also remove the white space before the node.
            let previous_sibling = previous_sibling.ok_or_else(|| null_reference("PreviousSibling"))?;
            if matches!(l.doc.kind(previous_sibling), NodeKind::Whitespace(_)) {
                let ws_parent = l.doc.parent(previous_sibling).ok_or_else(|| null_reference("ParentNode"))?;
                l.doc.remove_child(ws_parent, previous_sibling).map_err(dom_error)?;
            }
        }

        // Copy the nodes over.
        let to_copy: Vec<NodeId> = doc_to_merge
            .descendant_elements(doc_to_merge.document())
            .into_iter()
            .filter(|&n| doc_to_merge.attribute(n, "lang") == Some(lang_id))
            .collect();
        for node in to_copy {
            Self::import_and_insert_node(&mut l, &doc_to_merge, node)?;
        }

        self.save_xml_document(&l)
    }

    /// Where a language goes: after the last language before it in culture order, else before the first language
    /// (`FindLanguageInsertionPoint`); the flag is true for "before".
    fn find_language_insertion_point(l: &Loaded, lang: &str) -> DescriptionResult<(NodeId, bool)> {
        let language_nodes = l.language_nodes();
        let mut last_before = None;
        for &n in &language_nodes {
            let value = l.doc.attribute(n, "lang").ok_or_else(|| null_reference("Attributes[\"lang\"]"))?;
            if compare_strings(value, lang) < 0 {
                last_before = Some(n);
            }
        }
        if let Some(n) = last_before {
            return Ok((n, false));
        }
        // No language before: before the first language.
        language_nodes.first().map(|&n| (n, true)).ok_or_else(|| null_reference("languageNodes.Item(0)"))
    }

    /// Where a name or text of a symbol goes (`FindTextInsertionPoint`): after the last text, else the last name,
    /// of the language; else after the last text of a language before it in culture order; else before the first
    /// name. The flag is true for "before".
    fn find_text_insertion_point(
        l: &Loaded,
        id: &str,
        standard: &str,
        lang: &str,
    ) -> DescriptionResult<(NodeId, bool)> {
        let symbols = if standard.is_empty() {
            l.symbols_with_id(id)
        } else {
            l.symbol_nodes(|doc, s| {
                doc.attribute(s, "id") == Some(id) && doc.attribute(s, "standard") == Some(standard)
            })
        };
        let all_name_nodes = l.children_of(&symbols, "name", None);
        let all_text_nodes = l.children_of(&symbols, "text", None);
        let matching_name_nodes = l.children_of(&symbols, "name", Some(lang));
        let matching_text_nodes = l.children_of(&symbols, "text", Some(lang));

        if let Some(&last) = matching_text_nodes.last() {
            return Ok((last, false));
        }
        if let Some(&last) = matching_name_nodes.last() {
            return Ok((last, false));
        }
        let mut last_before = None;
        for &n in &all_text_nodes {
            let value = l.doc.attribute(n, "lang").ok_or_else(|| null_reference("Attributes[\"lang\"]"))?;
            if compare_strings(value, lang) < 0 {
                last_before = Some(n);
            }
        }
        if let Some(n) = last_before {
            return Ok((n, false));
        }
        // No text before: before the first name.
        all_name_nodes.first().map(|&n| (n, true)).ok_or_else(|| null_reference("allNameNodes.Item(0)"))
    }

    /// Imports a node of another document and inserts it at its place (`ImportAndInsertNode`).
    fn import_and_insert_node(l: &mut Loaded, other: &XmlDocument, old_node: NodeId) -> DescriptionResult<()> {
        let new_node = l.doc.import_node(other, old_node);
        let name = l.doc.name(new_node).to_string();
        let (insertion_point, before, ws_text) = if name == "language" {
            let (point, before) = Self::find_language_insertion_point(l, &l.doc.get_attribute(new_node, "lang"))?;
            (point, before, "\r\n  ")
        } else if name == "name" || name == "text" {
            let old_parent = other.parent(old_node).ok_or_else(|| null_reference("ParentNode"))?;
            let id = other.get_attribute(old_parent, "id");
            let standard = other.get_attribute(old_parent, "standard");
            let (point, before) =
                Self::find_text_insertion_point(l, &id, &standard, &l.doc.get_attribute(new_node, "lang"))?;
            (point, before, "\r\n    ")
        } else {
            return Ok(());
        };

        let parent = l.doc.parent(insertion_point).ok_or_else(|| null_reference("ParentNode"))?;
        let ws = l.doc.create_text_node(ws_text);
        if before {
            l.doc.insert_before(parent, new_node, Some(insertion_point)).map_err(dom_error)?;
            l.doc.insert_after(parent, ws, Some(new_node)).map_err(dom_error)?;
        } else {
            l.doc.insert_after(parent, new_node, Some(insertion_point)).map_err(dom_error)?;
            l.doc.insert_before(parent, ws, Some(new_node)).map_err(dom_error)?;
        }
        Ok(())
    }
}
