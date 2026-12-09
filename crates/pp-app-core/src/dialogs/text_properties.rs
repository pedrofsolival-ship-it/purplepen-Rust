//! `TextPropertiesDialogViewModel`: the text, the font and the color of a text on the map.

use crate::{SharedController, lock_controller};
use pp_core::appearance::normal_course_appearance as nca;
use pp_core::course_formatter::text_effects;
use pp_core::course_obj::em_height_to_digit_height_ratio;
use pp_core::special_color::{ColorKind, SpecialColor};
use pp_dotnet::culture::compare_strings;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::PointF;
use pp_graphics::graphics_target::{FontLoader, GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextMetrics};

/// `TextPropertiesDialogViewModel`. The `TextExpander` of C# (the `ExpandText` of the controller) is the field
/// `controller`; the `decimal` property `FontSize` is an `f64`.
#[derive(Clone)]
pub struct TextPropertiesDialogViewModel {
    /// `DialogTitle`.
    pub dialog_title: String,
    /// `HelpTopic`.
    pub help_topic: String,
    /// `UsageText`.
    pub usage_text: String,
    /// `AllowSpecialTextInsert`.
    pub allow_special_text_insert: bool,
    /// The controller that expands the text macros of the sample (`TextExpander`).
    pub controller: Option<SharedController>,
    /// `UserText`.
    pub user_text: String,
    /// `FontName`.
    pub font_name: String,
    /// `FontBold`.
    pub font_bold: bool,
    /// `FontItalic`.
    pub font_italic: bool,
    /// `Color`; black when it is not set.
    pub color: Option<SpecialColor>,
    /// `FontSize`.
    pub font_size: f64,
    /// `FontSizeAutomatic`.
    pub font_size_automatic: bool,
    /// `PurpleColor`.
    pub purple_color: CmykColor,
}

impl Default for TextPropertiesDialogViewModel {
    fn default() -> Self {
        TextPropertiesDialogViewModel {
            dialog_title: String::new(),
            help_topic: "EditAddText.htm".to_string(),
            usage_text: String::new(),
            allow_special_text_insert: true,
            controller: None,
            user_text: String::new(),
            font_name: "Arial".to_string(),
            font_bold: false,
            font_italic: false,
            color: Some(SpecialColor::BLACK),
            font_size: 5.0,
            font_size_automatic: false,
            purple_color: CmykColor::from_cmyk(
                nca::COURSE_COLOR_C,
                nca::COURSE_COLOR_M,
                nca::COURSE_COLOR_Y,
                nca::COURSE_COLOR_K,
            ),
        }
    }
}

/// `GetCurrentCmykColor` of the text and line dialogs: the color of a special color, the purple of the dialog
/// for the purples.
pub fn current_cmyk_color(color: Option<SpecialColor>, purple_color: CmykColor) -> CmykColor {
    let black = CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0);
    let color = color.unwrap_or(SpecialColor::BLACK);
    match color.kind {
        ColorKind::UpperPurple | ColorKind::LowerPurple => purple_color,
        ColorKind::Custom => color.custom_color.unwrap_or(black),
        _ => black,
    }
}

impl TextPropertiesDialogViewModel {
    /// `FontNames`: the font families, sorted ignoring case (`Services.FontLoader.GetFontFamilies`).
    pub fn font_names(font_loader: &dyn FontLoader) -> Vec<String> {
        let mut names = font_loader.get_font_families();
        names.sort_by(|a, b| compare_strings(&a.to_lowercase(), &b.to_lowercase()).cmp(&0));
        names
    }

    /// `IsOkEnabled`.
    pub fn is_ok_enabled(&self) -> bool {
        !self.user_text.is_empty()
    }

    /// `IsFontSizeEnabled`.
    pub fn is_font_size_enabled(&self) -> bool {
        !self.font_size_automatic
    }

    /// `TextEffects`.
    pub fn text_effects(&self) -> TextEffects {
        text_effects(self.font_bold, self.font_italic)
    }

    /// `GetCurrentCmykColor`.
    pub fn current_cmyk_color(&self) -> CmykColor {
        current_cmyk_color(self.color, self.purple_color)
    }

    /// `TextExpander`: the text with its macros expanded, or as it is without a controller or when expanding
    /// fails. It locks the controller, so it is run by the drawing of the interface and not inside
    /// `show_dialog` or `close`.
    pub fn expand_text(&self, text: &str) -> String {
        match &self.controller {
            Some(shared) => lock_controller(shared).expand_text(text).unwrap_or_else(|_| text.to_string()),
            None => text.to_string(),
        }
    }

    /// `DrawSample`: draws the text of the sample, centered vertically in a region.
    pub fn draw_sample(
        &self,
        target: &mut dyn GraphicsTarget,
        text_metrics: &dyn TextMetrics,
        region_width: f32,
        region_height: f32,
    ) -> GraphicsResult<()> {
        let _ = region_width;
        target.push_anti_aliasing(true)?;
        let text = self.expand_text(&self.user_text);
        if text.is_empty() {
            return target.pop_anti_aliasing();
        }
        let effects = self.text_effects();
        let em_height = if self.font_size_automatic {
            region_height * 0.7
        } else {
            (region_height / 10.0)
                * self.font_size as f32
                * em_height_to_digit_height_ratio(text_metrics, &self.font_name, effects)?
        };
        let font_key = GraphicsKey::new();
        let brush_key = GraphicsKey::new();
        target.create_font(font_key, &self.font_name, em_height, effects)?;
        target.create_solid_brush(brush_key, self.current_cmyk_color())?;
        let face = text_metrics.get_text_face_metrics(&self.font_name, em_height, effects)?;
        let text_size = face.get_text_size(&text);
        let y_offset = ((region_height - text_size.height) / 2.0).max(0.0);
        target.draw_text(&text, font_key, brush_key, PointF { x: 0.0, y: y_offset })?;
        target.pop_anti_aliasing()
    }
}
