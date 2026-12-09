//! The color of a special item (`PurplePenCore/SpecialColor.cs`): black, the upper or lower purple of the
//! course, or a custom CMYK color. The text form is what the .ppen files store.

use crate::color::CmykColor;
use pp_dotnet::error::DotNetError;
use pp_dotnet::{fixed_point, xml_convert};
use std::fmt;

/// Which kind of color a [`SpecialColor`] is (`SpecialColor.ColorKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorKind {
    /// Black.
    Black,
    /// The upper purple of the course.
    UpperPurple,
    /// The lower purple of the course.
    LowerPurple,
    /// A custom CMYK color.
    Custom,
}

/// The color of a special item. Two colors are equal when they have the same kind and, for custom colors, the
/// same CMYK components.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecialColor {
    /// The kind of color.
    pub kind: ColorKind,
    /// The CMYK color of a custom color; `None` for the other kinds (`CustomColor`).
    pub custom_color: Option<CmykColor>,
}

impl SpecialColor {
    /// Black (`SpecialColor.Black`).
    pub const BLACK: SpecialColor = SpecialColor { kind: ColorKind::Black, custom_color: None };
    /// The upper purple (`SpecialColor.UpperPurple`).
    pub const UPPER_PURPLE: SpecialColor = SpecialColor { kind: ColorKind::UpperPurple, custom_color: None };
    /// The lower purple (`SpecialColor.LowerPurple`).
    pub const LOWER_PURPLE: SpecialColor = SpecialColor { kind: ColorKind::LowerPurple, custom_color: None };

    /// A custom color from its CMYK components (`new SpecialColor(cyan, magenta, yellow, black)`).
    pub const fn new_cmyk(cyan: f32, magenta: f32, yellow: f32, black: f32) -> SpecialColor {
        SpecialColor { kind: ColorKind::Custom, custom_color: Some(CmykColor::from_cmyk(cyan, magenta, yellow, black)) }
    }

    /// A custom color from a CMYK color (`new SpecialColor(CmykColor)`).
    pub const fn new_custom(color: CmykColor) -> SpecialColor {
        SpecialColor { kind: ColorKind::Custom, custom_color: Some(color) }
    }

    /// A color of one of the three fixed kinds (`new SpecialColor(ColorKind)`); a `Custom` kind gives black.
    pub const fn from_kind(kind: ColorKind) -> SpecialColor {
        match kind {
            ColorKind::UpperPurple => SpecialColor::UPPER_PURPLE,
            ColorKind::LowerPurple => SpecialColor::LOWER_PURPLE,
            ColorKind::Black | ColorKind::Custom => SpecialColor::BLACK,
        }
    }

    /// Parses the text form: `black`, `purple`, `lower-purple`, or four comma separated numbers (cyan, magenta,
    /// yellow, black) in the invariant culture. Anything else is a `FormatException` (`SpecialColor.Parse`).
    pub fn parse(s: &str) -> Result<SpecialColor, DotNetError> {
        match s {
            "black" => Ok(SpecialColor::BLACK),
            "purple" => Ok(SpecialColor::UPPER_PURPLE),
            "lower-purple" => Ok(SpecialColor::LOWER_PURPLE),
            _ => {
                let parts: Vec<&str> = s.split(',').collect();
                if parts.len() != 4 {
                    return Err(DotNetError::Format("The color text does not have four components.".to_string()));
                }
                let c = xml_convert::float_parse_invariant(parts[0])?;
                let m = xml_convert::float_parse_invariant(parts[1])?;
                let y = xml_convert::float_parse_invariant(parts[2])?;
                let k = xml_convert::float_parse_invariant(parts[3])?;
                Ok(SpecialColor::new_cmyk(c, m, y, k))
            }
        }
    }
}

impl fmt::Display for SpecialColor {
    /// `SpecialColor.ToString`: `black`, `purple`, `lower-purple`, or the four components with two decimals and
    /// a point as decimal separator, for example `0.35,0.85,0.00,0.00`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.kind, self.custom_color) {
            (ColorKind::Black, _) => write!(f, "black"),
            (ColorKind::UpperPurple, _) => write!(f, "purple"),
            (ColorKind::LowerPurple, _) => write!(f, "lower-purple"),
            (ColorKind::Custom, Some(c)) => write!(
                f,
                "{},{},{},{}",
                fixed_point::format_f32(c.cyan, fixed_point::DEFAULT_DECIMALS),
                fixed_point::format_f32(c.magenta, fixed_point::DEFAULT_DECIMALS),
                fixed_point::format_f32(c.yellow, fixed_point::DEFAULT_DECIMALS),
                fixed_point::format_f32(c.black, fixed_point::DEFAULT_DECIMALS)
            ),
            (ColorKind::Custom, None) => write!(f, "black"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text form of the fixed kinds and of a custom color, and parsing back.
    #[test]
    fn text_form_round_trips() {
        assert_eq!(SpecialColor::BLACK.to_string(), "black");
        assert_eq!(SpecialColor::UPPER_PURPLE.to_string(), "purple");
        assert_eq!(SpecialColor::LOWER_PURPLE.to_string(), "lower-purple");
        let custom = SpecialColor::new_cmyk(0.35, 0.85, 0.0, 0.0);
        assert_eq!(custom.to_string(), "0.35,0.85,0.00,0.00");
        assert_eq!(SpecialColor::parse("0.35,0.85,0.00,0.00").unwrap(), custom);
        assert_eq!(SpecialColor::parse("black").unwrap(), SpecialColor::BLACK);
        assert_eq!(SpecialColor::parse("purple").unwrap(), SpecialColor::UPPER_PURPLE);
        assert_eq!(SpecialColor::parse("lower-purple").unwrap(), SpecialColor::LOWER_PURPLE);
        assert_eq!(SpecialColor::new_cmyk(0.125, 0.0, 0.0, 1.0).to_string(), "0.12,0.00,0.00,1.00");
    }

    /// Bad texts are format errors; equality follows the kind and the components.
    #[test]
    fn parse_errors_and_equality() {
        assert!(SpecialColor::parse("1,2,3").is_err());
        assert!(SpecialColor::parse("1,2,3,x").is_err());
        assert!(SpecialColor::parse("white").is_err());
        assert_eq!(SpecialColor::parse(" 1 , 0.5,0,0").unwrap(), SpecialColor::new_cmyk(1.0, 0.5, 0.0, 0.0));
        assert_ne!(SpecialColor::BLACK, SpecialColor::UPPER_PURPLE);
        assert_ne!(SpecialColor::new_cmyk(0.0, 0.0, 0.0, 1.0), SpecialColor::BLACK);
        assert_eq!(SpecialColor::from_kind(ColorKind::LowerPurple), SpecialColor::LOWER_PURPLE);
    }
}
