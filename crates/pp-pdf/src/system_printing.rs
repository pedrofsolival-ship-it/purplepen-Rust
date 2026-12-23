//! Printing on a printer of the operating system (phase 5, batch 5.6, decision D6): the document is a PDF file made
//! by this crate; its pages are rendered by PDFium at the resolution of the printer and sent, one at a time, to the
//! printer chosen in Windows. [`SystemPrinting`] is the `IDocumentPrinting` of the program (`WindowsDocumentPrinting`
//! of C#): it keeps the current printer, initially the default printer of the system, lists the printers and lets the
//! user choose another one through a [`PrinterChooser`] given by the interface.
//!
//! How the pages reach the printer of Windows: a thread of its own ([`PrinterThread`]) opens the printer and starts the
//! document with the functions of Windows ([`pp_impressao_windows`]), and talks to the program through two channels:
//! - it opens the printer and sends [`Event::Dpi`] (its resolution), or [`Event::End`] with the error (for a printer
//!   that does not exist, "Settings to access printer 'foobar' are not valid.", the message of the C# tests);
//! - for each page it sends [`Event::Page`], and waits for the page ([`BandedPage`]) or for nothing more (the job is
//!   cancelled, the spooler drops it). The page is rendered by this program at the resolution of the printer, at most
//!   720 dpi as in C#, in horizontal bands written to files of the work folder; the thread draws the bands one after
//!   the other, each in its share of the paper (finding M12 of the review of gate G5: the whole page is never in
//!   memory);
//! - at the end it sends [`Event::End`].
//!
//! A function of Windows may wait for a long time (a printer that does not answer, a window of the driver) and cannot be
//! interrupted. "Cancel" and a limit of silence therefore leave the thread behind at any moment, not only between pages
//! (finding I3): when its function returns, it finds the job cancelled and drops it.
//!
//! Until version 0.4.8 a PowerShell script did this through the Windows Forms printing, because the code of the
//! workspace is safe Rust; the calls to Windows now have a small crate of their own, which also opens the window of the
//! driver with the tray, the quality and the two sides ([`PrinterChoice::edit_settings`]).
//!
//! Each page has the paper size of the page of the PDF (the matching size of the printer, or a custom size, and the
//! orientation, as `WindowsPrinter.WinformsPaperSize`), and is drawn from the corner of the paper (the hard margins
//! are removed, as in C#).
//!
//! The printer "Microsoft Print to PDF" asks for a file name; [`SystemPrinting::print_to_file`] gives it one instead
//! (`PrinterSettings.PrintToFile`), for the tests: no test sends a job to another printer.

// On Linux and macOS the thread of the printer is only used by the tests (batch 6.3: CUPS prints there).
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use crate::raster::{BandedPage, MAX_BAND_BYTES, rasterize_page_to_bmp_bands};
use pp_core::map_display::ColorModel;
use pp_core::pdf_print_target::PdfPrintTarget;
use pp_core::printing_abstractions::{
    DocumentPrinting, DrawPage, PrintResult, PrintingError, PrintingPaperSize, PrintingTarget,
};
use pp_core::progress::{NoProgress, ProgressSink, fraction};
use std::collections::HashMap;
#[cfg(not(windows))]
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
#[cfg(not(windows))]
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The settings of a printer chosen by the user in the window of its driver: the tray, the quality, the two sides...
pub use pp_impressao_windows::Definicoes as PrinterSettings;

/// The virtual printer of Windows that writes PDF files: the only printer that the tests print on.
pub const PRINT_TO_PDF: &str = "Microsoft Print to PDF";

/// The highest resolution at which pages are rendered for a printer (`WindowsPrinter.MaxRasterDpi`).
const MAX_RASTER_DPI: f32 = 720.0;

/// The resolution used when the printer does not give one (`WindowsPrinter.DefaultRasterDpi`).
const DEFAULT_RASTER_DPI: f32 = 600.0;

/// The text of the progress window while the pages are sent (`{0}` the page, `{1}` the number of pages, `{2}` the
/// printer).
pub const SENDING_PAGE: &str = "Sending page {0} of {1} to {2}...";

/// The printers of the system (`PrinterSettings.InstalledPrinters`) and the default one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstalledPrinters {
    /// The names of the printers, in the order of the system.
    pub names: Vec<String>,
    /// The default printer (`new PrinterSettings().PrinterName`), if there is one.
    pub default: Option<String>,
}

/// Opens the window of the driver of a printer for its settings (the tray, the quality, the two sides...), and waits for
/// it; what the user chooses there is used by the next jobs of that printer. Call it on a thread other than the one of
/// the interface.
pub type SettingsEditor = Arc<dyn Fn(&str) -> PrintResult<()> + Send + Sync>;

/// What a [`PrinterChooser`] shows.
#[derive(Clone)]
pub struct PrinterChoice {
    /// The printers.
    pub printers: InstalledPrinters,
    /// The current printer.
    pub current: String,
    /// Changes the settings of a printer; `None` where the system has no such window (Linux and macOS, where the
    /// printing follows the settings of the printer in CUPS).
    pub edit_settings: Option<SettingsEditor>,
}

/// Asks the user for a printer: the chosen printer, or `None` when the user cancels. Called on a thread other than the
/// one of the interface.
pub type PrinterChooser = Arc<dyn Fn(&PrinterChoice) -> Option<String> + Send + Sync>;

/// How often the worker looks at the progress while it waits for the printer (finding I3).
const POLL: Duration = Duration::from_millis(100);

/// The longest silence of the printer before the job is given up (finding I3: a printer that does not answer, a stopped
/// spooler). Each event starts the count again.
const SILENCE_LIMIT: Duration = Duration::from_secs(120);

/// What the thread of the printer tells (see the module).
#[derive(Debug)]
enum Event {
    /// The printer is open: its resolution, in dots per inch.
    Dpi(f32),
    /// The document has begun, or its last page was drawn: the page needed now, from 0.
    Page(usize),
    /// The job ended.
    End(PrintResult<()>),
}

/// The side of the thread of the printer.
struct PrinterLink {
    events: Sender<Event>,
    pages: Receiver<BandedPage>,
    stopped: Arc<AtomicBool>,
}

impl PrinterLink {
    /// Asks for a page and waits for it; the error when the job was cancelled.
    fn page(&self, index: usize) -> PrintResult<BandedPage> {
        let _ = self.events.send(Event::Page(index));
        self.pages.recv().map_err(|_| PrintingError::Cancelled)
    }

    /// The error when the job was cancelled meanwhile.
    fn check(&self) -> PrintResult<()> {
        if self.stopped.load(Ordering::SeqCst) { Err(PrintingError::Cancelled) } else { Ok(()) }
    }
}

/// A job on a thread of its own (finding I3): its events come through a channel, so that the worker can wait for them
/// with a limit, look at the progress meanwhile, and leave the thread behind.
struct PrinterThread {
    events: Receiver<Event>,
    pages: Option<Sender<BandedPage>>,
    stopped: Arc<AtomicBool>,
    /// When the last event came (or the thread started).
    last_event: Instant,
}

impl PrinterThread {
    /// Runs `job` on a new thread; what it returns is its [`Event::End`].
    fn start(job: impl FnOnce(&PrinterLink) -> PrintResult<()> + Send + 'static) -> PrintResult<PrinterThread> {
        let (send_event, events) = channel();
        let (send_page, pages) = channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let link = PrinterLink { events: send_event, pages, stopped: Arc::clone(&stopped) };
        std::thread::Builder::new()
            .name("pp-impressao".to_string())
            .spawn(move || {
                let result = job(&link);
                let _ = link.events.send(Event::End(result));
            })
            .map_err(not_available)?;
        Ok(PrinterThread { events, pages: Some(send_page), stopped, last_event: Instant::now() })
    }

    /// Cancels the job: the thread ends as soon as the function of Windows it is in returns.
    fn stop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        self.pages = None;
    }
}

impl Drop for PrinterThread {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The error of a printer that told nothing for [`SILENCE_LIMIT`].
fn silent_printer(limit: Duration) -> PrintingError {
    PrintingError::Failed(format!(
        "The printer did not answer for {} seconds; the printing was stopped.",
        limit.as_secs()
    ))
}

/// The error of a function of Windows: an invalid printer keeps its kind.
fn windows_error(e: pp_impressao_windows::Erro) -> PrintingError {
    match e {
        pp_impressao_windows::Erro::ImpressoraInvalida(_) => PrintingError::InvalidPrinter(e.to_string()),
        pp_impressao_windows::Erro::Cancelado => PrintingError::Cancelled,
        pp_impressao_windows::Erro::Sistema(..) => PrintingError::Failed(e.to_string()),
    }
}

/// The error of a printing that could not start.
fn not_available(e: impl std::fmt::Display) -> PrintingError {
    PrintingError::Failed(format!("The printing of the system is not available: {e}"))
}

/// The printers of the system and the default one (`PrinterSettings.InstalledPrinters`). It may wait for
/// the spooler or a process: never call it on the thread of the interface.
pub fn installed_printers() -> PrintResult<InstalledPrinters> {
    // CUPS on Linux and macOS (batch 6.3).
    #[cfg(not(windows))]
    {
        cups::installed_printers()
    }
    #[cfg(windows)]
    {
        let (names, default) = pp_impressao_windows::impressoras().map_err(windows_error)?;
        Ok(InstalledPrinters { names, default })
    }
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
    /// The settings chosen by the user for this printer; `None` for its own (always on Linux and macOS).
    pub settings: Option<&'a PrinterSettings>,
}

/// Sends every page of a PDF file to a printer (see the module), reporting before each page; when `progress`
/// cancels, the job is cancelled, the file that the printer may have begun is removed, and the error is
/// [`PrintingError::Cancelled`].
pub fn print_pdf_file(job: &PrintJob<'_>, progress: &mut dyn ProgressSink) -> PrintResult<()> {
    // CUPS on Linux and macOS (batch 6.3).
    #[cfg(not(windows))]
    {
        cups::print_pdf_file(job, progress)
    }
    #[cfg(windows)]
    {
        print_windows(job, progress)
    }
}

/// The printing of Windows (see the module).
#[cfg(windows)]
fn print_windows(job: &PrintJob<'_>, progress: &mut dyn ProgressSink) -> PrintResult<()> {
    use pp_impressao_windows::Trabalho;
    use pp_impressao_windows::papel::Pagina;
    let pdf = std::fs::read(job.pdf_path).map_err(|e| {
        PrintingError::Graphics(pp_graphics::graphics_target::GraphicsError::Io(e.kind(), e.to_string()))
    })?;
    let sizes = crate::raster::page_sizes(&pdf).map_err(|e| PrintingError::Failed(e.to_string()))?;
    if sizes.is_empty() {
        return Ok(());
    }
    // The paper sizes in hundredths of an inch.
    let hundredths = |points: f32| (f64::from(points) * 100.0 / 72.0).round() as i32;
    let papers: Vec<Pagina> =
        sizes.iter().map(|s| Pagina { largura: hundredths(s.width), altura: hundredths(s.height) }).collect();

    let folder = work_folder().map_err(|e| PrintingError::Failed(e.to_string()))?;
    let (printer, title) = (job.printer.to_string(), job.title.to_string());
    let (output, settings) = (job.output_file.map(Path::to_path_buf), job.settings.cloned());
    let result = PrinterThread::start(move |link| {
        let mut document = Trabalho::abrir(&printer, settings.as_ref()).map_err(windows_error)?;
        let _ = link.events.send(Event::Dpi(document.resolucao() as f32));
        document.comecar(&title, output.as_deref()).map_err(windows_error)?;
        for (index, &paper) in papers.iter().enumerate() {
            let page = link.page(index)?;
            document.comecar_pagina(paper).map_err(windows_error)?;
            for band in &page.bands {
                link.check()?;
                let bmp = std::fs::read(&band.path).map_err(|e| PrintingError::Failed(e.to_string()))?;
                let share = |row: u32| f64::from(row) / f64::from(page.height);
                document.desenhar_faixa(&bmp, share(band.top), share(band.top + band.rows)).map_err(windows_error)?;
            }
            document.acabar_pagina().map_err(windows_error)?;
        }
        link.check()?;
        document.acabar().map_err(windows_error)
    })
    .and_then(|mut thread| drive_job(&mut thread, job, &pdf, sizes.len(), &folder, progress, SILENCE_LIMIT));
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

/// Talks to the thread of the printer of a job (see the module) until it ends. While the thread tells nothing (it checks
/// the printer, starts or ends the document, draws a page, or its printer shows a window), the progress is looked at
/// every [`POLL`]: when the user cancels, or when the printer stays silent for `silence_limit`, the thread is left
/// behind at once (finding I3 of the review of gate G5).
fn drive_job(
    thread: &mut PrinterThread,
    job: &PrintJob<'_>,
    pdf: &[u8],
    page_count: usize,
    folder: &Path,
    progress: &mut dyn ProgressSink,
    silence_limit: Duration,
) -> PrintResult<()> {
    let mut dpi = DEFAULT_RASTER_DPI;
    // Between the check of the printer (`Dpi`) and the first page the document is started, and a printer that writes
    // a file ("Microsoft Print to PDF") asks the user for its name in a window of its own: no limit there when the job
    // gives no file, the user may take long to choose (the "Cancel" of the progress still ends the job).
    let mut asking_for_file = false;
    loop {
        let event = match thread.events.recv_timeout(POLL) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => {
                if progress.cancelled() {
                    thread.stop();
                    return Err(PrintingError::Cancelled);
                }
                if !asking_for_file && thread.last_event.elapsed() > silence_limit {
                    thread.stop();
                    return Err(silent_printer(silence_limit));
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(not_available("the printing stopped without an answer"));
            }
        };
        thread.last_event = Instant::now();
        asking_for_file = false;
        match event {
            Event::Dpi(value) => {
                dpi = raster_dpi(value);
                asking_for_file = job.output_file.is_none();
            }
            Event::Page(index) => {
                let info = SENDING_PAGE
                    .replace("{0}", &(index + 1).to_string())
                    .replace("{1}", &page_count.to_string())
                    .replace("{2}", job.printer);
                let mut cancelled = progress.update(&info, fraction(index, page_count));
                if !cancelled {
                    remove_bands(folder);
                    let page = rasterize_page_to_bmp_bands(pdf, index, dpi, folder, MAX_BAND_BYTES)
                        .map_err(|e| PrintingError::Failed(e.to_string()))?;
                    // The rendering of the page cannot be interrupted; a cancelling during it is seen here.
                    cancelled = progress.cancelled();
                    if !cancelled && let Some(pages) = &thread.pages {
                        // (when it cannot be sent, the thread has ended and its last event says why)
                        let _ = pages.send(page);
                    }
                }
                if cancelled {
                    thread.stop();
                    // The spooler drops the job before the program goes on, if it does so soon.
                    let _ = thread.events.recv_timeout(CANCELLED_JOB_WAIT);
                    return Err(PrintingError::Cancelled);
                }
                // The rendering is not a silence of the printer.
                thread.last_event = Instant::now();
            }
            Event::End(result) => return result,
        }
    }
}

/// How long a cancelled job may take to be dropped by the spooler before the program goes on without it.
const CANCELLED_JOB_WAIT: Duration = Duration::from_secs(5);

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
    /// The settings chosen by the user for each printer, until the program ends (as the `PrinterSettings` of C#).
    settings: HashMap<String, PrinterSettings>,
}

/// The printing on a printer of the system (`WindowsDocumentPrinting`, see the module): the printer can be changed;
/// a document is printed by making a PDF file and sending it ([`DocumentPrinting::print_using_pdf`] is true).
#[derive(Default)]
pub struct SystemPrinting {
    state: Arc<Mutex<State>>,
}

/// The state, locked only for a moment.
fn lock_state(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl SystemPrinting {
    /// The printing on the default printer of the system, found when it is first needed or by
    /// [`SystemPrinting::find_default_printer`] (C#: `new PrinterSettings()`).
    pub fn with_default_printer() -> SystemPrinting {
        SystemPrinting::default()
    }

    /// The printing on a given printer.
    pub fn with_printer(printer: &str) -> SystemPrinting {
        let state = State { printer: Some(printer.to_string()), ..State::default() };
        SystemPrinting { state: Arc::new(Mutex::new(state)) }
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

    /// Finds the default printer of the system if it is not known yet (see [`installed_printers`]: call it on a
    /// thread other than the one of the interface).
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
        lock_state(&self.state)
    }

    /// The function that opens the window of the driver and keeps the settings chosen there.
    #[cfg(windows)]
    fn settings_editor(&self) -> Option<SettingsEditor> {
        let state = Arc::clone(&self.state);
        Some(Arc::new(move |printer: &str| {
            let current = lock_state(&state).settings.get(printer).cloned();
            if let Some(chosen) =
                pp_impressao_windows::editar_definicoes(printer, current.as_ref()).map_err(windows_error)?
            {
                lock_state(&state).settings.insert(printer.to_string(), chosen);
            }
            Ok(())
        }))
    }

    /// Only the drivers of Windows have such a window.
    #[cfg(not(windows))]
    fn settings_editor(&self) -> Option<SettingsEditor> {
        None
    }

    /// The current printer, found first when needed.
    fn printer(&self) -> String {
        self.find_default_printer();
        self.lock().printer.clone().unwrap_or_default()
    }
}

impl SystemPrinting {
    /// The output file and the settings of a job on a printer.
    fn job_options(&self, printer: &str) -> (Option<PathBuf>, Option<PrinterSettings>) {
        let state = self.lock();
        (state.output_file.clone(), state.settings.get(printer).cloned())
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
        let choice = PrinterChoice {
            printers: installed_printers()?,
            current: self.printer(),
            edit_settings: self.settings_editor(),
        };
        let before = self.lock().settings.clone();
        let chosen = chooser(&choice);
        let mut state = self.lock();
        match chosen {
            Some(printer) => {
                state.printer = Some(printer);
                Ok(true)
            }
            None => {
                // Cancelled: the settings changed meanwhile are forgotten too.
                state.settings = before;
                Ok(false)
            }
        }
    }

    fn print_using_pdf(&self) -> bool {
        true
    }

    /// A target that makes a PDF file and sends it to the current printer at the end of the printing.
    fn get_printing_target(&self, color_model: ColorModel) -> PrintResult<Box<dyn PrintingTarget>> {
        let printer = self.printer();
        let (output_file, settings) = self.job_options(&printer);
        let folder = work_folder().map_err(|e| PrintingError::Failed(e.to_string()))?;
        let pdf_path = folder.join("PurplePen.pdf");
        let target = PdfPrintTarget::new(
            &pdf_path.to_string_lossy(),
            color_model == ColorModel::CMYK,
            Arc::new(crate::writer::PdfWriter),
        );
        Ok(Box::new(SystemPrintTarget {
            target,
            printer,
            output_file,
            settings,
            folder,
            pdf_path,
            title: String::new(),
        }))
    }

    fn print_pdf(&self, path_name: &str, title: &str, progress: &mut dyn ProgressSink) -> PrintResult<()> {
        let printer = self.printer();
        let (output_file, settings) = self.job_options(&printer);
        let job = PrintJob {
            printer: &printer,
            pdf_path: Path::new(path_name),
            title,
            output_file: output_file.as_deref(),
            settings: settings.as_ref(),
        };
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
    /// The settings of the printer chosen by the user.
    settings: Option<PrinterSettings>,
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
                settings: self.settings.as_ref(),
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
    fn raster_dpi_as_the_windows_printer_of_csharp() {
        assert_eq!(600.0, raster_dpi(600.0));
        assert_eq!(720.0, raster_dpi(720.0));
        assert_eq!(600.0, raster_dpi(1200.0));
        assert_eq!(720.0, raster_dpi(1440.0));
        assert_eq!(600.0, raster_dpi(0.0));
    }

    #[test]
    fn errors_of_windows_keep_their_kind() {
        use pp_impressao_windows::Erro;
        assert_eq!(
            PrintingError::InvalidPrinter("Settings to access printer 'foobar' are not valid.".to_string()),
            windows_error(Erro::ImpressoraInvalida("foobar".to_string()))
        );
        assert_eq!(PrintingError::Cancelled, windows_error(Erro::Cancelado));
        let full = windows_error(Erro::Sistema("StartDoc", "disk full".to_string()));
        assert_eq!(PrintingError::Failed("disk full (StartDoc)".to_string()), full);
    }

    /// A progress that cancels from a given moment, without any update (the printer tells nothing).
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

    /// A printer that tells nothing for a while (it does not answer, or its driver shows a window), then ends well.
    fn silent_job(before: Vec<Event>, silence: Duration) -> PrinterThread {
        PrinterThread::start(move |link| {
            before.into_iter().for_each(|e| link.events.send(e).unwrap());
            std::thread::sleep(silence);
            Ok(())
        })
        .unwrap()
    }

    fn job_of_no_printer() -> PrintJob<'static> {
        PrintJob { printer: "none", pdf_path: Path::new("none.pdf"), title: "test", output_file: None, settings: None }
    }

    /// Finding I3: "Cancel" ends the job at once, also while the printer tells nothing (inside a page, at the start or
    /// the end of the document).
    #[test]
    fn cancelling_ends_the_job_at_once_while_the_printer_is_silent() {
        let mut thread = silent_job(Vec::new(), Duration::from_secs(20));
        let cancel = Instant::now() + Duration::from_millis(500);
        let folder = std::env::temp_dir().join("pp-impressao-none");
        let result =
            drive_job(&mut thread, &job_of_no_printer(), &[], 1, &folder, &mut CancelFrom(cancel), SILENCE_LIMIT);
        let late = Instant::now().saturating_duration_since(cancel);
        assert_eq!(Err(PrintingError::Cancelled), result);
        assert!(late < Duration::from_secs(1), "the cancelling took {late:?}");
        assert!(thread.stopped.load(Ordering::SeqCst), "the thread of the printer is told");
    }

    /// Finding I3: a printer that stays silent for the limit is given up, and the job fails; not while it may ask the
    /// user for the name of a file.
    #[test]
    fn a_silent_printer_is_given_up_after_the_limit() {
        let limit = Duration::from_millis(500);
        let folder = std::env::temp_dir().join("pp-impressao-none");
        let run = |job: &PrintJob<'_>, before| {
            let mut thread = silent_job(before, Duration::from_secs(2));
            drive_job(&mut thread, job, &[], 1, &folder, &mut NoProgress, limit)
        };
        assert_eq!(Err(silent_printer(limit)), run(&job_of_no_printer(), Vec::new()));
        assert_eq!(Ok(()), run(&job_of_no_printer(), vec![Event::Dpi(600.0)]), "without an output file");
        let job = PrintJob { output_file: Some(Path::new("none.pdf")), ..job_of_no_printer() };
        assert_eq!(Err(silent_printer(limit)), run(&job, vec![Event::Dpi(600.0)]), "with an output file");
    }

    /// A job cancelled before a page is not ended as if it were complete: the thread gets the error, and a thread that
    /// is lost is an error too.
    #[test]
    fn a_cancelled_or_lost_job_is_not_a_success() {
        let (send, told) = channel();
        let mut thread = PrinterThread::start(move |link| {
            let answer = link.page(0).map(|_| ());
            send.send((answer.clone(), link.check())).unwrap();
            answer
        })
        .unwrap();
        struct CancelNow;
        impl ProgressSink for CancelNow {
            fn show(&mut self, _known_duration: bool) {}
            fn update(&mut self, _info: &str, _fraction_done: f64) -> bool {
                true
            }
            fn end(&mut self) {}
        }
        let folder = std::env::temp_dir().join("pp-impressao-none");
        let result = drive_job(&mut thread, &job_of_no_printer(), &[], 1, &folder, &mut CancelNow, SILENCE_LIMIT);
        assert_eq!(Err(PrintingError::Cancelled), result);
        let cancelled = Err(PrintingError::Cancelled);
        assert_eq!((cancelled.clone(), cancelled), told.recv_timeout(Duration::from_secs(5)).unwrap());

        let mut lost = PrinterThread::start(|_| panic!("a driver that fails")).unwrap();
        let result = drive_job(&mut lost, &job_of_no_printer(), &[], 1, &folder, &mut NoProgress, SILENCE_LIMIT);
        assert!(matches!(result, Err(PrintingError::Failed(_))), "{result:?}");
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
        let job =
            PrintJob { printer: "impressora", pdf_path: &pdf, title: "ensaio", output_file: None, settings: None };
        cups::run_lp(lp.as_os_str(), &job, "ensaio", &["-P".to_string(), "1-1".to_string()]).unwrap();
        let args: Vec<String> = std::fs::read_to_string(&log).unwrap().lines().map(str::to_string).collect();
        assert_eq!(&args[..6], ["-d", "impressora", "-t", "ensaio", "-P", "1-1"]);
        let file = args.last().unwrap();
        assert_eq!(args.len(), 7, "{args:?}");
        assert!(Path::new(file).is_absolute() && file.ends_with("-relativo.pdf"), "{file}");
    }
}
