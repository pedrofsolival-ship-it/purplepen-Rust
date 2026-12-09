//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/MissingFontsDialog.axaml
//! ViewModel Rust: MissingFontsDialogViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (1):
//!   - OkButton_Click (L52)

use pp_app_core::dialogs::MissingFontsDialogViewModel;

/// Chave do titulo no `UIText.resx`: MissingFonts_Text.
pub const TITULO: &str = "Missing Fonts";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 480.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 360.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut MissingFontsDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[Auto,12,*] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        // <Path> grafico/ornamento (ver .axaml L66)
        ui.label(""); // coluna vazia
        ui.label((vm.map_name).to_string() /* StringFormat MissingFonts_labelWarning_Text: "Map file \"{0}\" uses fonts that are not installed on your computer. Text using these fonts will be drawn and printed with a default font, which may cause text to appear differently than the map designer intended. \r\n\r\nTo fix this problem, find and install the fonts listed below with the Windows control panel, then start Purple Pen again.\r\n" */);
        ui.end_row();
    });
    for (k, fila) in vm.missing_font_list.iter().enumerate() {
        if crate::controlos::item_lista(ui, -1 == k as i32 /* TODO tipo */, &format!("{:?}", fila) /* TODO sem ItemTemplate */, 0.0).clicked() { /* TODO SelectedIndex */ }
    }
    // Dock=Bottom
    // Grid colunas=[Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_2").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=MissingFontsDialog.htm
        crate::controlos::caixa_marcar(ui, &mut vm.ignore_missing_fonts, "Don't warn about missing fonts for this event again" /* MissingFonts_checkBoxDontWarnAgain_Text */);
        if crate::controlos::botao(ui, "OK" /* MissingFonts_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
    });
    resultado
}
