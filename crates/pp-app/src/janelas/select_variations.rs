//! `SelectVariationsDialog`: which variations of a course are printed or exported (each one, each relay leg, all together).

use super::{Estado, cabecalho, combo, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{ScrollArea, Ui};
use pp_app_core::dialogs::SelectVariationsDialogViewModel;
use pp_ui::controlos::caixa_marcar;
use std::sync::Arc;

#[allow(non_snake_case)]
fn NUMBER_OF_TEAMS() -> &'static str {
    crate::t(
        "SelectVariations_labelNumberOfTeams_Text",
        "This course has {0} relay teams assigned. Use Relay Team Variations... from the Course menu to change the number of teams.",
    )
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut SelectVariationsDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("SelectVariations_Text", "Choose Variations"), 340.0);
    ui.horizontal(|ui| {
        ui.label(crate::t("SelectVariations_label1_Text", "Variations:"));
        let mut i = vm.selected_mode_index.clamp(0, 2) as usize;
        if combo(
            ui,
            "comboBoxVariations",
            200.0,
            &mut i,
            &[
                crate::t("SelectVariations_comboBoxVariations_Items", "Each Variation Separately"),
                crate::t("SelectVariations_comboBoxVariations_Items1", "Each Relay Leg Separately"),
                crate::t("SelectVariations_comboBoxVariations_Items2", "All Variations Combined"),
            ],
        ) {
            vm.selected_mode_index = i as i32;
        }
    });
    ui.add_space(8.0);
    if vm.show_separate_variations_label() {
        ui.label(crate::t(
            "SelectVariations_labelSeparateVariations_Text",
            "One map for each possible variation through the course.",
        ));
    }
    if vm.show_by_leg_label() {
        ui.label(crate::t(
            "SelectVariations_labelByLeg_Text",
            "One map for each leg on the relay teams that you choose.",
        ));
    }
    if vm.show_by_leg_not_available_label() {
        ui.label(crate::t(
            "SelectVariations_labelByLegNotAvailable_Text",
            "You must first define relay teams by selecting Relay Team Variations... from the Course menu.",
        ));
    }
    if vm.show_all_variations_label() {
        ui.label(crate::t(
            "SelectVariations_labelAllVariations_Text",
            "Display all the forks together on a single map.",
        ));
    }
    ui.add_space(8.0);
    if vm.show_variation_panel() {
        caixa_marcar(
            ui,
            &mut vm.use_individual_variations,
            crate::t("SelectVariations_checkBoxSelectIndividualVariations_Text", "Select Individual Variations"),
        );
        if vm.show_individual_variation_list() {
            ScrollArea::vertical().id_salt("variationList").max_height(230.0).min_scrolled_height(230.0).show(
                ui,
                |ui| {
                    for item in &mut vm.available_variations {
                        let texto = item.code_string.clone();
                        caixa_marcar(ui, &mut item.is_checked, &texto);
                    }
                },
            );
        }
    }
    if vm.show_team_panel() {
        ui.label(NUMBER_OF_TEAMS().replace("{0}", &vm.number_of_teams().to_string()));
        ui.add_space(6.0);
        ui.label(crate::t("SelectVariations_label2_Text", "Select which teams to print/export:"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut vm.first_team));
            ui.label(crate::t("SelectVariations_label3_Text", "to"));
            ui.add(egui::DragValue::new(&mut vm.last_team));
        });
    }
    rodape(ui, "ChooseVariations.htm", crate::t("AboutForm_okButton_Text", "OK"), true)
}
