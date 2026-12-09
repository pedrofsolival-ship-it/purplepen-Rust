//! `CourseAppearanceDialogViewModel`: the appearance of the courses. The `decimal` properties of C# are `f64`;
//! the conversion `(decimal)float` (which rounds to 7 significant digits) is [`decimal_from_f32`].

use pp_core::appearance::normal_course_appearance as nca;
use pp_core::event_db::{CourseAppearance, ItemScaling, PurpleColorBlend};

/// `(decimal)value` for a `float`: rounded to 7 significant digits.
pub fn decimal_from_f32(value: f32) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return f64::from(value);
    }
    format!("{:.6e}", f64::from(value)).parse::<f64>().unwrap_or_else(|_| f64::from(value))
}

/// `CourseAppearanceDialogViewModel`.
#[derive(Debug, Clone)]
pub struct CourseAppearanceDialogViewModel {
    /// `DefaultPurpleC`.
    pub default_purple_c: f32,
    /// `DefaultPurpleM`.
    pub default_purple_m: f32,
    /// `DefaultPurpleY`.
    pub default_purple_y: f32,
    /// `DefaultPurpleK`.
    pub default_purple_k: f32,
    /// `MapStandard`.
    pub map_standard: String,
    /// `ControlCircleDiameter` (decimal).
    pub control_circle_diameter: f64,
    /// `LineWidth` (decimal).
    pub line_width: f64,
    /// `CenterDotDiameter` (decimal).
    pub center_dot_diameter: f64,
    /// `NumberHeight` (decimal).
    pub number_height: f64,
    /// `ControlNumberStyleIndex`: 0 Arial, 1 Arial bold, 2 Roboto, 3 Roboto bold.
    pub control_number_style_index: i32,
    /// `OutlineWidth` (decimal).
    pub outline_width: f64,
    /// `LegGapSize` (decimal).
    pub leg_gap_size: f64,
    /// `ScaleItemSizesIndex`: 0 none, 1 relative to the map, 2 relative to 1:15000.
    pub scale_item_sizes_index: i32,
    /// `SelectedMapLayerIndex`, -1 for none.
    pub selected_map_layer_index: i32,
    /// `Cyan` (percent, decimal).
    pub cyan: f64,
    /// `Magenta`.
    pub magenta: f64,
    /// `Yellow`.
    pub yellow: f64,
    /// `Black`.
    pub black: f64,
    /// `DescriptionColorIndex`: 0 black, 1 purple.
    pub description_color_index: i32,
    /// `UseOverprint`.
    pub use_overprint: bool,
    uses_ocad_map: bool,
    underlying_map_layers: Vec<(i32, String)>,
    use_iof_standard_sizes: bool,
    use_default_purple: bool,
    blend_purple_index: i32,
}

impl Default for CourseAppearanceDialogViewModel {
    /// The constructor of C#: the default purple of the program and the settings of a new `CourseAppearance`.
    fn default() -> Self {
        let mut vm = CourseAppearanceDialogViewModel {
            default_purple_c: nca::COURSE_COLOR_C,
            default_purple_m: nca::COURSE_COLOR_M,
            default_purple_y: nca::COURSE_COLOR_Y,
            default_purple_k: nca::COURSE_COLOR_K,
            map_standard: "2000".to_string(),
            control_circle_diameter: 6.0,
            line_width: 0.35,
            center_dot_diameter: 0.0,
            number_height: 4.0,
            control_number_style_index: 2,
            outline_width: 0.0,
            leg_gap_size: 3.5,
            scale_item_sizes_index: 0,
            selected_map_layer_index: -1,
            cyan: 0.0,
            magenta: 0.0,
            yellow: 0.0,
            black: 0.0,
            description_color_index: 0,
            use_overprint: false,
            uses_ocad_map: false,
            underlying_map_layers: Vec::new(),
            use_iof_standard_sizes: false,
            use_default_purple: true,
            blend_purple_index: 1,
        };
        vm.set_settings(&CourseAppearance::default());
        vm
    }
}

impl CourseAppearanceDialogViewModel {
    /// `MapLayerNames`.
    pub fn map_layer_names(&self) -> Vec<&str> {
        self.underlying_map_layers.iter().map(|(_, name)| name.as_str()).collect()
    }

    /// `SetMapLayers`: the layers of the map (OCAD id and name). Call it before [`Self::set_settings`].
    pub fn set_map_layers(&mut self, map_layers: Vec<(i32, String)>) {
        self.underlying_map_layers = map_layers;
    }

    /// `UsesOcadMap`.
    pub fn uses_ocad_map(&self) -> bool {
        self.uses_ocad_map
    }

    /// Sets `UsesOcadMap` (`OnUsesOcadMapChanged`): without an OCAD map there is no lower purple.
    pub fn set_uses_ocad_map(&mut self, value: bool) {
        if self.uses_ocad_map == value {
            return;
        }
        self.uses_ocad_map = value;
        if !value && self.blend_purple_index == 2 {
            self.blend_purple_index = 1;
        }
    }

    /// `ShowLayerOption`.
    pub fn show_layer_option(&self) -> bool {
        self.uses_ocad_map
    }

    /// `AdvancedEnabled`.
    pub fn advanced_enabled(&self) -> bool {
        self.uses_ocad_map
    }

    /// `UseIofStandardSizes`.
    pub fn use_iof_standard_sizes(&self) -> bool {
        self.use_iof_standard_sizes
    }

    /// Sets `UseIofStandardSizes` (`OnUseIofStandardSizesChanged`): the standard sizes are copied to the fields.
    pub fn set_use_iof_standard_sizes(&mut self, value: bool) {
        if self.use_iof_standard_sizes == value {
            return;
        }
        self.use_iof_standard_sizes = value;
        if value {
            self.control_circle_diameter = self.standard_control_circle_diameter();
            self.line_width = decimal_from_f32(nca::LINE_THICKNESS);
            self.number_height = decimal_from_f32(nca::NOMINAL_CONTROL_NUMBER_HEIGHT);
            self.center_dot_diameter = decimal_from_f32(nca::CENTER_DOT_DIAMETER);
        }
    }

    /// `SizesEnabled`.
    pub fn sizes_enabled(&self) -> bool {
        !self.use_iof_standard_sizes
    }

    /// `UseDefaultPurple`.
    pub fn use_default_purple(&self) -> bool {
        self.use_default_purple
    }

    /// Sets `UseDefaultPurple` (`OnUseDefaultPurpleChanged`): the default purple is copied to the fields.
    pub fn set_use_default_purple(&mut self, value: bool) {
        if self.use_default_purple == value {
            return;
        }
        self.use_default_purple = value;
        if value {
            self.set_cmyk(self.default_purple_c, self.default_purple_m, self.default_purple_y, self.default_purple_k);
        }
    }

    /// `CmykEnabled`.
    pub fn cmyk_enabled(&self) -> bool {
        !self.use_default_purple
    }

    /// `BlendPurpleIndex`: 0 none, 1 blend, 2 upper and lower purple.
    pub fn blend_purple_index(&self) -> i32 {
        self.blend_purple_index
    }

    /// Sets `BlendPurpleIndex`.
    pub fn set_blend_purple_index(&mut self, value: i32) {
        self.blend_purple_index = value;
    }

    /// `IsLayerBlend`.
    pub fn is_layer_blend(&self) -> bool {
        self.blend_purple_index == 2
    }

    /// `LayerOptionOpacity`.
    pub fn layer_option_opacity(&self) -> f64 {
        if self.is_layer_blend() { 1.0 } else { 0.0 }
    }

    fn standard_control_circle_diameter(&self) -> f64 {
        decimal_from_f32(match self.map_standard.as_str() {
            "2017" => nca::CONTROL_OUTSIDE_DIAMETER_2017,
            "Spr2019" => nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
            _ => nca::CONTROL_OUTSIDE_DIAMETER_2000,
        })
    }

    fn set_cmyk(&mut self, c: f32, m: f32, y: f32, k: f32) {
        self.cyan = decimal_from_f32(c * 100.0);
        self.magenta = decimal_from_f32(m * 100.0);
        self.yellow = decimal_from_f32(y * 100.0);
        self.black = decimal_from_f32(k * 100.0);
    }

    /// `Settings` (get): the appearance assembled from the fields.
    pub fn settings(&self) -> CourseAppearance {
        let mut result = CourseAppearance { map_standard: self.map_standard.clone(), ..CourseAppearance::default() };
        if self.use_iof_standard_sizes {
            result.line_width = 1.0;
            result.number_height = 1.0;
            result.control_circle_size = 1.0;
            result.center_dot_diameter = 0.0;
        } else {
            let outside = match self.map_standard.as_str() {
                "2017" => nca::CONTROL_OUTSIDE_DIAMETER_2017,
                "Spr2019" => nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
                _ => nca::CONTROL_OUTSIDE_DIAMETER_2000,
            };
            result.control_circle_size = self.control_circle_diameter as f32 / outside;
            result.line_width = self.line_width as f32 / nca::LINE_THICKNESS;
            result.center_dot_diameter = self.center_dot_diameter as f32;
            result.number_height = self.number_height as f32 / nca::NOMINAL_CONTROL_NUMBER_HEIGHT;
        }
        match self.control_number_style_index {
            0 => (result.number_bold, result.number_roboto) = (false, false),
            1 => (result.number_bold, result.number_roboto) = (true, false),
            2 => (result.number_bold, result.number_roboto) = (false, true),
            3 => (result.number_bold, result.number_roboto) = (true, true),
            _ => {}
        }
        result.number_outline_width = self.outline_width as f32;
        result.auto_leg_gap_size = self.leg_gap_size as f32;
        match self.scale_item_sizes_index {
            0 => result.item_scaling = ItemScaling::None,
            1 => result.item_scaling = ItemScaling::RelativeToMap,
            2 => result.item_scaling = ItemScaling::RelativeTo15000,
            _ => {}
        }
        result.purple_color_blend = match self.blend_purple_index {
            1 => PurpleColorBlend::Blend,
            2 => PurpleColorBlend::UpperLowerPurple,
            _ => PurpleColorBlend::None,
        };
        result.map_layer_for_lower_purple = usize::try_from(self.selected_map_layer_index)
            .ok()
            .and_then(|i| self.underlying_map_layers.get(i))
            .map_or(-1, |(id, _)| *id);
        result.use_default_purple = self.use_default_purple;
        result.purple_c = (self.cyan / 100.0) as f32;
        result.purple_m = (self.magenta / 100.0) as f32;
        result.purple_y = (self.yellow / 100.0) as f32;
        result.purple_k = (self.black / 100.0) as f32;
        result.descriptions_purple = self.description_color_index == 1;
        result.use_ocad_overprint = self.use_overprint;
        result
    }

    /// `Settings` (set): the fields from an appearance. The layers of the map must be set before.
    pub fn set_settings(&mut self, value: &CourseAppearance) {
        self.map_standard = value.map_standard.clone();
        let standard_sizes = value.control_circle_size == 1.0
            && value.line_width == 1.0
            && value.number_height == 1.0
            && value.center_dot_diameter == 0.0;
        self.set_use_iof_standard_sizes(standard_sizes);
        let outside = match self.map_standard.as_str() {
            "2017" => nca::CONTROL_OUTSIDE_DIAMETER_2017,
            "Spr2019" => nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
            _ => nca::CONTROL_OUTSIDE_DIAMETER_2000,
        };
        self.control_circle_diameter = decimal_from_f32(outside * value.control_circle_size);
        self.line_width = decimal_from_f32(nca::LINE_THICKNESS * value.line_width);
        self.center_dot_diameter = decimal_from_f32(value.center_dot_diameter);
        self.number_height = decimal_from_f32(nca::NOMINAL_CONTROL_NUMBER_HEIGHT * value.number_height);
        self.control_number_style_index = match (value.number_bold, value.number_roboto) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        };
        self.outline_width = decimal_from_f32(value.number_outline_width);
        self.leg_gap_size = decimal_from_f32(value.auto_leg_gap_size);
        self.scale_item_sizes_index = match value.item_scaling {
            ItemScaling::None => 0,
            ItemScaling::RelativeToMap => 1,
            ItemScaling::RelativeTo15000 => 2,
        };
        self.set_use_default_purple(value.use_default_purple);
        if value.use_default_purple {
            self.set_cmyk(self.default_purple_c, self.default_purple_m, self.default_purple_y, self.default_purple_k);
        } else {
            self.set_cmyk(value.purple_c, value.purple_m, value.purple_y, value.purple_k);
        }
        self.blend_purple_index = match value.purple_color_blend {
            PurpleColorBlend::None => 0,
            PurpleColorBlend::Blend => 1,
            PurpleColorBlend::UpperLowerPurple => 2,
        };
        if let Some(index) =
            self.underlying_map_layers.iter().position(|(id, _)| *id == value.map_layer_for_lower_purple)
        {
            self.selected_map_layer_index = index as i32;
        }
        self.description_color_index = i32::from(value.descriptions_purple);
        self.use_overprint = value.use_ocad_overprint;
    }
}
