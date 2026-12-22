//! The data functions of `PurplePenCore/Util.cs` that do not need the application version
//! resources, the settings or file dialogs.
//!
//! Culture: the C# functions that read the thread's culture take it as an explicit argument here (the name of the
//! culture for [`is_current_culture_metric`], the metric flag for [`get_distance_text`]); numbers are written
//! with the invariant culture (decimal point).
//!
//! Not ported, and why: `CloneArrayAndElements`, `CloneDictionary`, `CopyDictionary`, `Swap` and `ArrayHashCode`
//! (Rust has `Clone`, `std::mem::swap` and `Hash`); `GetDistanceValue` and `GetDistanceFromValue` (they use
//! `System.Decimal`; to be ported with the first caller); `CurrentLangName` (UI culture); `GetFileInAppDirectory`
//! (application path); `GetTextEffects` (drawing enumeration, phase 3); `IsPrerelease`, `PrereleaseModifier` and `PrettyVersionString` (need `VersionNumber`
//! and the `MiscText` resources, batch 2B).

use crate::errors::MapUsageException;
use crate::event_db::{ControlPoint, ControlPointKind, Course, EventDB};
use crate::geometry::PointF;
use crate::graphics_target::GraphicsBitmapFormat;
use crate::misc_text;
use crate::object_store::{Id, ObjectStoreError};
use crate::sym_path::SymPath;
use crate::xml_output::XmlTextWriter;
use pp_dotnet::culture;
use pp_dotnet::custom_format;
use pp_dotnet::error::DotNetError;
use std::sync::OnceLock;

/// Gets a bit from a `uint`. The bit number is interpreted modulo 32 (`GetBit`).
pub fn get_bit(u: u32, bit_number: i32) -> bool {
    (u & (1u32 << (bit_number & 0x1F))) != 0
}

/// Sets or clears a bit of a `uint`. The bit number is interpreted modulo 32 (`SetBit`).
pub fn set_bit(u: u32, bit_number: i32, new_value: bool) -> u32 {
    if new_value { u | (1u32 << (bit_number & 0x1F)) } else { u & !(1u32 << (bit_number & 0x1F)) }
}

/// Are two optional arrays equal? Two missing arrays are equal; a missing and a present array are not
/// (`ArrayEquals`).
pub fn array_equals<T: PartialEq>(a1: Option<&[T]>, a2: Option<&[T]>) -> bool {
    match (a1, a2) {
        (None, None) => true,
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Are two optional arrays equal? Same result as [`array_equals`] (`EqualArrays`).
pub fn equal_arrays<T: PartialEq>(a1: Option<&[T]>, a2: Option<&[T]>) -> bool {
    array_equals(a1, a2)
}

/// Removes a suffix from a string, with the white space around the string and before the suffix removed too;
/// returns the string itself when there is no such suffix (`RemoveSuffix`). A missing string stays missing.
pub fn remove_suffix(s: Option<&str>, suffix: &str) -> Option<String> {
    let s = s?;
    let trimmed = s.trim();
    if let Some(stripped) = trimmed.strip_suffix(suffix) {
        Some(stripped.trim().to_string())
    } else {
        Some(s.to_string())
    }
}

/// Removes a `m` or ` m` suffix from a string; returns the string itself when there is none
/// (`RemoveMeterSuffix`).
pub fn remove_meter_suffix(s: Option<&str>) -> Option<String> {
    remove_suffix(s, "m")
}

/// The factorial of `n` as a `long`, with the wrap-around of unchecked C# arithmetic (`Factorial`).
pub fn factorial(n: i32) -> i64 {
    let mut result: i64 = 1;
    for i in 2..=n {
        result = result.wrapping_mul(i64::from(i));
    }
    result
}

/// Is the text a non-negative integer of ASCII digits that fits in an `int`? (`IsInteger`: `int.TryParse` with
/// `NumberStyles.None`.)
pub fn is_integer(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<i32>().is_ok()
}

/// Compares two codes and sorts them: a missing code first, then integers in integer order before strings in
/// culture order (`CompareCodes`). Returns -1, 0 or 1. The string order is that of [`culture::compare_strings`].
pub fn compare_codes(code1: Option<&str>, code2: Option<&str>) -> i32 {
    let (code1, code2) = match (code1, code2) {
        (None, None) => return 0,
        (None, Some(_)) => return -1,
        (Some(_), None) => return 1,
        (Some(a), Some(b)) => (a, b),
    };
    let is_int1 = is_integer(code1);
    let is_int2 = is_integer(code2);
    match (is_int1, is_int2) {
        (true, false) => -1,
        (false, true) => 1,
        (true, true) => {
            let a = code1.parse::<i32>().unwrap_or(0);
            let b = code2.parse::<i32>().unwrap_or(0);
            match a.cmp(&b) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            }
        }
        (false, false) => culture::compare_strings(code1, code2),
    }
}

/// Does the culture use the metric system? Based on the region of the culture name, like
/// `new RegionInfo(CultureInfo.CurrentCulture.Name).IsMetric` (`IsCurrentCultureMetric`). A culture name
/// without a region (such as the empty name of the invariant culture) is an `ArgumentException`.
pub fn is_current_culture_metric(culture_name: &str) -> Result<bool, DotNetError> {
    culture::is_culture_metric(culture_name)
}

/// Text describing a distance given in hundredths of an inch: millimetres without decimals in metric regions
/// (`25mm`), inches with up to two decimals otherwise (`1"`) (`GetDistanceText`). `metric` comes from
/// [`is_current_culture_metric`].
pub fn get_distance_text(distance: i32, add_units: bool, metric: bool) -> String {
    let mut result;
    if metric {
        result = custom_format::format_f64(f64::from(distance) * 25.4 / 100.0, 0, 0);
        if add_units {
            result.push_str("mm");
        }
    } else {
        result = custom_format::format_f64(f64::from(distance) / 100.0, 0, 2);
        if add_units {
            result.push('"');
        }
    }
    result
}

/// Text describing a paper size: its name and its width and height as distances, for example
/// `Letter (8.5" x 11")` (`GetPaperSizeText`, phase 4 batch 4.1). The sizes are rounded to whole hundredths of an
/// inch as `(int)Math.Round` (to even); `metric` comes from [`is_current_culture_metric`].
pub fn get_paper_size_text(paper_size: &crate::printing_abstractions::PrintingPaperSize, metric: bool) -> String {
    let size = paper_size.size_in_hundredths();
    let width = f64::from(size.width).round_ties_even() as i32;
    let height = f64::from(size.height).round_ties_even() as i32;
    format!(
        "{} ({} x {})",
        paper_size.name(),
        get_distance_text(width, true, metric),
        get_distance_text(height, true, metric)
    )
}

/// `Math.Round(value, digits, MidpointRounding.AwayFromZero)` as implemented by .NET Core: the value is scaled by
/// a power of ten, the fraction is rounded away from zero at one half, and the value is scaled back. `digits`
/// must be 0 to 15 (`ArgumentOutOfRangeException` otherwise).
pub fn math_round_away_from_zero(value: f64, digits: i32) -> Result<f64, DotNetError> {
    const POWER10: [f64; 16] = [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15];
    let index = usize::try_from(digits).ok().filter(|&d| d < POWER10.len());
    let Some(index) = index else {
        return Err(DotNetError::Argument("Rounding digits must be between 0 and 15, inclusive.".to_string()));
    };
    let mut value = value;
    if value.abs() < 1e16 {
        let power10 = POWER10[index];
        value *= power10;
        let fraction = value.fract();
        value = value.trunc();
        if fraction.abs() >= 0.5 {
            value += if fraction > 0.0 {
                1.0
            } else if fraction < 0.0 {
                -1.0
            } else {
                0.0
            };
        }
        value /= power10;
    }
    Ok(value)
}

/// Text for a length range in kilometres, with the given decimals, collapsing to one value when both ends print
/// the same; the decimal separator is `separator` (`GetLengthInKm` with the culture's separator).
pub fn get_length_in_km_with_separator(
    min_len_in_meters: f32,
    max_len_in_meters: f32,
    decimal_places: i32,
    add_km_suffix: bool,
    separator: &str,
) -> Result<String, DotNetError> {
    let min = math_round_away_from_zero(f64::from(min_len_in_meters) / 1000.0, decimal_places)?;
    let max = math_round_away_from_zero(f64::from(max_len_in_meters) / 1000.0, decimal_places)?;
    let places = usize::try_from(decimal_places).unwrap_or(0);
    let min_str = custom_format::format_f64(min, places, places).replace('.', separator);
    let max_str = custom_format::format_f64(max, places, places).replace('.', separator);
    let suffix = if add_km_suffix { " km" } else { "" };
    if min_str == max_str {
        Ok(format!("{min_str}{suffix}"))
    } else {
        Ok(format!("{min_str}\u{2013}{max_str}{suffix}"))
    }
}

/// The decimal separator of the numbers shown or printed, set once when the program starts.
static DISPLAY_DECIMAL_SEPARATOR: OnceLock<&'static str> = OnceLock::new();

/// Sets the decimal separator of the numbers shown or printed (the `CurrentCulture` of the C#). It is set once, when
/// the program starts: later calls change nothing. The files of data never use it.
pub fn set_display_decimal_separator(separator: &'static str) {
    // A separator already set stays.
    let _ = DISPLAY_DECIMAL_SEPARATOR.set(separator);
}

/// The decimal separator of the numbers shown or printed: `.` unless the program has set another one.
pub fn display_decimal_separator() -> &'static str {
    DISPLAY_DECIMAL_SEPARATOR.get().copied().unwrap_or(".")
}

/// A number written with `.` for the decimals and `,` between the thousands, as it is shown or printed. With a decimal
/// comma the thousands are apart by a no-break space, as in pt-PT (an approximation for the other cultures).
pub fn display_number(number: &str) -> String {
    match display_decimal_separator() {
        "." => number.to_string(),
        separator => number.replace(',', "\u{A0}").replace('.', separator),
    }
}

/// Text for a length range in kilometres with the decimal separator of the numbers shown (`GetLengthInKm`).
pub fn get_length_in_km(
    min_len_in_meters: f32,
    max_len_in_meters: f32,
    decimal_places: i32,
    add_km_suffix: bool,
) -> Result<String, DotNetError> {
    get_length_in_km_with_separator(
        min_len_in_meters,
        max_len_in_meters,
        decimal_places,
        add_km_suffix,
        display_decimal_separator(),
    )
}

/// One number, or the range `n1` en dash `n2` when they differ (`RangeIfNeeded`).
pub fn range_if_needed(n1: i32, n2: i32) -> String {
    if n1 == n2 { n1.to_string() } else { format!("{n1}\u{2013}{n2}") }
}

/// The name of an image format as written in the .ppen file (`ImageFormatText`).
pub fn image_format_text(image_format: GraphicsBitmapFormat) -> &'static str {
    match image_format {
        GraphicsBitmapFormat::Bmp => "bmp",
        GraphicsBitmapFormat::Gif => "gif",
        GraphicsBitmapFormat::Jpeg => "jpeg",
        GraphicsBitmapFormat::Png => "png",
        GraphicsBitmapFormat::Tiff => "tiff",
        _ => "unknown",
    }
}

/// The relative name of a file, if the writer writes to a file, relative to that file; otherwise the file
/// name unchanged (`GetRelativeFileName(XmlTextWriter, file)`).
pub fn get_relative_file_name_for_writer(xmlwriter: &XmlTextWriter, file: &str) -> String {
    match xmlwriter.base_file_name() {
        Some(xml_file_name) => get_relative_file_name(xml_file_name, file),
        None => file.to_string(),
    }
}

/// The relative name, if possible, of one file relative to the folder of another
/// (`GetRelativeFileName(relativeTo, file)`, the `Path.GetRelativePath` branch). Windows path rules: both `\` and
/// `/` separate, drive letters and names compare without regard to case, and a file on another drive is returned
/// unchanged. The result uses `\`.
pub fn get_relative_file_name(relative_to: &str, file: &str) -> String {
    let Some(directory) = windows_directory_name(relative_to) else {
        return file.to_string();
    };
    windows_relative_path(&directory, file).unwrap_or_else(|| file.to_string())
}

/// `Path.GetDirectoryName` with Windows rules: everything before the last separator; `None` for a root or an
/// empty path; the empty string when there is no directory part.
fn windows_directory_name(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let (root_len, _) = windows_root(path);
    let last = path.rfind(['\\', '/']);
    match last {
        Some(index) if index + 1 > root_len => Some(path[..index].to_string()),
        Some(index) if index + 1 == root_len && index + 1 == path.len() => None,
        Some(index) => Some(path[..=index].to_string()),
        None if root_len == path.len() => None,
        None => Some(String::new()),
    }
}

/// Length of the root of a Windows path (`c:`, `c:\`, `\\server\share`, `\`) and a normalized form of the root
/// (lower case, `\` separators); a length of 0 for a relative path.
fn windows_root(path: &str) -> (usize, String) {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let mut len = 2;
        if bytes.len() > 2 && (bytes[2] == b'\\' || bytes[2] == b'/') {
            len = 3;
        }
        return (len, path[..2].to_lowercase());
    }
    if bytes.len() >= 2 && (bytes[0] == b'\\' || bytes[0] == b'/') && (bytes[1] == b'\\' || bytes[1] == b'/') {
        // UNC: \\server\share
        let rest = &path[2..];
        let mut parts = rest.splitn(3, ['\\', '/']);
        let server = parts.next().unwrap_or("");
        let share = parts.next().unwrap_or("");
        let len =
            2 + server.len() + if parts.clone().next().is_some() || !share.is_empty() { 1 + share.len() } else { 0 };
        return (len.min(path.len()), format!("\\\\{server}\\{share}").to_lowercase());
    }
    if bytes.first().is_some_and(|&b| b == b'\\' || b == b'/') {
        return (1, "\\".to_string());
    }
    (0, String::new())
}

/// The path split into root and normalized segments (`.` and `..` resolved), made absolute with the current
/// directory when it is relative.
fn windows_full_path(path: &str) -> Option<(String, Vec<String>)> {
    let (mut root_len, mut root) = windows_root(path);
    let mut text = path.to_string();
    if root_len == 0 {
        let cwd = std::env::current_dir().ok()?.to_string_lossy().into_owned();
        text = format!("{}\\{}", cwd.trim_end_matches(['\\', '/']), path);
        (root_len, root) = windows_root(&text);
        if root_len == 0 {
            return None;
        }
    }
    let mut segments: Vec<String> = Vec::new();
    for part in text[root_len..].split(['\\', '/']) {
        match part {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other.to_string()),
        }
    }
    Some((root, segments))
}

/// `Path.GetRelativePath(relativeTo, path)` with Windows rules, `None` when the paths cannot be resolved.
fn windows_relative_path(relative_to: &str, path: &str) -> Option<String> {
    if relative_to.is_empty() {
        return None;
    }
    let (root_a, segments_a) = windows_full_path(relative_to)?;
    let (root_b, segments_b) = windows_full_path(path)?;
    if root_a != root_b {
        // Different drives: the full path of `path`.
        let (root_len, _) = windows_root(path);
        let original_root = if root_len > 0 { path[..root_len].replace('/', "\\") } else { String::new() };
        let mut full = original_root;
        if !full.ends_with('\\') && !segments_b.is_empty() {
            full.push('\\');
        }
        full.push_str(&segments_b.join("\\"));
        return Some(full);
    }
    let common = segments_a.iter().zip(&segments_b).take_while(|(a, b)| a.to_lowercase() == b.to_lowercase()).count();
    let mut parts: Vec<&str> = std::iter::repeat_n("..", segments_a.len() - common).collect();
    for segment in &segments_b[common..] {
        parts.push(segment);
    }
    if parts.is_empty() { Some(".".to_string()) } else { Some(parts.join("\\")) }
}

/// Replaces the characters that are not allowed in a Windows file or path name by underscores
/// (`FilterInvalidPathChars`).
pub fn filter_invalid_path_chars(path: &str) -> String {
    path.chars()
        .map(
            |c| {
                if matches!(c, '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' | '/') || (c as u32) < 32 {
                    '_'
                } else {
                    c
                }
            },
        )
        .collect()
}

/// Adds a new bend to an array of points that defines a path, at the place where it fits best: after the
/// segment nearest to the new point. The old array may be missing or empty (`AddPointToArray`). An old array of
/// one point is an error (a path needs two points), as in C#.
pub fn add_point_to_array(old_points: Option<&[PointF]>, new_point: PointF) -> Result<Vec<PointF>, MapUsageException> {
    match old_points {
        None | Some([]) => Ok(vec![new_point]),
        Some(old_points) => {
            // Find the closest point on the path, and the segment it lies on.
            let path = SymPath::new(old_points)?;
            let (_, closest_point) = path.distance_from_point(new_point);
            let (_, segment_end) = path.find_segment_with_point(closest_point, 0.01);
            let index = usize::try_from(segment_end).map_err(|_| MapUsageException::new("Index was out of range."))?;
            let mut list = old_points.to_vec();
            list.insert(index, new_point);
            Ok(list)
        }
    }
}

/// A copy of the array without the points equal to `point_to_remove` (`RemovePointFromArray`).
pub fn remove_point_from_array(points: &[PointF], point_to_remove: PointF) -> Vec<PointF> {
    points.iter().copied().filter(|pt| *pt != point_to_remove).collect()
}

/// A version number of two to four components (`System.Version`). A missing build or revision is -1, which sorts
/// before any present value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// The major component.
    pub major: i32,
    /// The minor component.
    pub minor: i32,
    /// The build component, -1 when absent.
    pub build: i32,
    /// The revision component, -1 when absent.
    pub revision: i32,
}

impl Version {
    /// Parses `major.minor[.build[.revision]]` with non-negative integers (`Version.TryParse`).
    pub fn try_parse(text: &str) -> Option<Version> {
        let parts: Vec<&str> = text.split('.').collect();
        if !(2..=4).contains(&parts.len()) {
            return None;
        }
        let mut values = [-1i32; 4];
        for (i, part) in parts.iter().enumerate() {
            let part = part.trim();
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            values[i] = part.parse::<i32>().ok()?;
        }
        Some(Version { major: values[0], minor: values[1], build: values[2], revision: values[3] })
    }
}

/// Compares version strings: -1 if `s1` < `s2`, 1 if `s1` > `s2`, else 0. Returns 0 if one or both do not parse
/// (`CompareVersionStrings`).
pub fn compare_version_strings(s1: &str, s2: &str) -> i32 {
    match (Version::try_parse(s1), Version::try_parse(s2)) {
        (Some(v1), Some(v2)) => match v1.cmp(&v2) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        },
        _ => 0,
    }
}

/// True when all components but the last are the same; false if one or both do not parse
/// (`SameExceptRevision`).
pub fn same_except_revision(s1: &str, s2: &str) -> bool {
    match (Version::try_parse(s1), Version::try_parse(s2)) {
        (Some(v1), Some(v2)) => v1.major == v2.major && v1.minor == v2.minor && v1.build == v2.build,
        _ => false,
    }
}

/// `Path.GetFullPath`: the absolute form of a path, relative to the current directory, with `.` and `..`
/// resolved. A path that cannot be made absolute is returned unchanged.
///
/// `std::path::absolute` resolves `..` only on Windows; elsewhere the components are folded here, without looking at
/// the disk, as .NET does on Linux and macOS (a `..` at the root stays at the root).
pub fn get_full_path(path: &str) -> String {
    use std::path::{Component, PathBuf};
    let Ok(absolute) = std::path::absolute(path) else { return path.to_string() };
    let mut folded = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if folded.parent().is_some() {
                    folded.pop();
                }
            }
            other => folded.push(other),
        }
    }
    let mut text = folded.to_string_lossy().into_owned();
    // A final separator is kept, as by .NET.
    let ends_with_separator = absolute.as_os_str().to_string_lossy().ends_with(std::path::is_separator);
    if ends_with_separator && !text.ends_with(std::path::is_separator) {
        text.push(std::path::MAIN_SEPARATOR);
    }
    text
}

/// How long the name of a control point is (`Util.NameStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NameStyle {
    /// The long name, such as `Control 31` or `Mandatory crossing point`.
    Long,
    /// The medium name, such as `31` or `Crossing`.
    Medium,
    /// The short name, such as `31` or `C`.
    Short,
}

/// The text name of a control point (`Util.ControlPointName`). The texts are those of the neutral language
/// ([`crate::misc_text`]).
pub fn control_point_name(
    event_db: &EventDB,
    control_id: Id<ControlPoint>,
    style: NameStyle,
) -> Result<String, ObjectStoreError> {
    let control = event_db.get_control(control_id)?;
    let by_style = |long: &str, medium: &str, short: &str| match style {
        NameStyle::Long => long.to_string(),
        NameStyle::Medium => medium.to_string(),
        NameStyle::Short => short.to_string(),
    };
    Ok(match control.kind {
        ControlPointKind::Normal => {
            let code = control.code.as_deref().unwrap_or("");
            if style == NameStyle::Long { misc_text::CONTROL_CODE().replace("{0}", code) } else { code.to_string() }
        }
        ControlPointKind::Start => by_style(misc_text::START(), misc_text::START(), misc_text::START_SHORT()),
        ControlPointKind::Finish => by_style(misc_text::FINISH(), misc_text::FINISH(), misc_text::FINISH_SHORT()),
        ControlPointKind::CrossingPoint => by_style(
            misc_text::MAND_CROSSING_LONG(),
            misc_text::MAND_CROSSING_MEDIUM(),
            misc_text::MAND_CROSSING_SHORT(),
        ),
        ControlPointKind::MapExchange => {
            by_style(misc_text::MAP_EXCHANGE_LONG(), misc_text::MAP_EXCHANGE_MEDIUM(), misc_text::MAP_EXCHANGE_SHORT())
        }
        ControlPointKind::MapIssue => {
            by_style(misc_text::MAP_ISSUE_LONG(), misc_text::MAP_ISSUE_MEDIUM(), misc_text::MAP_ISSUE_SHORT())
        }
        ControlPointKind::None => String::new(),
    })
}

/// The text name of a course (`Util.CourseName`).
pub fn course_name(event_db: &EventDB, course_id: Id<Course>) -> Result<String, ObjectStoreError> {
    Ok(event_db.get_course(course_id)?.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(windows))]
    #[test]
    fn get_full_path_folds_dots_as_dotnet() {
        assert_eq!(get_full_path("/a/b/../c/./d.ppen"), "/a/c/d.ppen");
        assert_eq!(get_full_path("/a/x/y/../../b/m.ocd"), "/a/b/m.ocd");
        assert_eq!(get_full_path("/../a"), "/a");
        assert_eq!(get_full_path("/a/b/"), "/a/b/");
        assert_eq!(get_full_path("/a/b/.."), "/a");
    }

    #[cfg(windows)]
    #[test]
    fn get_full_path_folds_dots_as_dotnet() {
        assert_eq!(get_full_path(r"C:\a\b\..\c\.\d.ppen"), r"C:\a\c\d.ppen");
    }

    /// `GetBit` and `SetBit` of `UtilTests`.
    #[test]
    fn bits() {
        let u = 0x7F45_1201u32;
        assert!(get_bit(u, 0) && get_bit(u, 32) && get_bit(u, 64));
        assert!(!get_bit(u, 1) && !get_bit(u, 33) && !get_bit(u, -31));
        assert!(get_bit(u, 18) && get_bit(u, 32 + 18) && get_bit(u, 18 - 32));
        assert_eq!(set_bit(u, 0, false), 0x7F45_1200);
        assert_eq!(set_bit(u, 32, true), 0x7F45_1201);
        assert_eq!(set_bit(u, 1, true), 0x7F45_1203);
        assert_eq!(set_bit(u, -31, true), 0x7F45_1203);
        assert_eq!(set_bit(u, 27, false), 0x7745_1201);
        assert_eq!(set_bit(u, 27 - 32, false), 0x7745_1201);
        assert_eq!(set_bit(u, 27 + 32, true), 0x7F45_1201);
    }

    /// `RemoveMeterSuffix`, `IsInteger`, `CompareCodes`.
    #[test]
    fn strings_and_codes() {
        assert_eq!(remove_meter_suffix(None), None);
        assert_eq!(remove_meter_suffix(Some("")).as_deref(), Some(""));
        assert_eq!(remove_meter_suffix(Some("foo")).as_deref(), Some("foo"));
        for s in ["5", "5m", "5 m", "5m ", "5 m "] {
            assert_eq!(remove_meter_suffix(Some(s)).as_deref(), Some("5"), "{s:?}");
        }
        assert!(is_integer("35") && is_integer("100"));
        assert!(
            !is_integer("-20")
                && !is_integer("4.5")
                && !is_integer("GO")
                && !is_integer("")
                && !is_integer("99999999999")
        );
        assert_eq!(compare_codes(None, None), 0);
        assert_eq!(compare_codes(None, Some("5")), -1);
        assert_eq!(compare_codes(Some("GO"), None), 1);
        assert_eq!(compare_codes(Some("78"), Some("135")), -1);
        assert_eq!(compare_codes(Some("78"), Some("78")), 0);
        assert_eq!(compare_codes(Some("135"), Some("HI")), -1);
        assert_eq!(compare_codes(Some("0V"), Some("23")), 1);
        assert_eq!(compare_codes(Some("HI"), Some("X")), -1);
        assert_eq!(compare_codes(Some("HI"), Some("HI")), 0);
        assert_eq!(compare_codes(Some("HI"), Some("ab")), 1);
    }

    /// `AddPointToArray` and `RemovePointFromArray` of `UtilTests`.
    #[test]
    fn point_arrays() {
        let p = PointF::new;
        let array = vec![p(3.0, 7.0), p(11.0, 2.0), p(0.0, -7.0), p(-12.0, -3.0), p(4.0, 6.0)];
        let array = add_point_to_array(Some(&array), p(-5.0, 5.0)).unwrap();
        let array = add_point_to_array(Some(&array), p(-4.0, -2.0)).unwrap();
        let array = add_point_to_array(Some(&array), p(12.0, -1.0)).unwrap();
        assert_eq!(
            array,
            vec![
                p(3.0, 7.0),
                p(11.0, 2.0),
                p(12.0, -1.0),
                p(0.0, -7.0),
                p(-4.0, -2.0),
                p(-12.0, -3.0),
                p(-5.0, 5.0),
                p(4.0, 6.0)
            ]
        );
        assert_eq!(add_point_to_array(None, p(1.0, 2.0)).unwrap(), vec![p(1.0, 2.0)]);
        assert_eq!(add_point_to_array(Some(&[]), p(1.0, 2.0)).unwrap(), vec![p(1.0, 2.0)]);
        assert!(add_point_to_array(Some(&[p(0.0, 0.0)]), p(1.0, 2.0)).is_err());

        let array = vec![p(3.0, 7.0), p(11.0, 2.0), p(0.0, -7.0), p(-12.0, -3.0), p(4.0, 6.0)];
        let array = remove_point_from_array(&array, p(0.0, -7.0));
        let array = remove_point_from_array(&array, p(3.0, 7.0));
        let array = remove_point_from_array(&array, p(4.0, 6.0));
        assert_eq!(array, vec![p(11.0, 2.0), p(-12.0, -3.0)]);
    }

    /// `GetRelativeFileName` of `UtilTests` and the writer variant.
    #[test]
    fn relative_file_names() {
        assert_eq!(get_relative_file_name(r"c:\hello there\hi\bar.xml", r"c:\hello there\hi\foo.xml"), "foo.xml");
        assert_eq!(
            get_relative_file_name(r"c:\hello there\hi\bar.xml", r"c:\hello there\hi\map files\foo.xml"),
            r"map files\foo.xml"
        );
        assert_eq!(
            get_relative_file_name(r"c:\glop\hi\bar.xml", r"c:\hello there\hi\map files\foo.xml"),
            r"..\..\hello there\hi\map files\foo.xml"
        );
        assert_eq!(
            get_relative_file_name(r"c:\glop\hi\bar.xml", r"d:\hello there\hi\map files\foo.xml"),
            r"d:\hello there\hi\map files\foo.xml"
        );
        assert_eq!(
            get_relative_file_name(r"c:\hello there\hi\foo.xml", r"c:\hello there\hi\map files\foo.xml"),
            r"map files\foo.xml"
        );
        assert_eq!(
            get_relative_file_name(r"C:\Hello There\hi\foo.xml", r"c:/hello there/hi/x/../foo.ocad"),
            "foo.ocad"
        );
        assert_eq!(get_relative_file_name("foo.xml", r"c:\a\b.ocad"), r"c:\a\b.ocad");

        let writer = XmlTextWriter::for_file(r"c:\maps\event\out.xml");
        assert_eq!(get_relative_file_name_for_writer(&writer, r"c:\maps\event\foo.ocad"), "foo.ocad");
        assert_eq!(
            get_relative_file_name_for_writer(&writer, r"c:\maps\event\map files\foo.ocad"),
            r"map files\foo.ocad"
        );
        assert_eq!(get_relative_file_name_for_writer(&writer, r"x:\hello there\foo.xml"), r"x:\hello there\foo.xml");
        let string_writer = XmlTextWriter::new("utf-16");
        assert_eq!(get_relative_file_name_for_writer(&string_writer, r"c:\maps\foo.ocad"), r"c:\maps\foo.ocad");
    }

    /// `FilterInvalidPathChars`, `RangeIfNeeded`, `ImageFormatText`, `Factorial`, arrays.
    #[test]
    fn small_functions() {
        assert_eq!(filter_invalid_path_chars("baz.txt"), "baz.txt");
        assert_eq!(filter_invalid_path_chars("foo&bar"), "foo&bar");
        assert_eq!(filter_invalid_path_chars(r"foo/bar\baz"), "foo_bar_baz");
        assert_eq!(filter_invalid_path_chars("foo<bar|baz>"), "foo_bar_baz_");
        assert_eq!(range_if_needed(3, 3), "3");
        assert_eq!(range_if_needed(3, 7), "3\u{2013}7");
        assert_eq!(image_format_text(GraphicsBitmapFormat::Jpeg), "jpeg");
        assert_eq!(image_format_text(GraphicsBitmapFormat::WebP), "unknown");
        assert_eq!(factorial(5), 120);
        assert_eq!(factorial(0), 1);
        assert_eq!(factorial(25), 7_034_535_277_573_963_776);
        assert!(array_equals(Some(&[1, 2][..]), Some(&[1, 2][..])) && array_equals::<i32>(None, None));
        assert!(!array_equals(Some(&[1][..]), None) && !equal_arrays(Some(&[1][..]), Some(&[2][..])));
    }

    /// `CompareVersionString` of `UtilTests`.
    #[test]
    fn version_strings() {
        assert_eq!(compare_version_strings("1.0.4.2", "1.0.3.4"), 1);
        assert_eq!(compare_version_strings("1.4.2", "1.4.2.1"), -1);
        assert_eq!(compare_version_strings("1.4.2", "2.1.2.1"), -1);
        assert_eq!(compare_version_strings("0.0.4.2", "2.0"), -1);
        assert_eq!(compare_version_strings("0.0.4.2", "0.0.4.2"), 0);
        assert_eq!(compare_version_strings("0.0.3.1", "foobar"), 0);
        assert_eq!(compare_version_strings("zapf", "1.1.2.3"), 0);
        assert!(same_except_revision("1.2.3.4", "1.2.3.9"));
        assert!(!same_except_revision("1.2.3.4", "1.2.4.4") && !same_except_revision("1.2.3.4", "x"));
        assert_eq!(Version::try_parse("1"), None);
        assert_eq!(Version::try_parse("1.2.3.4.5"), None);
        assert_eq!(Version::try_parse("1.-2"), None);
    }

    /// Rounding and text of lengths and distances, with values observed on .NET 10.
    #[test]
    fn distances_and_lengths() {
        for (value, digits, expected) in [
            (1.005, 2, 1.0),
            (2.675, 2, 2.68),
            (0.285, 2, 0.28),
            (1.115, 2, 1.12),
            (1.225, 2, 1.23),
            (8.345, 2, 8.35),
            (0.125, 2, 0.13),
            (-2.5, 0, -3.0),
            (2.5, 0, 3.0),
        ] {
            assert_eq!(math_round_away_from_zero(value, digits).unwrap(), expected, "{value} {digits}");
        }
        assert!(math_round_away_from_zero(1.0, 16).is_err());
        assert_eq!(get_length_in_km(1234.0, 1234.0, 1, true).unwrap(), "1.2 km");
        assert_eq!(get_length_in_km(1234.0, 2567.0, 2, true).unwrap(), "1.23\u{2013}2.57 km");
        assert_eq!(get_length_in_km(4000.0, 4010.0, 1, false).unwrap(), "4.0");
        assert_eq!(get_length_in_km(4000.0, 4600.0, 0, true).unwrap(), "4\u{2013}5 km");
        assert_eq!(get_length_in_km_with_separator(1500.0, 2500.0, 1, true, ",").unwrap(), "1,5\u{2013}2,5 km");
        assert_eq!(get_distance_text(100, true, true), "25mm");
        assert_eq!(get_distance_text(100, false, true), "25");
        assert_eq!(get_distance_text(150, true, false), "1.5\"");
        assert_eq!(get_distance_text(133, false, false), "1.33");
        assert!(is_current_culture_metric("en-GB").unwrap());
        assert!(!is_current_culture_metric("en-US").unwrap());
        assert!(is_current_culture_metric("").is_err());
    }
}
