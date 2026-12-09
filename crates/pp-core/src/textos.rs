//! The translated texts of the program (phase 6, batch 6.1): the resource sets of the Avalonia interface and of the
//! core of C# (`UIText`, `MiscText`, `CommandNameText`, `ReportText`, `SelectionDescriptionText` and
//! `StatusBarText`), converted from the `.resx` files by `rust/tools/textos/gerar.ps1` into the tables of
//! `textos/gerados/`, one per language. The lookup is the one of `ResourceManager.GetString`: the exact culture, then
//! its parents (`pt-BR`, `pt`), then the neutral resources (English), key by key. `LocalizedString.Value` shows
//! `[key]` when the key is missing everywhere.
//!
//! The current language is global (as `CultureInfo.CurrentUICulture` is for the whole program); the program
//! starts in English and the interface sets it ([`definir_idioma`]).

mod gerados;

use std::sync::RwLock;

pub use gerados::IDIOMAS;

/// `UIText.resx` of `AvPurplePen`: the texts of the windows, dialogs and menus.
pub const UI_TEXT: &str = "UIText";
/// `MiscText.resx` of `PurplePenCore`.
pub const MISC_TEXT: &str = "MiscText";
/// `CommandNameText.resx` of `PurplePenCore`: the names of the undo commands.
pub const COMMAND_NAME_TEXT: &str = "CommandNameText";
/// `ReportText.resx` of `PurplePenCore`.
pub const REPORT_TEXT: &str = "ReportText";
/// `SelectionDescriptionText.resx` of `PurplePenCore`.
pub const SELECTION_DESCRIPTION_TEXT: &str = "SelectionDescriptionText";
/// `StatusBarText.resx` of `PurplePenCore`.
pub const STATUS_BAR_TEXT: &str = "StatusBarText";

/// One language of the tables.
pub struct Idioma {
    /// The culture name (`pt-BR`); empty for the neutral resources (English).
    pub codigo: &'static str,
    /// The name of the language in the language itself (`CultureInfo.NativeName`); "English" for the neutral one.
    pub nome: &'static str,
    /// The texts (set, key, value), in binary order of (set, key).
    pub textos: &'static [(&'static str, &'static str, &'static str)],
}

/// The current language code; empty is English.
static IDIOMA_ATUAL: RwLock<String> = RwLock::new(String::new());

/// The code of the current language, "en" when none was set.
pub fn idioma_atual() -> String {
    let guarda = IDIOMA_ATUAL.read().unwrap_or_else(|e| e.into_inner());
    if guarda.is_empty() { "en".to_string() } else { guarda.clone() }
}

/// Changes the current language (`CultureInfo.CurrentUICulture`). Any culture name is accepted: one without tables
/// shows the neutral texts, as in .NET.
pub fn definir_idioma(codigo: &str) {
    *IDIOMA_ATUAL.write().unwrap_or_else(|e| e.into_inner()) = codigo.to_string();
}

/// The languages that have their own texts, with the neutral one (English) first.
pub fn idiomas() -> &'static [Idioma] {
    IDIOMAS
}

/// Has the language, by its exact code (case ignored), tables of its own?
pub fn tem_idioma(codigo: &str) -> bool {
    !codigo.is_empty() && IDIOMAS.iter().any(|i| i.codigo.eq_ignore_ascii_case(codigo))
}

/// The culture names to try for a language, in the order of the resource fallback: the name, each parent (the name
/// without its last part) and the neutral resources (empty code).
pub fn cadeia_de_recuo(codigo: &str) -> Vec<&str> {
    let mut cadeia = Vec::new();
    let mut atual = codigo;
    while !atual.is_empty() {
        cadeia.push(atual);
        match atual.rfind('-') {
            Some(p) => atual = &atual[..p],
            None => break,
        }
    }
    cadeia.push("");
    cadeia
}

/// The text of one language table, by binary search.
fn procurar(idioma: &'static Idioma, conjunto: &str, chave: &str) -> Option<&'static str> {
    idioma.textos.binary_search_by(|(s, k, _)| (*s, *k).cmp(&(conjunto, chave))).ok().map(|i| idioma.textos[i].2)
}

/// `ResourceManager.GetString(key, culture)`: the text of the language with the fallback to the parents and to the
/// neutral resources, or `None` when the key does not exist in any of them.
pub fn consultar_em(idioma: &str, conjunto: &str, chave: &str) -> Option<&'static str> {
    for codigo in cadeia_de_recuo(idioma) {
        if let Some(tabela) = IDIOMAS.iter().find(|i| i.codigo.eq_ignore_ascii_case(codigo))
            && let Some(valor) = procurar(tabela, conjunto, chave)
        {
            return Some(valor);
        }
    }
    None
}

/// The text in the current language, or `None` when the key does not exist.
pub fn consultar(conjunto: &str, chave: &str) -> Option<&'static str> {
    consultar_em(&idioma_atual(), conjunto, chave)
}

/// The text of a key in the current language; `[key]` when it does not exist (`LocalizedString.Value`).
pub fn texto(conjunto: &str, chave: &str) -> String {
    consultar(conjunto, chave).map_or_else(|| format!("[{chave}]"), str::to_string)
}

/// The text of a key of `UIText` in the current language, or `fallback` (the English literal of the caller) when
/// the key does not exist.
pub fn ui(chave: &str, fallback: &'static str) -> &'static str {
    consultar(UI_TEXT, chave).unwrap_or(fallback)
}

/// The text of a key of `MiscText` in the current language, or `fallback`.
pub fn misc(chave: &str, fallback: &'static str) -> &'static str {
    consultar(MISC_TEXT, chave).unwrap_or(fallback)
}

/// The text of a key of any set in the current language, or `fallback` (the English text) when the key does not exist.
/// The modules of texts of the program (`misc_text`, `ui_text`, ...) are functions that call this.
pub fn com_recuo(conjunto: &str, chave: &str, fallback: &'static str) -> &'static str {
    consultar(conjunto, chave).unwrap_or(fallback)
}
