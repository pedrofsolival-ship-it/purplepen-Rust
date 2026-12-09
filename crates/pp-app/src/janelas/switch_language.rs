//! `SwitchLanguageDialog` ("Switch Language"): the list of the languages of the program, each with its name and its code (in
//! a muted color). OK or a double click chooses the selected language.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{Align2, Color32, ScrollArea, Ui, pos2};
use pp_app_core::dialogs::SwitchLanguageDialogViewModel;
use pp_ui::controlos::item_lista;
use pp_ui::tema::{fonte, tipografia};
use std::sync::Arc;

/// `SwitchLanguageDialog_Prompt`.
#[allow(non_snake_case)]
fn PEDIDO() -> &'static str {
    crate::t("SwitchLanguageDialog_Prompt", "Select a language:")
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut SwitchLanguageDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("SwitchLanguageDialog_Title", "Switch Language"), 318.0);
    ui.set_max_width(318.0);
    ui.label(PEDIDO());
    ui.add_space(8.0);
    let mut duplo = false;
    let escuro = ui.visuals().dark_mode;
    let apagada = pp_ui::tema::token(escuro, "MutedForeground")
        .map(|c| Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8))
        .unwrap_or(Color32::GRAY);
    ScrollArea::vertical().id_salt("languageListBox").max_height(300.0).min_scrolled_height(300.0).show(ui, |ui| {
        ui.set_width(318.0);
        for item in &vm.available_languages {
            let escolhido = vm.selected_language.as_deref() == Some(item.code.as_str());
            let r = item_lista(ui, escolhido, &item.display_name, 0.0);
            // The code, after the name, smaller and muted (the second `TextBlock` of the item template).
            let largura =
                ui.painter().layout_no_wrap(item.display_name.clone(), fonte(tipografia::COMPACTO), Color32::WHITE);
            ui.painter().text(
                pos2(r.rect.min.x + 8.0 + largura.size().x + 8.0, r.rect.center().y + 1.0),
                Align2::LEFT_CENTER,
                &item.code,
                fonte(tipografia::PEQUENO),
                if escolhido { ui.visuals().strong_text_color() } else { apagada },
            );
            if r.clicked() {
                vm.selected_language = Some(item.code.clone());
            }
            if r.double_clicked() {
                vm.selected_language = Some(item.code.clone());
                duplo = true;
            }
        }
    });
    if duplo {
        return Some(true);
    }
    rodape(ui, "FileSetProgramLanguage.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
