//! `SymbolDB.cs` (phase 3, batch 16a): the database of the control description symbols, read from the symbols
//! XML file: the languages ([`SymbolLanguage`]), the symbols ([`Symbol`]: kind, id, names and texts per
//! language, standards, strokes) and the lookup by id in the current standard (2004 or 2018).
//!
//! The symbols file of the program (`PurplePenCore/symbols.xml`, byte-identical) is embedded
//! ([`SYMBOLS_XML`]); [`SymbolDB::from_embedded`] reads it as `new SymbolDB(Util.GetFileInAppDirectory("symbols.xml"))`
//! does. [`SymbolDB::new`] reads any file, as the tests and the localization ([`crate::description_localize`]) do.
//!
//! Deviations (each documented where it applies):
//! - **Errors returned**: where C# throws (`KeyNotFoundException`, `InvalidOperationException` of `First`, a
//!   duplicate key of `Dictionary.Add`, `XmlFileFormatException`), an error value ([`DescriptionError`]).
//! - **Symbol identity**: a symbol is shared as `Arc<Symbol>`; C# reference identity (`AreSame`, `object.Equals`
//!   of the description boxes) is `Arc::ptr_eq`.
//! - **Languages seen by a symbol**: a C# symbol asks its `SymbolDB` for the language (the default noun case of
//!   `FindBestText`); here each symbol keeps the language table read with it. A reload creates new symbols, so
//!   the symbols of the current database always see its languages (only a symbol kept from before a reload
//!   sees the old table).
//! - **Services explicit**: the bitmap target of the toolbox icon of [`Symbol::create_symdef`]
//!   (`Services.BitmapGraphicsTargetProvider`) is an argument; without one the definition has no toolbox icon. The
//!   target comes from `BitmapGraphicsTargetProvider::create_toolbox_icon_target` (decision D28: the Skia back end
//!   draws the icons with the anti-aliasing of the Skia of the C# code).

use crate::core_map_util::create_toolbox_icon;
use crate::errors::MapUsageException;
use crate::geometry::{PointF, RectangleF};
use crate::matrix::Matrix;
use crate::net_format::FormatError;
use crate::object_store::ObjectStoreError;
use crate::query_event::QueryError;
use crate::sym_path::{PointKind, SymPath, SymPathWithHoles};
use crate::symbol_text::SymbolText;
use crate::xml_input::{XmlInput, XmlInputError};
use pp_graphics::cmyk_color::{CmykColor, DefaultColorConverter};
use pp_graphics::color::Color;
use pp_graphics::fill_mode::AreaFillMode;
use pp_graphics::graphics_target::{
    BitmapGraphicsTargetProvider, GraphicsError, GraphicsKey, GraphicsPathPart, GraphicsPathPartKind, GraphicsTarget,
};
use pp_graphics::line_cap::LineCapMode;
use pp_graphics::line_join::LineJoinMode;
use pp_graphics::sym_color::SymColor;
use pp_map::glyph::Glyph;
use pp_map::map::Map;
use pp_map::sym_def::{PointSymDef, SymDef, SymDefHandle};
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// The symbols file of the program (`PurplePenCore/symbols.xml`, byte-identical, 685 980 bytes), embedded.
pub static SYMBOLS_XML: &[u8] = include_bytes!("../data/symbols.xml");

/// The name used for the embedded symbols file in messages (`symbols.xml` of the application folder).
pub const SYMBOLS_XML_NAME: &str = "symbols.xml";

/// The two-letter UI language of the C# reference runs (`Util.CurrentLangName()` with the en-US UI culture),
/// used for the name of the definitions of [`Symbol::create_symdef`].
pub const UI_LANG_NAME: &str = "en";

// ---------------------------------------------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------------------------------------------

/// The errors of the description layer (symbol database, textifier, description formatter, localization): the
/// .NET exceptions of the C# code as values.
#[derive(Debug, Clone, PartialEq)]
pub enum DescriptionError {
    /// Reading the symbols XML failed (`XmlFileFormatException`, `XmlException`, `IOException`).
    Xml(XmlInputError),
    /// A file could not be read or written (`IOException`).
    Io(String),
    /// No symbol has the id (`KeyNotFoundException` of the dictionary).
    KeyNotFound(String),
    /// A sequence had no matching element, or an operation was not valid (`InvalidOperationException`).
    InvalidOperation(String),
    /// A duplicate key or a bad argument (`ArgumentException`).
    Argument(String),
    /// A badly formed composite format, or a null format text (`FormatException`, `ArgumentNullException`).
    Format(String),
    /// A null reference of the C# code (`NullReferenceException`), for example a symbol node without a name.
    NullReference(String),
    /// A query of the event failed.
    Query(QueryError),
    /// An id is not in the event database.
    Store(ObjectStoreError),
    /// The map refused a change (`MapUsageException`).
    Map(MapUsageException),
    /// A drawing operation failed.
    Graphics(GraphicsError),
}

/// The result of the description layer.
pub type DescriptionResult<T> = Result<T, DescriptionError>;

impl fmt::Display for DescriptionError {
    /// Writes the message of the error.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DescriptionError::Xml(e) => write!(f, "{e}"),
            DescriptionError::Query(e) => write!(f, "{e}"),
            DescriptionError::Store(e) => write!(f, "{e}"),
            DescriptionError::Map(e) => write!(f, "{e}"),
            DescriptionError::Graphics(e) => write!(f, "{e}"),
            DescriptionError::Io(m)
            | DescriptionError::KeyNotFound(m)
            | DescriptionError::InvalidOperation(m)
            | DescriptionError::Argument(m)
            | DescriptionError::Format(m)
            | DescriptionError::NullReference(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for DescriptionError {}

impl From<XmlInputError> for DescriptionError {
    fn from(e: XmlInputError) -> Self {
        DescriptionError::Xml(e)
    }
}

impl From<QueryError> for DescriptionError {
    fn from(e: QueryError) -> Self {
        DescriptionError::Query(e)
    }
}

impl From<ObjectStoreError> for DescriptionError {
    fn from(e: ObjectStoreError) -> Self {
        DescriptionError::Store(e)
    }
}

impl From<MapUsageException> for DescriptionError {
    fn from(e: MapUsageException) -> Self {
        DescriptionError::Map(e)
    }
}

impl From<GraphicsError> for DescriptionError {
    fn from(e: GraphicsError) -> Self {
        DescriptionError::Graphics(e)
    }
}

impl From<FormatError> for DescriptionError {
    fn from(e: FormatError) -> Self {
        DescriptionError::Format(e.message)
    }
}

impl From<pp_dotnet::error::DotNetError> for DescriptionError {
    fn from(e: pp_dotnet::error::DotNetError) -> Self {
        DescriptionError::Format(e.to_string())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// SymbolLanguage
// ---------------------------------------------------------------------------------------------------------------

/// A language that symbols can be described in (`SymbolLanguage`).
#[derive(Debug, Clone, Default)]
pub struct SymbolLanguage {
    /// The name of the language, in that language (`Name`).
    pub name: String,
    /// The language id, such as `en` or `pt-BR` (`LangId`).
    pub lang_id: String,
    /// Nouns have plural forms (`PluralNouns`).
    pub plural_nouns: bool,
    /// Modifiers have plural forms (`PluralModifiers`).
    pub plural_modifiers: bool,
    /// Modifiers agree in gender (`GenderModifiers`).
    pub gender_modifiers: bool,
    /// The genders, `None` when the attribute is missing (`Genders`, null in C#).
    pub genders: Option<Vec<String>>,
    /// Modifiers agree in case (`CaseModifiers`).
    pub case_modifiers: bool,
    /// The noun cases, `None` when the attribute is missing (`Cases`, null in C#).
    pub cases: Option<Vec<String>>,
}

impl PartialEq for SymbolLanguage {
    /// `Equals`: as in C#, the name, id, plural and gender flags and the genders; the case flag and the cases are
    /// not compared.
    fn eq(&self, other: &SymbolLanguage) -> bool {
        other.name == self.name
            && other.lang_id == self.lang_id
            && other.plural_nouns == self.plural_nouns
            && other.plural_modifiers == self.plural_modifiers
            && other.gender_modifiers == self.gender_modifiers
            && other.genders == self.genders
    }
}

impl fmt::Display for SymbolLanguage {
    /// `ToString`: `SymbolLanguage: <lang>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SymbolLanguage: {}", self.lang_id)
    }
}

impl SymbolLanguage {
    /// A language with all its fields (the constructor with arguments).
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        lang_id: &str,
        plural_nouns: bool,
        plural_modifiers: bool,
        gender_modifiers: bool,
        genders: Option<&[&str]>,
        case_modifiers: bool,
        cases: Option<&[&str]>,
    ) -> SymbolLanguage {
        let owned = |v: Option<&[&str]>| v.map(|v| v.iter().map(|s| s.to_string()).collect());
        SymbolLanguage {
            name: name.to_string(),
            lang_id: lang_id.to_string(),
            plural_nouns,
            plural_modifiers,
            gender_modifiers,
            genders: owned(genders),
            case_modifiers,
            cases: owned(cases),
        }
    }

    /// Reads a `language` element (`ReadXml`). As in C#, the case flag is read from `case-modifiers`, although the
    /// symbols file of the program spells it `case-modifers`.
    pub fn read_xml(&mut self, xmlinput: &mut XmlInput) -> Result<(), XmlInputError> {
        xmlinput.check_element("language")?;
        self.lang_id = xmlinput.get_attribute_string("lang")?;
        self.plural_nouns = xmlinput.get_attribute_bool_or("plural-nouns", false)?;
        self.plural_modifiers = xmlinput.get_attribute_bool_or("plural-modifiers", false)?;
        self.gender_modifiers = xmlinput.get_attribute_bool_or("gender-modifiers", false)?;
        self.case_modifiers = xmlinput.get_attribute_bool_or("case-modifiers", false)?;
        let genders = xmlinput.get_attribute_string_or("genders", "");
        if !genders.is_empty() {
            self.genders = Some(genders.split(',').map(str::to_string).collect());
        }
        let cases = xmlinput.get_attribute_string_or("cases", "");
        if !cases.is_empty() {
            self.cases = Some(cases.split(',').map(str::to_string).collect());
        }
        self.name = xmlinput.get_content_string()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Symbol strokes
// ---------------------------------------------------------------------------------------------------------------

/// The kinds of symbol strokes (`Symbol.SymbolStrokes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SymbolStrokeKind {
    /// No stroke (`None`).
    #[default]
    None,
    /// A filled circle (`Disc`).
    Disc,
    /// A circle outline (`Circle`).
    Circle,
    /// Connected lines (`Polyline`).
    Polyline,
    /// A closed outline (`Polygon`).
    Polygon,
    /// A filled polygon (`FilledPolygon`).
    FilledPolygon,
    /// Bezier curves (`PolyBezier`).
    PolyBezier,
    /// Filled Bezier curves (`FilledPolyBezier`).
    FilledPolyBezier,
}

/// One stroke of a symbol (`Symbol.SymbolStroke`), in the box from -100 to 100.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SymbolStroke {
    /// The kind (`kind`).
    pub kind: SymbolStrokeKind,
    /// The line thickness (`thickness`).
    pub thickness: f32,
    /// The radius of a circle or disc (`radius`).
    pub radius: f32,
    /// The line ends (`ends`); the C# default (`Flat`, value 0) when not read.
    pub ends: LineCapMode,
    /// The line corners (`corners`); the C# default (`Miter`, value 0) when not read.
    pub corners: LineJoinMode,
    /// The points (`points`).
    pub points: Vec<PointF>,
}

/// The two parts of a Bezier path: the start point, then the Bezier points (`CreateBezierPath`). An error
/// for a stroke without points (C# throws on `points[0]`).
fn create_bezier_path(points: &[PointF]) -> Result<Vec<GraphicsPathPart>, GraphicsError> {
    let (first, rest) =
        points.split_first().ok_or_else(|| GraphicsError::InvalidOperation("Bezier stroke without points".into()))?;
    Ok(vec![
        GraphicsPathPart::new(GraphicsPathPartKind::Start, vec![*first]),
        GraphicsPathPart::new(GraphicsPathPartKind::Beziers, rest.to_vec()),
    ])
}

/// The first point of a stroke, or an error (C# throws on `points[0]`).
fn first_point(points: &[PointF]) -> Result<PointF, GraphicsError> {
    points.first().copied().ok_or_else(|| GraphicsError::InvalidOperation("Symbol stroke without points".into()))
}

impl SymbolStroke {
    /// Draws the stroke in a color (`Draw`).
    pub fn draw(&self, g: &mut dyn GraphicsTarget, color: CmykColor) -> Result<(), GraphicsError> {
        let brush = GraphicsKey::new();
        let pen = GraphicsKey::new();
        if matches!(
            self.kind,
            SymbolStrokeKind::Circle
                | SymbolStrokeKind::Polyline
                | SymbolStrokeKind::Polygon
                | SymbolStrokeKind::PolyBezier
        ) {
            g.create_pen(pen, color, self.thickness, self.ends, self.corners, 5.0)?;
        } else {
            g.create_solid_brush(brush, color)?;
        }
        match self.kind {
            SymbolStrokeKind::Disc => g.fill_ellipse(brush, first_point(&self.points)?, self.radius, self.radius),
            SymbolStrokeKind::Circle => g.draw_ellipse(pen, first_point(&self.points)?, self.radius, self.radius),
            SymbolStrokeKind::Polyline => g.draw_polyline(pen, &self.points),
            SymbolStrokeKind::Polygon => g.draw_polygon(pen, &self.points),
            SymbolStrokeKind::FilledPolygon => g.fill_polygon(brush, &self.points, AreaFillMode::Alternate),
            SymbolStrokeKind::PolyBezier => g.draw_path_parts(pen, &create_bezier_path(&self.points)?),
            SymbolStrokeKind::FilledPolyBezier => {
                g.fill_path_parts(brush, &create_bezier_path(&self.points)?, AreaFillMode::Alternate)
            }
            // `Debug.Fail` in C#: nothing is drawn.
            SymbolStrokeKind::None => Ok(()),
        }
    }

    /// Adds the stroke to a glyph of a map, for a box of the given size in mm (`AddToMapGlyph`).
    pub fn add_to_map_glyph(
        &self,
        glyph: &mut Glyph,
        color: &Arc<SymColor>,
        box_size: f32,
    ) -> Result<(), DescriptionError> {
        let scale_factor = box_size / 200.0; // symbols are designed in a box from -100 to 100.
        let scaled = |p: &PointF| PointF::new(p.x * scale_factor, p.y * scale_factor);
        let pts = &self.points;
        match self.kind {
            SymbolStrokeKind::Disc => {
                glyph.add_filled_circle(
                    Arc::clone(color),
                    scaled(&first_point(pts)?),
                    self.radius * 2.0 * scale_factor,
                );
            }
            SymbolStrokeKind::Circle => {
                glyph.add_circle(
                    Arc::clone(color),
                    scaled(&first_point(pts)?),
                    self.thickness * scale_factor,
                    (self.radius * 2.0 + self.thickness) * scale_factor,
                );
            }
            SymbolStrokeKind::Polyline => {
                let points: Vec<PointF> = pts.iter().map(scaled).collect();
                let path = SymPath::with_kinds(&points, &vec![PointKind::Normal; points.len()])?;
                glyph.add_line(Arc::clone(color), path, self.thickness * scale_factor, self.corners, self.ends);
            }
            SymbolStrokeKind::Polygon => {
                let path = closed_path(pts, scale_factor)?;
                let cap = if self.corners == LineJoinMode::Round { LineCapMode::Round } else { LineCapMode::Flat };
                glyph.add_line(Arc::clone(color), path, self.thickness * scale_factor, self.corners, cap);
            }
            SymbolStrokeKind::FilledPolygon => {
                let path = closed_path(pts, scale_factor)?;
                glyph.add_area(Arc::clone(color), SymPathWithHoles::new(path, None));
            }
            SymbolStrokeKind::PolyBezier => {
                let path = bezier_sym_path(pts, scale_factor)?;
                glyph.add_line(Arc::clone(color), path, self.thickness * scale_factor, self.corners, self.ends);
            }
            SymbolStrokeKind::FilledPolyBezier => {
                let path = bezier_sym_path(pts, scale_factor)?;
                glyph.add_area(Arc::clone(color), SymPathWithHoles::new(path, None));
            }
            // `Debug.Fail` in C#: nothing is added.
            SymbolStrokeKind::None => {}
        }
        Ok(())
    }
}

/// The scaled points of a polygon with the first point repeated at the end, as a path.
fn closed_path(pts: &[PointF], scale_factor: f32) -> Result<SymPath, DescriptionError> {
    let mut points: Vec<PointF> = pts.iter().map(|p| PointF::new(p.x * scale_factor, p.y * scale_factor)).collect();
    let first = *points.first().ok_or_else(|| DescriptionError::InvalidOperation("Polygon without points".into()))?;
    points.push(first);
    Ok(SymPath::with_kinds(&points, &vec![PointKind::Normal; points.len()])?)
}

/// The scaled points of Bezier curves as a path: every third point is a normal point, the others controls.
fn bezier_sym_path(pts: &[PointF], scale_factor: f32) -> Result<SymPath, DescriptionError> {
    let points: Vec<PointF> = pts.iter().map(|p| PointF::new(p.x * scale_factor, p.y * scale_factor)).collect();
    let kinds: Vec<PointKind> =
        (0..points.len()).map(|i| if i % 3 == 0 { PointKind::Normal } else { PointKind::BezierControl }).collect();
    Ok(SymPath::with_kinds(&points, &kinds)?)
}

// ---------------------------------------------------------------------------------------------------------------
// Symbol
// ---------------------------------------------------------------------------------------------------------------

/// Finds the best matching text (`FindBestText`). `gender` empty means "don't care", as null or empty in C#; an
/// empty `noun_case` prefers the first case of the language when the language has case modifiers.
fn find_best_text<'t>(
    languages: &[SymbolLanguage],
    texts: &'t [SymbolText],
    language: &str,
    plural: bool,
    gender: &str,
    noun_case: &str,
) -> Option<&'t SymbolText> {
    let mut best = 99999;
    let mut best_sym_text = None;
    let mut default_noun_case = "";
    if let Some(symbol_language) = languages.iter().find(|l| l.lang_id == language)
        && symbol_language.case_modifiers
        && let Some(first) = symbol_language.cases.as_ref().and_then(|c| c.first())
    {
        default_noun_case = first;
    }

    for symtext in texts {
        let mut metric = 0;
        if symtext.lang != language && symtext.lang != "en" {
            metric += 100;
        }
        if symtext.lang != language && symtext.lang == "en" {
            // English is most preferred if no language match.
            metric += 50;
        }
        if symtext.plural != plural {
            metric += 10;
        }
        if !gender.is_empty() && symtext.gender != gender {
            metric += 5;
        }
        if !noun_case.is_empty() && symtext.case != noun_case {
            metric += 3;
        }
        // `symtext.Case != null` is always true in C# (the case is never null).
        if noun_case.is_empty() && symtext.case != default_noun_case {
            metric += 1;
        }
        if metric < best {
            best = metric;
            best_sym_text = Some(symtext);
        }
    }
    best_sym_text
}

/// A graphical symbol of the control descriptions, with its names and texts (`Symbol`).
#[derive(Debug, Clone)]
pub struct Symbol {
    /// The order of the symbol in the file, from 1 (`SortOrder`).
    sort_order: i32,
    /// The usual column of the symbol (`kind`).
    kind: char,
    /// Sizes are depths rather than heights (`sizeIsDepth`).
    size_is_depth: bool,
    /// The id, usually the IOF number (`id`).
    id: String,
    /// The id of the symbol to use in another standard (`replacementId`).
    replacement_id: Option<String>,
    /// The names by language (`name`).
    name: HashMap<String, String>,
    /// The texts (`texts`).
    texts: Vec<SymbolText>,
    /// The standards the symbol belongs to; `None` for all (`standards`).
    standards: Option<Vec<String>>,
    /// The strokes (`strokes`).
    strokes: Vec<SymbolStroke>,
    /// The languages of the database the symbol was read with (deviation: C# asks its `symbolDB`).
    languages: Arc<Vec<SymbolLanguage>>,
}

impl Symbol {
    /// An empty symbol with a sort order (`new Symbol(symbolDB, sortOrder)`).
    fn new(sort_order: i32) -> Symbol {
        Symbol {
            sort_order,
            kind: '\0',
            size_is_depth: false,
            id: String::new(),
            replacement_id: None,
            name: HashMap::new(),
            texts: Vec::new(),
            standards: None,
            strokes: Vec::new(),
            languages: Arc::new(Vec::new()),
        }
    }

    /// The order of the symbol in the file (`SortOrder`).
    pub fn sort_order(&self) -> i32 {
        self.sort_order
    }

    /// The usual column of the symbol; `X`, `Y`, `Z` are finish or special directive kinds (`Kind`).
    pub fn kind(&self) -> char {
        self.kind
    }

    /// The id, usually the IOF number (`Id`).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The id to use when this one does not exist in the current standard (`ReplacementId`).
    pub fn replacement_id(&self) -> Option<&str> {
        self.replacement_id.as_deref()
    }

    /// Sizes are depths rather than heights (`SizeIsDepth`).
    pub fn size_is_depth(&self) -> bool {
        self.size_is_depth
    }

    /// An 8-box wide symbol: by convention, a kind of `U` or more (`IsWide`).
    pub fn is_wide(&self) -> bool {
        self.kind >= 'U'
    }

    /// The texts of the symbol (`SymbolTexts`).
    pub fn symbol_texts(&self) -> &[SymbolText] {
        &self.texts
    }

    /// The strokes of the symbol (`strokes`, internal to the tests in C#).
    pub fn strokes(&self) -> &[SymbolStroke] {
        &self.strokes
    }

    /// The name of the symbol in a language, falling back to the main language, then English (`GetName`).
    pub fn get_name(&self, language: &str) -> Option<&str> {
        if let Some(name) = self.name.get(language) {
            return Some(name);
        }
        // Try with just the language code.
        if let Some(index) = language.find('-')
            && let Some(name) = self.name.get(&language[..index])
        {
            return Some(name);
        }
        // Try with English.
        self.name.get("en").map(String::as_str)
    }

    /// Whether the symbol belongs to a standard; a symbol without standards belongs to all (`InStandard`).
    pub fn in_standard(&self, std: &str) -> bool {
        match &self.standards {
            None => true,
            Some(standards) => standards.iter().any(|s| s == std),
        }
    }

    /// The text of the symbol in text descriptions (`GetText(language)`).
    pub fn get_text(&self, language: &str) -> Option<String> {
        self.get_text_with(language, "", "")
    }

    /// The text for a gender and noun case, empty for "don't care" (`GetText(language, gender, nounCase)`).
    pub fn get_text_with(&self, language: &str, gender: &str, noun_case: &str) -> Option<String> {
        find_best_text(&self.languages, &self.texts, language, false, gender, noun_case).map(|t| t.text.clone())
    }

    /// The case of what this symbol modifies, or empty (`GetModifiedCase(language)`).
    pub fn get_modified_case(&self, language: &str) -> String {
        find_best_text(&self.languages, &self.texts, language, false, "", "")
            .map(|t| t.case_of_modified.clone())
            .unwrap_or_default()
    }

    /// The plural text; the singular when there is none (`GetPluralText`). Empty gender and case mean "don't care".
    pub fn get_plural_text(&self, language: &str, gender: &str, noun_case: &str) -> Option<String> {
        find_best_text(&self.languages, &self.texts, language, true, gender, noun_case).map(|t| t.text.clone())
    }

    /// The gender of the symbol in a language (`GetGender`).
    pub fn get_gender(&self, language: &str) -> Option<String> {
        find_best_text(&self.languages, &self.texts, language, false, "", "").map(|t| t.gender.clone())
    }

    /// The best text of a list of texts (`Symbol.GetBestSymbolText`).
    pub fn get_best_symbol_text(
        symbol_db: &SymbolDB,
        texts: &[SymbolText],
        language: &str,
        plural: bool,
        gender: &str,
        noun_case: &str,
    ) -> Option<String> {
        find_best_text(&symbol_db.languages, texts, language, plural, gender, noun_case).map(|t| t.text.clone())
    }

    /// The case of what a list of texts modifies; `None` when the list is empty (`Symbol.GetModifiedCase`).
    pub fn get_modified_case_of_texts(symbol_db: &SymbolDB, texts: &[SymbolText], language: &str) -> Option<String> {
        find_best_text(&symbol_db.languages, texts, language, false, "", "").map(|t| t.case_of_modified.clone())
    }

    /// Whether a list of texts has a text in a language (`Symbol.ContainsLanguage`).
    pub fn contains_language(texts: &[SymbolText], language: &str) -> bool {
        texts.iter().any(|t| t.lang == language)
    }

    /// The gender of a list of texts (`Symbol.GetSymbolGender`).
    pub fn get_symbol_gender(symbol_db: &SymbolDB, texts: &[SymbolText], language: &str) -> Option<String> {
        find_best_text(&symbol_db.languages, texts, language, false, "", "").map(|t| t.gender.clone())
    }

    /// Whether the symbol has something to draw (`HasVisualImage`).
    pub fn has_visual_image(&self) -> bool {
        !self.strokes.is_empty()
    }

    /// Draws the symbol to fill a rectangle, in a color (`Draw`).
    pub fn draw(&self, g: &mut dyn GraphicsTarget, color: CmykColor, rect: RectangleF) -> Result<(), GraphicsError> {
        let mut mat_new = Matrix::new();
        mat_new.translate((rect.left() + rect.right()) / 2.0, (rect.top() + rect.bottom()) / 2.0);
        if self.kind >= 'T' {
            // An instructional directive that spans 8 columns.
            mat_new.scale(rect.width / 1600.0, -rect.height / 200.0);
        } else {
            // Regular square symbol.
            mat_new.scale(rect.width / 200.0, -rect.height / 200.0);
        }
        g.push_transform(&mat_new)?;
        for stroke in &self.strokes {
            stroke.draw(g, color)?;
        }
        g.pop_transform()
    }

    /// Creates a point definition that puts this symbol on a map in a box of `box_size` mm, and adds it to the
    /// map (`CreateSymdef`). Its name is `Description: ` and the name of the symbol in [`UI_LANG_NAME`]. Deviation:
    /// the target of the toolbox icon (`Services.BitmapGraphicsTargetProvider`) is an argument; with `None` the
    /// definition gets no toolbox icon.
    pub fn create_symdef(
        &self,
        map: &mut Map,
        color: &Arc<SymColor>,
        box_size: f32,
        icon_target_provider: Option<&dyn BitmapGraphicsTargetProvider>,
    ) -> DescriptionResult<Arc<PointSymDef>> {
        let mut glyph = Glyph::new();
        for stroke in &self.strokes {
            stroke.add_to_map_glyph(&mut glyph, color, box_size)?;
        }
        glyph.construction_complete()?;

        // Find a free OCAD id number.
        let symbol_id = map.get_free_symbol_id(800);
        let name = format!("Description: {}", self.get_name(UI_LANG_NAME).unwrap_or(""));
        let symdef = PointSymDef::new(&name, &symbol_id, glyph, false)?;

        // The toolbox image, drawn with the bitmap target.
        if let Some(provider) = icon_target_provider {
            let icon = self.create_toolbox_icon(provider)?;
            symdef.base().set_toolbox_image(icon)?;
        }

        let symdef = Arc::new(symdef);
        map.add_symdef(SymDefHandle::Point(Arc::clone(&symdef)))?;
        Ok(symdef)
    }

    /// The 24 by 24 toolbox icon of the symbol (the drawing part of `CreateSymdef`).
    fn create_toolbox_icon(
        &self,
        provider: &dyn BitmapGraphicsTargetProvider,
    ) -> DescriptionResult<pp_map::toolbox_icon::ToolboxIcon> {
        const ICON_SIZE: i32 = 24;
        let size = ICON_SIZE as f32;
        let icon_rect = RectangleF::new(0.0, 0.0, size, size);
        let mut gr_target = provider.create_toolbox_icon_target(
            ICON_SIZE,
            ICON_SIZE,
            CmykColor::from_cmyk(0.0, 0.0, 0.0, 0.0),
            Arc::new(DefaultColorConverter),
        )?;
        let white = CmykColor::from_color(Color::from_rgb(255, 255, 255));
        let white_brush = GraphicsKey::new();
        gr_target.create_solid_brush(white_brush, white)?;
        gr_target.fill_rectangle(white_brush, icon_rect)?;
        gr_target.push_anti_aliasing(true)?;
        let black = CmykColor::from_color(Color::from_rgb(0, 0, 0));
        if self.kind >= 'T' {
            // `iconSize / 2` is an integer division in C# (12).
            let half = (ICON_SIZE / 2) as f32;
            gr_target.push_clip_rect(RectangleF::new(0.0, 0.0, half, size))?;
            self.draw(gr_target.as_mut(), black, RectangleF::new(0.0, size / 3.0, size * 8.0 / 3.0, size / 3.0))?;
            gr_target.pop_clip()?;
            gr_target.push_clip_rect(RectangleF::new(half, 0.0, half, size))?;
            self.draw(
                gr_target.as_mut(),
                black,
                RectangleF::new(-size * 5.0 / 3.0, size / 3.0, size * 8.0 / 3.0, size / 3.0),
            )?;
            gr_target.pop_clip()?;
        } else {
            self.draw(gr_target.as_mut(), black, icon_rect)?;
        }
        gr_target.pop_anti_aliasing()?;
        let bitmap = gr_target.finish_bitmap()?;
        Ok(create_toolbox_icon(bitmap.as_ref())?)
    }

    /// Reads the points of a stroke (`ReadPoints`).
    fn read_points(xmlinput: &mut XmlInput) -> Result<Vec<PointF>, XmlInputError> {
        let mut points = Vec::new();
        let mut first = true;
        while xmlinput.find_sub_element(first, &["point"])? {
            points.push(PointF::new(xmlinput.get_attribute_float("x")?, xmlinput.get_attribute_float("y")?));
            xmlinput.skip()?;
            first = false;
        }
        Ok(points)
    }

    /// A line cap from its attribute text (`ToLineCap`).
    fn to_line_cap(s: &str, xmlinput: &XmlInput) -> Result<LineCapMode, XmlInputError> {
        match s {
            "round" => Ok(LineCapMode::Round),
            "flat" => Ok(LineCapMode::Flat),
            _ => Err(xmlinput.bad_xml(&format!("Invalid line end value '{s}'"))),
        }
    }

    /// A line join from its attribute text (`ToLineJoin`).
    fn to_line_join(s: &str, xmlinput: &XmlInput) -> Result<LineJoinMode, XmlInputError> {
        match s {
            "round" => Ok(LineJoinMode::Round),
            "sharp" => Ok(LineJoinMode::Miter),
            _ => Err(xmlinput.bad_xml(&format!("Invalid line end value '{s}'"))),
        }
    }

    /// Reads a `symbol` element (`ReadXml`). A duplicate name language is an error (`Dictionary.Add`).
    fn read_xml(&mut self, xmlinput: &mut XmlInput) -> DescriptionResult<()> {
        xmlinput.check_element("symbol")?;
        self.kind = xmlinput.get_attribute_string("kind")?.chars().next().unwrap_or('\0');
        self.id = xmlinput.get_attribute_string("id")?;
        self.replacement_id = xmlinput.get_attribute_string_option("replacement-id");
        self.size_is_depth = xmlinput.get_attribute_bool_or("size-is-depth", false)?;
        let standard_strings = xmlinput.get_attribute_string_or("standard", "");
        if !standard_strings.is_empty() {
            self.standards = Some(standard_strings.split(',').map(str::to_string).collect());
        }

        let mut first = true;
        let mut strokes = Vec::new();
        let names = [
            "name",
            "text",
            "filled-circle",
            "circle",
            "polygon",
            "filled-polygon",
            "lines",
            "beziers",
            "filled-beziers",
        ];
        while xmlinput.find_sub_element(first, &names)? {
            let mut stroke = SymbolStroke::default();
            let mut is_stroke = true;
            match xmlinput.name().to_string().as_str() {
                "name" => {
                    let language = xmlinput.get_attribute_string("lang")?;
                    let content = xmlinput.get_content_string()?;
                    if self.name.contains_key(&language) {
                        return Err(DescriptionError::Argument(format!(
                            "An item with the same key has already been added. Key: {language}"
                        )));
                    }
                    self.name.insert(language, content);
                    is_stroke = false;
                }
                "text" => {
                    let mut symtext = SymbolText::default();
                    symtext.read_xml(xmlinput)?;
                    self.texts.push(symtext);
                    is_stroke = false;
                }
                "filled-circle" => {
                    stroke.kind = SymbolStrokeKind::Disc;
                    stroke.radius = xmlinput.get_attribute_float("radius")?;
                }
                "circle" => {
                    stroke.kind = SymbolStrokeKind::Circle;
                    stroke.thickness = xmlinput.get_attribute_float("thickness")?;
                    stroke.radius = xmlinput.get_attribute_float("radius")?;
                }
                "polygon" => {
                    stroke.kind = SymbolStrokeKind::Polygon;
                    stroke.thickness = xmlinput.get_attribute_float("thickness")?;
                    stroke.corners =
                        Self::to_line_join(&xmlinput.get_attribute_string_or("corners", "round"), xmlinput)?;
                }
                "filled-polygon" => stroke.kind = SymbolStrokeKind::FilledPolygon,
                "lines" => {
                    stroke.kind = SymbolStrokeKind::Polyline;
                    stroke.thickness = xmlinput.get_attribute_float("thickness")?;
                    stroke.ends = Self::to_line_cap(&xmlinput.get_attribute_string_or("ends", "round"), xmlinput)?;
                    stroke.corners =
                        Self::to_line_join(&xmlinput.get_attribute_string_or("corners", "round"), xmlinput)?;
                }
                "beziers" => {
                    stroke.kind = SymbolStrokeKind::PolyBezier;
                    stroke.thickness = xmlinput.get_attribute_float("thickness")?;
                    stroke.ends = Self::to_line_cap(&xmlinput.get_attribute_string_or("ends", "round"), xmlinput)?;
                }
                "filled-beziers" => stroke.kind = SymbolStrokeKind::FilledPolyBezier,
                _ => {}
            }
            if is_stroke {
                stroke.points = Self::read_points(xmlinput)?;
                strokes.push(stroke);
            }
            first = false;
        }

        // `name == null` can never be true in C# (the dictionary is created with the symbol).
        if self.texts.is_empty() {
            return Err(xmlinput.bad_xml("Missing text element").into());
        }
        self.strokes = strokes;
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// SymbolDB
// ---------------------------------------------------------------------------------------------------------------

/// Where the symbols file of a database comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SymbolSource {
    /// A file on disk.
    File(String),
    /// The embedded symbols file of the program ([`SYMBOLS_XML`]).
    Embedded,
}

/// The database of the description symbols (`SymbolDB`).
#[derive(Debug, Clone)]
pub struct SymbolDB {
    /// The file read (`filename`).
    source: SymbolSource,
    /// The symbols by id; several for an id used differently by the standards (`symbols`).
    symbols: HashMap<String, Vec<Arc<Symbol>>>,
    /// The languages, in file order (`languages`, a dictionary that is never removed from).
    languages: Arc<Vec<SymbolLanguage>>,
    /// The current standard (`currentStandard`).
    current_standard: String,
}

impl SymbolDB {
    /// Reads the symbols file `filename`, with a current standard (`new SymbolDB(filename, standard)`; the C#
    /// default standard is `2004`).
    pub fn new(filename: &str, standard: &str) -> DescriptionResult<SymbolDB> {
        let mut db = SymbolDB {
            source: SymbolSource::File(filename.to_string()),
            symbols: HashMap::new(),
            languages: Arc::new(Vec::new()),
            current_standard: standard.to_string(),
        };
        db.read_symbol_file()?;
        Ok(db)
    }

    /// Reads the embedded symbols file of the program, with a current standard
    /// (`new SymbolDB(Util.GetFileInAppDirectory("symbols.xml"), standard)`).
    pub fn from_embedded(standard: &str) -> DescriptionResult<SymbolDB> {
        let mut db = SymbolDB {
            source: SymbolSource::Embedded,
            symbols: HashMap::new(),
            languages: Arc::new(Vec::new()),
            current_standard: standard.to_string(),
        };
        db.read_symbol_file()?;
        Ok(db)
    }

    /// The file read; `None` for the embedded file (`FileName`).
    pub fn file_name(&self) -> Option<&str> {
        match &self.source {
            SymbolSource::File(name) => Some(name),
            SymbolSource::Embedded => None,
        }
    }

    /// The current standard (`Standard`).
    pub fn standard(&self) -> &str {
        &self.current_standard
    }

    /// Sets the current standard (`Standard` setter).
    pub fn set_standard(&mut self, standard: &str) {
        self.current_standard = standard.to_string();
    }

    /// All the symbols of the current standard, in file order (`AllSymbols`).
    pub fn all_symbols(&self) -> Vec<Arc<Symbol>> {
        let mut all: Vec<Arc<Symbol>> =
            self.symbols.values().flatten().filter(|s| s.in_standard(&self.current_standard)).cloned().collect();
        all.sort_by_key(|s| s.sort_order);
        all
    }

    /// All the languages, in file order (`AllLanguages`).
    pub fn all_languages(&self) -> &[SymbolLanguage] {
        &self.languages
    }

    /// Whether a language id exists (`HasLanguage`).
    pub fn has_language(&self, lang_id: &str) -> bool {
        self.languages.iter().any(|l| l.lang_id == lang_id)
    }

    /// The language of an id, or `None` (`GetLanguage`).
    pub fn get_language(&self, lang_id: &str) -> Option<&SymbolLanguage> {
        self.languages.iter().find(|l| l.lang_id == lang_id)
    }

    /// The symbol of an id in the current standard (the indexer `this[id]`): `KeyNotFound` for an unknown id,
    /// `InvalidOperation` when no symbol of the id is in the current standard.
    pub fn symbol(&self, id: &str) -> DescriptionResult<Arc<Symbol>> {
        self.symbol_from_id(id, &self.current_standard)?.ok_or_else(|| {
            DescriptionError::InvalidOperation(format!(
                "Sequence contains no matching element: symbol '{id}' in standard '{}'",
                self.current_standard
            ))
        })
    }

    /// The symbol of an id in a standard, `None` when the id is not in that standard; `KeyNotFound` for an unknown
    /// id (`SymbolFromId`).
    pub fn symbol_from_id(&self, id: &str, standard: &str) -> DescriptionResult<Option<Arc<Symbol>>> {
        let list = self.symbols.get(id).ok_or_else(|| {
            DescriptionError::KeyNotFound(format!("The given key '{id}' was not present in the dictionary."))
        })?;
        Ok(list.iter().find(|s| s.in_standard(standard)).cloned())
    }

    /// Whether an id exists in a standard (`SymbolExistsInStandard`).
    pub fn symbol_exists_in_standard(&self, id: &str, standard: &str) -> bool {
        self.symbols.get(id).is_some_and(|list| list.iter().any(|s| s.in_standard(standard)))
    }

    /// Reads the symbols file again, after changes to it (`Reload`).
    pub fn reload(&mut self) -> DescriptionResult<()> {
        self.symbols.clear();
        self.languages = Arc::new(Vec::new());
        self.read_symbol_file()
    }

    /// Reads the symbols file (`ReadSymbolFile`).
    fn read_symbol_file(&mut self) -> DescriptionResult<()> {
        let mut sort_order = 1;
        let mut xmlinput = match &self.source {
            SymbolSource::File(name) => XmlInput::from_file(name)?,
            SymbolSource::Embedded => XmlInput::from_bytes(SYMBOLS_XML, SYMBOLS_XML_NAME)?,
        };
        xmlinput.check_element("symbols")?;

        let mut symbols: Vec<Symbol> = Vec::new();
        let mut languages: Vec<SymbolLanguage> = Vec::new();
        let mut first = true;
        while xmlinput.find_sub_element(first, &["symbol", "language"])? {
            if xmlinput.name() == "symbol" {
                let mut symbol = Symbol::new(sort_order);
                sort_order += 1;
                symbol.read_xml(&mut xmlinput)?;
                symbols.push(symbol);
            } else if xmlinput.name() == "language" {
                let mut language = SymbolLanguage::default();
                language.read_xml(&mut xmlinput)?;
                if languages.iter().any(|l| l.lang_id == language.lang_id) {
                    return Err(DescriptionError::Argument(format!(
                        "An item with the same key has already been added. Key: {}",
                        language.lang_id
                    )));
                }
                languages.push(language);
            }
            first = false;
        }

        let languages = Arc::new(languages);
        for mut symbol in symbols {
            symbol.languages = Arc::clone(&languages);
            self.symbols.entry(symbol.id.clone()).or_default().push(Arc::new(symbol));
        }
        self.languages = languages;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded file is the symbols file of the program and reads completely. Its size is counted without the
    /// carriage returns: the repository keeps it with LF line ends, and a Windows checkout may turn them into CRLF.
    #[test]
    fn embedded_symbols_read() {
        let sem_cr = SYMBOLS_XML.iter().filter(|&&b| b != b'\r').count();
        assert_eq!(sem_cr, 670_788);
        let db = SymbolDB::from_embedded("2004").unwrap();
        assert!(db.has_language("en"));
        assert_eq!(db.symbol("1.10").unwrap().get_text("en").as_deref(), Some("knoll"));
        assert!(matches!(db.symbol("no such id"), Err(DescriptionError::KeyNotFound(_))));
        assert!(db.file_name().is_none());
    }
}
