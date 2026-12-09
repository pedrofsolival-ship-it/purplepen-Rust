//! Helpers shared by the view models of the dialogs: the parsing and formatting of numbers as `float.TryParse`
//! and `ToString` of the current culture (en-US, the baseline), the validation errors of a field
//! (`ObservableValidator`) and the log of the property changes (`PropertyChanged`).

use crate::ui_text;
use pp_core::event_db::variation::VariationChoices;
use pp_core::event_db::{Course, CourseDesignator, EventDB};
use pp_core::object_store::Id;
use pp_core::printing_abstractions::DocumentPrinting;
use pp_core::printing_abstractions::PrintingPaperSizeWithMargins;
use pp_dotnet::custom_format::format_pattern_f32;
use pp_dotnet::round_trip;
use pp_dotnet::xml_convert::float_parse_invariant;
use std::collections::HashMap;
use std::sync::Arc;

/// `float.TryParse(text, out value)` with the culture en-US: spaces around the number, a sign, a decimal point,
/// thousands separators in the integer part and an exponent are accepted.
pub fn try_parse_float(text: &str) -> Option<f32> {
    let trimmed = text.trim();
    let (integer, rest) = match trimmed.find(['.', 'e', 'E']) {
        Some(i) => trimmed.split_at(i),
        None => (trimmed, ""),
    };
    if integer.contains(',') && integer.starts_with(',') {
        return None;
    }
    let cleaned = format!("{}{}", integer.replace(',', ""), rest);
    float_parse_invariant(&cleaned).ok()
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

/// `float.TryParse(text, NumberStyles.Float, culture, out value)` of the en-US culture: like [`try_parse_float`] but
/// without the thousands separator (`NumberStyles.Float` has no `AllowThousands`).
pub fn try_parse_float_strict(text: &str) -> Option<f32> {
    let trimmed = text.trim();
    if trimmed.contains(',') {
        return None;
    }
    try_parse_float(trimmed)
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
