//! `ColorChooserDialog`: the four CMYK percentages of a color, with a preview of the color.

use super::{Estado, cabecalho, rodape};
use crate::dialogos::ServicoDialogos;
use egui::{DragValue, Sense, Stroke, StrokeKind, Ui, vec2};
use pp_app_core::dialogs::ColorChooserDialogViewModel;
use pp_ui::controlos::anotar;
use std::sync::Arc;

fn numero(ui: &mut Ui, sal: &str, valor: &mut f64) {
    let r = ui.add(DragValue::new(valor).range(0.0..=100.0).speed(0.25).fixed_decimals(1).min_decimals(1));
    anotar(ui, &format!("campo:{sal}"), r.rect);
}

/// The view; `Some(ok)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut ColorChooserDialogViewModel,
    _est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    cabecalho(ui, crate::t("ColorChooserDialog_Text", "Choose Color"), 370.0);
    egui::Grid::new("grelhaCmyk").num_columns(5).spacing([8.0, 8.0]).show(ui, |ui| {
        ui.label(crate::t("ColorChooserDialog_label1_Text", "Cyan:"));
        numero(ui, "upDownCyan", &mut vm.cyan);
        ui.label("      ");
        ui.label(crate::t("ColorChooserDialog_label3_Text", "Magenta:"));
        numero(ui, "upDownMagenta", &mut vm.magenta);
        ui.end_row();
        ui.label(crate::t("ColorChooserDialog_label6_Text", "Yellow:"));
        numero(ui, "upDownYellow", &mut vm.yellow);
        ui.label("      ");
        ui.label(crate::t("ColorChooserDialog_label5_Text", "Black:"));
        numero(ui, "upDownBlack", &mut vm.black);
        ui.end_row();
    });
    ui.add_space(8.0);
    super::grupo(ui, crate::t("ColorChooserDialog_groupBoxPreview_Text", "Preview"), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(330.0, 50.0), Sense::hover());
        ui.painter().rect_filled(rect, 3.0, pp_ui::cor::rgb_de(vm.color()));
        let linha = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
        ui.painter().rect_stroke(rect, 3.0, linha, StrokeKind::Inside);
    });
    rodape(ui, "", crate::t("AboutForm_okButton_Text", "OK"), true)
}

/// Opens the color chooser from a helper thread, seeded with `inicio` (`ShowCustomColorDialog`); the answer comes back
/// with [`resultado`].
pub fn abrir(est: &mut Estado, srv: &Arc<ServicoDialogos>, inicio: pp_core::color::CmykColor) {
    use pp_core::services::DialogService;
    let mut vm = ColorChooserDialogViewModel::default();
    vm.set_color(inicio);
    super::lancar(est, srv, &vm, |copia, servico| servico.show_dialog(copia));
}

/// The color chosen with OK in the dialog opened by [`abrir`], when the helper thread has finished.
pub fn resultado(ui: &Ui, est: &mut Estado) -> Option<pp_core::special_color::SpecialColor> {
    let (vm, ok) = super::receber::<ColorChooserDialogViewModel, bool>(ui, est)?;
    ok.then(|| pp_core::special_color::SpecialColor::new_custom(vm.color()))
}
