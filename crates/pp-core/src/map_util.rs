//! `MapUtil.cs`: the print scales of a map scale (`MapUtil.PrintScaleList`), the exact page size of a print
//! area (`MapUtil.GetExactPageSize`) and the search for the purple colors of a map (`FindPurple`, which
//! `CoreMapUtil.cs` repeats as `CoreFindPurple`; one port serves both).
//!
//! `MapUtil.TextMetricsProvider` (the service locator of the C#) is not ported: the text metrics are passed
//! explicitly where a map is created ([`crate::map_display::MapServices`]).

use crate::appearance::normal_course_appearance as nca;
use crate::core_map_util::printing_standards::STANDARD_PAPER_SIZES;
use crate::event_db::{CourseAppearance, PurpleColorBlend};
use crate::geometry::RectangleF;
use crate::map_display::MapDisplay;
use pp_graphics::cmyk_color::cmyk_to_hsv;
use pp_graphics::sym_color::SymColor;
use std::sync::Arc;

/// The print scales offered for a map scale: 4000, 5000, 7500, 10000 and 15000, plus the map scale itself,
/// sorted (`PrintScaleList`).
pub fn print_scale_list(map_scale: f32) -> Vec<f32> {
    let mut result = vec![4000.0f32, 5000.0, 7500.0, 10000.0, 15000.0];
    if !result.contains(&map_scale) {
        result.push(map_scale);
    }
    result.sort_by(f32::total_cmp);
    result
}

/// The result of [`get_exact_page_size`] (its `out` parameters).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactPageSize {
    /// Page width in hundredths of an inch (`pageWidth`).
    pub page_width: i32,
    /// Page height in hundredths of an inch (`pageHeight`).
    pub page_height: i32,
    /// The page is landscape (`landscape`).
    pub landscape: bool,
}

/// The exact page size needed to print a print area at a scale ratio. Quantization makes rounding errors of
/// about 1/100 of an inch, so a standard paper size within that tolerance is used instead
/// (`GetExactPageSize`).
pub fn get_exact_page_size(print_area_rectangle: RectangleF, print_scale_ratio: f32) -> ExactPageSize {
    // Tolerance for matching standard paper sizes, in hundredths of an inch.
    const STANDARD_SIZE_TOLERANCE: f32 = 1.0;
    let landscape = print_area_rectangle.width > print_area_rectangle.height;

    // The needed page width and height in 1/100 of an inch.
    let (across, down) = if landscape {
        (print_area_rectangle.height, print_area_rectangle.width)
    } else {
        (print_area_rectangle.width, print_area_rectangle.height)
    };
    let print_area_width: f32 = across / print_scale_ratio * 100.0 / 25.4;
    let print_area_height: f32 = down / print_scale_ratio * 100.0 / 25.4;

    // Close to a standard paper size?
    for paper_size in &STANDARD_PAPER_SIZES {
        if (paper_size.width - print_area_width).abs() < STANDARD_SIZE_TOLERANCE
            && (paper_size.height - print_area_height).abs() < STANDARD_SIZE_TOLERANCE
        {
            return ExactPageSize {
                page_width: round_to_int(paper_size.width),
                page_height: round_to_int(paper_size.height),
                landscape,
            };
        }
    }

    // Not close to a standard size: the exact size.
    ExactPageSize {
        page_width: round_to_int(print_area_width),
        page_height: round_to_int(print_area_height),
        landscape,
    }
}

/// `(int) Math.Round(float)`: rounds half to even.
fn round_to_int(value: f32) -> i32 {
    f64::from(value).round_ties_even() as i32
}

/// The search for the purple colors of a map (`FindPurple` of `MapUtil.cs` and `CoreFindPurple` of
/// `CoreMapUtil.cs`, which are the same code).
pub mod find_purple {
    use super::*;

    /// The CMYK values of a color. Deviation from C#: a color without a CMYK value (a special layer color, a
    /// null reference that would throw in C#) counts as white, which is never purple, green or black.
    fn cmyk(color: &SymColor) -> (f32, f32, f32, f32) {
        color.get_cmyk().unwrap_or((0.0, 0.0, 0.0, 0.0))
    }

    /// True if a color is some shade of purple (`IsPurple`).
    pub fn is_purple(cyan: f32, magenta: f32, yellow: f32, black: f32) -> bool {
        let (h, s, v) = cmyk_to_hsv(cyan, magenta, yellow, black);
        (0.70..=0.95).contains(&h) && s >= 0.5 && v >= 0.50
    }

    /// True if a color is close to 100% green (`IsSolidGreen`).
    pub fn is_solid_green(cyan: f32, magenta: f32, yellow: f32, black: f32) -> bool {
        let (h, s, v) = cmyk_to_hsv(cyan, magenta, yellow, black);
        (0.20..=0.45).contains(&h) && s >= 0.7 && v >= 0.50
    }

    /// True if a color is black only, not all four inks (`IsBlack`). As in the C#, cyan is tested twice and
    /// magenta not at all.
    pub fn is_black(cyan: f32, _magenta: f32, yellow: f32, black: f32) -> bool {
        #[allow(clippy::double_comparisons)]
        let result = black > 0.95 && cyan < 0.05 && yellow < 0.05 && cyan < 0.05;
        result
    }

    /// The purple color closest to the IOF purple, or `None` (`FindClosestToIofPurple`).
    pub fn find_closest_to_iof_purple(colors: &[Arc<SymColor>]) -> Option<Arc<SymColor>> {
        let (c_iof, m_iof, y_iof, k_iof) =
            (nca::COURSE_COLOR_C, nca::COURSE_COLOR_M, nca::COURSE_COLOR_Y, nca::COURSE_COLOR_K);
        let mut min_distance = 1000.0f64;
        let mut best_color = None;
        for color in colors {
            let (c, m, y, k) = cmyk(color);
            if is_purple(c, m, y, k) {
                // The sum is in single precision, then widened to the double `distance` (as in C#).
                let distance = f64::from(
                    ((c - c_iof) * (c - c_iof))
                        + ((m - m_iof) * (m - m_iof))
                        + ((y - y_iof) * (y - y_iof))
                        + ((k - k_iof) * (k - k_iof)),
                );
                if distance < min_distance {
                    min_distance = distance;
                    best_color = Some(Arc::clone(color));
                }
            }
        }
        best_color
    }

    /// The best purple color: its OCAD id and CMYK values, or `None` when there is no purple
    /// (`FindPurpleColor`).
    pub fn find_purple_color(colors: &[Arc<SymColor>]) -> Option<(i16, f32, f32, f32, f32)> {
        let best_color = find_closest_to_iof_purple(colors)?;
        let (c, m, y, k) = cmyk(&best_color);
        Some((best_color.ocad_id(), c, m, y, k))
    }

    /// The OCAD id of the best lower purple color, and whether it is a lower purple found as expected
    /// (`FindLowerPurpleHelper`). The lower purple is the next purple below the top-most black; without one,
    /// the color below the top-most solid green below the top-most black; without that, the top color.
    ///
    /// Deviation from C#: an empty color list makes the C# throw (`colors[colors.Count - 1]`); here it gives
    /// `(0, false)`.
    pub fn find_lower_purple_helper(colors: &[Arc<SymColor>]) -> (i32, bool) {
        // The best purple of the colors.
        if let Some((_, c_purple, m_purple, y_purple, k_purple)) = find_purple_color(colors) {
            let same =
                |(c, m, y, k): (f32, f32, f32, f32)| c == c_purple && m == m_purple && y == y_purple && k == k_purple;
            // Start half way up the color chart and find the lowest color that exactly matches the purple.
            for i in colors.len() / 2..colors.len() {
                if same(cmyk(&colors[i])) {
                    // There must be a black, then another purple above this.
                    for j in i + 1..colors.len() {
                        let (c2, m2, y2, k2) = cmyk(&colors[j]);
                        if is_black(c2, m2, y2, k2) {
                            for color in &colors[j + 1..] {
                                if same(cmyk(color)) {
                                    return (i32::from(colors[i].ocad_id()), true); // The first purple found.
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }

        // That didn't work: from the top, find the top-most black, then the solid green below it.
        let top_black_index = colors.iter().rposition(|color| {
            let (c, m, y, k) = cmyk(color);
            is_black(c, m, y, k)
        });
        let mut top_green_index: Option<usize> = None;
        if let Some(top_black) = top_black_index.filter(|&i| i > 0) {
            top_green_index = colors[..top_black].iter().rposition(|color| {
                let (c, m, y, k) = cmyk(color);
                is_solid_green(c, m, y, k)
            });
        }

        // The color just below that green.
        if let Some(top_green) = top_green_index.filter(|&i| i > 0) {
            return (i32::from(colors[top_green - 1].ocad_id()), false);
        }

        // Otherwise, the top color.
        (colors.last().map_or(0, |color| i32::from(color.ocad_id())), false)
    }

    /// The OCAD id of the best place for the lower purple; the user should confirm it, because it is not always
    /// good (`FindBestLowerPurpleLayer`).
    pub fn find_best_lower_purple_layer(colors: &[Arc<SymColor>]) -> i32 {
        find_lower_purple_helper(colors).0
    }

    /// The lower purple layer if the map has one (always a purple color), otherwise `None`
    /// (`FindLowerPurpleIfPresent`).
    pub fn find_lower_purple_if_present(colors: &[Arc<SymColor>]) -> Option<i32> {
        match find_lower_purple_helper(colors) {
            (ocad_id, true) => Some(ocad_id),
            _ => None,
        }
    }

    /// The purple to use for display (`GetPurpleColor`).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct PurpleColor {
        /// The OCAD id of the color (`ocadId`).
        pub ocad_id: i16,
        /// Cyan.
        pub cyan: f32,
        /// Magenta.
        pub magenta: f32,
        /// Yellow.
        pub yellow: f32,
        /// Black.
        pub black: f32,
        /// Whether the purple is overprinted (blended) (`overprint`).
        pub overprint: bool,
    }

    /// The purple color to use for display: the user's purple of the course appearance, else the purple of the
    /// map of the map display, else the default purple of the program (`GetPurpleColor`). Either argument can
    /// be `None`.
    pub fn get_purple_color(
        map_display: Option<&MapDisplay>,
        course_appearance: Option<&CourseAppearance>,
    ) -> PurpleColor {
        let overprint = course_appearance.is_none_or(|ca| ca.purple_color_blend == PurpleColorBlend::Blend);

        if let Some(ca) = course_appearance.filter(|ca| !ca.use_default_purple) {
            // The purple of the course appearance.
            return PurpleColor {
                ocad_id: nca::COURSE_OCAD_ID,
                cyan: ca.purple_c,
                magenta: ca.purple_m,
                yellow: ca.purple_y,
                black: ca.purple_k,
                overprint,
            };
        }
        if let Some((ocad_id, cyan, magenta, yellow, black)) =
            map_display.and_then(|md| find_purple_color(&md.get_map_colors()))
        {
            // The purple of the map.
            return PurpleColor { ocad_id, cyan, magenta, yellow, black, overprint };
        }
        // The program default.
        PurpleColor {
            ocad_id: nca::COURSE_OCAD_ID,
            cyan: nca::COURSE_COLOR_C,
            magenta: nca::COURSE_COLOR_M,
            yellow: nca::COURSE_COLOR_Y,
            black: nca::COURSE_COLOR_K,
            overprint,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact page size snaps to A4 and otherwise rounds the needed size.
    #[test]
    fn exact_page_size() {
        // 210 x 297 mm at scale ratio 1 is A4 (827 x 1169 hundredths) within the tolerance.
        let a4 = get_exact_page_size(RectangleF::new(0.0, 0.0, 210.0, 297.0), 1.0);
        assert_eq!(a4, ExactPageSize { page_width: 827, page_height: 1169, landscape: false });
        let a4_landscape = get_exact_page_size(RectangleF::new(10.0, 10.0, 297.0, 210.0), 1.0);
        assert_eq!(a4_landscape, ExactPageSize { page_width: 827, page_height: 1169, landscape: true });
        let odd = get_exact_page_size(RectangleF::new(0.0, 0.0, 100.0, 200.0), 0.5);
        assert_eq!(odd, ExactPageSize { page_width: 787, page_height: 1575, landscape: false });
    }
}
