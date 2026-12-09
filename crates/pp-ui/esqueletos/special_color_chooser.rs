//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/SpecialColorChooser.axaml
//! Sem ViewModel (controlo sem x:DataType)
//! Ligacoes sem correspondencia (3):
//!   - L30 Border Background=SwatchBrush -> swatch_brush (nao encontrado)
//!   - L30 Border IsVisible=HasSwatch -> has_swatch (nao encontrado)
//!   - L35 TextBlock Text=Name -> name (nao encontrado)
//! Handlers de code-behind (1):
//!   - ChangeColor_Click (L42)


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, _vm: &mut ()) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    // Grid colunas=[*,Auto] linhas=[]
    egui::Grid::new("grelha_1").show(ui, |ui| {
        egui::ComboBox::from_id_salt("comboBoxColor").width(120.0).selected_text(String::new() /* TODO selecao */).show_ui(ui, |ui| {
            // 0 ComboBoxItem inline
        });
        if crate::controlos::botao(ui, " Change Color..." /* LinePropertiesDialog_buttonChangeColor_Text */, crate::controlos::EstiloBotao::Normal).clicked() { /* TODO code-behind: Click=ChangeColor_Click */ }
        ui.end_row();
    });
    resultado
}
