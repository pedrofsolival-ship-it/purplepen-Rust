//! The text objects (`TextCourseObj` and its subclasses): control numbers, control codes, variation codes and
//! the text specials (`BasicTextCourseObj`), whose text fits a rectangle or has a given digit height.
//!
//! Deviation: the text metrics (`Services.TextMetricsProvider`) are passed to the constructors and kept in the
//! object; a failure of the metrics is an error of the constructor (an exception in C#).

use super::{
    CourseObj, CourseObjError, ObjSymDefKey, Shape, SpecialColorKey, SymDefDict, SymDefDictKey, add_symdef, f2,
    rect_handles, transform_distance,
};
use crate::appearance::FontDesc;
use crate::appearance::normal_course_appearance as nca;
use crate::event_db::{ControlPoint, CourseAppearance, CourseControl, Special};
use crate::geometry::{PointF, RectangleF, SizeF, rect_from_points};
use crate::image_resources::ImageResource;
use crate::matrix::Matrix;
use crate::object_store::Id;
use crate::special_color::{ColorKind, SpecialColor};
use crate::sym_path::SymPath;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextMetrics};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::Map;
use pp_map::sym_def::{
    Framing, FramingStyle, LineStyle, PreferredSymbolKind, SymDefHandle, TextFont, TextSymDef,
    TextSymDefHorizAlignment, TextSymDefVertAlignment,
};
use pp_map::symbol::TextSymbol;
use std::fmt;
use std::sync::Arc;

/// The kinds of text objects, with their own fields.
#[derive(Debug, Clone, PartialEq)]
pub enum TextKind {
    /// A control number (`ControlNumberCourseObj`).
    ControlNumber {
        /// The point the text is centered on (`centerPoint`).
        center_point: PointF,
    },
    /// A control code (`CodeCourseObj`).
    Code {
        /// The point the text is centered on (`centerPoint`).
        center_point: PointF,
    },
    /// A variation code (`VariationCodeCourseObj`).
    VariationCode {
        /// The point the text is centered on (`centerPoint`).
        center_point: PointF,
    },
    /// Text in a bounding rectangle, sized to fit it or of a given digit height (`BasicTextCourseObj`).
    BasicText {
        /// The bounding rectangle (`rectBounding`).
        rect_bounding: RectangleF,
        /// The height of a digit, -1 for automatic sizing (`fontDigitHeight`).
        font_digit_height: f32,
        /// The pen of the outline (`penKey`).
        pen_key: GraphicsKey,
    },
}

impl TextKind {
    /// The C# class name without `CourseObj`.
    pub fn type_name(&self) -> &'static str {
        match self {
            TextKind::ControlNumber { .. } => "ControlNumber",
            TextKind::Code { .. } => "Code",
            TextKind::VariationCode { .. } => "VariationCode",
            TextKind::BasicText { .. } => "BasicText",
        }
    }

    /// The name of the text definition created (`SymDefName`).
    fn sym_def_name(&self) -> &'static str {
        match self {
            TextKind::ControlNumber { .. } => "Control number",
            TextKind::Code { .. } => "Control code",
            TextKind::VariationCode { .. } => "Variation code",
            TextKind::BasicText { .. } => "Text",
        }
    }

    /// The integer part of the number of the text definition (`OcadIdIntegerPart`).
    fn ocad_id_integer_part(&self) -> i32 {
        match self {
            TextKind::ControlNumber { .. } => 703,
            TextKind::Code { .. } => 720,
            TextKind::VariationCode { .. } => 721,
            TextKind::BasicText { .. } => 730,
        }
    }
}

/// A text object (`TextCourseObj`). Its scale ratio is always 1 and its appearance the default one.
#[derive(Clone)]
pub struct TextObj {
    /// The text (`text`).
    pub text: String,
    /// The top left of the text (`topLeft`).
    pub top_left: PointF,
    /// The font name (`fontName`).
    pub font_name: String,
    /// The font style (`textEffects`).
    pub text_effects: TextEffects,
    /// The font color (`fontColor`).
    pub font_color: SpecialColor,
    /// The em height of the font (`emHeight`).
    em_height: f32,
    /// The width of the white outline, 0 for none (`outlineWidth`).
    outline_width: f32,
    /// The size of the text (`size`).
    size: SizeF,
    /// The font on the highlight target (`fontKey`).
    font_key: GraphicsKey,
    /// The text metrics (`Services.TextMetricsProvider`).
    metrics: Arc<dyn TextMetrics>,
    /// The kind and its fields.
    pub kind: TextKind,
}

impl fmt::Debug for TextObj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextObj")
            .field("text", &self.text)
            .field("top_left", &self.top_left)
            .field("font_name", &self.font_name)
            .field("text_effects", &self.text_effects)
            .field("font_color", &self.font_color)
            .field("em_height", &self.em_height)
            .field("outline_width", &self.outline_width)
            .field("size", &self.size)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl PartialEq for TextObj {
    /// `TextCourseObj.Equals`: text, top left, font name, style, color and em height (not the outline width).
    fn eq(&self, other: &TextObj) -> bool {
        self.text == other.text
            && self.top_left == other.top_left
            && self.font_name == other.font_name
            && self.text_effects == other.text_effects
            && self.font_color == other.font_color
            && self.em_height == other.em_height
    }
}

/// The `TextEffects` of a font description (`FontDesc.TextEffects`).
fn effects_of(font: &FontDesc) -> TextEffects {
    let mut effects = TextEffects::REGULAR;
    if font.bold {
        effects = effects | TextEffects::BOLD;
    }
    if font.italic {
        effects = effects | TextEffects::ITALIC;
    }
    effects
}

/// `TextEffects.ToString()` of the C# `[Flags]` enumeration: `Regular`, or the names of the flags joined by
/// `", "`.
pub fn text_effects_name(effects: TextEffects) -> String {
    if effects == TextEffects::REGULAR {
        return "Regular".to_string();
    }
    let names = [
        (TextEffects::BOLD, "Bold"),
        (TextEffects::ITALIC, "Italic"),
        (TextEffects::UNDERLINE, "Underline"),
        (TextEffects::STRIKEOUT, "Strikeout"),
    ];
    let known: u32 = names.iter().map(|(e, _)| e.0).sum();
    if effects.0 & !known != 0 {
        return effects.0.to_string();
    }
    names.iter().filter(|(e, _)| effects.contains(*e)).map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
}

/// The font name if installed, else Arial (`FontNameSafe`).
fn font_name_safe(metrics: &dyn TextMetrics, font_name: &str) -> String {
    if metrics.text_face_is_installed(font_name) { font_name.to_string() } else { "Arial".to_string() }
}

/// The size of a text in a font (`ITextFaceMetrics.GetTextSize`).
fn text_size(
    metrics: &dyn TextMetrics,
    font_name: &str,
    em_height: f32,
    effects: TextEffects,
    text: &str,
) -> GraphicsResult<SizeF> {
    Ok(metrics.get_text_face_metrics(font_name, em_height, effects)?.get_text_size(text))
}

/// The ratio of the em height to the height of a digit ("8") of a font (`EmHeightToDigitHeightRatio`).
pub fn em_height_to_digit_height_ratio(
    metrics: &dyn TextMetrics,
    font_name: &str,
    text_effects: TextEffects,
) -> GraphicsResult<f32> {
    let em_height = 100.0;
    let face = metrics.get_text_face_metrics(&font_name_safe(metrics, font_name), em_height, text_effects)?;
    let bounds = face.get_tight_bounding_box(PointF::new(0.0, 0.0), "8");
    Ok(em_height / bounds.height)
}

/// The em height for a text to fit a size, or for a digit height (`CalculateEmHeight`).
fn calculate_em_height(
    metrics: &dyn TextMetrics,
    text: &str,
    font_name: &str,
    text_effects: TextEffects,
    font_digit_height: f32,
    desired_size: SizeF,
) -> GraphicsResult<f32> {
    if font_digit_height > 0.0 {
        // A specific height, as the height of a digit.
        return Ok(em_height_to_digit_height_ratio(metrics, font_name, text_effects)? * font_digit_height);
    }
    // Automatic: from the bounding rectangle.
    if text.is_empty() || desired_size.width == 0.0 {
        return Ok(desired_size.height);
    }
    if desired_size.height == 0.0 {
        return Ok(0.0);
    }
    // Measure with an em height of 100, then scale.
    let size = text_size(metrics, &font_name_safe(metrics, font_name), 100.0, text_effects, text)?;
    let size = SizeF::new(size.width / 100.0, size.height / 100.0);
    if size.width * desired_size.height > size.height * desired_size.width {
        Ok(desired_size.width / size.width)
    } else {
        Ok(desired_size.height / size.height)
    }
}

impl CourseObj {
    /// The common text constructor (`TextCourseObj(...)`): ratio 1, default appearance, the size measured.
    #[allow(clippy::too_many_arguments)]
    fn text(
        metrics: Arc<dyn TextMetrics>,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        special_id: Id<Special>,
        text: &str,
        top_left: PointF,
        font_name: &str,
        text_effects: TextEffects,
        font_color: SpecialColor,
        em_height: f32,
        outline_width: f32,
        kind: TextKind,
    ) -> Result<CourseObj, CourseObjError> {
        let mut obj = TextObj {
            text: text.to_string(),
            top_left,
            font_name: font_name.to_string(),
            text_effects,
            font_color,
            em_height,
            outline_width,
            size: SizeF::default(),
            font_key: GraphicsKey::new(),
            metrics,
            kind,
        };
        obj.size = obj.measure_text()?;
        Ok(CourseObj::from_parts(
            control_id,
            course_control_id,
            special_id,
            1.0,
            &CourseAppearance::default(),
            Shape::Text(obj),
        ))
    }

    /// Centers a text object on its center point (the constructors of the numbers and codes).
    fn centered(mut obj: CourseObj, center: PointF) -> CourseObj {
        if let Shape::Text(t) = &mut obj.shape {
            t.top_left = PointF::new(center.x - t.size.width / 2.0, center.y + t.size.height / 2.0);
        }
        obj
    }

    /// A control number centered on a point (`new ControlNumberCourseObj(controlId, courseControlId,
    /// courseObjRatio, appearance, text, centerPoint)`).
    #[allow(clippy::too_many_arguments)]
    pub fn control_number(
        metrics: Arc<dyn TextMetrics>,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        text: &str,
        center_point: PointF,
    ) -> Result<CourseObj, CourseObjError> {
        let font_name = if appearance.number_roboto {
            nca::CONTROL_NUMBER_FONT_ROBOTO.name
        } else {
            nca::CONTROL_NUMBER_FONT_ARIAL.name
        };
        let effects = if appearance.number_bold {
            effects_of(&nca::CONTROL_NUMBER_FONT_ROBOTO_BOLD)
        } else {
            effects_of(&nca::CONTROL_NUMBER_FONT_ROBOTO)
        };
        let obj = CourseObj::text(
            metrics,
            control_id,
            course_control_id,
            Id::none(),
            text,
            center_point,
            font_name,
            effects,
            color_of_control_number(appearance),
            nca::CONTROL_NUMBER_FONT_ROBOTO.em_height * ratio * appearance.number_height,
            ratio * appearance.number_outline_width,
            TextKind::ControlNumber { center_point },
        )?;
        Ok(CourseObj::centered(obj, center_point))
    }

    /// A control code centered on a point (`new CodeCourseObj(...)`).
    #[allow(clippy::too_many_arguments)]
    pub fn code(
        metrics: Arc<dyn TextMetrics>,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        appearance: &CourseAppearance,
        text: &str,
        center_point: PointF,
    ) -> Result<CourseObj, CourseObjError> {
        let font = nca::CONTROL_CODE_FONT;
        let obj = CourseObj::text(
            metrics,
            control_id,
            course_control_id,
            Id::none(),
            text,
            center_point,
            font.name,
            effects_of(&font),
            color_of_control_number(appearance),
            font.em_height * ratio * appearance.number_height,
            ratio * appearance.number_outline_width,
            TextKind::Code { center_point },
        )?;
        Ok(CourseObj::centered(obj, center_point))
    }

    /// A variation code centered on a point (`new VariationCodeCourseObj(...)`), in the lower purple.
    #[allow(clippy::too_many_arguments)]
    pub fn variation_code(
        metrics: Arc<dyn TextMetrics>,
        control_id: Id<ControlPoint>,
        course_control_id: Id<CourseControl>,
        ratio: f32,
        _appearance: &CourseAppearance,
        text: &str,
        center_point: PointF,
    ) -> Result<CourseObj, CourseObjError> {
        let font = nca::VARIATION_CODE_FONT;
        let obj = CourseObj::text(
            metrics,
            control_id,
            course_control_id,
            Id::none(),
            text,
            center_point,
            font.name,
            effects_of(&font),
            SpecialColor::LOWER_PURPLE,
            font.em_height * ratio,
            0.0,
            TextKind::VariationCode { center_point },
        )?;
        Ok(CourseObj::centered(obj, center_point))
    }

    /// Text in a bounding rectangle (`new BasicTextCourseObj(specialId, text, rectBounding, fontName,
    /// textEffects, color, fontDigitHeight)`): sized to fit the rectangle when `font_digit_height` is negative,
    /// else of that digit height, the rectangle then fitted around the text.
    #[allow(clippy::too_many_arguments)]
    pub fn basic_text(
        metrics: Arc<dyn TextMetrics>,
        special_id: Id<Special>,
        text: &str,
        rect_bounding: RectangleF,
        font_name: &str,
        text_effects: TextEffects,
        color: SpecialColor,
        font_digit_height: f32,
    ) -> Result<CourseObj, CourseObjError> {
        let em_height = calculate_em_height(
            metrics.as_ref(),
            text,
            font_name,
            text_effects,
            font_digit_height,
            rect_bounding.size(),
        )?;
        let mut obj = CourseObj::text(
            metrics,
            Id::none(),
            Id::none(),
            special_id,
            text,
            PointF::new(rect_bounding.left(), rect_bounding.bottom()),
            font_name,
            text_effects,
            color,
            em_height,
            0.0,
            TextKind::BasicText { rect_bounding, font_digit_height, pen_key: GraphicsKey::new() },
        )?;
        if let Shape::Text(t) = &mut obj.shape {
            let adjusted = t.adjust_bounding_rect(rect_bounding)?;
            if let TextKind::BasicText { rect_bounding, .. } = &mut t.kind {
                *rect_bounding = adjusted;
            }
        }
        Ok(obj)
    }
}

/// The color of the control numbers and codes: the upper purple for the sprint standard or with an outline, else
/// the lower purple (`ControlNumberCourseObj.ColorOfControlNumber`).
pub fn color_of_control_number(appearance: &CourseAppearance) -> SpecialColor {
    if appearance.map_standard == "Spr2019" || appearance.number_outline_width > 0.0 {
        SpecialColor::UPPER_PURPLE
    } else {
        SpecialColor::LOWER_PURPLE
    }
}

impl TextObj {
    /// The em height of the font (`EmHeight`).
    pub fn em_height(&self) -> f32 {
        self.em_height
    }

    /// Sets the em height and measures the text again (`EmHeight` setter).
    pub fn set_em_height(&mut self, value: f32) -> GraphicsResult<()> {
        self.em_height = value;
        self.size = self.measure_text()?;
        Ok(())
    }

    /// The size of the text.
    pub fn size(&self) -> SizeF {
        self.size
    }

    /// The width of the white outline.
    pub fn outline_width(&self) -> f32 {
        self.outline_width
    }

    /// The bounding rectangle of a text special.
    pub fn rect_bounding(&self) -> Option<RectangleF> {
        if let TextKind::BasicText { rect_bounding, .. } = &self.kind { Some(*rect_bounding) } else { None }
    }

    /// The font name, or Arial if it is not installed (`SafeFontName`).
    fn safe_font_name(&self) -> String {
        font_name_safe(self.metrics.as_ref(), &self.font_name)
    }

    /// Measures the text (`MeasureText`).
    fn measure_text(&self) -> GraphicsResult<SizeF> {
        if self.em_height == 0.0 {
            return Ok(SizeF::new(0.0, 0.0));
        }
        text_size(self.metrics.as_ref(), &self.safe_font_name(), self.em_height, self.text_effects, &self.text)
    }

    /// Fits the bounding rectangle around a text of fixed size (`AdjustBoundingRect`).
    pub fn adjust_bounding_rect(&self, bounding: RectangleF) -> GraphicsResult<RectangleF> {
        let TextKind::BasicText { font_digit_height, .. } = self.kind else {
            return Ok(bounding);
        };
        if font_digit_height < 0.0 || bounding.height < 0.01 || bounding.width < 0.01 {
            // Automatic sizing: the rectangle is kept.
            return Ok(bounding);
        }
        // The same top left corner, which is the bottom left of the inverted rectangle.
        let safe = self.safe_font_name();
        let em = calculate_em_height(
            self.metrics.as_ref(),
            &self.text,
            &safe,
            self.text_effects,
            font_digit_height,
            SizeF::default(),
        )?;
        let size = text_size(self.metrics.as_ref(), &safe, em, self.text_effects, &self.text)?;
        Ok(RectangleF::from_ltrb(
            bounding.left(),
            bounding.bottom() - size.height,
            bounding.left() + size.width,
            bounding.bottom(),
        ))
    }

    pub(super) fn sym_def_key(&self) -> ObjSymDefKey {
        ObjSymDefKey::Text(
            self.font_name.clone(),
            self.text_effects.0,
            SpecialColorKey::of(&self.font_color),
            self.em_height.to_bits(),
            self.outline_width.to_bits(),
        )
    }

    /// `TextCourseObj.AddToMap(map, symColor, lower, options, dict)`: creates the text definition (with the white
    /// of the white-out definition for the outline) when needed, then adds the text symbol.
    pub(super) fn add_to_map(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        lower: &Arc<SymColor>,
        dict: &mut SymDefDict,
    ) -> Result<(), CourseObjError> {
        let key = SymDefDictKey::Object(sym_color.ocad_id(), self.sym_def_key());
        let symdef = match dict.get(&key) {
            Some(symdef) => symdef.clone(),
            None => {
                let white = match dict.get(&SymDefDictKey::WhiteOut) {
                    Some(SymDefHandle::Area(area)) => {
                        Arc::clone(area).into_area_sym_def().and_then(|a| a.fill_color().cloned())
                    }
                    _ => None,
                };
                let symdef = self.create_sym_def(map, sym_color, lower, white, dict)?;
                dict.insert(key, symdef.clone());
                symdef
            }
        };
        let SymDefHandle::Text(def) = symdef else {
            return Err(CourseObjError("A text object needs a text symbol definition".to_string()));
        };
        let symbol = TextSymbol::new(
            def,
            vec![self.text.clone()],
            self.top_left,
            0.0,
            0.0,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        );
        map.add_symbol(Box::new(symbol))?;
        Ok(())
    }

    /// Creates the text definition (`CreateSymDef(map, upper, lower, white)`).
    fn create_sym_def(
        &self,
        map: &mut Map,
        upper: &Arc<SymColor>,
        lower: &Arc<SymColor>,
        white: Option<Arc<SymColor>>,
        dict: &SymDefDict,
    ) -> Result<SymDefHandle, CourseObjError> {
        let color = if self.font_color.kind == ColorKind::LowerPurple { lower } else { upper };
        let symbol_id = map.get_free_symbol_id(self.kind.ocad_id_integer_part());
        let mut symdef = TextSymDef::new(self.kind.sym_def_name(), &symbol_id, PreferredSymbolKind::NormalText, None);
        symdef.set_font(TextFont {
            font_name: self.font_name.clone(),
            font_size: self.em_height,
            effects: self.text_effects,
            font_color: Some(Arc::clone(color)),
            line_spacing: self.em_height,
            para_spacing: 0.0,
            first_indent: 0.0,
            rest_indent: 0.0,
            tabs: None,
            char_spacing: 0.0,
            word_spacing: 1.0,
            font_alignment: TextSymDefHorizAlignment::Left,
            vert_alignment: TextSymDefVertAlignment::TopAscent,
        })?;
        if self.outline_width > 0.0 {
            symdef.set_framing(Framing {
                framing_color: white,
                framing_style: FramingStyle::Line,
                line_style: LineStyle::Rounded,
                line_width: self.outline_width,
                ..Framing::default()
            })?;
        }
        add_symdef(map, dict, SymDefHandle::Text(Arc::new(symdef)), Some(ImageResource::NumberOcadToolbox))
    }

    pub(super) fn distance_from_point(&self, pt: PointF) -> f64 {
        let rect =
            RectangleF::new(self.top_left.x, self.top_left.y - self.size.height, self.size.width, self.size.height);
        if rect.contains_point(pt) {
            return 0.0;
        }
        let corners = [
            PointF::new(rect.left(), rect.top()),
            PointF::new(rect.left(), rect.bottom()),
            PointF::new(rect.right(), rect.bottom()),
            PointF::new(rect.right(), rect.top()),
            PointF::new(rect.left(), rect.top()),
        ];
        SymPath::new(&corners).map_or(0.0, |path| f64::from(path.distance_from_point(pt).0))
    }

    pub(super) fn fmt_fields(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "text:{}  top-left:({},{})\r\n                font-name:{}  font-style:{}  font-height:{}",
            self.text,
            f2(self.top_left.x),
            f2(self.top_left.y),
            self.font_name,
            text_effects_name(self.text_effects),
            pp_dotnet::custom_format::format_f32(self.em_height, 0, 4)
        )?;
        if let TextKind::BasicText { rect_bounding: r, .. } = &self.kind {
            write!(f, "  rect:({},{})-({},{})", f2(r.left()), f2(r.bottom()), f2(r.right()), f2(r.top()))?;
        }
        Ok(())
    }

    /// Draws the text (with a white outline) or erases it (`TextCourseObj.Highlight`); a text special also draws
    /// its bounding rectangle.
    pub(super) fn highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform: &Matrix,
        brush: GraphicsKey,
        erasing: bool,
    ) -> GraphicsResult<()> {
        let pixel_em_height = transform_distance(self.em_height, xform);
        let mut top_left = [self.top_left];
        xform.transform_points(&mut top_left);
        let top_left = top_left[0];
        let safe = self.safe_font_name();
        if !g.has_font(self.font_key)? {
            g.create_font(self.font_key, &safe, pixel_em_height, self.text_effects)?;
        }
        let face = self.metrics.get_text_face_metrics(&safe, pixel_em_height, self.text_effects)?;
        if erasing {
            // Erase a rectangle that encloses the text.
            let size = face.get_text_size(&self.text);
            let expanded = SizeF::new((size.width.ceil() as i32 + 4) as f32, (size.height.ceil() as i32 + 4) as f32);
            g.fill_rectangle(
                brush,
                RectangleF::new(top_left.x - 2.0, top_left.y - 2.0, expanded.width, expanded.height),
            )?;
            g.draw_text(&self.text, self.font_key, brush, top_left)?;
        } else {
            g.push_anti_aliasing(true)?;
            // A white outline makes the text pop.
            let white_pen = GraphicsKey::new();
            g.create_pen(
                white_pen,
                CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0),
                2.0,
                LineCapMode::Round,
                LineJoinMode::Round,
                5.0,
            )?;
            g.draw_text_outline(&self.text, self.font_key, white_pen, top_left)?;
            g.draw_text(&self.text, self.font_key, brush, top_left)?;
            g.pop_anti_aliasing()?;
        }
        if let TextKind::BasicText { rect_bounding: r, pen_key, .. } = &self.kind {
            let mut corners = [PointF::new(r.left(), r.bottom()), PointF::new(r.right(), r.top())];
            xform.transform_points(&mut corners);
            if !g.has_pen(*pen_key)? {
                g.create_pen_brush(*pen_key, brush, 1.0, LineCapMode::Flat, LineJoinMode::Miter, 10.0)?;
            }
            g.draw_rectangle(
                *pen_key,
                RectangleF::new(corners[0].x, corners[0].y, corners[1].x - corners[0].x, corners[1].y - corners[0].y),
            )?;
        }
        Ok(())
    }

    pub(super) fn highlight_bounds(&self) -> RectangleF {
        // CONSIDER (C#): this is sometimes a little bit too small.
        let bounds =
            RectangleF::new(self.top_left.x, self.top_left.y - self.size.height, self.size.width, self.size.height);
        match &self.kind {
            TextKind::BasicText { rect_bounding, .. } => RectangleF::union(bounds, *rect_bounding),
            _ => bounds,
        }
    }

    pub(super) fn offset(&mut self, dx: f32, dy: f32) {
        self.top_left.x += dx;
        self.top_left.y += dy;
        if let TextKind::BasicText { rect_bounding, .. } = &mut self.kind {
            rect_bounding.offset(dx, dy);
        }
    }

    pub(super) fn get_handles(&self) -> Option<Vec<PointF>> {
        self.rect_bounding().map(rect_handles)
    }

    /// Moves a handle of the bounding rectangle of a text special, resizing the text (`MoveHandle`); the other
    /// text objects have no handles.
    pub(super) fn move_handle(&mut self, old_handle: PointF, new_handle: PointF) {
        let TextKind::BasicText { rect_bounding, font_digit_height, .. } = self.kind else {
            return;
        };
        let handles = rect_handles(rect_bounding);
        let (mut left, mut top, mut right, mut bottom) =
            (rect_bounding.left(), rect_bounding.top(), rect_bounding.right(), rect_bounding.bottom());
        match handles.iter().position(|h| *h == old_handle) {
            Some(0) => (left, top) = (new_handle.x, new_handle.y),
            Some(1) => top = new_handle.y,
            Some(2) => (right, top) = (new_handle.x, new_handle.y),
            Some(3) => left = new_handle.x,
            Some(4) => right = new_handle.x,
            Some(5) => (left, bottom) = (new_handle.x, new_handle.y),
            Some(6) => bottom = new_handle.y,
            Some(7) => (right, bottom) = (new_handle.x, new_handle.y),
            _ => debug_assert!(false, "bad handle"),
        }
        let new_rect = rect_from_points(left, top, right, bottom);
        let safe = self.safe_font_name();
        if let Ok(em) = calculate_em_height(
            self.metrics.as_ref(),
            &self.text,
            &safe,
            self.text_effects,
            font_digit_height,
            new_rect.size(),
        ) {
            // A failure of the metrics leaves the old size (C# throws).
            if self.set_em_height(em).is_err() {
                self.size = SizeF::default();
            }
        }
        self.top_left = PointF::new(new_rect.left(), new_rect.bottom());
        if let TextKind::BasicText { rect_bounding, .. } = &mut self.kind {
            *rect_bounding = new_rect;
        }
    }
}
