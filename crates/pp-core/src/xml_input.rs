//! The XML reader of the .ppen format (`PurplePenCore/XmlInput.cs`). The reader itself is shared with the map
//! model and lives in `pp_map::ocad::xml_input` (pp-map is the lowest crate that has `quick-xml`, and pp-core
//! depends on it); it is re-exported here under the original path. What needs a type of the data core, the
//! color attribute, is added to `XmlInput` by the [`XmlInputColor`] extension trait.

pub use pp_map::ocad::xml_input::{
    XmlException, XmlFileFormatException, XmlInput, XmlInputError, XmlNodeType, decode_xml_bytes, resolve_reference,
    unescape_attribute,
};

use crate::special_color::SpecialColor;

/// Reading a color attribute (`XmlInput.GetAttributeColor`), which needs the `SpecialColor` of the data core.
pub trait XmlInputColor {
    /// Gets an optional color attribute (`GetAttributeColor`); a badly formed color is a format error.
    fn get_attribute_color(&self, name: &str, def_value: SpecialColor) -> Result<SpecialColor, XmlInputError>;
}

impl XmlInputColor for XmlInput {
    /// Gets an optional color attribute; a missing or empty one gives the default.
    fn get_attribute_color(&self, name: &str, def_value: SpecialColor) -> Result<SpecialColor, XmlInputError> {
        match self.get_attribute_string_option(name) {
            Some(value) => SpecialColor::parse(&value)
                .map_err(|_| self.bad_xml(&format!("Bad format for color attribute '{name}'"))),
            None => Ok(def_value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pp_dotnet::error::DotNetError;

    /// The color attribute and conversion errors.
    #[test]
    fn color_and_conversion_attributes() {
        let x = XmlInput::from_text("<a c=\"0.1,0.2,0.3,0.4\" bad=\"x,y\" i=\"zz\" f=\"1e\"/>", "f").unwrap();
        assert_eq!(
            x.get_attribute_color("c", SpecialColor::BLACK).unwrap(),
            SpecialColor::new_cmyk(0.1, 0.2, 0.3, 0.4)
        );
        assert_eq!(x.get_attribute_color("missing", SpecialColor::UPPER_PURPLE).unwrap(), SpecialColor::UPPER_PURPLE);
        assert!(matches!(x.get_attribute_color("bad", SpecialColor::BLACK), Err(XmlInputError::FileFormat(_))));
        assert!(matches!(x.get_attribute_int("i"), Err(XmlInputError::Convert(DotNetError::Format(_)))));
        assert!(matches!(x.get_attribute_float("f"), Err(XmlInputError::Convert(_))));
    }
}
