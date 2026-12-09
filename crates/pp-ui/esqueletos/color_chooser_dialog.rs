//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/ColorChooserDialog.axaml
//! ViewModel ColorChooserDialogViewModel sem correspondente Rust (ligacoes nao resolvidas)
//! Ligacoes sem correspondencia (4):
//!   - L69 NumericUpDown Value=Cyan -> cyan (nao encontrado)
//!   - L83 NumericUpDown Value=Magenta -> magenta (nao encontrado)
//!   - L96 NumericUpDown Value=Yellow -> yellow (nao encontrado)
//!   - L108 NumericUpDown Value=Black -> black (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L44)
//!   - CancelButton_Click (L50)

/// Chave do titulo no `UIText.resx`: ColorChooserDialog_Text.
pub const TITULO: &str = "Choose Color";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 370.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        // Grid colunas=[Auto,Auto,36,Auto,Auto] linhas=[Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Cyan:" /* ColorChooserDialog_label1_Text */);
            // TODO NumericUpDown Value={Binding Cyan, Mode=TwoWay}
            ui.label(""); // coluna vazia
            ui.label("Magenta:" /* ColorChooserDialog_label3_Text */);
            // TODO NumericUpDown Value={Binding Magenta, Mode=TwoWay}
            ui.end_row();
            ui.label("Yellow:" /* ColorChooserDialog_label6_Text */);
            // TODO NumericUpDown Value={Binding Yellow, Mode=TwoWay}
            ui.label(""); // coluna vazia
            ui.label("Black:" /* ColorChooserDialog_label5_Text */);
            // TODO NumericUpDown Value={Binding Black, Mode=TwoWay}
            ui.end_row();
        });
        ui.group(|ui| { ui.strong("Preview" /* ColorChooserDialog_groupBoxPreview_Text */);
            egui::Frame::group(ui.style()).show(ui, |ui| {
            });
        });
    });
    // Dock=Bottom
    // UniformGrid: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    });
    resultado
}
