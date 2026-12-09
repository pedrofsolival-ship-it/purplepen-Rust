//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/InitialScreenWindow.axaml
//! ViewModel Rust: InitialScreenViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (1):
//!   - DonationLink_Click (L57)
//! Elementos sem equivalente automatico: avutil:SkiaDrawingView

use pp_app_core::dialogs::InitialScreenViewModel;

/// Chave do titulo no `UIText.resx`: InitialScreen_Text.
pub const TITULO: &str = "Welcome to Purple Pen";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 335.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 445.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut InitialScreenViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // TODO controlo <avutil:SkiaDrawingView> (L39): ver esqueleto proprio ou controlo egui equivalente
    // Dock=Top
    egui::Frame::group(ui.style()).show(ui, |ui| {
    });
    // Grid colunas=[] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // StackPanel: espacamento 6
        ui.vertical(|ui| {
            if crate::controlos::botao_opcao(ui, vm.create_new_selected, "Create a new event..." /* InitialScreen_createNewRadioButton_Text */).clicked() { vm.create_new_selected = true; }
            if crate::controlos::botao_opcao(ui, vm.open_existing_selected, "Open an existing event..." /* InitialScreen_openExistingRadioButton_Text */).clicked() { vm.open_existing_selected = true; }
            ui.add_enabled_ui(vm.is_last_event_available, |ui| {
                if crate::controlos::botao_opcao(ui, vm.open_last_selected, "Open last viewed event" /* InitialScreen_openLastRadioButton_Text */).clicked() { vm.open_last_selected = true; }
            });
            ui.add_enabled_ui(vm.is_sample_event_available, |ui| {
                if crate::controlos::botao_opcao(ui, vm.open_sample_selected, "Open a sample event" /* InitialScreen_openSampleRadioButton_Text */).clicked() { vm.open_sample_selected = true; }
            });
        });
        if crate::controlos::botao(ui, "OK" /* InitialScreen_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
    });
    // Dock=Bottom
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // StackPanel: espacamento 8
        ui.vertical(|ui| {
            ui.label("Purple Pen is free software and may be copied and shared. Development of Purple Pen is supported only by your donations." /* InitialScreen_label1_Text */);
            if crate::controlos::botao(ui, "Make a donation" /* InitialScreen_donationLink_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=DonationLink_Click */ }
        });
    });
    resultado
}
