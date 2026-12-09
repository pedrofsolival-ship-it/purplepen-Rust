//! `EnterSymbolTextDialog` ("Customized Symbol Text"): the texts of a symbol in a language, one row for each form
//! (number, gender and case). The columns of the forms follow the three check boxes; OK checks that the texts of a
//! modifier have the "*" of the fill-in.

use super::{Estado, REQUER_ASTERISCO, cabecalho, combo, erro, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::EnterSymbolTextDialogViewModel;
use pp_ui::controlos::{caixa_marcar, grelha_editavel};
use std::sync::Arc;

/// `MiscText.Plural` and `MiscText.Singular`.
#[allow(non_snake_case)]
fn PLURAL() -> &'static str {
    crate::t("MiscText_Plural", "plural")
}
#[allow(non_snake_case)]
fn SINGULAR() -> &'static str {
    crate::t("MiscText_Singular", "singular")
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut EnterSymbolTextDialogViewModel,
    est: &mut Estado,
    srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("EnterSymbolText_Text", "Customized Symbol Text"), 490.0);
    ui.label(crate::t(
        "EnterSymbolText_labelDescription_Text",
        "Enter the customized text for the symbol in the \"Text\" column.",
    ));
    ui.horizontal(|ui| {
        if vm.allow_plural_forms {
            let mut v = vm.show_plural_forms();
            if caixa_marcar(ui, &mut v, crate::t("EnterSymbolText_checkBoxPlural_Text", "Show plural forms")).changed()
            {
                vm.set_show_plural_forms(v);
            }
        }
        if vm.allow_gender_forms {
            let mut v = vm.show_gender_forms();
            if caixa_marcar(ui, &mut v, crate::t("EnterSymbolText_checkBoxGender_Text", "Show gender forms")).changed()
            {
                vm.set_show_gender_forms(v);
            }
        }
        if vm.allow_case_forms {
            let mut v = vm.show_case_forms();
            if caixa_marcar(ui, &mut v, crate::t("EnterSymbolText_checkBoxCases_Text", "Show case forms")).changed() {
                vm.set_show_case_forms(v);
            }
        }
    });
    ui.add_space(6.0);
    // The columns that are shown: Number, Gender and Case are read-only, Text is edited in place.
    let (numero, genero, caso) = (vm.number_column_visible(), vm.gender_column_visible(), vm.case_column_visible());
    let mut colunas: Vec<(&str, f32, bool)> = Vec::new();
    if numero {
        colunas.push((crate::t("EnterSymbolText_numberColumn_HeaderText", "Number"), 80.0, false));
    }
    if genero {
        colunas.push((crate::t("EnterSymbolText_genderColumn_HeaderText", "Gender"), 90.0, false));
    }
    if caso {
        colunas.push((crate::t("EnterSymbolText_caseColumn_HeaderText", "Case"), 90.0, false));
    }
    let largura_texto = 470.0 - colunas.iter().map(|c| c.1).sum::<f32>();
    colunas.push((crate::t("AddCourse_descKindCombo_Items1", "Text"), largura_texto, true));
    let mut linhas: Vec<Vec<String>> = vm
        .rows
        .iter()
        .map(|f| {
            let mut v = Vec::new();
            if numero {
                v.push(if f.plural { PLURAL() } else { SINGULAR() }.to_string());
            }
            if genero {
                v.push(f.gender.clone());
            }
            if caso {
                v.push(f.noun_case.clone());
            }
            v.push(f.text.clone());
            v
        })
        .collect();
    ScrollArea::vertical().id_salt("gradeTextos").max_width(480.0).max_height(190.0).min_scrolled_height(190.0).show(
        ui,
        |ui| {
            grelha_editavel(ui, "gradeTextos", &colunas, &mut linhas, &[], &mut est.selecao);
        },
    );
    for (fila, nova) in vm.rows.iter_mut().zip(&linhas) {
        if let Some(texto) = nova.last()
            && *texto != fila.text
        {
            fila.text = texto.clone();
        }
    }
    ui.add_space(6.0);
    egui::Grid::new("grelhaEscolhas").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        if vm.show_gender_list {
            ui.label(crate::t("EnterSymbolText_labelGenderChooser_Text", "Gender:"));
            let itens: Vec<String> = vm.gender_choices.clone();
            let refs: Vec<&str> = itens.iter().map(String::as_str).collect();
            let mut i = vm.selected_gender.as_ref().and_then(|g| itens.iter().position(|x| x == g)).unwrap_or(0);
            if combo(ui, "comboBoxGenderChooser", 150.0, &mut i, &refs) {
                vm.selected_gender = itens.get(i).cloned();
            }
            ui.end_row();
        }
        if vm.show_case_list {
            ui.label(crate::t("EnterSymbolText_labelCaseChooser_Text", "Case of modified symbol:"));
            let nomes: Vec<String> = vm
                .case_choices
                .iter()
                .map(|c| {
                    if c.is_unchanged {
                        crate::t("EnterSymbolText_defaultCaseText", "(unchanged)").to_string()
                    } else {
                        c.value.clone()
                    }
                })
                .collect();
            let refs: Vec<&str> = nomes.iter().map(String::as_str).collect();
            let mut i =
                vm.selected_case_choice.as_ref().and_then(|s| vm.case_choices.iter().position(|c| c == s)).unwrap_or(0);
            if combo(ui, "comboBoxCaseChooser", 150.0, &mut i, &refs) {
                vm.selected_case_choice = vm.case_choices.get(i).cloned();
            }
            ui.end_row();
        }
    });
    let fim = rodape(ui, "", crate::t("AboutForm_okButton_Text", "OK"), true);
    if fim == Some(true)
        && let Some(f) = vm.find_row_missing_star()
    {
        est.selecao = vm.rows.iter().position(|r| std::ptr::eq(r, f));
        erro(srv, REQUER_ASTERISCO().to_string());
        return None;
    }
    fim
}
