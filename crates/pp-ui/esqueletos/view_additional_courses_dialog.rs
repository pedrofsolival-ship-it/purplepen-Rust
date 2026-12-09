//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ViewAdditionalCoursesDialog.axaml
//! ViewModel Rust: ViewAdditionalCoursesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L45)
//!   - CancelButton_Click (L51)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::ViewAdditionalCoursesDialogViewModel;

/// Chave do titulo no `UIText.resx`: ViewAdditionalCourses_Text.
pub const TITULO: &str = "View Additional Courses";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 290.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 380.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut ViewAdditionalCoursesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label((vm.course_name).to_string() /* StringFormat ViewAdditionalCourses_labelInstructions_Text: "Choose additional courses to view with course \"{0}\"." */);
    // TODO controlo <views:CourseSelector> (L75): ver esqueleto proprio ou controlo egui equivalente
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=ViewAdditionalCourses.htm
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
