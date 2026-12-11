//! The recovery of the unsaved work after a failure (`RecoveryManager`): the copy written before the crash dialog is
//! loaded by the restarted program as the original file, with unsaved changes and the same content, and is then
//! deleted; an event without unsaved changes gives no copy.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app::app::{self, CULTURA, PurplePenApp};
use pp_app::recuperacao::{self, Opcoes};
use pp_app::servicos::{self, Configuracao};
use pp_app_core::dialogs::InitialScreenAction;
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use std::path::{Path, PathBuf};

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A fresh folder of the test with a copy of the sample event and its map.
fn pasta(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("pp-app-recuperacao-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(p.join("evento")).unwrap();
    for f in std::fs::read_dir(raiz().join("assets/Samples")).unwrap().flatten() {
        if f.file_type().unwrap().is_file() {
            std::fs::copy(f.path(), p.join("evento").join(f.file_name())).unwrap();
        }
    }
    p
}

fn vm(p: &Path) -> MainWindowViewModel {
    let cfg = Configuracao {
        pasta_fontes: raiz().join("assets/fonts"),
        ficheiro_definicoes: p.join("PurplePenSettings.json"),
        pasta_programa: p.join("programa"),
    };
    cfg.iniciar().unwrap();
    let app = PurplePenApp::new(&egui::Context::default(), cfg, None);
    MainWindowViewModel::new(servicos::servicos(&app.dialogos, &app.tema), CULTURA).unwrap()
}

#[test]
fn a_copia_e_carregada_como_o_original_com_alteracoes_e_depois_apagada() {
    let p = pasta("ciclo");
    let raiz_copias = p.join("Recovery");
    let original = p.join("evento/Sample Event.ppen").to_string_lossy().into_owned();

    // The first process: the event, changed and not saved.
    let mut antes = vm(&p);
    app::carregar(&mut antes, InitialScreenAction::OpenFile(original.clone()));
    let shared = antes.controller().cloned().unwrap();
    let (copia, conteudo) = {
        let mut c = lock_controller(&shared);
        assert!(recuperacao::gravar_copia(&c, &raiz_copias).is_none(), "no unsaved work, no copy");
        c.set_description_language("de").unwrap();
        assert!(c.is_dirty());
        let copia = recuperacao::gravar_copia(&c, &raiz_copias).expect("a copy of the unsaved work");
        // The event in memory still points at the original file.
        assert_eq!(c.file_name(), Some(pp_core::util::get_full_path(&original).as_str()));
        (copia, c.event_db().save_to_bytes(&original).unwrap())
    };
    assert_eq!(copia.ficheiro.file_name().unwrap(), "Sample Event.ppen", "the copy keeps the name of the file");
    assert_eq!(copia.pasta.parent(), Some(raiz_copias.as_path()));
    assert!(copia.ficheiro.is_file());
    // The original file was not touched.
    assert_eq!(
        std::fs::read(&original).unwrap(),
        std::fs::read(raiz().join("assets/Samples/Sample Event.ppen")).unwrap()
    );

    // The restart: the arguments of the new process.
    let args = recuperacao::argumentos_de_reinicio(Some(&copia.original), Some(&copia));
    let opcoes = Opcoes::ler(args.iter().cloned().map(|a| a.into_string().unwrap()));
    let (Some(ficheiro), Some(rec)) = (opcoes.ficheiro, opcoes.recuperacao) else { panic!("{args:?}") };

    // The second process: the copy, presented as the original, with unsaved changes and the same content. The
    // folder of the copy is only deleted when it is under the root of the program, which the test cannot change
    // (`PP_RECUPERACAO` would affect the other tests), so the deletion is checked by hand below.
    let mut depois = vm(&p);
    app::carregar(&mut depois, InitialScreenAction::OpenRecovery { recovery: rec.clone(), original: ficheiro });
    {
        let c = lock_controller(depois.controller().unwrap());
        assert_eq!(c.file_name(), Some(pp_core::util::get_full_path(&original).as_str()));
        assert!(c.is_dirty(), "the recovered work is not saved yet");
        assert_eq!(c.event_db().save_to_bytes(&original).unwrap(), conteudo, "the same event");
    }
    recuperacao::limpar_depois_de_carregar(&rec, &raiz_copias);
    assert!(!copia.pasta.exists(), "the copy has done its job");
    let _ = std::fs::remove_dir_all(&p);
}

#[test]
fn descartar_apaga_a_copia() {
    let p = pasta("descartar");
    let raiz_copias = p.join("Recovery");
    let original = p.join("evento/Sample Event.ppen").to_string_lossy().into_owned();
    let mut v = vm(&p);
    app::carregar(&mut v, InitialScreenAction::OpenFile(original));
    let mut c = lock_controller(v.controller().unwrap());
    c.set_description_language("de").unwrap();
    let copia = recuperacao::gravar_copia(&c, &raiz_copias).unwrap();
    recuperacao::descartar(Some(&copia));
    assert!(!copia.pasta.exists());
    drop(c);
    let _ = std::fs::remove_dir_all(&p);
}
