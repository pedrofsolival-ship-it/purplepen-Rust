//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/PaperSizeControl.axaml
//! Sem ViewModel (controlo sem x:DataType)
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    ui.vertical(|ui| {
        // Grid colunas=[Auto,Auto,Auto,Auto,Auto,Auto] linhas=[Auto,Auto,Auto]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("Size:" /* PaperSizeControl_labelPaper_Text */);
            // ColumnSpan=5
            egui::ComboBox::from_id_salt("comboBoxPaperSize").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
                // 0 ComboBoxItem inline
            });
            ui.end_row();
            ui.label("Width:" /* PaperSizeControl_labelWidth_Text */);
            // TODO NumericUpDown Value=?
            ui.label("" /* TODO texto */);
            ui.label("Height:" /* PaperSizeControl_labelHeight_Text */);
            // TODO NumericUpDown Value=?
            ui.label("" /* TODO texto */);
            ui.end_row();
            // ColumnSpan=4
            ui.label("Margin (all sides):" /* PaperSizeControl_labelMargin_Text */);
            ui.label(""); // coluna vazia
            ui.label(""); // coluna vazia
            ui.label(""); // coluna vazia
            // TODO NumericUpDown Value=?
            ui.label("" /* TODO texto */);
            ui.end_row();
        });
        ui.group(|ui| { ui.strong("Margins" /* PaperSizeControl_groupBoxMargins_Text */);
            // Grid colunas=[Auto,Auto,Auto,Auto,Auto,Auto] linhas=[Auto,Auto]
            egui::Grid::new("grelha_3").show(ui, |ui| {
                ui.label("Top:" /* PaperSizeControl_labelTop_Text */);
                // TODO NumericUpDown Value=?
                ui.label("" /* TODO texto */);
                ui.label("Bottom:" /* PaperSizeControl_labelBottom_Text */);
                // TODO NumericUpDown Value=?
                ui.label("" /* TODO texto */);
                ui.end_row();
                ui.label("Left:" /* PaperSizeControl_labelLeft_Text */);
                // TODO NumericUpDown Value=?
                ui.label("" /* TODO texto */);
                ui.label("Right:" /* PaperSizeControl_labelRight_Text */);
                // TODO NumericUpDown Value=?
                ui.label("" /* TODO texto */);
                ui.end_row();
            });
        });
        // StackPanel: espacamento 10
        ui.horizontal(|ui| {
            crate::controlos::botao_opcao(ui, false, "Portrait" /* PaperSizeControl_checkBoxPortrait_Text */); // TODO IsChecked
            crate::controlos::botao_opcao(ui, false, "Landscape" /* PaperSizeControl_checkBoxLandscape_Text */); // TODO IsChecked
        });
    });
    resultado
}
