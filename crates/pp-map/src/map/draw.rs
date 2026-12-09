//! Drawing and hit testing of the map (`Map.Draw`, `DrawHighlightedSymbols`, `SymbolsWithinRect`, `HitTest`),
//! over the [`GraphicsTarget`] trait.
//!
//! The cancellation of a drawing is a [`ThrowOnCancel`] function that returns [`GraphicsError::Canceled`] (the
//! `Action throwOnCancel` of C#, which throws `OperationCanceledException`) and, for the highlights, a
//! [`CancellationToken`].

use super::{CancellationToken, Map, SymbolHit, ThrowOnCancel};
use crate::render_options::{HighlightOptions, MapHitTestOptions, RenderOptions, RenderTemplateOption};
use crate::sym_def::{SymDefHandle, SymDefId};
use crate::symbol::{Symbol, SymbolHitOrder};
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::{PointF, RectangleF};
use pp_graphics::graphics_target::{BlendMode, GraphicsError, GraphicsResult, GraphicsTarget};
use pp_graphics::graphics_util::{LineStyle, create_solid_pen};
use pp_graphics::sym_color::SymColor;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

impl Map {
    /// Draws the map in a rectangle of map coordinates (`Draw`).
    pub fn draw(
        &self,
        g: &mut dyn GraphicsTarget,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
    ) -> GraphicsResult<()> {
        self.draw_at(g, rect, render_opts, throw_on_cancel, 0)
    }

    /// Draws the map with the depth of template recursion (`Draw(..., templateRecursionCount)`, `internal` in
    /// C#).
    pub(crate) fn draw_at(
        &self,
        g: &mut dyn GraphicsTarget,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
        template_recursion_count: i32,
    ) -> GraphicsResult<()> {
        // Work on a copy that records the zone being drawn (the caller's options are not changed).
        let mut render_opts = *render_opts;
        render_opts.draw_rect = rect;

        // Are we drawing colors starting at the bottom?
        let mut currently_drawing = render_opts.color_begin_draw_exclusive.is_none();
        let templates_wanted = matches!(
            render_opts.render_templates,
            RenderTemplateOption::MapAndTemplates | RenderTemplateOption::TemplatesOnly
        );
        let map_wanted = matches!(
            render_opts.render_templates,
            RenderTemplateOption::MapAndTemplates | RenderTemplateOption::MapOnly
        );

        // Templates below the map (usual OCAD case).
        if currently_drawing && templates_wanted && self.any_visible_templates() {
            self.draw_templates(g, rect, &render_opts, throw_on_cancel, false, template_recursion_count)?;
        }

        if map_wanted {
            if render_opts.show_symbol_bounds && !g.has_pen(self.bounds_pen_key)? {
                create_solid_pen(
                    g,
                    self.bounds_pen_key,
                    CmykColor::from_rgba(1.0, 0.0, 0.0, 0.392157),
                    0.01,
                    LineStyle::Mitered,
                )?;
            }

            // The symbols of each definition, in map order.
            let by_definition = self.symbols_by_definition();

            // Draw the image layer.
            if currently_drawing {
                self.draw_color(g, &self.image_color, rect, &render_opts, throw_on_cancel, &by_definition)?;
                cancel_check(throw_on_cancel)?;
            }

            // Draw each color separately, to get correct layering.
            for cur_color in self.core.color_list() {
                if currently_drawing {
                    self.draw_color(g, &cur_color, rect, &render_opts, throw_on_cancel, &by_definition)?;
                    cancel_check(throw_on_cancel)?;
                }

                // Update the currently drawing flag.
                let ocad_id = Some(i32::from(cur_color.ocad_id()));
                if !currently_drawing && render_opts.color_begin_draw_exclusive == ocad_id {
                    currently_drawing = true;
                }
                if currently_drawing && render_opts.color_end_draw_inclusive == ocad_id {
                    currently_drawing = false;
                }
            }

            if currently_drawing && !self.layout_hidden {
                // Draw the layout layer.
                self.draw_color(g, &self.layout_color, rect, &render_opts, throw_on_cancel, &by_definition)?;
                cancel_check(throw_on_cancel)?;
            }
        }

        // Templates above the map (OOM case).
        if currently_drawing && templates_wanted && self.any_visible_templates() {
            self.draw_templates(g, rect, &render_opts, throw_on_cancel, true, template_recursion_count)?;
        }
        Ok(())
    }

    /// The symbols of the map grouped by definition, each group in map order (`SymDef.symbols`).
    fn symbols_by_definition(&self) -> HashMap<SymDefId, Vec<&dyn Symbol>> {
        let mut groups: HashMap<SymDefId, Vec<&dyn Symbol>> = HashMap::new();
        for sym in &self.symbols {
            groups.entry(sym.definition().sym_def().id()).or_default().push(sym.as_ref());
        }
        groups
    }

    /// Draws one color layer; if the color is the image color or the layout color, the image layer or the layout
    /// layer (`DrawColor`).
    fn draw_color(
        &self,
        g: &mut dyn GraphicsTarget,
        cur_color: &Arc<SymColor>,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
        by_definition: &HashMap<SymDefId, Vec<&dyn Symbol>>,
    ) -> GraphicsResult<()> {
        let mut symbols_drawn = 0;
        let mut any_symbols_drawn = false;
        let mut must_pop_blending = false;

        for symdef in &self.symdefs {
            if !(self.is_symdef_visible(symdef) && symdef.sym_def().has_color(cur_color)) {
                continue;
            }
            let Some(symbols) = by_definition.get(&symdef.sym_def().id()) else {
                continue;
            };
            let mut symbols_for_this_def: Vec<&dyn Symbol> = symbols.clone();
            if symdef.sym_def().sort_symbols_for_drawing() {
                symbols_for_this_def.sort_by_key(|s| s.sort_order());
            }

            for cur_sym in symbols_for_this_def {
                if !cur_sym.is_visible() {
                    continue;
                }
                // Only draw the symbol if it may intersect. Check the bounding box first as it is a faster
                // exclusion than `may_intersect_rect`.
                let bounds = cur_sym.bounding_box();
                if bounds.intersects_with(rect) && cur_sym.may_intersect_rect(rect) {
                    if render_opts.blend_overprinted_colors && cur_color.overprint() && !any_symbols_drawn {
                        // We need to blend this color.
                        g.push_blending(BlendMode::Darken)?;
                        must_pop_blending = true;
                    }

                    let drawn = cur_sym.draw(g, cur_color, render_opts);
                    if drawn.is_err() && must_pop_blending {
                        // The `try` of C# callers pops blending through the disposal of the target; here the
                        // blending is restored before the error is reported.
                        let _ = g.pop_blending();
                    }
                    drawn?;
                    symbols_drawn += 1;
                    any_symbols_drawn = true;

                    if render_opts.show_symbol_bounds {
                        g.draw_rectangle(self.bounds_pen_key, bounds)?;
                    }

                    if throw_on_cancel.is_some() && symbols_drawn % 4 == 0 {
                        cancel_check(throw_on_cancel)?;
                    }
                }
            }
        }

        if must_pop_blending {
            g.pop_blending()?;
        }
        Ok(())
    }

    /// Draws all the templates, either the ones above the map or the ones below it (`DrawTemplates`).
    fn draw_templates(
        &self,
        g: &mut dyn GraphicsTarget,
        rect: RectangleF,
        render_opts: &RenderOptions,
        throw_on_cancel: ThrowOnCancel<'_>,
        above_map: bool,
        template_recursion_count: i32,
    ) -> GraphicsResult<()> {
        let Some(loaded) = self.load_templates() else {
            return Ok(());
        };

        // Don't draw partial colors, draw all colors. Otherwise use all the same render options.
        let mut render_opts_new = *render_opts;
        render_opts_new.color_begin_draw_exclusive = None;
        render_opts_new.color_end_draw_inclusive = None;

        // Draw from bottom to top.
        for template in loaded.iter().rev() {
            if let Some(template) = template
                && template.draw_above_map() == above_map
            {
                template.draw(g, rect, &render_opts_new, throw_on_cancel, template_recursion_count)?;
            }
            cancel_check(throw_on_cancel)?;
        }
        Ok(())
    }

    /// Draws the highlight of some symbols of the map that may intersect a rectangle
    /// (`DrawHighlightedSymbols`). A symbol that is not in this map, or is hidden, is skipped.
    pub fn draw_highlighted_symbols<'s>(
        &self,
        g: &mut dyn GraphicsTarget,
        symbols: impl IntoIterator<Item = &'s dyn Symbol>,
        rect: RectangleF,
        options: &HighlightOptions,
        cancel_token: Option<&CancellationToken>,
    ) -> GraphicsResult<()> {
        token_check(cancel_token)?;

        for sym in symbols {
            if sym.containing_map().is_some_and(|m| m.map_id() == self.id())
                && self.is_symdef_visible(&sym.definition())
                && sym.is_visible()
            {
                // Only draw the symbol if it may intersect. Check the bounding box first as it is a faster
                // exclusion than `may_intersect_rect`.
                let bounds = sym.bounding_box();
                if bounds.intersects_with(rect) && sym.may_intersect_rect(rect) {
                    sym.draw_highlight(g, options)?;
                    token_check(cancel_token)?;
                }
            }
        }
        Ok(())
    }

    /// All the symbols that are entirely within a rectangle; holes are not included (`SymbolsWithinRect`).
    pub fn symbols_within_rect(&self, rect: RectangleF) -> Vec<&dyn Symbol> {
        self.symbols
            .iter()
            .filter(|s| {
                self.is_symdef_visible(&s.definition()) && s.is_visible() && rect.contains_rect(s.bounding_box())
            })
            .map(|s| s.as_ref())
            .collect()
    }

    /// All the symbols that are hit within a distance of a point, best hit first; `None` when there is none
    /// (`HitTest`).
    pub fn hit_test(&self, point: PointF, distance: f32, options: &MapHitTestOptions) -> Option<Vec<SymbolHit<'_>>> {
        let test_box = RectangleF::new(point.x - distance, point.y - distance, distance * 2.0, distance * 2.0);
        let mut list: Vec<SymbolHit<'_>> = Vec::new();

        for cur_sym in &self.symbols {
            let cur_sym: &dyn Symbol = cur_sym.as_ref();
            if self.is_symdef_visible(&cur_sym.definition())
                && cur_sym.is_visible()
                && cur_sym.bounding_box().intersects_with(test_box)
                && cur_sym.may_intersect_rect(test_box)
            {
                let result = cur_sym.hit_test(point, distance, options);
                if result.hit {
                    let symbol: &dyn Symbol = match usize::try_from(result.hole_index) {
                        Ok(hole_index) => match cur_sym.as_area_like().and_then(|a| a.get_hole(hole_index)) {
                            Some(hole) => hole,
                            None => continue,
                        },
                        Err(_) => cur_sym,
                    };
                    let layer = self.symbol_layer(cur_sym);
                    if layer >= 0 {
                        list.push(SymbolHit { symbol, distance: result.actual_distance, layer });
                    }
                }
            }
        }

        if list.is_empty() {
            None
        } else {
            list.sort_by(|hit1, hit2| compare_symbol_hits(hit1, hit2, distance));
            Some(list)
        }
    }

    /// The layer that a symbol is in: 0 is the layout layer, 1 through N are the color layers (top to bottom), and
    /// N + 1 is the image layer; -1 for no layer (`SymbolLayer`).
    fn symbol_layer(&self, sym: &dyn Symbol) -> i32 {
        let def: SymDefHandle = sym.definition();
        let mut layer = 0;

        if def.sym_def().has_color(&self.layout_color) {
            return layer;
        }

        layer += 1;
        for color in self.core.color_list().iter().rev() {
            if def.sym_def().has_color(color) {
                return layer;
            }
            layer += 1;
        }

        if def.sym_def().has_color(&self.image_color) {
            return layer;
        }

        -1
    }
}

/// Runs the cancellation function, if there is one.
fn cancel_check(throw_on_cancel: ThrowOnCancel<'_>) -> GraphicsResult<()> {
    match throw_on_cancel {
        Some(check) => check(),
        None => Ok(()),
    }
}

/// `ThrowIfCancellationRequested` of a token, if there is one.
fn token_check(token: Option<&CancellationToken>) -> GraphicsResult<()> {
    match token {
        Some(t) if t.is_cancellation_requested() => Err(GraphicsError::Canceled),
        Some(_) => Ok(()),
        None => Ok(()),
    }
}

/// The order of two hits: by type of symbol and distance, then by layer (`CompareSymbolHits`). The adjusted
/// distance takes into account that some symbols (area, text) are easier to tap on than others (line and point);
/// otherwise it would be hard to tap on a point that is on top of an area.
fn compare_symbol_hits(sh1: &SymbolHit<'_>, sh2: &SymbolHit<'_>, distance: f32) -> Ordering {
    let bonus = |order: SymbolHitOrder| (order as i32) as f32 / 100.0;
    let adjusted_distance1 = sh1.distance - bonus(sh1.hit_order()) * distance;
    let adjusted_distance2 = sh2.distance - bonus(sh2.hit_order()) * distance;

    if adjusted_distance1 < adjusted_distance2 {
        return Ordering::Less;
    } else if adjusted_distance1 > adjusted_distance2 {
        return Ordering::Greater;
    }
    sh1.layer.cmp(&sh2.layer)
}
