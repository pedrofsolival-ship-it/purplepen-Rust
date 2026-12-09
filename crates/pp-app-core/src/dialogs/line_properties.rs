//! `LinePropertiesDialogViewModel`: the color, the kind and the sizes of a line or a rectangle on the map.

use super::text_properties::current_cmyk_color;
use pp_core::appearance::normal_course_appearance as nca;
use pp_core::event_db::{CourseAppearance, LineKind};
use pp_core::special_color::SpecialColor;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::PointF;
use pp_graphics::graphics_target::{
    GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;

/// `LinePropertiesDialogViewModel`. The `decimal` properties are `f64`; the line kind is the index
/// `SelectedLineKindIndex` (the number of `LineKind`), with [`LinePropertiesDialogViewModel::line_kind`] and
/// [`LinePropertiesDialogViewModel::set_line_kind`].
#[derive(Debug, Clone)]
pub struct LinePropertiesDialogViewModel {
    /// `DialogTitle`.
    pub dialog_title: String,
    /// `HelpTopic`.
    pub help_topic: String,
    /// `UsageText`.
    pub usage_text: String,
    /// `ShowRadius`.
    pub show_radius: bool,
    /// `ShowLineKind`.
    pub show_line_kind: bool,
    /// `Appearance`; the default appearance when it is not set.
    pub appearance: Option<CourseAppearance>,
    /// `PurpleColor`.
    pub purple_color: CmykColor,
    /// `Color`; black when it is not set.
    pub color: Option<SpecialColor>,
    /// `SelectedLineKindIndex`.
    pub selected_line_kind_index: i32,
    /// `LineWidth`.
    pub line_width: f64,
    /// `GapSize`.
    pub gap_size: f64,
    /// `DashSize`.
    pub dash_size: f64,
    /// `CornerRadius`.
    pub corner_radius: f64,
}

impl Default for LinePropertiesDialogViewModel {
    fn default() -> Self {
        LinePropertiesDialogViewModel {
            dialog_title: String::new(),
            help_topic: "EditAddLine.htm".to_string(),
            usage_text: String::new(),
            show_radius: true,
            show_line_kind: true,
            appearance: Some(CourseAppearance::default()),
            purple_color: CmykColor::from_cmyk(
                nca::COURSE_COLOR_C,
                nca::COURSE_COLOR_M,
                nca::COURSE_COLOR_Y,
                nca::COURSE_COLOR_K,
            ),
            color: Some(SpecialColor::BLACK),
            selected_line_kind_index: 0,
            line_width: 0.01,
            gap_size: 0.01,
            dash_size: 0.1,
            corner_radius: 0.0,
        }
    }
}

/// A point (`new PointF(x, y)`).
fn pt(x: f32, y: f32) -> PointF {
    PointF { x, y }
}

impl LinePropertiesDialogViewModel {
    /// `RadiusRowVisible`.
    pub fn radius_row_visible(&self) -> bool {
        self.show_radius
    }

    /// `LineKindRowVisible`.
    pub fn line_kind_row_visible(&self) -> bool {
        self.show_line_kind
    }

    /// `GapSizeVisible`.
    pub fn gap_size_visible(&self) -> bool {
        self.selected_line_kind_index == 1 || self.selected_line_kind_index == 2
    }

    /// `DashSizeVisible`.
    pub fn dash_size_visible(&self) -> bool {
        self.selected_line_kind_index == 2
    }

    /// `GapSizeIncrement`.
    pub fn gap_size_increment(&self) -> f64 {
        if self.selected_line_kind_index == 1 { 0.01 } else { 0.1 }
    }

    /// `SetPurpleColor`.
    pub fn set_purple_color(&mut self, purple: CmykColor) {
        self.purple_color = purple;
    }

    /// `LineKind` (getter): the index as the enumeration; an index outside it is the first kind.
    pub fn line_kind(&self) -> LineKind {
        match self.selected_line_kind_index {
            1 => LineKind::Double,
            2 => LineKind::Dashed,
            _ => LineKind::Single,
        }
    }

    /// `LineKind` (setter).
    pub fn set_line_kind(&mut self, value: LineKind) {
        self.selected_line_kind_index = match value {
            LineKind::Single => 0,
            LineKind::Double => 1,
            LineKind::Dashed => 2,
        };
    }

    /// `GetCurrentCmykColor`.
    pub fn current_cmyk_color(&self) -> CmykColor {
        current_cmyk_color(self.color, self.purple_color)
    }

    /// `DrawSample`: a control with two legs and the line or the rectangle corner, as the dialog shows them.
    pub fn draw_sample(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let appearance = self.appearance.clone().unwrap_or_default();
        target.push_anti_aliasing(true)?;
        let control_line_width = nca::LINE_THICKNESS * appearance.line_width;
        let control_circle_diameter = appearance.control_circle_outside_diameter();
        let control_dot_diameter = appearance.center_dot_diameter;
        let control_circle_draw_radius = (control_circle_diameter - control_line_width) / 2.0;
        let line_color = self.current_cmyk_color();

        let purple_brush = GraphicsKey::new();
        let purple_pen = GraphicsKey::new();
        target.create_solid_brush(purple_brush, self.purple_color)?;
        target.create_pen(
            purple_pen,
            self.purple_color,
            control_line_width,
            LineCapMode::Flat,
            LineJoinMode::Round,
            5.0,
        )?;
        let center_circle = pt(5.0, 5.0);
        target.draw_ellipse(purple_pen, center_circle, control_circle_draw_radius, control_circle_draw_radius)?;
        if control_dot_diameter > 0.0 {
            target.fill_ellipse(purple_brush, center_circle, control_dot_diameter / 2.0, control_dot_diameter / 2.0)?;
        }
        for angle in [std::f64::consts::PI * 1.4, std::f64::consts::PI * 0.8] {
            let (cos, sin) = (angle.cos(), angle.sin());
            let far =
                pt((f64::from(center_circle.x) + cos * 15.0) as f32, (f64::from(center_circle.y) + sin * 15.0) as f32);
            let near = pt(
                (f64::from(center_circle.x) + cos * f64::from(control_circle_draw_radius)) as f32,
                (f64::from(center_circle.y) + sin * f64::from(control_circle_draw_radius)) as f32,
            );
            target.draw_line(purple_pen, far, near)?;
        }

        let line_width = self.line_width as f32;
        let line_kind = self.line_kind();
        let gap_size = self.gap_size as f32;
        let dash_size = self.dash_size as f32;
        let corner_radius = self.corner_radius as f32;
        let line_start = pt(12.0, -5.0);
        let line_corner = pt(12.0, 5.0);
        let line_end = pt(100.0, 5.0);
        let line_pen = GraphicsKey::new();
        target.create_pen(line_pen, line_color, line_width, LineCapMode::Flat, LineJoinMode::Round, 5.0)?;

        if !self.show_radius {
            if line_kind == LineKind::Double {
                let offset = line_width / 2.0 + gap_size / 2.0;
                target.draw_line(
                    line_pen,
                    pt(line_corner.x, line_corner.y - offset),
                    pt(line_end.x, line_end.y - offset),
                )?;
                target.draw_line(
                    line_pen,
                    pt(line_corner.x, line_corner.y + offset),
                    pt(line_end.x, line_end.y + offset),
                )?;
            } else if line_kind == LineKind::Dashed && dash_size > 0.0 && gap_size > 0.0 {
                draw_dashed_line(target, line_pen, line_corner, line_end, dash_size, gap_size)?;
            } else {
                target.draw_line(line_pen, line_corner, line_end)?;
            }
        } else {
            let mut parts = Vec::new();
            if corner_radius > 0.0 {
                #[allow(clippy::excessive_precision)] // the literal of the C# code
                const KAPPA: f32 = 0.552_284_749_8;
                let round_start = pt(line_corner.x, line_corner.y - corner_radius);
                let round_end = pt(line_corner.x + corner_radius, line_corner.y);
                let control1 = pt(line_corner.x, line_corner.y - (1.0 - KAPPA) * corner_radius);
                let control2 = pt(line_corner.x + (1.0 - KAPPA) * corner_radius, line_corner.y);
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![line_start]));
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![round_start]));
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Beziers, vec![control1, control2, round_end]));
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![line_end]));
            } else {
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![line_start]));
                parts.push(GraphicsPathPart::new(GraphicsPathPartKind::Lines, vec![line_corner, line_end]));
            }
            target.draw_path_parts(line_pen, &parts)?;
        }
        target.pop_anti_aliasing()
    }
}

/// `DrawDashedLine`: the dashes of a line, with the pen already created.
fn draw_dashed_line(
    target: &mut dyn GraphicsTarget,
    pen: GraphicsKey,
    start: PointF,
    end: PointF,
    dash_len: f32,
    gap_len: f32,
) -> GraphicsResult<()> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let total_len = (dx * dx + dy * dy).sqrt();
    if total_len < 0.0001 {
        return Ok(());
    }
    let (ux, uy) = (dx / total_len, dy / total_len);
    let pattern_len = dash_len + gap_len;
    let mut dist = 0.0_f32;
    while dist < total_len {
        let dash_end = (dist + dash_len).min(total_len);
        let p0 = pt(start.x + ux * dist, start.y + uy * dist);
        let p1 = pt(start.x + ux * dash_end, start.y + uy * dash_end);
        target.draw_line(pen, p0, p1)?;
        dist += pattern_len;
    }
    Ok(())
}
