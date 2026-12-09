//! Esqueleto egui gerado por `rust/tools/esqueleto-egui/gerar.sh` (lote 5.5-0). A pasta `esqueletos` nao e compilada: para usar, copiar para `src` e completar a logica.
//! Origem: PurplePen-LEVE/src/AvPurplePen/Views/CoursePartBanner.axaml
//! ViewModel Rust: CoursePartBannerViewModel
//! Ligacoes sem correspondencia (0):
//! Handlers de code-behind (0):

use pp_app_core::course_part_banner::CoursePartBannerViewModel;


/// Resultado: `Some(true)` = OK, `Some(false)` = Cancelar, `None` = continua aberto.
pub fn desenhar(ui: &mut egui::Ui, vm: &mut CoursePartBannerViewModel) -> Option<bool> {
    let mut resultado: Option<bool> = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        // Grid colunas=[Auto,Auto,Auto,Auto,Auto] linhas=[]
        egui::Grid::new("grelha_1").show(ui, |ui| {
            if vm.enable_variations {
                ui.label("Course Variation: " /* CoursePartBanner_variationsLabel_Text */);
            }
            if vm.enable_variations {
                egui::ComboBox::from_id_salt("variationsComboBox").width(120.0).selected_text((vm.current_variation).to_string()).show_ui(ui, |ui| {
                    for item in vm.available_variations { ui.selectable_value(&mut vm.current_variation, item, format!("{}", item)); }
                });
            }
            if vm.enable_parts {
                ui.label("Course Part: " /* CoursePartBanner_coursePartLabel_Text */);
            }
            if vm.enable_parts {
                egui::ComboBox::from_id_salt("partComboBox").width(120.0).selected_text((vm.selected_part_index).to_string()).show_ui(ui, |ui| {
                    for (k, item) in vm.available_parts.iter().enumerate() {
                        if ui.selectable_label(false, format!("{}", item)).clicked() { let _ = k; vm.selected_part_index = item.clone(); }
                    }
                });
            }
            if vm.enable_properties {
                if crate::controlos::botao(ui, "Properties..." /* CoursePartBanner_buttonProperties_Text */, crate::controlos::EstiloBotao::Normal).clicked() { vm.properties_button_clicked(/* TODO args */); }
            }
            ui.end_row();
        });
    });
    resultado
}
