//! The automatic update from the GitHub releases (new in Rust; the C# `Updater` read a manifest of purple-pen.org).
//!
//! The check runs on its own thread, at start (at most once a day, silent when it fails or finds nothing) and from
//! Help > Check for Updates (always, with a message). A newer version shows the "Update Available" dialog with its
//! release notes; "Download and Install" downloads the installer with the progress dialog and checks its SHA-256.
//! The file is then handed to the window ([`Atualizacao::instalador_pronto`]): the worker closes the file (asking
//! whether to save), starts the installation and closes the program, which starts again once installed: the installer
//! in silent mode on Windows; on Linux and macOS the AppImage, the `.deb` or the `.app` of the release, as
//! [`pp_app_core::installation`] describes. The download is offered when the release has the file of the installation
//! of the running program; otherwise (a build of development, a copy by hand) the dialog shows the address of the
//! release.

use crate::dialogos::ServicoDialogos;
use crate::janelas::erro_bloqueante;
use pp_app_core::dialogs::UpdateAvailableDialogViewModel;
use pp_app_core::dialogs::{MessageBoxButton, MessageBoxButtons, MessageBoxDialogViewModel, MessageBoxIcon};
use pp_app_core::installation;
use pp_app_core::updater::{self, ReleaseInfo, UpdateError};
use pp_app_core::user_interface::DialogProgress;
use pp_core::progress::ProgressSink;
use pp_core::services::DialogService;
use pp_core::user_settings::UserSettings;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// The time between two automatic checks, in seconds (a day).
const INTERVALO_AUTOMATICO: i64 = 24 * 60 * 60;

/// The state of the update shared with its thread.
#[derive(Default)]
pub struct Atualizacao {
    /// A check or a download is running (a second check is not started).
    a_correr: Arc<AtomicBool>,
    /// The downloaded and verified installer, waiting for the window.
    pronto: Arc<Mutex<Option<PathBuf>>>,
}

impl Atualizacao {
    /// Starts a check on its own thread. `manual`: asked from the menu (always runs, and says when there is nothing
    /// new or the check failed); otherwise the automatic check at start, at most once a day and silent.
    pub fn verificar(&self, dialogos: &Arc<ServicoDialogos>, manual: bool) {
        if !manual && !verificacao_automatica_devida() {
            return;
        }
        if self.a_correr.swap(true, Ordering::SeqCst) {
            return;
        }
        let a_correr = Arc::clone(&self.a_correr);
        let pronto = Arc::clone(&self.pronto);
        let dialogos = Arc::clone(dialogos);
        let lancado = std::thread::Builder::new().name("pp-app-atualizacao".to_string()).spawn(move || {
            if let Some(instalador) = correr(&dialogos, manual) {
                *pronto.lock().unwrap_or_else(PoisonError::into_inner) = Some(instalador);
            }
            a_correr.store(false, Ordering::SeqCst);
        });
        if lancado.is_err() {
            self.a_correr.store(false, Ordering::SeqCst);
        }
    }

    /// The installer downloaded by a check, once (the window then installs it).
    pub fn instalador_pronto(&self) -> Option<PathBuf> {
        self.pronto.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// The automatic check is allowed (not disabled for the tests and captures) and its day has come; the time of the
/// check is then saved, so that a failing network does not ask again before a day.
fn verificacao_automatica_devida() -> bool {
    if std::env::var_os("PP_SEM_ATUALIZACAO").is_some()
        || crate::gancho("PROTO_DIALOGO").is_some()
        || crate::gancho("PROTO_COMANDO").is_some()
    {
        return false;
    }
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let ultima = UserSettings::current().last_update_check;
    if ultima > 0 && (0..INTERVALO_AUTOMATICO).contains(&(agora - ultima)) {
        return false;
    }
    UserSettings::with_current(|s| s.last_update_check = agora);
    let _ = UserSettings::save_current();
    true
}

/// The check, the dialog and the download, on the thread of the update: the verified installer, if the user chose to
/// install it.
fn correr(dialogos: &Arc<ServicoDialogos>, manual: bool) -> Option<PathBuf> {
    let release = match updater::check() {
        Ok(Some(release)) => release,
        Ok(None) => {
            if manual {
                informar(dialogos, ultima_versao());
            }
            return None;
        }
        Err(e) => {
            if manual {
                erro_bloqueante(dialogos, verificacao_falhou(&e));
            }
            return None;
        }
    };
    let instalador = installation::choose_asset(&installation::current(), &release.assets).cloned();
    let mut vm = dialogo(&release, instalador.is_some());
    dialogos.show_dialog(&mut vm);
    if !vm.take_download_requested() {
        return None;
    }
    let instalador = instalador?;
    let servico: Arc<dyn DialogService> = Arc::clone(dialogos) as Arc<dyn DialogService>;
    let mut progresso = DialogProgress::new(Some(servico));
    progresso.show(instalador.size > 0);
    let texto = format!("{} {}", crate::t("DownloadProgressDialog_Text", "Downloading"), instalador.name);
    let resultado = updater::download(&instalador, &updater::download_directory(), |fracao| {
        !progresso.update(&texto, fracao.unwrap_or(0.0))
    });
    progresso.end();
    match resultado {
        Ok(caminho) => Some(caminho),
        Err(UpdateError::Cancelled) => None,
        Err(e) => {
            erro_bloqueante(dialogos, descarga_falhou(&e.to_string()));
            None
        }
    }
}

/// The "Update Available" dialog of a release: with the download when there is an installer, otherwise with the
/// address of the release.
fn dialogo(release: &ReleaseInfo, descarregavel: bool) -> UpdateAvailableDialogViewModel {
    let mensagem = crate::t(
        "UpdateAvailable_newVersionAvailable_Text",
        "Version {0} of Purple Pen is now available. (You are currently running version {1}.)",
    );
    let mut message = formatar(mensagem, &[release.version(), &updater::current_version()]);
    if !descarregavel {
        message.push_str("\n\n");
        message.push_str(&release.html_url);
    }
    let mut vm = UpdateAvailableDialogViewModel::default();
    vm.message = message;
    vm.release_message = release.body.clone();
    vm.has_downloadable_file = descarregavel;
    vm
}

/// Shows an information message box and waits for it to close.
fn informar(dialogos: &ServicoDialogos, mensagem: String) {
    let mut mb = MessageBoxDialogViewModel {
        message: mensagem,
        buttons: MessageBoxButtons::Ok,
        default_button: MessageBoxButton::Ok,
        icon: MessageBoxIcon::Information,
        ..MessageBoxDialogViewModel::default()
    };
    dialogos.show_dialog(&mut mb);
}

/// `{0}`, `{1}` of a text filled in (the text itself when it cannot be formatted).
fn formatar(texto: &str, valores: &[&str]) -> String {
    pp_core::net_format::format(texto, valores).unwrap_or_else(|_| texto.to_string())
}

/// The message of a check that found nothing newer.
fn ultima_versao() -> String {
    let texto = crate::t("UpdateCheck_upToDate_Text", "You are running the latest version of Purple Pen ({0}).");
    formatar(texto, &[&updater::current_version()])
}

/// The message of a check that failed.
fn verificacao_falhou(erro: &UpdateError) -> String {
    let texto = crate::t("UpdateCheck_failed_Text", "Purple Pen could not check for updates.\n\n{0}");
    formatar(texto, &[&erro.to_string()])
}

/// The message of an installer that was downloaded but could not be started.
pub fn instalacao_falhou(instalador: &std::path::Path) -> String {
    let texto = crate::t(
        "UpdateAvailable_downloadedManually_Text",
        "The update has been downloaded to:\n\n{0}\n\nPurple Pen cannot install this kind of file for you. Open it yourself to install the update.",
    );
    formatar(texto, &[&instalador.to_string_lossy()])
}

/// The message of a download that failed.
fn descarga_falhou(erro: &str) -> String {
    let texto = crate::t("UpdateAvailable_downloadFailed_Text", "The update could not be downloaded.\n\n{0}");
    formatar(texto, &[erro])
}
