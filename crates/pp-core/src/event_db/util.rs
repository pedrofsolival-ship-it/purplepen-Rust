//! Utilities to help the event database classes (`EventDBUtil`).

use super::kinds::DescriptionKind;
use crate::xml_input::{XmlInput, XmlInputError};
use crate::xml_output::{XmlTextWriter, XmlWriterError};

/// Writes the `description-kind` attribute (`WriteDescriptionKindAttribute`).
pub fn write_description_kind_attribute(
    xmloutput: &mut XmlTextWriter,
    desc_kind: DescriptionKind,
) -> Result<(), XmlWriterError> {
    let text = match desc_kind {
        DescriptionKind::Symbols => "symbols",
        DescriptionKind::Text => "text",
        DescriptionKind::SymbolsAndText => "symbols-and-text",
    };
    xmloutput.write_attribute_string("description-kind", text)
}

/// Reads the required `description-kind` attribute (`ReadDescriptionKindAttribute`); an unknown value is a file
/// format error.
pub fn read_description_kind_attribute(xmlinput: &XmlInput) -> Result<DescriptionKind, XmlInputError> {
    let text = xmlinput.get_attribute_string("description-kind")?;
    match text.as_str() {
        "symbols" => Ok(DescriptionKind::Symbols),
        "text" => Ok(DescriptionKind::Text),
        "symbols-and-text" => Ok(DescriptionKind::SymbolsAndText),
        _ => Err(xmlinput.bad_xml(&format!("Invalid description-kind '{text}'"))),
    }
}

/// Writes the `score-column` attribute (`WriteScoreColumnAttribute`): -1 is `none`, 0 is `A`, 1 is `B`, 7 is `H`;
/// any other column writes nothing.
pub fn write_score_column_attribute(xmloutput: &mut XmlTextWriter, score_column: i32) -> Result<(), XmlWriterError> {
    let text = match score_column {
        -1 => "none",
        0 => "A",
        1 => "B",
        7 => "H",
        _ => return Ok(()),
    };
    xmloutput.write_attribute_string("score-column", text)
}

/// Reads the optional `score-column` attribute (`ReadScoreColumnAttribute`); the default is column A (0).
pub fn read_score_column_attribute(xmlinput: &XmlInput) -> i32 {
    let text = xmlinput.get_attribute_string_or("score-column", "").trim().to_uppercase();
    match text.as_str() {
        "A" => 0,
        "B" => 1,
        "H" => 7,
        "NONE" => -1,
        _ => 0, // prior default was column A
    }
}
