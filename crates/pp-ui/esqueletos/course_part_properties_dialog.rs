//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CoursePartPropertiesDialog.axaml
//! ViewModel Rust: CoursePartPropertiesDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L72 CheckBox IsChecked=ShowFinish -> show_finish (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L49)
//!   - CancelButton_Click (L55)

use pp_app_core::dialogs::CoursePartPropertiesDialogViewModel;

/// Chave do titulo no `UIText.resx`: CoursePartProperties_Text.
pub const TITULO: &str = "Course Part Properties";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 380.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 160.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CoursePartPropertiesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("These settings control the appearance of this part of a multi-part course." /* CoursePartProperties_label1_Text */);
    ui.add_enabled_ui(vm.show_finish_circle_enabled, |ui| {
        { let mut v = true /* TODO C#: ShowFinish */; if crate::controlos::caixa_marcar(ui, &mut v, "Display finish circle on this course part" /* CoursePartProperties_checkBoxDisplayFinish_Text */).changed() { /* TODO C#: ShowFinish = v */ } }
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=CoursePartProperties.htm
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
