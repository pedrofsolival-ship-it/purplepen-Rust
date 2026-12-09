//! `CmykColor` and `ColorConverter` of `Graphics2D/CmykColor.cs`: a color given by cyan, magenta, yellow, black
//! and alpha, each between 0 and 1, and its conversion to RGB and HSV.
//!
//! The C# file defines `OCADRGBCMYK`, so the conversions use the OCAD algorithm (black is added to every
//! component, no scaling); the generic algorithm of the `#else` branches is not compiled and is not ported.

use crate::color::Color;

/// A color in CMYK with alpha. Two colors are equal when all five components are equal (`CmykColor.Equals`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CmykColor {
    /// Cyan, 0 to 1.
    pub cyan: f32,
    /// Magenta, 0 to 1.
    pub magenta: f32,
    /// Yellow, 0 to 1.
    pub yellow: f32,
    /// Black (key), 0 to 1.
    pub black: f32,
    /// Alpha, 0 (transparent) to 1 (opaque).
    pub alpha: f32,
}

/// `float.GetHashCode()` of .NET: the bits of the value, with zero (either sign) and NaN reduced to their
/// exponent bits so that equal values hash equally.
pub fn float_hash_code(value: f32) -> i32 {
    let mut bits = value.to_bits() as i32;
    if (bits.wrapping_sub(1) & 0x7FFF_FFFF) >= 0x7F80_0000 {
        bits &= 0x7F80_0000;
    }
    bits
}

impl CmykColor {
    /// An opaque color from its CMYK components (`CmykColor.FromCmyk`).
    pub const fn from_cmyk(cyan: f32, magenta: f32, yellow: f32, black: f32) -> CmykColor {
        CmykColor { cyan, magenta, yellow, black, alpha: 1.0 }
    }

    /// A color from its CMYK components and alpha (`CmykColor.FromCmyka`).
    pub const fn from_cmyka(cyan: f32, magenta: f32, yellow: f32, black: f32, alpha: f32) -> CmykColor {
        CmykColor { cyan, magenta, yellow, black, alpha }
    }

    /// An opaque color from RGB components between 0 and 1 (`CmykColor.FromRgb`).
    pub fn from_rgb(red: f32, green: f32, blue: f32) -> CmykColor {
        CmykColor::from_rgba(red, green, blue, 1.0)
    }

    /// A color from RGB components between 0 and 1 and alpha (`CmykColor.FromRgba`).
    pub fn from_rgba(red: f32, green: f32, blue: f32, alpha: f32) -> CmykColor {
        let (cyan, magenta, yellow, black) = rgb_to_cmyk(red, green, blue);
        CmykColor { cyan, magenta, yellow, black, alpha }
    }

    /// A color from a `System.Drawing.Color` (`CmykColor.FromColor`): each byte divided by 255.
    pub fn from_color(color: Color) -> CmykColor {
        CmykColor::from_rgba(
            f32::from(color.r) / 255.0,
            f32::from(color.g) / 255.0,
            f32::from(color.b) / 255.0,
            f32::from(color.a) / 255.0,
        )
    }

    /// The red, green and blue components between 0 and 1 (`ColorConverter.CmykToRgb`).
    pub fn to_rgb(&self) -> (f32, f32, f32) {
        cmyk_to_rgb(self.cyan, self.magenta, self.yellow, self.black)
    }

    /// The red component, 0 to 1 (`CmykColor.Red`).
    pub fn red(&self) -> f32 {
        self.to_rgb().0
    }

    /// The green component, 0 to 1 (`CmykColor.Green`).
    pub fn green(&self) -> f32 {
        self.to_rgb().1
    }

    /// The blue component, 0 to 1 (`CmykColor.Blue`).
    pub fn blue(&self) -> f32 {
        self.to_rgb().2
    }

    /// `CmykColor.GetHashCode()`: `17`, then for each component `hash * 31 + component.GetHashCode()`, in
    /// wrapping 32-bit arithmetic.
    pub fn get_hash_code(&self) -> i32 {
        let mut hash: i32 = 17;
        for c in [self.cyan, self.magenta, self.yellow, self.black, self.alpha] {
            hash = hash.wrapping_mul(31).wrapping_add(float_hash_code(c));
        }
        hash
    }
}

impl std::hash::Hash for CmykColor {
    /// Hashes the value of [`CmykColor::get_hash_code`], which agrees with the equality (zero and negative zero
    /// hash alike).
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_i32(self.get_hash_code());
    }
}

/// `Math.Round(double)` (to even) followed by the cast to `byte`, as in `ColorConverter.CmykaToColor`.
fn round_to_byte(value: f32) -> u8 {
    f64::from(value).round_ties_even() as u8
}

/// `ColorConverter.CmykaToColor`: the RGB bytes are the components times 255, rounded to even.
pub fn cmyka_to_color(cyan: f32, magenta: f32, yellow: f32, black: f32, alpha: f32) -> Color {
    let (red, green, blue) = cmyk_to_rgb(cyan, magenta, yellow, black);
    Color::from_argb(
        round_to_byte(alpha * 255.0),
        round_to_byte(red * 255.0),
        round_to_byte(green * 255.0),
        round_to_byte(blue * 255.0),
    )
}

/// `ColorConverter.CmykToColor`: an opaque color.
pub fn cmyk_to_color(cyan: f32, magenta: f32, yellow: f32, black: f32) -> Color {
    cmyka_to_color(cyan, magenta, yellow, black, 1.0)
}

/// `ColorConverter.ToColor(CmykColor)`.
pub fn to_color(cmyk_color: &CmykColor) -> Color {
    cmyka_to_color(cmyk_color.cyan, cmyk_color.magenta, cmyk_color.yellow, cmyk_color.black, cmyk_color.alpha)
}

/// `ColorConverter.CmykToRgb` (OCAD algorithm): `max(0, 1 - (c + k))` for each component.
pub fn cmyk_to_rgb(cyan: f32, magenta: f32, yellow: f32, black: f32) -> (f32, f32, f32) {
    (f32::max(0.0, 1.0 - (cyan + black)), f32::max(0.0, 1.0 - (magenta + black)), f32::max(0.0, 1.0 - (yellow + black)))
}

/// `ColorConverter.RgbToCmyk` (OCAD algorithm): black is the smallest complement and is subtracted from the
/// other three.
pub fn rgb_to_cmyk(red: f32, green: f32, blue: f32) -> (f32, f32, f32, f32) {
    let mut cyan = 1.0 - red;
    let mut magenta = 1.0 - green;
    let mut yellow = 1.0 - blue;
    let black = f32::min(cyan, f32::min(magenta, yellow));
    cyan -= black;
    magenta -= black;
    yellow -= black;
    (cyan, magenta, yellow, black)
}

/// `ColorConverter.CmykToHsv`: returns hue, saturation and value, each between 0 and 1.
pub fn cmyk_to_hsv(cyan: f32, magenta: f32, yellow: f32, black: f32) -> (f32, f32, f32) {
    let (red, green, blue) = cmyk_to_rgb(cyan, magenta, yellow, black);
    rgb_to_hsv(red, green, blue)
}

/// `ColorConverter.HsvToCmyk`: returns cyan, magenta, yellow and black.
pub fn hsv_to_cmyk(h: f32, s: f32, b: f32) -> (f32, f32, f32, f32) {
    let (red, green, blue) = hsv_to_rgb(h, s, b);
    rgb_to_cmyk(red, green, blue)
}

/// `ColorConverter.RgbToHsv`: returns hue, saturation and value, each between 0 and 1.
pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let min = f32::min(r, f32::min(g, b));
    let max = f32::max(r, f32::max(g, b));
    let v = max;
    let delta = max - min;
    if max == 0.0 {
        return (0.0, 0.0, v);
    }
    let s = delta / max;
    let mut h;
    if s == 0.0 {
        h = 0.0;
    } else {
        if r == max {
            h = (g - b) / delta;
        } else if g == max {
            h = 2.0 + (b - r) / delta;
        } else {
            h = 4.0 + (r - g) / delta;
        }
        h /= 6.0;
        if h < 0.0 {
            h += 1.0;
        }
    }
    (h, s, v)
}

/// `ColorConverter.HsvToRgb`: returns red, green and blue.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    if s == 0.0 {
        return (v, v, v);
    }
    let mut h = h;
    if h >= 1.0 {
        h -= 1.0;
    }
    h *= 6.0;
    let i = h.floor() as i32;
    let f = h - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// The `IColorConverter` interface of `IGraphicsTarget.cs`: converts a CMYK color to a `Color`.
pub trait ColorConverterTrait {
    /// Converts the color (`IColorConverter.ToColor`).
    fn to_color(&self, cmyk_color: &CmykColor) -> Color;
}

/// `DefaultColorConverter`: uses the default RGB and CMYK conversion of [`to_color`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultColorConverter;

impl ColorConverterTrait for DefaultColorConverter {
    /// Converts with [`to_color`].
    fn to_color(&self, cmyk_color: &CmykColor) -> Color {
        to_color(cmyk_color)
    }
}

impl crate::graphics_target::ColorConverter for DefaultColorConverter {
    /// Converts with [`to_color`] (`DefaultColorConverter.Instance` as an `IColorConverter` of a back end).
    fn to_color(&self, cmyk_color: CmykColor) -> Color {
        to_color(&cmyk_color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equality compares all five components; RGB conversion of the course purple (OCAD algorithm).
    #[test]
    fn equality_and_conversion() {
        assert_eq!(CmykColor::from_cmyk(0.35, 0.85, 0.0, 0.0), CmykColor::from_cmyka(0.35, 0.85, 0.0, 0.0, 1.0));
        assert_ne!(CmykColor::from_cmyk(0.35, 0.85, 0.0, 0.0), CmykColor::from_cmyka(0.35, 0.85, 0.0, 0.0, 0.5));
        assert_eq!(CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0).to_rgb(), (0.0, 0.0, 0.0));
        let c = CmykColor::from_rgb(1.0, 1.0, 1.0);
        assert_eq!((c.cyan, c.magenta, c.yellow, c.black), (0.0, 0.0, 0.0, 0.0));
        let c = CmykColor::from_cmyk(0.35, 0.85, 0.0, 0.0);
        assert_eq!(c.red(), 1.0 - 0.35);
    }

    /// The OCAD algorithm adds black to each component, unlike the generic one.
    #[test]
    fn ocad_algorithm() {
        assert_eq!(cmyk_to_rgb(0.25, 0.0, 0.0, 0.5), (0.25, 0.5, 0.5));
        assert_eq!(rgb_to_cmyk(0.5, 0.5, 0.5), (0.0, 0.0, 0.0, 0.5));
        assert_eq!(rgb_to_cmyk(0.5, 1.0, 1.0), (0.5, 0.0, 0.0, 0.0));
        // Over-saturated values clamp at zero.
        assert_eq!(cmyk_to_rgb(0.8, 0.0, 0.0, 0.5).0, 0.0);
    }

    /// Conversion to bytes rounds to even; from_color divides by 255.
    #[test]
    fn colors_bytes() {
        assert_eq!(cmyka_to_color(0.0, 0.0, 0.0, 0.0, 1.0), Color::from_argb(255, 255, 255, 255));
        assert_eq!(cmyk_to_color(0.5, 0.0, 0.0, 0.0), Color::from_argb(255, 128, 255, 255));
        let c = CmykColor::from_color(Color::from_argb(255, 255, 0, 51));
        assert_eq!(to_color(&c), Color::from_argb(255, 255, 0, 51));
        assert_eq!(DefaultColorConverter.to_color(&c), Color::from_argb(255, 255, 0, 51));
    }

    /// Hash codes agree for equal colors, also for zero and negative zero.
    #[test]
    fn hash_code() {
        let a = CmykColor::from_cmyk(0.0, 0.5, 1.0, 0.25);
        let b = CmykColor::from_cmyk(-0.0, 0.5, 1.0, 0.25);
        assert_eq!(a, b);
        assert_eq!(a.get_hash_code(), b.get_hash_code());
        assert_eq!(float_hash_code(1.0), 0x3F80_0000);
    }

    /// HSV conversions of known colors.
    #[test]
    fn hsv() {
        assert_eq!(rgb_to_hsv(1.0, 0.0, 0.0), (0.0, 1.0, 1.0));
        assert_eq!(hsv_to_rgb(1.0 / 3.0, 1.0, 1.0).1, 1.0);
        assert_eq!(rgb_to_hsv(0.0, 0.0, 0.0), (0.0, 0.0, 0.0));
        assert_eq!(hsv_to_cmyk(0.0, 0.0, 1.0), (0.0, 0.0, 0.0, 0.0));
        let (h, s, v) = cmyk_to_hsv(1.0, 0.0, 1.0, 0.0);
        assert!((h - 1.0 / 3.0).abs() < 1e-6 && s == 1.0 && v == 1.0);
    }
}
