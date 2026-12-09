//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/TerrainSettingsDialog.axaml
//! ViewModel Rust: TerrainSettingsDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L99 Button Command=RunAnalysisCommand -> run_analysis (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L50)
//!   - CancelButton_Click (L52)

use pp_app_core::dialogs::TerrainSettingsDialogViewModel;

/// Chave do titulo no `UIText.resx`: TerrainSettings_Text.
pub const TITULO: &str = "Terrain Model";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 640.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 620.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut TerrainSettingsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // StackPanel: espacamento 8
    ui.vertical(|ui| {
        ui.label("The climb of legs can be computed from the contour lines of the OCAD map. The map does not say how high each contour is, so the levels are worked out from the way the contours lie and from the slope ticks. Set the contour interval and check which map symbols are contours." /* TerrainSettings_Explanation */);
        // Grid colunas=[Auto,Auto,*] linhas=[Auto,Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Contour interval (m):" /* TerrainSettings_ContourIntervalLabel */);
            ui.add(egui::DragValue::new(&mut vm.contour_interval).range(0..=100));
            ui.label("0 turns the computed climb off" /* TerrainSettings_ContourIntervalHint */);
            ui.end_row();
            ui.label("Index contour every:" /* TerrainSettings_IndexEveryLabel */);
            ui.add(egui::DragValue::new(&mut vm.index_every).range(1..=20));
            ui.label("contours (usually 5)" /* TerrainSettings_IndexEveryHint */);
            ui.end_row();
            ui.label("Map scale:" /* TerrainSettings_MapScaleLabel */);
            ui.label((vm.map_scale_text).to_string());
            ui.end_row();
        });
        ui.label("Map symbols" /* TerrainSettings_SymbolsHeader */);
        ui.label("The roles are proposed from the names of the symbols in this map. Change them if they are wrong." /* TerrainSettings_SymbolsHint */);
        // Grid colunas=[70,24,*,60,190] linhas=[]
        egui::Grid::new("grelha_2").show(ui, |ui| {
            ui.label("Symbol" /* TerrainSettings_SymbolColumn */);
            ui.label(""); // coluna vazia
            ui.label("Name" /* TerrainSettings_NameColumn */);
            ui.label("Objects" /* TerrainSettings_ObjectsColumn */);
            ui.label("Role in the terrain model" /* TerrainSettings_RoleColumn */);
            ui.end_row();
        });
    });
    egui::Frame::group(ui.style()).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (k, fila) in vm.symbols.iter().enumerate() {
                if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.symbol_id).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
            }
        });
    });
    // Dock=Bottom
    // Grid colunas=[*,Auto] linhas=[]
    // UniformGrid: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    });
    // Dock=Bottom
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // StackPanel: espacamento 4
        ui.vertical(|ui| {
            // StackPanel: espacamento 10
            ui.horizontal(|ui| {
                ui.add_enabled_ui(vm.can_run_analysis(), |ui| {
                    if crate::controlos::botao(ui, "Analyze" /* TerrainSettings_AnalyzeButton */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO C#: Command=RunAnalysisCommand (sem metodo run_analysis no ViewModel Rust) */ }
                });
                if vm.is_analyzing {
                    ui.label("Analyzing the map..." /* TerrainSettings_Analyzing */);
                }
                if vm.analysis_failed {
                    ui.label("No contour could be given a level with these settings." /* TerrainSettings_AnalysisFailed */);
                }
            });
            if vm.has_analysis {
                // Grid colunas=[Auto,Auto,30,Auto,Auto] linhas=[Auto,Auto,Auto]
                egui::Grid::new("grelha_4").show(ui, |ui| {
                    ui.label("Contours with a level:" /* TerrainSettings_LevelledLabel */);
                    ui.label((vm.levelled_contours).to_string());
                    ui.label(""); // coluna vazia
                    ui.label("Slope ticks that agree:" /* TerrainSettings_TicksLabel */);
                    ui.label((vm.ticks_text).to_string());
                    ui.end_row();
                    ui.label("of which guessed:" /* TerrainSettings_AmbiguousLabel */);
                    ui.label((vm.ambiguous_contours).to_string());
                    ui.label(""); // coluna vazia
                    ui.label("Index contours that fit:" /* TerrainSettings_IndexLabel */);
                    ui.label((vm.index_text).to_string());
                    ui.end_row();
                    ui.label("Contours without a level:" /* TerrainSettings_UnlevelledLabel */);
                    ui.label((vm.unlevelled_contours).to_string());
                    ui.label(""); // coluna vazia
                    ui.label("Range of levels (intervals):" /* TerrainSettings_RangeLabel */);
                    ui.label((vm.level_range_text).to_string());
                    ui.end_row();
                });
            }
        });
    });
    resultado
}
