//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PunchCardLayoutDialog.axaml
//! ViewModel Rust: PunchCardLayoutDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L48)
//!   - CancelButton_Click (L54)

use pp_app_core::dialogs::PunchCardLayoutDialogViewModel;

/// Chave do titulo no `UIText.resx`: PunchcardLayoutDialog_Text.
pub const TITULO: &str = "Punch Card Layout";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 330.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PunchCardLayoutDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.group(|ui| { ui.strong("Size" /* PunchcardLayoutDialog_sizeGroupBox_Text */);
            // Grid colunas=[Auto,*] linhas=[Auto,Auto]
            egui::Grid::new("grelha_1").show(ui, |ui| {
                ui.label("Rows:" /* PunchcardLayoutDialog_rowsLabel_Text */);
                ui.add(egui::DragValue::new(&mut vm.boxes_down).range(1..=20));
                ui.end_row();
                ui.label("Columns:" /* PunchcardLayoutDialog_columnsLabel_Text */);
                ui.add(egui::DragValue::new(&mut vm.boxes_across).range(3..=20));
                ui.end_row();
            });
        });
        ui.group(|ui| { ui.strong("Box Order" /* PunchcardLayoutDialog_boxOrderGroupBox_Text */);
            // Grid colunas=[*,*] linhas=[Auto,Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                if crate::controlos::botao_opcao(ui, vm.is_order_lrbt, "").clicked() { vm.is_order_lrbt = true; }
                if crate::controlos::botao_opcao(ui, vm.is_order_rlbt, "").clicked() { vm.is_order_rlbt = true; }
                ui.end_row();
                if crate::controlos::botao_opcao(ui, vm.is_order_lrtb, "").clicked() { vm.is_order_lrtb = true; }
                if crate::controlos::botao_opcao(ui, vm.is_order_rltb, "").clicked() { vm.is_order_rltb = true; }
                ui.end_row();
            });
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_3").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=PunchCardLayout.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    resultado
}
