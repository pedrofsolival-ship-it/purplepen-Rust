//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/Dialogs/LicenseDialog.axaml
//! ViewModel LicenseDialogViewModel sem correspondente Rust (ligacoes nao resolvidas)
//! Ligacoes sem correspondencia (1):
//!   - L64 TextBox Text=LicenseText -> license_text (nao encontrado)
//! Handlers de code-behind (2):
//!   - BsdLicenseLink_Click (L44)
//!   - OkButton_Click (L54)

/// Chave do titulo no `UIText.resx`: LicenseForm_Text.
pub const TITULO: &str = "Purple Pen License";
/// Medida do `.axaml`.
pub const LARGURA: f32 = 502.0;
/// Medida do `.axaml`.
pub const ALTURA: f32 = 354.0;
/// `CanResize` do `.axaml`.
pub const REDIMENSIONAVEL: bool = true;

/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // DockPanel: filhos com Dock=Bottom desenhados no fim; Dock=Left/Right: usar SidePanel ou colunas
    // Dock=Top
    // Grid colunas=[*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        if crate::controlos::botao(ui, "Purple Pen is provided under a \"BSD\" style license." /* LicenseForm_bsdLicenseLinkLabel_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=BsdLicenseLink_Click */ }
        if crate::controlos::botao(ui, "OK" /* LicenseForm_okButton_Text */, crate::controlos::EstiloBotao::Primario).clicked() { resultado = Some(true); /* OK */ }
        ui.end_row();
    });
    // AcceptsReturn: caixa de varias linhas
    { let mut t = (String::new() /* TODO C#: LicenseText */).to_string(); if crate::controlos::campo_texto(ui, "licenseTextBox", &mut t, 200.0, "").changed() { /* TODO C#: LicenseText = t */ } }
    resultado
}
