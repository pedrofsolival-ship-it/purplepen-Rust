//! `CourseAppearanceDialogViewModel.DrawSample`: the sample of the appearance (a control, a finish, a leg with a
//! gap and a number) drawn on a graphics target, as the dialog shows it.

use super::CourseAppearanceDialogViewModel;
use pp_core::appearance::normal_course_appearance as nca;
use pp_core::course_formatter::text_effects;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::geometry::PointF;
use pp_graphics::graphics_target::{
    BlendMode, GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsResult, GraphicsTarget,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::matrix::Matrix;

/// A point (`new PointF(x, y)`).
fn pt(x: f32, y: f32) -> PointF {
    PointF { x, y }
}

/// `DrawBlackPartsOfSample`: the road and the boulder of the sample.
fn draw_black_parts_of_sample(target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
    let black = CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0);
    let road_pen = GraphicsKey::new();
    target.create_pen(road_pen, black, 0.35, LineCapMode::Flat, LineJoinMode::Round, 5.0)?;
    let road_pts = vec![
        pt(28.3, 8.7),
        pt(28.7, 6.7),
        pt(30.8, 6.3),
        pt(33.1, 5.9),
        pt(34.4, 6.3),
        pt(36.5, 5.4),
        pt(38.9, 4.3),
        pt(38.4, 1.1),
        pt(37.6, -0.5),
    ];
    let road_start = GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![pt(27.8, 10.5)]);
    let road_part = GraphicsPathPart::new(GraphicsPathPartKind::Beziers, road_pts);
    target.draw_path_parts(road_pen, &[road_start, road_part])?;

    let boulder_brush = GraphicsKey::new();
    target.create_solid_brush(boulder_brush, black)?;
    let boulder_pts = [pt(0.0, -0.4), pt(0.4, 0.3), pt(-0.4, 0.3)];
    let mut transform = Matrix::new();
    transform.translate(18.0, 5.1);
    target.push_transform(&transform)?;
    target.fill_polygon(boulder_brush, &boulder_pts, AreaFillMode::Alternate)?;
    target.pop_transform()
}

impl CourseAppearanceDialogViewModel {
    /// `GetCurrentColor`: the purple of the CMYK fields.
    fn current_color(&self) -> CmykColor {
        CmykColor::from_cmyk(
            self.cyan as f32 / 100.0,
            self.magenta as f32 / 100.0,
            self.yellow as f32 / 100.0,
            self.black as f32 / 100.0,
        )
    }

    /// `DrawSample`: draws the sample of the appearance on a graphics target.
    pub fn draw_sample(&self, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let blend = self.blend_purple_index();
        target.push_anti_aliasing(true)?;
        let line_width = self.line_width as f32;
        let circle_diameter = self.control_circle_diameter as f32; // outside diameter
        let dot_diameter = self.center_dot_diameter as f32;
        let number_height = self.number_height as f32;
        let auto_leg_gap_size = self.leg_gap_size as f32;
        let outline_width = self.outline_width as f32;
        let circle_draw_radius = (circle_diameter - line_width) / 2.0; // radius to the center of the pen

        let (control_outside, finish_outside, finish_inside) = match self.map_standard.as_str() {
            "2017" => (
                nca::CONTROL_OUTSIDE_DIAMETER_2017,
                nca::FINISH_OUTSIDE_DIAMETER_2017,
                nca::FINISH_INSIDE_DIAMETER_2017,
            ),
            "Spr2019" => (
                nca::CONTROL_OUTSIDE_DIAMETER_SPR_2019,
                nca::FINISH_OUTSIDE_DIAMETER_SPR_2019,
                nca::FINISH_INSIDE_DIAMETER_SPR_2019,
            ),
            _ => (
                nca::CONTROL_OUTSIDE_DIAMETER_2000,
                nca::FINISH_OUTSIDE_DIAMETER_2000,
                nca::FINISH_INSIDE_DIAMETER_2000,
            ),
        };
        let finish_draw_radius_outer = ((circle_diameter * finish_outside / control_outside) - line_width) / 2.0;
        let finish_draw_radius_inner =
            ((circle_diameter * (finish_inside + nca::LINE_THICKNESS) / control_outside) - 2.0 * line_width) / 2.0;

        let center_circle = pt(40.0, 5.0);
        let purple = self.current_color();
        let brush = GraphicsKey::new();
        let pen = GraphicsKey::new();
        let light_green_brush = GraphicsKey::new();
        target.create_solid_brush(brush, purple)?;
        target.create_pen(pen, purple, line_width, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
        target.create_solid_brush(light_green_brush, CmykColor::from_cmyk(0.455, 0.0, 0.545, 0.0))?;
        target.fill_ellipse(light_green_brush, pt(44.0, -5.0), 6.0, 25.0)?;

        // The black parts are under the purple, unless the lower purple is drawn over them.
        if blend != 2 {
            draw_black_parts_of_sample(target)?;
        }

        let (bold, font_name) = match self.control_number_style_index {
            1 => (true, "Arial"),
            2 => (false, "Roboto"),
            3 => (true, "Roboto"),
            _ => (false, "Arial"),
        };
        let font = GraphicsKey::new();
        target.create_font(
            font,
            font_name,
            nca::CONTROL_NUMBER_HEIGHT_FACTOR * number_height,
            text_effects(bold, false),
        )?;
        let control_number_text = "13";
        let control_number_location = pt(
            center_circle.x + circle_diameter / 2.0 + nca::CONTROL_NUMBER_CIRCLE_DISTANCE,
            center_circle.y - number_height * 0.75,
        );
        if outline_width > 0.0 {
            let white = CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0);
            let white_pen = GraphicsKey::new();
            let white_brush = GraphicsKey::new();
            target.create_pen(white_pen, white, outline_width * 2.0, LineCapMode::Round, LineJoinMode::Round, 5.0)?;
            target.create_solid_brush(white_brush, white)?;
            target.draw_text(control_number_text, font, white_brush, control_number_location)?;
            target.draw_text_outline(control_number_text, font, white_pen, control_number_location)?;
        }

        if blend == 1 {
            target.push_blending(BlendMode::Darken)?;
        }

        target.draw_ellipse(pen, center_circle, circle_draw_radius, circle_draw_radius)?;
        if dot_diameter > 0.0 {
            target.fill_ellipse(brush, center_circle, dot_diameter / 2.0, dot_diameter / 2.0)?;
        }

        let center_finish = pt(7.0, 5.0);
        target.draw_ellipse(pen, center_finish, finish_draw_radius_inner, finish_draw_radius_inner)?;
        target.draw_ellipse(pen, center_finish, finish_draw_radius_outer, finish_draw_radius_outer)?;

        // A leg from the control, and a leg from the finish to the control.
        let angle = std::f64::consts::PI * 1.4;
        let radius = f64::from(circle_draw_radius);
        let (cx, cy) = (f64::from(center_circle.x), f64::from(center_circle.y));
        target.draw_line(
            pen,
            pt((cx + angle.cos() * 15.0) as f32, (cy + angle.sin() * 15.0) as f32),
            pt((cx + angle.cos() * radius) as f32, (cy + angle.sin() * radius) as f32),
        )?;
        target.draw_line(
            pen,
            pt(center_finish.x + finish_draw_radius_outer, center_finish.y),
            pt(center_circle.x - circle_draw_radius, center_finish.y),
        )?;

        // The gap of the leg.
        let cross_angle = 110.0 * std::f64::consts::PI / 180.0;
        let cross_pt = pt((center_finish.x + center_circle.x) / 2.0, (center_finish.y + center_circle.y) / 2.0);
        let (cos, sin) = (cross_angle.cos() as f32, cross_angle.sin() as f32);
        let half_gap = auto_leg_gap_size / 2.0;
        target.draw_line(
            pen,
            pt(cross_pt.x + cos * 10.0, cross_pt.y + sin * 10.0),
            pt(cross_pt.x + cos * half_gap, cross_pt.y + sin * half_gap),
        )?;
        target.draw_line(
            pen,
            pt(cross_pt.x - cos * 10.0, cross_pt.y - sin * 10.0),
            pt(cross_pt.x - cos * half_gap, cross_pt.y - sin * half_gap),
        )?;

        target.draw_text(control_number_text, font, brush, control_number_location)?;

        if blend == 2 {
            draw_black_parts_of_sample(target)?;
        }
        if blend == 1 {
            target.pop_blending()?;
        }
        target.pop_anti_aliasing()
    }
}
