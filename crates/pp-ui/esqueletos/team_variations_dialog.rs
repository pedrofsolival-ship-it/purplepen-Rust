//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/TeamVariationsDialog.axaml
//! ViewModel Rust: TeamVariationsDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - PrintButton_Click (L151)
//!   - CloseButton_Click (L158)
//! Elementos sem equivalente automatico: NativeWebView, html:HtmlPanel

use pp_app_core::dialogs::TeamVariationsDialogViewModel;

/// Chave do titulo no `UIText.resx`: TeamVariationsForm_Text.
pub const TITULO: &str = "Relay Team Variations";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 720.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 560.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut TeamVariationsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[Auto,Auto,20,Auto,Auto,*,Auto] linhas=[Auto,Auto,Auto]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.label("Number of teams:" /* TeamVariationsForm_label1_Text */);
        ui.add(egui::DragValue::new(&mut vm.number_of_teams).range(0..=9999));
        ui.label(""); // coluna vazia
        ui.label("Number of legs:" /* TeamVariationsForm_label2_Text */);
        ui.add(egui::DragValue::new(&mut vm.number_of_legs).range(1..=20));
        ui.label(""); // coluna vazia
        if crate::controlos::botao(ui, "Assign Variations" /* TeamVariationsForm_buttonCalculate_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
        ui.label("Team numbers start at: " /* TeamVariationsForm_label3_Text */);
        ui.add(egui::DragValue::new(&mut vm.first_team_number).range(1..=99999));
        ui.end_row();
        // ColumnSpan=3
        if crate::controlos::botao(ui, "Assign fixed legs to branches..." /* TeamVariationsForm_fixedLegsLink_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.assign_legs(/* TODO args */); }
        ui.label(""); // coluna vazia
        ui.label(""); // coluna vazia
        // ColumnSpan=3
        crate::controlos::caixa_marcar(ui, &mut vm.hide_variations_on_map, "Hide variation codes on map" /* TeamVariationsForm_checkBoxHideVariationsFromMap_Text */);
        ui.end_row();
    });
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // <Panel>
        // TODO controlo <NativeWebView> (L179): ver esqueleto proprio ou controlo egui equivalente
        // TODO controlo <html:HtmlPanel> (L180): ver esqueleto proprio ou controlo egui equivalente
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        // StackPanel: espacamento 12
        ui.horizontal(|ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=CourseRelayTeamVariations.htm
            // UniformGrid: espacamento 8
            ui.horizontal(|ui| {
                if crate::controlos::botao(ui, "Export..." /* TeamVariationsForm_buttonExport_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.export(/* TODO args */); }
                if crate::controlos::botao(ui, "Print..." /* TeamVariationsForm_buttonPrint_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=PrintButton_Click */ }
            });
        });
        ui.label(""); // coluna vazia
        if crate::controlos::botao(ui, "Close" /* TeamVariationsForm_buttonClose_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        ui.end_row();
    });
    resultado
}
