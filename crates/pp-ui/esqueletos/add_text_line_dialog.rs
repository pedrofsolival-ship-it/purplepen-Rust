//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AddTextLineDialog.axaml
//! ViewModel Rust: AddTextLineDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L54)
//!   - CancelButton_Click (L60)

use pp_app_core::dialogs::AddTextLineDialogViewModel;

/// Chave do titulo no `UIText.resx`: AddTextLine_Text.
pub const TITULO: &str = "Add Text Line";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 438.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 224.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut AddTextLineDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Enter text to place on separate line of control descriptions:" /* AddTextLine_textLineLabel_Text */);
    // AcceptsReturn: caixa de varias linhas
    crate::controlos::campo_texto(ui, "textBoxText", &mut vm.text, 200.0, "");
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=ItemAddTextLine.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*] linhas=[Auto,Auto]
    egui::Grid::new("grelha_3").show(ui, |ui| {
        ui.label("Position:" /* AddTextLine_positionLabel_Text */);
        egui::ComboBox::from_id_salt("comboBoxPosition").width(120.0).selected_text((vm.position_index).to_string()).show_ui(ui, |ui| {
            // 2 ComboBoxItem inline
            if ui.selectable_label(false, "" /* TODO cabecalho */).clicked() { vm.position_index = 0; }
            if ui.selectable_label(false, "" /* TODO cabecalho */).clicked() { vm.position_index = 1; }
        });
        ui.end_row();
        ui.label("Courses:" /* AddTextLine_coursesLabel_Text */);
        ui.add_enabled_ui(vm.is_courses_enabled(), |ui| {
            egui::ComboBox::from_id_salt("comboBoxCourses").width(120.0).selected_text((vm.courses_index).to_string()).show_ui(ui, |ui| {
                // 2 ComboBoxItem inline
                if ui.selectable_label(false, "This course only" /* AddTextLine_comboBoxCourses_Items */).clicked() { vm.courses_index = 0; }
                if ui.selectable_label(false, "" /* TODO cabecalho */).clicked() { vm.courses_index = 1; }
            });
        });
        ui.end_row();
    });
    resultado
}
