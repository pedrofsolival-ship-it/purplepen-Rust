//! Helpers shared by the view models of the dialogs: the parsing of numbers as `float.TryParse`, with the comma or the
//! point as the decimal separator, and their formatting as `ToString` of the culture en-US (the baseline), the
//! validation errors of a field (`ObservableValidator`) and the log of the property changes (`PropertyChanged`).

use crate::ui_text;
use pp_core::event_db::variation::VariationChoices;
use pp_core::event_db::{Course, CourseDesignator, EventDB};
use pp_core::object_store::Id;
use pp_core::printing_abstractions::DocumentPrinting;
use pp_core::printing_abstractions::PrintingPaperSizeWithMargins;
use pp_dotnet::custom_format::format_pattern_f32;
use pp_dotnet::round_trip;
use pp_dotnet::xml_convert::{double_parse_invariant, float_parse_invariant};
use std::collections::HashMap;
use std::sync::Arc;

/// `float.TryParse(text, out value)` for the scales and the resolutions, with the comma or the point as the decimal
/// separator (the C# takes the one of the culture of the system). Spaces around the number, a sign and an exponent are
/// accepted. The rules for the separators:
///
/// - with commas and points, the last one is the decimal separator and the others separate the thousands ("1,234.5" and
///   "1.234,5");
/// - a separator that appears more than once separates the thousands ("1,000,000");
/// - a lone separator is the decimal separator, except when it has 1 to 3 digits before it, not started by 0, and
///   exactly 3 after it: then it separates the thousands, as in the scales "15,000" and "15.000".
///
/// The thousands must be in groups of 3 digits, or the text is not a number. The lengths and the climbs are read with
/// [`try_parse_decimal`].
pub fn try_parse_float(text: &str) -> Option<f32> {
    float_parse_invariant(&with_invariant_separators(text, true)?).ok()
}

/// [`try_parse_float`] for the measurements (the length and the climb of a course): a lone separator is always the
/// decimal one, so that "4,500" km is 4.5 km.
pub fn try_parse_decimal(text: &str) -> Option<f32> {
    float_parse_invariant(&with_invariant_separators(text, false)?).ok()
}

/// [`try_parse_decimal`] in double precision, for the numeric fields of the interface.
pub fn try_parse_decimal_f64(text: &str) -> Option<f64> {
    double_parse_invariant(&with_invariant_separators(text, false)?).ok()
}

/// The text of a number with its separators read as [`try_parse_float`] says and written again as in the invariant
/// culture: without separators of thousands and with a decimal point. `lone_groups` lets a lone separator separate the
/// thousands. The other characters are not checked: the parsers do it.
fn with_invariant_separators(text: &str, lone_groups: bool) -> Option<String> {
    let trimmed = text.trim();
    let (mantissa, exponent) = trimmed.find(['e', 'E']).map_or((trimmed, ""), |i| trimmed.split_at(i));
    let unsigned = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
    let sign = &mantissa[..mantissa.len() - unsigned.len()];
    let decimal = match (unsigned.matches(',').count(), unsigned.matches('.').count()) {
        (0, 1) | (1, 0) => {
            let grouped = is_grouped(unsigned, ',') || is_grouped(unsigned, '.');
            let thousands = lone_groups && !unsigned.starts_with('0') && grouped;
            if thousands { None } else { unsigned.find([',', '.']) }
        }
        (0, _) | (_, 0) => None,
        _ => unsigned.rfind([',', '.']),
    };
    let (integer, fraction) = match decimal {
        Some(i) => (&unsigned[..i], &unsigned[i + 1..]),
        None => (unsigned, ""),
    };
    if let Some(separator) = integer.chars().find(|c| matches!(c, ',' | '.'))
        && !is_grouped(integer, separator)
    {
        return None;
    }
    let point = if decimal.is_some() { "." } else { "" };
    let digits = integer.replace([',', '.'], "");
    Some(format!("{sign}{digits}{point}{fraction}{exponent}"))
}

/// Whether the thousands of an integer are separated in groups of 3 digits (1 to 3 in the first one).
fn is_grouped(integer: &str, separator: char) -> bool {
    let digits = |group: &str| group.bytes().all(|b| b.is_ascii_digit());
    let mut groups = integer.split(separator);
    groups.next().is_some_and(|first| (1..=3).contains(&first.len()) && digits(first))
        && groups.all(|group| group.len() == 3 && digits(group))
}

/// `int.TryParse(text, out value)` with the culture en-US: spaces around the number and a sign.
pub fn try_parse_int(text: &str) -> Option<i32> {
    let trimmed = text.trim();
    let digits = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.strip_prefix('+').unwrap_or(trimmed).parse::<i32>().ok()
}

/// `float.ToString()`.
pub fn float_to_string(value: f32) -> String {
    round_trip::format_f32(value)
}

/// `value.ToString("0.0##")`.
pub fn float_to_string_pattern(value: f32, pattern: &str) -> String {
    format_pattern_f32(value, pattern).unwrap_or_else(|_| float_to_string(value))
}

/// The validation errors of the fields of a view model (`INotifyDataErrorInfo`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValidationErrors {
    errors: Vec<(&'static str, String)>,
}

impl ValidationErrors {
    /// Replaces the error of a property: `None` clears it (`ValidateProperty`). Returns true if the errors
    /// changed (`ErrorsChanged`).
    pub fn set(&mut self, property: &'static str, error: Option<String>) -> bool {
        let before = self.errors.clone();
        self.errors.retain(|(name, _)| *name != property);
        if let Some(message) = error {
            self.errors.push((property, message));
        }
        before != self.errors
    }

    /// `HasErrors`.
    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    /// `GetErrors(propertyName)`.
    pub fn get_errors(&self, property: &str) -> Vec<String> {
        self.errors.iter().filter(|(name, _)| *name == property).map(|(_, m)| m.clone()).collect()
    }
}

/// The names of the properties that raised `PropertyChanged`, in order, read and cleared by the interface or by
/// the tests.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropertyChanges {
    names: Vec<&'static str>,
}

impl PropertyChanges {
    /// Records a `PropertyChanged`.
    pub fn raise(&mut self, name: &'static str) {
        self.names.push(name);
    }

    /// Whether a property has been raised since the last [`PropertyChanges::take`].
    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(&name)
    }

    /// Returns the names raised and clears the log.
    pub fn take(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.names)
    }
}

/// `float.TryParse(text, NumberStyles.Float, culture, out value)` of the en-US culture: only a decimal point, without
/// the separators of thousands of [`try_parse_float`] (`NumberStyles.Float` has no `AllowThousands`).
/// A lone comma is the decimal separator, as in "96,5"; one that may separate the thousands, as in "1,000", is refused.
pub fn try_parse_float_strict(text: &str) -> Option<f32> {
    let text = text.trim();
    if text.contains('.') || text.matches(',').count() != 1 || is_grouped(text, ',') {
        return float_parse_invariant(text).ok();
    }
    float_parse_invariant(&text.replace(',', ".")).ok()
}

/// The courses chosen in a dialog that prints or exports courses: the `SelectedCourseDesignators` and
/// `VariationChoicesPerCourse` properties and the `Settings` code that all of those dialogs share.
#[derive(Debug, Clone, Default)]
pub struct CourseSelection {
    /// `SelectedCourseDesignators`.
    pub selected: Vec<CourseDesignator>,
    /// `VariationChoicesPerCourse`.
    pub variation_choices: HashMap<Id<Course>, VariationChoices>,
}

impl CourseSelection {
    /// `SelectedCourseDesignators.Select(d => d.CourseId)`.
    pub fn course_ids(&self) -> Vec<Id<Course>> {
        self.selected.iter().map(CourseDesignator::course_id).collect()
    }

    /// The `allCourses` of the getters of `Settings`: the number of selected courses (without all controls) is
    /// the number of courses of the event.
    pub fn all_courses(&self, event_db: &EventDB) -> bool {
        let none = Id::<Course>::none();
        self.course_ids().iter().filter(|id| **id != none).count() == event_db.all_course_ids().len()
    }

    /// The first part of the setters of `Settings`: selects the courses and keeps the variation choices.
    pub fn set(
        &mut self,
        event_db: &EventDB,
        all_courses: bool,
        course_ids: &[Id<Course>],
        variation_choices: &HashMap<Id<Course>, VariationChoices>,
    ) {
        let none = Id::<Course>::none();
        let mut designators = Vec::new();
        if all_courses {
            designators.extend(event_db.all_course_ids().into_iter().map(CourseDesignator::new));
            if course_ids.contains(&none) {
                designators.push(CourseDesignator::new(none));
            }
        } else {
            designators.extend(course_ids.iter().map(|id| CourseDesignator::new(*id)));
        }
        self.selected = designators;
        self.variation_choices = variation_choices.clone();
    }
}

/// `Util.GetDistanceText(distance)` with units, for the culture of the dialog.
fn distance_text(hundredths: f32, metric: bool) -> String {
    pp_core::util::get_distance_text(hundredths.round_ties_even() as i32, true, metric)
}

/// `PaperSizeDisplay` of the print dialogs: the name of the paper and its size.
pub fn paper_size_display(paper: Option<&PrintingPaperSizeWithMargins>, metric: bool) -> String {
    let Some(paper) = paper else {
        return String::new();
    };
    let ps = &paper.paper_size;
    format!(
        "{} ({} x {})",
        ps.name(),
        distance_text(ps.smaller_dimension_in_hundredths(), metric),
        distance_text(ps.larger_dimension_in_hundredths(), metric)
    )
}

/// `OrientationDisplay` of the print dialogs.
pub fn orientation_display(paper: Option<&PrintingPaperSizeWithMargins>) -> String {
    match paper {
        None => String::new(),
        Some(p) if p.paper_size.landscape() => ui_text::LANDSCAPE().to_string(),
        Some(_) => ui_text::PORTRAIT().to_string(),
    }
}

/// `MarginsDisplay` of the print dialogs.
pub fn margins_display(paper: Option<&PrintingPaperSizeWithMargins>, metric: bool) -> String {
    let Some(paper) = paper else {
        return String::new();
    };
    let m = &paper.margin_size;
    let round = |v: f32| v.round_ties_even() as i32;
    let (left, right, top, bottom) = (
        round(m.left_in_hundredths()),
        round(m.right_in_hundredths()),
        round(m.top_in_hundredths()),
        round(m.bottom_in_hundredths()),
    );
    let text = |v: i32| pp_core::util::get_distance_text(v, true, metric);
    if left == right && left == top && left == bottom {
        ui_text::MARGINS_ALL().replace("{0}", &text(left))
    } else {
        ui_text::MARGINS_LRTB()
            .replace("{0}", &text(left))
            .replace("{1}", &text(right))
            .replace("{2}", &text(top))
            .replace("{3}", &text(bottom))
    }
}

/// Is the culture of the dialog metric (`Util.IsCurrentCultureMetric`)? Unknown cultures count as metric.
pub fn is_metric(culture: &str) -> bool {
    pp_dotnet::culture::is_culture_metric(culture).unwrap_or(true)
}

/// The choice of the folder of the files that a dialog creates: the `UseFileDirectory`, `UseMapDirectory`,
/// `UseOtherDirectory` and `OutputDirectory` properties that the dialogs of export share.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputChoice {
    /// `UseFileDirectory`.
    pub use_file_directory: bool,
    /// `UseMapDirectory`.
    pub use_map_directory: bool,
    /// `UseOtherDirectory`.
    pub use_other_directory: bool,
    /// `OutputDirectory`.
    pub output_directory: String,
}

impl OutputChoice {
    /// `IsOtherDirectoryVisible`.
    pub fn is_other_directory_visible(&self) -> bool {
        self.use_other_directory
    }

    /// The part of the setters of `Settings` that sets the folder: "other" when neither the map nor the file
    /// folder is chosen.
    pub fn set(&mut self, map_directory: bool, file_directory: bool, output_directory: &str) {
        self.output_directory = output_directory.to_string();
        self.use_map_directory = map_directory;
        self.use_file_directory = file_directory;
        self.use_other_directory = !map_directory && !file_directory;
    }
}

/// The printing of the platform, shared by the print dialogs (`IDocumentPrinting`).
pub type SharedDocumentPrinting = Arc<dyn DocumentPrinting>;

/// `CanChangePrinter` of the print dialogs: there is a printing and it lets the user change the printer.
pub fn can_change_printer(document_printing: Option<&SharedDocumentPrinting>) -> bool {
    document_printing.is_some_and(|p| p.can_change_printer())
}

/// `PrinterNameDisplay` of the print dialogs.
pub fn printer_name_display(document_printing: Option<&SharedDocumentPrinting>) -> String {
    document_printing.map(|p| p.current_printer_name()).unwrap_or_default()
}

/// `ChangePrinter` command of the print dialogs: shows the dialog that chooses the printer; true when the user
/// changed it (then `PrinterNameDisplay` changes). It shows a modal dialog and lists the printers of the system, so
/// it runs on a helper thread (batch 5.6), never on the thread of the interface nor inside `show_dialog` or `close`.
/// An error (the printers cannot be listed) is given to the caller, which shows it (batch 6.0; before it was dropped).
pub fn change_printer(
    document_printing: Option<&SharedDocumentPrinting>,
) -> pp_core::printing_abstractions::PrintResult<bool> {
    let Some(printing) = document_printing else {
        return Ok(false);
    };
    printing.change_printer_dialog()
}
