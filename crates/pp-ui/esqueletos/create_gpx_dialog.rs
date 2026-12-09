//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/CreateGpxDialog.axaml
//! ViewModel Rust: CreateGpxDialogViewModel
//! Ligacoes sem correspondencia (1):
//!   - L83 CourseSelector EventDB=EventDB -> event_db (nao encontrado)
//! Handlers de code-behind (2):
//!   - OkButton_Click (L55)
//!   - CancelButton_Click (L61)
//! Elementos sem equivalente automatico: views:CourseSelector

use pp_app_core::dialogs::CreateGpxDialogViewModel;

/// Chave do titulo no `UIText.resx`: CreateGpx_Text.
pub const TITULO: &str = "Create GPX File";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 530.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 340.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CreateGpxDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    ui.label("A GPX File contains GPS coordinates for controls, and can be loaded onto a GPS or smartphone to verify the correct location of controls." /* CreateGpx_headerLabel_Text */);
    // Grid colunas=[*,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        ui.group(|ui| { ui.strong("Courses" /* CreateGpx_coursesGroupBox_Text */);
            // TODO controlo <views:CourseSelector> (L83): ver esqueleto proprio ou controlo egui equivalente
        });
        ui.label(""); // coluna vazia
        ui.group(|ui| { ui.strong("Waypoints" /* CreateGpx_waypointGroupBox_Text */);
            // Grid colunas=[Auto,8,*] linhas=[Auto]
            egui::Grid::new("grelha_2").show(ui, |ui| {
                ui.label("Name prefix:" /* CreateGpx_namePrefixLabel_Text */);
                ui.label(""); // coluna vazia
                crate::controlos::campo_texto(ui, "namePrefixTextBox", &mut vm.code_prefix, 200.0, "");
                ui.end_row();
            });
        });
        ui.end_row();
    });
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_4").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=GpsCreateGpxFile.htm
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
