//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/PrintPreviewDialog.axaml
//! ViewModel Rust: PrintPreviewDialogViewModel
//! Ligacoes sem correspondencia (2):
//!   - L177 TextBlock Text=PageNumber -> page_number (nao encontrado)
//!   - L195 PrintPageViewer ColorConverter=ColorConverter -> color_converter (nao encontrado)
//! Handlers de code-behind (2):
//!   - FitPageButton_Click (L123)
//!   - CloseButton_Click (L143)
//! Elementos sem equivalente automatico: controls:RecordedPageThumbnail, views:PrintPageViewer

use pp_app_core::dialogs::PrintPreviewDialogViewModel;

/// Chave do titulo no `UIText.resx`: PrintPreviewDialog_Text.
pub const TITULO: &str = "Print Preview";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 900.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 700.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut PrintPreviewDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // StackPanel: espacamento 4
        ui.horizontal(|ui| {
            if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.first_page(); }
            if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.previous_page(); }
            ui.label(format!("{} {}", vm.current_page_number(), vm.page_count()) /* TODO MultiBinding de 2: aplicar o formato */ /* StringFormat PrintPreviewDialog_pageNumberLabel_Text: "Page {0} of {1}" */);
            if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.next_page(); }
            if crate::controlos::botao(ui, "" /* TODO texto */, crate::controlos::EstiloBotao::Normal).clicked() { vm.last_page(); }
        });
        ui.label(""); // coluna vazia
        ui.add_enabled_ui(vm.has_pages(), |ui| {
            // StackPanel: espacamento 4
            ui.horizontal(|ui| {
                if crate::controlos::botao(ui, "Fit Page" /* PrintPreviewDialog_fitPageButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=FitPageButton_Click */ }
                ui.label((String::new() /* TODO C#: #pageViewer.ZoomFactor */).to_string() /* StringFormat {} */);
                // TODO Slider Value=? Minimum=0 Maximum=100 (controlos::deslizador usa f32)
            });
        });
        ui.end_row();
    });
    // Grid colunas=[170,6,*] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            for (k, fila) in vm.pages().iter().enumerate() {
                if crate::controlos::item_lista(ui, vm.current_page_index() == k as i32 /* TODO tipo */, &(String::new() /* TODO C#: PageNumber */).to_string(), 0.0).clicked() { vm.set_current_page_index(k as i32 /* TODO tipo */); }
            }
        });
        // <GridSplitter> grafico/ornamento (ver .axaml L185)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            // <Panel>
            // TODO controlo <views:PrintPageViewer> (L195): ver esqueleto proprio ou controlo egui equivalente
            if !vm.has_pages() {
                ui.label("There are no pages to show." /* PrintPreviewDialog_noPagesLabel_Text */);
            }
        });
        ui.end_row();
    });
    // Dock=Bottom
    if crate::controlos::botao(ui, "Close" /* CloseButton */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
    resultado
}
