//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/LinePropertiesDialog.axaml
//! ViewModel Rust: LinePropertiesDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L52)
//!   - CancelButton_Click (L58)
//! Elementos sem equivalente automatico: avutil:SkiaDrawingView, views:SpecialColorChooser

use pp_app_core::dialogs::LinePropertiesDialogViewModel;

/// Chave do titulo no `UIText.resx`: (literal).
pub const TITULO: &str = "{Binding DialogTitle}";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 440.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut LinePropertiesDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label((vm.usage_text).to_string());
    ui.group(|ui| { ui.strong("Appearance" /* LinePropertiesDialog_groupBox2_Text */);
        // Grid colunas=[Auto,Auto,Auto,*] linhas=[Auto,Auto,Auto,Auto,Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Color:" /* LinePropertiesDialog_label1_Text */);
            // ColumnSpan=3
            // TODO controlo <views:SpecialColorChooser> (L98): ver esqueleto proprio ou controlo egui equivalente
            ui.end_row();
            if vm.line_kind_row_visible() {
                ui.label("Style:" /* LinePropertiesDialog_label2_Text */);
            }
            // ColumnSpan=2
            if vm.line_kind_row_visible() {
                egui::ComboBox::from_id_salt("comboBoxStyle").width(120.0).selected_text((vm.selected_line_kind_index).to_string()).show_ui(ui, |ui| {
                    // 3 ComboBoxItem inline
                    if ui.selectable_label(false, "Single" /* LinePropertiesDialog_comboBoxStyle_Items */).clicked() { vm.selected_line_kind_index = 0; }
                    if ui.selectable_label(false, "Double" /* LinePropertiesDialog_comboBoxStyle_Items1 */).clicked() { vm.selected_line_kind_index = 1; }
                    if ui.selectable_label(false, "Dashed" /* LinePropertiesDialog_comboBoxStyle_Items2 */).clicked() { vm.selected_line_kind_index = 2; }
                });
            }
            ui.end_row();
            if vm.radius_row_visible() {
                ui.label("Corner Radius:" /* LinePropertiesDialog_labelCornerRadius_Text */);
            }
            if vm.radius_row_visible() {
                ui.add(egui::DragValue::new(&mut vm.corner_radius).range(0..=50));
            }
            if vm.radius_row_visible() {
                ui.label("mm" /* LinePropertiesDialog_labelRadiusMm_Text */);
            }
            ui.end_row();
            ui.label("Width:" /* LinePropertiesDialog_labelWidth_Text */);
            ui.add(egui::DragValue::new(&mut vm.line_width).range(0.01..=50));
            ui.label("mm" /* LinePropertiesDialog_labelWidthMm_Text */);
            ui.end_row();
            if vm.gap_size_visible() {
                ui.label("Gap Size:" /* LinePropertiesDialog_labelGapSize_Text */);
            }
            if vm.gap_size_visible() {
                ui.add(egui::DragValue::new(&mut vm.gap_size).range(0.01..=50));
            }
            if vm.gap_size_visible() {
                ui.label("mm" /* LinePropertiesDialog_labelGapSizeMm_Text */);
            }
            ui.end_row();
            if vm.dash_size_visible() {
                ui.label("Dash Size:" /* LinePropertiesDialog_labelDashSize_Text */);
            }
            if vm.dash_size_visible() {
                ui.add(egui::DragValue::new(&mut vm.dash_size).range(0.1..=50));
            }
            if vm.dash_size_visible() {
                ui.label("mm" /* LinePropertiesDialog_labelDashSizeMm_Text */);
            }
            ui.end_row();
        });
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_3").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic={Binding HelpTopic}
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
        });
        ui.end_row();
    });
    // Dock=Bottom
    ui.group(|ui| { ui.strong("Sample" /* LinePropertiesDialog_groupBox1_Text */);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // TODO controlo <avutil:SkiaDrawingView> (L76): ver esqueleto proprio ou controlo egui equivalente
        });
    });
    resultado
}
