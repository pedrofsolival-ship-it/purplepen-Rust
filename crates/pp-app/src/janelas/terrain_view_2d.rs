//! The 2D tab of the terrain viewer: the shaded relief seen from above, north up, with zoom and pan, the contour
//! lines and the courses drawn over it, the height under the pointer and a legend of the colors.

use super::terrain_view::Opcoes;
use egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use pp_app_core::dialogs::TerrainViewDialogViewModel;
use pp_terrain::export::dem::DemGrid;
use pp_terrain::export::view::{GRID_SIDE_2D, grid_height_at, hypsometric_color, shaded_rgba, view_grid};
use pp_terrain::map_source::MapTerrainModel;
use pp_terrain::roles::SymbolRole;
use std::sync::Arc;

/// Limits of the zoom (1 = the whole grid fits in the area).
const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 40.0;
/// The color of the courses (the same as in the 3D tab).
const COR_PERCURSO: Color32 = Color32::from_rgb(190, 30, 170);
/// The color of the contour lines.
const COR_CURVAS: Color32 = Color32::from_rgb(150, 85, 30);
/// The color of the background.
const COR_FUNDO: Color32 = Color32::from_rgb(232, 232, 232);
/// Length of the color bar of the legend, in pixels, and the number of steps it is made of.
const BARRA_PX: f32 = 120.0;
const BARRA_PASSOS: usize = 32;

/// A contour line in ground meters.
struct Curva {
    pontos: Vec<[f64; 2]>,
    /// Bounding box: min x, min y, max x, max y.
    caixa: [f64; 4],
    /// True for index contours (drawn thicker).
    mestra: bool,
}

/// The data of one model, made once.
struct Cache {
    /// The model it was made for (compared by pointer).
    modelo: Arc<MapTerrainModel>,
    grade: DemGrid,
    textura: Option<TextureHandle>,
    curvas: Vec<Curva>,
}

impl Cache {
    /// The cache of a model, `None` when the model has no surface.
    fn nova(modelo: &Arc<MapTerrainModel>, intervalo_m: f64) -> Option<Cache> {
        let grade = view_grid(modelo, intervalo_m, GRID_SIDE_2D)?;
        let mut curvas = Vec::new();
        for linha in &modelo.model.layers().contours {
            let pontos: Vec<[f64; 2]> = linha
                .points
                .iter()
                .map(|p| {
                    let (x, y) = modelo.ground.to_ground(p[0], p[1]);
                    [x, y]
                })
                .collect();
            if pontos.len() < 2 {
                continue;
            }
            let mut caixa = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for p in &pontos {
                caixa = [caixa[0].min(p[0]), caixa[1].min(p[1]), caixa[2].max(p[0]), caixa[3].max(p[1])];
            }
            curvas.push(Curva { pontos, caixa, mestra: linha.role == SymbolRole::IndexContour });
        }
        Some(Cache { modelo: Arc::clone(modelo), grade, textura: None, curvas })
    }
}

/// The transform between the ground (meters, y north) and the screen (north up).
struct Vista {
    /// Pixels per meter.
    escala: f64,
    /// Ground point at the center of the area.
    centro: [f64; 2],
    rect: Rect,
}

impl Vista {
    /// Screen position of a ground point.
    fn para_ecra(&self, x: f64, y: f64) -> Pos2 {
        let c = self.rect.center();
        pos2(c.x + ((x - self.centro[0]) * self.escala) as f32, c.y - ((y - self.centro[1]) * self.escala) as f32)
    }

    /// Ground point under a screen position.
    fn para_terreno(&self, p: Pos2) -> [f64; 2] {
        let c = self.rect.center();
        [self.centro[0] + f64::from(p.x - c.x) / self.escala, self.centro[1] - f64::from(p.y - c.y) / self.escala]
    }
}

/// The state of the 2D tab kept between frames (the grid and its texture are made on the first frame).
#[derive(Default)]
pub struct Vista2D {
    cache: Option<Cache>,
    /// 1 shows the whole grid.
    zoom: Option<f64>,
    /// Ground point at the center of the area, `None` for the center of the grid.
    centro: Option<[f64; 2]>,
}

impl Vista2D {
    /// Draws the tab in the whole of `ui.max_rect()`.
    pub fn desenhar(&mut self, ui: &mut Ui, vm: &TerrainViewDialogViewModel, opcoes: &Opcoes) {
        let rect = ui.available_rect_before_wrap();
        let resposta = ui.allocate_rect(rect, Sense::click_and_drag());
        let pintor = ui.painter_at(rect);
        pintor.rect_filled(rect, 0.0, COR_FUNDO);
        let Some(modelo) = vm.model.as_ref() else {
            return;
        };
        if !self.cache.as_ref().is_some_and(|c| Arc::ptr_eq(&c.modelo, modelo)) {
            self.cache = Cache::nova(modelo, vm.contour_interval_m);
            self.zoom = None;
            self.centro = None;
        }
        let Some(cache) = self.cache.as_mut() else {
            pintor.text(
                rect.center(),
                Align2::CENTER_CENTER,
                crate::t("TerrainView_NoGrid", "The surface could not be sampled."),
                FontId::proportional(14.0),
                Color32::DARK_GRAY,
            );
            return;
        };
        let g = &cache.grade;
        let (largura, altura) = (g.width as f64 * g.cell_size, g.height as f64 * g.cell_size);
        let centro_grade = [g.left + largura / 2.0, g.top - altura / 2.0];
        if largura <= 0.0 || altura <= 0.0 || rect.width() < 1.0 || rect.height() < 1.0 {
            return;
        }
        let base = (f64::from(rect.width()) / largura).min(f64::from(rect.height()) / altura);

        if resposta.double_clicked() {
            self.zoom = None;
            self.centro = None;
        }
        let mut zoom = self.zoom.unwrap_or(1.0);
        let mut centro = self.centro.unwrap_or(centro_grade);
        if resposta.dragged_by(egui::PointerButton::Primary) {
            let d = resposta.drag_delta();
            centro = [centro[0] - f64::from(d.x) / (base * zoom), centro[1] + f64::from(d.y) / (base * zoom)];
        }
        if resposta.hovered() {
            let roda = ui.input(|i| i.smooth_scroll_delta.y);
            if roda != 0.0 {
                let antes = Vista { escala: base * zoom, centro, rect };
                let novo = (zoom * (f64::from(roda) * 0.002).exp()).clamp(ZOOM_MIN, ZOOM_MAX);
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()) {
                    // Keep the ground point under the pointer fixed.
                    let alvo = antes.para_terreno(p);
                    let c = rect.center();
                    centro = [
                        alvo[0] - f64::from(p.x - c.x) / (base * novo),
                        alvo[1] + f64::from(p.y - c.y) / (base * novo),
                    ];
                }
                zoom = novo;
            }
        }
        self.zoom = Some(zoom);
        self.centro = Some(centro);
        let vista = Vista { escala: base * zoom, centro, rect };

        let textura = cache.textura.get_or_insert_with(|| {
            let rgba = shaded_rgba(&cache.grade);
            let imagem = egui::ColorImage::from_rgba_unmultiplied([g.width, g.height], &rgba);
            ui.ctx().load_texture("terrain_view_2d", imagem, TextureOptions::LINEAR)
        });
        let area =
            Rect::from_two_pos(vista.para_ecra(g.left, g.top - altura), vista.para_ecra(g.left + largura, g.top));
        pintor.image(textura.id(), area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        if opcoes.curvas {
            desenhar_curvas(&pintor, &vista, &cache.curvas);
        }
        for k in opcoes.percursos_visiveis(vm.courses.len()) {
            if let Some(curso) = vm.courses.get(k) {
                for perna in &curso.legs {
                    desenhar_perna(&pintor, &vista, modelo, &perna.path);
                }
            }
        }

        let unidade = vm.height_unit();
        if let Some(p) = resposta.hover_pos() {
            let [x, y] = vista.para_terreno(p);
            if let Some(h) = grid_height_at(&cache.grade, x, y) {
                let texto = crate::t("TerrainView_HeightHover", "Relative height: {0}")
                    .replace("{0}", &format!("{h:.1} {unidade}"));
                resposta.on_hover_text_at_pointer(texto);
            }
        }

        pintor.text(
            rect.left_top() + vec2(8.0, 8.0),
            Align2::LEFT_TOP,
            crate::t("TerrainView_2DHint", "Drag to pan, wheel to zoom, double-click to reset."),
            FontId::proportional(12.0),
            Color32::GRAY,
        );
        desenhar_legenda(&pintor, rect, &cache.grade, unidade);
        desenhar_escala(&pintor, rect, vista.escala);
    }
}

/// Draws the contour lines that touch the visible area.
fn desenhar_curvas(pintor: &Painter, vista: &Vista, curvas: &[Curva]) {
    let a = vista.para_terreno(vista.rect.left_bottom());
    let b = vista.para_terreno(vista.rect.right_top());
    for curva in curvas {
        if curva.caixa[2] < a[0] || curva.caixa[0] > b[0] || curva.caixa[3] < a[1] || curva.caixa[1] > b[1] {
            continue;
        }
        let pontos: Vec<Pos2> = curva.pontos.iter().map(|p| vista.para_ecra(p[0], p[1])).collect();
        let largura = if curva.mestra { 1.6 } else { 0.8 };
        pintor.add(Shape::line(pontos, Stroke::new(largura, COR_CURVAS)));
    }
}

/// Draws a leg of a course (a path of the map, mm, Y up) and a circle at its start.
fn desenhar_perna(pintor: &Painter, vista: &Vista, modelo: &MapTerrainModel, caminho: &[pp_core::geometry::PointF]) {
    let traco = Stroke::new(2.5, COR_PERCURSO);
    let pontos: Vec<Pos2> = caminho
        .iter()
        .map(|p| {
            let (x, y) = modelo.ground.to_ground(p.x, p.y);
            vista.para_ecra(x, y)
        })
        .collect();
    if let Some(&inicio) = pontos.first() {
        pintor.circle_stroke(inicio, 5.0, traco);
    }
    if pontos.len() >= 2 {
        pintor.add(Shape::line(pontos, traco));
    }
}

/// Draws the legend of the colors in the bottom left corner.
fn desenhar_legenda(pintor: &Painter, rect: Rect, g: &DemGrid, unidade: &str) {
    let fonte = FontId::proportional(12.0);
    let (minimo, maximo) = (format!("{:.1} {unidade}", g.min), format!("{:.1} {unidade}", g.max));
    let largura_texto = [&minimo, &maximo]
        .iter()
        .map(|t| pintor.layout_no_wrap((*t).clone(), fonte.clone(), Color32::BLACK).size().x)
        .fold(0.0_f32, f32::max);
    let fundo = Rect::from_min_size(
        rect.left_bottom() + vec2(8.0, -(BARRA_PX + 16.0) - 8.0),
        vec2(largura_texto + 8.0 + 14.0 + 8.0, BARRA_PX + 16.0),
    );
    pintor.rect_filled(fundo, 3.0, Color32::from_white_alpha(200));
    let passo = BARRA_PX / BARRA_PASSOS as f32;
    for i in 0..BARRA_PASSOS {
        // The highest color at the top.
        let t = 1.0 - (i as f64 + 0.5) / BARRA_PASSOS as f64;
        let [vr, vg, vb] = hypsometric_color(t);
        let topo = fundo.top() + 8.0 + i as f32 * passo;
        let r = Rect::from_min_size(pos2(fundo.left() + 8.0, topo), vec2(14.0, passo + 0.5));
        pintor.rect_filled(r, 0.0, Color32::from_rgb(vr, vg, vb));
    }
    pintor.text(pos2(fundo.left() + 26.0, fundo.top() + 8.0), Align2::LEFT_TOP, maximo, fonte.clone(), Color32::BLACK);
    pintor.text(pos2(fundo.left() + 26.0, fundo.bottom() - 8.0), Align2::LEFT_BOTTOM, minimo, fonte, Color32::BLACK);
}

/// Draws a scale bar of a round number of meters in the bottom right corner.
fn desenhar_escala(pintor: &Painter, rect: Rect, escala: f64) {
    if escala.is_nan() || escala <= 0.0 {
        return;
    }
    let alvo = 100.0 / escala;
    let potencia = 10f64.powf(alvo.log10().floor());
    let metros = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * potencia)
        .min_by(|a, b| (a - alvo).abs().total_cmp(&(b - alvo).abs()))
        .unwrap_or(potencia);
    let largura = (metros * escala) as f32;
    let y = rect.bottom() - 18.0;
    let direita = rect.right() - 12.0;
    let esquerda = direita - largura;
    let texto = if metros >= 1000.0 { format!("{} km", metros / 1000.0) } else { format!("{metros} m") };
    let fundo = Rect::from_min_max(pos2(esquerda - 6.0, y - 20.0), pos2(direita + 6.0, y + 8.0));
    pintor.rect_filled(fundo, 3.0, Color32::from_white_alpha(200));
    let traco = Stroke::new(2.0, Color32::BLACK);
    pintor.line_segment([pos2(esquerda, y), pos2(direita, y)], traco);
    pintor.line_segment([pos2(esquerda, y - 4.0), pos2(esquerda, y + 4.0)], traco);
    pintor.line_segment([pos2(direita, y - 4.0), pos2(direita, y + 4.0)], traco);
    pintor.text(
        pos2((esquerda + direita) / 2.0, y - 4.0),
        Align2::CENTER_BOTTOM,
        texto,
        FontId::proportional(12.0),
        Color32::BLACK,
    );
}
