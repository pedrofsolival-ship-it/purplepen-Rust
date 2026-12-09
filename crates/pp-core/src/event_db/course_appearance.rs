//! `MapType`, `ItemScaling`, `PurpleColorBlend` and `CourseAppearance` of `EventDB.cs`.

use crate::appearance::normal_course_appearance as nca;

/// The type of map (`MapType`).
#[allow(clippy::upper_case_acronyms)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MapType {
    /// No map.
    #[default]
    None,
    /// An OCAD or OpenOrienteering Mapper map.
    OCAD,
    /// A bitmap map.
    Bitmap,
    /// A PDF map.
    PDF,
}

/// The type of item scaling (`ItemScaling`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ItemScaling {
    /// Objects stay the same on different print scales (ISOM 2000 style).
    #[default]
    None,
    /// Objects scale relative to the map scale.
    RelativeToMap,
    /// Objects scale relative to 1:15000 (ISOM 2017 style).
    RelativeTo15000,
}

impl ItemScaling {
    /// The name of the value (`ToString()`), as written in the `scale-sizes` attribute.
    pub fn name(self) -> &'static str {
        match self {
            ItemScaling::None => "None",
            ItemScaling::RelativeToMap => "RelativeToMap",
            ItemScaling::RelativeTo15000 => "RelativeTo15000",
        }
    }

    /// Parses a name or a number like `Enum.Parse(typeof(ItemScaling), text)`; `None` when the text is neither
    /// (an `ArgumentException` in C#).
    pub fn parse(text: &str) -> Option<ItemScaling> {
        match text.trim() {
            "None" | "0" => Some(ItemScaling::None),
            "RelativeToMap" | "1" => Some(ItemScaling::RelativeToMap),
            "RelativeTo15000" | "2" => Some(ItemScaling::RelativeTo15000),
            _ => None,
        }
    }
}

/// The type of blending for purple colors (`PurpleColorBlend`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PurpleColorBlend {
    /// No blending.
    None,
    /// Blend the purple with the map.
    #[default]
    Blend,
    /// An upper and a lower purple, the lower one drawn above a given map layer.
    UpperLowerPurple,
}

/// Describes the appearance of the courses (`CourseAppearance`).
#[derive(Debug, Clone)]
pub struct CourseAppearance {
    /// Ratio to apply to control circles and other point features (`controlCircleSize`).
    pub control_circle_size: f32,
    /// Ratio to apply to the width of lines (`lineWidth`).
    pub line_width: f32,
    /// Ratio to apply to the size of control numbers (`numberHeight`).
    pub number_height: f32,
    /// Center dot diameter, or 0 for no center dot (`centerDotDiameter`).
    pub center_dot_diameter: f32,
    /// Is the number bold (`numberBold`).
    pub number_bold: bool,
    /// Use the Roboto font for numbers (`numberRoboto`).
    pub number_roboto: bool,
    /// Width of the outline of the numbers (`numberOutlineWidth`).
    pub number_outline_width: f32,
    /// Size in mm of the automatic gap in legs (`autoLegGapSize`).
    pub auto_leg_gap_size: f32,
    /// What type of blending for the purple color (`purpleColorBlend`).
    pub purple_color_blend: PurpleColorBlend,
    /// The map layer immediately below the lower purple; only used for `UpperLowerPurple`
    /// (`mapLayerForLowerPurple`).
    pub map_layer_for_lower_purple: i32,
    /// If true, use the default purple color, which usually comes from the map (`useDefaultPurple`).
    pub use_default_purple: bool,
    /// Cyan of the purple color to use if `use_default_purple` is false (`purpleC`).
    pub purple_c: f32,
    /// Magenta of the purple color (`purpleM`).
    pub purple_m: f32,
    /// Yellow of the purple color (`purpleY`).
    pub purple_y: f32,
    /// Black of the purple color (`purpleK`).
    pub purple_k: f32,
    /// If true, descriptions in purple instead of black (`descriptionsPurple`).
    pub descriptions_purple: bool,
    /// If true, use the overprint effect when rendering an OCAD map (`useOcadOverprint`).
    pub use_ocad_overprint: bool,
    /// Which ISOM standard to use: `2000`, `2017` or `Spr2019` (`mapStandard`).
    pub map_standard: String,
    /// How objects scale with the map on different print scales (`itemScaling`).
    pub item_scaling: ItemScaling,
}

impl Default for CourseAppearance {
    /// The field initializers of the C# class.
    fn default() -> Self {
        CourseAppearance {
            control_circle_size: 1.0,
            line_width: 1.0,
            number_height: 1.0,
            center_dot_diameter: 0.0,
            number_bold: false,
            number_roboto: true,
            number_outline_width: 0.0,
            auto_leg_gap_size: 3.5,
            purple_color_blend: PurpleColorBlend::Blend,
            map_layer_for_lower_purple: 0,
            use_default_purple: true,
            purple_c: 0.0,
            purple_m: 0.0,
            purple_y: 0.0,
            purple_k: 0.0,
            descriptions_purple: false,
            use_ocad_overprint: false,
            map_standard: "2000".to_string(),
            item_scaling: ItemScaling::None,
        }
    }
}

impl CourseAppearance {
    /// Outside diameter of a control circle (`ControlCircleOutsideDiameter`).
    pub fn control_circle_outside_diameter(&self) -> f32 {
        let diameter = match self.map_standard.as_str() {
            "2017" => nca::CONTROL_OUTSIDE_DIAMETER_2017,
            "Spr2019" => nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
            _ => nca::CONTROL_OUTSIDE_DIAMETER_2000,
        };
        diameter * self.control_circle_size
    }

    /// Outside diameter of the outer finish circle (`FinishCircleOutsideDiameter`).
    pub fn finish_circle_outside_diameter(&self) -> f32 {
        let diameter = match self.map_standard.as_str() {
            "2017" => nca::FINISH_OUTSIDE_DIAMETER_2017,
            "Spr2019" => nca::FINISH_OUTSIDE_DIAMETER_SPR_2019,
            _ => nca::FINISH_OUTSIDE_DIAMETER_2000,
        };
        diameter * self.control_circle_size
    }

    /// Outside diameter of the inner finish circle (`FinishCircleInsideDiameter`).
    pub fn finish_circle_inside_diameter(&self) -> f32 {
        let diameter = match self.map_standard.as_str() {
            "2017" => nca::FINISH_INSIDE_DIAMETER_2017,
            "Spr2019" => nca::FINISH_INSIDE_DIAMETER_SPR_2019,
            _ => nca::FINISH_INSIDE_DIAMETER_2000,
        };
        ((diameter + nca::LINE_THICKNESS) * self.control_circle_size) - (self.line_width * nca::LINE_THICKNESS)
    }

    /// Radius of the start triangle (`StartRadius`).
    pub fn start_radius(&self) -> f32 {
        let radius = if self.map_standard == "2017" { nca::START_RADIUS_2017 } else { nca::START_RADIUS_2000 };
        radius * self.control_circle_size
    }
}

impl PartialEq for CourseAppearance {
    /// Equality of appearances (`CourseAppearance.Equals`): the lower purple layer only counts for
    /// `UpperLowerPurple`, and the purple color only when the default purple is not used.
    fn eq(&self, other: &Self) -> bool {
        self.control_circle_size == other.control_circle_size
            && self.line_width == other.line_width
            && self.center_dot_diameter == other.center_dot_diameter
            && self.number_height == other.number_height
            && self.number_bold == other.number_bold
            && self.number_roboto == other.number_roboto
            && self.number_outline_width == other.number_outline_width
            && self.auto_leg_gap_size == other.auto_leg_gap_size
            && self.use_default_purple == other.use_default_purple
            && self.purple_color_blend == other.purple_color_blend
            && (self.purple_color_blend != PurpleColorBlend::UpperLowerPurple
                || self.map_layer_for_lower_purple == other.map_layer_for_lower_purple)
            && (self.use_default_purple
                || (self.purple_c == other.purple_c
                    && self.purple_m == other.purple_m
                    && self.purple_y == other.purple_y
                    && self.purple_k == other.purple_k))
            && self.descriptions_purple == other.descriptions_purple
            && self.use_ocad_overprint == other.use_ocad_overprint
            && self.map_standard == other.map_standard
            && self.item_scaling == other.item_scaling
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sizes follow the map standard, and equality ignores the unused fields.
    #[test]
    fn sizes_and_equality() {
        let mut a = CourseAppearance::default();
        assert_eq!(a.control_circle_outside_diameter(), 6.0);
        assert_eq!(a.finish_circle_outside_diameter(), 7.0);
        assert_eq!(a.start_radius(), 4.04);
        a.map_standard = "2017".to_string();
        a.control_circle_size = 2.0;
        assert_eq!(a.control_circle_outside_diameter(), 10.7);
        assert_eq!(a.start_radius(), 6.92);
        assert_eq!(a.finish_circle_inside_diameter(), (4.35_f32 + 0.35) * 2.0 - 0.35);

        let mut b = a.clone();
        b.purple_c = 0.5;
        b.map_layer_for_lower_purple = 3;
        assert_eq!(a, b);
        b.use_default_purple = false;
        assert_ne!(a, b);
        assert_eq!(ItemScaling::parse("RelativeTo15000"), Some(ItemScaling::RelativeTo15000));
        assert_eq!(ItemScaling::parse("1"), Some(ItemScaling::RelativeToMap));
        assert_eq!(ItemScaling::parse("x"), None);
        assert_eq!(ItemScaling::RelativeToMap.name(), "RelativeToMap");
    }
}
