//! The start of the program (`Program.cs`, `RegisterServices`, `App.Initialize`; batch 5.5a): where the program
//! finds its fonts, its settings file and its sample event, and the services it gives to the main window.
//!
//! - Fonts: `PP_FONTES`, else the folder `fonts` beside the executable, else the fonts of the C# sources
//!   (`assets/fonts` of the repository, only in development builds), as the tests do.
//! - Settings: `PP_DEFINICOES`, else `%APPDATA%/PurplePen-rs/PurplePenSettings.json`: a file of its own, so that
//!   the Rust program never writes the settings of the installed C# program.
//! - Program folder (the `Samples` folder of the sample event): `PP_PASTA_PROGRAMA`, else the folder of the
//!   executable.

use crate::dialogos::ServicoDialogos;
use crate::nucleo::{Repintar, bloquear};
use pp_app_core::dialogs::{ChangePrinterDialogViewModel, PrinterPropertiesEditor};
use pp_app_core::pdf_loading_ui::PdfLoadingUi;
use pp_core::map_display::MapServices;
use pp_core::pdf_map_file::{PdfLoadingStatus, PdfLoadingStatusFactory, PdfMapFileConverter};
use pp_core::printing_abstractions::DocumentPrinting;
use pp_core::services::DialogService;
use pp_core::services::{
    Services, THEME_DARK, THEME_FOLLOW_SYSTEM, THEME_LIGHT, ThemeService, UiLanguage, WebsiteLauncher,
};
use pp_core::textos;
use pp_core::user_settings::UserSettings;
use pp_pdf::system_printing::{PrinterChoice, PrinterChooser, SystemPrinting};
use pp_skia::text::initialize_fonts;
use pp_skia::{
    SkiaBitmapGraphicsLoader, SkiaBitmapGraphicsTargetProvider, SkiaFileLoaderProvider, SkiaFontLoader, SkiaTextMetrics,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The folders and files of the program.
#[derive(Debug, Clone)]
pub struct Configuracao {
    /// The fonts of the map symbols.
    pub pasta_fontes: PathBuf,
    /// The settings file.
    pub ficheiro_definicoes: PathBuf,
    /// The folder with `Samples/Sample Event.ppen`.
    pub pasta_programa: PathBuf,
}

/// The folder of the executable.
fn pasta_executavel() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// The base folder of the settings of the user: `%APPDATA%` on Windows.
#[cfg(windows)]
fn pasta_de_definicoes() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// The base folder of the settings of the user on macOS: `~/Library/Application Support`. Compiled by the CI of macOS.
#[cfg(target_os = "macos")]
fn pasta_de_definicoes() -> PathBuf {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
        .unwrap_or_else(std::env::temp_dir)
}

/// The base folder of the settings of the user on Linux: `$XDG_CONFIG_HOME`, else `~/.config`.
#[cfg(all(not(windows), not(target_os = "macos")))]
fn pasta_de_definicoes() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
}

/// The folder `nome` of an installed package that keeps its data away from the executable: `../share/purple-pen`
/// (Linux packages) or `../Resources` (the `.app` of macOS). Windows keeps everything next to the executable.
#[cfg(not(windows))]
fn pasta_de_dados_instalada(exe: &Path, nome: &str) -> Option<PathBuf> {
    ["../share/purple-pen", "../Resources"].iter().map(|p| exe.join(p).join(nome)).find(|p| p.is_dir())
}

/// Windows keeps everything next to the executable.
#[cfg(windows)]
fn pasta_de_dados_instalada(_exe: &Path, _nome: &str) -> Option<PathBuf> {
    None
}

/// The fonts of the repository, as a last resort of the development builds (`cargo run`). The release build does not
/// carry the absolute path of the machine that built it.
#[cfg(debug_assertions)]
fn pasta_fontes_do_repositorio() -> Option<PathBuf> {
    Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts"))
}

/// The release build has no folder of the repository to fall back on.
#[cfg(not(debug_assertions))]
fn pasta_fontes_do_repositorio() -> Option<PathBuf> {
    None
}

/// The folder of the fonts: `pp_fontes` (the value of `PP_FONTES`) as given, else `fonts` beside the executable `exe`,
/// else the folder of an installed package, else `repositorio` (only offered by development builds); `None` when
/// there is none.
fn escolher_pasta_fontes(
    pp_fontes: Option<std::ffi::OsString>,
    exe: &Path,
    repositorio: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(p) = pp_fontes {
        return Some(PathBuf::from(p));
    }
    let junto = exe.join("fonts");
    if junto.is_dir() {
        return Some(junto);
    }
    pasta_de_dados_instalada(exe, "fonts").or_else(|| repositorio.map(Path::to_path_buf))
}

impl Configuracao {
    /// The configuration from the environment (see the module).
    pub fn do_ambiente() -> Configuracao {
        let exe = pasta_executavel();
        // Without any folder the path beside the executable is kept, and `iniciar` reports that it is missing.
        let pasta_fontes =
            escolher_pasta_fontes(std::env::var_os("PP_FONTES"), &exe, pasta_fontes_do_repositorio().as_deref())
                .unwrap_or_else(|| exe.join("fonts"));
        let ficheiro_definicoes = std::env::var_os("PP_DEFINICOES")
            .map(PathBuf::from)
            .unwrap_or_else(|| pasta_de_definicoes().join("PurplePen-rs").join("PurplePenSettings.json"));
        let pasta_programa = std::env::var_os("PP_PASTA_PROGRAMA").map(PathBuf::from).unwrap_or_else(|| {
            // The folder with `Samples`: next to the executable, else in the package (Linux, macOS).
            if exe.join("Samples").is_dir() {
                exe.clone()
            } else {
                pasta_de_dados_instalada(&exe, "Samples").and_then(|s| s.parent().map(Path::to_path_buf)).unwrap_or(exe)
            }
        });
        Configuracao { pasta_fontes, ficheiro_definicoes, pasta_programa }
    }

    /// Reads the settings and loads the fonts (`UserSettings.Initialize`, `FontDesc.InitializeFonts`).
    pub fn iniciar(&self) -> Result<(), String> {
        UserSettings::initialize(&self.ficheiro_definicoes);
        if !self.pasta_fontes.is_dir() {
            return Err(format!(
                "the folder of the fonts was not found: {}. Reinstall the program, or set PP_FONTES to the folder with the fonts.",
                self.pasta_fontes.display()
            ));
        }
        initialize_fonts(&SkiaFontLoader, &self.pasta_fontes)
            .map_err(|e| format!("cannot load the fonts of {}: {e}", self.pasta_fontes.display()))
    }
}

/// The log of the errors of the start, in the folder of the settings file.
pub const REGISTO_ARRANQUE: &str = "PurplePen-startup.log";

/// Appends an error of the start to [`REGISTO_ARRANQUE`] in `pasta` (created if missing); the path of the log, or
/// `None` when it cannot be written. The release build for Windows has no console, so this is what is left of the
/// message of `eprintln!`.
pub fn registar_erro_arranque(pasta: &Path, erro: &str) -> Option<PathBuf> {
    use std::io::Write;
    let segundos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    std::fs::create_dir_all(pasta).ok()?;
    let caminho = pasta.join(REGISTO_ARRANQUE);
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&caminho).ok()?;
    writeln!(f, "{segundos} (seconds since 1970)\n{erro}\n").ok()?;
    Some(caminho)
}

/// Tells the user that the start failed, as the program has no console in the release build: the error is written to
/// the log in the folder of the settings and shown in a native message box (`rfd`, already used by the file dialogs).
/// The dialog service of the program ([`ServicoDialogos`]) is drawn inside the window, which does not exist yet at
/// this point, so it cannot be used here.
pub fn comunicar_erro_arranque(cfg: &Configuracao, erro: &str) {
    eprintln!("Purple Pen: {erro}");
    let pasta = cfg.ficheiro_definicoes.parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir);
    let mut texto = erro.to_string();
    if let Some(registo) = registar_erro_arranque(&pasta, erro) {
        texto.push_str(&format!("\n\nLog: {}", registo.display()));
    }
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Purple Pen").set_description(texto).show();
}

/// The drawing services of Skia (`RegisterServices`).
pub fn servicos_mapa() -> MapServices {
    MapServices {
        text_metrics: Arc::new(SkiaTextMetrics),
        file_loader_provider: Arc::new(SkiaFileLoaderProvider),
        bitmap_loader: Arc::new(SkiaBitmapGraphicsLoader),
        bitmap_graphics_target_provider: Arc::new(SkiaBitmapGraphicsTargetProvider),
        pdf_converter: Some(Arc::new(pp_core::pdf_map_file::PdfMapFileConverter::new(Arc::new(
            pp_pdf::PdfConverterService,
        )))),
    }
}

/// The services of the main window: drawing, PDF (with the "Reading PDF" dialog of the PDF maps, batch 5.6),
/// dialogs, theme, web browser and, when registered ([`definir_impressao`]), the printing of the system.
pub fn servicos(dialogos: &Arc<ServicoDialogos>, tema: &Arc<Tema>) -> Services {
    let mut s = Services::new(servicos_mapa()).with_pdf_writer(Arc::new(pp_pdf::writer::PdfWriter));
    let servico: Arc<dyn DialogService> = Arc::clone(dialogos) as Arc<dyn DialogService>;
    s.dialog_service = Some(Arc::clone(&servico));
    // `Services.PdfLoadingUI`: one "Reading PDF" dialog per conversion (transient in C#).
    let carregamento: PdfLoadingStatusFactory = {
        let servico = Arc::clone(&servico);
        Arc::new(move || Arc::new(PdfLoadingUi::new(Some(Arc::clone(&servico)))) as Arc<dyn PdfLoadingStatus>)
    };
    s.map.pdf_converter = Some(Arc::new(
        PdfMapFileConverter::new(Arc::new(pp_pdf::PdfConverterService)).with_loading_status(carregamento),
    ));
    s.theme = Some(Arc::clone(tema) as Arc<dyn ThemeService>);
    s.website_launcher = Some(Arc::new(Navegador));
    s.system_has_font = Some(pp_skia::text::system_has_family);
    s.ui_language = Some(Idioma::global() as Arc<dyn UiLanguage>);
    if let Some(impressao) = bloquear(&IMPRESSAO).clone() {
        impressao.set_chooser(escolha_impressora(dialogos));
        s.document_printing = Some(impressao as Arc<dyn DocumentPrinting>);
    }
    s
}

/// The printing of the system given to the main windows made after [`definir_impressao`].
static IMPRESSAO: Mutex<Option<Arc<SystemPrinting>>> = Mutex::new(None);

/// Registers the printing of the system for the main windows made from now on (`IDocumentPrinting`, batch 5.6):
/// the program registers [`impressao_do_sistema`]; the tests of the printing register "Microsoft Print to PDF"
/// writing to a file. Without it (the tests of the other batches) there is no direct printing, and the printing
/// commands say so, as the C# does without the service.
pub fn definir_impressao(impressao: Option<Arc<SystemPrinting>>) {
    *bloquear(&IMPRESSAO) = impressao;
}

/// The printing on the default printer of the system (`WindowsDocumentPrinting`); the default printer is looked up
/// at once on a thread of its own (it may take a while), so the dialogs can show it.
pub fn impressao_do_sistema() -> Arc<SystemPrinting> {
    let impressao = Arc::new(SystemPrinting::with_default_printer());
    let procura = Arc::clone(&impressao);
    let _ = std::thread::Builder::new().name("pp-impressora".to_string()).spawn(move || procura.find_default_printer());
    impressao
}

/// The dialog that chooses the printer ([`pp_app_core::dialogs::ChangePrinterDialogViewModel`]), shown by the thread
/// that runs "Change Printer...".
fn escolha_impressora(dialogos: &Arc<ServicoDialogos>) -> PrinterChooser {
    let dialogos = Arc::downgrade(dialogos);
    Arc::new(move |escolha: &PrinterChoice| {
        let dialogos = dialogos.upgrade()?;
        let impressoras = escolha.printers.clone();
        let mut vm = ChangePrinterDialogViewModel::new(impressoras.names, impressoras.default, &escolha.current);
        vm.properties = escolha.edit_settings.clone().map(|editar| {
            PrinterPropertiesEditor::new(move |impressora| editar(impressora).map_err(|e| e.to_string()))
        });
        (dialogos.show_dialog(&mut vm) && vm.can_ok()).then_some(vm.selected)
    })
}

/// The theme service (`ThemeService`): the mode is kept in the settings and applied by the interface at its next
/// frame ([`Tema::tomar_mudanca`]).
pub struct Tema {
    modo: Mutex<String>,
    mudou: AtomicBool,
    repintar: Mutex<Option<Repintar>>,
}

impl Tema {
    /// The saved theme (`ApplySavedTheme`); "System" when none; `PROTO_THEME=dark` (measurements) starts dark
    /// without saving.
    pub fn guardado() -> Tema {
        let modo = if crate::gancho("PROTO_THEME").is_some_and(|t| t == "dark") {
            THEME_DARK.to_string()
        } else {
            UserSettings::current().theme_mode.unwrap_or_else(|| THEME_FOLLOW_SYSTEM.to_string())
        };
        Tema { modo: Mutex::new(modo), mudou: AtomicBool::new(true), repintar: Mutex::new(None) }
    }

    /// Sets the function that wakes the interface.
    pub fn definir_repintar(&self, repintar: Repintar) {
        *bloquear(&self.repintar) = Some(repintar);
    }

    /// The mode changed since the last call: the dark mode to apply (`None` follows the system).
    pub fn tomar_mudanca(&self) -> Option<Option<bool>> {
        if !self.mudou.swap(false, Ordering::SeqCst) {
            return None;
        }
        let modo = bloquear(&self.modo).clone();
        Some(match modo.as_str() {
            THEME_LIGHT => Some(false),
            THEME_DARK => Some(true),
            _ => None,
        })
    }
}

impl ThemeService for Tema {
    fn theme_mode(&self) -> String {
        bloquear(&self.modo).clone()
    }

    fn set_theme_mode(&self, mode: &str) {
        *bloquear(&self.modo) = mode.to_string();
        UserSettings::with_current(|s| s.theme_mode = Some(mode.to_string()));
        let _ = UserSettings::save_current();
        self.mudou.store(true, Ordering::SeqCst);
        if let Some(r) = bloquear(&self.repintar).as_ref() {
            r();
        }
    }
}

/// The language service (`UILanguageService`; batch 6.1): the language is kept in the settings when the user
/// chooses it, and the interface repaints at the next frame ([`Idioma::tomar_mudanca`]). One for the whole program,
/// as the current culture is.
pub struct Idioma {
    mudou: AtomicBool,
    repintar: Mutex<Option<Repintar>>,
}

static IDIOMA: std::sync::OnceLock<Arc<Idioma>> = std::sync::OnceLock::new();

impl Idioma {
    /// The language service of the program.
    pub fn global() -> Arc<Idioma> {
        Arc::clone(
            IDIOMA.get_or_init(|| Arc::new(Idioma { mudou: AtomicBool::new(false), repintar: Mutex::new(None) })),
        )
    }

    /// Sets the function that wakes the interface.
    pub fn definir_repintar(&self, repintar: Repintar) {
        *bloquear(&self.repintar) = Some(repintar);
    }

    /// The language changed since the last call.
    pub fn tomar_mudanca(&self) -> bool {
        self.mudou.swap(false, Ordering::SeqCst)
    }
}

impl UiLanguage for Idioma {
    fn language_code(&self) -> String {
        textos::idioma_atual()
    }

    /// The setter of `UILanguageService.LanguageCode`: the choice is saved to the settings, then applied.
    fn set_language_code(&self, code: &str) {
        let anterior = UserSettings::current().ui_language.unwrap_or_default();
        if anterior != code {
            UserSettings::with_current(|s| s.ui_language = Some(code.to_string()));
            let _ = UserSettings::save_current();
        }
        textos::definir_idioma(code);
        self.mudou.store(true, Ordering::SeqCst);
        if let Some(r) = bloquear(&self.repintar).as_ref() {
            r();
        }
    }
}

/// `InitUILanguage` (`Program.cs`): the language of the settings; without one (the first run) the language of the
/// system, if the program has texts for it, and English otherwise. The system language is not saved: only a choice
/// of the user is. Called once, before the window is made.
pub fn iniciar_idioma() {
    let guardado = UserSettings::current().ui_language.filter(|l| !l.is_empty());
    match guardado {
        Some(codigo) => textos::definir_idioma(&codigo),
        None => {
            if let Some(codigo) = idioma_do_sistema().and_then(|l| escolher_idioma(&l)) {
                textos::definir_idioma(&codigo);
            }
        }
    }
    // The current culture of C#: the numbers shown and printed («3,2 km»); the files of data do not use it.
    pp_core::util::set_display_decimal_separator(pp_core::reports::decimal_separator(&cultura()));
}

/// The code to use for a language of the system (`pt_PT.UTF-8`, `pt-PT`): the name as a culture name when the
/// language, or one of its parents, has texts.
pub fn escolher_idioma(sistema: &str) -> Option<String> {
    let nome = sistema.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    let tem = textos::cadeia_de_recuo(&nome).into_iter().any(textos::tem_idioma);
    tem.then_some(nome)
}

/// The culture of the program (the current culture of C#): the paper sizes, millimetres or inches, and the
/// decimal separator of the reports. The language is the one of the interface; the region is the country set in the
/// system ([`regiao_do_sistema`]), as the C# asks `RegionInfo.CurrentRegion`, so that the program in English on a
/// computer in Portugal uses A4 and millimetres. Without it, the region comes from the languages ([`cultura_de`]).
pub fn cultura() -> String {
    // The language and the country of the system are read once: on Windows they are queries of the registry.
    static SISTEMA: std::sync::OnceLock<(Option<String>, Option<String>)> = std::sync::OnceLock::new();
    let (lingua, regiao) = SISTEMA.get_or_init(|| (idioma_do_sistema(), regiao_do_sistema()));
    cultura_com_regiao(&textos::idioma_atual(), lingua.as_deref(), regiao.as_deref())
}

/// [`cultura`] for a language of the interface, a language of the system and a country of the system (`PT`).
pub fn cultura_com_regiao(idioma: &str, sistema: Option<&str>, regiao: Option<&str>) -> String {
    let cultura = cultura_de(idioma, sistema);
    match regiao {
        Some(regiao) => format!("{}-{regiao}", cultura.split('-').next().unwrap_or("en")),
        None => cultura,
    }
}

/// The country set in the system, as a code of two letters: on Windows the country or region of the settings (or the
/// one of the regional format), on macOS the region, elsewhere the variables `LC_ALL`, `LC_MEASUREMENT` and `LANG`.
fn regiao_do_sistema() -> Option<String> {
    #[cfg(windows)]
    {
        for (chave, valor) in
            [("HKCU\\Control Panel\\International\\Geo", "Name"), ("HKCU\\Control Panel\\International", "LocaleName")]
        {
            let texto = consultar_registo(chave, valor).unwrap_or_default();
            if let Some(regiao) = texto.split("REG_SZ").nth(1).and_then(|r| regiao_de(r.lines().next()?)) {
                return Some(regiao);
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let saida = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output().ok();
        if let Some(regiao) = saida.and_then(|s| regiao_de(&String::from_utf8_lossy(&s.stdout))) {
            return Some(regiao);
        }
    }
    #[cfg(not(windows))]
    ["LC_ALL", "LC_MEASUREMENT", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .and_then(|v| regiao_de(&v))
}

/// The country of a name of the system: `PT`, `pt-PT`, `en_PT.UTF-8`, `zh-Hans-CN`; `None` when it has none.
pub fn regiao_de(nome: &str) -> Option<String> {
    let nome = nome.trim().split(['.', '@']).next()?;
    let pais = |p: &&str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic());
    let partes: Vec<&str> = nome.split(['-', '_']).collect();
    // Alone, two capital letters are a country, and two small ones a language.
    let achado = match partes.as_slice() {
        [so] => Some(*so).filter(|p| p.bytes().all(|b| b.is_ascii_uppercase())).filter(pais),
        [_, resto @ ..] => resto.iter().copied().find(pais),
        [] => None,
    };
    achado.map(str::to_ascii_uppercase)
}

/// The output of `reg query` for a value, with no console window.
#[cfg(windows)]
fn consultar_registo(chave: &str, valor: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let saida = std::process::Command::new("reg")
        .args(["query", chave, "/v", valor])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&saida.stdout).into_owned())
}

/// The culture of a language of the interface when the country of the system is not known. A language with its region
/// keeps it (`pt-PT`); otherwise the region of the language of the system, when it is the same language (`en_GB.UTF-8`
/// gives `en-GB`); otherwise English is `en-US` and any other language its own region (`pt` gives `pt-PT`).
pub fn cultura_de(idioma: &str, sistema: Option<&str>) -> String {
    let idioma = idioma.replace('_', "-");
    if idioma.contains('-') {
        return idioma;
    }
    let lingua = if idioma.is_empty() { "en".to_string() } else { idioma.to_ascii_lowercase() };
    if let Some(sistema) = sistema {
        let nome = sistema.split(['.', '@']).next().unwrap_or("").replace('_', "-");
        let mut partes = nome.split('-');
        if partes.next().is_some_and(|l| l.eq_ignore_ascii_case(&lingua))
            && let Some(regiao) = partes.find(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            return format!("{lingua}-{}", regiao.to_ascii_uppercase());
        }
    }
    if lingua == "en" { "en-US".to_string() } else { format!("{lingua}-{}", lingua.to_ascii_uppercase()) }
}

/// The language of the interface of the system: the first of `PreferredUILanguages` in the registry of Windows
/// (a `reg query`, with no console window), else the variables `LC_ALL`, `LC_MESSAGES` and `LANG`.
fn idioma_do_sistema() -> Option<String> {
    #[cfg(windows)]
    {
        for (chave, valor) in [
            ("HKCU\\Control Panel\\Desktop", "PreferredUILanguages"),
            ("HKCU\\Control Panel\\Desktop\\MuiCached", "MachinePreferredUILanguages"),
        ] {
            let texto = consultar_registo(chave, valor)?;
            if let Some(linha) = texto.lines().find(|l| l.contains("REG_MULTI_SZ")) {
                let valores = linha.split("REG_MULTI_SZ").nth(1).unwrap_or("").trim();
                let primeiro = valores.split("\\0").next().unwrap_or("").trim();
                if !primeiro.is_empty() {
                    return Some(primeiro.to_string());
                }
            }
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
}

/// Opens the web pages in the browser of the system (`WebsiteLauncherService`).
pub struct Navegador;

impl WebsiteLauncher for Navegador {
    fn show_website(&self, url: &str) {
        abrir_url(url);
    }

    fn show_help_topic(&self, topic_name: &str) {
        // `HelpWebSite + "/" + topicName` of `WebsiteLauncherService.cs`.
        abrir_url(&format!("http://help.purple-pen.org/{topic_name}"));
    }
}

/// Opens a URL with the program of the system.
pub fn abrir_url(url: &str) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        eprintln!("Purple Pen: cannot open {url}: {e}");
    }
}

/// Opens a file with the program of the system (the HTML of a report, to print it from the browser).
pub fn abrir_ficheiro(caminho: &std::path::Path) {
    #[cfg(windows)]
    let r = std::process::Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(caminho).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(caminho).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(caminho).spawn();
    if let Err(e) = r {
        eprintln!("Purple Pen: cannot open {}: {e}", caminho.display());
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_temporaria(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("pp-app-servicos-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    /// The failure of the start is written to a log file in the settings folder, which is created if missing, and
    /// the next failures are appended.
    #[test]
    fn o_erro_de_arranque_fica_registado_na_pasta_de_definicoes() {
        let pasta = pasta_temporaria("registo");
        let Some(caminho) = registar_erro_arranque(&pasta, "cannot load the fonts") else {
            panic!("the log is not written");
        };
        assert_eq!(caminho.parent(), Some(pasta.as_path()));
        registar_erro_arranque(&pasta, "second error");
        let texto = std::fs::read_to_string(&caminho).unwrap_or_default();
        assert!(texto.contains("cannot load the fonts") && texto.contains("second error"), "{texto}");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    fn criar(p: &Path) -> PathBuf {
        let _ = std::fs::create_dir_all(p);
        p.to_path_buf()
    }

    /// `PP_FONTES` wins, even when the folder does not exist (the user asked for it).
    #[test]
    fn pp_fontes_tem_prioridade() {
        let raiz = pasta_temporaria("fontes-pp");
        let exe = criar(&raiz.join("bin"));
        criar(&exe.join("fonts"));
        let pedida = raiz.join("outra");
        let r = escolher_pasta_fontes(Some(pedida.clone().into_os_string()), &exe, None);
        assert_eq!(r, Some(pedida));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// The folder `fonts` beside the executable comes before the folder of the repository.
    #[test]
    fn pasta_junto_ao_executavel_antes_do_repositorio() {
        let raiz = pasta_temporaria("fontes-junto");
        let exe = criar(&raiz.join("bin"));
        let junto = criar(&exe.join("fonts"));
        let repo = criar(&raiz.join("repo"));
        assert_eq!(escolher_pasta_fontes(None, &exe, Some(&repo)), Some(junto));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// The folder of the package (`../share/purple-pen/fonts`) is used when nothing is beside the executable.
    #[cfg(not(windows))]
    #[test]
    fn pasta_do_pacote_instalado() {
        let raiz = pasta_temporaria("fontes-pacote");
        let exe = criar(&raiz.join("bin"));
        criar(&raiz.join("share").join("purple-pen").join("fonts"));
        let Some(r) = escolher_pasta_fontes(None, &exe, None) else { panic!("no folder found") };
        assert!(r.is_dir() && r.ends_with("fonts"), "{r:?}");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// The folder of the repository is the last resort, and only when the caller offers it (development builds).
    #[test]
    fn pasta_do_repositorio_so_como_ultimo_recurso() {
        let raiz = pasta_temporaria("fontes-repo");
        let exe = criar(&raiz.join("bin"));
        let repo = criar(&raiz.join("repo"));
        assert_eq!(escolher_pasta_fontes(None, &exe, Some(&repo)), Some(repo.clone()));
        assert_eq!(escolher_pasta_fontes(None, &exe, None), None, "a release build has no such fallback");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Without a folder of fonts the start fails with a message that says what is missing.
    #[test]
    fn sem_pasta_de_fontes_o_arranque_diz_o_que_falta() {
        let raiz = pasta_temporaria("fontes-falta");
        let cfg = Configuracao {
            pasta_fontes: raiz.join("fonts"),
            ficheiro_definicoes: raiz.join("definicoes.json"),
            pasta_programa: raiz.clone(),
        };
        let Err(e) = cfg.iniciar() else { panic!("the start should fail") };
        assert!(e.contains("PP_FONTES") && e.contains(&raiz.join("fonts").display().to_string()), "{e}");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
