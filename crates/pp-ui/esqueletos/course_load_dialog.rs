//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CourseLoadDialog.axaml
//! ViewModel Rust: CourseLoadDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L141 DataGridTextColumn Binding=CourseName -> course_name (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L94)
//!   - CancelButton_Click (L100)
//! Elementos sem equivalente automatico: DataGridTemplateColumn

use pp_app_core::dialogs::CourseLoadDialogViewModel;

/// Chave do titulo no `UIText.resx`: CourseLoad_Text.
pub const TITULO: &str = "Course Load";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 400.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 460.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

#[derive(Default)]
pub struct EstadoLocal {
    pub sel_1: Option<usize>,
}

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CourseLoadDialogViewModel, loc: &mut EstadoLocal) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("Set the number of competitors on each course by clicking in the second column and typing a number." /* CourseLoad_courseLoadLabel_Text */);
    // DataGrid: colunas e linhas; selecao em loc.sel_1
    let linhas: Vec<Vec<String>> = vm.rows.iter().map(|fila| vec![String::new() /* TODO CourseName */, String::new() /* TODO ? */]).collect();
    crate::controlos::grelha(ui, "grade_1", &[("Course Name" /* CourseLoad_CourseName_HeaderText */, 100.0), ("Competitor Load" /* CourseLoad_Load_HeaderText */, 100.0)], &linhas, &mut loc.sel_1);
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=CourseCompetitorLoad.htm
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
