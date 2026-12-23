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
use crate::falhas::{self, Falha};
use crate::janela_principal::{self, JanelaPrincipal, Saida};
use crate::metricas::{self, Medicao};
use crate::nucleo::Repintar;
use crate::recuperacao::{self, Copia, Opcoes};
use crate::servicos::{self, Configuracao, Tema};
use egui::{Context, Pos2, Rect, Ui, Vec2, ViewportCommand, vec2};
use pp_app_core::dialogs::InitialScreenAction;
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use pp_core::misc_text;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The height, in points, left for the taskbar when the window is placed.
const BARRA_TAREFAS: f32 = 40.0;

/// The frames that fail one after the other before the program gives up its window.
pub const MAXIMO_QUADROS_FALHADOS: u32 = 3;

/// How long a window that can no longer be drawn waits for the copy of the unsaved work.
const ESPERA_DA_COPIA: Duration = Duration::from_secs(5);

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
    /// The window of the initial screen was made larger for a dialog (see `ajustar_ecra_inicial`).
    inicial_ampliado: bool,
    /// The last frames that failed, one after the other.
    quadros_falhados: u32,
    /// A failure of a frame that the worker has not received yet.
    falha_por_comunicar: Option<Falha>,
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
            inicial_ampliado: false,
            quadros_falhados: 0,
            falha_por_comunicar: None,
        };
        let repintar = app.repintar();
        app.dialogos.definir_repintar(Arc::clone(&repintar));
        servicos::Idioma::global().definir_repintar(Arc::clone(&repintar));
        app.tema.definir_repintar(repintar);
        // Ctrl+Plus and Ctrl+Minus are not keys of the program: egui would change the scale of the interface.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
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
                self.inicial_ampliado = false;
                self.ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(janela_principal::TAMANHO_MINIMO));
                self.ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
                self.redimensionar(janela_principal::TAMANHO);
            }
            Err(e) => eprintln!("Purple Pen: cannot create the main window: {e}"),
        }
    }

    /// Changes the size of the window around its center, inside the screen: the size alone changes from the top left
    /// corner, and the main window opened from the (centered) initial screen would end outside a small screen.
    fn redimensionar(&self, tamanho: Vec2) {
        let (monitor, exterior, interior) =
            self.ctx.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect, i.viewport().inner_rect));
        let (Some(monitor), Some(exterior), Some(interior)) = (monitor, exterior, interior) else {
            // (the window of a file of the command line is created with its size, in the center)
            self.ctx.send_viewport_cmd(ViewportCommand::InnerSize(tamanho));
            return;
        };
        let moldura = (exterior.size() - interior.size()).max(Vec2::ZERO);
        let livre = monitor - vec2(0.0, BARRA_TAREFAS);
        let tamanho = tamanho.min((livre - moldura).max(Vec2::ZERO));
        let ocupado = tamanho + moldura;
        let mut canto = exterior.center() - ocupado / 2.0;
        // Only the size of the monitor is known, not its place: on another monitor the window keeps its center.
        if Rect::from_min_size(Pos2::ZERO, monitor).contains(exterior.center()) {
            canto = canto.min((livre - ocupado).to_pos2()).max(Pos2::ZERO);
        }
        self.ctx.send_viewport_cmd(ViewportCommand::OuterPosition(canto));
        self.ctx.send_viewport_cmd(ViewportCommand::InnerSize(tamanho));
    }

    /// Shows the initial screen instead of the main window.
    pub fn mostrar_ecra_inicial(&mut self) {
        self.ecra = Ecra::Inicial(Box::new(EcraInicial::new(&self.cfg)));
        self.ctx.send_viewport_cmd(ViewportCommand::Title(ecra_inicial::TITULO().to_string()));
        self.repor_janela_inicial();
    }

    /// The small window of fixed size of the initial screen; the minimum size and the maximized state of the main
    /// window would keep it larger.
    fn repor_janela_inicial(&mut self) {
        self.inicial_ampliado = false;
        self.ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
        self.ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(ecra_inicial::TAMANHO));
        self.redimensionar(ecra_inicial::TAMANHO);
        self.ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
    }

    /// The dialogs are drawn inside the window, and the one of the initial screen is too small for them: it is larger,
    /// and can be resized, while a dialog is open over the screen.
    fn ajustar_ecra_inicial(&mut self) {
        let Ecra::Inicial(e) = &self.ecra else { return };
        let ocupado = e.ocupado();
        let aberto = self.dialogos.ha_pedido_desenhado();
        if aberto && !self.inicial_ampliado {
            self.inicial_ampliado = true;
            self.ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
            self.redimensionar(ecra_inicial::TAMANHO_COM_DIALOGO);
        } else if !aberto && self.inicial_ampliado && !ocupado {
            // (while `OkCommand` runs, the main window or another dialog may come next)
            self.repor_janela_inicial();
        }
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

    /// Draws one frame of the program: a panic does not close it (see [`crate::falhas`]), unless the window fails
    /// again and again.
    pub fn frame_protegido(&mut self, ui: &mut Ui, pai: &eframe::Frame) {
        if self.proteger(|app| app.frame_com_pai(ui, Some(pai))) {
            self.fechar_sem_janela();
        }
    }

    /// Runs a frame and catches its panic: the worker handles it as one of its own (the command half done is undone,
    /// and the crash dialog opens). True when the last [`MAXIMO_QUADROS_FALHADOS`] frames failed, so that no dialog
    /// can be shown.
    pub fn proteger(&mut self, quadro: impl FnOnce(&mut PurplePenApp)) -> bool {
        match falhas::apanhar(|| quadro(self)) {
            Ok(()) => self.quadros_falhados = 0,
            Err(falha) => {
                falhas::registar(&falha);
                self.quadros_falhados += 1;
                self.falha_por_comunicar.get_or_insert(falha);
                self.ctx.request_repaint();
            }
        }
        // One failure at a time: while the worker is busy (perhaps with the dialog of the last one) the next waits.
        if let Ecra::Principal(j) = &self.ecra
            && !j.nucleo.ocupado()
            && let Some(falha) = self.falha_por_comunicar.take()
        {
            j.nucleo.enviar_falha(falha);
        }
        self.quadros_falhados >= MAXIMO_QUADROS_FALHADOS
    }

    /// The copy of the unsaved work when the window can no longer be drawn: the one written for the crash dialog, or
    /// a new one.
    fn copia_sem_janela(&self) -> Option<Copia> {
        let j = self.janela()?;
        let inicio = Instant::now();
        while inicio.elapsed() < ESPERA_DA_COPIA {
            if let Some(copia) = falhas::copia_do_dialogo() {
                return copia;
            }
            if let Some(vm) = j.nucleo.tentar() {
                falhas::libertar(&vm);
                let shared = vm.controller()?;
                return recuperacao::gravar_copia(&lock_controller(shared), &recuperacao::pasta_raiz());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        None
    }

    /// Closes the program when its window can no longer be drawn: a message box of the system tells it and, when
    /// there was unsaved work, offers to open the program again with it.
    fn fechar_sem_janela(&self) -> ! {
        let copia = self.copia_sem_janela();
        let texto = match &copia {
            Some(c) => misc_text::WINDOW_FAILED_WITH_COPY().replace("{0}", &c.ficheiro.to_string_lossy()),
            None => misc_text::WINDOW_FAILED().to_string(),
        };
        let botoes = if copia.is_some() { rfd::MessageButtons::YesNo } else { rfd::MessageButtons::Ok };
        let resposta = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Purple Pen")
            .set_description(texto)
            .set_buttons(botoes)
            .show();
        if resposta == rfd::MessageDialogResult::Yes {
            recuperacao::reiniciar(copia.as_ref().map(|c| c.original.as_str()), copia.as_ref());
        }
        std::process::exit(1);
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
                let nomes = self.dialogos.nomes_pendentes();
                j.dialogo_do_sistema =
                    nomes.iter().any(|n| matches!(*n, "FileOpenSingleViewModel" | "FileSaveViewModel"));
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
        self.ajustar_ecra_inicial();
    }
}
