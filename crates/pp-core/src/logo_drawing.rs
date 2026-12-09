//! `LogoDrawing.cs`: draws the Purple Pen logo, the background image with the title and subtitle in shadowed
//! text. The text metrics and the bitmap loader (the C# `Services`) are passed by the caller.

use crate::color::{CmykColor, Color};
use crate::geometry::{PointF, RectangleF};
use crate::image_resources::ImageResource;
use crate::misc_text::{APP_SUBTITLE, APP_TITLE};
use pp_graphics::extension_methods::RectangleFExtension;
use pp_graphics::graphics_target::{
    BitmapScaling, GraphicsBitmapLoader, GraphicsKey, GraphicsResult, GraphicsTarget, TextEffects, TextMetrics,
};

/// `System.Drawing.Color.Purple`.
const PURPLE: Color = Color::from_rgb(128, 0, 128);
/// `System.Drawing.Color.Black`.
const BLACK: Color = Color::from_rgb(0, 0, 0);
/// `System.Drawing.Color.Gray`.
const GRAY: Color = Color::from_rgb(128, 128, 128);

/// Draws the logo in a rectangle: the background image, then the title and subtitle (`DrawPurplePenLogo`).
///
/// The C# pushes an anti-aliasing state for each text and never pops it; here the pushes are popped at the end,
/// so the target is left as it was found (the C# targets are thrown away after drawing the logo).
pub fn draw_purple_pen_logo(
    g: &mut dyn GraphicsTarget,
    rect: RectangleF,
    text_metrics: &dyn TextMetrics,
    bitmap_loader: &dyn GraphicsBitmapLoader,
) -> GraphicsResult<()> {
    let logo_image = ImageResource::LogoImage.load(bitmap_loader)?;
    g.draw_bitmap(logo_image.as_ref(), rect, BitmapScaling::HighQuality)?;

    draw_fancy_text(
        APP_TITLE(),
        PURPLE,
        g,
        text_metrics,
        RectangleF::new(rect.width * 0.05, 0.0, rect.width * 0.9, rect.height * 0.7),
    )?;
    draw_fancy_text(
        APP_SUBTITLE(),
        BLACK,
        g,
        text_metrics,
        RectangleF::new(0.0, rect.height * 0.65, rect.width, rect.height * 0.30),
    )?;
    g.pop_anti_aliasing()?;
    g.pop_anti_aliasing()
}

/// Draws text centered in a rectangle, as large as fits in 95 % of it, in bold italic TeX Gyre Pagella with a gray
/// shadow (`DrawFancyText`).
fn draw_fancy_text(
    text: &str,
    color: Color,
    g: &mut dyn GraphicsTarget,
    text_metrics: &dyn TextMetrics,
    rect: RectangleF,
) -> GraphicsResult<()> {
    const FONT_NAME: &str = "TeX Gyre Pagella";
    let text_effects = TextEffects::BOLD | TextEffects::ITALIC;
    const INITIAL_FONT_SIZE: f32 = 24.0;

    let text_face_metrics = text_metrics.get_text_face_metrics(FONT_NAME, INITIAL_FONT_SIZE, text_effects)?;
    let text_size = text_face_metrics.get_text_size(text);
    let scale = f32::max(text_size.width / (rect.width * 0.95), text_size.height / (rect.height * 0.95));

    let font_key = GraphicsKey::new();
    let font_size = INITIAL_FONT_SIZE / scale;
    g.create_font(font_key, FONT_NAME, font_size, text_effects)?;
    g.push_anti_aliasing(true)?;

    let offset = font_size / 30.0;

    let text_face_metrics = text_metrics.get_text_face_metrics(FONT_NAME, font_size, text_effects)?;
    let text_size = text_face_metrics.get_text_size(text);

    let center = rect.center();
    let text_location = PointF::new(center.x - text_size.width / 2.0, center.y - text_size.height / 2.0);
    let offset_text_location = PointF::new(text_location.x + offset, text_location.y + offset);

    let (brush_gray, brush_color) = (GraphicsKey::new(), GraphicsKey::new());
    g.create_solid_brush(brush_gray, CmykColor::from_color(GRAY))?;
    g.create_solid_brush(brush_color, CmykColor::from_color(color))?;

    g.draw_text(text, font_key, brush_gray, offset_text_location)?;
    g.draw_text(text, font_key, brush_color, text_location)
}
