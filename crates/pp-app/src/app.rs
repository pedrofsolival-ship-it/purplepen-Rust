//! The application (`App.axaml.cs`, batch 5.5a): the initial screen or the main window, the dialogs, the theme and
//! the closing of the window.
//!
//! [`PurplePenApp::frame`] draws one frame in an egui `Ui`; the eframe program ([`crate::Programa`]) and the tests
//! (with `egui::Context::run_ui`, without window) call it. An event is opened by one function,
//! [`PurplePenApp::abrir`], for the command line (`StartWithCommandLineFile`) and for the initial screen (its
//! `OkCommand`): it creates the main window view model and its controller, and sends the loading to the worker,
//! since the controller may ask for a missing map file; when the loading fails, the initial screen comes back
//! (`ShowInitialScreenInstead`).

use crate::atualizacao::{self, Atualizacao};
use crate::dialogos::{AnfitriaoDialogos, ServicoDialogos};
use crate::ecra_inicial::{self, EcraInicial};
use crate::janela_principal::{self, JanelaPrincipal, Saida};
use crate::metricas::{self, Medicao};
use crate::nucleo::Repintar;
use crate::recuperacao::{self, Opcoes};
use crate::servicos::{self, Configuracao, Tema};
use egui::{Context, Ui, ViewportCommand};
use pp_app_core::dialogs::InitialScreenAction;
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use std::sync::Arc;
use std::time::Instant;

/// What the window shows.
pub enum Ecra {
    /// The initial screen.
    Inicial(Box<EcraInicial>),
    /// The main window.
    Principal(Box<JanelaPrincipal>),
}

/// The application.
pub struct PurplePenApp {
    /// The folders of the program.
    pub cfg: Configuracao,
    /// The dialog service, shared with the workers.
    pub dialogos: Arc<ServicoDialogos>,
    anfitriao: AnfitriaoDialogos,
    /// The theme service.
    pub tema: Arc<Tema>,
    /// The initial screen or the main window.
    pub ecra: Ecra,
    ctx: Context,
    medicao: Medicao,
    /// The program asked to close.
    pub fechar: bool,
    comando_inicial_enviado: bool,
    dialogo_inicial_enviado: bool,
    /// The automatic update from the GitHub releases.
    atualizacao: Atualizacao,
    verificacao_inicial_feita: bool,
}

/// Loads the event of an action (the end of `StartWithCommandLineFile` and of `InitialScreenViewModel.Ok`); runs on
/// the worker. When nothing was loaded, the initial screen is asked for.
pub fn carregar(vm: &mut MainWindowViewModel, acao: InitialScreenAction) {
    let Some(shared) = vm.controller().cloned() else { return };
    let inicio = Instant::now();
    let carregado = {
        let mut c = lock_controller(&shared);
        match &acao {
            InitialScreenAction::CreateNew(info) => c.initial_new_event(info),
            InitialScreenAction::OpenFile(f) => c.load_initial_file(f, true),
            InitialScreenAction::OpenSample(f) => c.load_initial_file(f, false),
            InitialScreenAction::OpenRecovery { recovery, original } => c.load_recovery_file(recovery, original),
            InitialScreenAction::None => false,
        }
    };
    // The recovered work is in memory now, with unsaved changes: the copy has done its job
    // (`CleanUpAfterSuccessfulLoad`).
    if carregado && let InitialScreenAction::OpenRecovery { recovery, .. } = &acao {
        recuperacao::limpar_depois_de_carregar(recovery, &recuperacao::pasta_raiz());
    }
    metricas::registar("event_load_ms", &format!("{:.1}", inicio.elapsed().as_secs_f64() * 1000.0));
    if !carregado {
        eprintln!("Purple Pen: the event could not be opened");
        vm.reload_initial_screen_requested = true;
    }
}

impl PurplePenApp {
    /// The application in a context: the main window with the file of the command line, or the initial screen.
    pub fn new(ctx: &Context, cfg: Configuracao, ficheiro: Option<String>) -> PurplePenApp {
        PurplePenApp::com_opcoes(ctx, cfg, Opcoes { ficheiro, recuperacao: None })
    }

    /// The application in a context, from the arguments of the program (`StartWithCommandLineFile`): the event of the
    /// command line, or the copy of the work kept by a failure presented as that event, or the initial screen.
    pub fn com_opcoes(ctx: &Context, cfg: Configuracao, opcoes: Opcoes) -> PurplePenApp {
        let dialogos = Arc::new(ServicoDialogos::new());
        let tema = Arc::new(Tema::guardado());
        let mut app = PurplePenApp {
            ecra: Ecra::Inicial(Box::new(EcraInicial::new(&cfg))),
            cfg,
            dialogos,
            anfitriao: AnfitriaoDialogos::default(),
            tema,
            ctx: ctx.clone(),
            medicao: Medicao::default(),
            fechar: false,
            comando_inicial_enviado: false,
            dialogo_inicial_enviado: false,
            atualizacao: Atualizacao::default(),
            verificacao_inicial_feita: false,
        };
        let repintar = app.repintar();
        app.dialogos.definir_repintar(Arc::clone(&repintar));
        servicos::Idioma::global().definir_repintar(Arc::clone(&repintar));
        app.tema.definir_repintar(repintar);
        match opcoes {
            Opcoes { ficheiro: Some(original), recuperacao: Some(recovery) } => {
                app.abrir(InitialScreenAction::OpenRecovery { recovery, original });
            }
            Opcoes { ficheiro: Some(f), recuperacao: None } => app.abrir(InitialScreenAction::OpenFile(f)),
            Opcoes { ficheiro: None, .. } => {}
        }
        app
    }

    fn repintar(&self) -> Repintar {
        let ctx = self.ctx.clone();
        Arc::new(move || ctx.request_repaint())
    }

    /// Opens the event of an action in a new main window (the single path of the command line and of the initial
    /// screen).
    pub fn abrir(&mut self, acao: InitialScreenAction) {
        let s = servicos::servicos(&self.dialogos, &self.tema);
        let mapa = s.map.clone();
        match MainWindowViewModel::new(s, &servicos::cultura()) {
            Ok(vm) => {
                let janela = JanelaPrincipal::new(vm, self.repintar(), mapa);
                janela.nucleo.enviar(Box::new(move |vm| carregar(vm, acao)));
                self.ecra = Ecra::Principal(Box::new(janela));
                self.ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
                self.ctx.send_viewport_cmd(ViewportCommand::InnerSize(janela_principal::TAMANHO));
            }
            Err(e) => eprintln!("Purple Pen: cannot create the main window: {e}"),
        }
    }

    /// Shows the initial screen instead of the main window.
    pub fn mostrar_ecra_inicial(&mut self) {
        self.ecra = Ecra::Inicial(Box::new(EcraInicial::new(&self.cfg)));
        self.ctx.send_viewport_cmd(ViewportCommand::Title(ecra_inicial::TITULO().to_string()));
        self.ctx.send_viewport_cmd(ViewportCommand::InnerSize(ecra_inicial::TAMANHO));
        self.ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
    }

    /// The interface side of the dialogs (for the tests).
    pub fn anfitriao(&self) -> &AnfitriaoDialogos {
        &self.anfitriao
    }

    /// The main window, if shown.
    pub fn janela(&self) -> Option<&JanelaPrincipal> {
        match &self.ecra {
            Ecra::Principal(j) => Some(j),
            Ecra::Inicial(_) => None,
        }
    }

    /// The main window, if shown.
    pub fn janela_mut(&mut self) -> Option<&mut JanelaPrincipal> {
        match &mut self.ecra {
            Ecra::Principal(j) => Some(j),
            Ecra::Inicial(_) => None,
        }
    }

    /// Draws one frame.
    pub fn frame(&mut self, ui: &mut Ui) {
        self.frame_com_pai(ui, None);
    }

    /// Draws one frame; `pai` is the window of the program, the parent of the file dialogs of the system.
    pub fn frame_com_pai(&mut self, ui: &mut Ui, pai: Option<&eframe::Frame>) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
        if servicos::Idioma::global().tomar_mudanca() {
            ctx.request_repaint(); // the texts are drawn from the tables of the current language at each frame
        }
        if let Some(escuro) = self.tema.tomar_mudanca() {
            let escuro = escuro.unwrap_or_else(|| ctx.system_theme() == Some(egui::Theme::Dark));
            pp_ui::aplicar(&ctx, if escuro { pp_ui::Modo::Escuro } else { pp_ui::Modo::Claro });
        }
        let modal = self.dialogos.ha_pedido() || self.dialogos.dono_desativado();
        let mut abrir = None;
        let mut saida = Saida::Nada;
        match &mut self.ecra {
            Ecra::Inicial(e) => {
                let mapa = servicos::servicos_mapa();
                abrir = e.desenhar(ui, &self.dialogos, &mapa);
            }
            Ecra::Principal(j) => {
                saida = j.desenhar(ui, modal);
                if self.medicao.imagem(&ctx, &mut j.mapa) {
                    saida = Saida::Fechar;
                    j.sair_confirmado = true;
                }
                // `PROTO_COMANDO` (captures of the gallery): a command of the main window once the map is sharp.
                if !self.comando_inicial_enviado
                    && j.mapa.stats().sharp
                    && let Some(info) =
                        crate::gancho("PROTO_COMANDO").and_then(|n| pp_app_core::main_window_commands::command_info(&n))
                {
                    self.comando_inicial_enviado = true;
                    // `PROTO_SEPARADOR` (captures of the gallery): the course tab to open before the command.
                    if let Some(i) = crate::gancho("PROTO_SEPARADOR").and_then(|t| t.parse::<i32>().ok()) {
                        j.nucleo.enviar(Box::new(move |vm| {
                            let _ = vm.set_selected_tab_index(i);
                        }));
                    }
                    j.comando(info.name, None);
                }
                // `PROTO_DIALOGO` (captures of the gallery): a dialog of the map with sample data, see [`crate::galeria`].
                if !self.dialogo_inicial_enviado
                    && j.mapa.stats().sharp
                    && let Some(nome) = crate::gancho("PROTO_DIALOGO")
                    && let Ok(vm) = j.nucleo.vm.try_lock()
                {
                    // (when the worker holds the view model the dialog waits for the next frame)
                    self.dialogo_inicial_enviado = true;
                    let controlador = vm.controller().cloned();
                    drop(vm);
                    crate::galeria::abrir(&nome, Arc::clone(&self.dialogos), controlador);
                }
                // The update: the automatic check once the map is sharp, the check of the menu, and the installation
                // of a downloaded installer by the worker (it closes the file, starts the installer and exits).
                if !self.verificacao_inicial_feita && j.mapa.stats().sharp {
                    self.verificacao_inicial_feita = true;
                    self.atualizacao.verificar(&self.dialogos, false);
                }
                if let Some(mut vm) = j.nucleo.tentar()
                    && vm.check_for_updates_requested
                {
                    vm.check_for_updates_requested = false;
                    drop(vm);
                    self.atualizacao.verificar(&self.dialogos, true);
                }
                if let Some(instalador) = self.atualizacao.instalador_pronto() {
                    let dialogos = Arc::clone(&self.dialogos);
                    j.nucleo.enviar(Box::new(move |vm| {
                        if vm.install_update(&instalador).is_err() {
                            crate::janelas::erro(&dialogos, atualizacao::instalacao_falhou(&instalador));
                        }
                    }));
                }
                if ctx.input(|i| i.viewport().close_requested()) && !j.sair_confirmado {
                    if j.nucleo.falhou() {
                        // The worker is lost (batch 5.7-2a): nothing could run ExitCommand, so the window closes.
                        eprintln!("Purple Pen: the worker thread was lost; the window closes without saving");
                        saida = Saida::Fechar;
                    } else {
                        // `MainWindow_Closing`: the window stays; ExitCommand asks whether to save.
                        ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                        if !modal {
                            j.comando("ExitCommand", None);
                        }
                    }
                }
            }
        }
        self.anfitriao.desenhar(&ctx, &self.dialogos, pai);
        // The tasks of the owned dialogs go to the worker, in order, before the idle update of a closed one.
        let tarefas = std::mem::take(&mut self.anfitriao.tarefas);
        if !tarefas.is_empty() {
            match self.janela() {
                Some(j) => tarefas.into_iter().for_each(|t| j.nucleo.enviar(t)),
                None => {
                    eprintln!("Purple Pen: {} task(s) of a dialog without a main window were dropped", tarefas.len())
                }
            }
        }
        if self.anfitriao.fechou_nao_modal
            && let Some(j) = self.janela()
        {
            j.nucleo.pedir_inatividade();
        }
        if let Some(acao) = abrir {
            self.abrir(acao);
        }
        match saida {
            Saida::Nada => {}
            Saida::Fechar => {
                if let Some(j) = self.janela_mut() {
                    j.sair_confirmado = true;
                }
                self.fechar = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Saida::EcraInicial => self.mostrar_ecra_inicial(),
        }
    }
}
