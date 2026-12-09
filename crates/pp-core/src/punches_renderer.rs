//! `PunchesRenderer.cs` (phase 3, batch 15): draws the punch card of a course: a title line with the course name,
//! then lines of boxes, one per normal control, each with its sequence number, its score (score courses), its
//! code and its punch pattern, in the order of the punch card format. Drawing goes only through the
//! [`GraphicsTarget`] trait.
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - The text metrics (`Services.TextMetricsProvider`) are given to the constructor; the C# creates and disposes
//!   them around each rendering. `IDisposable` is not needed (the pens, brush and fonts are keys).
//! - `IPrintableRectangle` is the trait [`crate::printable_rectangle::PrintableRectangle`] (phase 4, batch 4.1),
//!   implemented over [`PunchesRenderer::boxes`] and [`PunchesRenderer::draw`].
//! - Drawing and metrics errors are returned; without a course view or a punch card format, the renderer draws
//!   and measures with an empty course and the default format (C# throws on null).

use crate::appearance::FontDesc;
use crate::appearance::punchcard_appearance as pca;
use crate::course_view::{ControlView, CourseView, CourseViewKind};
use crate::event_db::{ControlPointKind, EventDB, PunchPattern, PunchcardFormat};
use crate::geometry::{PointF, RectangleF, Size, SizeF, rect_center};
use crate::matrix::Matrix;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::graphics_target::{
    GraphicsError, GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextMetrics,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use std::sync::Arc;

/// The horizontal alignment of a text (`TextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextAlignment {
    /// The point is the left of the text.
    Left,
    /// The point is the center of the text.
    Center,
    /// The point is the right of the text.
    Right,
}

/// The vertical alignment of a text (`VerticalTextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VerticalTextAlignment {
    /// The point is the top of the text.
    Top,
    /// The point is the middle of the text.
    Center,
    /// The point is the bottom of the text.
    #[allow(dead_code)]
    Bottom,
}

/// The keys of the brush and pens of a rendering (`CreateObjects`).
#[derive(Debug, Clone, Copy)]
struct DrawingObjects {
    /// The black brush (`blackBrush`).
    black_brush: GraphicsKey,
    /// The thin pen (`thinPen`).
    thin_pen: GraphicsKey,
    /// The thick pen (`thickPen`).
    thick_pen: GraphicsKey,
}

/// Renders the punch card of a course view (`PunchesRenderer`).
pub struct PunchesRenderer<'a> {
    /// The margin around the card, in device units (`Margin`).
    margin: f32,
    /// The side of one box, in device units (`CellSize`).
    cell_size: f32,
    /// The event (`eventDB`).
    event_db: &'a EventDB,
    /// The course to render (`CourseView`).
    course_view: Option<CourseView<'a>>,
    /// How to render the card (`PunchcardFormat`).
    punchcard_format: PunchcardFormat,
    /// Measures the texts (`Services.TextMetricsProvider`).
    text_metrics: Arc<dyn TextMetrics>,
}

impl<'a> PunchesRenderer<'a> {
    /// A renderer of an event, with a margin of 3, a cell size of 30, no course and the default format
    /// (`new PunchesRenderer(eventDB)`).
    pub fn new(event_db: &'a EventDB, text_metrics: Arc<dyn TextMetrics>) -> PunchesRenderer<'a> {
        PunchesRenderer {
            margin: 3.0,
            cell_size: 30.0,
            event_db,
            course_view: None,
            punchcard_format: PunchcardFormat::default(),
            text_metrics,
        }
    }

    /// The margin around the card, in device units (`Margin`).
    pub fn margin(&self) -> f32 {
        self.margin
    }

    /// Sets the margin.
    pub fn set_margin(&mut self, value: f32) {
        self.margin = value;
    }

    /// The side of one box, in device units (`CellSize`).
    pub fn cell_size(&self) -> f32 {
        self.cell_size
    }

    /// Sets the side of one box.
    pub fn set_cell_size(&mut self, value: f32) {
        self.cell_size = value;
    }

    /// The course rendered (`CourseView`).
    pub fn course_view(&self) -> Option<&CourseView<'a>> {
        self.course_view.as_ref()
    }

    /// Sets the course rendered.
    pub fn set_course_view(&mut self, value: CourseView<'a>) {
        self.course_view = Some(value);
    }

    /// The format of the card (`PunchcardFormat`).
    pub fn punchcard_format(&self) -> &PunchcardFormat {
        &self.punchcard_format
    }

    /// Sets the format of the card.
    pub fn set_punchcard_format(&mut self, value: PunchcardFormat) {
        self.punchcard_format = value;
    }

    /// The size of the card, margins included (`Measure`).
    pub fn measure(&self) -> GraphicsResult<SizeF> {
        let size_in_boxes = self.boxes()?;
        Ok(SizeF::new(
            self.cell_size * size_in_boxes.width as f32 + self.margin * 2.0,
            self.cell_size * size_in_boxes.height as f32 + self.margin * 2.0,
        ))
    }

    /// The size of the card in boxes, the title line included (`Boxes`).
    pub fn boxes(&self) -> GraphicsResult<Size> {
        // +1 for the title line.
        Ok(Size::new(self.punchcard_format.boxes_across, self.number_of_lines(self.get_all_boxes()?.len()) + 1))
    }

    /// The number of lines of punches, without the title line: at least `boxes_down`, more if needed
    /// (`NumberOfLines`).
    fn number_of_lines(&self, box_count: usize) -> i32 {
        let across = self.punchcard_format.boxes_across;
        let box_count = i32::try_from(box_count).unwrap_or(i32::MAX);
        let lines_needed = if across > 0 { (box_count + across - 1) / across } else { 0 };
        self.punchcard_format.boxes_down.max(lines_needed)
    }

    /// The control views of the boxes: the normal controls of the course (`GetAllBoxes`).
    fn get_all_boxes(&self) -> GraphicsResult<Vec<&ControlView>> {
        let mut boxes = Vec::new();
        if let Some(course_view) = &self.course_view {
            for control_view in course_view.control_views() {
                if control_view.control_id.is_not_none()
                    && self.event_db.get_control(control_view.control_id).map_err(data_error)?.kind
                        == ControlPointKind::Normal
                {
                    boxes.push(control_view);
                }
            }
        }
        Ok(boxes)
    }

    /// Creates the brush and pens (`CreateObjects`).
    fn create_objects(g: &mut dyn GraphicsTarget) -> GraphicsResult<DrawingObjects> {
        let black = CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0);
        let objects = DrawingObjects {
            black_brush: GraphicsKey::new(),
            thin_pen: GraphicsKey::new(),
            thick_pen: GraphicsKey::new(),
        };
        g.create_solid_brush(objects.black_brush, black)?;
        g.create_pen(objects.thin_pen, black, pca::THIN_LINE, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        g.create_pen(objects.thick_pen, black, pca::THICK_LINE, LineCapMode::Flat, LineJoinMode::Miter, 5.0)?;
        Ok(objects)
    }

    /// Renders the card at (0, 0), only the lines from `start_line` on, `count_lines` of them (`Render`).
    fn render(&self, g: &mut dyn GraphicsTarget, start_line: i32, count_lines: i32) -> GraphicsResult<()> {
        let mut upper_left = PointF::new(self.margin, self.margin); // upper left of the current line.

        let boxes = self.get_all_boxes()?; // box number to control view.
        let line_count = self.number_of_lines(boxes.len());

        let objects = Self::create_objects(g)?;

        for line in 0..=line_count {
            if line >= start_line && line < start_line + count_lines {
                // Each cell is 100 by 100, and the origin of the line is at (0, 0).
                let mut matrix_new = Matrix::new();
                matrix_new.translate(upper_left.x, upper_left.y);
                matrix_new.scale(self.cell_size / 100.0, self.cell_size / 100.0);
                g.push_transform(&matrix_new)?;

                // Draw the line.
                let result = self.render_line(
                    g,
                    &objects,
                    &boxes,
                    line,
                    line == line_count || line == start_line + count_lines - 1,
                );

                g.pop_transform()?;
                result?;

                upper_left.y += self.cell_size;
            }
        }
        Ok(())
    }

    /// Renders one punch box (`RenderPunchBox`).
    fn render_punch_box(
        &self,
        g: &mut dyn GraphicsTarget,
        objects: &DrawingObjects,
        control_view: &ControlView,
        rect: RectangleF,
    ) -> GraphicsResult<()> {
        // The sequence number, if there is one.
        if control_view.ordinal > 0 {
            self.draw_single_line_text(
                g,
                objects,
                &control_view.ordinal.to_string(),
                &pca::CONTROL_NUMBER_FONT,
                PointF::new(rect.left() + 6.0, rect.top() + 3.0),
                TextAlignment::Left,
                VerticalTextAlignment::Top,
            )?;
        }

        // The score, for a score course with a score defined.
        let is_score = match &self.course_view {
            Some(course_view) => course_view.kind().map_err(data_error)? == CourseViewKind::Score,
            None => false,
        };
        if is_score {
            let mut points = 0;
            if let Some(&first) = control_view.course_control_ids.first()
                && first.is_not_none()
            {
                points = self.event_db.get_course_control(first).map_err(data_error)?.points;
            }

            if points > 0 {
                self.draw_single_line_text(
                    g,
                    objects,
                    &points.to_string(),
                    &pca::SCORE_FONT,
                    PointF::new((rect.left() + rect.right()) / 2.0, rect.top() + 3.0),
                    TextAlignment::Center,
                    VerticalTextAlignment::Top,
                )?;
            }
        }

        // The code.
        let control = self.event_db.get_control(control_view.control_id).map_err(data_error)?;
        let code = format!("({})", control.code.as_deref().unwrap_or(""));
        self.draw_single_line_text(
            g,
            objects,
            &code,
            &pca::CODE_FONT,
            PointF::new(rect.right() - 5.0, rect.top() + 3.0),
            TextAlignment::Right,
            VerticalTextAlignment::Top,
        )?;

        // The punch pattern.
        let punch_rect =
            RectangleF::from_ltrb(rect.left() + 20.0, rect.top() + 27.5, rect.right() - 20.0, rect.bottom() - 12.5);
        if let Some(pattern) = &control.punches {
            Self::draw_pattern(g, objects, pattern, punch_rect)?;
        }
        Ok(())
    }

    /// Draws a pattern of dots; the centers of the edge dots are on the edges of the rectangle, so the dots
    /// protrude a dot radius out of it (`DrawPattern`).
    fn draw_pattern(
        g: &mut dyn GraphicsTarget,
        objects: &DrawingObjects,
        pattern: &PunchPattern,
        punch_rect: RectangleF,
    ) -> GraphicsResult<()> {
        let size = pattern.size;
        let dx_per_dot = if size > 1 { punch_rect.width / (size - 1) as f32 } else { 0.0 };
        let dy_per_dot = if size > 1 { punch_rect.height / (size - 1) as f32 } else { 0.0 };
        let r = pca::DOT_RADIUS;

        for row in 0..size {
            for col in 0..size {
                if pattern.dots.get(row * size + col).copied().unwrap_or(false) {
                    let x_center = punch_rect.left() + dx_per_dot * col as f32;
                    let y_center = punch_rect.top() + dy_per_dot * row as f32;
                    g.fill_ellipse(objects.black_brush, PointF::new(x_center, y_center), r, r)?;
                }
            }
        }
        Ok(())
    }

    /// Renders one line of the card; `last_line` draws the bottom line (`RenderLine`).
    fn render_line(
        &self,
        g: &mut dyn GraphicsTarget,
        objects: &DrawingObjects,
        boxes: &[&ControlView],
        line: i32,
        last_line: bool,
    ) -> GraphicsResult<()> {
        let line_count = self.number_of_lines(boxes.len());
        let format = &self.punchcard_format;

        // The top line.
        let full_width = (format.boxes_across * 100) as f32;
        if line == 0 || line == 1 {
            g.draw_line(objects.thick_pen, PointF::new(0.0, 0.0), PointF::new(full_width, 0.0))?;
        } else {
            g.draw_line(objects.thin_pen, PointF::new(0.0, 0.0), PointF::new(full_width, 0.0))?;
        }

        // The bottom line, if requested.
        if last_line {
            g.draw_line(objects.thick_pen, PointF::new(0.0, 100.0), PointF::new(full_width, 100.0))?;
        }

        // The side lines.
        let line_top = -pca::THICK_LINE / 2.0;
        let line_bottom = 100.0 + pca::THICK_LINE / 2.0;
        g.draw_line(objects.thick_pen, PointF::new(0.0, line_top), PointF::new(0.0, line_bottom))?;
        g.draw_line(objects.thick_pen, PointF::new(full_width, line_top), PointF::new(full_width, line_bottom))?;

        if line == 0 {
            // The title.
            let rect = RectangleF::new(0.0, 0.0, full_width, 100.0);
            let title = self.course_view.as_ref().map(CourseView::course_full_name).unwrap_or_default();
            self.draw_single_line_text(
                g,
                objects,
                &title,
                &pca::TITLE_FONT,
                rect_center(rect),
                TextAlignment::Center,
                VerticalTextAlignment::Center,
            )?;
        } else {
            // The grid lines and the boxes.
            for col in 0..format.boxes_across {
                if col != 0 {
                    let x = (100 * col) as f32;
                    g.draw_line(objects.thin_pen, PointF::new(x, line_top), PointF::new(x, line_bottom))?;
                }

                let box_rect = RectangleF::new((100 * col) as f32, 0.0, 100.0, 100.0);

                // The box number (0 based).
                let line_start = if format.top_to_bottom {
                    (line - 1) * format.boxes_across
                } else {
                    (line_count - line) * format.boxes_across
                };
                let box_within_line = if format.left_to_right { col } else { format.boxes_across - col - 1 };
                let box_number = line_start + box_within_line;

                if let Some(control_view) = usize::try_from(box_number).ok().and_then(|n| boxes.get(n)) {
                    self.render_punch_box(g, objects, control_view, box_rect)?;
                }
            }
        }
        Ok(())
    }

    /// Draws one line of text aligned at a point (`DrawSingleLineText`).
    #[allow(clippy::too_many_arguments)]
    fn draw_single_line_text(
        &self,
        g: &mut dyn GraphicsTarget,
        objects: &DrawingObjects,
        text: &str,
        font_desc: &FontDesc,
        pt: PointF,
        horiz_alignment: TextAlignment,
        vert_alignment: VerticalTextAlignment,
    ) -> GraphicsResult<()> {
        let effects = text_effects_of(font_desc);
        let font = GraphicsKey::new();
        g.create_font(font, font_desc.name, font_desc.em_height, effects)?;

        let font_metrics = self.text_metrics.get_text_face_metrics(font_desc.name, font_desc.em_height, effects)?;
        let size = font_metrics.get_text_size(text);

        let mut pt = pt;
        match horiz_alignment {
            TextAlignment::Left => {}
            TextAlignment::Center => pt.x -= size.width / 2.0,
            TextAlignment::Right => pt.x -= size.width,
        }
        match vert_alignment {
            VerticalTextAlignment::Top => {}
            VerticalTextAlignment::Center => pt.y -= size.height / 2.0,
            VerticalTextAlignment::Bottom => pt.y -= size.height,
        }

        g.draw_text(text, font, objects.black_brush, pt)
    }

    /// Draws the card with its upper left at (x, y), only the lines from `start_line` on, `count_lines` of them
    /// (`Draw`).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        x: f32,
        y: f32,
        start_line: i32,
        count_lines: i32,
    ) -> GraphicsResult<()> {
        let mut transform = Matrix::new();
        transform.translate(x, y);
        g.push_transform(&transform)?;
        let result = self.render(g, start_line, count_lines);
        g.pop_transform()?;
        result
    }
}

/// The `TextEffects` of a font description (`FontDesc.TextEffects`).
fn text_effects_of(font: &FontDesc) -> TextEffects {
    crate::course_formatter::text_effects(font.bold, font.italic)
}

/// A data error (a missing id) as a graphics error (C# throws `KeyNotFoundException`).
fn data_error(e: impl std::fmt::Display) -> GraphicsError {
    GraphicsError::Argument(e.to_string())
}
