//! The measurements of contract point 5 (batch 5.5a), with the environment of the prototype and of `pp-ui-mapa`, so
//! that `pilot/ui-proto/tools/measure.ps1` measures the program unchanged: `PROTO_METRICS` names the file of
//! `key=value` records (`main_start_unix_ms`, `event_load_ms`, `first_map_frame_unix_ms`), `PROTO_BENCH=1` runs the
//! scripted pan and zoom of batch 5.1 inside the main window and closes the program, `PROTO_THEME=dark` starts in the
//! dark theme. Since batch 5.7-2d (M6) the variables act only in a build with `--features galeria` ([`crate::gancho`]).

use pp_ui::map_viewer::MapViewer;
use pp_ui::map_viewer::geom::PointD;
use std::io::Write;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static INICIO: OnceLock<Instant> = OnceLock::new();

/// Marks the start of `main`.
pub fn iniciar() {
    let _ = INICIO.set(Instant::now());
    registar("variant", "pp-app main window");
    registar("main_start_unix_ms", &unix_ms().to_string());
}

fn unix_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// Appends `key=value` to the metrics file, if any.
pub fn registar(chave: &str, valor: &str) {
    let Some(caminho) = crate::gancho("PROTO_METRICS") else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(caminho) {
        let _ = writeln!(f, "{chave}={valor}");
    }
}

/// Records `name_ms` (since the start of `main`) and `name_unix_ms`.
pub fn marcar(nome: &str) {
    let ms = INICIO.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0;
    registar(&format!("{nome}_ms"), &format!("{ms:.1}"));
    registar(&format!("{nome}_unix_ms"), &unix_ms().to_string());
}

/// Count, mean, median, 95th percentile and maximum.
pub fn resumo(valores: &[f64]) -> String {
    if valores.is_empty() {
        return "n=0".to_string();
    }
    let mut v = valores.to_vec();
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let media = v.iter().sum::<f64>() / n as f64;
    let q = |f: f64| v[((n as f64 - 1.0) * f).round() as usize];
    format!("n={n} mean={media:.1} p50={:.1} p95={:.1} max={:.1}", q(0.5), q(0.95), v[n - 1])
}

enum Passo {
    Deslocar(f64, f64),
    Zoom(f32),
}

/// The scripted pan and zoom: 120 pans of 6 px and 60 zooms in and 60 out by 2 %, one per frame.
pub struct Guiao {
    passos: Vec<Passo>,
    proximo: usize,
    ultima: Option<Instant>,
    imagens_ms: Vec<f64>,
    inicio: Instant,
}

/// The state of the measurements of a run.
#[derive(Default)]
pub struct Medicao {
    primeira_marcada: bool,
    guiao: Option<Guiao>,
}

impl Medicao {
    /// One frame of the main window: marks the first sharp frame, runs one step of the script; true when the
    /// script ended and the program must close.
    pub fn imagem(&mut self, ctx: &egui::Context, mapa: &mut MapViewer) -> bool {
        if mapa.stats().sharp && !self.primeira_marcada {
            self.primeira_marcada = true;
            marcar("first_map_frame");
        }
        if self.guiao.is_none() && self.primeira_marcada && crate::gancho("PROTO_BENCH").is_some_and(|v| v == "1") {
            if let Some(cache) = mapa.cache_mut() {
                cache.take_detailed_times();
            }
            let mut passos = Vec::new();
            passos.extend((0..60).map(|_| Passo::Deslocar(6.0, 0.0)));
            passos.extend((0..60).map(|_| Passo::Deslocar(0.0, 6.0)));
            passos.extend((0..60).map(|_| Passo::Zoom(1.02)));
            passos.extend((0..60).map(|_| Passo::Zoom(1.0 / 1.02)));
            self.guiao =
                Some(Guiao { passos, proximo: 0, ultima: None, imagens_ms: Vec::new(), inicio: Instant::now() });
        }
        let Some(g) = self.guiao.as_mut() else { return false };
        let agora = Instant::now();
        if let Some(u) = g.ultima {
            g.imagens_ms.push(agora.duration_since(u).as_secs_f64() * 1000.0);
        }
        g.ultima = Some(agora);
        ctx.request_repaint();
        let pz = &mut mapa.pan_zoom;
        match g.passos.get(g.proximo) {
            Some(Passo::Deslocar(dx, dy)) => pz.pan_with_touchpad(-dx, -dy),
            Some(Passo::Zoom(f)) => {
                let (w, h) = pz.drawing_area();
                let centro = pz.pixel_to_world(PointD::new(w / 2.0, h / 2.0));
                let zoom = pz.zoom() * f;
                pz.zoom_around_point(centro, zoom);
            }
            None => {
                if g.proximo == g.passos.len() {
                    registar("bench_ui_frame_ms", &resumo(&g.imagens_ms));
                    let tempos = mapa.cache_mut().map(|c| c.take_detailed_times()).unwrap_or_default();
                    registar("bench_render_ms", &resumo(&tempos));
                    registar("bench_total_ms", &format!("{:.0}", g.inicio.elapsed().as_secs_f64() * 1000.0));
                    g.proximo += 1;
                    return true;
                }
            }
        }
        g.proximo += 1;
        false
    }
}
