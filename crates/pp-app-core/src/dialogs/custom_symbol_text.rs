//! `CustomSymbolTextDialogViewModel`: the texts of the symbols of the descriptions in a language, customized for
//! the event or, as the localization tool, translated for all the events.

use super::EnterSymbolTextDialogViewModel;
use pp_core::symbol_db::SymbolDB;
use pp_core::symbol_text::SymbolText;
use pp_dotnet::culture::compare_strings;
use pp_dotnet::dictionary::Dictionary;
use pp_graphics::cmyk_color::CmykColor;
use pp_graphics::geometry::RectangleF;
use pp_graphics::graphics_target::{GraphicsResult, GraphicsTarget};
use std::sync::Arc;

/// The size in pixels of the image of a symbol (`SymbolImagePixelSize`).
pub const SYMBOL_IMAGE_PIXEL_SIZE: f32 = 44.0;

/// `SymbolLanguageItem`: a language of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolLanguageItem {
    /// `Name`.
    pub name: String,
    /// `LangId`.
    pub lang_id: String,
}

/// `CustomSymbolItemViewModel`: a symbol of the list. The image of the symbol is drawn by
/// [`CustomSymbolTextDialogViewModel::draw_symbol_image`] when the interface needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomSymbolItemViewModel {
    /// `Id`.
    pub id: String,
    /// `Name`, in the language of the dialog (English for the localization tool).
    pub name: String,
    /// `IsCustomized`.
    pub is_customized: bool,
}

/// `CustomSymbolTextDialogViewModel`. The collections of C# are vectors and the selected items are indexes.
#[derive(Debug, Clone, Default)]
pub struct CustomSymbolTextDialogViewModel {
    /// `UseAsLocalizeTool`.
    pub use_as_localize_tool: bool,
    symbol_db: Option<Arc<SymbolDB>>,
    custom_symbol_texts: Dictionary<String, Vec<SymbolText>>,
    custom_symbol_key: Dictionary<String, bool>,
    symbol_names: Dictionary<String, Vec<SymbolText>>,
    /// `UseAsDefaultLanguage`.
    pub use_as_default_language: bool,
    languages: Vec<SymbolLanguageItem>,
    selected_language: Option<usize>,
    symbols: Vec<CustomSymbolItemViewModel>,
    selected_symbol: Option<usize>,
    /// `IsTextCustomizedForSelected`.
    pub is_text_customized_for_selected: bool,
    /// `CurrentText`.
    pub current_text: String,
    /// `ResetEnabled`.
    pub reset_enabled: bool,
    /// `ShowKeyEnabled`.
    pub show_key_enabled: bool,
    /// `ShowKeyChecked`.
    pub show_key_checked: bool,
    /// `SymbolNameText`.
    pub symbol_name_text: String,
}

impl CustomSymbolTextDialogViewModel {
    /// `SymbolDB` (getter).
    pub fn symbol_db(&self) -> Option<&Arc<SymbolDB>> {
        self.symbol_db.as_ref()
    }

    /// `SymbolDB` (setter): builds the languages and the symbols (`Initialize`). It comes after
    /// `use_as_localize_tool` and before the texts and the language, as in the main window.
    pub fn set_symbol_db(&mut self, symbol_db: Option<Arc<SymbolDB>>) {
        self.symbol_db = symbol_db;
        self.initialize();
    }

    /// `ShowSymbolNameEditor`.
    pub fn show_symbol_name_editor(&self) -> bool {
        self.use_as_localize_tool
    }

    /// `ShowCustomizeControls`.
    pub fn show_customize_controls(&self) -> bool {
        !self.use_as_localize_tool
    }

    /// `CustomSymbolTexts` (getter).
    pub fn custom_symbol_texts(&self) -> &Dictionary<String, Vec<SymbolText>> {
        &self.custom_symbol_texts
    }

    /// `CustomSymbolTexts` (setter).
    pub fn set_custom_symbol_texts(&mut self, value: Dictionary<String, Vec<SymbolText>>) {
        self.custom_symbol_texts = value;
        if let Some(id) = self.selected_symbol_id() {
            self.update_controls_from_id(&id);
        }
        self.refresh_symbol_list();
    }

    /// `CustomSymbolKey` (getter).
    pub fn custom_symbol_key(&self) -> &Dictionary<String, bool> {
        &self.custom_symbol_key
    }

    /// `CustomSymbolKey` (setter).
    pub fn set_custom_symbol_key(&mut self, value: Dictionary<String, bool>) {
        self.custom_symbol_key = value;
        if let Some(id) = self.selected_symbol_id() {
            self.update_controls_from_id(&id);
        }
    }

    /// `SymbolNames`.
    pub fn symbol_names(&self) -> &Dictionary<String, Vec<SymbolText>> {
        &self.symbol_names
    }

    /// The texts that the localization tool adds to the descriptions (`CustomSymbolTexts` as the list that
    /// `Controller.AddDescriptionTexts` takes).
    pub fn description_texts(&self) -> Vec<(String, Vec<SymbolText>)> {
        self.custom_symbol_texts.iter().map(|(id, texts)| (id.clone(), texts.clone())).collect()
    }

    /// `SymbolNames` as the list that `Controller.AddDescriptionTexts` takes.
    pub fn symbol_name_list(&self) -> Vec<(String, Vec<SymbolText>)> {
        self.symbol_names.iter().map(|(id, texts)| (id.clone(), texts.clone())).collect()
    }

    /// `Languages`.
    pub fn languages(&self) -> &[SymbolLanguageItem] {
        &self.languages
    }

    /// `SelectedLanguage`: the index in `languages`.
    pub fn selected_language(&self) -> Option<usize> {
        self.selected_language
    }

    /// Sets `SelectedLanguage` (`OnSelectedLanguageChanged`).
    pub fn set_selected_language(&mut self, index: Option<usize>) {
        if index == self.selected_language {
            return;
        }
        self.selected_language = index;
        if let Some(id) = self.selected_symbol_id() {
            self.update_controls_from_id(&id);
        }
        self.refresh_symbol_list();
    }

    /// `Symbols`.
    pub fn symbols(&self) -> &[CustomSymbolItemViewModel] {
        &self.symbols
    }

    /// `SelectedSymbol`: the index in `symbols`.
    pub fn selected_symbol(&self) -> Option<usize> {
        self.selected_symbol
    }

    /// Sets `SelectedSymbol` (`OnSelectedSymbolChanged`): keeps the edits of the previous symbol and shows the
    /// new one.
    pub fn set_selected_symbol(&mut self, index: Option<usize>) {
        if index == self.selected_symbol {
            return;
        }
        if let Some(old) = self.selected_symbol_id() {
            self.update_data_from_controls(&old);
        }
        self.selected_symbol = index;
        if let Some(new) = self.selected_symbol_id() {
            self.update_controls_from_id(&new);
        }
    }

    fn selected_symbol_id(&self) -> Option<String> {
        self.selected_symbol.and_then(|i| self.symbols.get(i)).map(|s| s.id.clone())
    }

    /// `LangId` (getter): English when no language is selected.
    pub fn lang_id(&self) -> String {
        self.selected_language
            .and_then(|i| self.languages.get(i))
            .map_or_else(|| "en".to_string(), |l| l.lang_id.clone())
    }

    /// `LangId` (setter): selects the language with the id, if there is one.
    pub fn set_lang_id(&mut self, value: &str) {
        if let Some(index) = self.languages.iter().position(|l| l.lang_id == value) {
            self.set_selected_language(Some(index));
        }
    }

    fn initialize(&mut self) {
        self.languages.clear();
        self.symbols.clear();
        self.selected_symbol = None;
        if self.symbol_db.is_none() {
            return;
        }
        self.build_languages();
        self.build_symbols();
        if !self.symbols.is_empty() {
            self.set_selected_symbol(Some(0));
        }
    }

    fn build_languages(&mut self) {
        let Some(db) = self.symbol_db.clone() else {
            return;
        };
        let mut languages: Vec<_> = db.all_languages().to_vec();
        languages.sort_by(|a, b| compare_strings(&a.name.to_lowercase(), &b.name.to_lowercase()).cmp(&0));
        self.languages =
            languages.into_iter().map(|l| SymbolLanguageItem { name: l.name, lang_id: l.lang_id }).collect();
        if !self.languages.is_empty() {
            self.set_selected_language(Some(0));
        }
    }

    fn build_symbols(&mut self) {
        let Some(db) = self.symbol_db.clone() else {
            return;
        };
        let mut chosen = Vec::new();
        if !self.use_as_localize_tool {
            chosen.extend(db.symbol("6.1").ok());
            chosen.extend(db.symbol("6.2").ok());
        }
        for symbol in db.all_symbols() {
            let kind = symbol.kind();
            let is_customizable_column =
                matches!(kind, 'D' | 'E' | 'H') && symbol.id() != "6.1" && symbol.id() != "6.2";
            if is_customizable_column || self.use_as_localize_tool {
                chosen.push(symbol);
            }
        }
        self.symbols = chosen
            .iter()
            .map(|s| CustomSymbolItemViewModel { id: s.id().to_string(), name: String::new(), is_customized: false })
            .collect();
        self.refresh_symbol_list();
    }

    /// `RenderSymbolImage`: draws the symbol of an id in black on a target of the size of its image (44 by 44).
    pub fn draw_symbol_image(&self, id: &str, target: &mut dyn GraphicsTarget) -> GraphicsResult<()> {
        let Some(symbol) = self.symbol_db.as_ref().and_then(|db| db.symbol(id).ok()) else {
            return Ok(());
        };
        target.push_anti_aliasing(true)?;
        symbol.draw(
            target,
            CmykColor::from_cmyk(0.0, 0.0, 0.0, 1.0),
            RectangleF::new(0.0, 0.0, SYMBOL_IMAGE_PIXEL_SIZE, SYMBOL_IMAGE_PIXEL_SIZE),
        )?;
        target.pop_anti_aliasing()
    }

    /// `Refresh` of every item of the list.
    fn refresh_symbol_list(&mut self) {
        let Some(db) = self.symbol_db.clone() else {
            return;
        };
        let display_lang = if self.use_as_localize_tool { "en".to_string() } else { self.lang_id() };
        for index in 0..self.symbols.len() {
            let id = self.symbols[index].id.clone();
            let name = db.symbol(&id).ok().and_then(|s| s.get_name(&display_lang).map(str::to_string));
            let customized = self.is_text_customized(&id);
            let item = &mut self.symbols[index];
            item.name = name.unwrap_or_else(|| id.clone());
            item.is_customized = customized;
        }
    }

    /// `IsTextCustomized`: has the symbol a customized text in the current language?
    pub fn is_text_customized(&self, id: &str) -> bool {
        let lang_id = self.lang_id();
        self.custom_symbol_texts.get(&id.to_string()).is_some_and(|texts| texts.iter().any(|t| t.lang == lang_id))
    }

    fn is_name_customized(&self, id: &str) -> bool {
        let lang_id = self.lang_id();
        self.symbol_names.get(&id.to_string()).is_some_and(|texts| texts.iter().any(|t| t.lang == lang_id))
    }

    fn update_controls_from_id(&mut self, id: &str) {
        let Some(db) = self.symbol_db.clone() else {
            return;
        };
        let Ok(symbol) = db.symbol(id) else {
            return;
        };
        let key = id.to_string();
        if self.is_text_customized(id) {
            self.is_text_customized_for_selected = true;
            self.reset_enabled = true;
            let texts = self.custom_symbol_texts.get(&key).cloned().unwrap_or_default();
            self.set_current_text_from(&texts);
            self.show_key_enabled = true;
            self.show_key_checked = self.custom_symbol_key.get(&key).copied().unwrap_or(false);
        } else {
            self.is_text_customized_for_selected = false;
            self.reset_enabled = false;
            self.set_current_text_from(symbol.symbol_texts());
            self.show_key_checked = false;
            self.show_key_enabled = false;
        }
        if self.use_as_localize_tool {
            let lang_id = self.lang_id();
            self.symbol_name_text = if self.is_name_customized(id) {
                self.symbol_names
                    .get(&key)
                    .and_then(|texts| texts.iter().find(|t| t.lang == lang_id))
                    .map(|t| t.text.clone())
                    .unwrap_or_default()
            } else {
                symbol.get_name(&lang_id).unwrap_or_default().to_string()
            };
        }
    }

    fn set_current_text_from(&mut self, texts: &[SymbolText]) {
        let lang_id = self.lang_id();
        let mut parts: Vec<String> = Vec::new();
        for symtext in texts {
            if symtext.lang == lang_id && !parts.contains(&symtext.text) {
                let mut s = symtext.text.clone();
                if !self.use_as_localize_tool {
                    s = s.replace("{0}", "*");
                }
                parts.push(s);
            }
        }
        self.current_text = parts.join("/");
    }

    fn update_data_from_controls(&mut self, id: &str) {
        let key = id.to_string();
        if self.show_key_enabled {
            self.custom_symbol_key.insert(key.clone(), self.show_key_checked);
        }
        if self.use_as_localize_tool {
            let lang_id = self.lang_id();
            let sym_text =
                SymbolText { lang: lang_id.clone(), text: self.symbol_name_text.clone(), ..SymbolText::default() };
            let mut list = self.symbol_names.get(&key).cloned().unwrap_or_default();
            match list.iter().position(|t| t.lang == lang_id) {
                Some(index) => list[index] = sym_text,
                None => list.push(sym_text),
            }
            self.symbol_names.insert(key, list);
        }
    }

    /// `CommitCurrentEdits`: keeps the edits of the selected symbol (the key and the name).
    pub fn commit_current_edits(&mut self) {
        if let Some(id) = self.selected_symbol_id() {
            self.update_data_from_controls(&id);
        }
    }

    /// `ResetToStandardCommand`: removes the customized texts of the selected symbol in the current language.
    pub fn reset_to_standard(&mut self) {
        let Some(id) = self.selected_symbol_id() else {
            return;
        };
        let key = id.clone();
        let Some(texts) = self.custom_symbol_texts.get(&key).cloned() else {
            return;
        };
        let lang_id = self.lang_id();
        let remaining: Vec<SymbolText> = texts.into_iter().filter(|t| t.lang != lang_id).collect();
        if remaining.is_empty() {
            self.custom_symbol_texts.remove(&key);
            self.custom_symbol_key.remove(&key);
        } else {
            self.custom_symbol_texts.insert(key, remaining);
        }
        self.update_controls_from_id(&id);
        self.refresh_symbol_list();
    }

    /// `CanChangeText`.
    pub fn can_change_text(&self) -> bool {
        self.selected_symbol.is_some()
    }

    /// `ChangeTextCommand`, first half: keeps the edits and returns the view model of the dialog that enters
    /// the texts of the selected symbol in the current language, which the interface shows. `None` when there
    /// is no symbol database, no selected symbol or no such language.
    pub fn begin_change_text(&mut self) -> Option<EnterSymbolTextDialogViewModel> {
        self.commit_current_edits();
        let db = self.symbol_db.clone()?;
        let id = self.selected_symbol_id()?;
        let symbol = db.symbol(&id).ok()?;
        let kind = symbol.kind();
        let language = db.get_language(&self.lang_id())?.clone();
        let current = if self.is_text_customized(&id) {
            self.custom_symbol_texts.get(&id).cloned().unwrap_or_default()
        } else {
            symbol.symbol_texts().to_vec()
        };
        let sym_texts: Vec<SymbolText> = current.into_iter().filter(|t| t.lang == language.lang_id).collect();
        let has_plural = sym_texts.iter().any(|t| t.plural);
        let has_gender = sym_texts.iter().any(|t| !t.gender.is_empty());
        let has_case = sym_texts.iter().any(|t| !t.case.is_empty());
        let is_modifier = matches!(kind, 'E' | 'C' | 'G' | 'F') && id != "11.15" && !id.starts_with("10.");
        let is_noun = kind == 'D' || id == "11.15" || id.starts_with("10.");
        let can_have_case = is_noun;
        let can_modify_case = matches!(kind, 'F' | 'E' | 'C' | 'G');
        let allow_plural = (is_noun && language.plural_nouns) || (kind == 'E' && language.plural_modifiers);
        let allow_gender = is_modifier && language.gender_modifiers;
        let allow_case = can_have_case && language.case_modifiers;

        let mut vm = EnterSymbolTextDialogViewModel::default();
        vm.set_symbol_db(Some(db));
        let (gender_list, case_list) =
            (is_noun && language.gender_modifiers, can_modify_case && language.case_modifiers);
        vm.set_language(Some(language));
        vm.allow_plural_forms = allow_plural;
        vm.set_show_plural_forms(allow_plural && has_plural);
        vm.allow_gender_forms = allow_gender;
        vm.set_show_gender_forms(allow_gender && has_gender);
        vm.allow_case_forms = allow_case;
        vm.set_show_case_forms(allow_case && has_case);
        vm.show_gender_list = gender_list;
        vm.show_case_list = case_list;
        vm.translate_fill_in = !self.use_as_localize_tool && is_modifier;
        vm.set_symbol_texts(sym_texts); // must be last: seeds the grid and the choosers
        Some(vm)
    }

    /// `ChangeTextCommand`, second half: takes the texts of the dialog that the user accepted.
    pub fn end_change_text(&mut self, vm: &mut EnterSymbolTextDialogViewModel) {
        let Some(id) = self.selected_symbol_id() else {
            return;
        };
        let lang_id = self.lang_id();
        let key = id.clone();
        let mut result = vm.symbol_texts();
        if let Some(existing) = self.custom_symbol_texts.get(&key) {
            result.extend(existing.iter().filter(|t| t.lang != lang_id).cloned());
        }
        self.custom_symbol_texts.insert(key.clone(), result);
        self.custom_symbol_key.insert(key, self.show_key_checked);
        self.update_controls_from_id(&id);
        self.refresh_symbol_list();
    }
}
