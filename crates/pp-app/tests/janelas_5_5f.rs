//! The contract of batch 5.5f, without window: for each dialog of the batch (About, License, Switch Language, Update
//! Available, Crash and Error Details), the view is drawn by the program (egui context without window), its controls are
//! used with clicks and keys, and the view model that the caller gets back is checked. The buttons that open a web page
//! ("Credits", the link of the license, the help button) are not clicked: they would start the browser of the system.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use egui::{Event, Key, Modifiers, OutputCommand, PointerButton, Pos2, RawInput, Rect, vec2};
use pp_app::app::PurplePenApp;
use pp_app::servicos::Configuracao;
use pp_app_core::dialogs::*;
use pp_core::services::DialogService;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

fn raiz() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

static INICIO: Once = Once::new();

fn iniciar() -> Configuracao {
    let pasta = std::env::temp_dir().join("pp-app-testes-5-5f");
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

/// An input of the test.
enum Acao {
    Clique(String),
    Tecla(Key),
}

/// The program in an egui context without window.
struct Corredor {
    ctx: egui::Context,
    app: PurplePenApp,
    /// The texts that the views copied to the clipboard (`Context::copy_text`).
    copiados: Vec<String>,
    /// The last click or key of the test, which `terminar` repeats if the dialog does not close (batch 5.7-2c, M8: an
    /// input that arrives in a frame that does not take it is lost, and only under a heavy load; each repetition is
    /// counted and reported, never silent).
    ultima: Option<Acao>,
    /// How many times an input had to be repeated (see `Drop`).
    repeticoes: usize,
}

impl Corredor {
    fn novo() -> Corredor {
        let cfg = iniciar();
        let ctx = egui::Context::default();
        pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
        pp_ui::controlos::observar(&ctx, true);
        let app = PurplePenApp::new(&ctx, cfg, None);
        Corredor { ctx, app, copiados: Vec::new(), ultima: None, repeticoes: 0 }
    }

    fn imagem(&mut self, eventos: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))),
            events: eventos,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut saida = self.ctx.run_ui(input, |ui| app.frame(ui));
        for comando in &saida.platform_output.commands {
            if let OutputCommand::CopyText(texto) = comando {
                self.copiados.push(texto.clone());
            }
        }
        saida.textures_delta.clear();
    }

    /// Opens a dialog on another thread (as a command of the worker does) and draws until the program shows it.
    fn abrir<T: Send + 'static>(&mut self, vm: T) -> JoinHandle<(bool, T)> {
        let servico = Arc::clone(&self.app.dialogos);
        let h = std::thread::spawn(move || {
            let mut vm = vm;
            let ok = servico.show_dialog(&mut vm);
            (ok, vm)
        });
        let t0 = Instant::now();
        while !self.app.dialogos.ha_pedido() {
            assert!(t0.elapsed() < Duration::from_secs(20), "the dialog was not requested");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.imagem(Vec::new());
        self.imagem(Vec::new());
        h
    }

    /// Draws until the dialog answers (the view model comes back with the answer).
    fn terminar<T>(&mut self, h: JoinHandle<(bool, T)>) -> (bool, T) {
        let t0 = Instant::now();
        let mut quadros = 0;
        while !h.is_finished() {
            assert!(
                t0.elapsed() < Duration::from_secs(60),
                "the dialog did not close: {:?}",
                self.app.dialogos.nomes_pendentes()
            );
            self.imagem(Vec::new());
            std::thread::sleep(Duration::from_millis(5));
            quadros += 1;
            if quadros % 40 == 0 {
                self.repetir();
            }
        }
        h.join().unwrap()
    }

    /// Draws until a condition holds (the helper threads need frames to bring their answers back).
    fn esperar(&mut self, mensagem: &str, condicao: impl Fn(&Corredor) -> bool) {
        let t0 = Instant::now();
        while !condicao(self) {
            assert!(t0.elapsed() < Duration::from_secs(60), "{mensagem}");
            self.imagem(Vec::new());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Draws until the dialog of a view model type is the one that waits (the top of the stack of the modal dialogs).
    fn esperar_dialogo(&mut self, nome: &'static str) {
        self.esperar(nome, |r| r.app.dialogos.nomes_pendentes().last() == Some(&nome));
        self.imagem(Vec::new());
        self.imagem(Vec::new());
    }

    fn rect(&self, texto: &str) -> Rect {
        pp_ui::controlos::rect_de(&self.ctx, texto).unwrap_or_else(|| panic!("no enabled control \"{texto}\""))
    }

    fn existe(&self, texto: &str) -> bool {
        pp_ui::controlos::rect_de(&self.ctx, texto).is_some()
    }

    fn clicar_ponto(&mut self, p: Pos2) {
        self.imagem(vec![Event::PointerMoved(p)]);
        let botao = |pressed| Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.imagem(vec![botao(true)]);
        self.imagem(vec![botao(false)]);
        self.imagem(Vec::new());
    }

    fn clicar(&mut self, texto: &str) {
        self.ultima = Some(Acao::Clique(texto.to_string()));
        self.esperar_controlo(texto);
        let p = self.rect(texto).center();
        self.clicar_ponto(p);
    }

    /// Draws until the control is drawn and enabled in the last frame (the recorded rectangle is forgotten before each
    /// frame), then two more frames, so that the input does not arrive in a frame that is still sizing the dialog or
    /// while the control is disabled (batch 5.7-2c, M8).
    fn esperar_controlo(&mut self, texto: &str) {
        let t0 = Instant::now();
        loop {
            pp_ui::controlos::esquecer_rect(&self.ctx, texto);
            self.imagem(Vec::new());
            if self.existe(texto) {
                break;
            }
            assert!(t0.elapsed() < Duration::from_secs(60), "the control \"{texto}\" is not drawn and enabled");
            std::thread::sleep(Duration::from_millis(10));
        }
        self.imagem(Vec::new());
        self.imagem(Vec::new());
    }

    /// Repeats the last click or key and counts it (see `ultima`); a control that is not drawn and enabled is not clicked.
    fn repetir(&mut self) {
        match self.ultima.take() {
            Some(Acao::Clique(texto)) if self.existe(&texto) => {
                self.repeticoes += 1;
                self.clicar(&texto);
            }
            Some(Acao::Tecla(key)) => {
                self.repeticoes += 1;
                self.tecla(key);
            }
            outra => self.ultima = outra,
        }
    }

    /// Replaces the text of a text field (`campo:<salt>`).
    fn digitar(&mut self, campo: &str, texto: &str) {
        self.clicar(campo);
        let tecla =
            |key, modifiers| Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers };
        self.imagem(vec![tecla(Key::A, Modifiers::COMMAND)]);
        self.imagem(vec![Event::Text(texto.to_string())]);
        self.imagem(Vec::new());
    }

    fn tecla(&mut self, key: Key) {
        self.ultima = Some(Acao::Tecla(key));
        self.imagem(Vec::new());
        self.imagem(Vec::new());
        let evento =
            |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE };
        self.imagem(vec![evento(true)]);
        self.imagem(vec![evento(false)]);
        self.imagem(Vec::new());
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// About and License
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn sobre_mostra_os_botoes_abre_a_licenca_por_cima_e_fecha_com_ok() {
    let mut r = Corredor::novo();
    let vm = AboutDialogViewModel::default();
    let h = r.abrir(vm.clone());
    assert!(r.existe("View Full License") && r.existe("Credits") && r.existe("OK"));
    // "View Full License" opens the license dialog on top of this one; the About dialog waits under it.
    r.clicar("View Full License");
    r.esperar_dialogo("LicenseDialogViewModel");
    assert_eq!(r.app.dialogos.nomes_pendentes(), vec!["AboutDialogViewModel", "LicenseDialogViewModel"]);
    assert!(r.existe("campo:licenseTextBox"), "the license is shown in a text box");
    r.clicar("OK");
    r.esperar("the license dialog closes", |r| r.app.dialogos.nomes_pendentes() == vec!["AboutDialogViewModel"]);
    // Back in the About dialog, the button works again and OK closes it.
    r.esperar("the About dialog is free again", |r| r.existe("OK"));
    r.clicar("OK");
    let (ok, devolvido) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm, devolvido);
}

#[test]
fn sobre_fecha_com_enter() {
    let mut r = Corredor::novo();
    let h = r.abrir(AboutDialogViewModel::default());
    r.tecla(Key::Enter);
    assert!(r.terminar(h).0);
}

/// Batch 5.7-2b (the Esc lost of M8, batch 5.7-2c): the Enter that closes a dialog over the initial screen does not
/// also choose OK on the screen. Before, it opened "Open an existing event" (a file dialog, on a helper thread): the
/// next Esc of the test went to that file dialog, when it came first, and the update dialog waited.
#[test]
fn o_enter_de_um_dialogo_nao_chega_ao_ecra_inicial() {
    let mut r = Corredor::novo();
    let h = r.abrir(AboutDialogViewModel::default());
    r.tecla(Key::Enter);
    assert!(r.terminar(h).0);
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(1) {
        r.imagem(Vec::new());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(r.app.dialogos.nomes_pendentes().is_empty(), "{:?}", r.app.dialogos.nomes_pendentes());
}

#[test]
fn licenca_fecha_com_ok_ou_enter() {
    let mut r = Corredor::novo();
    let vm = LicenseDialogViewModel::default();
    let h = r.abrir(vm.clone());
    assert!(r.existe("campo:licenseTextBox") && r.existe("ligacao:bsdLicenseLinkLabel"));
    r.clicar("OK");
    let (ok, devolvido) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm, devolvido, "the license is read-only");
    let h = r.abrir(LicenseDialogViewModel::default());
    r.tecla(Key::Enter);
    assert!(r.terminar(h).0);
}

// ---------------------------------------------------------------------------------------------------------------------
// Switch Language
// ---------------------------------------------------------------------------------------------------------------------

fn idiomas() -> SwitchLanguageDialogViewModel {
    SwitchLanguageDialogViewModel::new(
        "en",
        vec![
            LanguageItem::new("de", "Deutsch"),
            LanguageItem::new("en", "English"),
            LanguageItem::new("pt-PT", "Portugues"),
        ],
    )
}

#[test]
fn idioma_escolhe_um_item_da_lista_e_confirma_com_ok() {
    let mut r = Corredor::novo();
    let vm = idiomas();
    assert_eq!(vm.selected_language.as_deref(), Some("en"));
    let h = r.abrir(vm);
    assert!(r.existe("Deutsch") && r.existe("English") && r.existe("Portugues"), "the languages are listed");
    r.clicar("Portugues");
    r.clicar("OK");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.selected_language.as_deref(), Some("pt-PT"));
}

#[test]
fn idioma_cancelar_e_esc_nao_confirmam_e_enter_confirma_o_atual() {
    let mut r = Corredor::novo();
    let h = r.abrir(idiomas());
    r.clicar("Deutsch");
    r.clicar("Cancel");
    assert!(!r.terminar(h).0);
    let h = r.abrir(idiomas());
    r.tecla(Key::Escape);
    assert!(!r.terminar(h).0);
    let h = r.abrir(idiomas());
    r.tecla(Key::Enter);
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.selected_language.as_deref(), Some("en"), "Enter chooses the language that was selected");
}

#[test]
fn idioma_duplo_clique_escolhe_o_item() {
    let mut r = Corredor::novo();
    let h = r.abrir(idiomas());
    let p = r.rect("Deutsch").center();
    r.imagem(vec![Event::PointerMoved(p)]);
    let botao =
        |pressed| Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for _ in 0..2 {
        r.imagem(vec![botao(true)]);
        r.imagem(vec![botao(false)]);
    }
    r.imagem(Vec::new());
    let (ok, vm) = r.terminar(h);
    assert!(ok, "a double click is OK (LanguageListBox_DoubleTapped)");
    assert_eq!(vm.selected_language.as_deref(), Some("de"));
}

// ---------------------------------------------------------------------------------------------------------------------
// Update Available
// ---------------------------------------------------------------------------------------------------------------------

fn atualizacao(descarregavel: bool, a_descarregar: bool) -> UpdateAvailableDialogViewModel {
    let mut vm = UpdateAvailableDialogViewModel::default();
    vm.message = "Version 4.1.0 of Purple Pen is now available. (You are currently running version 4.0.0.)".to_string();
    vm.release_message = "Fixes the printing of the punch cards.".to_string();
    vm.has_downloadable_file = descarregavel;
    vm.is_downloading = a_descarregar;
    vm.status_text = "Downloading...".to_string();
    vm
}

#[test]
fn atualizacao_a_perguntar_descarregar_levanta_o_pedido_e_adiar_nao() {
    let mut r = Corredor::novo();
    let h = r.abrir(atualizacao(true, false));
    assert!(r.existe("Remind Me Later") && r.existe("Download and Install"));
    assert!(!r.existe("Cancel"), "the button of the downloading phase is not shown");
    r.clicar("Download and Install");
    let (ok, mut vm) = r.terminar(h);
    assert!(ok);
    assert!(vm.take_download_requested(), "DownloadRequested was raised for the caller");
    let h = r.abrir(atualizacao(true, false));
    r.clicar("Remind Me Later");
    let (ok, mut vm) = r.terminar(h);
    assert!(!ok);
    assert!(!vm.take_download_requested());
    // Enter is the default button (Download) and Esc is Remind Me Later.
    let h = r.abrir(atualizacao(true, false));
    r.tecla(Key::Enter);
    let (ok, mut vm) = r.terminar(h);
    assert!(ok && vm.take_download_requested());
    let h = r.abrir(atualizacao(true, false));
    r.tecla(Key::Escape);
    assert!(!r.terminar(h).0);
}

#[test]
fn atualizacao_so_com_mensagem_tem_um_botao_ok_que_fecha() {
    let mut r = Corredor::novo();
    let h = r.abrir(atualizacao(false, false));
    assert!(r.existe("OK"));
    assert!(!r.existe("Remind Me Later") && !r.existe("Download and Install") && !r.existe("Cancel"));
    assert!(r.existe("campo:releaseMessageLabel"), "the release notes are in a box");
    r.clicar("OK");
    let (ok, vm) = r.terminar(h);
    assert!(!ok, "OK is the cancel button of the dialog (RemindLaterButton_Click closes with false)");
    assert!(vm.is_message_only());
}

#[test]
fn atualizacao_a_descarregar_mostra_a_barra_e_so_cancelar() {
    let mut r = Corredor::novo();
    let h = r.abrir(atualizacao(true, true));
    assert!(r.existe("Cancel"));
    assert!(!r.existe("Remind Me Later") && !r.existe("Download and Install"));
    r.clicar("Cancel");
    assert!(!r.terminar(h).0);
}

// ---------------------------------------------------------------------------------------------------------------------
// Crash and Error Details
// ---------------------------------------------------------------------------------------------------------------------

const ERRO: &str =
    "System.DivideByZeroException: Attempted to divide by zero.\n   at PurplePen.MainFrame.TriggerCrash()";

#[test]
fn falha_continuar_envia_so_com_a_caixa_marcada_e_guarda_a_descricao() {
    let mut r = Corredor::novo();
    let h = r.abrir(CrashDialogViewModel::new(ERRO, true, true));
    assert!(r.existe("Continue Working") && r.existe("Restart") && r.existe("View Error Details..."));
    r.digitar("campo:descriptionTextBox", "I pressed Delete");
    r.clicar("Continue Working");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.result, CrashDialogResult::Continue);
    assert_eq!(vm.user_description, "I pressed Delete");
    assert!(vm.send_error_report);
    // Clearing the box: the description fades out and nothing is sent.
    let h = r.abrir(CrashDialogViewModel::new(ERRO, true, false));
    r.clicar("Send error report");
    r.clicar("Continue Working");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert!(!vm.send_error_report);
    assert_eq!(vm.result, CrashDialogResult::ContinueWithoutSending);
}

#[test]
fn falha_reiniciar_devolve_o_resultado_reiniciar() {
    let mut r = Corredor::novo();
    let h = r.abrir(CrashDialogViewModel::new(ERRO, true, true));
    r.clicar("Restart");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.result, CrashDialogResult::Restart);
    assert!(vm.send_error_report && vm.has_recoverable_changes);
}

#[test]
fn falha_fatal_esconde_continuar_e_enter_reinicia() {
    let mut r = Corredor::novo();
    let mut vm = CrashDialogViewModel::new(ERRO, false, false);
    vm.send_error_report = false; // so that the description box (which keeps Enter for itself) has no focus
    let h = r.abrir(vm);
    assert!(!r.existe("Continue Working"), "the program cannot continue");
    assert!(r.existe("Restart"));
    r.tecla(Key::Enter);
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.result, CrashDialogResult::Restart, "Restart is the default button when the program cannot continue");
}

#[test]
fn falha_fechada_sem_escolha_nao_envia_nada() {
    let mut r = Corredor::novo();
    let h = r.abrir(CrashDialogViewModel::new(ERRO, true, false));
    r.tecla(Key::Escape);
    let (ok, vm) = r.terminar(h);
    assert!(!ok);
    assert_eq!(vm.result, CrashDialogResult::ContinueWithoutSending);
}

#[test]
fn falha_ver_detalhes_abre_o_dialogo_dos_detalhes_por_cima() {
    let mut r = Corredor::novo();
    let h = r.abrir(CrashDialogViewModel::new(ERRO, true, false));
    r.clicar("View Error Details...");
    r.esperar_dialogo("ErrorDetailsDialogViewModel");
    assert_eq!(r.app.dialogos.nomes_pendentes(), vec!["CrashDialogViewModel", "ErrorDetailsDialogViewModel"]);
    r.clicar("Close");
    r.esperar("the details dialog closes", |r| r.app.dialogos.nomes_pendentes() == vec!["CrashDialogViewModel"]);
    r.esperar("the crash dialog is free again", |r| r.existe("Restart"));
    r.clicar("Restart");
    let (ok, vm) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm.exception_text(), ERRO);
}

#[test]
fn detalhes_do_erro_copia_o_texto_e_fecha_com_close() {
    let mut r = Corredor::novo();
    let vm = ErrorDetailsDialogViewModel::new(ERRO);
    let h = r.abrir(vm.clone());
    assert!(r.existe("campo:exceptionTextBox"));
    r.clicar("Copy to Clipboard");
    assert_eq!(r.copiados, vec![ERRO.to_string()], "the whole text of the error is copied");
    assert!(!h.is_finished(), "copying does not close the dialog");
    r.clicar("Close");
    let (ok, devolvido) = r.terminar(h);
    assert!(ok);
    assert_eq!(vm, devolvido, "the text is read-only");
}

// ---------------------------------------------------------------------------------------------------------------------
// The views are registered
// ---------------------------------------------------------------------------------------------------------------------

#[test]
fn as_seis_vistas_do_lote_estao_registadas_e_nenhuma_usa_a_janela_provisoria() {
    use pp_app::dialogos::TIPOS;
    let _ = iniciar();
    let ctx = egui::Context::default();
    pp_ui::aplicar(&ctx, pp_ui::Modo::Claro);
    let servico = Arc::new(pp_app::dialogos::ServicoDialogos::new());
    let mut vms: Vec<(&str, Box<dyn std::any::Any>)> = vec![
        ("AboutDialogViewModel", Box::new(AboutDialogViewModel::default())),
        ("LicenseDialogViewModel", Box::new(LicenseDialogViewModel::default())),
        ("SwitchLanguageDialogViewModel", Box::new(idiomas())),
        ("UpdateAvailableDialogViewModel", Box::new(atualizacao(true, false))),
        ("CrashDialogViewModel", Box::new(CrashDialogViewModel::new(ERRO, true, true))),
        ("ErrorDetailsDialogViewModel", Box::new(ErrorDetailsDialogViewModel::new(ERRO))),
    ];
    for (nome, vm) in vms.iter_mut() {
        assert!(TIPOS.contains(nome), "{nome} is registered in the dialog service");
        let mut estado = pp_app::janelas::Estado::default();
        let input =
            RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 1000.0))), ..Default::default() };
        let mut resultado = None;
        let mut saida =
            ctx.run_ui(input, |ui| resultado = Some(pp_app::janelas::desenhar(ui, vm.as_mut(), &mut estado, &servico)));
        saida.textures_delta.clear();
        assert!(resultado.unwrap().is_some(), "{nome} has its own view (not the provisional window)");
    }
}

/// Batch 5.7-2c, M8: a repeated input is reported on the error output (one line per test, which `verificar.sh` can
/// count), and fails the test when `PP_SEM_REPETICOES=1` is set (an isolated run, without load, must not need any).
impl Drop for Corredor {
    fn drop(&mut self) {
        if self.repeticoes > 0 && !std::thread::panicking() {
            eprintln!("[M8] {} repeated input(s) in a test of janelas_5_5f", self.repeticoes);
            assert!(
                std::env::var_os("PP_SEM_REPETICOES").is_none(),
                "an input was repeated {} time(s) with PP_SEM_REPETICOES set",
                self.repeticoes
            );
        }
    }
}
