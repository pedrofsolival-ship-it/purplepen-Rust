// Copyright (c) 2006-2008, Peter Golde
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
// 1. Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright
// notice, this list of conditions and the following disclaimer in the
// documentation and/or other materials provided with the distribution.
//
// 3. Neither the name of Peter Golde, nor "Purple Pen", nor the names
// of its contributors may be used to endorse or promote products
// derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND
// CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES,
// INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR
// CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
// BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
// WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
// NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE
// USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY
// OF SUCH DAMAGE.

//! `Highlights.cs` (phase 5, batch 5.2a): the highlights overlaid on the map to show the selection
//! ([`MapViewerHighlight`]), the rectangle highlight of the print area ([`RectangleHighlight`]) and the content of
//! a tooltip of the map viewer ([`ToolTipDescription`]).
//!
//! `IInvertingHighlight` (a highlight that the viewer draws with the difference blending mode) is the method
//! [`MapViewerHighlight::is_inverting`]. The course objects are highlights, as in C#.

use crate::color::{CmykColor, Color};
use crate::course_obj::CourseObj;
use crate::geometry::{PointF, RectangleF};
use crate::matrix::Matrix;
use pp_graphics::geometry::round_rectangle;
use pp_graphics::graphics_target::{GraphicsKey, GraphicsResult, GraphicsTarget};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;

/// An object overlaid on the current map that shows the current selection (`IMapViewerHighlight`). It draws in
/// pixel coordinates with a world-to-pixel transform that it must not apply to the target.
pub trait MapViewerHighlight: Send + Sync {
    /// The bounding rectangle, in world coordinates (`GetHighlightBounds`).
    fn get_highlight_bounds(&self) -> RectangleF;

    /// The extra border, in pixels, around the bounds; `layout_scale` is the ratio between physical and logical
    /// pixels (`GetBorderPixels`).
    fn get_border_pixels(&self, layout_scale: f64) -> i32;

    /// Draws onto the (pixel coordinates) target with the world-to-pixel transform; `layout_scale` scales the user
    /// interface elements such as handles (`DrawHighlight`).
    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()>;

    /// The viewer draws this highlight with the difference blending mode, so that a drawn color C shows as
    /// |map - C| (`IInvertingHighlight`).
    fn is_inverting(&self) -> bool {
        false
    }

    /// The course object, if this highlight is one (the casts `(CourseObj[]) GetHighlights(pane)` of the C# tests).
    fn as_course_obj(&self) -> Option<&CourseObj> {
        None
    }
}

impl MapViewerHighlight for CourseObj {
    fn get_highlight_bounds(&self) -> RectangleF {
        CourseObj::get_highlight_bounds(self)
    }

    fn get_border_pixels(&self, layout_scale: f64) -> i32 {
        CourseObj::get_border_pixels(self, layout_scale)
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        layout_scale: f64,
    ) -> GraphicsResult<()> {
        CourseObj::draw_highlight(self, g, xform_world_to_pixel, layout_scale)
    }

    fn as_course_obj(&self) -> Option<&CourseObj> {
        Some(self)
    }
}

/// The width of the pen of a rectangle highlight (`penWidth`).
const PEN_WIDTH: f32 = 3.0;

/// A rectangle highlight: a translucent dark blue fill with a red border (`RectangleHighlight`).
#[derive(Debug, Clone)]
pub struct RectangleHighlight {
    /// The rectangle, in world coordinates (`rect`).
    rect: RectangleF,
    /// The red pen (`redPenKey`).
    red_pen_key: GraphicsKey,
    /// The translucent blue brush (`blueBrushKey`).
    blue_brush_key: GraphicsKey,
}

impl RectangleHighlight {
    /// A highlight of a world rectangle.
    pub fn new(rect: RectangleF) -> RectangleHighlight {
        RectangleHighlight { rect, red_pen_key: GraphicsKey::new(), blue_brush_key: GraphicsKey::new() }
    }

    /// The rectangle in pixels: the bottom left and top right corners transformed.
    fn pixel_rect(&self, xform_world_to_pixel: &Matrix) -> RectangleF {
        let mut pts =
            [PointF::new(self.rect.left(), self.rect.bottom()), PointF::new(self.rect.right(), self.rect.top())];
        xform_world_to_pixel.transform_points(&mut pts);
        RectangleF::from_ltrb(pts[0].x, pts[0].y, pts[1].x, pts[1].y)
    }

    /// Erases the highlight by filling its pixels, with the pen width, with a brush (`EraseHighlight`).
    pub fn erase_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        erase_brush_key: GraphicsKey,
    ) -> GraphicsResult<()> {
        let mut rect_pixel = self.pixel_rect(xform_world_to_pixel);
        rect_pixel.inflate(PEN_WIDTH / 2.0, PEN_WIDTH / 2.0);
        let r = round_rectangle(rect_pixel);
        g.fill_rectangle(erase_brush_key, RectangleF::new(r.x as f32, r.y as f32, r.width as f32, r.height as f32))
    }
}

impl MapViewerHighlight for RectangleHighlight {
    fn get_highlight_bounds(&self) -> RectangleF {
        self.rect
    }

    fn get_border_pixels(&self, _layout_scale: f64) -> i32 {
        (PEN_WIDTH / 2.0).ceil() as i32
    }

    fn draw_highlight(
        &self,
        g: &mut dyn GraphicsTarget,
        xform_world_to_pixel: &Matrix,
        _layout_scale: f64,
    ) -> GraphicsResult<()> {
        if !g.has_pen(self.red_pen_key)? {
            g.create_pen(
                self.red_pen_key,
                CmykColor::from_color(Color::from_rgb(255, 0, 0)),
                PEN_WIDTH,
                LineCapMode::Flat,
                LineJoinMode::Miter,
                0.0,
            )?;
        }
        if !g.has_brush(self.blue_brush_key)? {
            // Color.FromArgb(64, Color.DarkBlue).
            g.create_solid_brush(self.blue_brush_key, CmykColor::from_color(Color::from_argb(64, 0, 0, 139)))?;
        }
        let rect_pixel = self.pixel_rect(xform_world_to_pixel);
        g.fill_rectangle(self.blue_brush_key, rect_pixel)?;
        g.draw_rectangle(self.red_pen_key, rect_pixel)
    }
}

/// The content of a tooltip shown in the map viewer: a bold header and a body (`ToolTipDescription`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolTipDescription {
    /// The header (`header`).
    pub header: String,
    /// The body (`body`).
    pub body: String,
}
