//! `SWOPColorConverter.cs`: the CMYK color model of the map display (`SwopColorConverter`), which converts CMYK
//! to RGB with the SWOP profile through a lookup table (`LookupTableColorConverter`, `ColorLookupTableFormat`).
//!
//! The table is the resource `swopsamples.dat` of `PurplePenCore`, copied to `data/` and embedded with
//! `include_bytes!` (as the C# embeds it as a manifest resource). It is read once, on first use.

use crate::color::{CmykColor, Color};
use pp_graphics::graphics_target::ColorConverter;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock, RwLock};

/// The lookup table of the SWOP profile (`PurplePen.Resources.swopsamples.dat`).
static SWOP_SAMPLES: &[u8] = include_bytes!("../data/swopsamples.dat");

/// The error of reading a lookup table (the `InvalidDataException`, `EndOfStreamException` and
/// `ArgumentOutOfRangeException` of `LookupTableColorConverter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupTableError(pub String);

impl fmt::Display for LookupTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LookupTableError {}

/// Constants and validation of the table format (`ColorLookupTableFormat`).
pub mod color_lookup_table_format {
    use super::LookupTableError;

    /// The first bytes of a table (`Magic`, "CMYKRGB").
    pub const MAGIC: &[u8] = b"CMYKRGB";
    /// The format version (`Version`).
    pub const VERSION: i32 = 2;

    /// The number of entries of a table with a number of samples per axis (`GetEntryCount`); an error on
    /// overflow.
    pub fn get_entry_count(num_samples: i32) -> Result<i64, LookupTableError> {
        let n = i64::from(num_samples);
        n.checked_mul(n)
            .and_then(|v| v.checked_mul(n))
            .and_then(|v| v.checked_mul(n))
            .ok_or_else(|| LookupTableError("The resulting lookup table is too large.".to_string()))
    }

    /// Checks the number of samples per axis (`ValidateNumSamples`).
    pub fn validate_num_samples(num_samples: i32) -> Result<(), LookupTableError> {
        if num_samples < 2 {
            return Err(LookupTableError("At least two samples per axis are required.".to_string()));
        }
        // The reader stores three bytes for each point in one array; reject sizes it cannot represent.
        if get_entry_count(num_samples)? > i64::from(i32::MAX / 3) {
            return Err(LookupTableError("The resulting lookup table is too large.".to_string()));
        }
        Ok(())
    }
}

/// Converts CMYK to RGB from a serialized lookup table, by four-dimensional multilinear interpolation
/// (`LookupTableColorConverter`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupTableColorConverter {
    /// The RGB bytes of the table, three per entry (`rgbValues`).
    rgb_values: Vec<u8>,
    /// The number of samples per axis (`NumSamples`).
    num_samples: i32,
}

impl LookupTableColorConverter {
    /// Reads a table: the magic, the version (`i32`), the samples per axis (`i32`), the entry count (`i64`), all
    /// little endian, then three bytes per entry (`new LookupTableColorConverter(Stream)`).
    pub fn new(input: &[u8]) -> Result<LookupTableColorConverter, LookupTableError> {
        use color_lookup_table_format as format;
        let mut pos = 0usize;
        let mut take = |n: usize| -> Option<&[u8]> {
            let bytes = input.get(pos..pos + n)?;
            pos += n;
            Some(bytes)
        };
        let not_a_table = || LookupTableError("The stream is not a CMYK-to-RGB lookup table.".to_string());
        let magic = take(format::MAGIC.len()).ok_or_else(not_a_table)?;
        if magic != format::MAGIC {
            return Err(not_a_table());
        }
        let end = || LookupTableError("Unable to read beyond the end of the stream.".to_string());
        let version = i32::from_le_bytes(take(4).ok_or_else(end)?.try_into().map_err(|_| end())?);
        if version != format::VERSION {
            return Err(LookupTableError(format!("Unsupported lookup-table version {version}.")));
        }
        let num_samples = i32::from_le_bytes(take(4).ok_or_else(end)?.try_into().map_err(|_| end())?);
        format::validate_num_samples(num_samples)
            .map_err(|_| LookupTableError("The lookup-table header contains invalid parameters.".to_string()))?;
        let expected_entry_count = format::get_entry_count(num_samples)?;
        let stored_entry_count = i64::from_le_bytes(take(8).ok_or_else(end)?.try_into().map_err(|_| end())?);
        if stored_entry_count != expected_entry_count {
            return Err(LookupTableError("The lookup-table entry count does not match its dimensions.".to_string()));
        }
        let byte_count = usize::try_from(expected_entry_count * 3).map_err(|_| end())?;
        let rgb_values = input.get(pos..).unwrap_or_default();
        if rgb_values.len() < byte_count {
            return Err(LookupTableError("The lookup table ended before all RGB samples were read.".to_string()));
        }
        Ok(LookupTableColorConverter { rgb_values: rgb_values[..byte_count].to_vec(), num_samples })
    }

    /// The number of samples per axis (`NumSamples`).
    pub fn num_samples(&self) -> i32 {
        self.num_samples
    }

    /// Converts a CMYK color, each channel between 0 and 1, to an opaque RGB color (`Convert`); an error for a
    /// channel outside 0 to 1 or not finite.
    pub fn convert(&self, cyan: f64, magenta: f64, yellow: f64, black: f64) -> Result<Color, LookupTableError> {
        for (value, name) in [(cyan, "cyan"), (magenta, "magenta"), (yellow, "yellow"), (black, "black")] {
            validate_channel(value, name)?;
        }
        let (cyan_lower, cyan_fraction) = self.get_axis_position(cyan);
        let (magenta_lower, magenta_fraction) = self.get_axis_position(magenta);
        let (yellow_lower, yellow_fraction) = self.get_axis_position(yellow);
        let (black_lower, black_fraction) = self.get_axis_position(black);

        let (mut red, mut green, mut blue) = (0.0f64, 0.0f64, 0.0f64);
        // Four-dimensional multilinear interpolation has 2^4 = 16 corners; each corner's contribution is the
        // product of its interpolation weights along the C, M, Y and K axes.
        for cyan_corner in 0..=1 {
            let cyan_weight = get_corner_weight(cyan_fraction, cyan_corner);
            for magenta_corner in 0..=1 {
                let magenta_weight = get_corner_weight(magenta_fraction, magenta_corner);
                for yellow_corner in 0..=1 {
                    let yellow_weight = get_corner_weight(yellow_fraction, yellow_corner);
                    for black_corner in 0..=1 {
                        let black_weight = get_corner_weight(black_fraction, black_corner);
                        let weight = cyan_weight * magenta_weight * yellow_weight * black_weight;
                        let byte_index = self.get_byte_index(
                            cyan_lower + cyan_corner,
                            magenta_lower + magenta_corner,
                            yellow_lower + yellow_corner,
                            black_lower + black_corner,
                        );
                        red += f64::from(self.rgb_values[byte_index]) * weight;
                        green += f64::from(self.rgb_values[byte_index + 1]) * weight;
                        blue += f64::from(self.rgb_values[byte_index + 2]) * weight;
                    }
                }
            }
        }
        Ok(Color::from_rgb(round_to_byte(red), round_to_byte(green), round_to_byte(blue)))
    }

    /// The lower table index and the fraction towards the next one of a channel (`GetAxisPosition`).
    fn get_axis_position(&self, channel: f64) -> (usize, f64) {
        let table_position = channel * f64::from(self.num_samples - 1);
        let lower_index = table_position.floor() as i32;
        if lower_index >= self.num_samples - 1 {
            // At channel == 1, use the last interval with full weight on its upper endpoint rather than indexing
            // one element beyond the table.
            ((self.num_samples - 2) as usize, 1.0)
        } else {
            (lower_index as usize, table_position - f64::from(lower_index))
        }
    }

    /// The index of the first byte of an entry (`GetByteIndex`).
    fn get_byte_index(&self, cyan: usize, magenta: usize, yellow: usize, black: usize) -> usize {
        let n = self.num_samples as usize;
        (((cyan * n + magenta) * n + yellow) * n + black) * 3
    }
}

/// The weight of a corner along one axis (`GetCornerWeight`).
fn get_corner_weight(fraction: f64, corner: usize) -> f64 {
    if corner == 0 { 1.0 - fraction } else { fraction }
}

/// `Math.Clamp((int) Math.Round(value, MidpointRounding.AwayFromZero), 0, 255)` (`RoundToByte`).
fn round_to_byte(value: f64) -> u8 {
    (value.round() as i64).clamp(0, 255) as u8
}

/// A channel must be finite and between 0 and 1 (`ValidateChannel`).
fn validate_channel(value: f64, name: &str) -> Result<(), LookupTableError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(LookupTableError(format!("CMYK channels must be between 0 and 1 ({name} = {value}).")));
    }
    Ok(())
}

/// `(byte) Math.Round(alpha * 255)`: the product in single precision, rounded half to even.
fn alpha_byte(alpha: f32) -> u8 {
    f64::from(alpha * 255.0).round_ties_even() as u8
}

/// Converts CMYK to RGB with the SWOP color profile (`SwopColorConverter`). One instance is shared
/// ([`SwopColorConverter::instance`]); a cache makes repeated colors fast, as the C# dictionary does. The cache
/// is behind a lock, so the converter can be shared between threads.
#[derive(Debug)]
pub struct SwopColorConverter {
    /// The colors already converted, keyed by the bits of the CMYK and alpha values (`cmykToColor`).
    cmyk_to_color: RwLock<HashMap<[u32; 5], Color>>,
    /// The lookup table (`lookupConverter`).
    lookup_converter: LookupTableColorConverter,
}

impl SwopColorConverter {
    /// The shared instance (`SwopColorConverter.Instance`).
    pub fn instance() -> Arc<SwopColorConverter> {
        static INSTANCE: OnceLock<Arc<SwopColorConverter>> = OnceLock::new();
        Arc::clone(INSTANCE.get_or_init(|| Arc::new(SwopColorConverter::new())))
    }

    /// A converter that reads the embedded table. The table is part of the program, so a failure is a build
    /// error that the tests catch; it then converts every color as the default converter does.
    fn new() -> SwopColorConverter {
        let lookup_converter = LookupTableColorConverter::new(SWOP_SAMPLES)
            .unwrap_or(LookupTableColorConverter { rgb_values: Vec::new(), num_samples: 0 });
        SwopColorConverter { cmyk_to_color: RwLock::new(HashMap::new()), lookup_converter }
    }

    /// The lookup table.
    pub fn lookup_converter(&self) -> &LookupTableColorConverter {
        &self.lookup_converter
    }

    /// The RGB color of a CMYK color (`CmykToRgbColor`). White and any color with black above 0.999 map to pure
    /// white and pure black, with the alpha of the color.
    ///
    /// Deviation from C#: a channel outside 0 to 1 (or not finite) makes the C# throw
    /// `ArgumentOutOfRangeException` in the middle of a drawing; here it is clamped to 0 to 1 (NaN to 0), because
    /// [`ColorConverter::to_color`] cannot fail.
    pub fn cmyk_to_rgb_color(&self, cmyk_color: CmykColor) -> Color {
        let c = cmyk_color;
        if c.cyan == 0.0 && c.magenta == 0.0 && c.yellow == 0.0 && c.black == 0.0 {
            // Map to pure white, just in case the lookup table doesn't.
            return Color::from_argb(if c.alpha == 1.0 { 255 } else { alpha_byte(c.alpha) }, 255, 255, 255);
        }
        if c.black > 0.999 {
            // The table maps only all components 1 to pure black, but anything with black 1 should be pure black.
            return Color::from_argb(if c.alpha == 1.0 { 255 } else { alpha_byte(c.alpha) }, 0, 0, 0);
        }

        let key = [c.cyan.to_bits(), c.magenta.to_bits(), c.yellow.to_bits(), c.black.to_bits(), c.alpha.to_bits()];
        if let Some(color) = self.cmyk_to_color.read().ok().and_then(|cache| cache.get(&key).copied()) {
            return color;
        }
        let channel = |v: f32| if v.is_nan() { 0.0 } else { f64::from(v).clamp(0.0, 1.0) };
        let rgb = self
            .lookup_converter
            .convert(channel(c.cyan), channel(c.magenta), channel(c.yellow), channel(c.black))
            .unwrap_or_else(|_| pp_graphics::cmyk_color::to_color(&c));
        let result = Color::from_argb(alpha_byte(c.alpha), rgb.r, rgb.g, rgb.b);
        // Two threads converting the same color at the same time compute the same result, so it doesn't matter
        // which one stores it.
        if let Ok(mut cache) = self.cmyk_to_color.write() {
            cache.insert(key, result);
        }
        result
    }
}

impl ColorConverter for SwopColorConverter {
    /// `ToColor`: [`SwopColorConverter::cmyk_to_rgb_color`].
    fn to_color(&self, cmyk_color: CmykColor) -> Color {
        self.cmyk_to_rgb_color(cmyk_color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded table is version 2 with 11 samples per axis.
    #[test]
    fn embedded_table_reads() {
        let table = LookupTableColorConverter::new(SWOP_SAMPLES).unwrap();
        assert_eq!(table.num_samples(), 11);
        assert_eq!(table.rgb_values.len(), 11usize.pow(4) * 3);
        assert_eq!(SWOP_SAMPLES.len(), 23 + 11usize.pow(4) * 3);
    }

    /// Bad headers are refused with the C# messages.
    #[test]
    fn bad_tables_are_refused() {
        assert!(LookupTableColorConverter::new(b"CMYKRG").is_err());
        assert_eq!(
            LookupTableColorConverter::new(b"NOTATBL\x02\0\0\0").unwrap_err().0,
            "The stream is not a CMYK-to-RGB lookup table."
        );
        let mut bad_version = SWOP_SAMPLES[..23].to_vec();
        bad_version[7] = 3;
        assert_eq!(LookupTableColorConverter::new(&bad_version).unwrap_err().0, "Unsupported lookup-table version 3.");
        let truncated = &SWOP_SAMPLES[..SWOP_SAMPLES.len() - 1];
        assert_eq!(
            LookupTableColorConverter::new(truncated).unwrap_err().0,
            "The lookup table ended before all RGB samples were read."
        );
        let table = LookupTableColorConverter::new(SWOP_SAMPLES).unwrap();
        assert!(table.convert(1.5, 0.0, 0.0, 0.0).is_err());
        assert!(table.convert(f64::NAN, 0.0, 0.0, 0.0).is_err());
    }
}
