//! `TerrainViewDialogViewModel` ("Terrain View"): the terrain model of the map in two tabs, the shaded relief seen
//! from above ([`terrain_view_2d`](super::terrain_view_2d)) and the surface in perspective
//! ([`terrain_view_3d`](super::terrain_view_3d)). Not in the C# code, which shows the model in an HTML page.

use super::terrain_view_2d::Vista2D;
use super::terrain_view_3d::Vista3D;
use super::{Estado, cabecalho};
use crate::dialogos::ServicoDialogos;
use egui::{Align, Key, Layout, Ui, Vec2};
use pp_app_core::dialogs::{TerrainViewDialogViewModel, TerrainViewTab};
use pp_ui::controlos::{EstiloBotao, botao};
use std::sync::Arc;

/// The options shared by the two tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opcoes {
    /// Draw the contour lines of the model (2D only).
    pub curvas: bool,
    /// Draw the legs of the courses.
    pub percursos: bool,
    /// The course drawn (an index into `TerrainViewDialogViewModel::courses`); `None` draws all of them.
    pub percurso: Option<usize>,
}

impl Opcoes {
    /// The courses to draw, by index, as the options choose them.
    pub fn percursos_visiveis(&self, total: usize) -> std::ops::Range<usize> {
        match self.percurso {
            _ if !self.percursos => 0..0,
            Some(k) if k < total => k..k + 1,
            _ => 0..total,
        }
    }
}

impl Default for Opcoes {
    fn default() -> Opcoes {
        Opcoes { curvas: true, percursos: true, percurso: None }
    }
}

/// The state of the viewer kept between frames.
#[derive(Default)]
struct EstadoVista {
    /// The tab shown; `None` until the first frame takes the one of the view model.
    separador: Option<TerrainViewTab>,
    opcoes: Opcoes,
    vista_2d: Vista2D,
    vista_3d: Vista3D,
}

/// The size of the area of the views: most of the window, leaving room for the title, the tabs and the footer of the
/// dialog (about 220 points), at least 400 x 260 points.
fn tamanho_area(ui: &Ui) -> Vec2 {
    let ecra = ui.ctx().content_rect().size();
    Vec2::new((ecra.x - 80.0).clamp(400.0, 1600.0), (ecra.y - 220.0).clamp(260.0, 1000.0))
}

/// The view; `Some(true)` when the dialog closes.
pub fn desenhar(
    ui: &mut Ui,
    vm: &mut TerrainViewDialogViewModel,
    est: &mut Estado,
    _srv: &Arc<ServicoDialogos>,
) -> Option<bool> {
    let area = tamanho_area(ui);
    cabecalho(ui, crate::t("TerrainView_Text", "Terrain View"), area.x);
    let estado = est.local::<EstadoVista>();
    let separador = *estado.separador.get_or_insert(vm.tab);

    ui.horizontal(|ui| {
        for (valor, texto) in [
            (TerrainViewTab::Relief2D, crate::t("TerrainView_Tab2D", "2D relief")),
            (TerrainViewTab::Perspective3D, crate::t("TerrainView_Tab3D", "3D view")),
        ] {
            if ui.selectable_label(separador == valor, texto).clicked() {
                estado.separador = Some(valor);
            }
        }
        ui.separator();
        if separador == TerrainViewTab::Relief2D {
            ui.checkbox(&mut estado.opcoes.curvas, crate::t("TerrainView_ShowContours", "Contours"));
        }
        ui.checkbox(&mut estado.opcoes.percursos, crate::t("TerrainView_ShowCourses", "Courses"));
        if estado.opcoes.percursos && !vm.courses.is_empty() {
            let todos = crate::t("TerrainView_AllCourses", "All courses");
            let atual = estado.opcoes.percurso.and_then(|k| vm.courses.get(k)).map_or(todos, |c| c.name.as_str());
            egui::ComboBox::from_id_salt("terrenoPercurso").width(180.0).selected_text(atual).show_ui(ui, |ui| {
                ui.selectable_value(&mut estado.opcoes.percurso, None, todos);
                for (k, curso) in vm.courses.iter().enumerate() {
                    ui.selectable_value(&mut estado.opcoes.percurso, Some(k), &curso.name);
                }
            });
        }
    });
    ui.add_space(4.0);

    let opcoes = estado.opcoes;
    let (_, rect) = ui.allocate_space(area);
    let mut filho = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    filho.set_clip_rect(rect.intersect(ui.clip_rect()));
    if vm.model.as_ref().and_then(|m| m.model.surface()).is_none() {
        filho.centered_and_justified(|ui| {
            ui.label(crate::t(
                "TerrainView_NoSurface",
                "The terrain model has no surface: no contour could be given a level.",
            ));
        });
    } else {
        match estado.separador.unwrap_or(separador) {
            TerrainViewTab::Relief2D => estado.vista_2d.desenhar(&mut filho, vm, &opcoes),
            TerrainViewTab::Perspective3D => estado.vista_3d.desenhar(&mut filho, vm, &opcoes),
        }
    }

    let mut fim = None;
    ui.add_space(8.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if botao(ui, crate::t("TerrainView_Close", "Close"), EstiloBotao::Primario).clicked() {
            fim = Some(true);
        }
    });
    if fim.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) {
        fim = Some(true);
    }
    fim
}
