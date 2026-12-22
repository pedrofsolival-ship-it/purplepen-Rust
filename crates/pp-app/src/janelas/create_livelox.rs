//! The dialog that creates the files for Livelox (new in Rust): the name of the files, the resolution of the image of the
//! map and the folder. It follows the dialog of the RouteGadget files ([`super::create_route_gadget`]).

use super::pasta::grupo_pasta;
use super::{Estado, cabecalho, grupo_cheio, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{RichText, Ui};
use pp_app_core::dialogs::CreateLiveloxDialogViewModel;
use pp_ui::controlos::campo_texto;
use pp_ui::numero::campo_decimal;
use std::sync::Arc;

/// The page of Livelox for the organisers of events.
const DOCUMENTACAO: &str = "https://www.livelox.com/Documentation/EventOrganisers";

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut CreateLiveloxDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("CreateLivelox_Text", "Create Livelox Files"), 516.0);
    if est.pasta.aberta() {
        est.pasta.desenhar(
            ui,
            crate::t("CreateLivelox_folderBrowserDialog_Description", "Select a folder for the Livelox files"),
            &mut vm.output.output_directory,
        );
        return None;
    }
    ui.add(
        egui::Label::new(crate::t(
            "CreateLivelox_information_Text",
            "Creates an image of the map (.png), the courses (IOF XML 3.0) and one PDF file per course, without the map. Upload these files to your event on the Livelox web site.",
        ))
        .wrap(),
    );
    if ui.link(RichText::new(crate::t("CreateLivelox_learnMoreLink_Text", "Learn more about Livelox"))).clicked() {
        crate::servicos::abrir_url(DOCUMENTACAO);
    }
    ui.add_space(8.0);
    let mut pasta = std::mem::take(&mut est.pasta);
    super::colunas(ui, |colunas| {
        colunas[0].vertical(|ui| {
            grupo_cheio(ui, crate::t("ChangeText_fileNameMenuItem_Text", "File Name"), |ui| {
                ui.add(
                    egui::Label::new(crate::t(
                        "CreateLivelox_fileName_Text",
                        "Enter the name, without extension, with which all the files begin:",
                    ))
                    .wrap(),
                );
                campo_texto(ui, "fileNameTextBox", &mut vm.file_base_name, 230.0, "");
            });
            ui.add_space(8.0);
            grupo_cheio(ui, crate::t("CreateLivelox_mapImage_Text", "Map image"), |ui| {
                ui.add(
                    egui::Label::new(crate::t(
                        "CreateLivelox_resolution_Text",
                        "Resolution (pixels per meter in the terrain):",
                    ))
                    .wrap(),
                );
                ui.add(
                    campo_decimal(&mut vm.resolution, 2)
                        .range(
                            CreateLiveloxDialogViewModel::MIN_RESOLUTION..=CreateLiveloxDialogViewModel::MAX_RESOLUTION,
                        )
                        .speed(0.05),
                );
            });
        });
        grupo_pasta(&mut colunas[1], &mut vm.output, &mut pasta);
    });
    est.pasta = pasta;
    rodape(ui, "", crate::t("CreateImageFiles_createButton_Text", "Create"), vm.can_create())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// The dialog uses the chooser of [`Estado`], the only one that the host gives the dialog of the system: with it open,
    /// the controls of the dialog are not drawn.
    #[test]
    fn usa_o_seletor_de_pastas_do_estado() {
        let srv = Arc::new(ServicoDialogos::new());
        for aberto in [false, true] {
            let ctx = egui::Context::default();
            pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
            pp_ui::controlos::observar(&ctx, true);
            let mut est = Estado::default();
            if aberto {
                est.pasta.abrir(&ctx, "");
            }
            let mut vm = CreateLiveloxDialogViewModel::default();
            ctx.run_ui(egui::RawInput::default(), |ui| {
                desenhar(ui, &mut vm, &mut est, &srv);
            })
            .textures_delta
            .clear();
            assert_eq!(pp_ui::controlos::rect_de(&ctx, "campo:fileNameTextBox").is_none(), aberto);
        }
    }
}
