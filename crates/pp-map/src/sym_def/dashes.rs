//! The layout of dashes, gaps and glyphs along a line (`LineSymDef.ComputeDashDistances` and its helpers).
//!
//! The comment of the C# code: OCAD appears to lay out dashes with the "Bizzarro" distance metric (see
//! `SymPath`); the map chooses the metric.
//!
//! The distances along the line are deltas from the previous distance. For dash and gap lengths the array is
//! always of odd length: one element means that the line is all dash; three elements are the lengths of a dash,
//! a gap and a dash; and so on. A dash may have length zero, meaning that it is not drawn: a very short line
//! with a minimum number of gaps can be "all gap", returned as `0, full length, 0`. The offset is only used for
//! [`LocationKind::GapCentersOffset`].
//!
//! The arithmetic follows the C# types exactly: `float` expressions are computed in `f32` and only widened to
//! `f64` where the C# code mixes them with `double` values.

use super::line::SpacingMethod;
use crate::sym_path::{DistanceMetric, PointKind, SymPath, dotnet_max_f64};

/// What to compute along the line (`LocationKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocationKind {
    /// The lengths of both the dashes and the gaps.
    DashAndGapLengths,
    /// The locations (as delta distances) of the dash centers.
    DashCenters,
    /// The locations of the gap centers.
    GapCenters,
    /// The locations of the gap centers, moved forward by the offset, without the last one.
    GapCentersOffset,
    /// The locations of the gap centers, with distances decreasing towards one or both ends.
    GapCentersDecrease,
}

/// What to compute for one segment: [`LocationKind`] without `DashCenters`, which is computed from the dash
/// lengths of the whole line (the C# function throws `ArgumentException` for it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegmentKind {
    /// The lengths of both the dashes and the gaps.
    DashAndGapLengths,
    /// The locations of the gap centers.
    GapCenters,
    /// The locations of the gap centers, moved forward by the offset, without the last one.
    GapCentersOffset,
    /// The locations of the gap centers, with decreasing distances.
    GapCentersDecrease,
}

/// How the distances of a segment decrease (`DecreaseKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecreaseKind {
    /// No decrease.
    None,
    /// Increasing from the start.
    SmallToLarge,
    /// Decreasing towards the end.
    LargeToSmall,
    /// Decreasing towards both ends.
    BothEnds,
}

/// The ranges of the glyphs with each kind of decrease, as indexes into the distances (`DecreaseRanges`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct DecreaseRanges {
    /// The first index increasing from the start.
    pub(crate) start_small_to_large: i32,
    /// The number of indexes increasing from the start.
    pub(crate) count_small_to_large: i32,
    /// The first index decreasing towards the end.
    pub(crate) start_large_to_small: i32,
    /// The number of indexes decreasing towards the end.
    pub(crate) count_large_to_small: i32,
    /// The first index decreasing towards both ends.
    pub(crate) start_both: i32,
    /// The number of indexes decreasing towards both ends.
    pub(crate) count_both: i32,
}

/// The parameters of [`compute_dash_distances`] (the long parameter list of the C# function).
#[derive(Debug, Clone, Copy)]
pub(crate) struct DashParams {
    /// What to compute.
    pub(crate) kind: LocationKind,
    /// The method of computing the spacing.
    pub(crate) spacing_method: SpacingMethod,
    /// The length of the dashes (solid parts).
    pub(crate) dash_length: f32,
    /// The length of the first dash.
    pub(crate) first_dash_length: f32,
    /// The length of the last dash.
    pub(crate) last_dash_length: f32,
    /// The length of the gaps.
    pub(crate) gap_length: f32,
    /// Halve the first and last dash on a closed path (OpenMapper compatibility).
    pub(crate) half_end_dash_length_when_closed: bool,
    /// The minimum number of gaps.
    pub(crate) min_gaps: i32,
    /// The offset of [`LocationKind::GapCentersOffset`].
    pub(crate) offset: f32,
    /// The number of secondary gaps in the first and last dashes.
    pub(crate) num_end_sec_gaps: i32,
    /// The length of the secondary gaps in the first and last dashes.
    pub(crate) length_end_sec_gaps: f32,
    /// The number of secondary gaps in the middle dashes.
    pub(crate) num_middle_sec_gaps: i32,
    /// The length of the secondary gaps in the middle dashes.
    pub(crate) length_middle_sec_gaps: f32,
    /// The final decrease factor, between 0 and 1 ([`LocationKind::GapCentersDecrease`] only).
    pub(crate) decrease_limit: f32,
    /// Decrease towards both ends instead of one ([`LocationKind::GapCentersDecrease`] only).
    pub(crate) decrease_both_ends: bool,
}

impl DashParams {
    /// Parameters with the given kind, method and lengths, and no secondary gaps, offset or decrease (decrease
    /// limit 1).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        kind: LocationKind,
        spacing_method: SpacingMethod,
        dash_length: f32,
        first_dash_length: f32,
        last_dash_length: f32,
        gap_length: f32,
        half_end_dash_length_when_closed: bool,
        min_gaps: i32,
    ) -> DashParams {
        DashParams {
            kind,
            spacing_method,
            dash_length,
            first_dash_length,
            last_dash_length,
            gap_length,
            half_end_dash_length_when_closed,
            min_gaps,
            offset: 0.0,
            num_end_sec_gaps: 0,
            length_end_sec_gaps: 0.0,
            num_middle_sec_gaps: 0,
            length_middle_sec_gaps: 0.0,
            decrease_limit: 1.0,
            decrease_both_ends: false,
        }
    }
}

/// The distances along the whole path (`ComputeDashDistances(SymPath, ...)`): each segment between corner and
/// dash points is laid out separately and the results are joined. `decrease_ranges` receives the ranges of the
/// decreasing glyphs (it can be `None` when the kind is not [`LocationKind::GapCentersDecrease`]).
pub(crate) fn compute_dash_distances(
    path: &SymPath,
    params: &DashParams,
    mut decrease_ranges: Option<&mut DecreaseRanges>,
    distance_metric: DistanceMetric,
) -> Vec<f32> {
    let original_kind = params.kind;

    // Get length of each segment, deliniated by corner points.
    let (segment_lengths, pointkinds) = path.get_corner_and_dash_point_distances_metric(distance_metric);
    let count = segment_lengths.len();
    let mut length_at_end = vec![0.0f32; count];
    let mut dash_distances: Vec<Vec<f32>> = Vec::with_capacity(count);
    // Segment numbers with different decrease kinds.
    let (mut segment_small_to_large, mut segment_large_to_small, mut segment_both_ends) = (-1i64, -1i64, -1i64);

    // For dash centers, first compute the dashes, then find the centers.
    let kind = match params.kind {
        LocationKind::DashAndGapLengths | LocationKind::DashCenters => SegmentKind::DashAndGapLengths,
        LocationKind::GapCenters => SegmentKind::GapCenters,
        LocationKind::GapCentersOffset => SegmentKind::GapCentersOffset,
        LocationKind::GapCentersDecrease => SegmentKind::GapCentersDecrease,
    };

    // Respect the halfEndDashLengthWhenClosed flag.
    let (mut first_dash_length, mut last_dash_length) = (params.first_dash_length, params.last_dash_length);
    if path.is_closed_curve() && params.half_end_dash_length_when_closed {
        first_dash_length /= 2.0;
        last_dash_length /= 2.0;
    }

    // Determine longest segment. This is the one that minGaps applies to.
    let mut segment_longest = 0usize;
    let mut longest_segment_length = 0.0f32;
    for (i, &length) in segment_lengths.iter().enumerate() {
        if length >= longest_segment_length {
            longest_segment_length = length;
            segment_longest = i;
        }
    }

    // Compute dash distances for each segment of the path.
    let mut total_distances: usize = 0;
    for i in 0..count {
        let mut first_point_is_dash_point = i != 0 && pointkinds[i] == PointKind::Dash;
        let mut last_point_is_dash_point = i + 1 < count && pointkinds[i + 1] == PointKind::Dash;

        // Open mapper doesn't half dash points if there are secondary gaps.
        if params.spacing_method != SpacingMethod::Ocad && params.num_middle_sec_gaps > 0 {
            first_point_is_dash_point = false;
            last_point_is_dash_point = false;
        }

        // Compute first and last lengths of the segment in question.
        let first_length = if first_point_is_dash_point { params.dash_length / 2.0 } else { first_dash_length };
        let last_length = if last_point_is_dash_point { params.dash_length / 2.0 } else { last_dash_length };

        // In a multi-segment line, set decreasing for first/last segment only.
        let mut decrease_kind = DecreaseKind::None;
        if kind == SegmentKind::GapCentersDecrease {
            if params.decrease_both_ends {
                if count == 1 {
                    decrease_kind = DecreaseKind::BothEnds;
                    segment_both_ends = i as i64;
                } else if i == 0 {
                    decrease_kind = DecreaseKind::SmallToLarge;
                    segment_small_to_large = i as i64;
                } else if i == count - 1 {
                    decrease_kind = DecreaseKind::LargeToSmall;
                    segment_large_to_small = i as i64;
                }
            } else if i == count - 1 {
                decrease_kind = DecreaseKind::LargeToSmall;
                segment_large_to_small = i as i64;
            }
        }

        // Note that minGaps is only required on the LONGEST segment. This is because that the minGaps
        // requirement is for all segments together, not each segment. Except for Open Mapper mid symbols.
        let mut min_gaps_this_segment = 0;
        if i == segment_longest
            || f64::from(segment_lengths[i]) >= f64::from(segment_lengths[segment_longest]) - 0.1
            || params.spacing_method == SpacingMethod::OpenMapperMidSymbols
        {
            min_gaps_this_segment = params.min_gaps;
        }

        let (distances, at_end, _num_gaps) = compute_segment_distances(
            segment_lengths[i],
            kind,
            params,
            first_length,
            last_length,
            min_gaps_this_segment,
            decrease_kind,
        );
        length_at_end[i] = at_end;
        total_distances += distances.len();
        dash_distances.push(distances);

        // The last dash and first dash of adjacent parts merge together.
        if kind == SegmentKind::DashAndGapLengths && i > 0 {
            total_distances -= 1;
        }
    }

    let mut distances: Vec<f32>;

    if count == 1 {
        let len0 = dash_distances[0].len() as i32;
        if let Some(ranges) = decrease_ranges.as_deref_mut() {
            if segment_small_to_large == 0 {
                ranges.start_small_to_large = 0;
                ranges.count_small_to_large = len0;
            } else if segment_large_to_small == 0 {
                ranges.start_large_to_small = 0;
                ranges.count_large_to_small = len0;
            } else if segment_both_ends == 0 {
                ranges.start_both = 0;
                ranges.count_both = len0;
            }
        }
        distances = std::mem::take(&mut dash_distances[0]);
    } else {
        // Combine the distances from each segment into a single array. For dash and gap lengths, combine the
        // dash lengths around segment boundaries.
        distances = vec![0.0f32; total_distances];

        let mut index: usize = 0;
        for i in 0..count {
            let segment = &dash_distances[i];
            distances[index..index + segment.len()].copy_from_slice(segment);

            if let Some(ranges) = decrease_ranges.as_deref_mut() {
                let (start, len) = (index as i32, segment.len() as i32);
                if segment_small_to_large == i as i64 {
                    ranges.start_small_to_large = start;
                    ranges.count_small_to_large = len;
                } else if segment_large_to_small == i as i64 {
                    ranges.start_large_to_small = start;
                    ranges.count_large_to_small = len;
                } else if segment_both_ends == i as i64 {
                    ranges.start_both = start;
                    ranges.count_both = len;
                }
            }

            if i > 0 && !segment.is_empty() {
                distances[index] += length_at_end[i - 1];
            }
            if i > 0 && (segment.is_empty() || (kind == SegmentKind::DashAndGapLengths && segment.len() == 1)) {
                length_at_end[i] += length_at_end[i - 1];
            }

            index += segment.len();
            if kind == SegmentKind::DashAndGapLengths {
                index -= 1;
            }
        }
    }

    if kind == SegmentKind::DashAndGapLengths {
        distances = remove_zero_gaps(distances);
    }

    if original_kind == LocationKind::DashCenters {
        distances = compute_dash_centers(&distances, path.is_closed_curve());
    }

    distances
}

/// The distances for a single segment (`ComputeDashDistances(float pathLength, ...)`), with the distance from the
/// last location to the end of the segment (for dash and gap lengths, a copy of the last element) and the
/// number of gaps. `first_dash_length` and `last_dash_length` replace those of `params` (they are halved at dash
/// points), and so does `min_gaps`.
fn compute_segment_distances(
    path_length: f32,
    mut kind: SegmentKind,
    params: &DashParams,
    first_dash_length: f32,
    last_dash_length: f32,
    min_gaps: i32,
    decrease_kind: DecreaseKind,
) -> (Vec<f32>, f32, i32) {
    let spacing_method = params.spacing_method;
    let gap_length = params.gap_length;
    let mut dash_length = params.dash_length;
    let decrease_limit = params.decrease_limit;
    let (num_end_sec_gaps, length_end_sec_gaps) = (params.num_end_sec_gaps, params.length_end_sec_gaps);
    let (num_middle_sec_gaps, length_middle_sec_gaps) = (params.num_middle_sec_gaps, params.length_middle_sec_gaps);
    let offset = params.offset;

    if decrease_kind == DecreaseKind::None && kind == SegmentKind::GapCentersDecrease {
        kind = SegmentKind::GapCenters;
    }

    if kind == SegmentKind::GapCentersDecrease {
        // Computer number of dashes based on average dash length.
        dash_length = (dash_length + (dash_length * decrease_limit)) / 2.0;
    }

    // Computer the number of gaps. The number of gaps is adjusted so that the gap lengths are always preserved
    // exactly, and the dash lengths are as close as possible to the actual dash lengths.
    let mut num_gaps: i32;
    if dash_length + gap_length > 0.0 {
        match spacing_method {
            SpacingMethod::Ocad => {
                if path_length - first_dash_length - last_dash_length <= gap_length {
                    num_gaps = if min_gaps >= 1
                        || path_length >= first_dash_length / 2.0 + last_dash_length / 2.0 + gap_length
                    {
                        1
                    } else {
                        0
                    };
                } else {
                    let ratio =
                        (path_length + dash_length - first_dash_length - last_dash_length) / (dash_length + gap_length);
                    num_gaps = f64::from(ratio).round_ties_even() as i32;
                }
            }
            SpacingMethod::OpenMapperMidSymbols => {
                // Taken roughly from LineSymbol::createMidSymbolRenderables in OpenMapper.
                let mid_symbol_num_gaps = 0i32; // mid_symbols_per_spot - 1;
                let segment_length_f = f64::from(dash_length);
                let end_length_f = f64::from((first_dash_length + last_dash_length) / 2.0);
                let end_length_twice_f = f64::from(first_dash_length + last_dash_length);
                let mid_symbol_distance_f = 0.0f64; // 0.001 * mid_symbol_distance;
                let mid_symbols_length = f64::from(mid_symbol_num_gaps) * mid_symbol_distance_f;

                // The total length of the current continuous part
                let length = f64::from(path_length);
                // The length which is available for placing mid symbols
                let segmented_length = dotnet_max_f64(0.0, length - end_length_twice_f) - mid_symbols_length;
                // The number of segments to be created by mid symbols
                let segment_count_raw = dotnet_max_f64(
                    if end_length_f == 0.0 { 1.0 } else { 0.0 },
                    segmented_length / (segment_length_f + mid_symbols_length),
                );
                let lower_segment_count = segment_count_raw.floor() as i32;
                let higher_segment_count = segment_count_raw.ceil() as i32;
                let (lower, higher) = (f64::from(lower_segment_count), f64::from(higher_segment_count));

                if end_length_f > 0.0 {
                    let lower_abs_deviation =
                        (length - lower * segment_length_f - (lower + 1.0) * mid_symbols_length - end_length_twice_f)
                            .abs();
                    let higher_abs_deviation =
                        (length - higher * segment_length_f - (higher + 1.0) * mid_symbols_length - end_length_twice_f)
                            .abs();
                    let segment_count = if lower_abs_deviation >= higher_abs_deviation {
                        higher_segment_count
                    } else {
                        lower_segment_count
                    };

                    if higher_segment_count > 0
                        || length > end_length_twice_f - 0.5 * (segment_length_f + mid_symbols_length)
                    {
                        num_gaps = segment_count + 1;
                    } else {
                        num_gaps = 0;
                    }
                } else {
                    // end_length == 0
                    let lower_segment_deviation =
                        (length - lower * segment_length_f - (lower + 1.0) * mid_symbols_length).abs() / lower;
                    let higher_segment_deviation =
                        (length - higher * segment_length_f - (higher + 1.0) * mid_symbols_length).abs() / higher;
                    let segment_count = if lower_segment_deviation > higher_segment_deviation {
                        higher_segment_count
                    } else {
                        lower_segment_count
                    };
                    num_gaps = segment_count + 1;
                }
            }
            SpacingMethod::OpenMapperDashes => {
                // Taken roughly from LineSymbol::createDashGroups in OpenMapper.
                let num_short_dash =
                    i32::from(first_dash_length < 0.6 * dash_length) + i32::from(last_dash_length < 0.6 * dash_length);
                let number_gaps = f64::from(
                    (path_length + dash_length - first_dash_length - last_dash_length
                        + gap_length * num_short_dash as f32)
                        / (dash_length + gap_length),
                );
                let floor_number_gaps = number_gaps.floor();
                let ceil_number_gaps = number_gaps.ceil();
                let floor_deviation = (f64::from(path_length + gap_length)
                    - (floor_number_gaps + 1.0) * f64::from(dash_length + gap_length))
                    / (floor_number_gaps + 1.0);
                let ceil_deviation = -(f64::from(path_length + gap_length)
                    - (ceil_number_gaps + 1.0) * f64::from(dash_length + gap_length))
                    / (ceil_number_gaps + 1.0);
                num_gaps = (if floor_deviation > ceil_deviation { ceil_number_gaps } else { floor_number_gaps }) as i32;

                let minimum_optimum_length = f64::from(2.0 * (dash_length + gap_length));
                let minimum_optimum_num_dashes =
                    f64::from(num_middle_sec_gaps + 1) * 2.0 - f64::from(num_short_dash) * 0.5;
                let switch_deviation = 0.2 * f64::from(dash_length + gap_length) / f64::from(num_middle_sec_gaps + 1);
                if floor_number_gaps == 0.0
                    && f64::from(path_length) < minimum_optimum_length - minimum_optimum_num_dashes * switch_deviation
                {
                    num_gaps = 0;
                }

                if num_gaps < min_gaps {
                    num_gaps = min_gaps;
                }
            }
        }
    } else {
        num_gaps = 0;
    }

    // Enforce minimum gaps.
    if num_gaps < min_gaps {
        num_gaps = min_gaps;
    }

    // Given the number of gaps, compute the lengths of the dashes. Gaps are always at their nominal length.
    let (actual_dash_length, actual_first_dash_length, actual_last_dash_length): (f32, f32, f32);
    if num_gaps == 0 {
        (actual_dash_length, actual_first_dash_length, actual_last_dash_length) =
            (path_length, path_length, path_length);
    } else if num_gaps == 1 && first_dash_length == 0.0 && last_dash_length == 0.0 {
        (actual_dash_length, actual_first_dash_length, actual_last_dash_length) = (0.0, 0.0, 0.0);
    } else {
        actual_dash_length = (path_length - gap_length * num_gaps as f32)
            / ((num_gaps - 1) as f32 + first_dash_length / dash_length + last_dash_length / dash_length);
        actual_first_dash_length = actual_dash_length * first_dash_length / dash_length;
        actual_last_dash_length = actual_dash_length * last_dash_length / dash_length;
    }
    let actual_gaps = num_gaps;

    if actual_dash_length <= 0.0 {
        // Special case: the path is "all gap".
        return match kind {
            SegmentKind::GapCenters => {
                if num_gaps > 1 {
                    // multiple gaps. Put at either end.
                    (vec![0.0, path_length], 0.0, actual_gaps)
                } else {
                    // in middle of single gap
                    (vec![path_length / 2.0], path_length / 2.0, actual_gaps)
                }
            }
            SegmentKind::GapCentersOffset => (Vec::new(), path_length, actual_gaps),
            SegmentKind::DashAndGapLengths | SegmentKind::GapCentersDecrease => {
                (vec![0.0, path_length, 0.0], 0.0, actual_gaps)
            }
        };
    }

    // A negative count makes an empty array here (the C# array creation would throw).
    let gaps = usize::try_from(num_gaps).unwrap_or(0);
    let mut locations: Vec<f32>;
    let length_at_end: f32;

    match kind {
        SegmentKind::GapCenters => {
            locations = Vec::with_capacity(gaps);
            if num_gaps <= 0 {
                length_at_end = path_length;
            } else {
                length_at_end = actual_last_dash_length + gap_length / 2.0;
                locations.push(actual_first_dash_length + gap_length / 2.0);
                for _ in 1..num_gaps {
                    locations.push(actual_dash_length + gap_length);
                }
            }
        }
        SegmentKind::GapCentersDecrease => {
            locations = Vec::with_capacity(gaps);
            if num_gaps <= 0 {
                length_at_end = path_length;
            } else {
                length_at_end = actual_last_dash_length + gap_length / 2.0;
                locations.push(actual_first_dash_length + gap_length / 2.0);
                if num_gaps > 1 {
                    push_decreasing(
                        &mut locations,
                        decrease_kind,
                        actual_dash_length,
                        gap_length,
                        decrease_limit,
                        num_gaps,
                    );
                }
            }
        }
        SegmentKind::GapCentersOffset => {
            if num_gaps <= 1 {
                locations = Vec::new();
                length_at_end = path_length;
            } else {
                locations = Vec::with_capacity(gaps - 1);
                length_at_end = actual_last_dash_length + gap_length / 2.0 + actual_dash_length + gap_length - offset;
                locations.push(actual_first_dash_length + gap_length / 2.0 + offset);
                for _ in 1..num_gaps - 1 {
                    locations.push(actual_dash_length + gap_length);
                }
            }
        }
        SegmentKind::DashAndGapLengths => {
            locations = Vec::with_capacity(gaps * 2 + 1);

            if num_gaps > 0 {
                // Add first dash (with secondary gaps as appropriate).
                if num_end_sec_gaps > 0 && actual_first_dash_length >= first_dash_length / 2.0 {
                    locations.extend(add_secondary_gaps(
                        actual_first_dash_length,
                        num_end_sec_gaps,
                        length_end_sec_gaps,
                    ));
                } else {
                    locations.push(actual_first_dash_length); // no secondary gaps
                }

                // Add middle dashes and gaps to them (with secondary gaps as appropriate)
                for _ in 1..num_gaps {
                    locations.push(gap_length);

                    if num_middle_sec_gaps > 0 && actual_dash_length >= dash_length / 2.0 {
                        locations.extend(add_secondary_gaps(
                            actual_dash_length,
                            num_middle_sec_gaps,
                            length_middle_sec_gaps,
                        ));
                    } else {
                        locations.push(actual_dash_length);
                    }
                }

                // Add gap to last dash.
                locations.push(gap_length);
            }

            // Add last dash (with secondary gaps as appropriate).
            if num_end_sec_gaps > 0 && actual_last_dash_length >= last_dash_length / 2.0 && num_gaps > 0 {
                locations.extend(add_secondary_gaps(actual_last_dash_length, num_end_sec_gaps, length_end_sec_gaps));
            } else {
                locations.push(actual_last_dash_length);
            }

            length_at_end = locations.last().copied().unwrap_or(0.0);
        }
    }

    (locations, length_at_end, actual_gaps)
}

/// Pushes the locations of the gap centers after the first one, decreasing (the `GapCentersDecrease` part of
/// the segment computation, for more than one gap).
// The C# expression `cur -= (cur - limit * cur)` is kept as written.
#[allow(clippy::misrefactored_assign_op)]
fn push_decreasing(
    locations: &mut Vec<f32>,
    decrease_kind: DecreaseKind,
    actual_dash_length: f32,
    gap_length: f32,
    decrease_limit: f32,
    num_gaps: i32,
) {
    match decrease_kind {
        DecreaseKind::BothEnds => {
            let mut current_dash_length = 2.0 * actual_dash_length / (1.0 + decrease_limit);
            if num_gaps % 2 == 1 {
                let mut dash_delta =
                    (current_dash_length - decrease_limit * current_dash_length) / (num_gaps - 1) as f32;
                current_dash_length *= decrease_limit;

                for i in 1..num_gaps {
                    if i == (num_gaps + 1) / 2 {
                        dash_delta = -dash_delta;
                    }

                    current_dash_length += dash_delta;
                    locations.push(current_dash_length + gap_length);
                    current_dash_length += dash_delta;
                }
            } else {
                let mut dash_delta;
                if num_gaps == 2 {
                    dash_delta = 0.0;
                } else {
                    dash_delta = current_dash_length
                        * (((1.0 - (1.0 - decrease_limit) / num_gaps as f32) - decrease_limit) / (num_gaps - 2) as f32);
                    current_dash_length *= decrease_limit;
                }

                for i in 1..num_gaps {
                    if i != num_gaps / 2 {
                        current_dash_length += dash_delta;
                    }
                    locations.push(current_dash_length + gap_length);

                    if i == num_gaps / 2 {
                        dash_delta = -dash_delta;
                    } else {
                        current_dash_length += dash_delta;
                    }
                }
            }
        }
        DecreaseKind::LargeToSmall => {
            let mut current_dash_length = 2.0 * actual_dash_length / (1.0 + decrease_limit);
            let dash_delta =
                -(current_dash_length - decrease_limit * current_dash_length) / ((num_gaps - 1) * 2) as f32;

            for _ in 1..num_gaps {
                current_dash_length += dash_delta;
                locations.push(current_dash_length + gap_length);
                current_dash_length += dash_delta;
            }
        }
        DecreaseKind::SmallToLarge => {
            let mut current_dash_length = 2.0 * actual_dash_length / (1.0 + decrease_limit);
            let dash_delta = (current_dash_length - decrease_limit * current_dash_length) / ((num_gaps - 1) * 2) as f32;
            current_dash_length -= current_dash_length - decrease_limit * current_dash_length;

            for _ in 1..num_gaps {
                current_dash_length += dash_delta;
                locations.push(current_dash_length + gap_length);
                current_dash_length += dash_delta;
            }
        }
        // Not reached: a segment without decrease is laid out as plain gap centers.
        DecreaseKind::None => {}
    }
}

/// Splits a dash by secondary gaps: dash, gap, dash, ... lengths, or the dash alone when the gaps do not fit
/// (`AddSecondaryGaps`, `internal` in C#).
pub(crate) fn add_secondary_gaps(dash_length: f32, count_gaps: i32, gap_length: f32) -> Vec<f32> {
    if dash_length > count_gaps as f32 * gap_length {
        // we can create the secondary gaps.
        let count = usize::try_from(count_gaps).unwrap_or(0);
        let mut new_distances = vec![0.0f32; count * 2 + 1];
        let new_dash_length = (dash_length - count_gaps as f32 * gap_length) / (count_gaps + 1) as f32;
        new_distances[0] = new_dash_length;
        for k in 0..count {
            new_distances[k * 2 + 1] = gap_length;
            new_distances[k * 2 + 2] = new_dash_length;
        }
        new_distances
    } else {
        // not room for the new gaps.
        vec![dash_length]
    }
}

/// Removes the zero-length gaps of dash and gap lengths, joining the dashes around them (`RemoveZeroGaps`).
/// As in C#, nothing is removed unless a gap other than the last one is zero; then the last gap is removed too
/// when it is zero.
pub(crate) fn remove_zero_gaps(distances_and_gaps: Vec<f32>) -> Vec<f32> {
    let len = distances_and_gaps.len() as i64;
    let mut has_zero_length_gaps = false;
    let mut i = 1i64;
    while i < len - 2 {
        if distances_and_gaps[i as usize] == 0.0 {
            has_zero_length_gaps = true;
        }
        i += 2;
    }

    if !has_zero_length_gaps {
        return distances_and_gaps; // no gaps to remove.
    }

    // Remove gaps and coellesce distances.
    let mut list = distances_and_gaps;
    let mut i = len - 2;
    while i >= 1 {
        let iu = i as usize;
        if list[iu] == 0.0 {
            list[iu - 1] += list[iu + 1];
            list.remove(iu + 1);
            list.remove(iu);
        }
        i -= 2;
    }
    list
}

/// The spacing of the dash centers from dash and gap lengths (`ComputeDashCenters`). On a closed path the first
/// and last dashes are one dash, with one center.
pub(crate) fn compute_dash_centers(distances_and_gaps: &[f32], closed: bool) -> Vec<f32> {
    let n = distances_and_gaps.len();
    // Special case -- one dash.
    if n == 1 {
        return vec![distances_and_gaps[0] / 2.0];
    }
    // No dash at all (an index exception in C#; not reached, a path always has a segment).
    let (Some(&first), Some(&last)) = (distances_and_gaps.first(), distances_and_gaps.last()) else {
        return Vec::new();
    };

    let mut dash_centers: Vec<f32> = Vec::with_capacity(n / 2);

    // First dash is special.
    let first_pos: Option<f32> =
        if closed { if first >= last { Some(first - (first + last) / 2.0) } else { None } } else { Some(first / 2.0) };

    if let Some(pos) = first_pos {
        dash_centers.push(pos);
    }
    let mut len = first - first_pos.unwrap_or(0.0);

    // Do the other dashes. "len" is the amount of the previous dash still to be used.
    for i in 1..n.div_ceil(2) {
        let gap_index = i * 2 - 1;
        let dash_length = distances_and_gaps[gap_index + 1];
        let gap_length = distances_and_gaps[gap_index];
        if dash_length > 0.0 {
            if closed && i == (n - 1) / 2 {
                if first < last {
                    dash_centers.push(len + gap_length + (first + last) / 2.0);
                }
            } else {
                dash_centers.push(len + gap_length + dash_length / 2.0);
                len = dash_length / 2.0;
            }
        } else {
            len += dash_length + gap_length;
        }
    }

    dash_centers
}

/// The size factor of the glyph at an index of the distances, from the ranges of decreasing glyphs and the
/// final decrease (`ComputeDecreaseFactor`).
pub(crate) fn compute_decrease_factor(index: i32, ranges: &DecreaseRanges, decrease_limit: f32) -> f32 {
    if index >= ranges.start_both && index - ranges.start_both < ranges.count_both {
        let i = index - ranges.start_both;
        if ranges.count_both <= 2 {
            decrease_limit
        } else {
            let half = (ranges.count_both - 1) as f32 / 2.0;
            1.0 - ((i as f32 - half).abs() * (1.0 - decrease_limit) / half)
        }
    } else if index >= ranges.start_large_to_small && index - ranges.start_large_to_small < ranges.count_large_to_small
    {
        let i = index - ranges.start_large_to_small;
        if i == 0 { 1.0 } else { 1.0 - (i as f32 * (1.0 - decrease_limit) / (ranges.count_large_to_small - 1) as f32) }
    } else if index >= ranges.start_small_to_large && index - ranges.start_small_to_large < ranges.count_small_to_large
    {
        let mut i = index - ranges.start_small_to_large;
        i = ranges.count_small_to_large - 1 - i;
        if i == 0 { 1.0 } else { 1.0 - (i as f32 * (1.0 - decrease_limit) / (ranges.count_small_to_large - 1) as f32) }
    } else {
        1.0
    }
}
