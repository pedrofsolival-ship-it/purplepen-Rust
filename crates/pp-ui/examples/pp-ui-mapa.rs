//! The map viewer of batch 5.4 on its own, for trying it and for the measurements of contract point 5: the sample
//! event of the repository (`assets/Samples/Sample Event.ppen`, read only, or the file given as
//! the first argument) in a main window view model, with the viewer in the central panel and an empty left column
//! of 250 points, in a 1200 x 800 window, as the egui prototype of batch 5.1.
//!
//! Environment (the same as the prototype, for `pilot/ui-proto/tools/measure.ps1`): `PROTO_METRICS` names the file
//! of `key=value` records (`main_start_unix_ms`, `event_load_ms`, `first_map_frame_unix_ms` when the first sharp
//! frame is shown); `PROTO_BENCH=1` then runs the scripted pan and zoom (120 pans of 6 px, 60 zooms in and 60 out by
//! 2 %, one per frame), records `bench_ui_frame_ms`, `bench_render_ms` and `bench_total_ms`, and closes;
//! `PROTO_THEME=dark` uses the dark theme.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::main_window::MainWindowViewModel;
use pp_core::map_display::MapServices;
use pp_core::services::Services;
use pp_core::user_settings::UserSettings;
use pp_skia::test_support::purple_pen_fonts_dir;
use pp_skia::text::initialize_fonts;
use pp_skia::{
    SkiaBitmapGraphicsLoader, SkiaBitmapGraphicsTargetProvider, SkiaFileLoaderProvider, SkiaFontLoader, SkiaTextMetrics,
};
use pp_ui::map_viewer::geom::PointD;
use pp_ui::map_viewer::{MapViewer, MapViewerSettings};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

static START: OnceLock<Instant> = OnceLock::new();

fn unix_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// Appends `key=value` to the metrics file.
fn record(key: &str, value: &str) {
    let Ok(path) = std::env::var("PROTO_METRICS") else { return };
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{key}={value}");
    }
}

fn mark(name: &str) {
    let ms = START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0;
    record(&format!("{name}_ms"), &format!("{ms:.1}"));
    record(&format!("{name}_unix_ms"), &unix_ms().to_string());
}

/// Count, mean, median, 95th percentile and maximum (as `metrics::summary` of the prototype).
fn summary(values: &[f64]) -> String {
    if values.is_empty() {
        return "n=0".to_string();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let mean = sorted.iter().sum::<f64>() / n as f64;
    let pick = |q: f64| sorted[((n as f64 - 1.0) * q).round() as usize];
    format!("n={n} mean={mean:.1} p50={:.1} p95={:.1} max={:.1}", pick(0.5), pick(0.95), sorted[n - 1])
}

enum Step {
    Pan(f64, f64),
    Zoom(f32),
}

struct Bench {
    steps: Vec<Step>,
    next: usize,
    last_frame: Option<Instant>,
    frame_ms: Vec<f64>,
    started: Instant,
}

struct App {
    vm: MainWindowViewModel,
    viewer: MapViewer,
    first_sharp_marked: bool,
    bench: Option<Bench>,
}

fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> App {
        let dark = std::env::var("PROTO_THEME").is_ok_and(|t| t == "dark");
        pp_ui::aplicar(&cc.egui_ctx, if dark { pp_ui::Modo::Escuro } else { pp_ui::Modo::Claro });
        let settings_file = std::env::temp_dir().join("pp-ui-mapa").join("UserSettings.json");
        UserSettings::initialize(&settings_file);
        initialize_fonts(&SkiaFontLoader, &purple_pen_fonts_dir()).expect("fonts");
        let map = MapServices {
            text_metrics: Arc::new(SkiaTextMetrics),
            file_loader_provider: Arc::new(SkiaFileLoaderProvider),
            bitmap_loader: Arc::new(SkiaBitmapGraphicsLoader),
            bitmap_graphics_target_provider: Arc::new(SkiaBitmapGraphicsTargetProvider),
            pdf_converter: None,
        };
        let mut vm = MainWindowViewModel::new(Services::new(map), "en-US").expect("main window");
        let file = std::env::args()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| project_root().join("assets/Samples/Sample Event.ppen"));
        let load = Instant::now();
        {
            let shared = Arc::clone(vm.controller().expect("controller"));
            let mut controller = shared.lock().unwrap();
            assert!(controller.load_initial_file(&file.to_string_lossy(), false), "cannot load {}", file.display());
        }
        vm.update_state_on_idle().expect("idle update");
        record("event_load_ms", &format!("{:.1}", load.elapsed().as_secs_f64() * 1000.0));
        App { vm, viewer: MapViewer::new(MapViewerSettings::MAIN), first_sharp_marked: false, bench: None }
    }

    /// One step of the scripted measurement per displayed frame.
    fn bench_step(&mut self, ctx: &egui::Context) {
        if self.bench.is_none() && self.first_sharp_marked && std::env::var("PROTO_BENCH").is_ok_and(|v| v == "1") {
            if let Some(cache) = self.viewer.cache_mut() {
                cache.take_detailed_times();
            }
            let mut steps = Vec::new();
            steps.extend((0..60).map(|_| Step::Pan(6.0, 0.0)));
            steps.extend((0..60).map(|_| Step::Pan(0.0, 6.0)));
            steps.extend((0..60).map(|_| Step::Zoom(1.02)));
            steps.extend((0..60).map(|_| Step::Zoom(1.0 / 1.02)));
            self.bench =
                Some(Bench { steps, next: 0, last_frame: None, frame_ms: Vec::new(), started: Instant::now() });
        }
        let Some(bench) = self.bench.as_mut() else { return };
        let now = Instant::now();
        if let Some(last) = bench.last_frame {
            bench.frame_ms.push(now.duration_since(last).as_secs_f64() * 1000.0);
        }
        bench.last_frame = Some(now);
        ctx.request_repaint();
        let pz = &mut self.viewer.pan_zoom;
        match bench.steps.get(bench.next) {
            Some(Step::Pan(dx, dy)) => pz.pan_with_touchpad(-dx, -dy),
            Some(Step::Zoom(f)) => {
                let (w, h) = pz.drawing_area();
                let center = pz.pixel_to_world(PointD::new(w / 2.0, h / 2.0));
                let zoom = pz.zoom() * f;
                pz.zoom_around_point(center, zoom);
            }
            None => {
                if bench.next == bench.steps.len() {
                    record("bench_ui_frame_ms", &summary(&bench.frame_ms));
                    let times = self.viewer.cache_mut().map(|c| c.take_detailed_times()).unwrap_or_default();
                    record("bench_render_ms", &summary(&times));
                    record("bench_total_ms", &format!("{:.0}", bench.started.elapsed().as_secs_f64() * 1000.0));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        bench.next += 1;
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.vm.take_idle_event_request() {
            let _ = self.vm.update_state_on_idle();
        }
        self.bench_step(&ctx);
        egui::Panel::left("courses").default_size(250.0).resizable(true).show(ui, |ui| {
            ui.add_space(4.0);
            ui.strong("Purple Pen: map viewer (batch 5.4)");
            ui.label(self.vm.window_title.clone());
            ui.label(format!("zoom {:.3}", self.vm.map_zoom_factor));
            if let Some(p) = self.vm.mouse_location_in_map {
                ui.label(format!("X {:.1}  Y {:.1}", p.x, p.y));
            }
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            self.viewer.show(ui, &mut self.vm);
        });
        if self.viewer.stats().sharp && !self.first_sharp_marked {
            self.first_sharp_marked = true;
            mark("first_map_frame");
        }
    }
}

fn main() -> eframe::Result {
    let _ = START.set(Instant::now());
    record("variant", "pp-ui map viewer");
    record("main_start_unix_ms", &unix_ms().to_string());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("Purple Pen (map viewer)"),
        ..Default::default()
    };
    eframe::run_native("Purple Pen map viewer", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
