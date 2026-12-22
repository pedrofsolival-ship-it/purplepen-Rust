//! The files for Livelox: what is written for the sample event, the files that would be replaced, the event without map
//! and the command of the menu with its dialog.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Pos2, RawInput, Rect, vec2};
use pp_app::app::PurplePenApp;
use pp_app::dialogos::{RespostaAutomatica, ServicoDialogos};
use pp_app::menus::{Entrada, MENU_PRINCIPAL};
use pp_app::servicos::{Configuracao, Tema, servicos};
use pp_app_core::dialogs::CreateLiveloxDialogViewModel;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::dialog_settings::LiveloxCreationSettings;
use pp_core::export_driver::ExportController;
use pp_core::export_livelox::default_resolution;
use pp_core::geometry::PointF;
use pp_core::progress::{NoProgress, ProgressSink};
use pp_core::services::DialogService;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn iniciar() -> Configuracao {
    static INICIO: Once = Once::new();
    let pasta = std::env::temp_dir().join(format!("pp-app-testes-livelox-{}", std::process::id()));
    let cfg = Configuracao {
        pasta_fontes: raiz().join("assets/fonts"),
        ficheiro_definicoes: pasta.join("PurplePenSettings.json"),
        pasta_programa: pasta.join("programa"),
    };
    INICIO.call_once(|| {
        std::fs::create_dir_all(&pasta).unwrap();
        cfg.iniciar().unwrap();
    });
    cfg
}

/// A copy of the sample event, with its map, in a new folder.
fn evento(nome: &str) -> PathBuf {
    iniciar();
    let pasta = std::env::temp_dir().join(format!("pp-livelox-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    std::fs::create_dir_all(&pasta).unwrap();
    for f in ["Sample Event.ppen", "SampleMap.ocd"] {
        std::fs::copy(raiz().join("assets/Samples").join(f), pasta.join(f)).unwrap();
    }
    pasta.join("Sample Event.ppen")
}

fn abrir(evento: &Path) -> ExportController {
    let mut c = ExportController::new(pp_app::servicos::servicos_mapa(), "pt-PT").unwrap();
    c.load_initial_file(&evento.to_string_lossy()).unwrap();
    c
}

fn definicoes(c: &ExportController) -> LiveloxCreationSettings {
    LiveloxCreationSettings {
        file_directory: true,
        file_base_name: "Prova".to_string(),
        resolution: default_resolution(c.map_display().map_scale()),
        ..Default::default()
    }
}

fn pdf() -> Arc<pp_pdf::writer::PdfWriter> {
    Arc::new(pp_pdf::writer::PdfWriter)
}

/// The width and the height in the header of a PNG file.
fn tamanho_png(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let ler = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap());
    (ler(16), ler(20))
}

/// The files created in the folder of the event, sorted.
fn criados(evento: &Path) -> Vec<String> {
    let mut nomes: Vec<String> = std::fs::read_dir(evento.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("Prova"))
        .collect();
    nomes.sort();
    nomes
}

#[test]
fn cria_o_mapa_os_percursos_e_um_pdf_por_percurso() {
    let evento = evento("ficheiros");
    let c = abrir(&evento);
    let d = definicoes(&c);
    assert!(c.overwriting_livelox_files(&d, pdf()).unwrap().is_empty());
    c.create_livelox_files(&d, pdf(), &mut NoProgress).unwrap();

    let nomes = criados(&evento);
    let percursos = c.event_db().all_course_ids().len();
    assert!(percursos > 1);
    assert_eq!(nomes.iter().filter(|n| n.ends_with(".pdf")).count(), percursos, "{nomes:?}");
    assert!(nomes.contains(&"Prova.png".to_string()) && nomes.contains(&"Prova.xml".to_string()));
    assert_eq!(nomes.contains(&"Prova.pgw".to_string()), c.bitmap_files_can_create_world_file());

    // What is announced is what is written.
    let mut anunciados: Vec<String> = c
        .overwriting_livelox_files(&d, pdf())
        .unwrap()
        .iter()
        .map(|f| Path::new(f).file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    anunciados.sort();
    assert_eq!(anunciados, nomes);

    // The image has the pixels per metre asked for.
    let ler = |n: &str| std::fs::read(evento.parent().unwrap().join(n)).unwrap();
    let (largura, altura) = tamanho_png(&ler("Prova.png"));
    let limites = c.map_display().map_bounds();
    let pixeis = |mm: f32| f64::from(mm) / 1000.0 * f64::from(c.map_display().map_scale()) * d.resolution;
    assert!((f64::from(largura) - pixeis(limites.width)).abs() <= 1.0, "{largura}");
    assert!((f64::from(altura) - pixeis(limites.height)).abs() <= 1.0, "{altura}");

    let xml = String::from_utf8(ler("Prova.xml")).unwrap();
    assert!(xml.contains("iofVersion=\"3.0\"") && xml.contains("<Course>"), "{}", &xml[..300]);
    for n in nomes.iter().filter(|n| n.ends_with(".pdf")) {
        assert!(ler(n).starts_with(b"%PDF"), "{n}");
    }
}

/// The image serves all the courses: neither the active course nor the crop of its map may show.
#[test]
fn a_imagem_nao_tem_o_percurso_ativo_nem_o_recorte() {
    let evento = evento("imagem");
    let ler = || std::fs::read(evento.parent().unwrap().join("Prova.png")).unwrap();
    let mut c = abrir(&evento);
    let d = definicoes(&c);
    c.create_livelox_files(&d, pdf(), &mut NoProgress).unwrap();
    let antes = ler();
    let l = c.map_display().map_bounds();
    let canto = |x: f32, y: f32| PointF::new(l.x + l.width * x, l.y + l.height * y);
    c.map_display_mut().set_map_crop(Some(vec![canto(0.4, 0.4), canto(0.6, 0.4), canto(0.5, 0.6)]));
    c.create_livelox_files(&d, pdf(), &mut NoProgress).unwrap();
    assert!(ler() == antes, "the crop shows in the image");
}

/// Records the progress and cancels at one of its updates.
struct Registo(Vec<f64>, usize);

impl ProgressSink for Registo {
    fn show(&mut self, _known_duration: bool) {}
    fn update(&mut self, _info: &str, fraction_done: f64) -> bool {
        self.0.push(fraction_done);
        self.0.len() == self.1
    }
    fn end(&mut self) {}
}

#[test]
fn o_progresso_avanca_e_pode_ser_cancelado() {
    let evento = evento("progresso");
    let c = abrir(&evento);
    let d = definicoes(&c);
    let mut r = Registo(Vec::new(), usize::MAX);
    c.create_livelox_files(&d, pdf(), &mut r).unwrap();
    assert!(r.0.len() > 3 && r.0.is_sorted() && r.0.iter().all(|f| (0.0..1.0).contains(f)), "{:?}", r.0);

    for f in criados(&evento) {
        std::fs::remove_file(evento.parent().unwrap().join(f)).unwrap();
    }
    // Cancelled before the first PDF file: the image and the XML stay.
    let erro = c.create_livelox_files(&d, pdf(), &mut Registo(Vec::new(), 3)).unwrap_err();
    assert!(erro.is_cancelled());
    assert!(criados(&evento).iter().all(|n| !n.ends_with(".pdf")), "{:?}", criados(&evento));
}

#[test]
fn sem_mapa_diz_o_que_falta_e_nao_cria_nada() {
    let evento = evento("sem-mapa");
    let mut c = abrir(&evento);
    c.map_display_mut().set_map_file(pp_core::event_db::MapType::None, "").unwrap();
    let erro = c.create_livelox_files(&definicoes(&c), pdf(), &mut NoProgress).unwrap_err();
    assert!(erro.message().contains(pp_core::misc_text::LIVELOX_NEEDS_MAP()), "{}", erro.message());
    assert!(criados(&evento).is_empty());
}

/// The command, from the menu to the files, with the dialog answered.
#[test]
fn o_comando_do_menu_mostra_o_dialogo_e_cria_os_ficheiros() {
    fn tem(entradas: &[Entrada]) -> bool {
        entradas.iter().any(|e| match e {
            Entrada::Item(i) => i.comando == "CreateLiveloxFilesCommand",
            Entrada::Sub { filhos, .. } => tem(filhos),
            _ => false,
        })
    }
    assert!(tem(MENU_PRINCIPAL));

    let evento = evento("comando");
    let dialogos = Arc::new(ServicoDialogos::new());
    dialogos.cancelar_restantes(true);
    dialogos.responder_automaticamente(RespostaAutomatica {
        nome: "CreateLiveloxDialogViewModel",
        ok: true,
        editar: Box::new(|vm| {
            let vm = vm.downcast_mut::<CreateLiveloxDialogViewModel>().unwrap();
            assert_eq!(vm.file_base_name, "Sample Event-Livelox");
            assert!(vm.output.use_file_directory && vm.can_create());
            vm.file_base_name = "Prova".to_string();
        }),
    });
    let mut vm = MainWindowViewModel::new(servicos(&dialogos, &Arc::new(Tema::guardado())), "pt-PT").unwrap();
    assert!(vm.controller().unwrap().lock().unwrap().load_initial_file(&evento.to_string_lossy(), false));
    vm.execute_command("CreateLiveloxFilesCommand", None).unwrap();
    assert_eq!(dialogos.respostas_por_usar(), 0);
    assert!(criados(&evento).contains(&"Prova.png".to_string()));
}

#[test]
fn o_nome_tem_de_servir_para_um_ficheiro() {
    let vm = |nome: &str| CreateLiveloxDialogViewModel { file_base_name: nome.to_string(), ..Default::default() };
    assert!(vm("Prova 1").can_create());
    for mau in ["", "  ", "a/b", "a\\b", "a:b", "a*"] {
        assert!(!vm(mau).can_create(), "{mau:?}");
    }
}

/// The dialog is drawn with its controls, and Create closes it.
#[test]
fn o_dialogo_desenha_os_controlos_e_cria() {
    let cfg = iniciar();
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    pp_ui::controlos::observar(&ctx, true);
    let mut app = PurplePenApp::new(&ctx, cfg, None);
    let servico = Arc::clone(&app.dialogos);
    let fio = std::thread::spawn(move || {
        let mut vm = CreateLiveloxDialogViewModel::default();
        vm.set_settings(&LiveloxCreationSettings {
            file_directory: true,
            file_base_name: "Prova".to_string(),
            resolution: 0.75,
            ..Default::default()
        });
        (servico.show_dialog(&mut vm), vm)
    });
    let mut quadro = |eventos| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.frame(ui)).textures_delta.clear();
    };
    let t0 = Instant::now();
    let mut visto = false;
    while !fio.is_finished() {
        assert!(t0.elapsed() < Duration::from_secs(60), "the dialog did not close");
        quadro(Vec::new());
        if let Some(r) = pp_ui::controlos::rect_de(&ctx, "Create") {
            assert!(pp_ui::controlos::rect_de(&ctx, "campo:fileNameTextBox").is_some());
            visto = true;
            let botao = |pressed| egui::Event::PointerButton {
                pos: r.center(),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            quadro(vec![egui::Event::PointerMoved(r.center())]);
            quadro(vec![botao(true)]);
            quadro(vec![botao(false)]);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let (ok, vm) = fio.join().unwrap();
    assert!(ok && visto);
    assert_eq!(vm.settings().resolution, 0.75);
}
