//! `ToolboxIcon` of `MapModel/ToolboxIcon.cs`: the 24 by 24 icon of a symbol in the toolbox, which every symbol
//! definition has (ported with the definitions in batch 4a).

use pp_graphics::color::Color;
use pp_graphics::errors::InvalidOperationException;

/// The icon of a symbol in the toolbox: 24 by 24 ARGB pixels (`ToolboxIcon`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolboxIcon {
    /// Whether the icon can no longer change (`frozen`).
    frozen: bool,
    /// The pixels, row by row, as `Color.ToArgb` values (`pixels`).
    pixels: Vec<i32>,
}

impl Default for ToolboxIcon {
    /// A transparent icon (the same as [`ToolboxIcon::new`]).
    fn default() -> ToolboxIcon {
        ToolboxIcon::new()
    }
}

impl ToolboxIcon {
    /// The width in pixels (`WIDTH`).
    pub const WIDTH: usize = 24;
    /// The height in pixels (`HEIGHT`).
    pub const HEIGHT: usize = 24;

    /// A transparent icon (`ToolboxIcon()`): every pixel is `Color.Transparent` (white with alpha 0).
    pub fn new() -> ToolboxIcon {
        let transparent = ToolboxIcon::bits_from_color(Color::from_argb(0, 255, 255, 255));
        ToolboxIcon { frozen: false, pixels: vec![transparent; ToolboxIcon::WIDTH * ToolboxIcon::HEIGHT] }
    }

    /// Prevents further changes (`Freeze`).
    pub fn freeze(&mut self) {
        self.frozen = true;
    }

    /// Sets a pixel (`SetPixel`); an error once frozen. Panics on a pixel outside the icon, as the C# array
    /// access throws.
    pub fn set_pixel(&mut self, column: usize, row: usize, color: Color) -> Result<(), InvalidOperationException> {
        if self.frozen {
            return Err(InvalidOperationException::new("ToolboxBitmap is frozen"));
        }
        self.pixels[row * ToolboxIcon::WIDTH + column] = ToolboxIcon::bits_from_color(color);
        Ok(())
    }

    /// The color of a pixel (`GetPixel`).
    pub fn get_pixel(&self, column: usize, row: usize) -> Color {
        ToolboxIcon::color_from_bits(self.pixels[row * ToolboxIcon::WIDTH + column])
    }

    /// The ARGB value of a color (`BitsFromColor`, `Color.ToArgb`).
    pub fn bits_from_color(color: Color) -> i32 {
        i32::from_be_bytes([color.a, color.r, color.g, color.b])
    }

    /// The color of an ARGB value (`ColorFromBits`, `Color.FromArgb(int)`).
    pub fn color_from_bits(bits: i32) -> Color {
        let [a, r, g, b] = bits.to_be_bytes();
        Color::from_argb(a, r, g, b)
    }

    /// A copy of the pixels with the width and height (`GetAllBits`).
    pub fn get_all_bits(&self) -> (Vec<i32>, usize, usize) {
        (self.pixels.clone(), ToolboxIcon::WIDTH, ToolboxIcon::HEIGHT)
    }
}
