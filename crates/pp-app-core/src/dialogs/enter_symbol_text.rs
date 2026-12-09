//! `EnterSymbolTextDialogViewModel`: the texts of a symbol in a language, in a grid of the forms (plural, gender,
//! case) that the language has.

use pp_core::symbol_db::{Symbol, SymbolDB, SymbolLanguage};
use pp_core::symbol_text::SymbolText;
use std::sync::Arc;

/// `SymbolTextRow`: a row of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolTextRow {
    /// `Plural`.
    pub plural: bool,
    /// `Gender`.
    pub gender: String,
    /// `NounCase`.
    pub noun_case: String,
    /// `Text` (edited in the grid).
    pub text: String,
}

/// `CaseChoiceItem`: a choice of the case that a modifier changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseChoiceItem {
    /// `Value`.
    pub value: String,
    /// `IsUnchanged`: the choice "the case is not changed".
    pub is_unchanged: bool,
}

/// `EnterSymbolTextDialogViewModel`. The properties that change the grid when they change
/// (`ShowPluralForms`, `ShowGenderForms`, `ShowCaseForms`) have setters.
#[derive(Debug, Clone, Default)]
pub struct EnterSymbolTextDialogViewModel {
    symbol_db: Option<Arc<SymbolDB>>,
    language: Option<SymbolLanguage>,
    /// `TranslateFillIn`.
    pub translate_fill_in: bool,
    /// `AllowPluralForms`.
    pub allow_plural_forms: bool,
    /// `AllowGenderForms`.
    pub allow_gender_forms: bool,
    /// `AllowCaseForms`.
    pub allow_case_forms: bool,
    show_plural_forms: bool,
    show_gender_forms: bool,
    show_case_forms: bool,
    /// `ShowGenderList`.
    pub show_gender_list: bool,
    /// `ShowCaseList`.
    pub show_case_list: bool,
    /// `GenderChoices`.
    pub gender_choices: Vec<String>,
    /// `SelectedGender`.
    pub selected_gender: Option<String>,
    /// `CaseChoices`.
    pub case_choices: Vec<CaseChoiceItem>,
    /// `SelectedCaseChoice`.
    pub selected_case_choice: Option<CaseChoiceItem>,
    /// `Rows`.
    pub rows: Vec<SymbolTextRow>,
    number_column_visible: bool,
    gender_column_visible: bool,
    case_column_visible: bool,
    symbol_texts: Option<Vec<SymbolText>>,
}

impl EnterSymbolTextDialogViewModel {
    /// `SymbolDB` (setter).
    pub fn set_symbol_db(&mut self, symbol_db: Option<Arc<SymbolDB>>) {
        self.symbol_db = symbol_db;
    }

    /// `Language` (setter): rebuilds the lists of the genders and of the cases.
    pub fn set_language(&mut self, language: Option<SymbolLanguage>) {
        self.language = language;
        self.build_choice_lists();
    }

    /// `ShowPluralForms`.
    pub fn show_plural_forms(&self) -> bool {
        self.show_plural_forms
    }

    /// Sets `ShowPluralForms` (`OnShowPluralFormsChanged`).
    pub fn set_show_plural_forms(&mut self, value: bool) {
        if self.show_plural_forms != value {
            self.show_plural_forms = value;
            self.on_form_toggle();
        }
    }

    /// `ShowGenderForms`.
    pub fn show_gender_forms(&self) -> bool {
        self.show_gender_forms
    }

    /// Sets `ShowGenderForms` (`OnShowGenderFormsChanged`).
    pub fn set_show_gender_forms(&mut self, value: bool) {
        if self.show_gender_forms != value {
            self.show_gender_forms = value;
            self.on_form_toggle();
        }
    }

    /// `ShowCaseForms`.
    pub fn show_case_forms(&self) -> bool {
        self.show_case_forms
    }

    /// Sets `ShowCaseForms` (`OnShowCaseFormsChanged`).
    pub fn set_show_case_forms(&mut self, value: bool) {
        if self.show_case_forms != value {
            self.show_case_forms = value;
            self.on_form_toggle();
        }
    }

    /// `NumberColumnVisible`.
    pub fn number_column_visible(&self) -> bool {
        self.number_column_visible
    }

    /// `GenderColumnVisible`.
    pub fn gender_column_visible(&self) -> bool {
        self.gender_column_visible
    }

    /// `CaseColumnVisible`.
    pub fn case_column_visible(&self) -> bool {
        self.case_column_visible
    }

    /// `SymbolTexts` (getter): reads the grid first.
    pub fn symbol_texts(&mut self) -> Vec<SymbolText> {
        self.read_grid();
        self.symbol_texts.clone().unwrap_or_default()
    }

    /// `SymbolTexts` (setter): fills the grid and seeds the choosers. It must be the last property set.
    pub fn set_symbol_texts(&mut self, texts: Vec<SymbolText>) {
        self.symbol_texts = Some(texts);
        self.update_grid();
        self.seed_choosers_from_texts();
    }

    fn on_form_toggle(&mut self) {
        if self.symbol_texts.is_none() {
            return; // still being configured; the grid is not live yet
        }
        self.read_grid();
        self.update_grid();
    }

    fn build_choice_lists(&mut self) {
        self.gender_choices.clear();
        self.case_choices.clear();
        let Some(language) = &self.language else {
            return;
        };
        if let Some(genders) = &language.genders {
            self.gender_choices.extend(genders.iter().cloned());
        }
        if language.case_modifiers
            && let Some(cases) = language.cases.as_ref().filter(|c| !c.is_empty())
        {
            self.case_choices.push(CaseChoiceItem { value: String::new(), is_unchanged: true });
            self.case_choices.extend(cases.iter().map(|c| CaseChoiceItem { value: c.clone(), is_unchanged: false }));
        }
    }

    fn seed_choosers_from_texts(&mut self) {
        let Some(texts) = self.symbol_texts.clone() else {
            return;
        };
        if self.show_gender_list
            && let Some(symtext) = texts.iter().find(|t| !t.gender.is_empty())
        {
            self.selected_gender = Some(symtext.gender.clone());
        }
        if self.show_case_list {
            self.selected_case_choice = self.case_choices.iter().find(|c| c.is_unchanged).cloned();
            if let Some(symtext) = texts.iter().find(|t| !t.case_of_modified.is_empty())
                && let Some(found) =
                    self.case_choices.iter().find(|c| !c.is_unchanged && c.value == symtext.case_of_modified)
            {
                self.selected_case_choice = Some(found.clone());
            }
        }
    }

    /// `SanitizeFillIn`: in the fill-in modifiers the "{0}" is shown as a star.
    fn sanitize_fill_in(&self, text: &str) -> String {
        if self.translate_fill_in { text.replace("{0}", "*") } else { text.to_string() }
    }

    /// `UnsanitizeFillIn`.
    fn unsanitize_fill_in(&self, text: &str) -> String {
        if self.translate_fill_in { text.replace('*', "{0}") } else { text.to_string() }
    }

    fn update_grid(&mut self) {
        let (Some(texts), Some(language), Some(symbol_db)) =
            (self.symbol_texts.as_ref(), self.language.as_ref(), self.symbol_db.as_ref())
        else {
            return;
        };
        let use_plurals = self.show_plural_forms;
        let use_gender = self.show_gender_forms;
        let use_cases = self.show_case_forms;
        let genders = language.genders.clone().unwrap_or_default();
        let cases = language.cases.clone().unwrap_or_default();
        let mut rows = Vec::new();
        let (mut gender_index, mut case_index) = (0usize, 0usize);
        let mut plural = false;
        loop {
            let gender =
                if use_gender { genders.get(gender_index).cloned().unwrap_or_default() } else { String::new() };
            let noun_case = if use_cases { cases.get(case_index).cloned().unwrap_or_default() } else { String::new() };
            let text = Symbol::get_best_symbol_text(symbol_db, texts, &language.lang_id, plural, &gender, &noun_case)
                .unwrap_or_default();
            rows.push(SymbolTextRow { plural, gender, noun_case, text });
            if use_cases && case_index + 1 < cases.len() {
                case_index += 1;
            } else if use_gender && gender_index + 1 < genders.len() {
                gender_index += 1; // go to next gender
                case_index = 0;
            } else if use_plurals && !plural {
                gender_index = 0; // go to next number
                case_index = 0;
                plural = true;
            } else {
                break; // done
            }
        }
        for row in &mut rows {
            row.text = self.sanitize_fill_in(&row.text);
        }
        self.number_column_visible = use_plurals;
        self.gender_column_visible = use_gender;
        self.case_column_visible = use_cases;
        self.rows = rows;
    }

    fn read_grid(&mut self) {
        let Some(language) = self.language.as_ref() else {
            return;
        };
        let mut symtexts = Vec::new();
        for row in &self.rows {
            let mut text = SymbolText {
                lang: language.lang_id.clone(),
                text: self.unsanitize_fill_in(&row.text),
                ..SymbolText::default()
            };
            if self.gender_column_visible {
                text.gender = row.gender.clone();
            } else if self.show_gender_list {
                text.gender = self.selected_gender.clone().unwrap_or_default();
            }
            text.plural = self.number_column_visible && row.plural;
            if self.case_column_visible {
                text.case = row.noun_case.clone();
            }
            if self.show_case_list {
                text.case_of_modified = match &self.selected_case_choice {
                    Some(choice) if !choice.is_unchanged => choice.value.clone(),
                    _ => String::new(),
                };
            }
            symtexts.push(text);
        }
        self.symbol_texts = Some(symtexts);
    }

    /// `FindRowMissingStar`: the first row whose text lacks the star, when the fill-in is translated.
    pub fn find_row_missing_star(&self) -> Option<&SymbolTextRow> {
        if !self.translate_fill_in {
            return None;
        }
        self.rows.iter().find(|row| !row.text.contains('*'))
    }
}
