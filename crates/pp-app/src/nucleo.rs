//! The worker thread of the main window (batch 5.5a, the architecture of the dialog service).
//!
//! The commands of the main window and its controller are synchronous: a dialog returns when it closes
//! ([`pp_core::services::DialogService::show_dialog`]). egui draws a dialog only when the thread of the interface
//! returns from its frame, so nothing that may open a dialog can run on that thread. The main window view model is
//! therefore shared ([`Nucleo::vm`], behind a mutex) with one worker thread that runs, in order, the tasks sent by the
//! interface: the commands of the menus and toolbar, the idle update (`UpdateStateOnIdle`, which runs the delayed
//! actions of the controller and may show messages), the opening of files, and the mouse events of the map that may
//! open a dialog (up, click, drag end, drag cancel). While a task runs, the worker holds the view model, and a dialog
//! that it opens waits in [`crate::dialogos::ServicoDialogos`] for the interface to answer.
//!
//! The interface never waits for the view model: at each frame it takes it with `try_lock` only when no task is
//! pending ([`Nucleo::tentar`]); then it refreshes its [`Instantaneo`] and routes the quick mouse events (move, down,
//! drag) at once, as the 5.4 viewer did. Otherwise it draws the last snapshot, disabled, under the dialog.
//!
//! A panic of a task or of the idle update is caught (batch 5.7-2a, [`crate::falhas`]): the worker keeps running, the
//! pending count always goes down, and the `CrashDialog` asks the user what to do. If the worker itself is lost
//! ([`Nucleo::falhou`]), the window may still be closed.

use crate::falhas::{self, Falha, Falhas};
use pp_app_core::main_window::MainWindowViewModel;
use pp_app_core::main_window_commands::{COMMANDS, MenuState};
use pp_core::controller::ControllerError;
use pp_core::selection_describer::TextPart;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A task of the worker: runs with the view model locked; the idle update follows it.
pub type Tarefa = Box<dyn FnOnce(&mut MainWindowViewModel) + Send>;

/// A function that asks egui for a new frame (from any thread).
pub type Repintar = Arc<dyn Fn() + Send + Sync>;

/// The main window view model and its worker thread.
pub struct Nucleo {
    /// The view model, shared with the worker.
    pub vm: Arc<Mutex<MainWindowViewModel>>,
    envio: Option<Sender<Tarefa>>,
    pendentes: Arc<AtomicUsize>,
    fio: Option<JoinHandle<()>>,
}

/// Takes one off the pending count and wakes the interface when a task ends, also when it ends in a panic.
struct FimDaTarefa<'a> {
    pendentes: &'a AtomicUsize,
    repintar: &'a Repintar,
}

impl Drop for FimDaTarefa<'_> {
    fn drop(&mut self) {
        self.pendentes.fetch_sub(1, Ordering::SeqCst);
        (self.repintar)();
    }
}

/// Handles a caught panic on the worker. If the handling panics too, it is not tried again (`crashHandlerFailed`):
/// the next failures only release the controller and are written to the log; the worker keeps running.
fn tratar(falhas: &mut Falhas, vm: &mut MainWindowViewModel, falha: &Falha) {
    if !falhas.desistiu {
        match falhas::apanhar(|| falhas.tratar(vm, falha)) {
            Ok(()) => return,
            Err(outra) => {
                falhas::registar(&outra);
                falhas.desistiu = true;
            }
        }
    }
    falhas::registar(falha);
    let _ = falhas::apanhar(|| falhas::libertar(vm));
}

/// The context of the errors of the idle update in [`comunicar_erro`].
const ATUALIZACAO: &str = "idle update";

/// The context of the errors of the drawing of the map in [`comunicar_erro`].
pub const DESENHO: &str = "map drawing";

/// Reports an error returned on the worker by a command or by the idle update: a line on the error output and a message
/// box (which the worker does not wait for; the same error of the idle update or of the drawing is shown once) and, the first time, the
/// log of the failures.
pub fn comunicar_erro(vm: &mut MainWindowViewModel, contexto: &str, erro: &ControllerError) {
    eprintln!("Purple Pen: {contexto} failed: {erro}");
    if vm.report_error(erro, ![ATUALIZACAO, DESENHO].contains(&contexto)) {
        let mensagem = erro.to_string();
        falhas::registar(&Falha { texto: format!("{contexto}: {mensagem}"), mensagem, local: contexto.to_string() });
    }
}

impl Nucleo {
    /// Starts the worker of a view model; `repintar` is called after every task.
    pub fn new(vm: MainWindowViewModel, repintar: Repintar) -> Nucleo {
        falhas::instalar_gancho();
        let vm = Arc::new(Mutex::new(vm));
        let pendentes = Arc::new(AtomicUsize::new(0));
        let (envio, rececao): (Sender<Tarefa>, Receiver<Tarefa>) = channel();
        let fio = {
            let vm = Arc::clone(&vm);
            let pendentes = Arc::clone(&pendentes);
            std::thread::Builder::new()
                .name("pp-app-trabalho".to_string())
                .spawn(move || {
                    let mut registo = Falhas::default();
                    while let Ok(tarefa) = rececao.recv() {
                        // Declared first, so dropped last: the count goes down once the view model is released.
                        let _fim = FimDaTarefa { pendentes: &pendentes, repintar: &repintar };
                        let mut guarda = bloquear(&vm);
                        // The guard is not dropped by a panic of the task, so the view model is not poisoned.
                        if let Err(falha) = falhas::apanhar(|| tarefa(&mut guarda)) {
                            tratar(&mut registo, &mut guarda, &falha);
                        }
                        // The idle update of C# (ApplicationIdle) after each input.
                        match falhas::apanhar(|| guarda.update_state_on_idle()) {
                            Ok(Ok(_)) => {}
                            Ok(Err(e)) => comunicar_erro(&mut guarda, ATUALIZACAO, &e),
                            Err(falha) => tratar(&mut registo, &mut guarda, &falha),
                        }
                    }
                })
                .ok()
        };
        Nucleo { vm, envio: Some(envio), pendentes, fio }
    }

    /// The worker is lost: it could not start, or it ended. The window may then be closed without `ExitCommand`
    /// (nothing could run it); while the worker runs, the close button always goes through `ExitCommand`, which asks
    /// whether to save.
    pub fn falhou(&self) -> bool {
        self.fio.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Sends a task to the worker.
    pub fn enviar(&self, tarefa: Tarefa) {
        self.pendentes.fetch_add(1, Ordering::SeqCst);
        let enviado = self.envio.as_ref().is_some_and(|s| s.send(tarefa).is_ok());
        if !enviado {
            self.pendentes.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Sends a panic caught outside the worker (in a frame of the window), handled as one of a task.
    pub fn enviar_falha(&self, falha: Falha) {
        self.enviar(Box::new(move |_| std::panic::resume_unwind(Box::new(falha))));
    }

    /// Sends the idle update alone, unless a task is already pending (it is run after every task).
    pub fn pedir_inatividade(&self) {
        if !self.ocupado() {
            self.enviar(Box::new(|_| {}));
        }
    }

    /// A task is pending or running.
    pub fn ocupado(&self) -> bool {
        self.pendentes.load(Ordering::SeqCst) > 0
    }

    /// The view model, if no task is pending and nobody holds it (a view model left poisoned by a panic is free).
    pub fn tentar(&self) -> Option<MutexGuard<'_, MainWindowViewModel>> {
        if self.ocupado() {
            return None;
        }
        match self.vm.try_lock() {
            Ok(guarda) => Some(guarda),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// Waits until no task is pending (tests and measurements); false after the time limit.
    pub fn esperar(&self, limite: Duration) -> bool {
        let inicio = Instant::now();
        while self.ocupado() {
            if inicio.elapsed() > limite {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }
}

impl Drop for Nucleo {
    fn drop(&mut self) {
        self.envio = None;
        if let Some(fio) = self.fio.take()
            && !self.ocupado()
        {
            let _ = fio.join();
        }
    }
}

/// What the main window draws, copied from the view model at each free frame, so that the window can still be
/// drawn (disabled) while the worker holds the view model.
#[derive(Clone)]
pub struct Instantaneo {
    /// `WindowTitle`.
    pub titulo: String,
    /// `TabNames`.
    pub separadores: Vec<String>,
    /// `SelectedTabIndex`.
    pub separador: i32,
    /// The menus and toolbar (`UpdateMenusToolbarButtons`).
    pub menu: MenuState,
    /// For each command: (`CanExecute`, visible), from [`COMMANDS`].
    pub comandos: HashMap<&'static str, (bool, bool)>,
    /// `UndoCommandName`, `RedoCommandName`, `UndoToolTip`, `RedoToolTip`, `CreateOcadFilesCommandName`.
    pub textos: HashMap<&'static str, String>,
    /// `StatusBarText`.
    pub estado: String,
    /// `MapZoomFactor`.
    pub zoom: f32,
    /// `ZoomSliderValue`.
    pub zoom_deslizador: f32,
    /// `StatusBarLocationDisplay`.
    pub localizacao: String,
    /// `ShowDescriptions`, `ShowTopology`, `EnableTopology`.
    pub mostrar_descricoes: bool,
    /// See `mostrar_descricoes`.
    pub mostrar_topologia: bool,
    /// See `mostrar_descricoes`.
    pub ativar_topologia: bool,
    /// The route choice panel is shown in the left column.
    pub mostrar_rotas: bool,
    /// The route choices of the active course or part, for the route choice panel.
    pub rotas: Option<pp_core::route_choice::RouteSummary>,
    /// The selected route choice line.
    pub rota_selecionada: Option<pp_core::controller::route_choices::RouteRef>,
    /// The map panel (the crop of the map) is shown in the left column.
    pub mostrar_mapa: bool,
    /// The crops of the active course or part, for the map panel.
    pub recorte: pp_core::controller::map_crop::MapCropSummary,
    /// `SelectedObjectDescription`.
    pub selecao: Vec<TextPart>,
    /// The position and size of the selected item (`None`: no item of the event is selected).
    pub geometria: Option<pp_core::controller::item_geometry::ItemGeometry>,
    /// The picture of the selected item, when it is an image.
    pub imagem: Option<std::sync::Arc<pp_core::event_db::EmbeddedImage>>,
    /// The number of items selected together (0 for one or none).
    pub itens_selecionados: usize,
    /// The main window holds a controller (an event is open).
    pub com_evento: bool,
    /// The snapshot was taken in this frame (the window is interactive).
    pub livre: bool,
}

impl Instantaneo {
    /// The snapshot of a view model.
    pub fn de(vm: &MainWindowViewModel) -> Instantaneo {
        let comandos = COMMANDS
            .iter()
            .map(|c| (c.name, (c.can_execute.is_none_or(|f| f(vm)), c.visible.is_none_or(|f| f(vm)))))
            .collect();
        let textos = HashMap::from([
            ("UndoCommandName", vm.undo_command_name.clone()),
            ("RedoCommandName", vm.redo_command_name.clone()),
            ("UndoToolTip", vm.undo_tool_tip.clone()),
            ("RedoToolTip", vm.redo_tool_tip.clone()),
            ("CreateOcadFilesCommandName", vm.create_ocad_files_command_name.clone()),
        ]);
        Instantaneo {
            titulo: vm.window_title.clone(),
            separadores: vm.tab_names.clone(),
            separador: vm.selected_tab_index,
            menu: vm.menu.clone(),
            comandos,
            textos,
            estado: vm.status_bar_text.clone(),
            zoom: vm.map_zoom_factor,
            zoom_deslizador: vm.zoom_slider_value(),
            localizacao: vm.status_bar_location_display(),
            mostrar_descricoes: vm.show_descriptions(),
            mostrar_topologia: vm.show_topology,
            ativar_topologia: vm.enable_topology,
            mostrar_rotas: vm.show_routes,
            rotas: vm.route_summary.clone(),
            rota_selecionada: vm.selected_route,
            mostrar_mapa: vm.show_map_panel,
            recorte: vm.map_crop_summary.clone(),
            selecao: vm.selected_object_description.clone(),
            geometria: vm.selected_item_geometry,
            imagem: vm.selected_image.clone(),
            itens_selecionados: vm.selected_item_count,
            com_evento: vm.controller().is_some(),
            livre: true,
        }
    }

    /// The command can run now: known, enabled (`CanExecute`) and the window is free.
    pub fn pode(&self, comando: &str) -> bool {
        self.livre && self.comandos.get(comando).is_some_and(|c| c.0)
    }

    /// The command is visible (`IsVisible` of [`COMMANDS`]).
    pub fn visivel(&self, comando: &str) -> bool {
        self.comandos.get(comando).is_none_or(|c| c.1)
    }
}

/// Locks a mutex, also after a panic of another holder.
pub fn bloquear<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
