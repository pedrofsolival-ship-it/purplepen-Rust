//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/EnterSymbolTextDialog.axaml
//! ViewModel Rust: EnterSymbolTextDialogViewModel
//! Ligacoes sem correspondencia (2):
//!   - L202 DataGridTextColumn Binding=Gender -> gender (nao encontrado)
//!   - L208 DataGridTextColumn Binding=NounCase -> noun_case (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L105)
//!   - CancelButton_Click (L111)
//! Elementos sem equivalente automatico: DataGridTemplateColumn

use pp_app_core::dialogs::EnterSymbolTextDialogViewModel;

/// Chave do titulo no `UIText.resx`: EnterSymbolText_Text.
pub const TITULO: &str = "Customized Symbol Text";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 490.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 410.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

#[derive(Default)]
pub struct EstadoLocal {
    pub sel_1: Option<usize>,
}

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut EnterSymbolTextDialogViewModel, loc: &mut EstadoLocal) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // StackPanel: espacamento 8
    ui.vertical(|ui| {
        ui.label("Enter the customized text for the symbol in the \"Text\" column." /* EnterSymbolText_labelDescription_Text */);
        // StackPanel: espacamento 16
        ui.horizontal(|ui| {
            if vm.allow_plural_forms {
                { let mut v = vm.show_plural_forms(); if crate::controlos::caixa_marcar(ui, &mut v, "Show plural forms" /* EnterSymbolText_checkBoxPlural_Text */).changed() { vm.set_show_plural_forms(v); } }
            }
            if vm.allow_gender_forms {
                { let mut v = vm.show_gender_forms(); if crate::controlos::caixa_marcar(ui, &mut v, "Show gender forms" /* EnterSymbolText_checkBoxGender_Text */).changed() { vm.set_show_gender_forms(v); } }
            }
            if vm.allow_case_forms {
                { let mut v = vm.show_case_forms(); if crate::controlos::caixa_marcar(ui, &mut v, "Show case forms" /* EnterSymbolText_checkBoxCases_Text */).changed() { vm.set_show_case_forms(v); } }
            }
        });
    });
    // DataGrid: colunas e linhas; selecao em loc.sel_1
    let linhas: Vec<Vec<String>> = vm.rows.iter().map(|fila| vec![String::new() /* TODO ? */, String::new() /* TODO Gender */, String::new() /* TODO NounCase */, String::new() /* TODO ? */]).collect();
    crate::controlos::grelha(ui, "grade_1", &[("Number" /* EnterSymbolText_numberColumn_HeaderText */, 100.0), ("Gender" /* EnterSymbolText_genderColumn_HeaderText */, 100.0), ("Case" /* EnterSymbolText_caseColumn_HeaderText */, 100.0), ("Text" /* EnterSymbolText_textColumn_HeaderText */, 100.0)], &linhas, &mut loc.sel_1);
    // Dock=Bottom
    // UniformGrid: espacamento 8
    ui.horizontal(|ui| {
        if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
    });
    // Dock=Bottom
    // Grid colunas=[Auto,12,Auto] linhas=[Auto,Auto]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        if vm.show_gender_list {
            ui.label("Gender:" /* EnterSymbolText_labelGenderChooser_Text */);
        }
        ui.label(""); // coluna vazia
        if vm.show_gender_list {
            egui::ComboBox::from_id_salt("comboBoxGenderChooser").width(150.0).selected_text((vm.selected_gender).to_string()).show_ui(ui, |ui| {
                for item in vm.gender_choices { ui.selectable_value(&mut vm.selected_gender, item, format!("{}", item)); }
            });
        }
        ui.end_row();
        if vm.show_case_list {
            ui.label("Case of modified symbol:" /* EnterSymbolText_labelCaseChooser_Text */);
        }
        ui.label(""); // coluna vazia
        if vm.show_case_list {
            egui::ComboBox::from_id_salt("comboBoxCaseChooser").width(150.0).selected_text((vm.selected_case_choice).to_string()).show_ui(ui, |ui| {
                for item in vm.case_choices { ui.selectable_value(&mut vm.selected_case_choice, item, format!("{}", item)); }
            });
        }
        ui.end_row();
    });
    resultado
}
