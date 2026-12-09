//! `System.Drawing.Color`, reduced to what the graphics base needs: an ARGB color with byte components.

/// A color with alpha, red, green and blue bytes (`System.Drawing.Color`). Equality compares the four bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Color {
    /// The alpha component, 255 is opaque (`A`).
    pub a: u8,
    /// The red component (`R`).
    pub r: u8,
    /// The green component (`G`).
    pub g: u8,
    /// The blue component (`B`).
    pub b: u8,
}

impl Color {
    /// A color from alpha, red, green and blue (`Color.FromArgb(a, r, g, b)`).
    pub const fn from_argb(a: u8, r: u8, g: u8, b: u8) -> Color {
        Color { a, r, g, b }
    }

    /// An opaque color from red, green and blue (`Color.FromArgb(r, g, b)`).
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Color {
        Color { a: 255, r, g, b }
    }
}
