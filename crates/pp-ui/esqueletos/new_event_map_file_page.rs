//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Wizard/NewEventMapFilePage.axaml
//! ViewModel Rust: NewEventWizardViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::dialogs::NewEventWizardViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut NewEventWizardViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // StackPanel: espacamento 12
    ui.vertical(|ui| {
        ui.label("In order to design your courses, you must select the map file you will be using. Typically this is an OCAD or OpenOrienteering Mapper file (although PDFs and image files like JPEGs can be used instead). Click the \"Choose...\" button to select a map file." /* NewEventMapFile_newEventMapFileLabel_Text */);
        if crate::controlos::botao(ui, "_Choose map file..." /* NewEventMapFile_chooseMapFileButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.choose_map_file(/* TODO args */); }
        if vm.show_map_info() {
            // StackPanel: espacamento 10
            ui.vertical(|ui| {
                ui.group(|ui| { ui.strong("Selected Map File" /* NewEventMapFile_mapFileDisplay_Text */);
                    crate::controlos::campo_texto(ui, "caixa_1", &mut vm.map_file_name, 200.0, "");
                });
                // Grid colunas=[Auto,*] linhas=[]
                egui::Grid::new("grelha_2").show(ui, |ui| {
                    // <Viewbox>
                    // <Canvas>
                    // <Path> grafico/ornamento (ver .axaml L45)
                    ui.label("The map file was successfully loaded. If you send your Purple Pen file to someone else, they must have the map file also." /* NewEventMapFile_infoMessage_Text */);
                    ui.end_row();
                });
            });
        }
        if vm.has_map_error() {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                // Grid colunas=[Auto,*] linhas=[]
                egui::Grid::new("grelha_3").show(ui, |ui| {
                    // <Viewbox>
                    // <Canvas>
                    // <Path> grafico/ornamento (ver .axaml L67)
                    ui.label((vm.map_error_message).to_string());
                    ui.end_row();
                });
            });
        }
    });
    resultado
}
