//! The constants of `PurplePenCore/Appearance.cs` lines 247 to 384: how a normal course (`NormalCourseAppearance`)
//! and a punch card (`PunchcardAppearance`) look. Only the data is ported. The font substitution of the C#
//! `FontDesc` constructor (Roboto, Roboto Condensed, Arial Narrow, Arial depending on installed fonts) belongs to
//! the drawing phase, so [`FontDesc`] here holds the requested font only.
//!
//! Not ported: the text effect and line kind defaults of `NormalCourseAppearance` (`fontEffectsTextSpecial`,
//! `lineSpecialKind`), which need the drawing enumerations `TextEffects` and `LineKind` (phase 3).

/// A font request: family, style, and em height (`FontDesc` without the installed-font substitution).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontDesc {
    /// The requested family name.
    pub name: &'static str,
    /// True for bold.
    pub bold: bool,
    /// True for italic.
    pub italic: bool,
    /// The em height of the requested font.
    pub em_height: f32,
    /// The em height to use if the requested family is Roboto Condensed and neither it nor Arial Narrow is
    /// installed, so that Arial is used instead (equal to `em_height` for the other fonts).
    pub em_height_no_arial_narrow: f32,
}

impl FontDesc {
    /// A font with the same em height whatever the substitution (`new FontDesc(name, bold, italic, emHeight)`).
    pub const fn new(name: &'static str, bold: bool, italic: bool, em_height: f32) -> FontDesc {
        FontDesc { name, bold, italic, em_height, em_height_no_arial_narrow: em_height }
    }

    /// A font with a separate em height for the Arial fallback (`new FontDesc(..., emHeightNoArialNarrow)`).
    pub const fn with_fallback(
        name: &'static str,
        bold: bool,
        italic: bool,
        em_height: f32,
        em_height_no_arial_narrow: f32,
    ) -> FontDesc {
        FontDesc { name, bold, italic, em_height, em_height_no_arial_narrow }
    }
}

/// The dimensions and colors of objects in the course display (`NormalCourseAppearance`). Units are map
/// units, which are always millimetres.
pub mod normal_course_appearance {
    use super::FontDesc;
    use crate::special_color::SpecialColor;

    /// Thickness of most lines in the map (circles, legs, start triangle, ...).
    pub const LINE_THICKNESS: f32 = 0.35;

    /// Start triangle radius, 2000 standard (also Spr2019).
    pub const START_RADIUS_2000: f32 = 4.04;
    /// Start triangle radius, 2017 standard.
    pub const START_RADIUS_2017: f32 = 3.46;
    /// Control circle outside diameter, 2000 standard.
    pub const CONTROL_OUTSIDE_DIAMETER_2000: f32 = 6.0;
    /// Control circle outside diameter, 2017 standard.
    pub const CONTROL_OUTSIDE_DIAMETER_2017: f32 = 5.35;
    /// Control circle outside diameter, Spr2019 standard.
    pub const CONTROL_OUTSIDE_DIAMETER_SPR_2019: f32 = 6.35;
    /// Finish circle outside diameter, 2000 standard.
    pub const FINISH_OUTSIDE_DIAMETER_2000: f32 = 7.0;
    /// Finish circle outside diameter, 2017 standard.
    pub const FINISH_OUTSIDE_DIAMETER_2017: f32 = 6.35;
    /// Finish circle outside diameter, Spr2019 standard.
    pub const FINISH_OUTSIDE_DIAMETER_SPR_2019: f32 = 7.35;
    /// Finish circle inside diameter, 2000 standard.
    pub const FINISH_INSIDE_DIAMETER_2000: f32 = 5.0;
    /// Finish circle inside diameter, 2017 standard.
    pub const FINISH_INSIDE_DIAMETER_2017: f32 = 4.35;
    /// Finish circle inside diameter, Spr2019 standard.
    pub const FINISH_INSIDE_DIAMETER_SPR_2019: f32 = 5.35;

    /// Diameter of the center dot of a control.
    pub const CENTER_DOT_DIAMETER: f32 = 0.0;
    /// Radius of the crossing point symbol.
    pub const CROSSING_RADIUS: f32 = 2.5;

    /// Length of the map issue point symbol.
    pub const MAP_ISSUE_LENGTH: f32 = 2.5;
    /// Width of the map issue point symbol.
    pub const MAP_ISSUE_WIDTH: f32 = 0.6;

    /// Nominal height of a digit of the control number, top to bottom.
    pub const NOMINAL_CONTROL_NUMBER_HEIGHT: f32 = 4.0;
    /// Factor from the control number height to the em size of the font (5.57 gives the IOF 4 mm digit).
    pub const CONTROL_NUMBER_HEIGHT_FACTOR: f32 = 5.57 / 4.0;
    /// Control number font, Arial.
    pub const CONTROL_NUMBER_FONT_ARIAL: FontDesc =
        FontDesc::new("Arial", false, false, CONTROL_NUMBER_HEIGHT_FACTOR * NOMINAL_CONTROL_NUMBER_HEIGHT);
    /// Control number font, Arial bold.
    pub const CONTROL_NUMBER_FONT_ARIAL_BOLD: FontDesc =
        FontDesc::new("Arial", true, false, CONTROL_NUMBER_HEIGHT_FACTOR * NOMINAL_CONTROL_NUMBER_HEIGHT);
    /// Control number font, Roboto.
    pub const CONTROL_NUMBER_FONT_ROBOTO: FontDesc =
        FontDesc::new("Roboto", false, false, CONTROL_NUMBER_HEIGHT_FACTOR * NOMINAL_CONTROL_NUMBER_HEIGHT);
    /// Control number font, Roboto bold.
    pub const CONTROL_NUMBER_FONT_ROBOTO_BOLD: FontDesc =
        FontDesc::new("Roboto", true, false, CONTROL_NUMBER_HEIGHT_FACTOR * NOMINAL_CONTROL_NUMBER_HEIGHT);

    /// Default distance of the control number from the edge of the control circle.
    pub const CONTROL_NUMBER_CIRCLE_DISTANCE: f32 = 1.825;

    /// Font of the code number in score courses and all controls (em height 4.18 gives a 3 mm digit).
    pub const CONTROL_CODE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", true, false, 4.18, 4.00);

    /// Font of the variation code number in the topology view.
    pub const VARIATION_CODE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", false, false, 4.18, 4.00);

    /// Default distance of the code from the edge of the control circle.
    pub const CODE_CIRCLE_DISTANCE: f32 = 0.325;

    /// Default angle of the control number absent constraints, in radians.
    pub const DEFAULT_CONTROL_NUMBER_ANGLE: f64 = std::f64::consts::PI / 6.0;

    /// Name of the color of the control descriptions (black).
    pub const BLACK_COLOR_NAME: &str = "Black";
    /// OCAD color number of black.
    pub const BLACK_COLOR_OCAD_ID: i16 = 0;
    /// Cyan of black.
    pub const BLACK_COLOR_C: f32 = 0.0;
    /// Magenta of black.
    pub const BLACK_COLOR_M: f32 = 0.0;
    /// Yellow of black.
    pub const BLACK_COLOR_Y: f32 = 0.0;
    /// Key (black) of black.
    pub const BLACK_COLOR_K: f32 = 1.0;

    /// Name of the course color (purple), from ISOM 2017 Appendix 1.
    pub const COURSE_COLOR_NAME: &str = "Purple";
    /// Name of the lower purple.
    pub const LOWER_PURPLE_COLOR_NAME: &str = "Lower purple";
    /// OCAD color number of the course purple.
    pub const COURSE_OCAD_ID: i16 = 11;
    /// OCAD color number of the lower purple.
    pub const LOWER_PURPLE_OCAD_ID: i16 = 12;
    /// Name of the 50% purple.
    pub const PURPLE_50_COLOR_NAME: &str = "50% purple";
    /// OCAD color number of the 50% purple.
    pub const PURPLE_50_OCAD_ID: i16 = 13;
    /// Cyan of the course purple.
    pub const COURSE_COLOR_C: f32 = 0.35;
    /// Magenta of the course purple.
    pub const COURSE_COLOR_M: f32 = 0.85;
    /// Yellow of the course purple.
    pub const COURSE_COLOR_Y: f32 = 0.0;
    /// Key (black) of the course purple.
    pub const COURSE_COLOR_K: f32 = 0.0;

    /// Name of the color of all other controls (light purple).
    pub const ALL_CONTROLS_COLOR_NAME: &str = "Light Purple";
    /// OCAD color number of the light purple.
    pub const ALL_CONTROLS_OCAD_ID: i16 = 34;
    /// OCAD color number of the light purple on the lower layer.
    pub const ALL_CONTROLS_LOWER_PURPLE_OCAD_ID: i16 = 35;
    /// Cyan of the light purple.
    pub const ALL_CONTROLS_COLOR_C: f32 = 0.0;
    /// Magenta of the light purple.
    pub const ALL_CONTROLS_COLOR_M: f32 = 0.5;
    /// Yellow of the light purple.
    pub const ALL_CONTROLS_COLOR_Y: f32 = 0.0;
    /// Key (black) of the light purple.
    pub const ALL_CONTROLS_COLOR_K: f32 = 0.0;

    /// Name pattern of the extra course colors (`{0}` is the number).
    pub const EXTRA_COURSE_COLOR_NAME: &str = "Extra Course {0}";
    /// OCAD color number of the first extra course color.
    pub const EXTRA_COURSE_OCAD_ID: i16 = 37;
    /// Cyan of the extra course colors.
    pub const EXTRA_COURSE_C: [f32; 10] = [0.00, 0.00, 0.75, 1.00, 0.00, 0.45, 0.00, 0.80, 0.15, 0.55];
    /// Magenta of the extra course colors.
    pub const EXTRA_COURSE_M: [f32; 10] = [0.70, 0.25, 0.55, 0.00, 0.00, 0.00, 0.65, 0.25, 0.80, 0.75];
    /// Yellow of the extra course colors.
    pub const EXTRA_COURSE_Y: [f32; 10] = [1.00, 1.00, 0.00, 0.50, 1.00, 0.40, 0.60, 0.00, 0.45, 0.15];
    /// Key (black) of the extra course colors.
    pub const EXTRA_COURSE_K: [f32; 10] = [0.00, 0.35, 0.00, 0.00, 0.50, 0.40, 0.25, 0.25, 0.15, 0.00];

    /// Red, green and blue of the color of the selected item in the map display.
    pub const HIGHLIGHT_COLOR_RGB: [u8; 3] = [255, 70, 0];

    /// Default font family of text specials.
    pub const FONT_NAME_TEXT_SPECIAL: &str = "Roboto";
    /// Default color of text specials.
    pub const FONT_COLOR_TEXT_SPECIAL: SpecialColor = SpecialColor::UPPER_PURPLE;
    /// Default em height of text specials, used when the user clicks instead of dragging.
    pub const EM_HEIGHT_DEFAULT_TEXT_SPECIAL: f32 = 6.0;

    /// Default color of line specials.
    pub const LINE_SPECIAL_COLOR: SpecialColor = SpecialColor::UPPER_PURPLE;
    /// Default width of line specials.
    pub const LINE_SPECIAL_WIDTH: f32 = 0.35;
    /// Default gap size of line specials.
    pub const LINE_SPECIAL_GAP_SIZE: f32 = 0.50;
    /// Default dash size of line specials.
    pub const LINE_SPECIAL_DASH_SIZE: f32 = 2.0;
}

/// How a control description sheet looks (`DescriptionAppearance`, batch 16b). All units are relative to the box
/// size, where a box is 100 units on a side. As for the other appearances, the fonts are the requested ones (the
/// bundled Roboto fonts are always installed), so `em_height` is the height used.
pub mod description_appearance {
    use super::FontDesc;

    /// Thickness of the thick lines of the description.
    pub const THICK_DESCRIPTION_LINE: f32 = 5.0;
    /// Thickness of the thin lines of the description.
    pub const THIN_DESCRIPTION_LINE: f32 = 2.5;

    /// Font of the title lines.
    pub const TITLE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", true, false, 63.0, 56.0);
    /// Font of the control number (column A).
    pub const COLUMN_A_FONT: FontDesc = FontDesc::new("Roboto", true, false, 63.0);
    /// Font of the code (column B).
    pub const COLUMN_B_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", false, false, 63.0, 56.0);
    /// Font of the dimensions (column F).
    pub const COLUMN_F_FONT: FontDesc = FontDesc::new("Roboto", false, false, 50.0);
    /// Font of two dimensions (column F).
    pub const COLUMN_F_SMALL_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", false, false, 45.0, 42.0);
    /// Font of the directive lines.
    pub const DIRECTIVE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", true, false, 63.0, 56.0);
    /// Font of the text version of the description.
    pub const TEXT_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", false, false, 43.0, 40.0);
    /// Font of the text of the key of custom symbols.
    pub const KEY_FONT: FontDesc = FontDesc::with_fallback("Roboto", false, false, 52.0, 52.0);
    /// Font of the other text lines.
    pub const TEXT_LINE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", true, false, 56.0, 50.0);
}

/// How a punch card looks (`PunchcardAppearance`). All units are relative to the box size, where a box is 100
/// units on a side.
pub mod punchcard_appearance {
    use super::FontDesc;

    /// Number of dots per side in the grid.
    pub const GRID_SIZE: i32 = 7;

    /// Thickness of the thick lines.
    pub const THICK_LINE: f32 = 5.0;
    /// Thickness of the thin lines.
    pub const THIN_LINE: f32 = 2.5;

    /// Radius of the dots.
    pub const DOT_RADIUS: f32 = 6.0;

    /// Font of the title line.
    pub const TITLE_FONT: FontDesc = FontDesc::new("Roboto", true, false, 65.0);
    /// Font of the control number (upper left corner).
    pub const CONTROL_NUMBER_FONT: FontDesc = FontDesc::new("Roboto", true, false, 17.0);
    /// Font of the code (upper right corner).
    pub const CODE_FONT: FontDesc = FontDesc::with_fallback("Roboto Condensed", false, false, 15.0, 13.0);
    /// Font of the score (top middle).
    pub const SCORE_FONT: FontDesc = FontDesc::new("Roboto", false, true, 17.0);

    /// Default number of boxes across.
    pub const DEFAULT_BOXES_ACROSS: i32 = 8;
    /// Default number of boxes down.
    pub const DEFAULT_BOXES_DOWN: i32 = 3;
    /// Default direction: left to right.
    pub const DEFAULT_LEFT_TO_RIGHT: bool = true;
    /// Default direction: top to bottom.
    pub const DEFAULT_TOP_TO_BOTTOM: bool = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The derived values agree with the C# expressions.
    #[test]
    fn derived_constants() {
        assert_eq!(normal_course_appearance::CONTROL_NUMBER_FONT_ARIAL.em_height, 5.57f32 / 4.0f32 * 4.0f32);
        assert_eq!(normal_course_appearance::CONTROL_CODE_FONT.em_height_no_arial_narrow, 4.0);
        assert_eq!(normal_course_appearance::EXTRA_COURSE_C.len(), 10);
        assert_eq!(punchcard_appearance::CODE_FONT.em_height, 15.0);
        assert_eq!(normal_course_appearance::FONT_COLOR_TEXT_SPECIAL, normal_course_appearance::LINE_SPECIAL_COLOR);
        assert!((normal_course_appearance::DEFAULT_CONTROL_NUMBER_ANGLE - 0.5235987755982988).abs() < 1e-15);
    }
}
