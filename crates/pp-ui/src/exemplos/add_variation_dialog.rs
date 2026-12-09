//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AddVariationDialog.axaml
//! ViewModel Rust: AddVariationDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (2):
//!   - OkButton_Click (L54)
//!   - CancelButton_Click (L60)

use pp_app_core::dialogs::AddVariationDialogViewModel;

/// Chave do titulo no `UIText.resx`: AddForkDialog_Text.
pub const TITULO: &str = "Add Variation";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 420.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut AddVariationDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // StackPanel: espacamento 30
    ui.vertical(|ui| {
        // Grid colunas=[*,Auto,40] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            ui.label("What type of variation would you like to add?" /* AddForkDialog_labelWhichType_Text */);
            // StackPanel: espacamento 4
            ui.vertical(|ui| {
                if crate::controlos::botao_opcao(ui, !vm.is_loop, "Fork" /* AddForkDialog_radioButtonFork_Text */).clicked() { vm.is_loop = false; }
                if crate::controlos::botao_opcao(ui, vm.is_loop, "Loop" /* AddForkDialog_radioButtonLoop_Text */).clicked() { vm.is_loop = true; }
            });
            ui.end_row();
        });
        // Grid colunas=[*,Auto,40] linhas=[]
        egui::Grid::new("grelha_2").show(ui, |ui| {
            // <Panel>
            if !vm.is_loop {
                ui.label("Number of branches:" /* AddForkDialog_labelNumberBranches_Text */);
            }
            if vm.is_loop {
                ui.label("Number of loops:" /* AddForkDialog_labelNumberLoops_Text */);
            }
            egui::ComboBox::from_id_salt("comboBoxNumberBranches").width(79.0).selected_text((vm.number_of_branches).to_string()).show_ui(ui, |ui| {
                for item in AddVariationDialogViewModel::branch_counts() { ui.selectable_value(&mut vm.number_of_branches, item, format!("{}", item)); }
            });
            ui.end_row();
        });
        // <Panel>
        if !vm.is_loop {
            ui.label((vm.relay_participants()).to_string() /* StringFormat MiscText_ForkSummary: "Suitable for use in relays with {0} participants per team." */);
        }
        if vm.is_loop {
            ui.label(format!("{} {}", vm.loop_visits(), vm.loop_paths()) /* TODO MultiBinding de 2: aplicar o formato */ /* StringFormat MiscText_LoopSummary: "The central control in the loop will be visited {0} times. There are {1} possible paths through the loops." */);
        }
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_4").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=ItemAddVariation.htm
        ui.label(""); // coluna vazia
        // UniformGrid: espacamento 8
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "OK" /* OKButton */, crate::controlos::EstiloBotao::Primario).clicked() {
                resultado = Some(true); /* OK */
            }
            if crate::controlos::botao(ui, "Cancel" /* CancelButton */, crate::controlos::EstiloBotao::Normal).clicked()
            {
                resultado = Some(false); /* Cancelar */
            }
        });
        ui.end_row();
    });
    resultado
}
