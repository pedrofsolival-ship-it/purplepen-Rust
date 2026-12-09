//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/LegAssignmentsDialog.axaml
//! ViewModel Rust: LegAssignmentsDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L152 DataGridTextColumn Binding=Branch -> branch (nao encontrado)
//! Handlers de code-behind (3):
//!   - OkButton_Click (L96)
//!   - CancelButton_Click (L102)
//!   - LinkLabel_Click (L119)
//! Elementos sem equivalente automatico: DataGridTemplateColumn

use pp_app_core::dialogs::LegAssignmentsDialogViewModel;

/// Chave do titulo no `UIText.resx`: LegAssignmentsDialog_Text.
pub const TITULO: &str = "Leg Assignments";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 380.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 420.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

#[derive(Default)]
pub struct EstadoLocal {
    pub sel_1: Option<usize>,
}

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut LegAssignmentsDialogViewModel, loc: &mut EstadoLocal) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("To assign a specific leg to a specific branch, type the leg number(s) below. Legs not assigned to a branch will be distributed among remaining branches randomly." /* LegAssignmentsDialog_labelDescription_Text */);
    // Dock=Top
    if crate::controlos::botao(ui, "More information..." /* LegAssignmentsDialog_linkLabel_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=LinkLabel_Click */ }
    // DataGrid: colunas e linhas; selecao em loc.sel_1
    let linhas: Vec<Vec<String>> = vm.rows.iter().map(|fila| vec![String::new() /* TODO Branch */, String::new() /* TODO ? */]).collect();
    crate::controlos::grelha(ui, "grade_1", &[("Branch" /* LegAssignmentsDialog_BranchColumn_HeaderText */, 100.0), ("Legs" /* LegAssignmentsDialog_LegsColumn_HeaderText */, 100.0)], &linhas, &mut loc.sel_1);
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=VariationFixedBranches.htm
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
