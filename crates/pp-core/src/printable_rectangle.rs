//! `IPrintableRectangle.cs` (phase 4, batch 4.1): a grid of boxes that the rectangle positioner of
//! [`crate::core_rectangle_printing`] places and draws on pages ([`PrintableRectangle`]), implemented, as in C#, by
//! the description renderer and the punch card renderer.
//!
//! Deviations from the C# code: the trait is `Send + Sync` (decision D13: the types of `pp-core` can be sent to
//! and shared between threads); `Boxes` can fail for the punch card renderer (a missing control), so
//! [`PrintableRectangle::boxes`] returns a [`PrintResult`]; drawing errors are returned.

use crate::description_renderer::DescriptionRenderer;
use crate::geometry::Size;
use crate::printing_abstractions::{PrintResult, print_err};
use crate::punches_renderer::PunchesRenderer;
use pp_graphics::graphics_target::GraphicsTarget;

/// A rectangle of boxes that can be laid out and drawn in pieces of whole lines (`IPrintableRectangle`).
pub trait PrintableRectangle: Send + Sync {
    /// The number of boxes across and down (`Boxes`).
    fn boxes(&self) -> PrintResult<Size>;

    /// Draws `count_lines` lines from `start_line` on, with the upper left at (x, y) (`Draw`).
    fn draw(
        &self,
        gr_target: &mut dyn GraphicsTarget,
        x: f32,
        y: f32,
        start_line: i32,
        count_lines: i32,
    ) -> PrintResult<()>;
}

impl PrintableRectangle for DescriptionRenderer {
    /// [`DescriptionRenderer::boxes`].
    fn boxes(&self) -> PrintResult<Size> {
        Ok(DescriptionRenderer::boxes(self))
    }

    /// [`DescriptionRenderer::draw`].
    fn draw(
        &self,
        gr_target: &mut dyn GraphicsTarget,
        x: f32,
        y: f32,
        start_line: i32,
        count_lines: i32,
    ) -> PrintResult<()> {
        DescriptionRenderer::draw(self, gr_target, x, y, start_line, count_lines).map_err(print_err)
    }
}

impl PrintableRectangle for PunchesRenderer<'_> {
    /// [`PunchesRenderer::boxes`].
    fn boxes(&self) -> PrintResult<Size> {
        Ok(PunchesRenderer::boxes(self)?)
    }

    /// [`PunchesRenderer::draw`].
    fn draw(
        &self,
        gr_target: &mut dyn GraphicsTarget,
        x: f32,
        y: f32,
        start_line: i32,
        count_lines: i32,
    ) -> PrintResult<()> {
        Ok(PunchesRenderer::draw(self, gr_target, x, y, start_line, count_lines)?)
    }
}
