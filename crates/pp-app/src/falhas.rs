//! The handling of the errors of the program (`CrashHandler.cs`, batch 5.7-2a): a panic of a task of the worker thread
//! ([`crate::nucleo`]) is caught, the command it left half done is rolled back, and the `CrashDialog` of batch 5.5f
//! asks the user what to do, as the dispatcher handler of C# does (`OnDispatcherUnhandledException`, `HandleCrash`).
//!
//! - [`instalar_gancho`] installs the panic hook once (`InstallProcessHandlers`). Inside [`apanhar`] the hook keeps the
//!   text of the panic (message, place and backtrace, the `ToString()` of the exception) for the thread that caught
//!   it, and writes one line to the error output; elsewhere it calls the hook that was there before.
//! - [`Falhas::tratar`] runs on the worker, with the main window view model held: it releases the controller from the
//!   panic (`clear_poison`), rolls back the command in progress (`RollBackIncompleteCommand`) and shows the dialog
//!   through the dialog service, which waits for the answer as the nested frame of C# does (`ShowCrashDialogBlocking`).
//!   The same failure within 10 s of the dismissal of its dialog is ignored, and after 10 dialogs the failures are
//!   only written to `PurplePen-crash.log` in the temporary folder (`repeatSuppressionWindow`,
//!   `maxDialogsPerSession`, `LogWithoutDialog`).
//!
//! - Before the dialog, the unsaved work is copied to the recovery folder; "Restart" starts the program again on that
//!   copy and ends this process (`RecoveryManager`, see [`crate::recuperacao`]). When there is unsaved work but no
//!   copy, or the new process cannot start, "Restart" closes the program by the path of `ExitCommand`, which asks
//!   whether to save the changes.
//!
//! - A panic in a frame of the window (the drawing, the mouse and the keys) is caught by
//!   [`crate::app::PurplePenApp::frame_protegido`] and handled here in the same way. A window that fails frame after
//!   frame cannot show the dialog: the program tells it with a message box of the system and closes.
//!
//! - With "Send error report" checked, the report is saved to a file and the page of a new issue of the repository of
//!   this program opens in the browser, filled in ([`crate::relatorio_erro`]), in place of the `StatisticsReporter` of
//!   C#, which posts it to the server of the original Purple Pen.

use crate::recuperacao::{self, Copia};
use crate::relatorio_erro;
use pp_app_core::dialogs::{CrashDialogResult, CrashDialogViewModel};
use pp_app_core::lock_controller;
use pp_app_core::main_window::MainWindowViewModel;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::panic::{AssertUnwindSafe, PanicHookInfo};
use std::sync::{Mutex, Once, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `maxDialogsPerSession`.
pub const MAXIMO_DIALOGOS: usize = 10;

/// `repeatSuppressionWindow`.
pub const JANELA_REPETICAO: Duration = Duration::from_secs(10);

/// A caught panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Falha {
    /// The message of the panic.
    pub mensagem: String,
    /// The place of the panic (`file:line:column`), when known.
    pub local: String,
    /// The text shown by "View Error Details...": the message, the place and the backtrace.
    pub texto: String,
}

impl Falha {
    /// The signature of the failure (`BuildSignature`): the message and the place, without the backtrace.
    pub fn assinatura(&self) -> String {
        format!("{}|{}", self.mensagem, self.local)
    }

    /// The failure of a panic without the hook: a [`Falha`] caught before and sent on, or the message.
    fn de_carga(carga: &(dyn std::any::Any + Send)) -> Falha {
        if let Some(falha) = carga.downcast_ref::<Falha>() {
            return falha.clone();
        }
        let mensagem = carga
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| carga.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "Unknown error".to_string());
        Falha { texto: mensagem.clone(), mensagem, local: String::new() }
    }
}

thread_local! {
    /// The current thread is inside [`apanhar`].
    static A_APANHAR: Cell<bool> = const { Cell::new(false) };
    /// The last panic of this thread inside [`apanhar`], kept by the hook.
    static ULTIMA: RefCell<Option<Falha>> = const { RefCell::new(None) };
}

/// The copy of the unsaved work written for the dialog that is open now, see [`copia_do_dialogo`].
static COPIA: Mutex<Option<Option<Copia>>> = Mutex::new(None);

static GANCHO: Once = Once::new();

/// Installs the panic hook of the program, once (`InstallProcessHandlers`); see the module.
pub fn instalar_gancho() {
    GANCHO.call_once(|| {
        let anterior = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if A_APANHAR.with(Cell::get) {
                let falha = falha_do_gancho(info);
                eprintln!("Purple Pen: error caught: {} ({})", falha.mensagem, falha.local);
                ULTIMA.with(|u| *u.borrow_mut() = Some(falha));
            } else {
                anterior(info);
            }
        }));
    });
}

fn falha_do_gancho(info: &PanicHookInfo<'_>) -> Falha {
    let mensagem = info.payload_as_str().unwrap_or("Unknown error").to_string();
    let local = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())).unwrap_or_default();
    let pilha = std::backtrace::Backtrace::force_capture();
    let texto = format!("{mensagem}\n   at {local}\n\n{pilha}");
    Falha { mensagem, local, texto }
}

/// Runs `f` and catches a panic, which the hook does not report as an uncaught one (see the module). The caller must
/// bring back to a usable state what `f` was changing (the worker does it with [`Falhas::tratar`]).
pub fn apanhar<R>(f: impl FnOnce() -> R) -> Result<R, Falha> {
    instalar_gancho();
    let antes = A_APANHAR.with(|a| a.replace(true));
    ULTIMA.with(|u| u.borrow_mut().take());
    let resultado = std::panic::catch_unwind(AssertUnwindSafe(f));
    A_APANHAR.with(|a| a.set(antes));
    resultado.map_err(|carga| ULTIMA.with(|u| u.borrow_mut().take()).unwrap_or_else(|| Falha::de_carga(&*carga)))
}

/// Writes a failure in `PurplePen-crash.log` in the temporary folder (`LogWithoutDialog`); never fails.
pub fn registar(falha: &Falha) {
    let segundos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let caminho = std::env::temp_dir().join("PurplePen-crash.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(caminho) {
        let _ = writeln!(f, "{segundos} (seconds since 1970)\n{}\n", falha.texto);
    }
}

fn guardar_copia_do_dialogo(copia: Option<Option<Copia>>) {
    *COPIA.lock().unwrap_or_else(PoisonError::into_inner) = copia;
}

/// While the crash dialog waits for an answer, the copy of the unsaved work written for it (`Some(None)` when there was
/// nothing to keep): the window that can no longer be drawn cannot show that dialog, and the program must close with
/// this copy.
pub fn copia_do_dialogo() -> Option<Option<Copia>> {
    COPIA.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Releases the controller after a panic of a task that held it: it is no longer poisoned, the command that the task
/// left half done is undone (`RollBackIncompleteCommand`), and the default mode replaces a mode lost in the panic, so
/// that the next commands and mouse events can run.
pub fn libertar(vm: &MainWindowViewModel) {
    if let Some(shared) = vm.controller().cloned() {
        shared.clear_poison();
        let mut c = lock_controller(&shared);
        if c.undo_mgr().command_in_progress() {
            let _ = c.event_db_mut().rollback();
        }
        c.recover_lost_mode();
    }
}

/// What the worker remembers of the failures of one main window (the state of `CrashHandler`).
#[derive(Default)]
pub struct Falhas {
    dialogos: usize,
    fechados: HashMap<String, Instant>,
    /// The handling of a failure panicked (`crashHandlerFailed`): the next ones are only written to the log.
    pub desistiu: bool,
}

impl Falhas {
    /// Handles a panic of a task of the worker (`HandleCrash` with `canContinue`): see the module. Runs on the worker
    /// with the view model held, the controller free.
    pub fn tratar(&mut self, vm: &mut MainWindowViewModel, falha: &Falha) {
        libertar(vm);
        let assinatura = falha.assinatura();
        if self.fechados.get(&assinatura).is_some_and(|t| t.elapsed() < JANELA_REPETICAO) {
            return;
        }
        let servico = vm.services().dialog_service.clone();
        let Some(servico) = servico.filter(|_| self.dialogos < MAXIMO_DIALOGOS) else {
            registar(falha);
            self.fechados.insert(assinatura, Instant::now());
            return;
        };
        self.dialogos += 1;
        // The copy is written before the dialog, not after: the process may die while the dialog is open, and the
        // unsaved work is the one thing that cannot be made again (`SaveSnapshot`).
        let copia = vm.controller().cloned().and_then(|shared| {
            let c = lock_controller(&shared);
            recuperacao::gravar_copia(&c, &recuperacao::pasta_raiz())
        });
        let mut dialogo = CrashDialogViewModel::new(&falha.texto, true, copia.is_some());
        guardar_copia_do_dialogo(Some(copia.clone()));
        servico.show_dialog(&mut dialogo);
        guardar_copia_do_dialogo(None);
        self.fechados.insert(assinatura, Instant::now());
        // "Send error report" checked and "Continue Working" or "Restart" (C#: `ReportInBackground`, and the report
        // that the dialog waits for before restarting): the report is saved and the page of a new issue opens.
        if dialogo.send_error_report && dialogo.result != CrashDialogResult::ContinueWithoutSending {
            relatorio_erro::comunicar(falha, &dialogo.user_description);
        }
        if dialogo.result == CrashDialogResult::Restart {
            let (original, sujo) = vm.controller().cloned().map_or((None, false), |shared| {
                let c = lock_controller(&shared);
                (c.file_name().map(str::to_string), c.is_dirty())
            });
            // A new process with the original file and the copy, then this one ends at once, without the question of
            // `ExitCommand` about saving: the copy holds the work, and the process may be too damaged to go on
            // (`RestartApplication`, `Environment.Exit(0)`).
            if (copia.is_some() || !sujo) && recuperacao::reiniciar(original.as_deref(), copia.as_ref()) {
                std::process::exit(0);
            }
            // No copy of unsaved work, or no new process: `ExitCommand`, which asks whether to save, then closes.
            recuperacao::descartar(copia.as_ref());
            if vm.controller().is_some() {
                vm.exit();
            } else {
                vm.exit_requested = true;
            }
            return;
        }
        // No restart: nobody will restore the copy (`DiscardSnapshot`).
        recuperacao::descartar(copia.as_ref());
    }
}
