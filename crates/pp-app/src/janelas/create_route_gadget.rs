//! `CreateRouteGadgetDialog`: the name of the two RouteGadget files (the image and the IOF XML), the version of the XML and
//! the folder.

use super::pasta::{PastaAberta, grupo_pasta};
use super::{Estado, cabecalho, combo, grupo_cheio, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{RichText, Ui};
use pp_app_core::dialogs::CreateRouteGadgetDialogViewModel;
use pp_ui::controlos::campo_texto;
use std::sync::Arc;

#[derive(Default)]
struct Local {
    pasta: PastaAberta,
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateRouteGadgetDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreateRouteGadget_Text", "Create RouteGadget Files"), 516.0);
    if est.local::<Local>().pasta.aberta() {
        est.local::<Local>().pasta.desenhar(
            ui,
            crate::t("CreateImageFiles_folderBrowserDialog_Description", "Select a folder for the OCAD files"),
            &mut vm.output.output_directory,
        );
        return None;
    }
    ui.add(
        egui::Label::new(
            crate::t("CreateRouteGadget_label2_Text", "RouteGadget requires both an image file (.gif) and IOF XML file (.xml). Choose the name and folder for both of these files."),
        )
        .wrap(),
    );
    if ui
        .link(RichText::new(crate::t("CreateRouteGadget_learnMoreLink_Text", "Learn more about RouteGadget")))
        .clicked()
    {
        crate::servicos::abrir_url("http://help.purple-pen.org/FileCreateRouteGadget.htm");
    }
    ui.add_space(8.0);
    let mut pasta = std::mem::take(&mut est.local::<Local>().pasta);
    super::colunas(ui, |colunas| {
        colunas[0].vertical(|ui| {
            grupo_cheio(ui, crate::t("ChangeText_fileNameMenuItem_Text", "File Name"), |ui| {
                ui.add(
                    egui::Label::new(crate::t(
                        "CreateRouteGadget_label1_Text",
                        "Enter the name (without .xml or .gif) for both of the RouteGadget files:",
                    ))
                    .wrap(),
                );
                campo_texto(ui, "fileNameTextBox", &mut vm.file_base_name, 230.0, "");
            });
            ui.add_space(8.0);
            grupo_cheio(ui, crate::t("CreateRouteGadget_groupBox1_Text", "IOF XML"), |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::t("CreateRouteGadget_labelIofXml_Text", "IOF XML Version:"));
                    let mut i = usize::from(vm.xml_version == 3);
                    if combo(
                        ui,
                        "comboBoxIofXml",
                        80.0,
                        &mut i,
                        &[
                            crate::t("CreateRouteGadget_comboBoxIofXml_Items", "2.0.3"),
                            crate::t("CreateRouteGadget_comboBoxIofXml_Items1", "3.0"),
                        ],
                    ) {
                        vm.xml_version = if i == 1 { 3 } else { 2 };
                    }
                });
            });
        });
        grupo_pasta(&mut colunas[1], &mut vm.output, &mut pasta);
    });
    est.local::<Local>().pasta = pasta;
    rodape(ui, "FileCreateRouteGadget.htm", crate::t("CreateImageFiles_createButton_Text", "Create"), true)
}
