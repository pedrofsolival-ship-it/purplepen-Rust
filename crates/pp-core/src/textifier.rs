//! `Textifier.cs` (phase 3, batch 16a): the text version of a control description ("N side of pit, 2m deep"),
//! from the symbols of a control and the texts of the symbol database, with the custom symbol texts of the event,
//! gender, plural and noun case agreement, and the sizes of column F.
//!
//! Deviations:
//! - **Culture**: C# parses and writes the sizes of column F with the current culture
//!   (`Thread.CurrentCulture`); here the culture is a field of the textifier ([`NumberCulture`]): by default that of
//!   the numbers shown (en-US, the culture of the C# reference runs, unless the program sets another one); it can be
//!   changed with [`Textifier::set_culture`].
//! - **Null texts**: where C# passes a null text, the value is `None`; a null *format* text (C#
//!   `ArgumentNullException` of `string.Format`) is an error, a null *argument* formats as empty, as in .NET.
//! - **Errors returned**: an unknown control or symbol id is an error value instead of an exception.

use crate::event_db::{ControlPoint, ControlPointKind, EventDB};
use crate::net_format;
use crate::object_store::Id;
use crate::symbol_db::{DescriptionError, DescriptionResult, Symbol, SymbolDB};
use pp_dotnet::round_trip;
use std::sync::Arc;

/// The culture used to read and write the numbers of column F (`Thread.CurrentCulture` in C#).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberCulture {
    /// en-US: decimal point `.` (the culture of the C# reference runs).
    #[default]
    EnUs,
    /// fr-FR: decimal comma `,`.
    FrFr,
}

impl NumberCulture {
    /// The decimal separator of the culture.
    fn decimal_separator(self) -> char {
        match self {
            NumberCulture::EnUs => '.',
            NumberCulture::FrFr => ',',
        }
    }
}

/// `double.TryParse(text, NumberStyles.AllowDecimalPoint | AllowLeadingWhite | AllowTrailingWhite, culture)`:
/// digits with at most one decimal separator, surrounded by optional white space; no sign, no group separator,
/// no exponent.
fn try_parse_decimal(text: &str, separator: char) -> Option<f64> {
    // The white space of `NumberStyles`: U+0009 to U+000D and U+0020.
    let is_white = |c: char| matches!(c, '\u{9}'..='\u{D}' | ' ');
    let body = text.trim_matches(is_white);
    let mut digits = 0;
    let mut seen_separator = false;
    let mut normalized = String::with_capacity(body.len());
    for c in body.chars() {
        if c.is_ascii_digit() {
            digits += 1;
            normalized.push(c);
        } else if c == separator && !seen_separator {
            seen_separator = true;
            normalized.push('.');
        } else {
            return None;
        }
    }
    if digits == 0 {
        return None;
    }
    normalized.parse().ok()
}

/// `Convert.ToString(double)` in a culture: the shortest round-trip text with the decimal separator of the culture.
fn double_to_string(value: f64, culture: NumberCulture) -> String {
    let text = round_trip::format_f64(value);
    match culture {
        NumberCulture::EnUs => text,
        NumberCulture::FrFr => text.replace('.', ","),
    }
}

/// `string.Format` with a text that may be null: a null format is an error (`ArgumentNullException`), a null
/// argument formats as empty.
fn format_opt(format: Option<&str>, args: &[Option<&str>]) -> DescriptionResult<String> {
    let format =
        format.ok_or_else(|| DescriptionError::Format("Value cannot be null. (Parameter 'format')".to_string()))?;
    let args: Vec<&str> = args.iter().map(|a| a.unwrap_or("")).collect();
    Ok(net_format::format(format, &args)?)
}

/// Capitalizes the first letter of a string (`CapitalizeFirstLetter`, `char.ToUpperInvariant`). A letter whose
/// upper case is more than one character (for example `ß`) is kept, as the simple case mapping of .NET does.
pub fn capitalize_first_letter(s: Option<&str>) -> Option<String> {
    let s = s?;
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return Some(String::new());
    };
    let mut upper = first.to_uppercase();
    let first_upper = match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => first,
    };
    let mut result = String::with_capacity(s.len());
    result.push(first_upper);
    result.push_str(chars.as_str());
    Some(result)
}

/// The symbols of the columns C to H of a control (`Symbol[]` of `GetSymbols`).
type Symbols = Vec<Option<Arc<Symbol>>>;

/// The symbol of a column, `None` when there is none (C# `symbols[i]`).
fn col(symbols: &Symbols, i: usize) -> Option<&Arc<Symbol>> {
    symbols.get(i).and_then(Option::as_ref)
}

/// Creates the text descriptions of controls (`Textifier`).
#[derive(Debug, Clone)]
pub struct Textifier<'a> {
    /// The event (`eventDB`).
    event_db: &'a EventDB,
    /// The symbols (`symbolDB`).
    symbol_db: &'a SymbolDB,
    /// The language of the texts (`language`).
    language: String,
    /// The culture of the numbers (deviation: `Thread.CurrentCulture` in C#).
    culture: NumberCulture,
}

impl<'a> Textifier<'a> {
    /// A textifier for an event, a symbol database and a language (`new Textifier(eventDB, symbolDB, language)`),
    /// with the decimal separator of the numbers shown (en-US unless the program has set another one).
    pub fn new(event_db: &'a EventDB, symbol_db: &'a SymbolDB, language: &str) -> Textifier<'a> {
        let culture = match crate::util::display_decimal_separator() {
            "," => NumberCulture::FrFr,
            _ => NumberCulture::EnUs,
        };
        Textifier { event_db, symbol_db, language: language.to_string(), culture }
    }

    /// Sets the culture of the numbers (the current culture of C#).
    pub fn set_culture(&mut self, culture: NumberCulture) {
        self.culture = culture;
    }

    /// The text of a control point (`CreateTextForControl`). `distance_text` is the distance, already rounded with
    /// the `m` suffix, for the finish and similar directives, or empty. The custom text of the control wins; a
    /// directive without a symbol gives `None`.
    pub fn create_text_for_control(
        &self,
        control_id: Id<ControlPoint>,
        distance_text: &str,
    ) -> DescriptionResult<Option<String>> {
        self.create_text_for_control_opt(control_id, Some(distance_text))
    }

    /// [`Textifier::create_text_for_control`] with the distance of C#, which can be `null` (`None`): a null
    /// distance becomes a single space before the directive text, as `null + " "` in C# (phase 5, batch 5.2a,
    /// `SelectionDescriber`).
    pub fn create_text_for_control_opt(
        &self,
        control_id: Id<ControlPoint>,
        distance_text: Option<&str>,
    ) -> DescriptionResult<Option<String>> {
        let control_point = self.event_db.get_control(control_id)?;

        // If there is custom text, just return it.
        if let Some(text) = control_point.description_text.as_deref()
            && !text.is_empty()
        {
            return Ok(Some(text.to_string()));
        }

        let text = match control_point.kind {
            ControlPointKind::Normal => Some(self.create_text_for_normal_control(&control_point)?),
            ControlPointKind::Start | ControlPointKind::MapExchange => {
                Some(self.create_text_for_start_control(&control_point)?)
            }
            ControlPointKind::Finish | ControlPointKind::CrossingPoint | ControlPointKind::MapIssue => {
                let symbol_id = control_point.symbol_ids.first().cloned().flatten();
                self.create_text_for_directive_opt(symbol_id.as_deref(), distance_text)?
            }
            // `Debug.Fail("bad control point kind")` in C#: an empty text.
            ControlPointKind::None => Some(String::new()),
        };
        Ok(capitalize_first_letter(text.as_deref()))
    }

    /// The text of a normal control (`CreateTextForNormalControl`).
    fn create_text_for_normal_control(&self, control_point: &ControlPoint) -> DescriptionResult<String> {
        let symbols = self.get_symbols(control_point);

        // The main feature, with modifiers and between/crossing/junction modifiers.
        let (mut full_text, full_text_gender) = self.get_main_feature_text(control_point, &symbols)?;

        // The size from column F.
        if let Some(column_f) = control_point.column_f_text.as_deref()
            && !column_f.is_empty()
        {
            let (size_text, _) = self.get_text_from_column_f(column_f, &symbols)?;
            full_text = format!("{full_text}, {size_text}");
        }

        // Which of many, column C.
        full_text = self.add_symbol_to_current(full_text, &full_text_gender, col(&symbols, 0))?;

        // Flag location, column G ("between" is handled elsewhere).
        if let Some(g) = col(&symbols, 4)
            && g.id() != "11.15"
        {
            full_text = self.add_symbol_to_current(full_text, &full_text_gender, Some(g))?;
        }

        // Extra information, column H.
        self.add_column_h_string(full_text, col(&symbols, 5))
    }

    /// Adds a symbol, if any, to the current text; the symbol text is a format whose `{0}` is the current text
    /// (`AddSymbolToCurrent`).
    fn add_symbol_to_current(
        &self,
        current: String,
        gender: &str,
        symbol: Option<&Arc<Symbol>>,
    ) -> DescriptionResult<String> {
        match symbol {
            None => Ok(current),
            Some(symbol) => format_opt(self.get_symbol_text(symbol, gender, "").as_deref(), &[Some(&current)]),
        }
    }

    /// Adds the column H text in parentheses (`AddColumnHString`).
    fn add_column_h_string(&self, current: String, symbol: Option<&Arc<Symbol>>) -> DescriptionResult<String> {
        match symbol {
            None => Ok(current),
            Some(symbol) => {
                let text = self.get_symbol_text(symbol, "", "");
                format_opt(Some("{0} ({1})"), &[Some(&current), text.as_deref()])
            }
        }
    }

    /// The text of a directive (`CreateTextForDirective`); `None` without a symbol. Directive texts cannot be
    /// customized.
    pub fn create_text_for_directive(
        &self,
        symbol_id: Option<&str>,
        distance_text: &str,
    ) -> DescriptionResult<Option<String>> {
        self.create_text_for_directive_opt(symbol_id, Some(distance_text))
    }

    /// [`Textifier::create_text_for_directive`] with a distance that can be `null` (`None`), as in C#.
    pub fn create_text_for_directive_opt(
        &self,
        symbol_id: Option<&str>,
        distance_text: Option<&str>,
    ) -> DescriptionResult<Option<String>> {
        let Some(symbol_id) = symbol_id else {
            return Ok(None); // no text available.
        };
        let symbol = self.symbol_db.symbol(symbol_id)?;

        // Always add a space suffix unless it is empty.
        let distance_text = match distance_text {
            Some("") => String::new(),
            Some(d) => format!("{d} "),
            None => " ".to_string(), // null + " "
        };
        let text = format_opt(symbol.get_text(&self.language).as_deref(), &[Some(&distance_text)])?;
        Ok(capitalize_first_letter(Some(&text)))
    }

    /// The text of a start: `Start: ` and the text of a regular control (`CreateTextForStartControl`).
    fn create_text_for_start_control(&self, control_point: &ControlPoint) -> DescriptionResult<String> {
        let start = self.symbol_db.symbol("start")?;
        let start_text = self.get_symbol_text(&start, "", "").unwrap_or_default();
        Ok(format!("{start_text}: {}", self.create_text_for_normal_control(control_point)?))
    }

    /// The custom texts of the event for a symbol, when they have the language.
    fn custom_texts(&self, symbol: &Symbol) -> Option<Vec<crate::symbol_text::SymbolText>> {
        let ev = self.event_db.get_event();
        ev.custom_symbol_text
            .get(&symbol.id().to_string())
            .filter(|texts| Symbol::contains_language(texts, &self.language))
            .cloned()
    }

    /// The text of a symbol, from the custom texts of the event or the symbol (`GetSymbolText`).
    fn get_symbol_text(&self, symbol: &Symbol, gender: &str, noun_case: &str) -> Option<String> {
        match self.custom_texts(symbol) {
            Some(texts) => {
                Symbol::get_best_symbol_text(self.symbol_db, &texts, &self.language, false, gender, noun_case)
            }
            None => symbol.get_text_with(&self.language, gender, noun_case),
        }
    }

    /// The plural text of a symbol, from the custom texts of the event or the symbol (`GetSymbolPluralText`).
    fn get_symbol_plural_text(&self, symbol: &Symbol, gender: &str, noun_case: &str) -> Option<String> {
        match self.custom_texts(symbol) {
            Some(texts) => {
                Symbol::get_best_symbol_text(self.symbol_db, &texts, &self.language, true, gender, noun_case)
            }
            None => symbol.get_plural_text(&self.language, gender, noun_case),
        }
    }

    /// The gender of a symbol, from the custom texts of the event or the symbol (`GetSymbolGender`).
    fn get_symbol_gender(&self, symbol: &Symbol) -> Option<String> {
        match self.custom_texts(symbol) {
            Some(texts) => Symbol::get_symbol_gender(self.symbol_db, &texts, &self.language),
            None => symbol.get_gender(&self.language),
        }
    }

    /// The modified case of a symbol, from the custom texts of the event or the symbol (`GetSymbolModifiedCase`).
    fn get_symbol_modified_case(&self, symbol: &Symbol) -> Option<String> {
        match self.custom_texts(symbol) {
            Some(texts) => Symbol::get_modified_case_of_texts(self.symbol_db, &texts, &self.language),
            None => Some(symbol.get_modified_case(&self.language)),
        }
    }

    /// The combination text of crossing, junction or between (`CombineSymbols`): the text, its plural and its
    /// gender.
    fn combine_symbols(
        &self,
        combo_symbol: &Arc<Symbol>,
        main_feature: Option<&str>,
        main_feature_plural: Option<&str>,
        secondary_feature: Option<&str>,
    ) -> DescriptionResult<(String, Option<String>, Option<String>)> {
        let lang = self.language.as_str();
        if secondary_feature.is_none() && main_feature_plural.is_some() {
            let single = self.get_single_version_of_combo_symbol(combo_symbol)?;
            let args = [main_feature, main_feature_plural];
            let plural_combo = format_opt(single.get_plural_text(lang, "", "").as_deref(), &args)?;
            let gender = single.get_gender(lang);
            let text = format_opt(single.get_text(lang).as_deref(), &args)?;
            Ok((text, Some(plural_combo), gender))
        } else {
            let args = [main_feature, secondary_feature.or(main_feature)];
            let plural_combo = format_opt(combo_symbol.get_plural_text(lang, "", "").as_deref(), &args)?;
            let gender = combo_symbol.get_gender(lang);
            let text = format_opt(combo_symbol.get_text(lang).as_deref(), &args)?;
            Ok((text, Some(plural_combo), gender))
        }
    }

    /// Whether two different main symbols are in columns D and E (`IsDualMainSymbol`).
    fn is_dual_main_symbol(symbols: &Symbols) -> bool {
        match (col(symbols, 1), col(symbols, 2)) {
            (Some(d), Some(e)) => e.kind() == 'D' && e.id() != d.id(),
            _ => false,
        }
    }

    /// The single version of crossing, junction and between (`GetSingleVersionOfComboSymbol`).
    fn get_single_version_of_combo_symbol(&self, combo_symbol: &Arc<Symbol>) -> DescriptionResult<Arc<Symbol>> {
        let id = combo_symbol.id();
        if id == "10.1" || id == "10.2" || id == "11.15" {
            self.symbol_db.symbol(&format!("{id}single"))
        } else {
            self.symbol_db.symbol(id)
        }
    }

    /// The text of the main feature: the symbol of column D, a second main feature in column E, crossing or
    /// junction in column F and between in column G (`GetMainFeatureText`); with its gender.
    fn get_main_feature_text(
        &self,
        control_point: &ControlPoint,
        symbols: &Symbols,
    ) -> DescriptionResult<(String, String)> {
        let Some(main) = col(symbols, 1) else {
            return Ok((String::new(), String::new())); // no main symbol.
        };
        let mut combo_used = false;
        let mut secondary_feature: Option<String> = None;

        // The main feature (column D) and the secondary feature (column E, when it is a column D symbol).
        let main_feature_case = self.get_noun_case(control_point, false, false, false)?;
        let mut main_feature = self.get_symbol_text(main, "", &main_feature_case);
        let mut main_feature_gender = self.get_symbol_gender(main);
        let mut main_feature_plural = self.get_symbol_plural_text(main, "", &main_feature_case);

        if let Some(e) = col(symbols, 2) {
            if e.kind() == 'D' {
                // Additional feature used for combination.
                secondary_feature = self.get_symbol_text(e, "", &main_feature_case);
                if secondary_feature == main_feature {
                    // "road/road/crossing" is treated as "road/ /crossing" ==> "road crossing".
                    secondary_feature = None;
                }
            } else if e.kind() == 'E' {
                // Modifier of the main feature.
                let gender = main_feature_gender.clone().unwrap_or_default();
                let modifier = self.get_symbol_text(e, &gender, "");
                main_feature = Some(format_opt(modifier.as_deref(), &[main_feature.as_deref()])?);
                if let Some(plural) = &main_feature_plural {
                    let plural_modifier = self.get_symbol_plural_text(e, &gender, "");
                    main_feature_plural = Some(format_opt(plural_modifier.as_deref(), &[Some(plural)])?);
                }
            }
        }

        // A crossing or junction combination?
        if let Some(f) = col(symbols, 3) {
            let (text, plural, gender) = self.combine_symbols(
                f,
                main_feature.as_deref(),
                main_feature_plural.as_deref(),
                secondary_feature.as_deref(),
            )?;
            main_feature = Some(text);
            main_feature_plural = plural;
            main_feature_gender = gender;
            secondary_feature = None;
            combo_used = true;
        }

        // A between combination? (There can be both a between and a crossing combination.)
        if let Some(g) = col(symbols, 4)
            && g.id() == "11.15"
        {
            let (text, plural, gender) = self.combine_symbols(
                g,
                main_feature.as_deref(),
                main_feature_plural.as_deref(),
                secondary_feature.as_deref(),
            )?;
            main_feature = Some(text);
            main_feature_plural = plural;
            main_feature_gender = gender;
            combo_used = true;
        }

        if !combo_used && secondary_feature.is_some() {
            // No combination symbol, but a secondary regular symbol in column E. This is non-standard.
            let basic_combo = self.symbol_db.symbol("basic_combo")?;
            let (text, _, gender) = self.combine_symbols(
                &basic_combo,
                main_feature.as_deref(),
                main_feature_plural.as_deref(),
                secondary_feature.as_deref(),
            )?;
            main_feature = Some(text);
            main_feature_gender = gender;
        }

        Ok((main_feature.unwrap_or_default(), main_feature_gender.unwrap_or_default()))
    }

    /// The case of the main noun from its modifiers, "out to in" so that inner modifiers win: column H, column G
    /// (except between), column C, column F (except crossing and junction), between, crossing or junction,
    /// column E (`GetNounCase`).
    fn get_noun_case(
        &self,
        control_point: &ControlPoint,
        ignore_between: bool,
        ignore_cross_junction: bool,
        ignore_column_e: bool,
    ) -> DescriptionResult<String> {
        let mut noun_case = String::new();
        let symbols = self.get_symbols(control_point);

        // Column H.
        if let Some(h) = col(&symbols, 5) {
            noun_case = self.apply_noun_case(h, noun_case);
        }
        // Column G except "between".
        if let Some(g) = col(&symbols, 4)
            && g.id() != "11.15"
        {
            noun_case = self.apply_noun_case(g, noun_case);
        }
        // Column C.
        if let Some(c) = col(&symbols, 0) {
            noun_case = self.apply_noun_case(c, noun_case);
        }
        // Column F.
        if let Some(column_f) = control_point.column_f_text.as_deref()
            && !column_f.is_empty()
        {
            let (_, controlling) = self.get_text_from_column_f(column_f, &symbols)?;
            if let Some(controlling) = controlling {
                noun_case = self.apply_noun_case(&controlling, noun_case);
            }
        }
        // Between.
        if !ignore_between
            && let Some(g) = col(&symbols, 4)
            && g.id() == "11.15"
        {
            let s = if Self::is_dual_main_symbol(&symbols) {
                Arc::clone(g)
            } else {
                self.get_single_version_of_combo_symbol(g)?
            };
            noun_case = self.apply_noun_case(&s, noun_case);
        }
        // Crossing or junction.
        if !ignore_cross_junction
            && let Some(f) = col(&symbols, 3)
            && (f.id() == "10.1" || f.id() == "10.2")
        {
            let s = if Self::is_dual_main_symbol(&symbols) {
                Arc::clone(f)
            } else {
                self.get_single_version_of_combo_symbol(f)?
            };
            noun_case = self.apply_noun_case(&s, noun_case);
        }
        // Column E.
        if !ignore_column_e
            && let Some(e) = col(&symbols, 2)
            && e.kind() == 'E'
        {
            noun_case = self.apply_noun_case(e, noun_case);
        }
        Ok(noun_case)
    }

    /// The case that a symbol gives to what it modifies, or the current case (`ApplyNounCase`).
    fn apply_noun_case(&self, symbol: &Symbol, current_noun_case: String) -> String {
        match self.get_symbol_modified_case(symbol) {
            Some(modified) if !modified.is_empty() => modified,
            _ => current_noun_case,
        }
    }

    /// The text of the size in column F, and the symbol that controls the noun case (`GetTextFromColumnF`).
    fn get_text_from_column_f(
        &self,
        column_f_text: &str,
        symbols: &Symbols,
    ) -> DescriptionResult<(String, Option<Arc<Symbol>>)> {
        let main = col(symbols, 1);
        let first_is_deep = main.is_some_and(|s| s.size_is_depth());
        let mut second_is_deep = first_is_deep;
        let gender_first = main.and_then(|s| self.get_symbol_gender(s)).unwrap_or_default();
        let mut gender_second = String::new();
        if let Some(e) = col(symbols, 2)
            && e.kind() == 'D'
        {
            second_is_deep = e.size_is_depth();
            gender_second = self.get_symbol_gender(e).unwrap_or_default();
        }
        self.get_text_from_size_controlling(
            column_f_text,
            true,
            first_is_deep,
            &gender_first,
            second_is_deep,
            &gender_second,
        )
    }

    /// Converts a size to text: `2x4` to `2m by 4m`, `5.0m` to `5m high`, and so on (`GetTextFromSize`). A size in
    /// none of the forms `3.5`, `3.5m`, `3.5 m`, `3.5/2.0`, `3.5|2.0`, `4x8` (with or without `m`) is returned as it
    /// is.
    pub fn get_text_from_size(
        &self,
        size: &str,
        use_deep_or_high: bool,
        first_is_deep: bool,
        gender_first: &str,
        second_is_deep: bool,
        gender_second: &str,
    ) -> DescriptionResult<String> {
        Ok(self
            .get_text_from_size_controlling(
                size,
                use_deep_or_high,
                first_is_deep,
                gender_first,
                second_is_deep,
                gender_second,
            )?
            .0)
    }

    /// [`Textifier::get_text_from_size`] with the symbol that controls the noun case (the `out` parameter).
    fn get_text_from_size_controlling(
        &self,
        size: &str,
        mut use_deep_or_high: bool,
        first_is_deep: bool,
        gender_first: &str,
        second_is_deep: bool,
        gender_second: &str,
    ) -> DescriptionResult<(String, Option<Arc<Symbol>>)> {
        let mut symbol_controlling_noun_case: Option<Arc<Symbol>> = None;

        // A combination: which kind, and the combining word.
        let mut combiner: Option<Arc<Symbol>> = None;
        let mut index = size.find('|');
        if index.is_some() {
            combiner = Some(self.symbol_db.symbol("9.4")?);
        } else {
            index = size.find('/');
            if index.is_some() {
                let c = self.symbol_db.symbol(if first_is_deep { "9.3deep" } else { "9.3high" })?;
                symbol_controlling_noun_case = Some(Arc::clone(&c));
                combiner = Some(c);
                use_deep_or_high = false;
            } else {
                index = size.find('x');
                if index.is_some() {
                    let c = self.symbol_db.symbol("9.2")?;
                    symbol_controlling_noun_case = Some(Arc::clone(&c));
                    combiner = Some(c);
                    use_deep_or_high = false;
                }
            }
        }

        if let (Some(combiner), Some(index)) = (combiner, index) {
            // A combination.
            let (first_text, first_controlling) = self.get_text_from_size_controlling(
                &size[..index],
                use_deep_or_high,
                first_is_deep,
                gender_first,
                first_is_deep,
                gender_first,
            )?;
            let (second_text, _) = self.get_text_from_size_controlling(
                &size[index + 1..],
                use_deep_or_high,
                second_is_deep,
                gender_second,
                second_is_deep,
                gender_second,
            )?;
            if first_text.is_empty() || second_text.is_empty() {
                return Ok((size.to_string(), symbol_controlling_noun_case));
            }
            if symbol_controlling_noun_case.is_none() {
                symbol_controlling_noun_case = first_controlling;
            }
            let text = format_opt(
                combiner.get_text_with(&self.language, gender_first, "").as_deref(),
                &[Some(&first_text), Some(&second_text)],
            )?;
            return Ok((text, symbol_controlling_noun_case));
        }

        // A simple size: trim the spaces and an "m" suffix.
        let mut size = size.trim();
        if let Some(stripped) = size.strip_suffix('m') {
            size = stripped;
        }

        // Read the number in the current culture, then en-US, then fr-FR (either "." or "," as decimal point).
        let value = try_parse_decimal(size, self.culture.decimal_separator())
            .or_else(|| try_parse_decimal(size, '.'))
            .or_else(|| try_parse_decimal(size, ','));
        let Some(value) = value else {
            return Ok((size.to_string(), symbol_controlling_noun_case));
        };
        let text = format!("{}m", double_to_string(value, self.culture));
        if use_deep_or_high {
            let symbol = self.symbol_db.symbol(if first_is_deep { "9.1deep" } else { "9.1high" })?;
            let result = format_opt(symbol.get_text_with(&self.language, gender_first, "").as_deref(), &[Some(&text)])?;
            Ok((result, Some(symbol)))
        } else {
            Ok((text, symbol_controlling_noun_case))
        }
    }

    /// The symbols of the columns C to H of a control that exist in the current standard (`GetSymbols`).
    fn get_symbols(&self, control_point: &ControlPoint) -> Symbols {
        control_point
            .symbol_ids
            .iter()
            .map(|id| {
                id.as_deref()
                    .filter(|id| self.symbol_db.symbol_exists_in_standard(id, self.symbol_db.standard()))
                    .and_then(|id| self.symbol_db.symbol(id).ok())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number styles of `GetTextFromSize`.
    #[test]
    fn parse_decimal() {
        assert_eq!(try_parse_decimal(" 5.0 ", '.'), Some(5.0));
        assert_eq!(try_parse_decimal(".6", '.'), Some(0.6));
        assert_eq!(try_parse_decimal("5.", '.'), Some(5.0));
        assert_eq!(try_parse_decimal("5,0", '.'), None);
        assert_eq!(try_parse_decimal("5,2", ','), Some(5.2));
        assert_eq!(try_parse_decimal("-5", '.'), None);
        assert_eq!(try_parse_decimal("", '.'), None);
        assert_eq!(try_parse_decimal(".", '.'), None);
        assert_eq!(double_to_string(5.2, NumberCulture::FrFr), "5,2");
    }
}
