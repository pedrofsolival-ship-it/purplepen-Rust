//! The HTML reports of Purple Pen, ported from `PurplePen-LEVE/src/PurplePenCore/Reports.cs` (phase 2, batch 7).
//!
//! The reports are written with [`XmlTextWriter`] (indented, as the C# `XmlTextWriter` over a `StringWriter`)
//! and returned as the text between `<body>` and `</body>`, with `\r\n` line ends. The texts are those of
//! [`crate::report_text`] (neutral language, English).
//!
//! Numbers are formatted as the C# does under the culture given to [`Reports::new`]. Every number the reports
//! print is an integer or a one decimal length in kilometres, so the only culture dependent part is the
//! decimal separator (see [`decimal_separator`] for the approximation used for cultures other than `en-US`).

use crate::course_view::{CourseView, CourseViewKind};
use crate::errors::ApplicationException;
use crate::event_db::variation::VariationReportData;
use crate::event_db::{
    ControlPoint, ControlPointKind, Course, CourseControl, CourseDesignator, CourseKind, EventDB, VariationInfo,
};
use crate::object_store::{Id, ObjectStoreError};
use crate::pair::Pair;
use crate::query_event::{self, QueryError, dotnet_sort};
use crate::relay_variations::RelayVariationsError;
use crate::report_text;
use crate::util::{self, NameStyle};
use crate::xml_output::{Formatting, XmlTextWriter, XmlWriterError};
use pp_dotnet::culture;
use pp_dotnet::error::DotNetError;
use pp_dotnet::round_trip;
use pp_dotnet::xml_convert;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::ops::BitOr;

/// The errors a report can raise: the .NET exceptions of the C# code, as values.
#[derive(Debug, Clone, PartialEq)]
pub enum ReportsError {
    /// A query on the event database failed.
    Query(QueryError),
    /// An id is not in the event database.
    Store(ObjectStoreError),
    /// A number could not be formatted.
    DotNet(DotNetError),
    /// The XML writer refused an operation.
    Xml(XmlWriterError),
    /// The relay variations failed.
    Relay(RelayVariationsError),
    /// An index or a call that the C# code would have rejected with an exception.
    Invalid(String),
}

impl fmt::Display for ReportsError {
    /// Writes the message of the underlying error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReportsError::Query(e) => write!(f, "{e}"),
            ReportsError::Store(e) => write!(f, "{e}"),
            ReportsError::DotNet(e) => write!(f, "{e}"),
            ReportsError::Xml(e) => write!(f, "{e}"),
            ReportsError::Relay(e) => write!(f, "{e}"),
            ReportsError::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ReportsError {}

impl From<QueryError> for ReportsError {
    /// Wraps a query error.
    fn from(e: QueryError) -> Self {
        ReportsError::Query(e)
    }
}

impl From<ObjectStoreError> for ReportsError {
    /// Wraps an object store error.
    fn from(e: ObjectStoreError) -> Self {
        ReportsError::Store(e)
    }
}

impl From<DotNetError> for ReportsError {
    /// Wraps a number formatting error.
    fn from(e: DotNetError) -> Self {
        ReportsError::DotNet(e)
    }
}

impl From<XmlWriterError> for ReportsError {
    /// Wraps an XML writer error.
    fn from(e: XmlWriterError) -> Self {
        ReportsError::Xml(e)
    }
}

impl From<RelayVariationsError> for ReportsError {
    /// Wraps a relay variations error.
    fn from(e: RelayVariationsError) -> Self {
        ReportsError::Relay(e)
    }
}

impl From<ApplicationException> for ReportsError {
    /// Wraps an application exception.
    fn from(e: ApplicationException) -> Self {
        ReportsError::Invalid(e.message)
    }
}

/// A leg between two controls (`CourseLeg`, `Pair<Id<ControlPoint>, Id<ControlPoint>>`).
type LegKey = Pair<Id<ControlPoint>, Id<ControlPoint>>;

/// The result of a report operation.
pub type ReportResult<T> = Result<T, ReportsError>;

/// The text effects of a piece of text (`TextEffects`, a flags enumeration).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextEffects(pub u32);

impl TextEffects {
    /// No effect (`None`).
    pub const NONE: TextEffects = TextEffects(0);
    /// Bold (`Bold`).
    pub const BOLD: TextEffects = TextEffects(1);
    /// Italic (`Italic`).
    pub const ITALIC: TextEffects = TextEffects(2);
    /// Underline (`Underline`).
    pub const UNDERLINE: TextEffects = TextEffects(4);
    /// Strikeout (`Strikeout`).
    pub const STRIKEOUT: TextEffects = TextEffects(8);

    /// True when every flag of `other` is set (`(effects & flag) != 0` for one flag).
    pub fn contains(self, other: TextEffects) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for TextEffects {
    type Output = TextEffects;

    /// Combines two sets of effects.
    fn bitor(self, rhs: TextEffects) -> TextEffects {
        TextEffects(self.0 | rhs.0)
    }
}

/// The decimal separator of a .NET culture name. The reports only need to tell the comma cultures from the point
/// cultures; the list covers the languages Purple Pen is translated into (an approximation until the full culture
/// data is ported in phase 6).
pub fn decimal_separator(culture_name: &str) -> &'static str {
    let language = culture_name.split('-').next().unwrap_or("").to_ascii_lowercase();
    match language.as_str() {
        "bg" | "cs" | "da" | "de" | "es" | "et" | "fi" | "fr" | "hu" | "it" | "nb" | "nl" | "nn" | "pl" | "pt"
        | "ro" | "ru" | "sv" | "tr" | "uk" => ",",
        _ => ".",
    }
}

/// `string.Format(template, args)` for the `{n}` placeholders of the report texts: each placeholder is replaced
/// once, and the replaced text is not scanned again.
pub fn format_text(template: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let replacement = after
            .find('}')
            .and_then(|close| after[..close].parse::<usize>().ok().map(|n| (close, n)))
            .and_then(|(close, n)| args.get(n).map(|arg| (close, *arg)));
        match replacement {
            Some((close, arg)) => {
                out.push_str(arg);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The item at an index of a slice, or an error like the `IndexOutOfRangeException` of C#.
fn at<T>(items: &[T], index: i32) -> ReportResult<&T> {
    usize::try_from(index)
        .ok()
        .and_then(|i| items.get(i))
        .ok_or_else(|| ReportsError::Invalid(format!("Index {index} was outside the bounds of the array.")))
}

/// `String.CompareTo` for two strings (culture comparison).
fn compare_text(a: &str, b: &str) -> i32 {
    culture::compare_strings(a, b)
}

/// `a.CompareTo(b)` for two `float` values (`NaN` sorts first).
fn compare_f32(a: f32, b: f32) -> i32 {
    match a.partial_cmp(&b) {
        Some(std::cmp::Ordering::Less) => -1,
        Some(std::cmp::Ordering::Greater) => 1,
        Some(std::cmp::Ordering::Equal) => 0,
        None => match (a.is_nan(), b.is_nan()) {
            (true, true) => 0,
            (true, false) => -1,
            _ => 1,
        },
    }
}

/// Sorts items by `QueryEvent.CompareControlIds` of the control id each item has, like `List<T>.Sort`.
fn sort_by_control_ids<T: Clone>(
    event_db: &EventDB,
    items: &mut [T],
    key: impl Fn(&T) -> Id<ControlPoint>,
) -> ReportResult<()> {
    let mut failure: Option<QueryError> = None;
    dotnet_sort(items, &mut |a, b| match query_event::compare_control_ids(event_db, key(a), key(b)) {
        Ok(result) => result,
        Err(e) => {
            if failure.is_none() {
                failure = Some(e);
            }
            0
        }
    });
    match failure {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// Load information about one control (`ControlLoadInfo`).
#[derive(Debug, Clone)]
struct ControlLoadInfo {
    /// The control (`controlId`).
    control_id: Id<ControlPoint>,
    /// The medium name of the control (`controlName`).
    control_name: String,
    /// Number of courses that use the control (`numCourses`).
    num_courses: i32,
    /// The competitor load, negative when unknown (`load`).
    load: i32,
    /// The load counting each visit separately (`visits`).
    visits: i32,
}

/// Load information about one leg (`LegLoadInfo`).
#[derive(Debug, Clone)]
struct LegLoadInfo {
    /// The text of the leg, such as `31` en dash `32` (`text`).
    text: String,
    /// Number of courses that use the leg (`numCourses`).
    num_courses: i32,
    /// The competitor load, negative when unknown (`load`).
    load: i32,
}

/// A pair of controls that are near each other (`NearbyControls`).
#[derive(Debug, Clone)]
struct NearbyControls {
    /// The first control (`controlId1`).
    control_id1: Id<ControlPoint>,
    /// The second control (`controlId2`).
    control_id2: Id<ControlPoint>,
    /// Straight line distance between the controls, in meters (`distance`).
    distance: f32,
    /// Both controls have the same symbol in column D (`sameSymbol`).
    same_symbol: bool,
}

/// Describes a missing thing; not every field is used in every kind (`MissingThing`).
#[derive(Debug, Clone)]
struct MissingThing {
    /// The control, or none (`controlId`).
    control_id: Id<ControlPoint>,
    /// The course, or none (`courseId`).
    course_id: Id<Course>,
    /// What is missing (`what`).
    what: String,
    /// Why it is needed; empty when null in C# (`why`).
    why: String,
}

/// A control repeated in a course (`RepeatControl`).
#[derive(Debug, Clone)]
struct RepeatControl {
    /// The course (or variation) where the control is repeated (`courseDesignator`).
    course_designator: CourseDesignator,
    /// The repeated control (`controlId`).
    control_id: Id<ControlPoint>,
    /// True for a score course (`scoreCourse`).
    score_course: bool,
}

/// A leg that is run in both directions, with the courses of each direction (`BothDirectionsLeg`).
#[derive(Debug, Clone)]
struct BothDirectionsLeg {
    /// The leg in the forward direction (`courseLeg`).
    course_leg: LegKey,
    /// The courses that run the leg forward (`forwardCourses`).
    forward_courses: Vec<Id<Course>>,
    /// The courses that run the leg backward (`backwardCourses`).
    backward_courses: Vec<Id<Course>>,
}

/// The creator of the reports (`Reports`). One value can create any number of reports, one after the other.
pub struct Reports {
    /// The culture whose number formats the reports use.
    culture: String,
    /// The writer of the report being created (`xmlTextWriter`).
    xml: XmlTextWriter,
    /// The classes to apply to each column of the current table, set by `begin_table` (`tableColumnClasses`).
    table_column_classes: Vec<String>,
    /// The current column of the current row, used to apply the column classes to cells (`currentColumn`).
    current_column: usize,
    /// The load of each normal control, for the load report (`loadInfos`).
    load_infos: Vec<ControlLoadInfo>,
}

impl Reports {
    /// Creates a creator of reports (`new Reports()`) that formats numbers for the given culture, for example
    /// `en-US`.
    pub fn new(culture: &str) -> Reports {
        Reports {
            culture: culture.to_string(),
            xml: XmlTextWriter::new("utf-16"),
            table_column_classes: Vec::new(),
            current_column: 0,
            load_infos: Vec::new(),
        }
    }

    /// Formats a `double` like `Convert.ToString(double)` and the `{0}` of `string.Format` (the "G" format of
    /// the culture): the shortest text that reads back as the same value, with the decimal separator of the
    /// culture.
    fn format_g(&self, value: f64) -> String {
        let text = round_trip::format_f64(value);
        let separator = decimal_separator(&self.culture);
        if separator == "." { text } else { text.replace('.', separator) }
    }

    /// Initializes the XML text writer for creating a new report (`InitReport`).
    fn init_report(&mut self) -> ReportResult<()> {
        self.xml = XmlTextWriter::new("utf-16");
        self.xml.set_formatting(Formatting::Indented);
        self.xml.write_start_document(Some(true))?;
        self.xml.write_start_element("body")?;
        Ok(())
    }

    /// Finishes the report and returns the text between `<body>` and `</body>` followed by a line end
    /// (`FinishReport`).
    fn finish_report(&mut self) -> ReportResult<String> {
        self.xml.write_full_end_element()?;
        self.xml.write_end_document()?;
        self.xml.close()?;
        let writer = std::mem::replace(&mut self.xml, XmlTextWriter::new("utf-16"));
        let report = writer.into_string();
        let body_start = report.find("<body>").map_or(6, |i| i + 6);
        let body_end = report.rfind("</body>").unwrap_or(report.len());
        let body = report.get(body_start..body_end).unwrap_or("");
        Ok(format!("{body}\r\n"))
    }

    /// Writes the `class` attribute when the kind is not empty (`WriteClassAttribute`).
    fn write_class_attribute(&mut self, kind: &str) -> ReportResult<()> {
        if !kind.is_empty() {
            self.xml.write_attribute_string("class", kind.trim())?;
        }
        Ok(())
    }

    /// Writes a level 1 heading (`WriteH1`).
    fn write_h1(&mut self, content: &str) -> ReportResult<()> {
        Ok(self.xml.write_element_string("h1", content)?)
    }

    /// Writes a level 2 heading (`WriteH2`).
    fn write_h2(&mut self, content: &str) -> ReportResult<()> {
        Ok(self.xml.write_element_string("h2", content)?)
    }

    /// Starts a paragraph with a class (`StartPara(kind)`).
    fn start_para_kind(&mut self, kind: &str) -> ReportResult<()> {
        self.xml.write_start_element("p")?;
        self.write_class_attribute(kind)
    }

    /// Starts a paragraph without a class (`StartPara()`).
    fn start_para(&mut self) -> ReportResult<()> {
        self.start_para_kind("")
    }

    /// Writes text content (`WriteText`).
    fn write_text(&mut self, content: &str) -> ReportResult<()> {
        Ok(self.xml.write_string(content)?)
    }

    /// Writes text with effects (`WriteStyledText`).
    fn write_styled_text(&mut self, content: &str, text_effects: TextEffects) -> ReportResult<()> {
        let mut close_elements = 0;
        let elements = [
            (TextEffects::BOLD, "strong"),
            (TextEffects::ITALIC, "em"),
            (TextEffects::UNDERLINE, "u"),
            (TextEffects::STRIKEOUT, "strike"),
        ];
        for (effect, element) in elements {
            if text_effects.contains(effect) {
                self.xml.write_start_element(element)?;
                close_elements += 1;
            }
        }
        self.xml.write_string(content)?;
        for _ in 0..close_elements {
            self.xml.write_end_element()?;
        }
        Ok(())
    }

    /// Ends a paragraph (`EndPara`).
    fn end_para(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_end_element()?)
    }

    /// Writes a paragraph with a class (`WritePara(kind, content)`).
    fn write_para_kind(&mut self, kind: &str, content: &str) -> ReportResult<()> {
        self.start_para_kind(kind)?;
        self.write_text(content)?;
        self.end_para()
    }

    /// Writes a paragraph without a class (`WritePara(content)`).
    fn write_para(&mut self, content: &str) -> ReportResult<()> {
        self.write_para_kind("", content)
    }

    /// Begins a table of `cols` columns; the first column gets `leftcol`, the last `rightcol`, the others
    /// `middlecol`, each followed by the given column kind (`BeginTable(kind, cols, colKinds)`).
    fn begin_table_kind(&mut self, kind: &str, cols: usize, col_kinds: &[&str]) -> ReportResult<()> {
        self.xml.write_start_element("table")?;
        self.write_class_attribute(kind)?;

        // The column classes are set on each cell, because the `col` element is only supported by old browsers.
        self.table_column_classes = Vec::with_capacity(cols);
        for col in 0..cols {
            let mut col_class = if col == 0 {
                "leftcol".to_string()
            } else if col == cols - 1 {
                "rightcol".to_string()
            } else {
                "middlecol".to_string()
            };
            if let Some(col_kind) = col_kinds.get(col) {
                col_class.push(' ');
                col_class.push_str(col_kind);
            }
            self.table_column_classes.push(col_class);
        }

        self.current_column = 0;
        Ok(())
    }

    /// Begins a table without a class and without column kinds (`BeginTable(cols)`).
    fn begin_table(&mut self, cols: usize) -> ReportResult<()> {
        self.begin_table_kind("", cols, &[])
    }

    /// Ends a table (`EndTable`).
    fn end_table(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_end_element()?)
    }

    /// Writes the `thead` start tag (`BeginTableHead`).
    fn begin_table_head(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_start_element("thead")?)
    }

    /// Ends the `thead` element (`EndTableHead`).
    fn end_table_head(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_full_end_element()?)
    }

    /// Writes the `tbody` start tag (`BeginTableBody`).
    fn begin_table_body(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_start_element("tbody")?)
    }

    /// Ends the `tbody` element (`EndTableBody`).
    fn end_table_body(&mut self) -> ReportResult<()> {
        Ok(self.xml.write_full_end_element()?)
    }

    /// Begins a table row with a class (`BeginTableRow(kind)`).
    fn begin_table_row_kind(&mut self, kind: &str) -> ReportResult<()> {
        self.xml.write_start_element("tr")?;
        self.write_class_attribute(kind)?;
        self.current_column = 0;
        Ok(())
    }

    /// Begins a table row without a class (`BeginTableRow()`).
    fn begin_table_row(&mut self) -> ReportResult<()> {
        self.begin_table_row_kind("")
    }

    /// Ends a table row (`EndTableRow`).
    fn end_table_row(&mut self) -> ReportResult<()> {
        self.xml.write_end_element()?;
        self.current_column = 0;
        Ok(())
    }

    /// Writes a header cell without a class (`WriteTableHeaderCell(cellContent)`).
    fn write_table_header_cell(&mut self, cell_content: &str) -> ReportResult<()> {
        self.write_table_header_cell_kind("", cell_content)
    }

    /// Writes a header cell with a class (`WriteTableHeaderCell(kind, cellContent)`).
    fn write_table_header_cell_kind(&mut self, kind: &str, cell_content: &str) -> ReportResult<()> {
        let column_class = self.table_column_classes.get(self.current_column).map_or("", String::as_str);
        let cell_class = format!("{kind} {column_class}");

        self.xml.write_start_element("th")?;
        self.write_class_attribute(&cell_class)?;
        self.xml.write_string(cell_content)?;
        self.xml.write_end_element()?;

        self.current_column += 1;
        Ok(())
    }

    /// The column class of the current column, or an error when the row is longer than the table.
    fn current_column_class(&self) -> ReportResult<String> {
        self.table_column_classes
            .get(self.current_column)
            .cloned()
            .ok_or_else(|| ReportsError::Invalid("Index was outside the bounds of the array.".to_string()))
    }

    /// Writes a cell without a class (`WriteTableCell(cellContent)`).
    fn write_table_cell(&mut self, cell_content: &str) -> ReportResult<()> {
        self.write_table_cell_kind("", cell_content)
    }

    /// Writes a cell with a class (`WriteTableCell(kind, cellContent)`).
    fn write_table_cell_kind(&mut self, kind: &str, cell_content: &str) -> ReportResult<()> {
        let cell_class = format!("{kind} {}", self.current_column_class()?);

        self.xml.write_start_element("td")?;
        self.write_class_attribute(&cell_class)?;
        self.xml.write_string(cell_content)?;
        self.xml.write_end_element()?;

        self.current_column += 1;
        Ok(())
    }

    /// Writes a cell that spans several columns, with a class (`WriteSpannedTableCell(kind, cellsAcross,
    /// cellContent)`).
    fn write_spanned_table_cell_kind(
        &mut self,
        kind: &str,
        cells_across: usize,
        cell_content: &str,
    ) -> ReportResult<()> {
        let cell_class = format!("{kind} {}", self.current_column_class()?);

        self.xml.write_start_element("td")?;
        self.write_class_attribute(&cell_class)?;
        let span = i32::try_from(cells_across).unwrap_or(i32::MAX);
        self.xml.write_attribute_string("colspan", &xml_convert::to_string_i32(span))?;
        self.xml.write_string(cell_content)?;
        self.xml.write_end_element()?;

        self.current_column += cells_across;
        Ok(())
    }

    /// Writes a cell that spans several columns, without a class (`WriteSpannedTableCell(cellsAcross,
    /// cellContent)`).
    fn write_spanned_table_cell(&mut self, cells_across: usize, cell_content: &str) -> ReportResult<()> {
        self.write_spanned_table_cell_kind("", cells_across, cell_content)
    }

    /// Writes a row of cells (`WriteTableRow`).
    fn write_table_row(&mut self, cells: &[&str]) -> ReportResult<()> {
        self.begin_table_row()?;
        for cell in cells {
            self.write_table_cell(cell)?;
        }
        self.end_table_row()
    }

    /// Writes a header row inside `thead` (`WriteTableHeaderRow`).
    fn write_table_header_row(&mut self, cells: &[&str]) -> ReportResult<()> {
        self.begin_table_head()?;
        self.begin_table_row()?;
        for cell in cells {
            self.write_table_header_cell(cell)?;
        }
        self.end_table_row()?;
        self.end_table_head()
    }

    /// Creates the course summary report (`CreateCourseSummaryReport`).
    pub fn create_course_summary_report(&mut self, event_db: &EventDB) -> ReportResult<String> {
        self.init_report()?;

        // Header.
        self.write_h1(&format_text(
            report_text::COURSE_SUMMARY_TITLE(),
            &[&query_event::get_event_title(event_db, " ")],
        ))?;

        // Table of all courses.
        self.begin_table_kind("", 4, &["leftalign", "rightalign", "rightalign", "rightalign"])?;
        self.write_table_header_row(&[
            report_text::COLUMN_HEADER_COURSE(),
            report_text::COLUMN_HEADER_CONTROLS(),
            report_text::COLUMN_HEADER_LENGTH(),
            report_text::COLUMN_HEADER_CLIMB(),
        ])?;

        self.begin_table_body()?;

        // Write a row for each course.
        for course_id in query_event::sorted_course_ids(event_db, false)? {
            self.create_summary_row(event_db, &CourseDesignator::new(course_id))?;

            if query_event::has_variations(event_db, course_id)? {
                for variation_info in query_event::get_all_variations(event_db, course_id)? {
                    self.create_summary_row(
                        event_db,
                        &CourseDesignator::with_variation(course_id, Some(variation_info)),
                    )?;
                }
            }
        }

        self.end_table_body()?;
        self.end_table()?;

        self.finish_report()
    }

    /// Writes the row of the course summary for one course or variation (`CreateSummaryRow`).
    fn create_summary_row(&mut self, event_db: &EventDB, designator: &CourseDesignator) -> ReportResult<()> {
        self.begin_table_row()?;
        let course_view = CourseView::create_viewing_course_view(event_db, designator)?;

        // Get the name, indenting variations.
        let name = match designator.variation_info() {
            Some(info) if designator.is_variation() => format!("\u{a0}\u{a0}\u{a0}\u{a0}{}", info.code_string),
            _ => course_view.course_name().to_string(),
        };

        // Course name
        self.write_table_cell(&name)?;

        // Number of normal controls
        self.write_table_cell(&util::range_if_needed(
            course_view.min_normal_controls(),
            course_view.max_normal_controls(),
        ))?;

        let is_score = course_view.kind()? == CourseViewKind::Score;

        // Length (empty for score course)
        if is_score {
            self.write_table_cell("")?;
        } else {
            let length = self.length_in_km(course_view.min_total_length(), course_view.max_total_length())?;
            self.write_table_cell(&length)?;
        }

        // Climb (empty for score course or no climb defined)
        if is_score || course_view.total_climb() < 0.0 {
            self.write_table_cell("")?;
        } else {
            let climb = self.rounded_climb(&course_view);
            self.write_table_cell(&format!("{} m", self.format_g(climb)))?;
        }

        self.end_table_row()
    }

    /// The climb of a course view rounded to a multiple of 5 m
    /// (`Math.Round(TotalClimb / 5, MidpointRounding.AwayFromZero) * 5.0`).
    fn rounded_climb(&self, course_view: &CourseView<'_>) -> f64 {
        f64::from(course_view.total_climb() / 5.0).round() * 5.0
    }

    /// `Util.GetLengthInKm(min, max, 1)` with the decimal separator of the culture.
    fn length_in_km(&self, min_length: f32, max_length: f32) -> ReportResult<String> {
        Ok(util::get_length_in_km_with_separator(min_length, max_length, 1, true, decimal_separator(&self.culture))?)
    }

    /// Creates the competitor load report (`CreateLoadReport`).
    pub fn create_load_report(&mut self, event_db: &EventDB) -> ReportResult<String> {
        self.init_report()?;
        self.gather_control_loads(event_db)?;

        // Header.
        self.write_h1(&format_text(report_text::LOAD_TITLE(), &[&query_event::get_event_title(event_db, " ")]))?;

        if !query_event::all_courses_have_loads(event_db) {
            // Some or all courses don't have loads set. Warn.
            self.start_para()?;
            self.write_styled_text(report_text::LOAD_WARNING(), TextEffects::BOLD)?;
            self.write_text(" ")?;
            self.write_text(report_text::LOAD_MISSING_LOADS())?;
            self.end_para()?;
        }

        if query_event::any_course_has_variations(event_db)? {
            // Some courses have variations. Give note.
            self.start_para()?;
            self.write_styled_text(report_text::NOTE(), TextEffects::BOLD)?;
            self.write_text(" ")?;
            self.write_text(report_text::LOAD_VARIATIONS_EXIST())?;
            self.end_para()?;
        }

        let multi_visit = self.load_infos.iter().any(|li| li.visits > li.load);

        if multi_visit {
            // Some courses have multi-visit controls.
            self.start_para()?;
            self.write_styled_text(report_text::NOTE(), TextEffects::BOLD)?;
            self.write_text(" ")?;
            self.write_text(report_text::LOAD_BUTTERFLY_EXISTS())?;
            self.end_para()?;
        }

        // Section 1: Control load
        self.write_h2(report_text::LOAD_CONTROL_LOAD_SECTION())?;
        self.write_control_load_section(multi_visit)?;

        // Section 2: Leg load
        self.write_h2(report_text::LOAD_LEG_LOAD_SECTION())?;
        self.write_leg_load_section(event_db)?;

        self.finish_report()
    }

    /// Gathers the load information of every normal control, sorted by load, visits, number of courses, name
    /// and id (`GatherControlLoads`).
    fn gather_control_loads(&mut self, event_db: &EventDB) -> ReportResult<()> {
        let mut load_infos = Vec::new();

        // Get load information about each control.
        for control_id in event_db.all_control_point_ids() {
            let control = event_db.get_control(control_id)?;

            if control.kind != ControlPointKind::Normal {
                continue; // only list normal controls.
            }

            load_infos.push(ControlLoadInfo {
                control_id,
                control_name: util::control_point_name(event_db, control_id, NameStyle::Medium)?,
                num_courses: i32::try_from(query_event::courses_using_control(event_db, control_id, false)?.len())
                    .unwrap_or(i32::MAX),
                load: query_event::get_control_load(event_db, control_id)?,
                visits: query_event::get_control_visit_load(event_db, control_id)?,
            });
        }

        // Sort the load information, first by load, then by visits, number of courses, then by name.
        dotnet_sort(&mut load_infos, &mut |l1, l2| {
            if l1.load < l2.load {
                return 1;
            } else if l1.load > l2.load {
                return -1;
            }

            if l1.visits < l2.visits {
                return 1;
            } else if l1.visits > l2.visits {
                return -1;
            }

            if l1.num_courses < l2.num_courses {
                return 1;
            } else if l1.num_courses > l2.num_courses {
                return -1;
            }

            let result = util::compare_codes(Some(&l1.control_name), Some(&l2.control_name));
            if result != 0 {
                return result;
            }

            match l1.control_id.id.cmp(&l2.control_id.id) {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            }
        });

        self.load_infos = load_infos;
        Ok(())
    }

    /// Writes the table of control loads (`WriteControlLoadSection`).
    fn write_control_load_section(&mut self, multi_visits: bool) -> ReportResult<()> {
        // Write the table.
        if multi_visits {
            self.begin_table_kind("", 4, &["leftalign", "rightalign", "rightalign", "rightalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_CONTROL(),
                report_text::COLUMN_HEADER_NUMBER_OF_COURSES(),
                report_text::COLUMN_HEADER_LOAD(),
                report_text::COLUMN_HEADER_VISITS(),
            ])?;
        } else {
            self.begin_table_kind("", 3, &["leftalign", "rightalign", "rightalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_CONTROL(),
                report_text::COLUMN_HEADER_NUMBER_OF_COURSES(),
                report_text::COLUMN_HEADER_LOAD(),
            ])?;
        }

        self.begin_table_body()?;

        for load_info in self.load_infos.clone() {
            let load_string = if load_info.load >= 0 { load_info.load.to_string() } else { String::new() };
            let visit_string = if load_info.visits >= 0 { load_info.visits.to_string() } else { String::new() };

            if multi_visits {
                self.write_table_row(&[
                    &load_info.control_name,
                    &load_info.num_courses.to_string(),
                    &load_string,
                    &visit_string,
                ])?;
            } else {
                self.write_table_row(&[&load_info.control_name, &load_info.num_courses.to_string(), &load_string])?;
            }
        }

        self.end_table_body()?;
        self.end_table()
    }

    /// Writes the table of leg loads (`WriteLegLoadSection`).
    fn write_leg_load_section(&mut self, event_db: &EventDB) -> ReportResult<()> {
        // Maps legs to load infos, so each leg is processed once. Kept in insertion order, as the C# dictionary
        // enumerates it (nothing is removed).
        let mut seen_legs: HashSet<LegKey> = HashSet::new();
        let mut load_infos: Vec<LegLoadInfo> = Vec::new();

        // Get load information about each leg: enumerate all courses and all legs on each course.
        for course_id in event_db.all_course_ids() {
            for leg in query_event::enum_legs(event_db, &CourseDesignator::new(course_id))? {
                let control_id1 = event_db.get_course_control(leg.course_control_id1)?.control;
                let control_id2 = event_db.get_course_control(leg.course_control_id2)?.control;
                let key = Pair::new(control_id1, control_id2);

                if seen_legs.insert(key) {
                    // This leg hasn't been processed yet. Process it.
                    let text = format!(
                        "{}\u{2013}{}",
                        util::control_point_name(event_db, control_id1, NameStyle::Medium)?,
                        util::control_point_name(event_db, control_id2, NameStyle::Medium)?
                    );
                    let num_courses = query_event::courses_using_leg(event_db, control_id1, control_id2, false)?.len();
                    let load = query_event::get_leg_load(event_db, control_id1, control_id2)?;

                    load_infos.push(LegLoadInfo {
                        text,
                        num_courses: i32::try_from(num_courses).unwrap_or(i32::MAX),
                        load,
                    });
                }
            }
        }

        // Remove legs used only once.
        let mut load_info_list: Vec<LegLoadInfo> = load_infos.into_iter().filter(|li| li.num_courses > 1).collect();

        // Sort the list of legs, first by load, then by number of courses, then by text (so tests are consistent).
        dotnet_sort(&mut load_info_list, &mut |l1, l2| {
            if l1.load < l2.load {
                return 1;
            } else if l1.load > l2.load {
                return -1;
            }

            if l1.num_courses < l2.num_courses {
                return 1;
            } else if l1.num_courses > l2.num_courses {
                return -1;
            }

            compare_text(&l1.text, &l2.text)
        });

        // Write the table.
        self.write_para(report_text::LOAD_ONLY_LEGS_MORE_THAN_ONCE())?;

        self.begin_table_kind("", 3, &["leftalign", "rightalign", "rightalign"])?;
        self.write_table_header_row(&[
            report_text::COLUMN_HEADER_LEG(),
            report_text::COLUMN_HEADER_NUMBER_OF_COURSES(),
            report_text::COLUMN_HEADER_LOAD(),
        ])?;

        self.begin_table_body()?;

        for load_info in &load_info_list {
            let load = if load_info.load >= 0 { load_info.load.to_string() } else { String::new() };
            self.write_table_row(&[&load_info.text, &load_info.num_courses.to_string(), &load])?;
        }

        self.end_table_body()?;
        self.end_table()
    }

    /// Creates the control cross-reference report (`CreateCrossReferenceReport`).
    pub fn create_cross_reference_report(&mut self, event_db: &EventDB) -> ReportResult<String> {
        self.init_report()?;

        // Header.
        self.write_h1(&format_text(report_text::CROSS_REF_TITLE(), &[&query_event::get_event_title(event_db, " ")]))?;

        let controls_to_xref = self.get_control_ids_to_xref(event_db)?;
        let courses_to_xref = query_event::sorted_course_ids(event_db, false)?;
        let xref = self.create_xref(event_db, &controls_to_xref, &courses_to_xref)?;

        let mut classes: Vec<&str> = vec!["leftalign"];
        classes.extend(std::iter::repeat_n("rightalign", courses_to_xref.len()));

        self.begin_table_kind("", classes.len(), &classes)?;

        // Write the header row.
        self.begin_table_head()?;
        self.begin_table_row()?;
        self.write_table_header_cell(report_text::COLUMN_HEADER_CONTROL())?;
        for course_id in &courses_to_xref {
            let name = event_db.get_course(*course_id)?.name.clone();
            self.write_table_header_cell(&name)?;
        }
        self.end_table_row()?;
        self.end_table_head()?;

        // Write the cross-reference rows. Table rule after every 3rd line
        self.begin_table_body()?;
        for (row, control_id) in controls_to_xref.iter().enumerate() {
            let table_rule = row % 3 == 2;
            let kind = if table_rule { "tablerule" } else { "" };
            self.begin_table_row()?;
            let code = event_db.get_control(*control_id)?.code.clone().unwrap_or_default();
            self.write_table_cell_kind(kind, &code)?;
            for cell in &xref[row] {
                self.write_table_cell_kind(kind, cell)?;
            }
            self.end_table_row()?;
        }
        self.end_table_body()?;

        self.end_table()?;

        self.finish_report()
    }

    /// Creates the cross-reference between controls and courses: one row per control, one text per course
    /// (`CreateXref`).
    fn create_xref(
        &self,
        event_db: &EventDB,
        controls_to_xref: &[Id<ControlPoint>],
        courses_to_xref: &[Id<Course>],
    ) -> ReportResult<Vec<Vec<String>>> {
        let mut xref: Vec<Vec<BTreeSet<i32>>> =
            vec![vec![BTreeSet::new(); courses_to_xref.len()]; controls_to_xref.len()];

        // Go through each course, each variation of the course, and cross-reference.
        for (col, course_id) in courses_to_xref.iter().enumerate() {
            for course_designator in self.all_designators_for_course(event_db, *course_id)? {
                let view = CourseView::create_viewing_course_view(event_db, &course_designator)?;

                for control_view in view.control_views() {
                    if let Some(row) = controls_to_xref.iter().position(|id| *id == control_view.control_id) {
                        xref[row][col].insert(control_view.ordinal);
                    }
                }
            }
        }

        Ok(xref.iter().map(|row| row.iter().map(|set| self.xref_string(set)).collect()).collect())
    }

    /// Converts a set of ordinals to a comma separated string; a negative ordinal is written as `*`
    /// (`XrefString`).
    fn xref_string(&self, set: &BTreeSet<i32>) -> String {
        set.iter().map(|i| if *i < 0 { "*".to_string() } else { i.to_string() }).collect::<Vec<_>>().join(",")
    }

    /// The designators of a course: one for each variation, or the course itself (`AllDesignatorsForCourse`).
    fn all_designators_for_course(
        &self,
        event_db: &EventDB,
        course_id: Id<Course>,
    ) -> ReportResult<Vec<CourseDesignator>> {
        let mut result = Vec::new();

        if query_event::has_variations(event_db, course_id)? {
            for variation_info in query_event::get_all_variations(event_db, course_id)? {
                result.push(CourseDesignator::with_variation(course_id, Some(variation_info)));
            }
        } else {
            result.push(CourseDesignator::new(course_id));
        }

        Ok(result)
    }

    /// Gets all the control ids to cross-reference, in the correct order: the normal controls sorted by code
    /// (`GetControlIdsToXref`).
    fn get_control_ids_to_xref(&self, event_db: &EventDB) -> ReportResult<Vec<Id<ControlPoint>>> {
        // Only cross-ref regular controls. Then sort by code.
        let mut list: Vec<(Id<ControlPoint>, Option<String>)> = Vec::new();

        for control_id in event_db.all_control_point_ids() {
            let control = event_db.get_control(control_id)?;
            if control.kind == ControlPointKind::Normal {
                list.push((control_id, control.code.clone()));
            }
        }

        dotnet_sort(&mut list, &mut |a, b| util::compare_codes(a.1.as_deref(), b.1.as_deref()));

        Ok(list.into_iter().map(|(id, _)| id).collect())
    }

    /// Writes the row of the leg length table that starts at a leg, continuing through crossing points that have
    /// a unique next control; returns the distance of the row (`WriteLegLengthRow`).
    fn write_leg_length_row(
        &mut self,
        event_db: &EventDB,
        course_view: &CourseView<'_>,
        control_index: i32,
        leg_index: i32,
        leg_number: i32,
    ) -> ReportResult<f32> {
        let mut control_index = control_index;
        let mut leg_index = leg_index;
        let mut distance = 0.0f32;

        let first_index = control_index;
        let next_index;

        loop {
            let control_view = at(course_view.control_views(), control_index)?;
            let leg_to = control_view.leg_to.as_deref().ok_or_else(|| {
                ReportsError::Invalid("Object reference not set to an instance of an object.".to_string())
            })?;
            let leg_length = control_view.leg_length.as_deref().ok_or_else(|| {
                ReportsError::Invalid("Object reference not set to an instance of an object.".to_string())
            })?;
            let next = *at(leg_to, leg_index)?;
            distance += *at(leg_length, leg_index)?;

            // Continue through crossing points that have a unique next control.
            if next < 0 {
                next_index = next;
                break;
            }
            let next_view = at(course_view.control_views(), next)?;
            if event_db.get_control(next_view.control_id)?.kind != ControlPointKind::CrossingPoint {
                next_index = next;
                break;
            }
            match &next_view.leg_to {
                Some(next_leg_to) if next_leg_to.len() == 1 => {}
                _ => {
                    next_index = next;
                    break;
                }
            }

            control_index = next;
            leg_index = 0;
        }

        if distance > 0.0 && next_index >= 0 {
            let first_control_id = at(course_view.control_views(), first_index)?.control_id;
            let second_control_id = at(course_view.control_views(), next_index)?.control_id;

            let leg_text = format!(
                "{}\u{2013}{}",
                util::control_point_name(event_db, first_control_id, NameStyle::Medium)?,
                util::control_point_name(event_db, second_control_id, NameStyle::Medium)?
            );
            let leg_number_text =
                if course_view.kind()? == CourseViewKind::Normal { leg_number.to_string() } else { String::new() };
            let length_text = format!("{} m", self.format_g(f64::from(distance).round_ties_even()));
            self.write_table_row(&[&leg_number_text, &leg_text, &length_text])?;
        }
        Ok(distance)
    }

    /// Writes the leg length table of a course (`WriteLegLengthTable`).
    fn write_leg_length_table(&mut self, event_db: &EventDB, course_view: &CourseView<'_>) -> ReportResult<()> {
        self.begin_table_kind("", 3, &["leftalign", "leftalign", "rightalign"])?;
        self.write_table_header_row(&[
            report_text::COLUMN_HEADER_LEG(),
            report_text::COLUMN_HEADER_CONTROLS(),
            report_text::COLUMN_HEADER_LENGTH(),
        ])?;

        self.begin_table_body()?;

        let mut leg_number = 1;
        let mut total_length = 0.0f32;

        for (control_index, control_view) in course_view.control_views().iter().enumerate() {
            let control_index = i32::try_from(control_index).unwrap_or(i32::MAX);
            if let Some(leg_to) = &control_view.leg_to {
                for leg_index in 0..leg_to.len() {
                    let leg_index = i32::try_from(leg_index).unwrap_or(i32::MAX);
                    if event_db.get_control(control_view.control_id)?.kind != ControlPointKind::CrossingPoint
                        || leg_to.len() > 1
                    {
                        let distance =
                            self.write_leg_length_row(event_db, course_view, control_index, leg_index, leg_number)?;
                        if distance > 0.0 {
                            total_length += distance;
                            leg_number += 1;
                        }
                    }
                }
            }
        }

        // Write average row
        if leg_number > 1 {
            self.begin_table_row_kind("summaryrow")?;
            self.write_spanned_table_cell(2, report_text::LEG_LENGTH_AVERAGE())?;
            let average = f64::from(total_length / (leg_number - 1) as f32).round_ties_even();
            self.write_table_cell(&format!("{} m", self.format_g(average)))?;
            self.end_table_row()?;
        }

        self.end_table_body()?;
        self.end_table()
    }

    /// Creates the leg length report (`CreateLegLengthReport`).
    pub fn create_leg_length_report(&mut self, event_db: &EventDB) -> ReportResult<String> {
        self.init_report()?;

        // Header.
        self.write_h1(&format_text(report_text::LEG_LENGTH_TITLE(), &[&query_event::get_event_title(event_db, " ")]))?;

        // Write a section for each course.
        for course_id in query_event::sorted_course_ids(event_db, false)? {
            let course_view = CourseView::create_viewing_course_view(event_db, &CourseDesignator::new(course_id))?;

            // Don't include score courses in the leg length report.
            if course_view.kind()? == CourseViewKind::Score {
                continue;
            }

            // Heading string for course
            let controls = util::range_if_needed(course_view.min_normal_controls(), course_view.max_normal_controls());
            let length = self.length_in_km(course_view.min_total_length(), course_view.max_total_length())?;
            let header_line = if course_view.total_climb() < 0.0 {
                format_text(
                    report_text::LEG_LENGTH_COURSE_INFO_NO_CLIMB(),
                    &[course_view.course_name(), &controls, &length],
                )
            } else {
                let climb = self.format_g(self.rounded_climb(&course_view));
                format_text(
                    report_text::LEG_LENGTH_COURSE_INFO(),
                    &[course_view.course_name(), &controls, &length, &climb],
                )
            };
            self.write_h2(&header_line)?;

            self.write_leg_length_table(event_db, &course_view)?;
        }

        self.finish_report()
    }

    /// The symbol id in column D of a control, or `None` if there is none (`SymbolOfControl`).
    fn symbol_of_control(&self, control: &ControlPoint) -> Option<String> {
        let symbol = if control.symbol_ids.len() >= 2 { control.symbol_ids[1].clone() } else { None };
        symbol.filter(|s| !s.is_empty())
    }

    /// Finds all pairs of normal controls that are nearer than the limit, sorted by distance
    /// (`FindNearbyControls`).
    fn find_nearby_controls(&self, event_db: &EventDB, distance_limit: f32) -> ReportResult<Vec<NearbyControls>> {
        let all_points = event_db.all_control_point_ids();
        let mut list = Vec::new();

        // Go through every pair of normal controls. If the distance between them is less than the limit, add it.
        for &control_id1 in &all_points {
            let control1 = event_db.get_control(control_id1)?;
            if control1.kind != ControlPointKind::Normal {
                continue; // only deal with normal points.
            }
            let symbol1 = self.symbol_of_control(&control1);

            // Check all other controls with greater ids (so each pair is considered only once)
            for &control_id2 in &all_points {
                let control2 = event_db.get_control(control_id2)?;
                if control2.kind != ControlPointKind::Normal || control_id2.id <= control_id1.id {
                    continue; // only deal with normal points with greater id.
                }
                let symbol2 = self.symbol_of_control(&control2);

                let distance = query_event::compute_straight_line_control_distance(event_db, control_id1, control_id2)?;

                if distance < distance_limit {
                    list.push(NearbyControls {
                        control_id1,
                        control_id2,
                        distance,
                        // only the same symbol if both have symbols!
                        same_symbol: symbol1.is_some() && symbol2.is_some() && symbol1 == symbol2,
                    });
                }
            }
        }

        // Sort the list by distance.
        dotnet_sort(&mut list, &mut |x1, x2| compare_f32(x1.distance, x2.distance));

        Ok(list)
    }

    /// The unused controls, sorted (`SortedUnusedControls`).
    fn sorted_unused_controls(&self, event_db: &EventDB) -> ReportResult<Vec<Id<ControlPoint>>> {
        let mut unused_controls = query_event::controls_unused_in_courses(event_db, false)?;
        sort_by_control_ids(event_db, &mut unused_controls, |id| *id)?;
        Ok(unused_controls)
    }

    /// Adds the missing things of a regular course (`AddMissingThingsInRegularCourse`).
    fn add_missing_things_in_regular_course(
        &self,
        event_db: &EventDB,
        course_id: Id<Course>,
        list: &mut Vec<MissingThing>,
    ) -> ReportResult<()> {
        if !query_event::has_start_control(event_db, course_id)? {
            list.push(MissingThing::for_course(course_id, "Start", report_text::EVENT_AUDIT_MISSING_START()));
        }

        if !query_event::has_finish_control(event_db, course_id)? {
            list.push(MissingThing::for_course(course_id, "Finish", report_text::EVENT_AUDIT_MISSING_FINISH()));
        }

        if event_db.get_course(course_id)?.climb < 0.0 {
            list.push(MissingThing::for_course(
                course_id,
                report_text::COLUMN_HEADER_CLIMB(),
                report_text::EVENT_AUDIT_MISSING_CLIMB(),
            ));
        }
        Ok(())
    }

    /// Adds the missing things of a score course (`AddMissingThingsInScoreCourse`).
    fn add_missing_things_in_score_course(
        &self,
        event_db: &EventDB,
        course_id: Id<Course>,
        list: &mut Vec<MissingThing>,
    ) -> ReportResult<()> {
        if !query_event::has_start_control(event_db, course_id)? {
            list.push(MissingThing::for_course(course_id, "Start", report_text::EVENT_AUDIT_MISSING_START_SCORE()));
        }
        Ok(())
    }

    /// The missing things in courses, in course sort order (`MissingCourseThings`).
    fn missing_course_things(&self, event_db: &EventDB) -> ReportResult<Vec<MissingThing>> {
        let mut list = Vec::new();

        let check_load = query_event::any_courses_have_loads(event_db); // only check load if some courses have it.

        for course_id in query_event::sorted_course_ids(event_db, false)? {
            let course = event_db.get_course(course_id)?;
            match course.kind {
                CourseKind::Normal => self.add_missing_things_in_regular_course(event_db, course_id, &mut list)?,
                CourseKind::Score => self.add_missing_things_in_score_course(event_db, course_id, &mut list)?,
            }

            if check_load && course.load < 0 {
                list.push(MissingThing::for_course(
                    course_id,
                    report_text::COLUMN_HEADER_LOAD(),
                    report_text::EVENT_AUDIT_MISSING_LOAD(),
                ));
            }
        }

        Ok(list)
    }

    /// The missing description boxes (`MissingDescriptionBoxes`).
    fn missing_description_boxes(
        &self,
        event_db: &EventDB,
        unused_controls: &[Id<ControlPoint>],
    ) -> ReportResult<Vec<MissingThing>> {
        let mut missing_boxes = Vec::new();

        for control_id in event_db.all_control_point_ids() {
            // Go through all regular or start controls that are in use.
            if unused_controls.contains(&control_id) {
                continue;
            }

            let control = event_db.get_control(control_id)?;
            if control.kind != ControlPointKind::Normal && control.kind != ControlPointKind::Start {
                continue;
            }

            // If a start control is completely empty, don't process it.
            if control.kind == ControlPointKind::Start
                && !control.symbol_ids.iter().any(|id| id.as_deref().is_some_and(|s| !s.is_empty()))
            {
                continue;
            }

            // Each start or normal control has 6 boxes. C==0, D==1, E==2, F==3, G==4, H==5
            let symbol = |i: usize| -> &str { control.symbol_ids.get(i).and_then(|s| s.as_deref()).unwrap_or("") };

            if symbol(1).is_empty() {
                missing_boxes.push(MissingThing::for_control(control_id, "D", report_text::EVENT_AUDIT_MISSING_D()));
            } else if (symbol(3) == "10.1" || symbol(3) == "10.2") && symbol(2).is_empty() {
                missing_boxes.push(MissingThing::for_control(
                    control_id,
                    "E",
                    report_text::EVENT_AUDIT_MISSING_EJUNCTION(),
                ));
            } else if symbol(4) == "11.15" && symbol(2).is_empty() {
                missing_boxes.push(MissingThing::for_control(
                    control_id,
                    "E",
                    report_text::EVENT_AUDIT_MISSING_EBETWEEN(),
                ));
            }
        }

        sort_by_control_ids(event_db, &mut missing_boxes, |thing| thing.control_id)?;
        Ok(missing_boxes)
    }

    /// The missing punch patterns (`MissingPunches`).
    fn missing_punches(
        &self,
        event_db: &EventDB,
        unused_controls: &[Id<ControlPoint>],
    ) -> ReportResult<Vec<MissingThing>> {
        let mut missing_punches = Vec::new();

        let mut any_punches = false; // Keep track if any controls have non-empty punch patterns.
        for control_id in event_db.all_control_point_ids() {
            if unused_controls.contains(&control_id) {
                continue;
            }

            let control = event_db.get_control(control_id)?;
            if control.kind != ControlPointKind::Normal {
                continue;
            }

            match &control.punches {
                Some(punches) if !punches.is_empty() => any_punches = true,
                _ => missing_punches
                    .push(MissingThing::for_control_only(control_id, report_text::EVENT_AUDIT_MISSING_PUNCH())),
            }
        }

        if any_punches {
            sort_by_control_ids(event_db, &mut missing_punches, |thing| thing.control_id)?;
            Ok(missing_punches)
        } else {
            // No controls had punch patterns defined. This event clearly is not using punches.
            Ok(Vec::new())
        }
    }

    /// The controls of score courses that have no score (`MissingScores`).
    fn missing_scores(&self, event_db: &EventDB) -> ReportResult<Vec<MissingThing>> {
        let mut missing_scores = Vec::new();

        for course_id in query_event::sorted_course_ids(event_db, false)? {
            let course = event_db.get_course(course_id)?;
            let mut any_scores = false;
            let mut missing_scores_this_course = Vec::new();

            if course.kind == CourseKind::Score {
                let mut course_control_id = course.first_course_control;
                while course_control_id.is_not_none() {
                    let course_control = event_db.get_course_control(course_control_id)?;

                    if event_db.get_control(course_control.control)?.kind == ControlPointKind::Normal {
                        if course_control.points <= 0 {
                            missing_scores_this_course.push(MissingThing {
                                control_id: course_control.control,
                                course_id,
                                what: report_text::EVENT_AUDIT_MISSING_SCORE().to_string(),
                                why: String::new(),
                            });
                        } else {
                            any_scores = true;
                        }
                    }
                    course_control_id = course_control.next_course_control;
                }

                if any_scores {
                    // only report missing scores if some control in this course has a score.
                    missing_scores.extend(missing_scores_this_course);
                }
            }
        }

        Ok(missing_scores)
    }

    /// The controls that are repeated in a course (`RepeatedControls`).
    fn repeated_controls(&self, event_db: &EventDB) -> ReportResult<Vec<RepeatControl>> {
        let mut result = Vec::new();

        for course_id in query_event::sorted_course_ids(event_db, false)? {
            for designator in self.all_designators_for_course(event_db, course_id)? {
                let course_controls: Vec<Id<CourseControl>> =
                    query_event::enum_course_control_ids(event_db, &designator)?;
                let score = event_db.get_course(course_id)?.kind == CourseKind::Score;

                if score {
                    // Check for any repeated control.
                    let mut controls: HashSet<Id<ControlPoint>> = HashSet::new();
                    for course_control_id in &course_controls {
                        let control_id = event_db.get_course_control(*course_control_id)?.control;
                        if controls.contains(&control_id) {
                            self.add_repeated_control(&mut result, &designator, control_id, score);
                        }
                        controls.insert(control_id);
                    }
                } else {
                    for i in 1..course_controls.len() {
                        let control = event_db.get_course_control(course_controls[i])?.control;
                        if control == event_db.get_course_control(course_controls[i - 1])?.control {
                            self.add_repeated_control(&mut result, &designator, control, score);
                        }
                    }
                }
            }
        }

        Ok(result)
    }

    /// Adds a repeated control unless the same course and control are already in the result
    /// (`AddRepeatedControl`).
    fn add_repeated_control(
        &self,
        result: &mut Vec<RepeatControl>,
        designator: &CourseDesignator,
        control_id: Id<ControlPoint>,
        score: bool,
    ) {
        // Check the result for the same course and control already.
        if result
            .iter()
            .any(|r| r.course_designator.course_id() == designator.course_id() && r.control_id == control_id)
        {
            return;
        }

        result.push(RepeatControl { course_designator: designator.clone(), control_id, score_course: score });
    }

    /// The legs that are run in both directions (`BothDirectionsLegs`).
    fn both_directions_legs(&self, event_db: &EventDB) -> ReportResult<Vec<BothDirectionsLeg>> {
        let mut result = Vec::new();

        // The forward legs and their courses, with the legs kept in insertion order as the C# dictionary
        // enumerates them.
        let mut leg_keys: Vec<LegKey> = Vec::new();
        let mut forward_legs: HashMap<LegKey, Vec<Id<Course>>> = HashMap::new();

        // Accumulate all the legs in the event into the above dictionary.
        for course_id in query_event::sorted_course_ids(event_db, false)? {
            if event_db.get_course(course_id)?.kind == CourseKind::Score {
                continue;
            }

            for leg_info in query_event::enum_legs(event_db, &CourseDesignator::new(course_id))? {
                let forward = Pair::new(
                    event_db.get_course_control(leg_info.course_control_id1)?.control,
                    event_db.get_course_control(leg_info.course_control_id2)?.control,
                );

                forward_legs
                    .entry(forward)
                    .or_insert_with(|| {
                        leg_keys.push(forward);
                        Vec::new()
                    })
                    .push(course_id);
            }
        }

        for forward in leg_keys {
            // The below prevents putting each pair of both directions legs in twice, and also filters out when the
            // same control is twice in a row (which is handled elsewhere in the event audit).
            if forward.first.id >= forward.second.id {
                continue;
            }

            let backward = Pair::new(forward.second, forward.first);
            if let (Some(forward_courses), Some(backward_courses)) =
                (forward_legs.get(&forward), forward_legs.get(&backward))
            {
                result.push(BothDirectionsLeg {
                    course_leg: forward,
                    forward_courses: forward_courses.clone(),
                    backward_courses: backward_courses.clone(),
                });
            }
        }

        Ok(result)
    }

    /// The names of the courses, separated by commas (`CourseList`).
    fn course_list(&self, event_db: &EventDB, course_list: &[Id<Course>]) -> ReportResult<String> {
        let mut names = Vec::new();
        for course_id in course_list {
            names.push(util::course_name(event_db, *course_id)?);
        }
        Ok(names.join(", "))
    }

    /// Creates a report that shows the missing things and the problems of the event (`CreateEventAuditReport`).
    pub fn create_event_audit_report(&mut self, event_db: &EventDB) -> ReportResult<String> {
        let mut problem_found = false;

        // Initialize the report
        self.init_report()?;

        // Header.
        self.write_h1(&format_text(report_text::EVENT_AUDIT_TITLE(), &[&query_event::get_event_title(event_db, " ")]))?;

        // Courses missing things. Climb (not score course), start, finish (not score course), competitor load.
        let missing_course_things = self.missing_course_things(event_db)?;
        if !missing_course_things.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_MISSING_ITEMS())?;
            self.begin_table_kind("", 3, &["leftalign", "leftalign", "leftalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_COURSE(),
                report_text::COLUMN_HEADER_ITEM(),
                report_text::COLUMN_HEADER_REASON(),
            ])?;

            self.begin_table_body()?;
            for thing in &missing_course_things {
                let name = event_db.get_course(thing.course_id)?.name.clone();
                self.write_table_row(&[&name, &thing.what, &thing.why])?;
            }
            self.end_table_body()?;

            self.end_table()?;
        }

        // Courses with repeated controls.
        let repeated_controls = self.repeated_controls(event_db)?;
        if !repeated_controls.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_REPEATED_CONTROLS())?;
            for repeat_control in &repeated_controls {
                let template = if repeat_control.score_course {
                    report_text::EVENT_AUDIT_SCORE_DUPLICATE_CONTROL()
                } else {
                    report_text::EVENT_AUDIT_REPEAT_CONTROL()
                };
                let course_name = util::course_name(event_db, repeat_control.course_designator.course_id())?;
                let control_name = util::control_point_name(event_db, repeat_control.control_id, NameStyle::Medium)?;
                self.write_para(&format_text(template, &[&course_name, &control_name]))?;
            }
        }

        // Close together controls.
        let distance_limit = 100.4999f32; // limit of distance for close controls (100m, when rounded).
        let nearby_list = self.find_nearby_controls(event_db, distance_limit)?;
        if !nearby_list.is_empty() {
            problem_found = true;

            // Informational text.
            self.write_h2(report_text::EVENT_AUDIT_CLOSE_TOGETHER_CONTROLS())?;
            self.start_para()?;
            let limit = self.format_g(f64::from(distance_limit).round_ties_even());
            self.write_text(&format_text(report_text::EVENT_AUDIT_CLOSE_TOGETHER_EXPLANATION(), &[&limit]))?;
            self.end_para()?;

            // The report.
            self.begin_table_kind("", 3, &["leftalign", "rightalign", "leftalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_CONTROL_CODES(),
                report_text::COLUMN_HEADER_DISTANCE(),
                report_text::COLUMN_HEADER_SAME_SYMBOL(),
            ])?;

            self.begin_table_body()?;

            for nearby in &nearby_list {
                let mut code1 = event_db.get_control(nearby.control_id1)?.code.clone();
                let mut code2 = event_db.get_control(nearby.control_id2)?.code.clone();
                if util::compare_codes(code1.as_deref(), code2.as_deref()) > 0 {
                    // swap code1 and code 2 so they always appear in order.
                    std::mem::swap(&mut code1, &mut code2);
                }

                let codes = format!("{}, {}", code1.unwrap_or_default(), code2.unwrap_or_default());
                let distance = format!("{} m", self.format_g(f64::from(nearby.distance).round_ties_even()));
                let same_symbol =
                    if nearby.same_symbol { report_text::EVENT_AUDIT_YES() } else { report_text::EVENT_AUDIT_NO() };
                self.write_table_row(&[&codes, &distance, same_symbol])?;
            }

            self.end_table_body()?;
            self.end_table()?;
        }

        // Courses with legs run in opposite directions.
        let both_directions_legs = self.both_directions_legs(event_db)?;
        if !both_directions_legs.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_BOTH_DIRECTIONS_LEGS())?;
            self.begin_table_kind("", 2, &["leftalign", "leftalign"])?;
            self.write_table_header_row(&[report_text::COLUMN_HEADER_LEG(), report_text::COLUMN_HEADER_COURSES()])?;

            self.begin_table_body()?;

            let mut first = true;
            for leg in &both_directions_legs {
                if !first {
                    self.write_table_row(&["\u{a0}"])?;
                }

                let name1 = util::control_point_name(event_db, leg.course_leg.first, NameStyle::Medium)?;
                let name2 = util::control_point_name(event_db, leg.course_leg.second, NameStyle::Medium)?;
                let forward_courses = self.course_list(event_db, &leg.forward_courses)?;
                let backward_courses = self.course_list(event_db, &leg.backward_courses)?;

                self.write_table_row(&[&format!("{name1} \u{2192} {name2}"), &forward_courses])?;
                self.write_table_row(&[&format!("{name2} \u{2192} {name1}"), &backward_courses])?;

                first = false;
            }

            self.end_table_body()?;
            self.end_table()?;
        }

        // Unused controls.
        let unused_controls = self.sorted_unused_controls(event_db)?;
        if !unused_controls.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_UNUSED_CONTROLS())?;
            self.start_para()?;
            self.write_text(report_text::EVENT_AUDIT_UNUSED_CONTROLS_EXPLANATION())?;
            self.end_para()?;
            self.begin_table_kind("", 2, &["leftalign", "leftalign"])?;
            self.write_table_header_row(&[report_text::COLUMN_HEADER_CODE(), report_text::COLUMN_HEADER_LOCATION()])?;

            self.begin_table_body()?;
            for control_id in &unused_controls {
                let control = event_db.get_control(*control_id)?;
                let name = util::control_point_name(event_db, *control_id, NameStyle::Medium)?;
                let location = format!(
                    "({}, {})",
                    self.format_g(f64::from(control.location.x).round_ties_even()),
                    self.format_g(f64::from(control.location.y).round_ties_even())
                );
                self.write_table_row(&[&name, &location])?;
            }
            self.end_table_body()?;

            self.end_table()?;
        }

        // Missing description boxes (regular controls only). Missing column D. Missing column E when
        // between/junction/crossing is used. Missing between/junction/crossing when column E is a symbol.
        let missing_boxes = self.missing_description_boxes(event_db, &unused_controls)?;
        if !missing_boxes.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_MISSING_BOXES())?;
            self.begin_table_kind("", 3, &["leftalign", "leftalign", "leftalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_CODE(),
                report_text::COLUMN_HEADER_COLUMN(),
                report_text::COLUMN_HEADER_REASON(),
            ])?;
            self.begin_table_body()?;
            for thing in &missing_boxes {
                let name = util::control_point_name(event_db, thing.control_id, NameStyle::Medium)?;
                self.write_table_row(&[&name, &thing.what, &thing.why])?;
            }
            self.end_table_body()?;
            self.end_table()?;
        }

        // Missing punches.
        let missing_punches = self.missing_punches(event_db, &unused_controls)?;
        if !missing_punches.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_MISSING_PUNCH_PATTERNS())?;
            self.begin_table_kind("", 2, &["leftalign", "leftalign"])?;
            self.write_table_header_row(&[report_text::COLUMN_HEADER_CODE(), report_text::COLUMN_HEADER_REASON()])?;
            self.begin_table_body()?;
            for thing in &missing_punches {
                let name = util::control_point_name(event_db, thing.control_id, NameStyle::Medium)?;
                self.write_table_row(&[&name, &thing.what])?;
            }
            self.end_table_body()?;
            self.end_table()?;
        }

        // Missing points (score course only)
        let missing_scores = self.missing_scores(event_db)?;
        if !missing_scores.is_empty() {
            problem_found = true;

            self.write_h2(report_text::EVENT_AUDIT_MISSING_SCORES())?;
            self.begin_table_kind("", 3, &["leftalign", "leftalign", "leftalign"])?;
            self.write_table_header_row(&[
                report_text::COLUMN_HEADER_COURSE(),
                report_text::COLUMN_HEADER_CONTROL(),
                report_text::COLUMN_HEADER_REASON(),
            ])?;
            self.begin_table_body()?;
            for thing in &missing_scores {
                let course_name = event_db.get_course(thing.course_id)?.name.clone();
                let control_name = util::control_point_name(event_db, thing.control_id, NameStyle::Medium)?;
                self.write_table_row(&[&course_name, &control_name, &thing.what])?;
            }
            self.end_table_body()?;
            self.end_table()?;
        }

        // If none of the above, then "no problems found".
        if !problem_found {
            self.start_para()?;
            self.write_text(report_text::EVENT_AUDIT_NO_PROBLEMS())?;
            self.end_para()?;
        }

        self.finish_report()
    }

    /// Creates the report of the relay variations of a course (`CreateRelayVariationReport`).
    pub fn create_relay_variation_report(
        &mut self,
        variation_report_data: &VariationReportData,
    ) -> ReportResult<String> {
        let course_name = &variation_report_data.course_name;
        let relay_variations = &variation_report_data.relay_variations;

        self.init_report()?;

        self.write_h1(&format_text(report_text::RELAY_VARIATION_TITLE(), &[course_name]))?;

        for branch_warning in relay_variations.get_branch_warnings() {
            let codes_more = branch_warning.code_more.iter().map(char::to_string).collect::<Vec<_>>().join(", ");
            let codes_less = branch_warning.code_less.iter().map(char::to_string).collect::<Vec<_>>().join(", ");
            self.write_para(&format_text(
                report_text::RELAY_VARIATION_BRANCH_WARNING(),
                &[
                    &branch_warning.control_code,
                    &branch_warning.num_more.to_string(),
                    &codes_more,
                    &branch_warning.num_less.to_string(),
                    &codes_less,
                ],
            ))?;
        }

        let number_of_legs = relay_variations.number_of_legs();
        let leg_count = usize::try_from(number_of_legs).unwrap_or(0);
        let mut classes: Vec<&str> = vec!["leftalign"];
        classes.extend(std::iter::repeat_n("rightalign", leg_count));

        self.begin_table_kind("", classes.len(), &classes)?;

        // Write the header row.
        self.begin_table_head()?;
        self.begin_table_row()?;
        self.write_table_header_cell("")?;
        for i in 1..=number_of_legs {
            self.write_table_header_cell(&format_text(report_text::RELAY_VARIATION_LEG_HEADER(), &[&i.to_string()]))?;
        }
        self.end_table_row()?;
        self.end_table_head()?;

        self.begin_table_body()?;
        // Write the relay variation rows. Table rule after every 3rd line
        for team_number in relay_variations.first_team_number()..=relay_variations.last_team_number() {
            let kind = if team_number % 3 == 0 { "tablerule" } else { "" };
            self.begin_table_row()?;
            self.write_table_cell_kind(
                kind,
                &format_text(report_text::RELAY_VARIATION_TEAM_NUMBER(), &[&team_number.to_string()]),
            )?;
            for leg_number in 1..=number_of_legs {
                let variation: VariationInfo = relay_variations.get_variation(team_number, leg_number)?;
                self.write_table_cell_kind(kind, &variation.code_string)?;
            }
            self.end_table_row()?;
        }
        self.end_table_body()?;

        self.end_table()?;

        self.finish_report()
    }

    /// Creates the report shown when no relay teams have been created (`CreateRelayVariationNotCreated`).
    pub fn create_relay_variation_not_created(&mut self) -> ReportResult<String> {
        self.init_report()?;

        self.write_para(report_text::RELAY_VARIATION_NO_TEAMS())?;

        self.finish_report()
    }

    /// Creates a test report that exercises every writing helper (`CreateTestReport`).
    pub fn create_test_report(&mut self, _event_db: &EventDB) -> ReportResult<String> {
        self.init_report()?;

        self.write_h1("Test Report")?;
        self.write_h2("Heading & cool stuph 2")?;
        self.write_para("The first paragraph: x+3 < 4")?;
        self.write_para_kind("coolclass", "The second paragraph")?;

        self.start_para_kind("coolclass")?;
        self.write_text("This is the start of paragraph, with ")?;
        self.write_styled_text("bold", TextEffects::BOLD)?;
        self.write_text(" text and ")?;
        self.write_styled_text("italic", TextEffects::ITALIC)?;
        self.write_text(" text and ")?;
        self.write_styled_text("underline", TextEffects::UNDERLINE)?;
        self.write_text(" text and ")?;
        self.write_styled_text("strikeout", TextEffects::STRIKEOUT)?;
        self.write_text(" text and ")?;
        self.write_styled_text("combo", TextEffects::BOLD | TextEffects::UNDERLINE)?;
        self.write_text(" text. ")?;
        self.end_para()?;

        self.write_para_kind("paraclass", "This is a paragraph with style paraclass")?;

        self.begin_table(3)?;
        self.write_table_header_row(&["Column 1", "Column 2", "Column 3"])?;
        self.begin_table_body()?;
        self.write_table_row(&["row1col1", "row1col2", "row1col3"])?;
        self.write_table_row(&["", "row2col2", "row2col3"])?;
        self.begin_table_row()?;
        self.write_table_cell("row3col1")?;
        self.write_table_cell("row3col2")?;
        self.write_table_cell("row3col3")?;
        self.end_table_row()?;
        self.begin_table_row()?;
        self.write_spanned_table_cell(2, "row3col1and2")?;
        self.write_table_cell("row3col3")?;
        self.end_table_row()?;
        self.end_table_body()?;
        self.end_table()?;

        self.begin_table_kind("tableClass", 5, &["col1Class", "col2Class"])?;
        self.begin_table_head()?;
        self.begin_table_row()?;
        self.write_table_header_cell("")?; // null in C#
        self.write_table_header_cell_kind("myklass", "row1col2")?;
        self.write_table_header_cell("row1col3")?;
        self.write_table_header_cell("")?;
        self.write_table_header_cell_kind("anotherclass", "row1col5")?;
        self.end_table_row()?;
        self.end_table_head()?;

        self.begin_table_body()?;
        self.begin_table_row()?;
        self.write_table_cell("row2col1")?;
        self.write_table_cell_kind("myklass", "row2col2")?;
        self.write_table_cell("row2col3")?;
        self.write_table_cell("")?;
        self.write_table_cell("row2col5")?;
        self.end_table_row()?;
        self.end_table_body()?;

        self.end_table()?;

        self.finish_report()
    }
}

impl MissingThing {
    /// A missing thing of a course, with the reason (`MissingThing(courseId, what, why)`).
    fn for_course(course_id: Id<Course>, what: &str, why: &str) -> MissingThing {
        MissingThing { control_id: Id::none(), course_id, what: what.to_string(), why: why.to_string() }
    }

    /// A missing thing of a control, with the reason (`MissingThing(controlId, what, why)`).
    fn for_control(control_id: Id<ControlPoint>, what: &str, why: &str) -> MissingThing {
        MissingThing { control_id, course_id: Id::none(), what: what.to_string(), why: why.to_string() }
    }

    /// A missing thing of a control, without a reason (`MissingThing(controlId, what)`).
    fn for_control_only(control_id: Id<ControlPoint>, what: &str) -> MissingThing {
        MissingThing::for_control(control_id, what, "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_map_util::NoMapProbe;
    use crate::undo::UndoMgr;
    use std::fs;
    use std::path::PathBuf;

    /// The culture of the C# suite.
    const CULTURE: &str = "en-US";

    /// The absolute path of a file in `reports` of the test data (`TestUtil.GetTestFile(@"reports\name")`).
    fn report_file(name: &str) -> PathBuf {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        manifest.join("../../reference/corpus-fase2/TestFiles/reports").join(name)
    }

    /// `Setup(basename)` of `ReportTests`: a new event database loaded from a test file and validated.
    fn setup(basename: &str) -> EventDB {
        let mut event_db = EventDB::new(UndoMgr::new(10));
        event_db.load(&report_file(basename).to_string_lossy(), CULTURE, &NoMapProbe).unwrap();
        event_db.validate().unwrap();
        event_db
    }

    /// `TextFileTestUtil.CompareTextFileBaseline`: the lines of the result and of the expected file are equal, in
    /// order (`ReadLine` ignores the kind of line end).
    fn compare_baseline(result: &str, expected_name: &str) {
        let expected = fs::read_to_string(report_file(expected_name)).unwrap();
        let actual_lines: Vec<&str> = result.lines().collect();
        let expected_lines: Vec<&str> = expected.lines().collect();
        assert_eq!(actual_lines, expected_lines, "the report does not match {expected_name}");
    }

    /// One test of `ReportTests`: set up the event, create the report, compare it with the expected file.
    fn check(basename: &str, expected_name: &str, create: impl FnOnce(&mut Reports, &EventDB) -> ReportResult<String>) {
        let event_db = setup(basename);
        let mut reports = Reports::new(CULTURE);
        let result = create(&mut reports, &event_db).unwrap();
        compare_baseline(&result, expected_name);
    }

    /// C#: `ReportTests.CourseLoad1`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn course_load1() {
        check("marymoor2.coursescribe", "CourseLoad1_expected.html", |r, db| r.create_load_report(db));
    }

    /// C#: `ReportTests.CourseLoad2`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn course_load2() {
        check("marymoor3.coursescribe", "CourseLoad2_expected.html", |r, db| r.create_load_report(db));
    }

    /// C#: `ReportTests.CourseLoad3`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn course_load3() {
        check("visitload.ppen", "CourseLoad3_expected.html", |r, db| r.create_load_report(db));
    }

    /// C#: `ReportTests.CrossRef`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn cross_ref() {
        check("marymoor4.coursescribe", "CrossRef_expected.html", |r, db| r.create_cross_reference_report(db));
    }

    /// C#: `ReportTests.NearbyControls1`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn nearby_controls1() {
        check("close1.ppen", "NearbyControls1_expected.html", |r, db| r.create_event_audit_report(db));
    }

    /// C#: `ReportTests.NearbyControls2`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn nearby_controls2() {
        check("close2.ppen", "NearbyControls2_expected.html", |r, db| r.create_event_audit_report(db));
    }

    /// C#: `ReportTests.DuplicatedControls`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn duplicated_controls() {
        check("dupcontrol.ppen", "DuplicatedControls_expected.html", |r, db| r.create_event_audit_report(db));
    }

    /// C#: `ReportTests.LegsBothDirections`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn legs_both_directions() {
        check("reversal.ppen", "LegsBothDirections_expected.html", |r, db| r.create_event_audit_report(db));
    }

    /// C#: `ReportTests.EventAudit`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn event_audit() {
        check("marymoor6.ppen", "EventAudit_expected.html", |r, db| r.create_event_audit_report(db));
    }

    /// C#: `ReportTests.CourseSummary`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn course_summary() {
        check("marymoor.coursescribe", "CourseSummary_expected.html", |r, db| r.create_course_summary_report(db));
    }

    /// C#: `ReportTests.CourseSummary2`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn course_summary2() {
        check("relay1.ppen", "CourseSummary2_expected.html", |r, db| r.create_course_summary_report(db));
    }

    /// C#: `ReportTests.LegLength`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn leg_length() {
        check("marymoor5.ppen", "LegLength_expected.html", |r, db| r.create_leg_length_report(db));
    }

    /// C#: `ReportTests.LegLength2`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn leg_length2() {
        check("relay2.ppen", "LegLength2_expected.html", |r, db| r.create_leg_length_report(db));
    }

    /// C#: `ReportTests.TestReport`.
    #[test]
    #[ignore = "precisa da referência C# (ver docs/TESTES-EXCLUIDOS.md)"]
    fn test_report() {
        check("marymoor.coursescribe", "TestReport_expected.html", |r, db| r.create_test_report(db));
    }

    /// The report shown before relay teams exist is one paragraph with the neutral text.
    #[test]
    fn relay_variation_not_created() {
        let mut reports = Reports::new(CULTURE);
        let result = reports.create_relay_variation_not_created().unwrap();
        assert_eq!(
            result,
            "\r\n  <p>No relay teams have been defined yet. Selected the desired number of teams and legs and press the \"Assign Variations\" button.</p>\r\n\r\n"
        );
    }

    /// `string.Format` placeholders are replaced once and in any order.
    #[test]
    fn format_text_replaces_placeholders() {
        assert_eq!(format_text("{1} then {0} and {1} {2", &["a", "{0}"]), "{0} then a and {0} {2");
        assert_eq!(decimal_separator("en-US"), ".");
        assert_eq!(decimal_separator("pt-PT"), ",");
    }
}
