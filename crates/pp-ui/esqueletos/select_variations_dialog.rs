//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/SelectVariationsDialog.axaml
//! ViewModel Rust: SelectVariationsDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L52)
//!   - CancelButton_Click (L58)

use pp_app_core::dialogs::SelectVariationsDialogViewModel;

/// Chave do titulo no `UIText.resx`: SelectVariations_Text.
pub const TITULO: &str = "Choose Variations";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 340.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 460.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut SelectVariationsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[Auto,8,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.label("Variations:" /* SelectVariations_label1_Text */);
        ui.label(""); // coluna vazia
        egui::ComboBox::from_id_salt("comboBoxVariations").width(120.0).selected_text((vm.selected_mode_index).to_string()).show_ui(ui, |ui| {
            // 3 ComboBoxItem inline
            if ui.selectable_label(false, "Each Variation Separately" /* SelectVariations_comboBoxVariations_Items */).clicked() { vm.selected_mode_index = 0; }
            if ui.selectable_label(false, "Each Relay Leg Separately" /* SelectVariations_comboBoxVariations_Items1 */).clicked() { vm.selected_mode_index = 1; }
            if ui.selectable_label(false, "All Variations Combined" /* SelectVariations_comboBoxVariations_Items2 */).clicked() { vm.selected_mode_index = 2; }
        });
        ui.end_row();
    });
    // Dock=Top
    // Grid colunas=[] linhas=[]
    egui::Grid::new("grelha_3").show(ui, |ui| {
        if vm.show_separate_variations_label() {
            ui.label("One map for each possible variation through the course." /* SelectVariations_labelSeparateVariations_Text */);
        }
        if vm.show_by_leg_label() {
            ui.label("One map for each leg on the relay teams that you choose." /* SelectVariations_labelByLeg_Text */);
        }
        if vm.show_by_leg_not_available_label() {
            ui.label("You must first define relay teams by selecting Relay Team Variations... from the Course menu." /* SelectVariations_labelByLegNotAvailable_Text */);
        }
        if vm.show_all_variations_label() {
            ui.label("Display all the forks together on a single map." /* SelectVariations_labelAllVariations_Text */);
        }
        ui.end_row();
    });
    // Grid colunas=[] linhas=[]
    egui::Grid::new("grelha_4").show(ui, |ui| {
        if vm.show_variation_panel() {
            // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
            // Dock=Top
            crate::controlos::caixa_marcar(ui, &mut vm.use_individual_variations, "Select Individual Variations" /* SelectVariations_checkBoxSelectIndividualVariations_Text */);
            if vm.show_individual_variation_list() {
                for (k, fila) in vm.available_variations.iter().enumerate() {
                    if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &(fila.code_string).to_string(), 0.0).clicked() { /* TODO SelectedIndex */ }
                }
            }
        }
        if vm.show_team_panel() {
            // StackPanel: espacamento 8
            ui.vertical(|ui| {
                ui.label((vm.number_of_teams()).to_string() /* StringFormat SelectVariations_labelNumberOfTeams_Text: "This course has {0} relay teams assigned. Use Relay Team Variations... from the Course menu to change the number of teams." */);
                ui.label("Select which teams to print/export:" /* SelectVariations_label2_Text */);
                // StackPanel: espacamento 8
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut vm.first_team));
                    ui.label("to" /* SelectVariations_label3_Text */);
                    ui.add(egui::DragValue::new(&mut vm.last_team));
                });
            });
        }
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_5").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=ChooseVariations.htm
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
