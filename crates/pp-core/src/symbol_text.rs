//! `SymbolText` of `SymbolDB.cs`: one piece of text about a description symbol, used for the custom symbol text
//! of an event and by the symbol database. The stream reading and writing came with phase 2; batch 16a adds the
//! document forms `ReadFromXmlElementNode` and `CreateXmlElement` over [`crate::xml_dom`], used by the
//! localization of the symbols file.

use crate::xml_dom::{NodeId, XmlDocument};
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};
use pp_dotnet::xml_convert;

/// One piece of text about a symbol (`SymbolText`). Equality and hashing use all the fields, as in C#.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SymbolText {
    /// The text (`Text`).
    pub text: String,
    /// The language id (`Lang`).
    pub lang: String,
    /// The text is the plural form (`Plural`).
    pub plural: bool,
    /// The grammatical gender, or empty (`Gender`).
    pub gender: String,
    /// The grammatical case, or empty (`Case`).
    pub case: String,
    /// The case of the modified text, or empty (`CaseOfModified`).
    pub case_of_modified: String,
}

impl SymbolText {
    /// Reads a `text` element and moves past it (`ReadXml`).
    pub fn read_xml(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        self.lang = xmlinput.get_attribute_string("lang")?;
        self.plural = xmlinput.get_attribute_bool_or("plural", false)?;
        self.gender = xmlinput.get_attribute_string_or("gender", "");
        self.case = xmlinput.get_attribute_string_or("case", "");
        self.case_of_modified = xmlinput.get_attribute_string_or("modified-case", "");
        self.text = xmlinput.get_content_string()?;
        Ok(())
    }

    /// Writes a `text` element (`WriteXml`). As in C#, the case of the modified text is written as
    /// `case-of-modified` and only when the case is not empty, although `read_xml` reads `modified-case`.
    pub fn write_xml(&self, xmloutput: &mut XmlTextWriter) -> Result<(), XmlWriterError> {
        xmloutput.write_start_element("text")?;
        xmloutput.write_attribute_string("lang", &self.lang)?;
        if self.plural {
            xmloutput.write_attribute_string("plural", &xml_convert::to_string_bool(self.plural))?;
        }
        if !self.gender.is_empty() {
            xmloutput.write_attribute_string("gender", &self.gender)?;
        }
        if !self.case.is_empty() {
            xmloutput.write_attribute_string("case", &self.case)?;
        }
        if !self.case.is_empty() {
            xmloutput.write_attribute_string("case-of-modified", &self.case_of_modified)?;
        }
        xmloutput.write_string(&self.text)?;
        xmloutput.write_end_element()
    }

    /// Reads the text from an element of a document (`ReadFromXmlElementNode`). As in C#, the gender and the
    /// case are read from the attributes `Gender` and `Case` (capitalized), which the symbols files do not use, so
    /// they come back empty; a bad `plural` value is an error (`XmlConvert.ToBoolean`).
    pub fn read_from_xml_element_node(
        &mut self,
        doc: &XmlDocument,
        node: NodeId,
    ) -> Result<(), pp_dotnet::error::DotNetError> {
        self.lang = doc.get_attribute(node, "lang");
        let plural_string = doc.get_attribute(node, "plural");
        self.plural = if plural_string.is_empty() { false } else { xml_convert::to_boolean(&plural_string)? };
        self.gender = doc.get_attribute(node, "Gender");
        self.case = doc.get_attribute(node, "Case");
        self.case_of_modified = doc.get_attribute(node, "modified-case");
        self.text = doc.inner_text(node);
        Ok(())
    }

    /// Creates an element with the text, detached in the document (`CreateXmlElement`).
    pub fn create_xml_element(&self, doc: &mut XmlDocument, element_name: &str) -> NodeId {
        let node = doc.create_element(element_name);
        doc.set_attribute(node, "lang", &self.lang);
        if self.plural {
            doc.set_attribute(node, "plural", &xml_convert::to_string_bool(self.plural));
        }
        if !self.gender.is_empty() {
            doc.set_attribute(node, "gender", &self.gender);
        }
        if !self.case.is_empty() {
            doc.set_attribute(node, "case", &self.case);
        }
        if !self.case_of_modified.is_empty() {
            doc.set_attribute(node, "modified-case", &self.case_of_modified);
        }
        let content = doc.create_text_node(&self.text);
        doc.append_child(node, content);
        node
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writing follows the C# attribute rules, and reading gets the attributes back.
    #[test]
    fn write_and_read() {
        let text = SymbolText {
            text: "big {0}".to_string(),
            lang: "de".to_string(),
            plural: true,
            gender: "f".to_string(),
            case: "nom".to_string(),
            case_of_modified: "gen".to_string(),
        };
        let mut writer = XmlTextWriter::new("utf-8");
        text.write_xml(&mut writer).unwrap();
        let xml = writer.into_string();
        assert_eq!(xml, r#"<text lang="de" plural="true" gender="f" case="nom" case-of-modified="gen">big {0}</text>"#);

        let mut input = XmlInput::from_text(&xml.replace("case-of-modified", "modified-case"), "x.xml").unwrap();
        let mut read = SymbolText::default();
        read.read_xml(&mut input).unwrap();
        assert_eq!(read, text);
    }
}
