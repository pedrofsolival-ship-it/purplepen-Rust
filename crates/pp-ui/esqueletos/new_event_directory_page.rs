//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventDirectoryPage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (1):
//!   - ChooseFolderButton_Click (L32)

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 10
    ui.vertical(|ui| {
        ui.label("What folder (directory) do you want to save your course event file in?" /* NewEventDirectory_newEventDirectoryLabel_Text */);
        if crate::controlos::botao_opcao(ui, vm.use_map_directory, "In the same folder as the map file." /* NewEventDirectory_useMapDirectory_Text */).clicked() { vm.use_map_directory = true; }
        if crate::controlos::botao_opcao(ui, vm.use_other_folder, "In another folder I choose." /* NewEventDirectory_useOtherFolder_Text */).clicked() { vm.use_other_folder = true; }
        ui.add_enabled_ui(vm.use_other_folder, |ui| {
            if crate::controlos::botao(ui, "Choose Folder..." /* NewEventDirectory_chooseFolder_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=ChooseFolderButton_Click */ }
        });
        if vm.show_directory_name() {
            ui.group(|ui| { ui.strong("Selected Folder" /* NewEventDirectory_directoryDisplay_Text */);
                crate::controlos::campo_texto(ui, "caixa_1", &mut vm.directory_name, 200.0, "");
            });
        }
    });
    resultado
}
