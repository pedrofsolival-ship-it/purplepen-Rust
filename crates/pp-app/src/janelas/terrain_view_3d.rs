//! The 3D tab of the terrain viewer: the surface in perspective, with an orbiting camera.
//!
//! The surface is a regular grid of heights ([`view_grid`], [`GRID_SIDE_3D`] cells on its longer side) drawn as one
//! `egui::Mesh` of two triangles per square of four cell centers. The projection is done on the CPU every time the
//! camera, the exaggeration or the area change. There is no depth buffer: the squares are drawn from the farthest to
//! the nearest (the painter's algorithm, sorted by the distance of their centers to the camera), which is enough for a
//! height field seen from above the horizon. The colors (hypsometric tint times the hill shading with the same
//! exaggeration) only change with the exaggeration.
//!
//! World coordinates: x east and y north in ground meters from the center of the grid, z up in meters (heights in
//! contour intervals are taken as 5 m each) relative to the middle of the range, times the vertical exaggeration.

use super::terrain_view::Opcoes;
use egui::{Align2, Color32, FontId, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use pp_app_core::dialogs::TerrainViewDialogViewModel;
use pp_terrain::export::dem::{DemGrid, NO_DATA};
use pp_terrain::export::view::{GRID_SIDE_3D, grid_height_at, hillshade, hypsometric_color, view_grid};
use pp_terrain::map_source::MapTerrainModel;
use std::f64::consts::PI;
use std::sync::Arc;

/// Meters taken for one contour interval when the event has none.
const METROS_POR_INTERVALO: f64 = 5.0;
/// Vertical field of view of the camera, in radians.
const CAMPO_VISAO: f64 = 45.0 * PI / 180.0;
/// Limits of the elevation of the camera above the horizon, in radians.
const ELEVACAO_MIN: f64 = 5.0 * PI / 180.0;
const ELEVACAO_MAX: f64 = 89.0 * PI / 180.0;
/// Limits of the zoom (1 = the whole grid in view).
const ZOOM_MIN: f64 = 0.5;
const ZOOM_MAX: f64 = 12.0;
/// The color of the courses.
const COR_PERCURSO: Color32 = Color32::from_rgb(190, 30, 170);
/// The color of the background.
const COR_FUNDO: Color32 = Color32::from_rgb(214, 226, 238);

/// The orbiting camera.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Camara {
    /// Direction from which the camera looks, clockwise from north, in radians (0: from the south, looking north).
    azimute: f64,
    /// Angle of the camera above the horizon, in radians.
    elevacao: f64,
    /// 1 shows the whole grid; larger values come closer.
    zoom: f64,
    /// The point looked at, in world x and y (meters).
    alvo: [f64; 2],
}

impl Default for Camara {
    fn default() -> Camara {
        Camara { azimute: 20.0 * PI / 180.0, elevacao: 35.0 * PI / 180.0, zoom: 1.0, alvo: [0.0, 0.0] }
    }
}

/// The geometry of the grid of one model, made once.
struct Geometria {
    /// The model it was made for (compared by pointer).
    modelo: Arc<MapTerrainModel>,
    grade: DemGrid,
    /// Ground x and y of the center of the grid (the origin of the world).
    centro: [f64; 2],
    /// Middle of the range of heights, in the unit of the grid.
    meio: f64,
    /// Meters per unit of height of the grid.
    escala_z: f64,
    /// The longer side of the grid, in meters.
    lado: f64,
    /// The squares with all four corners with a height: index of the top left corner, and the world x and y of the
    /// center of the square.
    quadrados: Vec<(u32, [f64; 2])>,
    /// The colors of the cells for `exagero_cores`.
    cores: Vec<Color32>,
    exagero_cores: f64,
}

impl Geometria {
    /// The geometry of a model, `None` when the model has no surface.
    fn nova(modelo: &Arc<MapTerrainModel>, intervalo_m: f64) -> Option<Geometria> {
        let grade = view_grid(modelo, intervalo_m, GRID_SIDE_3D)?;
        let (w, h) = (grade.width, grade.height);
        let centro = [grade.left + w as f64 * grade.cell_size / 2.0, grade.top - h as f64 * grade.cell_size / 2.0];
        let meio = (f64::from(grade.min) + f64::from(grade.max)) / 2.0;
        let escala_z = if intervalo_m > 0.0 { 1.0 } else { METROS_POR_INTERVALO };
        let lado = w.max(h) as f64 * grade.cell_size;
        let tem = |k: usize| grade.values.get(k).is_some_and(|v| *v != NO_DATA);
        let mut quadrados = Vec::new();
        for linha in 0..h.saturating_sub(1) {
            for coluna in 0..w.saturating_sub(1) {
                let k = linha * w + coluna;
                if tem(k) && tem(k + 1) && tem(k + w) && tem(k + w + 1) {
                    let x = grade.left + (coluna as f64 + 1.0) * grade.cell_size - centro[0];
                    let y = grade.top - (linha as f64 + 1.0) * grade.cell_size - centro[1];
                    quadrados.push((k as u32, [x, y]));
                }
            }
        }
        Some(Geometria {
            modelo: Arc::clone(modelo),
            grade,
            centro,
            meio,
            escala_z,
            lado,
            quadrados,
            cores: Vec::new(),
            exagero_cores: f64::NAN,
        })
    }

    /// The world point of the cell `k`, `None` without a height.
    fn ponto(&self, k: usize, exagero: f64) -> Option<[f64; 3]> {
        let g = &self.grade;
        let v = *g.values.get(k)?;
        if v == NO_DATA {
            return None;
        }
        let (linha, coluna) = (k / g.width, k % g.width);
        let x = g.left + (coluna as f64 + 0.5) * g.cell_size - self.centro[0];
        let y = g.top - (linha as f64 + 0.5) * g.cell_size - self.centro[1];
        Some([x, y, self.altura_mundo(f64::from(v), exagero)])
    }

    /// The world z of a height of the grid.
    fn altura_mundo(&self, altura: f64, exagero: f64) -> f64 {
        (altura - self.meio) * self.escala_z * exagero
    }

    /// Makes the colors of the cells for an exaggeration, if they were made for another.
    fn colorir(&mut self, exagero: f64) {
        if self.exagero_cores == exagero && !self.cores.is_empty() {
            return;
        }
        let g = &self.grade;
        let amplitude = (f64::from(g.max) - f64::from(g.min)).max(f64::EPSILON);
        let mut cores = Vec::with_capacity(g.values.len());
        for (k, v) in g.values.iter().enumerate() {
            if *v == NO_DATA {
                cores.push(Color32::TRANSPARENT);
                continue;
            }
            let [r, gr, b] = hypsometric_color((f64::from(*v) - f64::from(g.min)) / amplitude);
            let sombra = hillshade(g, k / g.width, k % g.width, 315.0, 45.0, self.escala_z * exagero);
            let f = 0.35 + 0.65 * sombra;
            let canal = |c: u8| (f64::from(c) * f).round().clamp(0.0, 255.0) as u8;
            cores.push(Color32::from_rgb(canal(r), canal(gr), canal(b)));
        }
        self.cores = cores;
        self.exagero_cores = exagero;
    }
}

/// The projection of the camera onto the screen.
struct Projecao {
    /// Position of the camera.
    olho: [f64; 3],
    /// Right, up and forward unit vectors of the camera.
    direita: [f64; 3],
    cima: [f64; 3],
    frente: [f64; 3],
    /// Pixels per unit of x / z at the center of the screen.
    focal: f64,
    centro: Pos2,
    /// Points nearer than this to the camera plane are not drawn.
    perto: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn normalizar(a: [f64; 3]) -> [f64; 3] {
    let n = dot(a, a).sqrt();
    if n > 0.0 { [a[0] / n, a[1] / n, a[2] / n] } else { a }
}

impl Projecao {
    /// The projection of a camera that orbits a grid of side `lado` (meters) in the screen rectangle `rect`.
    fn nova(camara: &Camara, lado: f64, rect: Rect) -> Projecao {
        let focal = f64::from(rect.height().min(rect.width())) / 2.0 / (CAMPO_VISAO / 2.0).tan();
        // At zoom 1 the grid, seen from above the horizon, about fills the height of the view.
        let distancia = lado * 0.5 / (CAMPO_VISAO / 2.0).tan() / camara.zoom;
        let (se, ce) = camara.elevacao.sin_cos();
        let (sa, ca) = camara.azimute.sin_cos();
        // From the target towards the camera: the camera is south of the target at azimuth 0.
        let para_olho = [-sa * ce, -ca * ce, se];
        let alvo = [camara.alvo[0], camara.alvo[1], 0.0];
        let olho = [alvo[0] + para_olho[0] * distancia, alvo[1] + para_olho[1] * distancia, para_olho[2] * distancia];
        let frente = normalizar(sub(alvo, olho));
        let direita = normalizar(cross(frente, [0.0, 0.0, 1.0]));
        let cima = cross(direita, frente);
        Projecao { olho, direita, cima, frente, focal, centro: rect.center(), perto: lado * 0.01 }
    }

    /// The screen point and the depth of a world point, `None` behind or too near the camera.
    fn projetar(&self, p: [f64; 3]) -> Option<(Pos2, f64)> {
        let v = sub(p, self.olho);
        let z = dot(v, self.frente);
        if z.is_nan() || z <= self.perto {
            return None;
        }
        let x = dot(v, self.direita) / z * self.focal;
        let y = dot(v, self.cima) / z * self.focal;
        Some((self.centro + Vec2::new(x as f32, -y as f32), z))
    }

    /// The square of the distance from the camera to a world point.
    fn distancia2(&self, p: [f64; 3]) -> f64 {
        let v = sub(p, self.olho);
        dot(v, v)
    }
}

/// The key of the drawn mesh: it is made again when one of these changes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct ChaveMalha {
    camara: Camara,
    exagero: f64,
    rect: Rect,
}

/// The state of the 3D tab kept between frames.
pub struct Vista3D {
    camara: Camara,
    /// Vertical exaggeration.
    exagero: f64,
    geometria: Option<Geometria>,
    /// The mesh of the last frame, with its key.
    malha: Option<(ChaveMalha, Arc<Mesh>)>,
}

impl Default for Vista3D {
    fn default() -> Vista3D {
        Vista3D { camara: Camara::default(), exagero: 3.0, geometria: None, malha: None }
    }
}

impl Vista3D {
    /// Draws the tab in the whole of `ui.max_rect()`.
    pub fn desenhar(&mut self, ui: &mut Ui, vm: &TerrainViewDialogViewModel, opcoes: &Opcoes) {
        let Some(modelo) = vm.model.as_ref() else {
            return;
        };
        if !self.geometria.as_ref().is_some_and(|g| Arc::ptr_eq(&g.modelo, modelo)) {
            self.geometria = Geometria::nova(modelo, vm.contour_interval_m);
            self.malha = None;
        }

        ui.horizontal(|ui| {
            ui.label(crate::t("TerrainView_Exaggeration", "Vertical exaggeration:"));
            ui.add(egui::Slider::new(&mut self.exagero, 1.0..=10.0).step_by(0.5).suffix("×"));
            if ui.button(crate::t("TerrainView_ResetView", "Reset view")).clicked() {
                self.camara = Camara::default();
            }
            ui.label(
                egui::RichText::new(crate::t(
                    "TerrainView_3DHint",
                    "Drag to rotate, right-drag to pan, wheel to zoom.",
                ))
                .weak(),
            );
        });
        let rect = ui.available_rect_before_wrap();
        let resposta = ui.allocate_rect(rect, Sense::click_and_drag());
        let pintor = ui.painter_at(rect);
        pintor.rect_filled(rect, 0.0, COR_FUNDO);

        let Some(geo) = self.geometria.as_mut() else {
            pintor.text(
                rect.center(),
                Align2::CENTER_CENTER,
                crate::t("TerrainView_NoGrid", "The surface could not be sampled."),
                FontId::proportional(14.0),
                Color32::DARK_GRAY,
            );
            return;
        };

        self.camara = mover_camara(self.camara, &resposta, ui, geo.lado, rect);
        if resposta.double_clicked() {
            self.camara = Camara::default();
        }

        geo.colorir(self.exagero);
        let chave = ChaveMalha { camara: self.camara, exagero: self.exagero, rect };
        let proj = Projecao::nova(&self.camara, geo.lado, rect);
        let malha = match &self.malha {
            Some((k, m)) if *k == chave => Arc::clone(m),
            _ => {
                let m = Arc::new(fazer_malha(geo, &proj, self.exagero));
                self.malha = Some((chave, Arc::clone(&m)));
                m
            }
        };
        pintor.add(Shape::mesh(malha));

        for k in opcoes.percursos_visiveis(vm.courses.len()) {
            if let Some(curso) = vm.courses.get(k) {
                for perna in &curso.legs {
                    desenhar_caminho(&pintor, geo, &proj, self.exagero, &perna.path);
                }
            }
        }
        desenhar_rosa(&pintor, &proj, geo.lado, rect);
        if vm.contour_interval_m <= 0.0 {
            pintor.text(
                rect.left_bottom() + Vec2::new(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                crate::t("TerrainView_NoInterval", "No contour interval: each interval is drawn as 5 m."),
                FontId::proportional(12.0),
                Color32::DARK_GRAY,
            );
        }
    }
}

/// The camera after the input of this frame: drag rotates, right drag pans, the wheel zooms.
fn mover_camara(mut c: Camara, resposta: &egui::Response, ui: &Ui, lado: f64, rect: Rect) -> Camara {
    let d = resposta.drag_delta();
    if resposta.dragged_by(PointerButton::Primary) {
        c.azimute = (c.azimute - f64::from(d.x) * 0.01).rem_euclid(2.0 * PI);
        c.elevacao = (c.elevacao + f64::from(d.y) * 0.01).clamp(ELEVACAO_MIN, ELEVACAO_MAX);
    } else if resposta.dragged_by(PointerButton::Secondary) || resposta.dragged_by(PointerButton::Middle) {
        // A pixel moves the target by about the width of a pixel at the distance of the target.
        let escala = lado * 1.5 / c.zoom / f64::from(rect.height().min(rect.width()).max(1.0));
        let (sa, ca) = c.azimute.sin_cos();
        let (dx, dy) = (f64::from(d.x) * escala, f64::from(d.y) * escala / c.elevacao.sin().max(0.2));
        // Screen right is (cos a, -sin a) on the ground, screen up is (sin a, cos a).
        c.alvo[0] -= dx * ca + dy * sa;
        c.alvo[1] -= -dx * sa + dy * ca;
        let limite = lado;
        c.alvo = [c.alvo[0].clamp(-limite, limite), c.alvo[1].clamp(-limite, limite)];
    }
    if resposta.hovered() {
        let roda = ui.input(|i| i.smooth_scroll_delta.y);
        if roda != 0.0 {
            c.zoom = (c.zoom * (f64::from(roda) * 0.002).exp()).clamp(ZOOM_MIN, ZOOM_MAX);
        }
    }
    c
}

/// The mesh of the surface seen by a camera: the squares from the farthest to the nearest.
fn fazer_malha(geo: &Geometria, proj: &Projecao, exagero: f64) -> Mesh {
    let g = &geo.grade;
    let mut malha = Mesh::default();
    malha.reserve_vertices(g.values.len());
    let mut visivel = Vec::with_capacity(g.values.len());
    for k in 0..g.values.len() {
        let projetado = geo.ponto(k, exagero).and_then(|p| proj.projetar(p));
        visivel.push(projetado.is_some());
        let pos = projetado.map_or(Pos2::ZERO, |(p, _)| p);
        malha.colored_vertex(pos, geo.cores.get(k).copied().unwrap_or(Color32::GRAY));
    }

    let w = g.width;
    let mut ordem: Vec<(f64, u32)> = geo
        .quadrados
        .iter()
        .filter_map(|&(k, [x, y])| {
            let k = k as usize;
            if !(visivel[k] && visivel[k + 1] && visivel[k + w] && visivel[k + w + 1]) {
                return None;
            }
            let media = [k, k + 1, k + w, k + w + 1]
                .iter()
                .filter_map(|&i| g.values.get(i))
                .map(|v| f64::from(*v))
                .sum::<f64>()
                / 4.0;
            Some((proj.distancia2([x, y, geo.altura_mundo(media, exagero)]), k as u32))
        })
        .collect();
    ordem.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    malha.reserve_triangles(ordem.len() * 2);
    let w = w as u32;
    for (_, k) in ordem {
        malha.add_triangle(k, k + 1, k + w);
        malha.add_triangle(k + 1, k + w + 1, k + w);
    }
    malha
}

/// Draws a path of the map (mm, Y up) laid on the surface, a little above it.
fn desenhar_caminho(
    pintor: &egui::Painter,
    geo: &Geometria,
    proj: &Projecao,
    exagero: f64,
    caminho: &[pp_core::geometry::PointF],
) {
    let terreno = &geo.modelo.ground;
    let passo = geo.grade.cell_size * 0.5;
    let folga = geo.lado * 0.004;
    let ponto3d = |gx: f64, gy: f64| -> Option<[f64; 3]> {
        let h = grid_height_at(&geo.grade, gx, gy)?;
        Some([gx - geo.centro[0], gy - geo.centro[1], geo.altura_mundo(h, exagero) + folga])
    };
    let traco = Stroke::new(2.5, COR_PERCURSO);
    let mut anterior: Option<Pos2> = None;
    for par in caminho.windows(2) {
        let (ax, ay) = terreno.to_ground(par[0].x, par[0].y);
        let (bx, by) = terreno.to_ground(par[1].x, par[1].y);
        let comprimento = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
        let pedacos = (comprimento / passo).ceil().clamp(1.0, 10_000.0) as usize;
        for i in 0..=pedacos {
            let t = i as f64 / pedacos as f64;
            let atual = ponto3d(ax + (bx - ax) * t, ay + (by - ay) * t).and_then(|p| proj.projetar(p)).map(|(p, _)| p);
            if let (Some(a), Some(b)) = (anterior, atual) {
                pintor.line_segment([a, b], traco);
            }
            anterior = atual;
        }
    }
    // The start of each leg.
    if let Some(p) = caminho.first() {
        let (gx, gy) = terreno.to_ground(p.x, p.y);
        if let Some((pos, _)) = ponto3d(gx, gy).and_then(|q| proj.projetar(q)) {
            pintor.circle_stroke(pos, 5.0, traco);
        }
    }
}

/// Draws an arrow to the north in the top right corner.
fn desenhar_rosa(pintor: &egui::Painter, proj: &Projecao, lado: f64, rect: Rect) {
    let (Some((a, _)), Some((b, _))) = (proj.projetar([0.0, 0.0, 0.0]), proj.projetar([0.0, lado * 0.05, 0.0])) else {
        return;
    };
    let dir = (b - a).normalized();
    if !dir.x.is_finite() || !dir.y.is_finite() {
        return;
    }
    let centro = rect.right_top() + Vec2::new(-30.0, 34.0);
    let ponta = centro + dir * 18.0;
    let cauda = centro - dir * 18.0;
    pintor.circle_filled(centro, 24.0, Color32::from_white_alpha(170));
    pintor.arrow(cauda, ponta - cauda, Stroke::new(2.0, Color32::from_rgb(180, 20, 20)));
    pintor.text(ponta + dir * 9.0, Align2::CENTER_CENTER, "N", FontId::proportional(12.0), Color32::BLACK);
}
