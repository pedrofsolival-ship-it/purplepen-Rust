//! `SwitchLanguageDialogViewModel`: the language of the user interface.

use pp_dotnet::culture::compare_strings;
use std::path::Path;

/// `LanguageItem`: a language that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageItem {
    /// `Code`.
    pub code: String,
    /// `DisplayName`.
    pub display_name: String,
}

impl LanguageItem {
    /// `new LanguageItem(code, displayName)`.
    pub fn new(code: &str, display_name: &str) -> LanguageItem {
        LanguageItem { code: code.to_string(), display_name: display_name.to_string() }
    }
}

/// `SwitchLanguageDialogViewModel`. The selected language is kept as its code (the item of the list that has it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchLanguageDialogViewModel {
    /// The code of the current language (`currentLanguageCode` of the constructor).
    pub current_code: String,
    /// `AvailableLanguages`.
    pub available_languages: Vec<LanguageItem>,
    /// `SelectedLanguage`: the code of the selected item.
    pub selected_language: Option<String>,
}

impl Default for SwitchLanguageDialogViewModel {
    /// The default constructor: English as the current language, with the languages of
    /// [`SwitchLanguageDialogViewModel::create_default_languages`] without a folder (only English).
    fn default() -> Self {
        SwitchLanguageDialogViewModel::new("en", SwitchLanguageDialogViewModel::create_default_languages(None))
    }
}

/// The first two characters of a text (`Substring(0, 2)`).
fn prefix2(text: &str) -> String {
    text.chars().take(2).collect()
}

/// Has the name the form of a culture name (a language of two or three letters, then parts of two to eight
/// letters or digits, separated by hyphens)? The stand-in of `CultureInfo.GetCultureInfo` not throwing.
fn is_valid_culture_name(name: &str) -> bool {
    let mut parts = name.split('-');
    let Some(language) = parts.next() else {
        return false;
    };
    (2..=3).contains(&language.len())
        && language.chars().all(|c| c.is_ascii_alphabetic())
        && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

impl SwitchLanguageDialogViewModel {
    /// `new SwitchLanguageDialogViewModel(currentLanguageCode, availableLanguages)`: selects the language with the
    /// current code, or else the first one with the same first two letters.
    pub fn new(current_language_code: &str, available_languages: Vec<LanguageItem>) -> SwitchLanguageDialogViewModel {
        let mut selected = available_languages
            .iter()
            .find(|item| item.code.eq_ignore_ascii_case(current_language_code))
            .map(|item| item.code.clone());
        if selected.is_none() && current_language_code.chars().count() > 2 {
            let prefix = prefix2(current_language_code);
            selected = available_languages
                .iter()
                .find(|item| item.code.chars().count() >= 2 && prefix2(&item.code).eq_ignore_ascii_case(&prefix))
                .map(|item| item.code.clone());
        }
        SwitchLanguageDialogViewModel {
            current_code: current_language_code.to_string(),
            available_languages,
            selected_language: selected,
        }
    }

    /// `CreateDefaultLanguages`: the languages of the sub-folders of the folder of the application whose name is a
    /// culture name, and English, sorted by display name. The display name is the code, as the port has no
    /// `CultureInfo.NativeName`; English is "English".
    pub fn create_default_languages(base_directory: Option<&Path>) -> Vec<LanguageItem> {
        let mut languages = Vec::new();
        if let Some(entries) = base_directory.and_then(|d| std::fs::read_dir(d).ok()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if is_valid_culture_name(name) {
                    languages.push(LanguageItem::new(name, name));
                }
            }
        }
        languages.push(LanguageItem::new("en", "English"));
        Self::sort_by_display_name(languages)
    }

    /// The languages that have translated texts in this program (batch 6.1: `pp_core::textos`), in place of the
    /// satellite folders of C#: English (code "en") and every other language of the tables, with the native name in
    /// title case, sorted by display name.
    pub fn create_languages_of_texts() -> Vec<LanguageItem> {
        let languages = pp_core::textos::idiomas()
            .iter()
            .map(|i| LanguageItem::new(if i.codigo.is_empty() { "en" } else { i.codigo }, i.nome))
            .collect();
        Self::sort_by_display_name(languages)
    }

    /// Insertion sort by `string.Compare(.., CurrentCulture)`, stable as in C#.
    fn sort_by_display_name(languages: Vec<LanguageItem>) -> Vec<LanguageItem> {
        let mut sorted: Vec<LanguageItem> = Vec::new();
        for item in languages {
            let mut insert_index = 0;
            while insert_index < sorted.len()
                && compare_strings(&sorted[insert_index].display_name, &item.display_name) < 0
            {
                insert_index += 1;
            }
            sorted.insert(insert_index, item);
        }
        sorted
    }
}
