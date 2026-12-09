//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/EventFileDialog.axaml
//! ViewModel Rust: EventFileDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L51)
//!   - CancelButton_Click (L58)

use pp_app_core::dialogs::EventFileDialogViewModel;

/// Chave do titulo no `UIText.resx`: ChangeMapFile_Text.
pub const TITULO: &str = "Map File";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 600.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut EventFileDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 8
    ui.vertical(|ui| {
        ui.group(|ui| { ui.strong("Current Map File" /* ChangeMapFile_mapFileDisplay_Text */);
            crate::controlos::campo_texto(ui, "mapFileNameTextBox", &mut vm.map_file, 200.0, "");
        });
        if crate::controlos::botao(ui, "_Choose map file..." /* ChangeMapFile_buttonChooseFile_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.choose_map_file(/* TODO args */); }
        if vm.has_error() {
            // StackPanel: espacamento 8
            ui.horizontal(|ui| {
                // <Path> grafico/ornamento (ver .axaml L90)
                ui.label((vm.error_message_text).to_string());
            });
        }
        if vm.show_scale_dpi_panel() {
            // Grid colunas=[Auto,*] linhas=[Auto,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                ui.label("Scale:" /* ChangeMapFile_labelScale_Text */);
                // StackPanel: espacamento 4
                ui.horizontal(|ui| {
                    ui.label("1 :" /* ChangeMapFile_labelOneTo_Text */);
                    crate::controlos::campo_texto(ui, "textBoxScale", &mut vm.scale_text, 80.0, "");
                });
                ui.end_row();
                if vm.show_dpi_row() {
                    ui.label("Resolution:" /* ChangeMapFile_labelDpi_Text */);
                }
                if vm.show_dpi_row() {
                    // StackPanel: espacamento 4
                    ui.horizontal(|ui| {
                        crate::controlos::campo_texto(ui, "textBoxDpi", &mut vm.dpi_text, 80.0, "");
                        ui.label("dots per inch" /* ChangeMapFile_labelDpi2_Text */);
                    });
                }
                ui.end_row();
            });
        }
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_5").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EventMapFile.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            ui.add_enabled_ui(vm.is_ok_enabled(), |ui| {
                if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            });
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
