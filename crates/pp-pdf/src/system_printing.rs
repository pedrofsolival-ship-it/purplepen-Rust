//! Printing on a printer of the operating system (phase 5, batch 5.6, decision D6): the document is a PDF file made
//! by this crate; its pages are rendered by PDFium at the resolution of the printer and sent, one at a time, to the
//! printer chosen in Windows. [`SystemPrinting`] is the `IDocumentPrinting` of the program (`WindowsDocumentPrinting`
//! of C#): it keeps the current printer, initially the default printer of the system, lists the printers and lets the
//! user choose another one through a [`PrinterChooser`] given by the interface.
//!
//! How the pages reach the printer (a deviation to ratify, see the report of the batch): the code of the workspace
//! is safe Rust (`unsafe_code = "forbid"`) and no new crate may be added, so the Win32 printing functions cannot be
//! called from here. The printing goes through the Windows Forms printing of the .NET Framework that every Windows
//! 10 and 11 has (`System.Drawing.Printing.PrintDocument`, the API of the C# `WindowsPrinter`), driven by a small
//! PowerShell script ([`SCRIPT`], run with `powershell.exe -NoProfile -NonInteractive -Command`). The script and the
//! program talk over the standard streams, one line at a time:
//! - the script checks the printer and writes `DPI <n>` (the resolution of the printer), or `ERRO <type>|<message>`
//!   (for a printer that does not exist, the `InvalidPrinterException` of .NET: "Settings to access printer 'foobar'
//!   are not valid.", the message of the C# tests);
//! - for each page it writes `PAGINA <n>`, and waits for `OK <height> <rows>,<rows>,...` or `CANCELAR` (the job is
//!   cancelled: `PrintPageEventArgs.Cancel`, the spooler drops it). The page is rendered by this program at the
//!   resolution of the printer, at most 720 dpi as in C#, in horizontal bands written to the files `faixa-0.bmp`,
//!   `faixa-1.bmp`, ... of the work folder; the answer gives the height of the page in pixels and the rows of each
//!   band, and the script draws the bands one after the other, each in its share of the paper (finding M12 of the
//!   review of gate G5: neither process holds the whole page in memory any more);
//! - at the end it writes `FIM`, `CANCELADO` or `ERRO <type>|<message>`.
//!
//! Batch 5.7-2b (review of gate G5): PowerShell is started by its full path (M7) without a console window (I2), and
//! its lines are read on a thread of their own, so that "Cancel" and a limit of silence end the process at any moment,
//! not only between pages (I3).
//!
//! The script uses `StandardPrintController`: Windows Forms shows no status window of its own (C#: the
//! `PrintControllerWithStatusDialog` of the `WindowsPrinter`); the progress window of the program takes its place.
//!
//! Each page has the paper size of the page of the PDF (the matching size of the printer, or a custom size, and the
//! orientation, as `WindowsPrinter.WinformsPaperSize`), and is drawn from the corner of the paper (the hard margins
//! are removed, as in C#).
//!
//! The printer "Microsoft Print to PDF" asks for a file name; [`SystemPrinting::print_to_file`] gives it one instead
//! (`PrinterSettings.PrintToFile`), for the tests: no test sends a job to another printer.

// On Linux and macOS the script of PowerShell is not used (batch 6.3).
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use crate::raster::{BandedPage, MAX_BAND_BYTES, rasterize_page_to_bmp_bands};
use pp_core::map_display::ColorModel;
use pp_core::pdf_print_target::PdfPrintTarget;
use pp_core::printing_abstractions::{
    DocumentPrinting, DrawPage, PrintResult, PrintingError, PrintingPaperSize, PrintingTarget,
};
use pp_core::progress::{NoProgress, ProgressSink, fraction};
#[cfg(not(windows))]
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The virtual printer of Windows that writes PDF files: the only printer that the tests print on.
pub const PRINT_TO_PDF: &str = "Microsoft Print to PDF";

/// The highest resolution at which pages are rendered for a printer (`WindowsPrinter.MaxRasterDpi`).
const MAX_RASTER_DPI: f32 = 720.0;

/// The resolution used when the printer does not give one (`WindowsPrinter.DefaultRasterDpi`).
const DEFAULT_RASTER_DPI: f32 = 600.0;

/// The text of the progress window while the pages are sent (`{0}` the page, `{1}` the number of pages, `{2}` the
/// printer).
pub const SENDING_PAGE: &str = "Sending page {0} of {1} to {2}...";

/// The PowerShell script that prints (see the module). Only single quotes: it is passed as one argument.
pub const SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing
function Enviar([string]$linha) { [Console]::Out.WriteLine($linha); [Console]::Out.Flush() }
try {
  if ($env:PP_MODO -eq 'listar') {
    foreach ($n in [System.Drawing.Printing.PrinterSettings]::InstalledPrinters) { Enviar ('IMPRESSORA ' + $n) }
    Enviar ('OMISSAO ' + (New-Object System.Drawing.Printing.PrinterSettings).PrinterName)
    Enviar 'FIM'
    exit 0
  }
  $ps = New-Object System.Drawing.Printing.PrinterSettings
  $ps.PrinterName = $env:PP_IMPRESSORA
  if ($env:PP_SAIDA) { $ps.PrintToFile = $true; $ps.PrintFileName = $env:PP_SAIDA }
  $g = $ps.CreateMeasurementGraphics()
  Enviar ('DPI ' + [Math]::Max($g.DpiX, $g.DpiY))
  $g.Dispose()
  $tamanhos = @($env:PP_TAMANHOS -split ';' | ForEach-Object { ,@($_ -split ',' | ForEach-Object { [int]$_ }) })
  $script:pagina = 0
  $script:cancelado = $false
  $doc = New-Object System.Drawing.Printing.PrintDocument
  $doc.DocumentName = $env:PP_TITULO
  $doc.PrinterSettings = $ps
  $doc.add_QueryPageSettings({
    param($s, $e)
    $t = $tamanhos[$script:pagina]
    $w = [Math]::Min($t[0], $t[1]); $h = [Math]::Max($t[0], $t[1])
    $papel = $null
    foreach ($p in $e.PageSettings.PrinterSettings.PaperSizes) { if ($p.Width -eq $w -and $p.Height -eq $h) { $papel = $p; break } }
    if ($papel -eq $null) { $papel = New-Object System.Drawing.Printing.PaperSize('Custom', $w, $h) }
    $e.PageSettings.PaperSize = $papel
    $e.PageSettings.Landscape = ($t[0] -gt $t[1])
  })
  $doc.add_PrintPage({
    param($s, $e)
    $script:pagina++
    Enviar ('PAGINA ' + $script:pagina)
    $resposta = [Console]::In.ReadLine()
    if ($resposta -eq $null -or -not $resposta.StartsWith('OK ')) { $script:cancelado = $true; $e.Cancel = $true; return }
    $partes = $resposta.Substring(3).Split(' ')
    $altura = [double]$partes[0]
    $faixas = $partes[1].Split(',')
    $t = $tamanhos[$script:pagina - 1]
    $e.Graphics.TranslateTransform(-$e.PageSettings.HardMarginX, -$e.PageSettings.HardMarginY)
    $e.Graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
    $e.Graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
    # Each band in its share of the paper; the bottom of a band and the top of the next are the same number.
    $y = 0
    for ($i = 0; $i -lt $faixas.Count; $i++) {
      $linhas = [int]$faixas[$i]
      $topo = [double]$t[1] * $y / $altura
      $fundo = [double]$t[1] * ($y + $linhas) / $altura
      $imagem = [System.Drawing.Image]::FromFile($env:PP_PASTA + '\faixa-' + $i + '.bmp')
      try { $e.Graphics.DrawImage($imagem, (New-Object System.Drawing.RectangleF(0, $topo, $t[0], ($fundo - $topo)))) } finally { $imagem.Dispose() }
      $y += $linhas
    }
    $e.HasMorePages = ($script:pagina -lt $tamanhos.Count)
  })
  # No status window of Windows Forms (PrintControllerWithStatusDialog): the program shows its own progress.
  $doc.PrintController = New-Object System.Drawing.Printing.StandardPrintController
  $doc.Print()
  $doc.Dispose()
  if ($script:cancelado) { Enviar 'CANCELADO' } else { Enviar 'FIM' }
} catch {
  $ex = $_.Exception
  while ($ex.InnerException -ne $null -and $ex -is [System.Management.Automation.MethodInvocationException]) { $ex = $ex.InnerException }
  Enviar ('ERRO ' + $ex.GetType().Name + '|' + ($ex.Message -replace '[\r\n]+', ' '))
  exit 1
}
"#;

/// The printers of the system (`PrinterSettings.InstalledPrinters`) and the default one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledPrinters {
    /// The names of the printers, in the order of the system.
    pub names: Vec<String>,
    /// The default printer (`new PrinterSettings().PrinterName`), if there is one.
    pub default: Option<String>,
}

/// Asks the user for a printer: given the printers and the current one, the chosen printer or `None` when the user
/// cancels. Called on a thread other than the one of the interface.
pub type PrinterChooser = Arc<dyn Fn(&InstalledPrinters, &str) -> Option<String> + Send + Sync>;

/// `CREATE_NO_WINDOW` (batch 5.7-2b, finding I2 of the review of gate G5): the PowerShell process gets a console of
/// its own without a window. Without it, a program without a console (the release build, `windows_subsystem =
/// "windows"`) would make Windows open a new, visible console for PowerShell at each start and each printing, and
/// closing that console would kill the job; a program with a console would share its console with PowerShell.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// How often the worker looks at the progress while it waits for the script (finding I3).
const POLL: Duration = Duration::from_millis(100);

/// The longest silence of the script (no line written) before the job is given up and the process ended (finding I3:
/// a printer that does not answer, a stopped spooler). Each line starts the count again.
const SILENCE_LIMIT: Duration = Duration::from_secs(120);

/// The PowerShell of Windows by its full path (batch 5.7-2b, finding M7 of the review of gate G5): looked up by name,
/// the folder of the program and the `PATH` would come before the system.
pub fn powershell_path() -> PathBuf {
    let root = ["SystemRoot", "windir"]
        .iter()
        .filter_map(std::env::var_os)
        .find(|r| !r.is_empty())
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// A new PowerShell process running `script`, with the standard streams piped and no console window.
fn powershell_command(script: &str) -> Command {
    let mut command = Command::new(powershell_path());
    command
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// A new PowerShell process running [`SCRIPT`].
fn script_command() -> Command {
    powershell_command(SCRIPT)
}

/// What [`ScriptProcess::next`] found.
enum Next {
    /// A line of the script (without the byte order mark and the end of line).
    Line(String),
    /// Nothing yet.
    Waiting,
    /// The script closed its output (it ended or was ended).
    Ended,
}

/// A running script (finding I3): its lines are read on a thread of their own and come through a channel, so that the
/// worker can wait for them with a limit, look at the progress meanwhile, and end the process.
struct ScriptProcess {
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
    /// When the last line came (or the process started).
    last_line: Instant,
    /// The error output of the script, read on a thread of its own, when it is piped (the list of the printers,
    /// batch 6.0).
    errors: Option<std::thread::JoinHandle<String>>,
}

impl ScriptProcess {
    fn start(command: &mut Command) -> PrintResult<ScriptProcess> {
        let mut child = command.spawn().map_err(not_available)?;
        let input = child.stdin.take();
        let Some(output) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(not_available("no output stream"));
        };
        let (send, lines) = channel();
        let reader = std::thread::Builder::new().name("pp-impressao-saida".to_string()).spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                // A byte order mark may come before the first line (the UTF-8 output of the console).
                let line = line.trim_start_matches('\u{feff}').trim_end().to_string();
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        if let Err(e) = reader {
            let _ = child.kill();
            let _ = child.wait();
            return Err(not_available(e));
        }
        let errors = child.stderr.take().and_then(|mut stream| {
            std::thread::Builder::new()
                .name("pp-impressao-erros".to_string())
                .spawn(move || {
                    let mut bytes = Vec::new();
                    let _ = std::io::Read::read_to_end(&mut stream, &mut bytes);
                    String::from_utf8_lossy(&bytes).into_owned()
                })
                .ok()
        });
        Ok(ScriptProcess { child, input, lines, last_line: Instant::now(), errors })
    }

    /// The error output of the script, once it ended (empty when it is not piped).
    fn error_text(&mut self) -> String {
        self.errors.take().and_then(|t| t.join().ok()).unwrap_or_default()
    }

    /// The next line, waiting at most `wait`.
    fn next(&mut self, wait: Duration) -> Next {
        match self.lines.recv_timeout(wait) {
            Ok(line) => {
                self.last_line = Instant::now();
                Next::Line(line)
            }
            Err(RecvTimeoutError::Timeout) => Next::Waiting,
            Err(RecvTimeoutError::Disconnected) => Next::Ended,
        }
    }

    /// How long the script has written nothing.
    fn silence(&self) -> Duration {
        self.last_line.elapsed()
    }

    /// Writes a line to the script; false when it cannot be written (the script ended).
    fn answer(&mut self, line: &str) -> bool {
        self.input.as_mut().is_some_and(|input| writeln!(input, "{line}").and_then(|()| input.flush()).is_ok())
    }

    /// Ends the process at once (the job is cancelled or given up) and waits for it: the window that its printer
    /// may have opened goes with it.
    fn stop(&mut self) {
        self.input = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Waits for the process, which has closed its output.
    fn finish(&mut self) {
        self.input = None;
        let _ = self.child.wait();
    }
}

impl Drop for ScriptProcess {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.stop();
        }
    }
}

/// The error of a script that wrote nothing for [`SILENCE_LIMIT`].
fn silent_script(limit: Duration) -> PrintingError {
    PrintingError::Failed(format!(
        "The printer did not answer for {} seconds; the printing was stopped.",
        limit.as_secs()
    ))
}

/// The error of an `ERRO <type>|<message>` line of the script: an invalid printer keeps its kind.
fn script_error(rest: &str) -> PrintingError {
    let (kind, message) = rest.split_once('|').unwrap_or(("", rest));
    if kind == "InvalidPrinterException" {
        PrintingError::InvalidPrinter(message.to_string())
    } else {
        PrintingError::Failed(message.to_string())
    }
}

/// The error of a failure to run the script.
fn not_available(e: impl std::fmt::Display) -> PrintingError {
    PrintingError::Failed(format!("The printing of the system is not available: {e}"))
}

/// The printers of the system and the default one (`PrinterSettings.InstalledPrinters`). Starts a process: never call
/// it on the thread of the interface.
pub fn installed_printers() -> PrintResult<InstalledPrinters> {
    // CUPS on Linux and macOS, no PowerShell there (batch 6.3).
    #[cfg(not(windows))]
    {
        cups::installed_printers()
    }
    #[cfg(windows)]
    {
        list_printers(script_command().env("PP_MODO", "listar"))
    }
}

/// Runs the listing of the printers with `command` (batch 6.0): the list is complete only when the script ends it with
/// `FIM`. Before, a script that ended without a word (an exception before its `try`, a PowerShell that could not
/// start its script) gave an empty list, and "Change Printer..." showed an empty dialog; now it is an error with the
/// error output of the script.
fn list_printers(command: &mut Command) -> PrintResult<InstalledPrinters> {
    let mut script = ScriptProcess::start(command.stdin(Stdio::null()).stderr(Stdio::piped()))?;
    let mut printers = InstalledPrinters::default();
    let mut complete = false;
    loop {
        match script.next(POLL) {
            Next::Line(line) => {
                if line == "FIM" {
                    complete = true;
                } else if let Some(name) = line.strip_prefix("IMPRESSORA ") {
                    printers.names.push(name.to_string());
                } else if let Some(name) = line.strip_prefix("OMISSAO ") {
                    printers.default = Some(name.to_string()).filter(|n| !n.is_empty());
                } else if let Some(rest) = line.strip_prefix("ERRO ") {
                    return Err(script_error(rest));
                }
            }
            Next::Waiting if script.silence() > SILENCE_LIMIT => {
                script.stop();
                return Err(silent_script(SILENCE_LIMIT));
            }
            Next::Waiting => {}
            Next::Ended => break,
        }
    }
    script.finish();
    if complete {
        return Ok(printers);
    }
    let errors = script.error_text();
    let errors = errors.split_whitespace().collect::<Vec<_>>().join(" ");
    let status = script.child.try_wait().ok().flatten().map(|s| s.to_string()).unwrap_or_default();
    Err(PrintingError::Failed(format!(
        "The printers of the system could not be listed ({status}): {}",
        if errors.is_empty() { "PowerShell gave no answer." } else { errors.as_str() }
    )))
}

/// The printing of Linux and macOS through CUPS (`lpstat` and `lp`), batch 6.3. Tested on Linux with a virtual
/// PDF printer of CUPS (`tests/impressao_cups.rs`); on macOS only compiled by the CI.
#[cfg(not(windows))]
mod cups {
    use super::*;

    /// The printers (`lpstat -e`) and the default one (`lpstat -d`).
    pub(super) fn installed_printers() -> PrintResult<InstalledPrinters> {
        installed_printers_with(OsStr::new("lpstat"))
    }

    /// Like [`installed_printers`], with the program of `lpstat` given (a stand-in in the tests).
    pub(super) fn installed_printers_with(lpstat: &OsStr) -> PrintResult<InstalledPrinters> {
        let listed = Command::new(lpstat)
            .arg("-e")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| PrintingError::Failed(format!("The printers of the system could not be listed: {e}")))?;
        if !listed.status.success() {
            // CUPS not running, for one: an empty list would hide it. (A success with no printers is a valid empty list.)
            let errors = String::from_utf8_lossy(&listed.stderr);
            let errors = errors.split_whitespace().collect::<Vec<_>>().join(" ");
            return Err(PrintingError::Failed(format!(
                "The printers of the system could not be listed ({}): {}",
                listed.status,
                if errors.is_empty() { "lpstat gave no message." } else { errors.as_str() }
            )));
        }
        let mut printers = InstalledPrinters::default();
        for line in String::from_utf8_lossy(&listed.stdout).lines() {
            let name = line.trim();
            if !name.is_empty() {
                printers.names.push(name.to_string());
            }
        }
        if let Ok(default) = Command::new(lpstat).arg("-d").stdin(Stdio::null()).output() {
            let text = String::from_utf8_lossy(&default.stdout).into_owned();
            // "system default destination: NAME": the text after the last colon.
            if let Some(name) = text.lines().next().and_then(|l| l.rsplit_once(':')).map(|(_, n)| n.trim()) {
                printers.default = Some(name.to_string()).filter(|n| printers.names.iter().any(|p| p == n));
            }
        }
        Ok(printers)
    }

    /// Sends the PDF file with `lp`; for a file, copies it. Each run of consecutive pages of the same size is a job of
    /// its own (`lp -P <first>-<last>`) that asks for paper of that size (`-o media=Custom.<width>x<height>`, in points,
    /// portrait): without it CUPS prints on the default paper of the printer and shrinks a page that does not fit (a
    /// Letter page on A4 came out at 97 %, changing the scale of the map). Landscape pages are turned by CUPS, not
    /// shrunk. When the sizes cannot be read, the whole file is sent without a size, as before.
    pub(super) fn print_pdf_file(job: &PrintJob<'_>, progress: &mut dyn ProgressSink) -> PrintResult<()> {
        progress.show(false);
        if progress.update("Printing", 0.0) {
            return Err(PrintingError::Cancelled);
        }
        if let Some(output) = job.output_file {
            std::fs::copy(job.pdf_path, output).map_err(|e| PrintingError::Failed(e.to_string()))?;
            return Ok(());
        }
        let sizes = crate::raster::page_sizes_of_file(job.pdf_path).unwrap_or_default();
        let jobs = lp_jobs(&sizes);
        if jobs.is_empty() {
            return run_lp(OsStr::new("lp"), job, job.title, &[]);
        }
        for (n, options) in jobs.iter().enumerate() {
            if n > 0 && progress.update("Printing", fraction(n, jobs.len())) {
                return Err(PrintingError::Cancelled);
            }
            // Several jobs: each named with its part, so that the queue of the printer tells them apart.
            let title = if jobs.len() > 1 {
                format!("{} ({}/{})", job.title, n + 1, jobs.len())
            } else {
                job.title.to_string()
            };
            run_lp(OsStr::new("lp"), job, &title, options)?;
        }
        Ok(())
    }

    /// `lp -d <printer> -t <title> <options> <file>`, with the program of `lp` given (a stand-in in the tests).
    pub(super) fn run_lp(lp: &OsStr, job: &PrintJob<'_>, title: &str, options: &[String]) -> PrintResult<()> {
        // An absolute path starts with a separator, so that a relative name that begins with "-" is not read by `lp`
        // as an option. (`--` is not used: it could not be confirmed that every `lp` accepts it.)
        let file = std::path::absolute(job.pdf_path).map_err(|e| PrintingError::Failed(e.to_string()))?;
        let result = Command::new(lp)
            .arg("-d")
            .arg(job.printer)
            .arg("-t")
            .arg(title)
            .args(options)
            .arg(&file)
            .stdin(Stdio::null())
            .output()
            .map_err(not_available)?;
        if result.status.success() {
            Ok(())
        } else {
            Err(PrintingError::Failed(String::from_utf8_lossy(&result.stderr).trim().to_string()))
        }
    }
}

/// The options of `lp` for the pages of a PDF file of the given sizes (points): one job for each run of consecutive
/// pages of the same size (rounded to the point), `-P <first>-<last> -o media=Custom.<width>x<height>`, the paper
/// portrait (the narrow side first). Empty for no pages.
pub fn lp_jobs(sizes: &[pp_graphics::geometry::SizeF]) -> Vec<Vec<String>> {
    let paper = |s: &pp_graphics::geometry::SizeF| {
        let (w, h) = (s.width.round() as i64, s.height.round() as i64);
        (w.min(h), w.max(h))
    };
    let mut jobs = Vec::new();
    let mut first = 0;
    while first < sizes.len() {
        let size = paper(&sizes[first]);
        let mut last = first;
        while last + 1 < sizes.len() && paper(&sizes[last + 1]) == size {
            last += 1;
        }
        jobs.push(vec![
            "-P".to_string(),
            format!("{}-{}", first + 1, last + 1),
            "-o".to_string(),
            format!("media=Custom.{}x{}", size.0, size.1),
        ]);
        first = last + 1;
    }
    jobs
}

/// The resolution at which the pages are rendered for a printer of `printer_dpi` (`WindowsPrinter.RasterDpi`).
pub fn raster_dpi(printer_dpi: f32) -> f32 {
    if printer_dpi <= 0.0 {
        return DEFAULT_RASTER_DPI;
    }
    let divisor = (printer_dpi / MAX_RASTER_DPI).ceil().max(1.0);
    printer_dpi / divisor
}

/// A folder of its own under the temporary folder, for the pages of one job.
fn work_folder() -> std::io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let folder = std::env::temp_dir().join(format!(
        "PurplePen-print-{}-{nanos}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// A print job: a PDF file sent to a printer.
#[derive(Debug, Clone)]
pub struct PrintJob<'a> {
    /// The printer.
    pub printer: &'a str,
    /// The PDF file.
    pub pdf_path: &'a Path,
    /// The name of the job (`PrintDocument.DocumentName`).
    pub title: &'a str,
    /// The file written by the printer instead of asking for one (`PrinterSettings.PrintToFile`).
    pub output_file: Option<&'a Path>,
}

/// Sends every page of a PDF file to a printer (see the module), reporting before each page; when `progress`
/// cancels, the job is cancelled, the file that the printer may have begun is removed, and the error is
/// [`PrintingError::Cancelled`].
pub fn print_pdf_file(job: &PrintJob<'_>, progress: &mut dyn ProgressSink) -> PrintResult<()> {
    // CUPS on Linux and macOS, no PowerShell there (batch 6.3).
    #[cfg(not(windows))]
    {
        cups::print_pdf_file(job, progress)
    }
    #[cfg(windows)]
    {
        print_windows(job, progress)
    }
}

/// The printing of Windows: the script of PowerShell (see the module).
#[cfg(windows)]
fn print_windows(job: &PrintJob<'_>, progress: &mut dyn ProgressSink) -> PrintResult<()> {
    let pdf = std::fs::read(job.pdf_path).map_err(|e| {
        PrintingError::Graphics(pp_graphics::graphics_target::GraphicsError::Io(e.kind(), e.to_string()))
    })?;
    let sizes = crate::raster::page_sizes(&pdf).map_err(|e| PrintingError::Failed(e.to_string()))?;
    if sizes.is_empty() {
        return Ok(());
    }
    // The paper sizes in hundredths of an inch.
    let hundredths = |points: f32| (f64::from(points) * 100.0 / 72.0).round() as i64;
    let sizes_text =
        sizes.iter().map(|s| format!("{},{}", hundredths(s.width), hundredths(s.height))).collect::<Vec<_>>().join(";");

    let folder = work_folder().map_err(|e| PrintingError::Failed(e.to_string()))?;
    let result = run_job(job, &pdf, &sizes_text, sizes.len(), &folder, progress);
    // Leaving a temporary file behind is harmless.
    let _ = std::fs::remove_dir_all(&folder);
    if result == Err(PrintingError::Cancelled)
        && let Some(output) = job.output_file
    {
        remove_empty_output(output);
    }
    result
}

/// How long the spooler may take to create the empty file of a cancelled job.
const CANCELLED_FILE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// A cancelled job of "Microsoft Print to PDF" leaves an empty output file, which the spooler may create a moment
/// after the job is cancelled: it is removed as soon as it appears, for at most [`CANCELLED_FILE_WAIT`]. Only for the
/// jobs given an output file (the tests); a file with content is never removed.
fn remove_empty_output(output: &Path) {
    let start = std::time::Instant::now();
    while start.elapsed() < CANCELLED_FILE_WAIT {
        if let Ok(meta) = std::fs::metadata(output) {
            if meta.len() == 0 && std::fs::remove_file(output).is_ok() {
                return;
            }
            if meta.len() > 0 {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Runs the script for a job (see [`print_pdf_file`]).
fn run_job(
    job: &PrintJob<'_>,
    pdf: &[u8],
    sizes_text: &str,
    page_count: usize,
    folder: &Path,
    progress: &mut dyn ProgressSink,
) -> PrintResult<()> {
    let mut command = script_command();
    command
        .env("PP_IMPRESSORA", job.printer)
        .env("PP_TAMANHOS", sizes_text)
        .env("PP_TITULO", job.title)
        .env("PP_PASTA", folder)
        .env_remove("PP_MODO");
    match job.output_file {
        Some(output) => command.env("PP_SAIDA", output),
        None => command.env_remove("PP_SAIDA"),
    };
    let mut script = ScriptProcess::start(&mut command)?;
    drive_job(&mut script, job, pdf, page_count, folder, progress, SILENCE_LIMIT)
}

/// Talks to the printing script of a job (see the module) until it ends. While the script writes nothing (it checks
/// the printer, starts or ends the document, draws a page, or its printer shows a window), the progress is looked at
/// every [`POLL`]: when the user cancels, or when the script stays silent for `silence_limit`, the process is ended at
/// once (batch 5.7-2b, finding I3 of the review of gate G5; before it, the worker waited for the next line without a
/// limit and the cancelling was only seen between pages).
fn drive_job(
    script: &mut ScriptProcess,
    job: &PrintJob<'_>,
    pdf: &[u8],
    page_count: usize,
    folder: &Path,
    progress: &mut dyn ProgressSink,
    silence_limit: Duration,
) -> PrintResult<()> {
    let mut dpi = DEFAULT_RASTER_DPI;
    let mut outcome: Option<PrintResult<()>> = None;
    // Between the check of the printer (`DPI`) and the first page the document is started, and a printer that writes
    // a file ("Microsoft Print to PDF") asks the user for its name in a window of its own: no limit there when the job
    // gives no file, the user may take long to choose (the "Cancel" of the progress still ends the script).
    let mut asking_for_file = false;
    loop {
        let line = match script.next(POLL) {
            Next::Line(line) => line,
            Next::Waiting => {
                if outcome.is_none() && progress.cancelled() {
                    script.stop();
                    return Err(PrintingError::Cancelled);
                }
                if !asking_for_file && script.silence() > silence_limit {
                    script.stop();
                    return outcome.unwrap_or_else(|| Err(silent_script(silence_limit)));
                }
                continue;
            }
            Next::Ended => break,
        };
        asking_for_file = false;
        if let Some(value) = line.strip_prefix("DPI ") {
            dpi = raster_dpi(value.trim().parse().unwrap_or(0.0));
            asking_for_file = job.output_file.is_none();
        } else if let Some(value) = line.strip_prefix("PAGINA ") {
            let page: usize = value.trim().parse().unwrap_or(0);
            let info = SENDING_PAGE
                .replace("{0}", &page.to_string())
                .replace("{1}", &page_count.to_string())
                .replace("{2}", job.printer);
            let answer = if progress.update(&info, fraction(page.saturating_sub(1), page_count)) {
                CANCEL.to_string()
            } else {
                remove_bands(folder);
                match rasterize_page_to_bmp_bands(pdf, page.saturating_sub(1), dpi, folder, MAX_BAND_BYTES) {
                    // The rendering of the page cannot be interrupted; a cancelling during it is seen here.
                    Ok(_) if progress.cancelled() => CANCEL.to_string(),
                    Ok(banded) => page_answer(&banded),
                    Err(e) => {
                        outcome = Some(Err(PrintingError::Failed(e.to_string())));
                        CANCEL.to_string()
                    }
                }
            };
            if !script.answer(&answer) {
                break;
            }
        } else if line == "FIM" {
            outcome.get_or_insert(Ok(()));
        } else if line == "CANCELADO" {
            outcome.get_or_insert(Err(PrintingError::Cancelled));
        } else if let Some(rest) = line.strip_prefix("ERRO ") {
            outcome.get_or_insert(Err(script_error(rest)));
        }
    }
    script.finish();
    outcome.unwrap_or_else(|| Err(not_available("the printing script stopped without an answer")))
}

/// The answer that cancels the job.
const CANCEL: &str = "CANCELAR";

/// The answer for a page rendered in bands: `OK <height> <rows>,<rows>,...` (see the module).
pub fn page_answer(page: &BandedPage) -> String {
    let rows = page.bands.iter().map(|b| b.rows.to_string()).collect::<Vec<_>>().join(",");
    format!("OK {} {rows}", page.height)
}

/// Removes the band files of the previous page from the work folder, so that a page never draws a band of another.
fn remove_bands(folder: &Path) {
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("faixa-") && name.ends_with(".bmp") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// What [`SystemPrinting`] keeps.
#[derive(Default)]
struct State {
    /// The current printer; `None` until the default printer is known.
    printer: Option<String>,
    /// The file that the printer writes instead of asking for one ([`SystemPrinting::print_to_file`]).
    output_file: Option<PathBuf>,
    /// Asks the user for a printer.
    chooser: Option<PrinterChooser>,
}

/// The printing on a printer of the system (`WindowsDocumentPrinting`, see the module): the printer can be changed;
/// a document is printed by making a PDF file and sending it ([`DocumentPrinting::print_using_pdf`] is true).
#[derive(Default)]
pub struct SystemPrinting {
    state: Mutex<State>,
}

impl SystemPrinting {
    /// The printing on the default printer of the system, found when it is first needed or by
    /// [`SystemPrinting::find_default_printer`] (C#: `new PrinterSettings()`).
    pub fn with_default_printer() -> SystemPrinting {
        SystemPrinting::default()
    }

    /// The printing on a given printer.
    pub fn with_printer(printer: &str) -> SystemPrinting {
        SystemPrinting { state: Mutex::new(State { printer: Some(printer.to_string()), ..State::default() }) }
    }

    /// The printer writes this file instead of asking for one (`PrinterSettings.PrintToFile`): for "Microsoft
    /// Print to PDF" in the tests.
    pub fn print_to_file(self, output_file: impl Into<PathBuf>) -> SystemPrinting {
        self.lock().output_file = Some(output_file.into());
        self
    }

    /// Sets the function that asks the user for a printer (the dialog of the interface).
    pub fn set_chooser(&self, chooser: PrinterChooser) {
        self.lock().chooser = Some(chooser);
    }

    /// Finds the default printer of the system if it is not known yet (starts a process: call it on a thread other
    /// than the one of the interface).
    pub fn find_default_printer(&self) {
        if self.lock().printer.is_some() {
            return;
        }
        let default = installed_printers().ok().and_then(|p| p.default).unwrap_or_default();
        let mut state = self.lock();
        if state.printer.is_none() {
            state.printer = Some(default);
        }
    }

    /// The state, locked only for a moment.
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The current printer, found first when needed.
    fn printer(&self) -> String {
        self.find_default_printer();
        self.lock().printer.clone().unwrap_or_default()
    }
}

impl DocumentPrinting for SystemPrinting {
    fn can_change_printer(&self) -> bool {
        true
    }

    /// The current printer; empty while the default printer is not known yet.
    fn current_printer_name(&self) -> String {
        self.lock().printer.clone().unwrap_or_default()
    }

    /// Lists the printers and asks the chooser (the dialog of the interface); true when the user chose a printer.
    fn change_printer_dialog(&self) -> PrintResult<bool> {
        let chooser = self.lock().chooser.clone();
        let Some(chooser) = chooser else {
            return Ok(false);
        };
        let printers = installed_printers()?;
        let current = self.printer();
        match chooser(&printers, &current) {
            Some(printer) => {
                self.lock().printer = Some(printer);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn print_using_pdf(&self) -> bool {
        true
    }

    /// A target that makes a PDF file and sends it to the current printer at the end of the printing.
    fn get_printing_target(&self, color_model: ColorModel) -> PrintResult<Box<dyn PrintingTarget>> {
        let printer = self.printer();
        let output_file = self.lock().output_file.clone();
        let folder = work_folder().map_err(|e| PrintingError::Failed(e.to_string()))?;
        let pdf_path = folder.join("PurplePen.pdf");
        let target = PdfPrintTarget::new(
            &pdf_path.to_string_lossy(),
            color_model == ColorModel::CMYK,
            Arc::new(crate::writer::PdfWriter),
        );
        Ok(Box::new(SystemPrintTarget { target, printer, output_file, folder, pdf_path, title: String::new() }))
    }

    fn print_pdf(&self, path_name: &str, title: &str, progress: &mut dyn ProgressSink) -> PrintResult<()> {
        let printer = self.printer();
        let output_file = self.lock().output_file.clone();
        let job =
            PrintJob { printer: &printer, pdf_path: Path::new(path_name), title, output_file: output_file.as_deref() };
        print_pdf_file(&job, progress)
    }
}

/// The printing target of [`SystemPrinting::get_printing_target`] (`WindowsPrinter`): the pages go into a temporary
/// PDF file, which is sent to the printer at the end of the printing (C#: `EndPrinting` prints the recorded pages,
/// and a printer that does not exist fails there).
pub struct SystemPrintTarget {
    /// The PDF file of the pages.
    target: PdfPrintTarget,
    /// The printer.
    printer: String,
    /// The file written by the printer instead of asking for one.
    output_file: Option<PathBuf>,
    /// The temporary folder of the PDF file, removed at the end.
    folder: PathBuf,
    /// The PDF file.
    pdf_path: PathBuf,
    /// The name of the job.
    title: String,
}

impl PrintingTarget for SystemPrintTarget {
    fn start_printing(&mut self, document_title: &str, page_count: i32) -> PrintResult<()> {
        self.title = document_title.to_string();
        self.target.start_printing(document_title, page_count)
    }

    fn get_printer_dpi(&self) -> f32 {
        self.target.get_printer_dpi()
    }

    fn end_printing(&mut self) -> PrintResult<()> {
        let result = self.target.end_printing().and_then(|()| {
            let job = PrintJob {
                printer: &self.printer,
                pdf_path: &self.pdf_path,
                title: &self.title,
                output_file: self.output_file.as_deref(),
            };
            print_pdf_file(&job, &mut NoProgress)
        });
        // Leaving a temporary file behind is harmless.
        let _ = std::fs::remove_dir_all(&self.folder);
        result
    }

    fn print_page(
        &mut self,
        page_number: i32,
        paper_size: &PrintingPaperSize,
        draw_page: &mut DrawPage<'_>,
    ) -> PrintResult<()> {
        self.target.print_page(page_number, paper_size, draw_page)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn lp_asks_for_the_paper_of_each_run_of_pages() {
        let size = |w, h| pp_graphics::geometry::SizeF::new(w, h);
        assert!(lp_jobs(&[]).is_empty());
        let jobs = lp_jobs(&[size(595.28, 841.89), size(841.89, 595.28), size(612.0, 792.0), size(595.0, 842.0)]);
        let text: Vec<String> = jobs.iter().map(|j| j.join(" ")).collect();
        assert_eq!(
            text,
            [
                "-P 1-2 -o media=Custom.595x842", // A4 portrait and landscape: the same paper, turned by CUPS
                "-P 3-3 -o media=Custom.612x792",
                "-P 4-4 -o media=Custom.595x842",
            ]
        );
    }

    #[test]
    fn the_answer_of_a_page_gives_its_height_and_the_rows_of_each_band() {
        let band = |top, rows| crate::raster::BandFile { path: PathBuf::new(), top, rows };
        let page = BandedPage { width: 5100, height: 1700, bands: vec![band(0, 822), band(822, 822), band(1644, 56)] };
        assert_eq!(page_answer(&page), "OK 1700 822,822,56");
    }

    #[test]
    fn raster_dpi_as_the_windows_printer_of_csharp() {
        assert_eq!(600.0, raster_dpi(600.0));
        assert_eq!(720.0, raster_dpi(720.0));
        assert_eq!(600.0, raster_dpi(1200.0));
        assert_eq!(720.0, raster_dpi(1440.0));
        assert_eq!(600.0, raster_dpi(0.0));
    }

    #[test]
    fn errors_of_the_script_keep_their_kind() {
        assert_eq!(
            PrintingError::InvalidPrinter("Settings to access printer 'foobar' are not valid.".to_string()),
            script_error("InvalidPrinterException|Settings to access printer 'foobar' are not valid.")
        );
        assert_eq!(PrintingError::Failed("disk full".to_string()), script_error("IOException|disk full"));
    }

    #[test]
    fn the_script_has_no_double_quote() {
        // It is passed as one argument of the command line.
        assert!(!SCRIPT.contains('"'));
    }

    /// Finding M7: PowerShell is the one of the system, by its full path. Only on Windows: elsewhere `C:\Windows` is
    /// not an absolute path and the separators of the path are not backslashes.
    #[test]
    #[cfg_attr(not(windows), ignore = "the path of PowerShell is a path of Windows")]
    fn powershell_is_looked_up_by_its_full_path() {
        let path = powershell_path();
        assert!(path.is_absolute(), "{}", path.display());
        assert!(path.ends_with(r"System32\WindowsPowerShell\v1.0\powershell.exe"), "{}", path.display());
        if cfg!(windows) {
            assert!(path.is_file(), "{} does not exist", path.display());
        }
    }

    /// Finding I2: the PowerShell of the printing has a console of its own (only itself in the list of the processes
    /// of its console) and that console has no window. Without `CREATE_NO_WINDOW` it shares the console of the tests
    /// (several processes); in the release build, which has no console, Windows would give it a new, visible one.
    #[cfg(windows)]
    #[test]
    fn the_powershell_of_the_printing_has_a_console_of_its_own_without_window() {
        const PROBE: &str = "Add-Type -Namespace PP -Name K -MemberDefinition '[DllImport(\"kernel32.dll\")] public \
            static extern System.IntPtr GetConsoleWindow(); [DllImport(\"kernel32.dll\")] public static extern uint \
            GetConsoleProcessList(uint[] l, uint n);'; $l = New-Object 'uint32[]' 64; [Console]::Out.WriteLine('JANELA ' \
            + [PP.K]::GetConsoleWindow().ToInt64() + ' PROCESSOS ' + [PP.K]::GetConsoleProcessList($l, 64))";
        let output = powershell_command(PROBE).stdin(Stdio::null()).output().unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!("JANELA 0 PROCESSOS 1", text.trim(), "the console of PowerShell (exit {:?})", output.status);
    }

    /// Batch 6.0: a listing that ends without `FIM` is an error with the error output of the script, not an empty list
    /// (before, "Change Printer..." then showed an empty dialog).
    #[cfg(windows)]
    #[test]
    fn a_listing_without_fim_is_an_error_not_an_empty_list() {
        let result = list_printers(&mut powershell_command("exit 0"));
        assert!(matches!(&result, Err(PrintingError::Failed(m)) if m.contains("no answer")), "{result:?}");
        let result = list_printers(&mut powershell_command(
            "$ErrorActionPreference = 'Stop'; throw 'PP-LISTA-FALHOU'; [Console]::Out.WriteLine('FIM')",
        ));
        assert!(matches!(&result, Err(PrintingError::Failed(m)) if m.contains("PP-LISTA-FALHOU")), "{result:?}");
        let result = list_printers(&mut powershell_command(
            "[Console]::Out.WriteLine('IMPRESSORA A'); [Console]::Out.WriteLine('OMISSAO A'); [Console]::Out.WriteLine('FIM')",
        ));
        assert_eq!(Ok(InstalledPrinters { names: vec!["A".to_string()], default: Some("A".to_string()) }), result);
    }

    /// A progress that cancels from a given moment, without any update (the script writes no line).
    struct CancelFrom(Instant);

    impl ProgressSink for CancelFrom {
        fn show(&mut self, _known_duration: bool) {}
        fn update(&mut self, _info: &str, _fraction_done: f64) -> bool {
            false
        }
        fn cancelled(&mut self) -> bool {
            Instant::now() >= self.0
        }
        fn end(&mut self) {}
    }

    /// A script that writes nothing for 20 s (a printer that does not answer, a window of the driver).
    fn silent_script_process() -> ScriptProcess {
        ScriptProcess::start(&mut powershell_command("Start-Sleep -Seconds 20; [Console]::Out.WriteLine('FIM')"))
            .unwrap()
    }

    fn job_of_no_printer() -> PrintJob<'static> {
        PrintJob { printer: "none", pdf_path: Path::new("none.pdf"), title: "test", output_file: None }
    }

    /// Finding I3: "Cancel" ends the script at once, also while it writes nothing (inside a page, at the start or the
    /// end of the document); before, the worker waited for its next line.
    #[cfg(windows)]
    #[test]
    fn cancelling_ends_the_script_at_once_while_it_writes_nothing() {
        let mut script = silent_script_process();
        let cancel = Instant::now() + Duration::from_secs(2);
        let page = std::env::temp_dir().join("pp-5-7-2b-none");
        let result =
            drive_job(&mut script, &job_of_no_printer(), &[], 1, &page, &mut CancelFrom(cancel), SILENCE_LIMIT);
        let late = Instant::now().saturating_duration_since(cancel);
        assert_eq!(Err(PrintingError::Cancelled), result);
        assert!(late < Duration::from_secs(1), "the cancelling took {late:?}");
        assert!(script.child.try_wait().unwrap().is_some(), "the process of the script was ended");
    }

    /// Finding I3: a script that stays silent for the limit is ended, and the job fails.
    #[cfg(windows)]
    #[test]
    fn a_silent_script_is_ended_after_the_limit() {
        let mut script = silent_script_process();
        let limit = Duration::from_secs(3);
        let start = Instant::now();
        let page = std::env::temp_dir().join("pp-5-7-2b-none");
        let result = drive_job(&mut script, &job_of_no_printer(), &[], 1, &page, &mut NoProgress, limit);
        assert_eq!(Err(silent_script(limit)), result);
        assert!(start.elapsed() < Duration::from_secs(6), "the limit took {:?}", start.elapsed());
        assert!(script.child.try_wait().unwrap().is_some(), "the process of the script was ended");
    }

    /// Finding I3: after the check of the printer, a job without an output file may wait for the user to name the file
    /// in the window of the printer: the limit does not apply there; with an output file it does.
    #[cfg(windows)]
    #[test]
    fn no_limit_while_the_printer_may_ask_for_the_file_name() {
        // The limit has to be longer than the start of PowerShell (more than 2 s on a busy server of the CI) and
        // shorter than the silence after `DPI`.
        const SCRIPT_OF_TEST: &str =
            "[Console]::Out.WriteLine('DPI 600'); Start-Sleep -Seconds 10; [Console]::Out.WriteLine('FIM')";
        let limit = Duration::from_secs(4);
        let page = std::env::temp_dir().join("pp-5-7-2b-none");
        let mut script = ScriptProcess::start(&mut powershell_command(SCRIPT_OF_TEST)).unwrap();
        let result = drive_job(&mut script, &job_of_no_printer(), &[], 1, &page, &mut NoProgress, limit);
        assert_eq!(Ok(()), result, "without an output file");
        let output = std::env::temp_dir().join("pp-5-7-2b-none.pdf");
        let job = PrintJob { output_file: Some(&output), ..job_of_no_printer() };
        let mut script = ScriptProcess::start(&mut powershell_command(SCRIPT_OF_TEST)).unwrap();
        let result = drive_job(&mut script, &job, &[], 1, &page, &mut NoProgress, limit);
        assert_eq!(Err(silent_script(limit)), result, "with an output file");
    }
}

/// The CUPS side with stand-in scripts of `lpstat` and `lp` (no CUPS needed).
#[cfg(all(test, not(windows)))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod cups_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Writing a script while another thread starts a process fails with "text file busy" (the child that is
    /// forked holds the open file for a moment), so these tests run one at a time.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// A new folder of its own for each test, and the lock that keeps the tests in turn.
    fn folder(name: &str) -> (MutexGuard<'static, ()>, PathBuf) {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let p = std::env::temp_dir().join(format!("pp-cups-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        (turn, p)
    }

    /// An executable shell script in the folder.
    fn script(folder: &Path, name: &str, body: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn a_failing_lpstat_is_an_error_with_its_message() {
        let (_turn, dir) = folder("lpstat-falha");
        let lpstat = script(
            &dir,
            "lpstat",
            "echo '  lpstat: Unable to connect to server   (scheduler not running)' >&2\nexit 1",
        );
        match cups::installed_printers_with(lpstat.as_os_str()) {
            Err(PrintingError::Failed(text)) => {
                assert!(text.contains("lpstat: Unable to connect to server (scheduler not running)"), "{text}");
            }
            other => panic!("expected an error: {other:?}"),
        }
    }

    #[test]
    fn an_lpstat_that_lists_nothing_is_an_empty_list() {
        let (_turn, dir) = folder("lpstat-vazio");
        let lpstat = script(
            &dir,
            "lpstat",
            "case \"$1\" in -e) exit 0;; *) echo 'no system default destination'; exit 0;; esac",
        );
        let printers = cups::installed_printers_with(lpstat.as_os_str()).unwrap();
        assert!(printers.names.is_empty() && printers.default.is_none());
    }

    #[test]
    fn lp_gets_an_absolute_path_that_cannot_be_read_as_an_option() {
        let (_turn, dir) = folder("lp-argumentos");
        let log = dir.join("argumentos.txt");
        let lp = script(&dir, "lp", &format!("for a in \"$@\"; do echo \"$a\"; done > '{}'", log.display()));
        let pdf = PathBuf::from("-relativo.pdf");
        let job = PrintJob { printer: "impressora", pdf_path: &pdf, title: "ensaio", output_file: None };
        cups::run_lp(lp.as_os_str(), &job, "ensaio", &["-P".to_string(), "1-1".to_string()]).unwrap();
        let args: Vec<String> = std::fs::read_to_string(&log).unwrap().lines().map(str::to_string).collect();
        assert_eq!(&args[..6], ["-d", "impressora", "-t", "ensaio", "-P", "1-1"]);
        let file = args.last().unwrap();
        assert_eq!(args.len(), 7, "{args:?}");
        assert!(Path::new(file).is_absolute() && file.ends_with("-relativo.pdf"), "{file}");
    }
}
