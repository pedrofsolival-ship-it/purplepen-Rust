//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/CourseSelector.axaml
//! Sem ViewModel (controlo sem x:DataType)
//! Ligacoes sem correspondencia (4):
//!   - L77 TreeDataTemplate ItemsSource=Children -> children (nao encontrado)
//!   - L85 CheckBox Content=Name -> name (nao encontrado)
//!   - L85 CheckBox IsChecked=IsChecked -> is_checked (nao encontrado)
//!   - L89 Button IsVisible=IsVariationsButtonVisible -> is_variations_button_visible (nao encontrado)
//! Handlers de code-behind (3):
//!   - SelectAll_Click (L28)
//!   - SelectNone_Click (L38)
//!   - ChooseVariationsButton_Click (L89)
//! Elementos sem equivalente automatico: TreeView


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // TODO controlo <TreeView> (L55): ver esqueleto proprio ou controlo egui equivalente
    });
    // Dock=Bottom
    // Grid colunas=[*,*] linhas=[Auto]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        if crate::controlos::botao(ui, "All" /* CourseSelector_selectAll_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectAll_Click */ }
        if crate::controlos::botao(ui, "None" /* CourseSelector_selectNone_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=SelectNone_Click */ }
        ui.end_row();
    });
    resultado
}
