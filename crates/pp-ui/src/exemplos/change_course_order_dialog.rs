//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ChangeCourseOrderDialog.axaml
//! ViewModel Rust: ChangeCourseOrderDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L52)
//!   - CancelButton_Click (L58)

use pp_app_core::dialogs::ChangeCourseOrderDialogViewModel;

/// Chave do titulo no `UIText.resx`: ChangeCourseOrder_Text.
pub const TITULO: &str = "Course Order";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 480.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 420.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut ChangeCourseOrderDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Use the \"Move Up\" and \"Move Down\" buttons to change the order that courses are listed in the user interface, reports, and printing." /* ChangeCourseOrder_courseOrderLabel_Text */);
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Right
    // StackPanel: espacamento 40
    ui.vertical(|ui| {
        ui.add_enabled_ui(vm.can_move_up(), |ui| {
            if crate::controlos::botao(
                ui,
                "Move up", /* ChangeCourseOrder_moveUpButton_Text */
                crate::controlos::EstiloBotao::Normal,
            )
            .clicked()
            {
                vm.move_up();
            }
        });
        ui.add_enabled_ui(vm.can_move_down(), |ui| {
            if crate::controlos::botao(
                ui,
                "Move down", /* ChangeCourseOrder_moveDownButton_Text */
                crate::controlos::EstiloBotao::Normal,
            )
            .clicked()
            {
                vm.move_down();
            }
        });
    });
    for (k, fila) in vm.rows.iter().enumerate() {
        if crate::controlos::item_lista(ui, vm.selected_index == k as i32 /* TODO tipo */, fila.course_name(), 0.0)
            .clicked()
        {
            vm.selected_index = k as i32 /* TODO tipo */;
        }
    }
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=CourseCourseOrder.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() {
                resultado = Some(true); /* OK */
            }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked()
            {
                resultado = Some(false); /* Cancelar */
            }
        });
        ui.end_row();
    });
    resultado
}
