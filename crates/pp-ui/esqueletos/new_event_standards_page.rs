//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventStandardsPage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (5):
//!   - L31 RadioButton IsChecked=IsMap2000 -> is_map2000 (nao encontrado)
//!   - L34 RadioButton IsChecked=IsMap2017 -> is_map2017 (nao encontrado)
//!   - L37 RadioButton IsChecked=IsMapSpr2019 -> is_map_spr2019 (nao encontrado)
//!   - L48 RadioButton IsChecked=IsDescriptions2004 -> is_descriptions2004 (nao encontrado)
//!   - L51 RadioButton IsChecked=IsDescriptions2018 -> is_descriptions2018 (nao encontrado)
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 10
    ui.vertical(|ui| {
        ui.label("Which versions of IOF standards would you like Purple Pen to follow?" /* NewEventStandards_labelStandardsIntro_Text */);
        // Grid colunas=[*,12,*] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.group(|ui| { ui.strong("IOF Map Standard" /* NewEventStandards_groupBoxMapStandard_Text */);
                // StackPanel: espacamento 4
                ui.vertical(|ui| {
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMap2000 */, "ISOM 2000 / ISSOM 2007" /* NewEventStandards_radioButtonMap2000_Text */).clicked() { /* TODO C#: IsMap2000 = true */ }
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMap2017 */, "ISOM 2017" /* NewEventStandards_radioButtonMap2017_Text */).clicked() { /* TODO C#: IsMap2017 = true */ }
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: IsMapSpr2019 */, "ISSprOM 2019" /* NewEventStandards_radioButtonMapSpr2019_Text */).clicked() { /* TODO C#: IsMapSpr2019 = true */ }
                });
            });
            ui.label(""); // coluna vazia
            ui.group(|ui| { ui.strong("IOF Description Standard" /* NewEventStandards_groupBoxDescriptionStandard_Text */);
                // StackPanel: espacamento 4
                ui.vertical(|ui| {
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: IsDescriptions2004 */, "Descriptions 2004" /* NewEventStandards_radioButtonDescriptions2004_Text */).clicked() { /* TODO C#: IsDescriptions2004 = true */ }
                    if crate::controlos::botao_opcao(ui, true /* TODO C#: IsDescriptions2018 */, "Descriptions 2018 or 2024" /* NewEventStandards_radioButtonDescriptions2018_Text */).clicked() { /* TODO C#: IsDescriptions2018 = true */ }
                });
            });
            ui.end_row();
        });
        ui.label("(These settings can be changed later using Event/IOF Standards)" /* NewEventStandards_changeLaterLabel_Text */);
    });
    resultado
}
