//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/AboutDialog.axaml
//! ViewModel Rust: AboutDialogViewModel
//! Ligacoes sem correspondencia (2):
//!   - L91 Binding Path=PrettyVersion -> pretty_version (nao encontrado)
//!   - L98 TextBlock Text=BitnessText -> bitness_text (nao encontrado)
//! Handlers de code-behind (3):
//!   - LicenseButton_Click (L57)
//!   - CreditsButton_Click (L65)
//!   - OkButton_Click (L73)
//! Elementos sem equivalente automatico: avutil:SkiaDrawingView

use pp_app_core::dialogs::AboutDialogViewModel;

/// Chave do titulo no `UIText.resx`: AboutForm_Text.
pub const TITULO: &str = "About Purple Pen";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 447.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 439.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = false;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut AboutDialogViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // TODO controlo <avutil:SkiaDrawingView> (L43): ver esqueleto proprio ou controlo egui equivalente
    // StackPanel: espacamento 4
    ui.vertical(|ui| {
        ui.label((String::new() /* TODO C#: PrettyVersion */).to_string() /* StringFormat MiscText_VersionLabel: "Version {0}" */);
        ui.label((String::new() /* TODO C#: BitnessText */).to_string());
        ui.label("Copyright © by Peter Golde" /* AboutForm_copyrightLabel_Text */);
        ui.label("Purple Pen is free software and may be copied and shared." /* AboutForm_freeLabel_Text */);
        ui.label("THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED." /* AboutForm_disclaimerLabel_Text */);
    });
    // Dock=Bottom
    // Grid colunas=[Auto,Auto,Auto,*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        crate::controlos::botao_ajuda(ui); // HelpTopic=HelpAbout.htm
        if crate::controlos::botao(ui, "View Full License" /* AboutForm_licenseButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=LicenseButton_Click */ }
        if crate::controlos::botao(ui, "Credits" /* AboutForm_creditsButton_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=CreditsButton_Click */ }
        ui.label(""); // coluna vazia
        if crate::controlos::botao(ui, "OK" /* AboutForm_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
    });
    resultado
}
