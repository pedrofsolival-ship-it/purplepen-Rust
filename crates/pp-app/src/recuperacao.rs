//! The recovery of the unsaved work after a failure of the program (`RecoveryManager.cs` and `CommandLineOptions.cs`
//! of the Avalonia program of C#, `src/AvPurplePen`).
//!
//! - Before the crash dialog is shown, [`gravar_copia`] writes a copy of the event, when it has unsaved changes
//!   (`SaveSnapshot`), in a folder of its own under [`pasta_raiz`]: `<date>-<process>/<name of the original file>`.
//! - "Restart" starts the program again with `<original file> -recovery <copy>` ([`reiniciar`], `RestartApplication`)
//!   and ends this process without asking whether to save: the copy holds the work.
//! - The new process reads its arguments with [`Opcoes::ler`] (`CommandLineOptions.Parse`), loads the copy presented
//!   as the original file, with unsaved changes (`Controller::load_recovery_file`), and then deletes the copy's folder
//!   ([`limpar_depois_de_carregar`], `CleanUpAfterSuccessfulLoad`).
//! - "Continue Working" and "Exit" delete the copy ([`descartar`], `DiscardSnapshot`).
//! - At the start, the copies older than [`IDADE_MAXIMA`] are deleted ([`purgar_antigas`], `PurgeStaleSnapshots`).
//!
//! Every function is defensive, as in C#: a failure here never stops the crash dialog nor the start of the program;
//! it only means that no recovery is offered.
//!
//! Deviations from C#:
//! - The copy is written with `EventDB::save_to_bytes`, which leaves the event in memory untouched; C# used
//!   `EventDB.Save`, which also records the path of the copy in the event (the reason why the copy keeps the name of
//!   the original file). The name is kept all the same.
//! - The name of the folder of a copy uses the time in UTC (C#: local time); it only has to be unique and sortable.
//! - The folder is `PurplePen-rs/Recovery` (C#: `PurplePen/Recovery`), so that the two programs never mix their
//!   copies, as with the settings. `PP_RECUPERACAO` replaces it (tests).

use pp_core::controller::Controller;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `RecoverySwitch`: the argument followed by the path of a copy to restore.
pub const OPCAO: &str = "-recovery";

/// The age after which a copy left behind is deleted at the start (`TimeSpan.FromDays(30)` of `App.axaml.cs`).
pub const IDADE_MAXIMA: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A copy of the unsaved work written to disk (`RecoverySnapshot`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copia {
    /// The `.ppen` file of the copy (`FilePath`).
    pub ficheiro: PathBuf,
    /// The full path of the file that the user was editing (`OriginalFileName`).
    pub original: String,
    /// The folder of this copy, deleted as a whole (`DirectoryPath`).
    pub pasta: PathBuf,
}

/// The folder of all the copies, one sub-folder per failure (`RecoveryRootDirectory`): `PP_RECUPERACAO`, else
/// `PurplePen-rs/Recovery` in the local data folder of the user (`%LOCALAPPDATA%` on Windows,
/// `~/Library/Application Support` on macOS, `$XDG_DATA_HOME` or `~/.local/share` elsewhere). Not the temporary folder,
/// which the system may empty without warning, nor the folder of the event, which may be read-only or synchronised.
pub fn pasta_raiz() -> PathBuf {
    if let Some(p) = std::env::var_os("PP_RECUPERACAO").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    pasta_de_dados_locais().join("PurplePen-rs").join("Recovery")
}

#[cfg(windows)]
pub(crate) fn pasta_de_dados_locais() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .filter(|p| !p.is_empty())
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

#[cfg(target_os = "macos")]
pub(crate) fn pasta_de_dados_locais() -> PathBuf {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
        .unwrap_or_else(std::env::temp_dir)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub(crate) fn pasta_de_dados_locais() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir)
}

/// `yyyyMMdd-HHmmss` of a time (UTC).
pub(crate) fn carimbo(momento: SystemTime) -> String {
    let s = momento.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (dias, resto) = (s / 86_400, s % 86_400);
    // The civil date of a count of days since 1970-01-01 (Howard Hinnant, `civil_from_days`).
    let z = dias as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    format!("{ano:04}{mes:02}{dia:02}-{:02}{:02}{:02}", resto / 3600, resto % 3600 / 60, resto % 60)
}

/// Writes a copy of the event of `controller` in a new folder under `raiz`, when it has unsaved changes and a file
/// name (`SaveSnapshot`). Called before the crash dialog, after the command left half done was rolled back. `None`
/// when there is nothing to keep or the copy could not be written.
pub fn gravar_copia(controller: &Controller, raiz: &Path) -> Option<Copia> {
    if !controller.is_dirty() {
        return None;
    }
    let original = controller.file_name().filter(|f| !f.is_empty())?.to_string();
    let nome = Path::new(&original).file_name()?.to_owned();
    // One folder per failure, so that two processes or two failures never write over each other's copies.
    let pasta = raiz.join(format!("{}-{}", carimbo(SystemTime::now()), std::process::id()));
    std::fs::create_dir_all(&pasta).ok()?;
    let ficheiro = pasta.join(nome);
    let escrito = ficheiro
        .to_str()
        .and_then(|f| controller.event_db().save_to_bytes(f).ok())
        .and_then(|bytes| std::fs::write(&ficheiro, bytes).ok());
    if escrito.is_none() {
        apagar_pasta(&pasta);
        return None;
    }
    Some(Copia { ficheiro, original: pp_core::util::get_full_path(&original), pasta })
}

/// Deletes a copy that nobody will restore: the user went on working or closed the program (`DiscardSnapshot`).
pub fn descartar(copia: Option<&Copia>) {
    if let Some(c) = copia {
        apagar_pasta(&c.pasta);
    }
}

/// Deletes the folder of a copy that a restarted process has just loaded (`CleanUpAfterSuccessfulLoad`). Only when
/// the folder is directly under `raiz`: a hand-made command line must never make the program delete another folder.
pub fn limpar_depois_de_carregar(ficheiro: &str, raiz: &Path) {
    let Ok(ficheiro) = std::path::absolute(ficheiro) else { return };
    let Some(pasta) = ficheiro.parent() else { return };
    let (Some(pai), Ok(raiz)) = (pasta.parent(), std::path::absolute(raiz)) else { return };
    if mesmo_caminho(pai, &raiz) {
        apagar_pasta(pasta);
    }
}

/// Two paths are the same folder: compared without case on Windows and macOS, whose file systems ignore it
/// (`StringComparison.OrdinalIgnoreCase` of C#).
fn mesmo_caminho(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    let (a, b) = (a.trim_end_matches(['/', '\\']), b.trim_end_matches(['/', '\\']));
    if cfg!(any(windows, target_os = "macos")) { a.eq_ignore_ascii_case(b) } else { a == b }
}

/// Deletes the copies under `raiz` whose folder was last changed more than `idade_maxima` ago: a restart that never
/// happened, or a second failure during the recovery (`PurgeStaleSnapshots`). Called once at the start.
pub fn purgar_antigas(raiz: &Path, idade_maxima: Duration) {
    let Ok(entradas) = std::fs::read_dir(raiz) else { return };
    let Some(limite) = SystemTime::now().checked_sub(idade_maxima) else { return };
    for entrada in entradas.flatten() {
        let Ok(meta) = entrada.metadata() else { continue };
        if meta.is_dir() && meta.modified().is_ok_and(|m| m < limite) {
            apagar_pasta(&entrada.path());
        }
    }
}

/// The arguments of a restart: the original file, then [`OPCAO`] and the copy, if there is one.
pub fn argumentos_de_reinicio(original: Option<&str>, copia: Option<&Copia>) -> Vec<std::ffi::OsString> {
    let mut args = Vec::new();
    if let Some(o) = original.filter(|o| !o.is_empty()) {
        args.push(o.into());
    }
    if let Some(c) = copia {
        args.push(OPCAO.into());
        args.push(c.ficheiro.clone().into_os_string());
    }
    args
}

/// Starts a new process of the program with [`argumentos_de_reinicio`], from the folder of the executable
/// (`RestartApplication`). The caller ends this process afterwards. False if it could not start; the copy is then
/// still on disk, until [`purgar_antigas`] removes it.
pub fn reiniciar(original: Option<&str>, copia: Option<&Copia>) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut comando = std::process::Command::new(&exe);
    comando.args(argumentos_de_reinicio(original, copia));
    if let Some(pasta) = exe.parent() {
        comando.current_dir(pasta);
    }
    comando.spawn().is_ok()
}

fn apagar_pasta(pasta: &Path) {
    // Leaving the folder behind is harmless: [`purgar_antigas`] will try again on a later start.
    let _ = std::fs::remove_dir_all(pasta);
}

/// The arguments the program was started with (`CommandLineOptions`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opcoes {
    /// The event to open (`FileName`).
    pub ficheiro: Option<String>,
    /// A copy whose content is loaded in place of the one of [`Opcoes::ficheiro`], presented as that file and with
    /// unsaved changes (`RecoveryFileName`).
    pub recuperacao: Option<String>,
}

impl Opcoes {
    /// Reads the arguments, without the name of the program (`CommandLineOptions.Parse`):
    /// - nothing: the initial screen;
    /// - `<file.ppen>`: that event;
    /// - `<file.ppen> -recovery <copy>`: the content of the copy, presented as `<file.ppen>`.
    ///
    /// The option is compared without case and is the only one; the other arguments starting with `-` are ignored,
    /// so that an option of a later version never stops an older one from starting. A `/` never starts an option:
    /// on Linux and macOS every absolute path starts with it. The first other argument is the file; the next ones are
    /// ignored. A copy without a file is opened as itself.
    pub fn ler<I: IntoIterator<Item = String>>(args: I) -> Opcoes {
        let mut ficheiro = None;
        let mut recuperacao = None;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            if arg.is_empty() {
                continue;
            }
            if arg.eq_ignore_ascii_case(OPCAO) {
                // The path of the copy is the next argument; without it, the option is ignored.
                if let Some(c) = args.next() {
                    recuperacao = Some(c);
                }
            } else if arg.starts_with('-') {
                // Another option: ignored.
            } else if ficheiro.is_none() {
                ficheiro = Some(arg);
            }
        }
        if ficheiro.is_none() && recuperacao.is_some() {
            ficheiro = recuperacao.take();
        }
        Opcoes { ficheiro, recuperacao }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod testes {
    use super::*;

    fn ler(args: &[&str]) -> Opcoes {
        Opcoes::ler(args.iter().map(|s| (*s).to_string()))
    }

    #[test]
    fn opcoes_como_o_command_line_options_de_csharp() {
        assert_eq!(ler(&[]), Opcoes::default());
        assert_eq!(ler(&["a.ppen"]).ficheiro.as_deref(), Some("a.ppen"));
        let o = ler(&["a b.ppen", "-RECOVERY", "/r/c.ppen"]);
        assert_eq!((o.ficheiro.as_deref(), o.recuperacao.as_deref()), (Some("a b.ppen"), Some("/r/c.ppen")));
        // Other options and later files are ignored; a slash starts a path, not an option.
        let o = ler(&["-novo", "/x/a.ppen", "b.ppen"]);
        assert_eq!((o.ficheiro.as_deref(), o.recuperacao), (Some("/x/a.ppen"), None));
        // The option without its path is ignored; a copy without a file is opened as itself.
        assert_eq!(ler(&["a.ppen", "-recovery"]), Opcoes { ficheiro: Some("a.ppen".into()), recuperacao: None });
        assert_eq!(ler(&["-recovery", "c.ppen"]), Opcoes { ficheiro: Some("c.ppen".into()), recuperacao: None });
    }

    #[test]
    fn argumentos_de_reinicio_dao_as_mesmas_opcoes() {
        let copia = Copia { ficheiro: "/r/x/a b.ppen".into(), original: "/e/a b.ppen".into(), pasta: "/r/x".into() };
        let args = argumentos_de_reinicio(Some("/e/a b.ppen"), Some(&copia));
        let o = Opcoes::ler(args.into_iter().map(|a| a.into_string().unwrap()));
        assert_eq!((o.ficheiro.as_deref(), o.recuperacao.as_deref()), (Some("/e/a b.ppen"), Some("/r/x/a b.ppen")));
        assert!(argumentos_de_reinicio(None, None).is_empty());
    }

    #[test]
    fn carimbo_em_utc() {
        assert_eq!(carimbo(UNIX_EPOCH), "19700101-000000");
        assert_eq!(carimbo(UNIX_EPOCH + Duration::from_secs(951_825_599)), "20000229-115959");
        assert_eq!(carimbo(UNIX_EPOCH + Duration::from_secs(1_796_947_200)), "20261211-000000");
    }

    fn pasta_de_teste(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("pp-recuperacao-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn limpar_so_apaga_pastas_da_raiz() {
        let raiz = pasta_de_teste("limpar");
        let copia = raiz.join("20260101-000000-1");
        std::fs::create_dir_all(&copia).unwrap();
        std::fs::write(copia.join("a.ppen"), b"x").unwrap();
        // A file elsewhere is never touched, nor its folder.
        let fora = raiz.join("fora").join("sub");
        std::fs::create_dir_all(&fora).unwrap();
        std::fs::write(fora.join("a.ppen"), b"x").unwrap();
        limpar_depois_de_carregar(fora.join("a.ppen").to_str().unwrap(), &raiz.join("nada"));
        assert!(fora.join("a.ppen").exists());
        limpar_depois_de_carregar(copia.join("a.ppen").to_str().unwrap(), &raiz);
        assert!(!copia.exists());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn purgar_apaga_so_as_antigas() {
        let raiz = pasta_de_teste("purgar");
        std::fs::create_dir_all(raiz.join("recente")).unwrap();
        purgar_antigas(&raiz, IDADE_MAXIMA);
        assert!(raiz.join("recente").exists());
        purgar_antigas(&raiz, Duration::ZERO);
        assert!(!raiz.join("recente").exists());
        // A root that does not exist is not an error.
        purgar_antigas(&raiz.join("nao-existe"), Duration::ZERO);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
