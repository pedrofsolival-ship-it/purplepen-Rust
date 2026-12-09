//! `DescriptionRenderer.cs` (phase 3, batch 16b): draws a control description sheet (the [`DescriptionLine`]s made
//! by the description formatter) as a grid of boxes, in one or more columns, as symbols, text or both. It draws on a
//! [`GraphicsTarget`] (screen, printing, bitmaps) or puts the same drawing into a [`Map`] as line, text and point
//! symbols (the description blocks of the course maps). Also the hit test of a point (what box was clicked), and
//! [`SymbolDBDescriptionSource`], the source of the description blocks of the course formatter
//! ([`CourseDescriptionSource`]).
//!
//! The C# `IRenderer` interface with its two classes (`GraphicsTargetRenderer` and `MapRenderer`) is a private
//! trait with two implementations; its pens and fonts are associated types instead of `object`.
//!
//! # Deviations from the C# code (each also documented where it applies)
//!
//! - **Services explicit**: the text metrics (`Services.TextMetricsProvider`) are given to the constructor, with the
//!   optional bitmap target provider that draws the toolbox icons of the description symbols put into a map
//!   (`Services.BitmapGraphicsTargetProvider`; without one the symbol definitions get no toolbox icon). The
//!   `SymbolDB` of the C# constructor is not held: the C# renderer only stores and clones it (the symbols come
//!   with the description lines).
//! - **Multiplication sign**: `replaceMultiplySign` is an argument of the private rendering instead of a field
//!   that each public rendering sets first (same behaviour).
//! - **Errors returned**: drawing, metrics and map errors are [`DescriptionError`]s; the invalid casts of the C#
//!   code (a symbol where a text is expected and the reverse) draw nothing; a missing white-out definition of
//!   [`DescriptionRenderer::render_to_map`] is an error (C# throws `KeyNotFoundException`).
//! - **Columns**: a number of columns below 1 counts as 1 (C# divides by zero).
//! - **Fonts**: the requested fonts are used with their `em_height` (the bundled Roboto fonts are always
//!   installed), as in the other renderers.
//! - **Symbol definitions of a map rendering**: the dictionary key `Pair<object, Symbol>(mapRenderer, symbol)` is
//!   [`SymDefDictKey::DescriptionSymbol`]: a number unique to each map rendering and the address of the shared
//!   symbol (`Arc::as_ptr`).

use crate::appearance::FontDesc;
use crate::appearance::description_appearance as da;
use crate::course_formatter::{CourseDescriptionSource, CourseFormatError, FormatResult, text_effects};
use crate::course_obj::{CourseObjError, DescriptionRendererSeam, SymDefDict, SymDefDictKey};
use crate::description_formatter::{DescriptionBox, DescriptionLine, DescriptionLineKind, get_course_description};
use crate::event_db::{CourseDesignator, DescriptionKind, EventDB};
use crate::geometry::{PointF, RectangleF, Size, SizeF, rect_center, transform_distance, transform_point};
use crate::image_resources::ImageResource;
use crate::matrix::Matrix;
use crate::sym_path::{SymPath, SymPathWithHoles};
use crate::symbol_db::{DescriptionError, DescriptionResult, Symbol, SymbolDB};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::graphics_target::{
    BitmapGraphicsTargetProvider, GraphicsKey, GraphicsTarget, TextFaceMetrics, TextMetrics,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::map::Map;
use pp_map::sym_def::{
    LineLikeSymDef, LineSymDef, PreferredSymbolKind, SymDefHandle, TextBlock, TextFont, TextSymDef,
    TextSymDefHorizAlignment, TextSymDefVertAlignment, next_text_element,
};
use pp_map::symbol::{AreaSymbol, LineSymbol, PointSymbol, TextSymbol};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// What a hit test hit (`HitTestKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HitTestKind {
    /// Nothing (`None`).
    #[default]
    None,
    /// A title; the box is always 0 (`Title`).
    Title,
    /// A secondary title; the box is always 0 (`SecondaryTitle`).
    SecondaryTitle,
    /// The header (name, length, climb or total controls); the box is 0, 1 or 2 (`Header`).
    Header,
    /// A normal box; the box is the column A to H (`NormalBox`).
    NormalBox,
    /// The text part of a normal line; the box is not valid (`NormalText`).
    NormalText,
    /// A directive; the box is always 0 (`Directive`).
    Directive,
    /// The text part of a directive; the box is not valid (`DirectiveText`).
    DirectiveText,
    /// A text line; the box is not valid (`OtherTextLine`).
    OtherTextLine,
    /// The key of the custom symbols at the bottom; the box is always 0 (`Key`).
    Key,
}

/// The result of a hit test (`HitTestResult`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HitTestResult {
    /// What was hit (`kind`).
    pub kind: HitTestKind,
    /// The first line of the description that was hit (`firstLine`).
    pub first_line: i32,
    /// The last line of the description that was hit (`lastLine`).
    pub last_line: i32,
    /// The box of the description that was hit (`box`).
    pub box_index: i32,
    /// The bounds of that box (`rect`).
    pub rect: RectangleF,
}

/// The horizontal alignment of a text in its rectangle (`TextAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextAlignment {
    /// Flush left.
    Left,
    /// Centered.
    Center,
    /// Flush right.
    #[allow(dead_code)]
    Right,
}

/// The number of fonts (`NUM_FONTS`).
const NUM_FONTS: usize = 9;
/// The title font (`TITLE_FONT`).
const TITLE_FONT: usize = 0;
/// The font of column A (`COLUMNA_FONT`).
const COLUMNA_FONT: usize = 1;
/// The font of column B (`COLUMNB_FONT`).
const COLUMNB_FONT: usize = 2;
/// The font of column F (`COLUMNF_FONT`).
const COLUMNF_FONT: usize = 3;
/// The font of two dimensions in column F (`COLUMNF_DOUBLE_FONT`).
const COLUMNF_DOUBLE_FONT: usize = 4;
/// The font of the directives (`DIRECTIVE_FONT`).
const DIRECTIVE_FONT: usize = 5;
/// The font of the text descriptions (`TEXT_FONT`).
const TEXT_FONT: usize = 6;
/// The font of the key (`KEY_FONT`).
const KEY_FONT: usize = 7;
/// The font of the text lines (`TEXTLINE_FONT`).
const TEXTLINE_FONT: usize = 8;

/// The font descriptions, by font number (`fontDescs`).
const FONT_DESCS: [FontDesc; NUM_FONTS] = [
    da::TITLE_FONT,
    da::COLUMN_A_FONT,
    da::COLUMN_B_FONT,
    da::COLUMN_F_FONT,
    da::COLUMN_F_SMALL_FONT,
    da::DIRECTIVE_FONT,
    da::TEXT_FONT,
    da::KEY_FONT,
    da::TEXT_LINE_FONT,
];

/// The alignments of the fonts, by font number (`fontAlignments`).
const FONT_ALIGNMENTS: [TextAlignment; NUM_FONTS] = [
    TextAlignment::Center,
    TextAlignment::Center,
    TextAlignment::Center,
    TextAlignment::Center,
    TextAlignment::Center,
    TextAlignment::Center,
    TextAlignment::Left,
    TextAlignment::Left,
    TextAlignment::Left,
];

/// The gap between columns as a fraction of the cell size (`columnGap`).
const COLUMN_GAP: f32 = 0.60;

/// Renders a control description sheet (`DescriptionRenderer`).
#[derive(Clone)]
pub struct DescriptionRenderer {
    /// Measures the texts (`Services.TextMetricsProvider`).
    text_metrics: Arc<dyn TextMetrics>,
    /// Draws the toolbox icons of the symbol definitions of a map rendering (`Services.BitmapGraphicsTargetProvider`).
    icon_target_provider: Option<Arc<dyn BitmapGraphicsTargetProvider>>,
    /// The margin around the sides, in device units (`margin`).
    margin: f32,
    /// The side of one box, in device units (`cellSize`).
    cell_size: f32,
    /// The number of columns (`numColumns`).
    num_columns: i32,
    /// The description to render, shared by the clones (`description`).
    description: Arc<[DescriptionLine]>,
    /// Symbols, text or both (`descriptionKind`).
    description_kind: DescriptionKind,
    /// Column H holds the score in a text description (`columnHScore`).
    column_h_score: bool,
}

impl fmt::Debug for DescriptionRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DescriptionRenderer")
            .field("margin", &self.margin)
            .field("cell_size", &self.cell_size)
            .field("num_columns", &self.num_columns)
            .field("lines", &self.description.len())
            .field("description_kind", &self.description_kind)
            .field("column_h_score", &self.column_h_score)
            .finish_non_exhaustive()
    }
}

impl DescriptionRenderer {
    /// A renderer with a margin of 3, a cell size of 30, one column and no description (`new
    /// DescriptionRenderer(symbolDB)`). Deviation: the services are given here and the `SymbolDB` is not held (see
    /// the module documentation).
    pub fn new(text_metrics: Arc<dyn TextMetrics>) -> DescriptionRenderer {
        DescriptionRenderer {
            text_metrics,
            icon_target_provider: None,
            margin: 3.0,
            cell_size: 30.0,
            num_columns: 1,
            description: Arc::from(Vec::new()),
            description_kind: DescriptionKind::Symbols,
            column_h_score: false,
        }
    }

    /// Sets the provider of the bitmap targets that draw the toolbox icons of the symbol definitions created by
    /// [`DescriptionRenderer::render_to_map`]; without one they have no icon.
    pub fn set_icon_target_provider(&mut self, provider: Option<Arc<dyn BitmapGraphicsTargetProvider>>) {
        self.icon_target_provider = provider;
    }

    /// The margin around the sides, in device units (`Margin`).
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

    /// The number of columns (`NumberOfColumns`).
    pub fn number_of_columns(&self) -> i32 {
        self.num_columns
    }

    /// Sets the number of columns.
    pub fn set_number_of_columns(&mut self, value: i32) {
        self.num_columns = value;
    }

    /// The description to render (`Description`).
    pub fn description(&self) -> &[DescriptionLine] {
        &self.description
    }

    /// Sets the description to render.
    pub fn set_description(&mut self, value: Vec<DescriptionLine>) {
        self.description = Arc::from(value);
    }

    /// Symbols, text or both (`DescriptionKind`).
    pub fn description_kind(&self) -> DescriptionKind {
        self.description_kind
    }

    /// Sets the kind of description.
    pub fn set_description_kind(&mut self, value: DescriptionKind) {
        self.description_kind = value;
    }

    /// Column H is kept for the score, even in a text description (`ColumnHScore`).
    pub fn column_h_score(&self) -> bool {
        self.column_h_score
    }

    /// Sets whether column H is kept for the score.
    pub fn set_column_h_score(&mut self, value: bool) {
        self.column_h_score = value;
    }

    /// The width of one column (`ColumnWidth`).
    pub fn column_width(&self) -> f32 {
        self.cell_size * self.width_in_cells() as f32
    }

    /// The gap between columns (`ColumnGap`).
    pub fn column_gap(&self) -> f32 {
        self.cell_size * COLUMN_GAP
    }

    /// The number of columns, at least 1 (deviation: C# divides by zero for 0).
    fn columns(&self) -> i32 {
        self.num_columns.max(1)
    }

    /// The number of lines.
    fn line_count(&self) -> i32 {
        i32::try_from(self.description.len()).unwrap_or(i32::MAX)
    }

    /// The size of the description, margins and columns included (`Measure`).
    pub fn measure(&self) -> SizeF {
        let n = self.columns();
        SizeF::new(
            self.column_width() * n as f32 + self.column_gap() * (n - 1) as f32 + self.margin * 2.0,
            self.cell_size * self.column_length_in_cells() as f32 + self.margin * 2.0,
        )
    }

    /// The size of the description in boxes, without the splitting into columns (`Boxes`).
    pub fn boxes(&self) -> Size {
        Size::new(self.width_in_cells(), self.line_count())
    }

    /// The bounds of lines, without the margins and line widths; with several columns, the first and last lines
    /// must be equal (`LineBounds(firstLine, lastLine)`).
    pub fn line_bounds(&self, first_line: i32, last_line: i32) -> RectangleF {
        debug_assert!(first_line == last_line || self.columns() == 1);
        let (row, col) = self.column_and_row(first_line);
        let width = self.width_in_cells() as f32;
        let mut rect = RectangleF::new(
            (width + COLUMN_GAP) * self.cell_size * col as f32,
            row as f32 * self.cell_size,
            width * self.cell_size,
            self.cell_size * (last_line - first_line + 1) as f32,
        );
        rect.offset(self.margin, self.margin);
        rect
    }

    /// The bounds of boxes (`BoxBounds`).
    pub fn box_bounds(&self, first_line: i32, last_line: i32, start_box: i32, end_box: i32) -> RectangleF {
        debug_assert!(first_line == last_line || self.columns() == 1);
        let mut rect = RectangleF::new(
            start_box as f32 * self.cell_size,
            first_line as f32 * self.cell_size,
            self.cell_size * (end_box - start_box + 1) as f32,
            self.cell_size * (last_line - first_line + 1) as f32,
        );
        rect.offset(self.margin, self.margin);
        rect
    }

    /// Renders the description at (0, 0) on a graphics target, only the lines that meet the clip rectangle
    /// (`RenderToGraphics`). The column F texts use the multiplication sign.
    pub fn render_to_graphics(&self, g: &mut dyn GraphicsTarget, clip_rect: RectangleF) -> DescriptionResult<()> {
        let mut renderer =
            GraphicsTargetRenderer::new(g, self.text_metrics.as_ref(), CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0))?;
        self.render(&mut renderer, clip_rect, 0, self.line_count(), true)
    }

    /// Draws the lines from `start_line` on, `count_lines` of them, with the upper left at (x, y)
    /// (`IPrintableRectangle.Draw`).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        x: f32,
        y: f32,
        start_line: i32,
        count_lines: i32,
    ) -> DescriptionResult<()> {
        let mut transform = Matrix::new();
        transform.translate(x, y);
        g.push_transform(&transform)?;
        let result = match GraphicsTargetRenderer::new(
            g,
            self.text_metrics.as_ref(),
            CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0),
        ) {
            Ok(mut renderer) => self.render(
                &mut renderer,
                RectangleF::new(-100000.0, -100000.0, 200000.0, 200000.0),
                start_line,
                count_lines,
                true,
            ),
            Err(e) => Err(e),
        };
        g.pop_transform()?;
        result
    }

    /// Puts the description into a map with its upper left at `point`, in a color, over a white-out rectangle
    /// (`RenderToMap`). `dict` must hold the white-out definition ([`SymDefDictKey::WhiteOut`]); the definitions
    /// of the description symbols are added to it. The column F texts keep their "x" (OCAD does not handle the
    /// multiplication sign well).
    pub fn render_to_map(
        &self,
        map: &mut Map,
        color: &Arc<SymColor>,
        point: PointF,
        dict: &mut SymDefDict,
    ) -> DescriptionResult<()> {
        // The transform: the y axis flipped.
        let mut mat = Matrix::new();
        mat.scale(1.0, -1.0);
        mat.translate(point.x, -point.y);

        // White out the background.
        let size = self.measure();
        let pts = [
            transform_point(PointF::new(0.0, 0.0), &mat),
            transform_point(PointF::new(size.width, 0.0), &mat),
            transform_point(PointF::new(size.width, size.height), &mat),
            transform_point(PointF::new(0.0, size.height), &mat),
            transform_point(PointF::new(0.0, 0.0), &mat),
        ];
        let path = SymPath::new(&pts)?;
        let Some(SymDefHandle::Area(white_out)) = dict.get(&SymDefDictKey::WhiteOut).cloned() else {
            return Err(DescriptionError::KeyNotFound(
                "The given key 'KeyWhiteOut' was not present in the dictionary.".to_string(),
            ));
        };
        map.add_symbol(Box::new(AreaSymbol::new(
            white_out,
            SymPathWithHoles::new(path, None),
            0.0,
            PointF::default(),
        )))?;

        let mut renderer = MapRenderer::new(map, Arc::clone(color), dict, self.icon_target_provider.as_deref());
        renderer.push_transform(&mat)?;
        self.render(
            &mut renderer,
            RectangleF::new(-100000.0, -100000.0, 200000.0, 200000.0),
            0,
            self.line_count(),
            false,
        )
    }

    /// Renders the description at (0, 0), only the lines from `start_line` on, `count_lines` of them, that meet the
    /// clip rectangle (`Render`).
    fn render<R: Renderer>(
        &self,
        renderer: &mut R,
        clip_rect: RectangleF,
        start_line: i32,
        count_lines: i32,
        replace_multiply_sign: bool,
    ) -> DescriptionResult<()> {
        let mut thick_line_counter = 0;

        // The thickness of a thick line, in device units.
        let thick_line_width = da::THICK_DESCRIPTION_LINE * self.cell_size / 100.0;

        let objects = self.create_objects(renderer, self.cell_size)?;
        let line_count = self.line_count();

        for (line, description_line) in (0..line_count).zip(self.description.iter()) {
            if line >= start_line && line < start_line.saturating_add(count_lines) {
                // Is the line to be drawn?
                let mut bounds = self.line_bounds(line, line);
                bounds.inflate(thick_line_width, thick_line_width);

                if bounds.intersects_with(clip_rect) {
                    let (row, col) = self.column_and_row(line - start_line);
                    let (_next_row, next_col) = self.column_and_row(line - start_line + 1);
                    let upper_left = PointF::new(
                        self.margin + (col as f32 * (self.width_in_cells() as f32 + COLUMN_GAP) * self.cell_size),
                        self.margin + row as f32 * self.cell_size,
                    );
                    if col > 0 && row == 0 {
                        thick_line_counter = 0;
                    }

                    // Each cell is 100 by 100, and the origin of the line is at (0, 0).
                    let mut matrix_new = Matrix::new();
                    matrix_new.translate(upper_left.x, upper_left.y);
                    matrix_new.scale(self.cell_size / 100.0, self.cell_size / 100.0);
                    renderer.push_transform(&matrix_new)?;

                    // The clip rectangle in the world coordinates of the line.
                    let clip_world = RectangleF::new(
                        (clip_rect.x - upper_left.x) * 100.0 / self.cell_size,
                        (clip_rect.y - upper_left.y) * 100.0 / self.cell_size,
                        clip_rect.width * 100.0 / self.cell_size,
                        clip_rect.height * 100.0 / self.cell_size,
                    );

                    // Draw the line. No top line between two titles or secondary titles.
                    let last_line =
                        line == line_count - 1 || line == start_line.saturating_add(count_lines) - 1 || next_col != col;
                    let draw_thick_line = thick_line_counter == 0 || line == start_line;
                    let no_top_line = line != 0
                        && DescriptionLine::no_boundary_between(
                            description_line,
                            &self.description[(line - 1) as usize],
                        );
                    let result = self.render_line(
                        renderer,
                        &objects,
                        description_line,
                        self.description_kind,
                        LineFlags { last_line, draw_thick_line, no_top_line, replace_multiply_sign },
                        clip_world,
                    );

                    renderer.pop_transform()?;
                    result?;
                }
            }

            update_thick_line_counter(description_line, &mut thick_line_counter);
        }
        Ok(())
    }

    /// The first and last lines of the run of lines of the same kind around a line (`LineBounds(line, out
    /// firstLine, out lastLine)`).
    fn line_run(&self, line: i32) -> (i32, i32) {
        let desc = &self.description;
        let at = |i: i32| &desc[i as usize];
        let desc_line = at(line);

        let mut first_line = line;
        while first_line > 0 && DescriptionLine::no_boundary_between(at(first_line - 1), desc_line) {
            first_line -= 1;
        }

        let mut last_line = line;
        while last_line < self.line_count() - 1 && DescriptionLine::no_boundary_between(at(last_line + 1), desc_line) {
            last_line += 1;
        }
        (first_line, last_line)
    }

    /// What a point in device coordinates hits (`HitTest`); single column only.
    pub fn hit_test(&self, point: PointF) -> HitTestResult {
        debug_assert!(self.num_columns == 1);

        let mut result = HitTestResult::default();

        // Compensate for the margin.
        let x = point.x - self.margin;
        let y = point.y - self.margin;

        // The total size, without the margin.
        let width = (self.width_in_cells() as f32 * self.cell_size) as i32;
        let height = (self.description.len() as f32 * self.cell_size) as i32;

        if x < 0.0 || x >= width as f32 || y < 0.0 || y >= height as f32 {
            // Outside the description.
            return HitTestResult {
                kind: HitTestKind::None,
                first_line: -1,
                last_line: -1,
                box_index: -1,
                rect: RectangleF::default(),
            };
        }

        // The line and column.
        let i_line = (y / self.cell_size) as i32;
        let i_col = (x / self.cell_size) as i32;
        result.first_line = i_line;
        result.last_line = i_line;
        let cs = self.cell_size;
        let line_y = i_line as f32 * cs;
        let line_kind = self.description[i_line as usize].kind;

        match line_kind {
            DescriptionLineKind::Title | DescriptionLineKind::SecondaryTitle | DescriptionLineKind::Text => {
                result.kind = match line_kind {
                    DescriptionLineKind::Title => HitTestKind::Title,
                    DescriptionLineKind::SecondaryTitle => HitTestKind::SecondaryTitle,
                    _ => HitTestKind::OtherTextLine,
                };
                result.box_index = 0;
                (result.first_line, result.last_line) = self.line_run(i_line);
                result.rect = RectangleF::new(
                    0.0,
                    result.first_line as f32 * cs,
                    width as f32,
                    cs * (result.last_line - result.first_line + 1) as f32,
                );
            }

            DescriptionLineKind::Header2Box => {
                if i_col < 3 {
                    result.kind = HitTestKind::Header;
                    result.box_index = 0;
                    result.rect = RectangleF::new(0.0, line_y, 3.0 * cs, cs);
                } else if i_col < 8 {
                    result.kind = HitTestKind::Header;
                    result.box_index = 1;
                    result.rect = RectangleF::new(3.0 * cs, line_y, 5.0 * cs, cs);
                } else {
                    result.kind = HitTestKind::None;
                    result.box_index = -1;
                    result.rect = RectangleF::new(8.0 * cs, line_y, 5.0 * cs, cs);
                }
            }

            DescriptionLineKind::Header3Box => {
                if i_col < 3 {
                    result.kind = HitTestKind::Header;
                    result.box_index = 0;
                    result.rect = RectangleF::new(0.0, line_y, 3.0 * cs, cs);
                } else if i_col < 6 {
                    result.kind = HitTestKind::Header;
                    result.box_index = 1;
                    result.rect = RectangleF::new(3.0 * cs, line_y, 3.0 * cs, cs);
                } else if i_col < 8 {
                    result.kind = HitTestKind::Header;
                    result.box_index = 2;
                    result.rect = RectangleF::new(6.0 * cs, line_y, 2.0 * cs, cs);
                } else {
                    result.kind = HitTestKind::None;
                    result.box_index = -1;
                    result.rect = RectangleF::new(8.0 * cs, line_y, 5.0 * cs, cs);
                }
            }

            DescriptionLineKind::Normal => {
                if self.description_kind == DescriptionKind::SymbolsAndText && i_col >= 8 {
                    result.kind = HitTestKind::NormalText;
                    result.box_index = -1;
                    result.rect = RectangleF::new(8.0 * cs, line_y, 5.0 * cs, cs);
                } else if self.description_kind == DescriptionKind::Text
                    && i_col >= 2
                    && !(self.column_h_score && i_col == 7)
                {
                    result.kind = HitTestKind::NormalText;
                    result.box_index = -1;
                    let boxes = if self.column_h_score { 5.0 } else { 6.0 };
                    result.rect = RectangleF::new(2.0 * cs, line_y, boxes * cs, cs);
                } else {
                    result.kind = HitTestKind::NormalBox;
                    result.box_index = i_col;
                    result.rect = RectangleF::new(i_col as f32 * cs, line_y, cs, cs);
                }
            }

            DescriptionLineKind::Directive => {
                if self.description_kind == DescriptionKind::SymbolsAndText && i_col >= 8 {
                    result.kind = HitTestKind::DirectiveText;
                    result.box_index = -1;
                    result.rect = RectangleF::new(8.0 * cs, line_y, 5.0 * cs, cs);
                } else if self.description_kind == DescriptionKind::Text {
                    result.kind = HitTestKind::DirectiveText;
                    result.box_index = -1;
                    result.rect = RectangleF::new(0.0, line_y, 8.0 * cs, cs);
                } else {
                    result.kind = HitTestKind::Directive;
                    result.box_index = 0;
                    result.rect = RectangleF::new(0.0, line_y, 8.0 * cs, cs);
                }
            }

            DescriptionLineKind::Key => {
                result.kind = HitTestKind::Key;
                result.box_index = 0;
                result.rect = RectangleF::new(0.0, line_y, width as f32, cs);
            }
        }

        result.rect.offset(self.margin, self.margin); // compensate for the margin again.
        result
    }

    /// The width in cells: 8, or 13 with the text (`WidthInCells`).
    fn width_in_cells(&self) -> i32 {
        if self.description_kind == DescriptionKind::SymbolsAndText { 13 } else { 8 }
    }

    /// The number of boxes down a full column (`ColumnLengthInCells`).
    pub fn column_length_in_cells(&self) -> i32 {
        let n = self.columns();
        (self.line_count() + (n - 1)) / n
    }

    /// The (row, column) of a line, with the columns (`ColumnAndRow`).
    fn column_and_row(&self, line: i32) -> (i32, i32) {
        let n = self.columns();
        if n == 1 {
            return (line, 0);
        }
        let mut line = line;
        let mut column = 0;
        let mut number_of_long_columns = self.line_count() % n;
        if number_of_long_columns == 0 {
            number_of_long_columns = n;
        }
        let first_column_length = self.column_length_in_cells();
        let length_of = |column: i32| {
            if column < number_of_long_columns { first_column_length } else { first_column_length - 1 }
        };
        while line >= length_of(column) {
            line -= length_of(column);
            column += 1;
            if length_of(column) <= 0 {
                break; // only short columns of no lines are left (C# loops for ever)
            }
        }
        (line, column)
    }

    /// Creates the pens and fonts, with each cell 100 by 100 (`CreateObjects`). The objects are created with the
    /// transform they are drawn in, translations aside.
    fn create_objects<R: Renderer>(&self, renderer: &mut R, cell_size: f32) -> DescriptionResult<Objects<R>> {
        let mut matrix_new = Matrix::new();
        matrix_new.scale(cell_size / 100.0, cell_size / 100.0);
        renderer.push_transform(&matrix_new)?;

        let result = (|| {
            let thick_pen = renderer.create_pen(da::THICK_DESCRIPTION_LINE, LineJoinMode::Miter, LineCapMode::Flat)?;
            let thin_pen = renderer.create_pen(da::THIN_DESCRIPTION_LINE, LineJoinMode::Miter, LineCapMode::Flat)?;
            let mut fonts = Vec::with_capacity(NUM_FONTS);
            for (desc, alignment) in FONT_DESCS.iter().zip(FONT_ALIGNMENTS) {
                fonts.push(renderer.create_font(desc.name, desc.em_height, desc.bold, desc.italic, alignment)?);
            }
            Ok(Objects { thick_pen, thin_pen, fonts })
        })();

        renderer.pop_transform()?;
        result
    }

    /// Draws a single line of text in a rectangle, centered or flush left, shrunk to fit; nothing when the
    /// rectangle misses the clip rectangle (`RenderSingleLineText`).
    #[allow(clippy::too_many_arguments)]
    fn render_single_line_text<R: Renderer>(
        renderer: &mut R,
        objects: &Objects<R>,
        font_number: usize,
        alignment: TextAlignment,
        s: Option<&str>,
        rect: RectangleF,
        clip_rect: RectangleF,
    ) -> DescriptionResult<()> {
        let Some(s) = s.filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        if !rect.intersects_with(clip_rect) {
            return Ok(());
        }

        // Does the text fit?
        let font = &objects.fonts[font_number];
        let width = renderer.measure_single_line_text(font, s, rect, alignment)?;

        if width <= rect.width {
            // The text fits.
            renderer.draw_single_line_text(font, s, rect, alignment)
        } else {
            // The text is too wide with the normal font: scale it down.
            let scale_factor = (rect.width / width) * 0.95;
            let desc = &FONT_DESCS[font_number];
            let scaled_font = renderer.create_font(
                desc.name,
                desc.em_height * scale_factor,
                desc.bold,
                desc.italic,
                FONT_ALIGNMENTS[font_number],
            )?;
            renderer.draw_single_line_text(&scaled_font, s, rect, alignment)
        }
    }

    /// Draws text in a rectangle, centered or flush left, wrapped to several lines and shrunk by 5 % steps until it
    /// fits; nothing when the rectangle misses the clip rectangle (`RenderWrappedText`).
    fn render_wrapped_text<R: Renderer>(
        renderer: &mut R,
        objects: &Objects<R>,
        font_index: usize,
        alignment: TextAlignment,
        s: Option<&str>,
        rect: RectangleF,
        clip_rect: RectangleF,
    ) -> DescriptionResult<()> {
        let Some(s) = s.filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        if !rect.intersects_with(clip_rect) {
            return Ok(());
        }

        let desc = &FONT_DESCS[font_index];
        let mut current_height = desc.em_height;
        let mut smaller_font: Option<R::Font> = None;

        // Shrink the font by 5 % until the text fits.
        loop {
            let font = smaller_font.as_ref().unwrap_or(&objects.fonts[font_index]);
            if renderer.wrapped_text_fits(font, s, rect, alignment)? {
                break;
            }
            current_height *= 0.95;
            smaller_font = Some(renderer.create_font(
                desc.name,
                current_height,
                desc.bold,
                desc.italic,
                FONT_ALIGNMENTS[font_index],
            )?);
        }

        let font = smaller_font.as_ref().unwrap_or(&objects.fonts[font_index]);
        renderer.draw_wrapped_text(font, s, rect, alignment)
    }

    /// Draws a symbol in a rectangle; nothing when the rectangle misses the clip rectangle (`RenderSymbol`).
    fn render_symbol<R: Renderer>(
        renderer: &mut R,
        symbol: Option<&Arc<Symbol>>,
        rect: RectangleF,
        clip_rect: RectangleF,
    ) -> DescriptionResult<()> {
        let Some(symbol) = symbol else {
            return Ok(());
        };
        if !rect.intersects_with(clip_rect) {
            return Ok(());
        }
        renderer.draw_symbol(symbol, rect)
    }

    /// Draws a column F text in a rectangle, with the special characters of column F: "|" puts the two parts one
    /// above the other, "/" puts them on each side of a diagonal line (`RenderColumnFText`).
    fn render_column_f_text<R: Renderer>(
        renderer: &mut R,
        objects: &Objects<R>,
        s: &str,
        rect: RectangleF,
        clip_rect: RectangleF,
        replace_multiply_sign: bool,
    ) -> DescriptionResult<()> {
        if !rect.intersects_with(clip_rect) {
            return Ok(());
        }
        let (left, top, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());

        let s = if replace_multiply_sign {
            s.replace('x', "\u{00D7}") // U+00D7 is the multiplication sign
        } else {
            s.to_string()
        };

        let mut split: Option<(&str, &str, RectangleF, RectangleF, bool)> = None;
        if let Some(index) = s.find('|') {
            let rect_first = RectangleF::new(left, top, right - left, (bottom - top) / 2.0);
            let rect_second = RectangleF::new(left, top + (bottom - top) / 2.0, right - left, (bottom - top) / 2.0);
            split = Some((&s[..index], &s[index + 1..], rect_first, rect_second, false));
        } else if let Some(index) = s.find('/') {
            let rect_first = RectangleF::new(left, top, (right - left) * 0.63, (bottom - top) / 2.0);
            let rect_second = RectangleF::new(
                left + (right - left) * 0.37,
                top + (bottom - top) / 2.0,
                (right - left) * 0.63,
                (bottom - top) / 2.0,
            );
            split = Some((&s[..index], &s[index + 1..], rect_first, rect_second, true));
        }

        match split {
            Some((first, second, rect_first, rect_second, draw_diagonal_line)) => {
                if draw_diagonal_line {
                    renderer.draw_line(&objects.thin_pen, right, top, left, bottom)?;
                }
                Self::render_single_line_text(
                    renderer,
                    objects,
                    COLUMNF_DOUBLE_FONT,
                    TextAlignment::Center,
                    Some(first),
                    rect_first,
                    clip_rect,
                )?;
                Self::render_single_line_text(
                    renderer,
                    objects,
                    COLUMNF_DOUBLE_FONT,
                    TextAlignment::Center,
                    Some(second),
                    rect_second,
                    clip_rect,
                )
            }
            None => Self::render_single_line_text(
                renderer,
                objects,
                COLUMNF_FONT,
                TextAlignment::Center,
                Some(&s),
                rect,
                clip_rect,
            ),
        }
    }

    /// Renders one line of the description; `clip_rect` is in the world coordinates of the line (`RenderLine`).
    fn render_line<R: Renderer>(
        &self,
        renderer: &mut R,
        objects: &Objects<R>,
        description_line: &DescriptionLine,
        description_kind: DescriptionKind,
        flags: LineFlags,
        clip_rect: RectangleF,
    ) -> DescriptionResult<()> {
        let full_width = (self.width_in_cells() * 100) as f32;
        let thick = &objects.thick_pen;
        let thin = &objects.thin_pen;
        let text_of =
            |i: usize| description_line.boxes.get(i).and_then(Option::as_ref).and_then(DescriptionBox::as_text);
        let symbol_of =
            |i: usize| description_line.boxes.get(i).and_then(Option::as_ref).and_then(DescriptionBox::as_symbol);
        let ltrb = RectangleF::from_ltrb;
        let textual = description_line.textual.as_deref();

        // The top line.
        if !flags.no_top_line {
            if description_line.kind != DescriptionLineKind::Normal || flags.draw_thick_line {
                renderer.draw_line(thick, 0.0, 0.0, full_width, 0.0)?;
            } else {
                renderer.draw_line(thin, 0.0, 0.0, full_width, 0.0)?;
            }
        }

        // The bottom line, if requested.
        if flags.last_line {
            renderer.draw_line(thick, 0.0, 100.0, full_width, 100.0)?;
        }

        // The side lines.
        let line_top = -da::THICK_DESCRIPTION_LINE / 2.0;
        let line_bottom = 100.0 + da::THICK_DESCRIPTION_LINE / 2.0;
        renderer.draw_line(thick, 0.0, line_top, 0.0, line_bottom)?;
        let text_wide_line = matches!(
            description_line.kind,
            DescriptionLineKind::Title | DescriptionLineKind::SecondaryTitle | DescriptionLineKind::Text
        );
        if !(description_kind == DescriptionKind::SymbolsAndText && text_wide_line) {
            renderer.draw_line(thick, 800.0, line_top, 800.0, line_bottom)?;
        }
        if description_kind == DescriptionKind::SymbolsAndText {
            renderer.draw_line(thick, 1300.0, line_top, 1300.0, line_bottom)?;
        }

        match description_line.kind {
            DescriptionLineKind::Title | DescriptionLineKind::SecondaryTitle => {
                Self::render_single_line_text(
                    renderer,
                    objects,
                    TITLE_FONT,
                    TextAlignment::Center,
                    text_of(0),
                    ltrb(0.0, 0.0, full_width, 100.0),
                    clip_rect,
                )?;
            }

            DescriptionLineKind::Header2Box => {
                renderer.draw_line(thick, 300.0, line_top, 300.0, line_bottom)?;
                let boxes = [(0, 0.0, 300.0), (1, 300.0, 800.0)];
                for (i, l, r) in boxes {
                    Self::render_single_line_text(
                        renderer,
                        objects,
                        TITLE_FONT,
                        TextAlignment::Center,
                        text_of(i),
                        ltrb(l, 0.0, r, 100.0),
                        clip_rect,
                    )?;
                }
            }

            DescriptionLineKind::Header3Box => {
                renderer.draw_line(thick, 300.0, line_top, 300.0, line_bottom)?;
                renderer.draw_line(thick, 600.0, line_top, 600.0, line_bottom)?;
                let boxes = [(0, 0.0, 300.0), (1, 300.0, 600.0), (2, 600.0, 800.0)];
                for (i, l, r) in boxes {
                    Self::render_single_line_text(
                        renderer,
                        objects,
                        TITLE_FONT,
                        TextAlignment::Center,
                        text_of(i),
                        ltrb(l, 0.0, r, 100.0),
                        clip_rect,
                    )?;
                }
            }

            DescriptionLineKind::Directive => {
                if description_kind == DescriptionKind::Text {
                    Self::render_wrapped_text(
                        renderer,
                        objects,
                        TEXT_FONT,
                        TextAlignment::Left,
                        textual,
                        ltrb(15.0, 0.0, 785.0, 100.0),
                        clip_rect,
                    )?;
                } else {
                    Self::render_symbol(renderer, symbol_of(0), ltrb(0.0, 0.0, 800.0, 100.0), clip_rect)?;
                    Self::render_single_line_text(
                        renderer,
                        objects,
                        DIRECTIVE_FONT,
                        TextAlignment::Center,
                        text_of(1),
                        ltrb(300.0, 0.0, 500.0, 100.0),
                        clip_rect,
                    )?;
                    if description_kind == DescriptionKind::SymbolsAndText {
                        Self::render_wrapped_text(
                            renderer,
                            objects,
                            TEXT_FONT,
                            TextAlignment::Left,
                            textual,
                            ltrb(815.0, 0.0, 1285.0, 100.0),
                            clip_rect,
                        )?;
                    }
                }
            }

            DescriptionLineKind::Normal => {
                // Which boxes to show?
                let mut boxes_to_show: fn(usize, bool) -> bool = |_, _| true;

                if description_kind == DescriptionKind::Text {
                    renderer.draw_line(thin, 100.0, line_top, 100.0, line_bottom)?;
                    renderer.draw_line(thick, 200.0, line_top, 200.0, line_bottom)?;
                    if self.column_h_score {
                        renderer.draw_line(thick, 700.0, line_top, 700.0, line_bottom)?;
                    }
                    let right = if self.column_h_score { 685.0 } else { 785.0 };
                    Self::render_wrapped_text(
                        renderer,
                        objects,
                        TEXT_FONT,
                        TextAlignment::Left,
                        textual,
                        ltrb(215.0, 0.0, right, 100.0),
                        clip_rect,
                    )?;

                    boxes_to_show = |i, column_h_score| if column_h_score { i < 2 || i == 7 } else { i < 2 };
                } else {
                    renderer.draw_line(thin, 100.0, line_top, 100.0, line_bottom)?;
                    renderer.draw_line(thin, 200.0, line_top, 200.0, line_bottom)?;
                    renderer.draw_line(thick, 300.0, line_top, 300.0, line_bottom)?;
                    renderer.draw_line(thin, 400.0, line_top, 400.0, line_bottom)?;
                    renderer.draw_line(thin, 500.0, line_top, 500.0, line_bottom)?;
                    renderer.draw_line(thick, 600.0, line_top, 600.0, line_bottom)?;
                    renderer.draw_line(thin, 700.0, line_top, 700.0, line_bottom)?;

                    if description_kind == DescriptionKind::SymbolsAndText {
                        renderer.draw_line(thick, 1300.0, line_top, 1300.0, line_bottom)?;
                        Self::render_wrapped_text(
                            renderer,
                            objects,
                            TEXT_FONT,
                            TextAlignment::Left,
                            textual,
                            ltrb(815.0, 0.0, 1285.0, 100.0),
                            clip_rect,
                        )?;
                    }
                }

                for i in 0..8usize {
                    if !boxes_to_show(i, self.column_h_score) {
                        continue;
                    }
                    let left = (i * 100) as f32;
                    let rect = ltrb(left, 0.0, left + 100.0, 100.0);
                    match description_line.boxes.get(i).and_then(Option::as_ref) {
                        Some(DescriptionBox::Symbol(symbol)) => {
                            Self::render_symbol(renderer, Some(symbol), rect, clip_rect)?;
                        }
                        Some(DescriptionBox::Text(text)) => {
                            if i == 5 {
                                Self::render_column_f_text(
                                    renderer,
                                    objects,
                                    text,
                                    rect,
                                    clip_rect,
                                    flags.replace_multiply_sign,
                                )?;
                            } else {
                                let font = if i == 0 { COLUMNA_FONT } else { COLUMNB_FONT };
                                Self::render_single_line_text(
                                    renderer,
                                    objects,
                                    font,
                                    TextAlignment::Center,
                                    Some(text),
                                    rect,
                                    clip_rect,
                                )?;
                            }
                        }
                        None => {}
                    }
                }
            }

            DescriptionLineKind::Key => {
                Self::render_symbol(renderer, symbol_of(0), ltrb(100.0, 0.0, 200.0, 100.0), clip_rect)?;
                let text = format!("= {}", text_of(1).unwrap_or(""));
                Self::render_single_line_text(
                    renderer,
                    objects,
                    KEY_FONT,
                    TextAlignment::Left,
                    Some(&text),
                    ltrb(200.0, 0.0, 800.0, 100.0),
                    clip_rect,
                )?;
            }

            DescriptionLineKind::Text => {
                Self::render_wrapped_text(
                    renderer,
                    objects,
                    TEXTLINE_FONT,
                    TextAlignment::Left,
                    text_of(0),
                    ltrb(20.0, 0.0, full_width, 100.0),
                    clip_rect,
                )?;
            }
        }
        Ok(())
    }
}

/// Updates the counter that says when a thick line is drawn (whenever it is 0): after a start, and after every
/// three normal lines (`UpdateThickLineCounter`).
fn update_thick_line_counter(description_line: &DescriptionLine, thick_line_counter: &mut i32) {
    if description_line.kind == DescriptionLineKind::Normal {
        if matches!(description_line.boxes.first(), Some(Some(DescriptionBox::Symbol(_)))) {
            *thick_line_counter = 0; // a thick line after the start too
        } else {
            // A thick line after every three normal lines.
            *thick_line_counter += 1;
            if *thick_line_counter == 3 {
                *thick_line_counter = 0;
            }
        }
    } else {
        *thick_line_counter = 0;
    }
}

/// How one line is drawn (the boolean arguments of `RenderLine`).
#[derive(Debug, Clone, Copy)]
struct LineFlags {
    /// The last line of a column: draw the bottom line (`lastLine`).
    last_line: bool,
    /// The top line is thick (`drawThickLine`).
    draw_thick_line: bool,
    /// No top line, between two lines of the same title or text (`noTopLine`).
    no_top_line: bool,
    /// Column F uses the multiplication sign (`replaceMultiplySign`).
    replace_multiply_sign: bool,
}

/// The pens and fonts of a rendering (`thickPen`, `thinPen`, `fonts`).
struct Objects<R: Renderer> {
    /// The thick pen.
    thick_pen: R::Pen,
    /// The thin pen.
    thin_pen: R::Pen,
    /// The fonts, by font number.
    fonts: Vec<R::Font>,
}

// ---------------------------------------------------------------------------------------------------------------
// The two renderers (`IRenderer`)
// ---------------------------------------------------------------------------------------------------------------

/// Where a description is drawn: a graphics target or a map (`IRenderer`).
trait Renderer {
    /// A pen (`CreatePen` result).
    type Pen;
    /// A font (`CreateFont` result).
    type Font;

    /// Pushes a transform (`PushTransform`).
    fn push_transform(&mut self, m: &Matrix) -> DescriptionResult<()>;
    /// Pops the transform (`PopTransform`).
    fn pop_transform(&mut self) -> DescriptionResult<()>;
    /// Creates a pen to draw lines (`CreatePen`).
    fn create_pen(
        &mut self,
        thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> DescriptionResult<Self::Pen>;
    /// Draws a line with a pen (`DrawLine`).
    fn draw_line(&mut self, pen: &Self::Pen, x1: f32, y1: f32, x2: f32, y2: f32) -> DescriptionResult<()>;
    /// Creates a font (`CreateFont`).
    fn create_font(
        &mut self,
        font_name: &str,
        em_height: f32,
        bold: bool,
        italic: bool,
        alignment: TextAlignment,
    ) -> DescriptionResult<Self::Font>;
    /// Draws one line of text (`DrawSingleLineText`).
    fn draw_single_line_text(
        &mut self,
        font: &Self::Font,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()>;
    /// The width of one line of text (`MeasureSingleLineText`).
    fn measure_single_line_text(
        &mut self,
        font: &Self::Font,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<f32>;
    /// Draws text wrapped to several lines (`DrawWrappedText`).
    fn draw_wrapped_text(
        &mut self,
        font: &Self::Font,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()>;
    /// Whether the wrapped text fits in the rectangle (`WrappedTextFits`).
    fn wrapped_text_fits(
        &mut self,
        font: &Self::Font,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<bool>;
    /// Draws a symbol (`DrawSymbol`).
    fn draw_symbol(&mut self, symbol: &Arc<Symbol>, rect: RectangleF) -> DescriptionResult<()>;
}

/// A font of a graphics target and its metrics (`GraphicsTargetRenderer.FontInfo`).
struct FontInfo {
    /// The key of the font on the target.
    key: GraphicsKey,
    /// The metrics of the font (`Metrics`).
    metrics: Box<dyn TextFaceMetrics>,
}

/// Draws on a graphics target, which may have any transform (`GraphicsTargetRenderer`).
struct GraphicsTargetRenderer<'g> {
    /// The target (`grTarget`).
    g: &'g mut dyn GraphicsTarget,
    /// Measures the texts (`textMetrics`).
    text_metrics: &'g dyn TextMetrics,
    /// The color of everything (`color`).
    color: CmykColor,
    /// The brush of the color (the color object as key in C#).
    brush: GraphicsKey,
}

impl<'g> GraphicsTargetRenderer<'g> {
    /// A renderer on a target, in a color; creates the brush of the color.
    fn new(
        g: &'g mut dyn GraphicsTarget,
        text_metrics: &'g dyn TextMetrics,
        color: CmykColor,
    ) -> DescriptionResult<GraphicsTargetRenderer<'g>> {
        let brush = GraphicsKey::new();
        g.create_solid_brush(brush, color)?;
        Ok(GraphicsTargetRenderer { g, text_metrics, color, brush })
    }

    /// The height of wrapped lines.
    fn wrapped_height(font: &FontInfo, num_lines: usize) -> f32 {
        let m = &font.metrics;
        m.ascent() + m.descent() + (num_lines as f32 - 1.0) * m.recommended_line_spacing()
    }
}

impl Renderer for GraphicsTargetRenderer<'_> {
    type Pen = GraphicsKey;
    type Font = FontInfo;

    fn push_transform(&mut self, m: &Matrix) -> DescriptionResult<()> {
        Ok(self.g.push_transform(m)?)
    }

    fn pop_transform(&mut self) -> DescriptionResult<()> {
        Ok(self.g.pop_transform()?)
    }

    fn create_pen(
        &mut self,
        thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> DescriptionResult<GraphicsKey> {
        let pen = GraphicsKey::new();
        self.g.create_pen(pen, self.color, thickness, line_cap, line_join, 5.0)?;
        Ok(pen)
    }

    fn draw_line(&mut self, pen: &GraphicsKey, x1: f32, y1: f32, x2: f32, y2: f32) -> DescriptionResult<()> {
        Ok(self.g.draw_line(*pen, PointF::new(x1, y1), PointF::new(x2, y2))?)
    }

    fn create_font(
        &mut self,
        font_name: &str,
        em_height: f32,
        bold: bool,
        italic: bool,
        _alignment: TextAlignment,
    ) -> DescriptionResult<FontInfo> {
        let effects = text_effects(bold, italic);
        let metrics = self.text_metrics.get_text_face_metrics(font_name, em_height, effects)?;
        let key = GraphicsKey::new();
        self.g.create_font(key, font_name, em_height, effects)?;
        Ok(FontInfo { key, metrics })
    }

    fn measure_single_line_text(
        &mut self,
        font: &FontInfo,
        text: &str,
        _rect: RectangleF,
        _horiz_alignment: TextAlignment,
    ) -> DescriptionResult<f32> {
        Ok(font.metrics.get_text_width(text))
    }

    fn draw_single_line_text(
        &mut self,
        font: &FontInfo,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()> {
        let size = font.metrics.get_text_size(text);
        let center = rect_center(rect);
        let y = center.y - (font.metrics.ascent() + font.metrics.descent()) / 2.0;
        let x = match horiz_alignment {
            TextAlignment::Left => rect.left(),
            TextAlignment::Center => center.x - (size.width / 2.0),
            TextAlignment::Right => rect.right() - size.width,
        };
        Ok(self.g.draw_text(text, font.key, self.brush, PointF::new(x, y))?)
    }

    fn wrapped_text_fits(
        &mut self,
        font: &FontInfo,
        text: &str,
        rect: RectangleF,
        _horiz_alignment: TextAlignment,
    ) -> DescriptionResult<bool> {
        let wrapped = wrap_text(font.metrics.as_ref(), text, rect.width);
        Ok(Self::wrapped_height(font, wrapped.len()) <= rect.height)
    }

    fn draw_wrapped_text(
        &mut self,
        font: &FontInfo,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()> {
        let wrapped = wrap_text(font.metrics.as_ref(), text, rect.width);
        let height = Self::wrapped_height(font, wrapped.len());

        let mut y = rect_center(rect).y - height / 2.0;
        let line_height = font.metrics.ascent() + font.metrics.descent();

        for line in &wrapped {
            let line_rect = RectangleF::new(rect.x, y, rect.width, line_height);
            self.draw_single_line_text(font, line, line_rect, horiz_alignment)?;
            y += font.metrics.recommended_line_spacing();
        }
        Ok(())
    }

    fn draw_symbol(&mut self, symbol: &Arc<Symbol>, rect: RectangleF) -> DescriptionResult<()> {
        Ok(symbol.draw(self.g, self.color, rect)?)
    }
}

/// Wraps text into lines of `width` or less (`WrapText`).
fn wrap_text(metrics: &dyn TextFaceMetrics, text: &str, width: f32) -> Vec<String> {
    let mut line_list = Vec::new();
    let mut rest = Some(text.to_string());
    while let Some(text) = rest {
        let (line, remaining) = wrap_one_line(metrics, &text, width);
        line_list.push(line);
        rest = remaining;
    }
    line_list
}

/// The part of `line` that fits in `line_width`, and the rest for the next lines, `None` when nothing is left
/// (`WrapOneLine`).
fn wrap_one_line(metrics: &dyn TextFaceMetrics, line: &str, line_width: f32) -> (String, Option<String>) {
    let mut line_so_far = String::new();
    let mut line = line;
    let mut width_used = 0.0f32;
    let mut use_single_letters = false;

    while !line.is_empty() {
        // The next segment of text to add.
        let next_segment = if use_single_letters { next_text_element(line) } else { get_next_text_segment(line) };
        if next_segment.is_empty() {
            break;
        }

        // Does the segment fit on the line?
        let segment_width = metrics.get_text_width(next_segment);
        if segment_width + width_used > line_width {
            // It does not fit. With nothing placed yet, try single letters.
            if width_used == 0.0 {
                if !use_single_letters {
                    use_single_letters = true;
                    continue;
                }
            } else {
                break; // done
            }
        }

        // Add the segment to the line, and remove it from the text.
        line_so_far.push_str(next_segment);
        line = &line[next_segment.len()..];
        width_used += segment_width;
    }

    // When wrapping, the new line replaces spaces.
    if !line.is_empty() {
        // Remove the trailing spaces of this line.
        while line_so_far.ends_with(' ') {
            line_so_far.pop();
        }
        // Remove the leading spaces of the next line.
        line = line.trim_start_matches(' ');
    }

    let rest = if line.is_empty() { None } else { Some(line.to_string()) };
    (line_so_far, rest)
}

/// The next segment of text: a space, a tab, or the word up to the next space or tab (`GetNextTextSegment`).
fn get_next_text_segment(text: &str) -> &str {
    if text.starts_with(' ') {
        return " ";
    }
    if text.starts_with('\t') {
        return "\t";
    }
    let end = text.find([' ', '\t']).unwrap_or(text.len());
    &text[..end]
}

/// The number given to each map rendering, for the keys of its symbol definitions.
static MAP_RENDERING_NUMBER: AtomicU64 = AtomicU64::new(1);

/// Puts the drawing into a map, creating symbol definitions as needed (`MapRenderer`).
struct MapRenderer<'m> {
    /// The map (`map`).
    map: &'m mut Map,
    /// The color of everything (`color`).
    color: Arc<SymColor>,
    /// The current transform (`currentTransform`).
    current_transform: Matrix,
    /// The pushed transforms (`transformStack`).
    transform_stack: Vec<Matrix>,
    /// The definitions of the map (`dict`).
    dict: &'m mut SymDefDict,
    /// The number of this rendering (the renderer object of the C# keys).
    number: u64,
    /// Draws the toolbox icons of the symbol definitions.
    icon_target_provider: Option<&'m dyn BitmapGraphicsTargetProvider>,
}

impl<'m> MapRenderer<'m> {
    /// A renderer into a map, in a color.
    fn new(
        map: &'m mut Map,
        color: Arc<SymColor>,
        dict: &'m mut SymDefDict,
        icon_target_provider: Option<&'m dyn BitmapGraphicsTargetProvider>,
    ) -> MapRenderer<'m> {
        MapRenderer {
            map,
            color,
            current_transform: Matrix::new(),
            transform_stack: Vec::new(),
            dict,
            number: MAP_RENDERING_NUMBER.fetch_add(1, Ordering::Relaxed),
            icon_target_provider,
        }
    }

    /// A free OCAD id (`GetOcadId`).
    fn get_ocad_id(&self) -> String {
        self.map.get_free_symbol_id(810)
    }

    /// The inverse of the current transform (`inverseTransform`).
    fn inverse_transform(&self) -> DescriptionResult<Matrix> {
        let mut inverse = self.current_transform;
        inverse.invert().map_err(|e| DescriptionError::Argument(e.to_string()))?;
        Ok(inverse)
    }

    /// The location of a text: the left of the rectangle, with the top of the characters half their height above
    /// its vertical middle.
    fn single_line_location(&self, font: &TextSymDef, rect: RectangleF) -> PointF {
        let x = rect.left();
        let y = (rect.top() + rect.bottom()) / 2.0; // the middle
        let mut base_location = transform_point(PointF::new(x, y), &self.current_transform);
        base_location.y += (font.font_ascent() + font.font_descent()) / 2.0; // half the height of the characters
        base_location
    }

    /// A text symbol of one text (`new TextSymbol(symdef, new string[1] { text }, ...)`).
    fn text_symbol(font: &Arc<TextSymDef>, text: &str, location: PointF, width: f32) -> TextSymbol {
        TextSymbol::new(
            Arc::clone(font),
            vec![text.to_string()],
            location,
            0.0,
            width,
            TextSymDefHorizAlignment::Default,
            TextSymDefVertAlignment::Default,
        )
    }
}

impl Renderer for MapRenderer<'_> {
    type Pen = Arc<LineSymDef>;
    type Font = Arc<TextSymDef>;

    fn push_transform(&mut self, m: &Matrix) -> DescriptionResult<()> {
        self.transform_stack.push(self.current_transform);
        let mut new_transform = self.current_transform;
        new_transform.multiply(m); // prepend
        self.current_transform = new_transform;
        Ok(())
    }

    fn pop_transform(&mut self) -> DescriptionResult<()> {
        self.current_transform =
            self.transform_stack.pop().ok_or_else(|| DescriptionError::InvalidOperation("Stack empty.".to_string()))?;
        Ok(())
    }

    fn create_pen(
        &mut self,
        thickness: f32,
        line_join: LineJoinMode,
        line_cap: LineCapMode,
    ) -> DescriptionResult<Arc<LineSymDef>> {
        let symdef = LineSymDef::new(
            "Description: line",
            &self.get_ocad_id(),
            Some(Arc::clone(&self.color)),
            transform_distance(thickness, &self.current_transform),
            line_join,
            line_cap,
        );
        self.dict.set_toolbox_image(&symdef, ImageResource::DescLineOcadToolbox).map_err(object_error)?;
        let symdef = Arc::new(symdef);
        self.map.add_symdef(SymDefHandle::Line(Arc::clone(&symdef) as Arc<dyn LineLikeSymDef>))?;
        Ok(symdef)
    }

    fn draw_line(&mut self, pen: &Arc<LineSymDef>, x1: f32, y1: f32, x2: f32, y2: f32) -> DescriptionResult<()> {
        let points = [
            transform_point(PointF::new(x1, y1), &self.current_transform),
            transform_point(PointF::new(x2, y2), &self.current_transform),
        ];
        let path = SymPath::new(&points)?;
        let def: Arc<dyn LineLikeSymDef> = Arc::clone(pen) as Arc<dyn LineLikeSymDef>;
        self.map.add_symbol(Box::new(LineSymbol::new(def, path)))?;
        Ok(())
    }

    fn create_font(
        &mut self,
        font_name: &str,
        em_height: f32,
        bold: bool,
        italic: bool,
        alignment: TextAlignment,
    ) -> DescriptionResult<Arc<TextSymDef>> {
        let mut symdef =
            TextSymDef::new("Description: text", &self.get_ocad_id(), PreferredSymbolKind::NormalText, None);

        let font_align = match alignment {
            TextAlignment::Right => TextSymDefHorizAlignment::Right,
            TextAlignment::Center => TextSymDefHorizAlignment::Center,
            TextAlignment::Left => TextSymDefHorizAlignment::Left,
        };

        symdef.set_font(TextFont {
            font_name: font_name.to_string(),
            font_size: transform_distance(em_height, &self.current_transform),
            effects: text_effects(bold, italic),
            font_color: Some(Arc::clone(&self.color)),
            line_spacing: transform_distance(em_height * 1.1, &self.current_transform),
            para_spacing: 0.0,
            first_indent: 0.0,
            rest_indent: 0.0,
            tabs: None,
            char_spacing: 0.0,
            word_spacing: 1.0,
            font_alignment: font_align,
            vert_alignment: TextSymDefVertAlignment::TopAscent,
        })?;
        self.dict.set_toolbox_image(&symdef, ImageResource::DescTextOcadToolbox).map_err(object_error)?;
        let symdef = Arc::new(symdef);
        self.map.add_symdef(SymDefHandle::Text(Arc::clone(&symdef)))?;
        Ok(symdef)
    }

    fn measure_single_line_text(
        &mut self,
        font: &Arc<TextSymDef>,
        text: &str,
        rect: RectangleF,
        _horiz_alignment: TextAlignment,
    ) -> DescriptionResult<f32> {
        let base_location = self.single_line_location(font, rect);

        // The size of the text, not wrapped.
        let wrapped = font.break_unwrapped_lines(&[text.to_string()], TextSymDefHorizAlignment::Default);
        let block = TextBlock {
            text: &wrapped.lines,
            line_widths: &wrapped.line_widths,
            location: base_location,
            angle: 0.0,
            full_width: 0.0,
            horiz_alignment: TextSymDefHorizAlignment::Default,
            vert_alignment: TextSymDefVertAlignment::Default,
        };
        let (_, size) = font.calc_bounds(&block);

        Ok(transform_distance(size.width, &self.inverse_transform()?))
    }

    fn draw_single_line_text(
        &mut self,
        font: &Arc<TextSymDef>,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()> {
        let width = transform_distance(rect.width, &self.current_transform);
        let mut base_location = self.single_line_location(font, rect);
        match horiz_alignment {
            TextAlignment::Center => base_location.x += width / 2.0,
            TextAlignment::Right => base_location.x += width,
            TextAlignment::Left => {}
        }

        let symbol = Self::text_symbol(font, text, base_location, width);
        self.map.add_symbol(Box::new(symbol))?;
        Ok(())
    }

    fn wrapped_text_fits(
        &mut self,
        font: &Arc<TextSymDef>,
        text: &str,
        rect: RectangleF,
        _horiz_alignment: TextAlignment,
    ) -> DescriptionResult<bool> {
        let base_location = transform_point(PointF::new(rect.left(), rect.top()), &self.current_transform);

        // The symbol gives the height.
        let symbol =
            Self::text_symbol(font, text, base_location, transform_distance(rect.width, &self.current_transform));
        Ok(symbol.text_size().height <= transform_distance(rect.height, &self.current_transform))
    }

    fn draw_wrapped_text(
        &mut self,
        font: &Arc<TextSymDef>,
        text: &str,
        rect: RectangleF,
        horiz_alignment: TextAlignment,
    ) -> DescriptionResult<()> {
        // The top of the characters half the height of the text above the vertical middle of the rectangle.
        let x = rect.left();
        let y = (rect.top() + rect.bottom()) / 2.0; // the middle
        let width = transform_distance(rect.width, &self.current_transform);
        let mut base_location = transform_point(PointF::new(x, y), &self.current_transform);

        // The symbol gives its height, needed to place it, so it is created twice.
        let symbol = Self::text_symbol(font, text, base_location, width);
        base_location.y += symbol.text_size().height / 2.0;

        match horiz_alignment {
            TextAlignment::Center => base_location.x += width / 2.0,
            TextAlignment::Right => base_location.x += width,
            TextAlignment::Left => {}
        }

        let symbol = Self::text_symbol(font, text, base_location, width);
        self.map.add_symbol(Box::new(symbol))?;
        Ok(())
    }

    fn draw_symbol(&mut self, symbol: &Arc<Symbol>, rect: RectangleF) -> DescriptionResult<()> {
        // The dictionary holds the definition of each symbol.
        let key = SymDefDictKey::DescriptionSymbol(self.number, Arc::as_ptr(symbol) as usize);
        let symdef = match self.dict.get(&key) {
            Some(SymDefHandle::Point(symdef)) => Arc::clone(symdef),
            _ => {
                let symdef = symbol.create_symdef(
                    self.map,
                    &self.color,
                    transform_distance(rect.height, &self.current_transform),
                    self.icon_target_provider,
                )?;
                self.dict.insert(key, SymDefHandle::Point(Arc::clone(&symdef)));
                symdef
            }
        };

        let center = PointF::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        let location = transform_point(center, &self.current_transform);
        self.map.add_symbol(Box::new(PointSymbol::new(symdef, location, 0.0, None)))?;
        Ok(())
    }
}

/// A course object error (a toolbox icon that cannot be decoded) as a description error.
fn object_error(e: CourseObjError) -> DescriptionError {
    DescriptionError::InvalidOperation(e.0)
}

// ---------------------------------------------------------------------------------------------------------------
// The seams of batches 14 and 15
// ---------------------------------------------------------------------------------------------------------------

impl DescriptionRendererSeam for DescriptionRenderer {
    fn clone_box(&self) -> Box<dyn DescriptionRendererSeam> {
        Box::new(self.clone())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn measure(&self) -> SizeF {
        DescriptionRenderer::measure(self)
    }

    fn number_of_columns(&self) -> i32 {
        self.num_columns
    }

    fn set_number_of_columns(&mut self, value: i32) {
        self.num_columns = value;
    }

    fn cell_size(&self) -> f32 {
        self.cell_size
    }

    fn set_cell_size(&mut self, value: f32) {
        self.cell_size = value;
    }

    fn margin(&self) -> f32 {
        self.margin
    }

    fn set_margin(&mut self, value: f32) {
        self.margin = value;
    }

    fn column_width(&self) -> f32 {
        DescriptionRenderer::column_width(self)
    }

    fn column_gap(&self) -> f32 {
        DescriptionRenderer::column_gap(self)
    }

    fn column_length_in_cells(&self) -> f32 {
        DescriptionRenderer::column_length_in_cells(self) as f32
    }

    fn description_len(&self) -> usize {
        self.description.len()
    }

    /// `DescriptionCourseObj.Equals` without the rectangle: the kind, the number of columns, the H column and every
    /// line; a renderer of another type is different.
    fn same_description(&self, other: &dyn DescriptionRendererSeam) -> bool {
        let Some(other) = other.as_any().downcast_ref::<DescriptionRenderer>() else {
            return false;
        };
        self.description_kind == other.description_kind
            && self.num_columns == other.num_columns
            && self.column_h_score == other.column_h_score
            && self.description.len() == other.description.len()
            && self.description.iter().zip(other.description.iter()).all(|(a, b)| a == b)
    }

    fn render_to_map(
        &self,
        map: &mut Map,
        sym_color: &Arc<SymColor>,
        location: PointF,
        dict: &mut SymDefDict,
    ) -> Result<(), CourseObjError> {
        DescriptionRenderer::render_to_map(self, map, sym_color, location, dict)
            .map_err(|e| CourseObjError(e.to_string()))
    }
}

/// The description blocks of the course maps, from a symbol database (`CourseFormatter.GetCourseDescription` and
/// the `DescriptionRenderer` that `DescriptionCourseObj` creates): the [`CourseDescriptionSource`] of the course
/// formatter. It holds the `SymbolDB` argument of `FormatCourseToLayout` and the services of the renderers.
#[derive(Clone)]
pub struct SymbolDBDescriptionSource {
    /// The symbol database (`symbolDB`).
    symbol_db: Arc<SymbolDB>,
    /// Measures the texts of the renderers.
    text_metrics: Arc<dyn TextMetrics>,
    /// Draws the toolbox icons of the symbols put into maps.
    icon_target_provider: Option<Arc<dyn BitmapGraphicsTargetProvider>>,
}

impl fmt::Debug for SymbolDBDescriptionSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SymbolDBDescriptionSource")
            .field("standard", &self.symbol_db.standard())
            .field("icon_target_provider", &self.icon_target_provider.is_some())
            .finish_non_exhaustive()
    }
}

impl SymbolDBDescriptionSource {
    /// A source over a symbol database, with the text metrics of the renderers and the optional provider of the
    /// bitmap targets of the toolbox icons.
    pub fn new(
        symbol_db: Arc<SymbolDB>,
        text_metrics: Arc<dyn TextMetrics>,
        icon_target_provider: Option<Arc<dyn BitmapGraphicsTargetProvider>>,
    ) -> SymbolDBDescriptionSource {
        SymbolDBDescriptionSource { symbol_db, text_metrics, icon_target_provider }
    }

    /// The symbol database.
    pub fn symbol_db(&self) -> &Arc<SymbolDB> {
        &self.symbol_db
    }

    /// The renderer of the description of a course designator for the map, before its cell size, margin and
    /// columns are set (`GetCourseDescription` and the renderer of `new DescriptionCourseObj`).
    pub fn create_renderer(
        &self,
        event_db: &EventDB,
        course_designator: &CourseDesignator,
    ) -> DescriptionResult<DescriptionRenderer> {
        let description = get_course_description(event_db, &self.symbol_db, course_designator)?;
        let mut renderer = DescriptionRenderer::new(Arc::clone(&self.text_metrics));
        renderer.set_icon_target_provider(self.icon_target_provider.clone());
        renderer.set_description(description.lines);
        renderer.set_description_kind(description.kind);
        renderer.set_column_h_score(description.column_h_score);
        Ok(renderer)
    }
}

impl CourseDescriptionSource for SymbolDBDescriptionSource {
    fn description_renderer(
        &self,
        event_db: &EventDB,
        course_designator: &CourseDesignator,
    ) -> FormatResult<Box<dyn DescriptionRendererSeam>> {
        let renderer = self.create_renderer(event_db, course_designator).map_err(CourseFormatError::from)?;
        Ok(Box::new(renderer))
    }
}
