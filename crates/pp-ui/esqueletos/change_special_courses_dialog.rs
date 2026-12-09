//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ChangeSpecialCoursesDialog.axaml
//! ViewModel Rust: ChangeSpecialCoursesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L45)
//!   - CancelButton_Click (L51)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::ChangeSpecialCoursesDialogViewModel;

/// Chave do titulo no `UIText.resx`: ChangeSpecialCourses_Text.
pub const TITULO: &str = "Change Displayed Courses";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 311.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 320.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ChangeSpecialCoursesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Choose the courses that this object will be displayed on:" /* ChangeSpecialCourses_changeDisplayedCoursesLabel_Text */);
    // TODO controlo <views:CourseSelector> (L68): ver esqueleto proprio ou controlo egui equivalente
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=EditChangeDisplayedCourses.htm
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
