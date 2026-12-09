//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventWizard.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):
//! Elementos sem equivalente automatico: wiz:NewEventBitmapScalePage, wiz:NewEventDirectoryPage, wiz:NewEventFinalPage, wiz:NewEventMapFilePage, wiz:NewEventNumberingPage, wiz:NewEventPaperSizePage, wiz:NewEventPrintScalePage, wiz:NewEventStandardsPage, wiz:NewEventTitlePage

use pp_app_core::dialogs::NewEventWizardViewModel;

/// Chave do titulo no `UIText.resx`: NewEventWizard_Text.
pub const TITULO: &str = "Create New Event";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 560.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 380.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // <Panel>
        if vm.is_title_page() {
            ui.label("Event Title" /* NewEventTitle_labelTitle_Text */);
        }
        if vm.is_map_file_page() {
            ui.label("Map File" /* NewEventMapFile_labelTitle_Text */);
        }
        if vm.is_bitmap_scale_page() {
            ui.label("Bitmap Resolution" /* NewEventBitmapScale_labelTitle_Text */);
        }
        if vm.is_print_scale_page() {
            ui.label("Print Scale" /* NewEventPrintScale_labelTitle_Text */);
        }
        if vm.is_paper_size_page() {
            ui.label("Paper Size" /* NewEventPaperSize_labelTitle_Text */);
        }
        if vm.is_directory_page() {
            ui.label("Event File Location" /* NewEventDirectory_labelTitle_Text */);
        }
        if vm.is_standards_page() {
            ui.label("IOF Standards" /* NewEventStandards_labelTitle_Text */);
        }
        if vm.is_numbering_page() {
            ui.label("Control Numbering" /* NewEventNumbering_labelTitle_Text */);
        }
        if vm.is_final_page() {
            ui.label("Create Event" /* NewEventFinal_labelTitle_Text */);
        }
    });
    // <Panel>
    if vm.is_title_page() {
        // TODO controlo <wiz:NewEventTitlePage> (L120): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_map_file_page() {
        // TODO controlo <wiz:NewEventMapFilePage> (L121): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_bitmap_scale_page() {
        // TODO controlo <wiz:NewEventBitmapScalePage> (L122): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_print_scale_page() {
        // TODO controlo <wiz:NewEventPrintScalePage> (L123): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_paper_size_page() {
        // TODO controlo <wiz:NewEventPaperSizePage> (L124): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_directory_page() {
        // TODO controlo <wiz:NewEventDirectoryPage> (L125): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_standards_page() {
        // TODO controlo <wiz:NewEventStandardsPage> (L126): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_numbering_page() {
        // TODO controlo <wiz:NewEventNumberingPage> (L127): ver esqueleto proprio ou controlo egui equivalente
    }
    if vm.is_final_page() {
        // TODO controlo <wiz:NewEventFinalPage> (L128): ver esqueleto proprio ou controlo egui equivalente
    }
    // Dock=Bottom
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // Grid colunas=[Auto,*,Auto] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            crate::controlos::botao_ajuda(ui); // HelpTopic=CreatingNewEvent.htm
            ui.label(""); // coluna vazia
            // StackPanel: espacamento 8
            ui.horizontal(|ui| {
                ui.add_enabled_ui(vm.can_go_back(), |ui| {
                    if crate::controlos::botao(ui, "< _Back" /* NewEventWizard_backButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.back(); }
                });
                if !vm.is_last_page() {
                    ui.add_enabled_ui(vm.can_proceed(), |ui| {
                        if crate::controlos::botao(ui, "_Next >" /* NewEventWizard_nextButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
                    });
                }
                if vm.is_last_page() {
                    ui.add_enabled_ui(vm.can_proceed(), |ui| {
                        if crate::controlos::botao(ui, "_Finish" /* NewEventWizard_finishButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
                    });
                }
                if crate::controlos::botao(ui, "Cancel" /* NewEventWizard_cancelButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { resultado = Some(false); /* Cancelar */ }
            });
            ui.end_row();
        });
    });
    resultado
}
