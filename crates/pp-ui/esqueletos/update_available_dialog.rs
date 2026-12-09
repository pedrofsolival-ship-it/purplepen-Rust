//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/UpdateAvailableDialog.axaml
//! ViewModel Rust: UpdateAvailableDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (3):
//!   - RemindLaterButton_Click (L52)
//!   - RemindLaterButton_Click (L68)
//!   - CancelButton_Click (L91)

use pp_app_core::dialogs::UpdateAvailableDialogViewModel;

/// Chave do titulo no `UIText.resx`: UpdateAvailable_Text.
pub const TITULO: &str = "Update Available";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 480.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut UpdateAvailableDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label((vm.message).to_string());
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label((vm.release_message).to_string());
        });
    });
    // Dock=Bottom
    // <Panel>
    if vm.is_asking_to_download() {
        // StackPanel: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "Remind Me Later" /* UpdateAvailable_remindLaterButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            ui.add_enabled_ui(vm.can_download(), |ui| {
                if crate::controlos::botao(ui, "Download and Install" /* UpdateAvailable_downloadButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            });
        });
    }
    if vm.is_message_only() {
        if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
    }
    if vm.is_downloading {
        // Grid colunas=[*,12,Auto] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.add(egui::ProgressBar::new(0.0)); // TODO Value={Binding ProgressValue}
            ui.label(""); // coluna vazia
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            ui.end_row();
        });
    }
    // Dock=Bottom
    if vm.is_downloading {
        ui.label((vm.status_text).to_string());
    }
    resultado
}
