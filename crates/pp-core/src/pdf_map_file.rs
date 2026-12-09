//! `PdfMapFile.cs` (phase 4, batch 4.4): a PDF map file and its conversion into a bitmap, on a background thread,
//! through the PDF converter of the services (`Services.PdfConverter`, the [`PdfConverter`] boundary that `pp-pdf`
//! implements with PDFium). The conversions at the map resolution (600 dpi) are kept in a cache folder
//! (`<temp>/PurplePen`, the files named by a changed SHA-1 of the PDF file) and reused.
//!
//! [`PdfMapFileConverter`] puts it behind the [`PdfMapConverter`] of the map services (`CoreMapUtil.ValidatePdf`
//! with the loading dialog that waits until the conversion ends: [`PdfLoadingStatus`], `IPdfLoadingStatus`, batch 5.6).
//!
//! Differences from C#:
//! - the `ConversionCompleted` event is a list of callbacks ([`PdfMapFile::on_conversion_completed`]), raised on
//!   the background thread after the status changes, as in C#; [`PdfMapFile::wait_for_completion`] waits for the
//!   end of a conversion (C#: the `ManualResetEventSlim` of the tests, or the modal loading dialog);
//! - the cache folder can be changed ([`PdfMapFile::with_cache_directory`]), so that tests do not use the cache
//!   of the user; by default it is the one of C#;
//! - `PngFileName` before a successful conversion is an `Err` with the message of the C#
//!   `InvalidOperationException`;
//! - the background work is a `std::thread` (C#: `Task.Run`), and the fields are kept behind a mutex (C#: a
//!   volatile status set last);
//! - a panic of the converter is caught and ends the conversion in [`ConversionStatus::Failure`] with its message,
//!   as C# catches every exception of the conversion (otherwise the status would stay `Working` and
//!   [`PdfMapConverter::convert_pdf`] would wait forever).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

pub use pp_graphics::pdf_converter::PdfConverter;

use crate::map_display::{PdfConversionError, PdfMapConverter};

/// The resolution of the converted map in dots per inch (`Resolution`).
pub const RESOLUTION: i32 = 600;

/// The age above which cached conversions are deleted (`CleanCacheDirectory`: 180 days).
const CACHE_LIFETIME: Duration = Duration::from_secs(180 * 24 * 60 * 60);

/// The state of the conversion (`ConversionStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ConversionStatus {
    /// No conversion was started.
    #[default]
    NotStarted,
    /// The conversion succeeded.
    Success,
    /// The conversion failed ([`PdfMapFile::conversion_output`] says why).
    Failure,
    /// The conversion is running on a background thread.
    Working,
}

/// A callback of the `ConversionCompleted` event.
pub type ConversionCompleted = Arc<dyn Fn() + Send + Sync>;

/// The fields that the background conversion sets.
#[derive(Debug, Default)]
struct State {
    /// `status`.
    status: ConversionStatus,
    /// `pngFileName`.
    png_file_name: String,
    /// `conversionOutput`.
    conversion_output: String,
}

/// What the background thread shares with the map file.
#[derive(Default)]
struct Shared {
    /// The fields.
    state: Mutex<State>,
    /// Signalled when a conversion ends.
    done: Condvar,
    /// The callbacks of `ConversionCompleted`.
    completed: Mutex<Vec<ConversionCompleted>>,
}

impl Shared {
    /// The fields, locked.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Manages a PDF map file and converting it to a bitmap (`PdfMapFile`).
pub struct PdfMapFile {
    /// `pdfFileName`.
    pdf_file_name: String,
    /// `Services.PdfConverter`.
    converter: Arc<dyn PdfConverter>,
    /// The cache folder; `None` for the one of C# (`<temp>/PurplePen`).
    cache_directory: Option<PathBuf>,
    /// The fields shared with the background conversion.
    shared: Arc<Shared>,
}

impl std::fmt::Debug for PdfMapFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfMapFile")
            .field("pdf_file_name", &self.pdf_file_name)
            .field("cache_directory", &self.cache_directory)
            .field("state", &*self.shared.state())
            .finish_non_exhaustive()
    }
}

impl PdfMapFile {
    /// A PDF map file, not converted yet, converted by `converter` (`Services.PdfConverter`).
    pub fn new(pdf_file_name: &str, converter: Arc<dyn PdfConverter>) -> PdfMapFile {
        PdfMapFile {
            pdf_file_name: pdf_file_name.to_string(),
            converter,
            cache_directory: None,
            shared: Arc::new(Shared::default()),
        }
    }

    /// The same map file with another cache folder (created when needed). Not in C#, which always uses
    /// `<temp>/PurplePen`.
    pub fn with_cache_directory(mut self, cache_directory: impl Into<PathBuf>) -> PdfMapFile {
        self.cache_directory = Some(cache_directory.into());
        self
    }

    /// Subscribes to `ConversionCompleted`, raised on the background thread when a conversion started by
    /// [`PdfMapFile::begin_uncached_conversion`] ends (subscribe before starting it: it may end at any time).
    pub fn on_conversion_completed(&self, callback: ConversionCompleted) {
        self.shared.completed.lock().unwrap_or_else(PoisonError::into_inner).push(callback);
    }

    /// `PdfFileName`.
    pub fn pdf_file_name(&self) -> &str {
        &self.pdf_file_name
    }

    /// `PngFileName`: the PNG file of a successful conversion (with `%d` when every page was converted).
    pub fn png_file_name(&self) -> Result<String, String> {
        let state = self.shared.state();
        if state.status != ConversionStatus::Success {
            return Err("Cannot get PNG file name until conversion is successful.".to_string());
        }
        Ok(state.png_file_name.clone())
    }

    /// `SourceExists`: whether the PDF file exists.
    pub fn source_exists(&self) -> bool {
        Path::new(&self.pdf_file_name).is_file()
    }

    /// `Status`.
    pub fn status(&self) -> ConversionStatus {
        self.shared.state().status
    }

    /// `ConversionOutput`: the message of a failed conversion, empty otherwise.
    pub fn conversion_output(&self) -> String {
        self.shared.state().conversion_output.clone()
    }

    /// `BeginConversion`: tries to begin the conversion into a bitmap at [`RESOLUTION`]. A missing PDF file fails at
    /// once; a conversion still in the cache succeeds at once; otherwise the conversion starts on a background
    /// thread ([`ConversionStatus::Working`]).
    pub fn begin_conversion(&self) -> ConversionStatus {
        if !self.source_exists() {
            let mut state = self.shared.state();
            state.conversion_output = format!("File '{}' does not exist.", self.pdf_file_name);
            state.status = ConversionStatus::Failure;
            return state.status;
        }

        self.clean_cache_directory();

        // Deviation from C#: a failure to create the cache folder or to read the PDF file is a failed conversion
        // with the message of the I/O error (C#: the exception goes to the caller).
        let cache_file_name = match self.get_cache_file_name(&self.pdf_file_name) {
            Ok(name) => name,
            Err(e) => {
                let mut state = self.shared.state();
                state.conversion_output = e.to_string();
                state.status = ConversionStatus::Failure;
                return state.status;
            }
        };
        if Path::new(&cache_file_name).is_file() {
            // Cached file still exists. Use it.
            let mut state = self.shared.state();
            state.conversion_output = String::new();
            state.png_file_name = cache_file_name;
            state.status = ConversionStatus::Success;
            return state.status;
        }

        self.begin_uncached_conversion(&cache_file_name, RESOLUTION)
    }

    /// `BeginUncachedConversion`: begins converting the PDF into `file_name` (which may contain `%d` to convert
    /// every page) at `resolution` dpi on a background thread, and returns [`ConversionStatus::Working`];
    /// `ConversionCompleted` is raised on that thread when the conversion ends.
    pub fn begin_uncached_conversion(&self, file_name: &str, resolution: i32) -> ConversionStatus {
        {
            let mut state = self.shared.state();
            state.conversion_output = String::new();
            state.png_file_name = file_name.to_string();
            state.status = ConversionStatus::Working;
        }

        // The conversion catches everything and reports through ConversionCompleted, so the thread is not joined.
        let shared = Arc::clone(&self.shared);
        let converter = Arc::clone(&self.converter);
        let pdf_file_name = self.pdf_file_name.clone();
        let file_name = file_name.to_string();
        let thread_shared = Arc::clone(&shared);
        let spawned = std::thread::Builder::new().name("pdf map conversion".to_string()).spawn(move || {
            run_conversion(&thread_shared, converter.as_ref(), &pdf_file_name, &file_name, resolution);
        });
        if let Err(e) = spawned {
            // Deviation from C# (Task.Run does not fail this way): the thread could not be started, so the
            // conversion fails at once instead of staying Working (ConversionCompleted is raised on this thread).
            finish_conversion(&shared, Err(format!("Cannot start the PDF conversion: {e}")), &[]);
            return ConversionStatus::Failure;
        }
        ConversionStatus::Working
    }

    /// Waits until no conversion is running, at most `timeout` (forever with `None`); true when none is running.
    /// Not in C# (the tests wait for `ConversionCompleted`, the program shows a modal dialog until it is raised).
    pub fn wait_for_completion(&self, timeout: Option<Duration>) -> bool {
        let state = self.shared.state();
        let working = |s: &mut State| s.status == ConversionStatus::Working;
        match timeout {
            None => {
                let _state = self.shared.done.wait_while(state, working).unwrap_or_else(PoisonError::into_inner);
                true
            }
            Some(timeout) => {
                let (state, _) = self
                    .shared
                    .done
                    .wait_timeout_while(state, timeout, working)
                    .unwrap_or_else(PoisonError::into_inner);
                state.status != ConversionStatus::Working
            }
        }
    }

    /// `GetCacheFileName`: the cache file of a PDF file, named by its changed SHA-1 ([`PdfMapFile::calculate_sha1`]).
    /// Creates the cache folder when it does not exist.
    pub fn get_cache_file_name(&self, path: &str) -> std::io::Result<String> {
        let cache_directory = self.get_cache_directory()?;
        Ok(cache_directory.join(format!("{}.png", self.calculate_sha1(path)?)).to_string_lossy().into_owned())
    }

    /// `GetCacheDirectory`: `<temp>/PurplePen` (or the folder of [`PdfMapFile::with_cache_directory`]), created when
    /// it does not exist.
    fn get_cache_directory(&self) -> std::io::Result<PathBuf> {
        let cache_directory = match &self.cache_directory {
            Some(dir) => dir.clone(),
            None => std::env::temp_dir().join("PurplePen"),
        };
        if !cache_directory.is_dir() {
            std::fs::create_dir_all(&cache_directory)?;
        }
        Ok(cache_directory)
    }

    /// `CleanCacheDirectory`: deletes the cached PNG files not written for 180 days; errors are ignored.
    fn clean_cache_directory(&self) {
        let Ok(cache_directory) = self.get_cache_directory() else { return };
        let Some(old_date) = SystemTime::now().checked_sub(CACHE_LIFETIME) else { return };
        let Ok(entries) = std::fs::read_dir(cache_directory) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_png = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
            let Ok(metadata) = entry.metadata() else { continue };
            if is_png && metadata.is_file() && metadata.modified().is_ok_and(|modified| modified < old_date) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    /// `CalculateSha1`: the SHA-1 of the file in upper case hexadecimal, with its first byte XORed with 0xD9 (to
    /// differ from the GhostScript conversions of older versions) and its second with 0x7B (the .NET Core
    /// converter differs from the .NET Framework one).
    pub fn calculate_sha1(&self, path: &str) -> std::io::Result<String> {
        let mut hash = sha1(&std::fs::read(path)?);
        hash[0] ^= 0xd9;
        hash[1] ^= 0x7b;
        Ok(hash.iter().map(|b| format!("{b:02X}")).collect())
    }
}

/// `RunConversion`: converts, then raises `ConversionCompleted`. Runs on the background thread.
fn run_conversion(
    shared: &Shared,
    converter: &dyn PdfConverter,
    pdf_file_name: &str,
    file_name: &str,
    resolution: i32,
) {
    // A single-page result is converted into a temporary name and moved into place only when complete, so that an
    // interrupted conversion never leaves a half-written PNG file under the name that the cache check accepts.
    let single_file = !file_name.contains('%');
    let output_file_name =
        if single_file { change_extension(file_name, ".partial.png") } else { file_name.to_string() };

    // C# catches every exception of the conversion (`catch (Exception e)`); the equivalent here is a panic of the
    // converter (of `pdfium-render`, of the PNG encoder, or a bug), which is caught so that the conversion always
    // ends in Success or Failure and `ConversionCompleted` is always raised.
    let converted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        converter.convert(resolution as f32, pdf_file_name, &output_file_name)
    }))
    .unwrap_or_else(|panic| Err(format!("The PDF conversion failed: {}", panic_message(panic.as_ref()))));
    let result = converted.and_then(|()| {
        if single_file {
            // File.Move with overwrite.
            std::fs::rename(&output_file_name, file_name).map_err(|e| e.to_string())
        } else {
            Ok(())
        }
    });

    finish_conversion(shared, result, &[file_name, output_file_name.as_str()]);
}

/// Sets the status of a finished conversion (deleting the files `partial_files` of a failed one), wakes the
/// waiters and raises `ConversionCompleted`.
fn finish_conversion(shared: &Shared, result: Result<(), String>, partial_files: &[&str]) {
    {
        let mut state = shared.state();
        match result {
            Ok(()) => state.status = ConversionStatus::Success,
            Err(message) => {
                // Not a problem if a partial file cannot be deleted.
                for name in partial_files {
                    if !name.trim().is_empty() {
                        let _ = std::fs::remove_file(name);
                    }
                }
                state.conversion_output = message;
                state.status = ConversionStatus::Failure;
            }
        }
    }
    shared.done.notify_all();

    let callbacks = shared.completed.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for callback in callbacks {
        callback();
    }
}

/// The message of a panic payload (`panic!` with a literal or a formatted message).
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown error".to_string()
    }
}

/// `Path.ChangeExtension(path, extension)` (with an extension starting with a dot): the part from the last dot of
/// the file name is replaced, or the extension is appended when the file name has no dot.
fn change_extension(path: &str, extension: &str) -> String {
    let name_start = path.rfind(['\\', '/', ':']).map_or(0, |i| i + 1);
    match path[name_start..].rfind('.') {
        Some(dot) => format!("{}{extension}", &path[..name_start + dot]),
        None => format!("{path}{extension}"),
    }
}

/// The SHA-1 digest of some bytes (FIPS 180-4; `SHA1.ComputeHash`).
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    let bit_length = (data.len() as u64).wrapping_mul(8);
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_length.to_be_bytes());
    for block in message.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, word) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        for (hi, v) in h.iter_mut().zip([a, b, c, d, e]) {
            *hi = hi.wrapping_add(v);
        }
    }
    let mut out = [0u8; 20];
    for (chunk, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
        *chunk = v.to_be_bytes();
    }
    out
}

/// The loading dialog of a PDF map (`IPdfLoadingStatus`, batch 5.6). One is made for each conversion (C#: the
/// service is registered transient).
pub trait PdfLoadingStatus: Send + Sync {
    /// Shows the loading dialog and waits until it closes (on the thread that loads the map, never the thread of the
    /// interface): true when the conversion succeeded, false when the user cancelled or the conversion failed
    /// (`ShowLoadingStatus`).
    fn show_loading_status(&self, file_name: &str) -> bool;

    /// The conversion ended, on the background thread of the conversion; on a failure the dialog shows the error
    /// and this call waits until the user closes it (`LoadingComplete`).
    fn loading_complete(&self, success: bool, error_message: &str);
}

/// Makes the loading status of one conversion (`Services.PdfLoadingUI`, a transient service in C#).
pub type PdfLoadingStatusFactory = Arc<dyn Fn() -> Arc<dyn PdfLoadingStatus> + Send + Sync>;

/// The [`PdfMapConverter`] of the map services built on [`PdfMapFile`]: `CoreMapUtil.ValidatePdf` begins the
/// (cached) conversion and, while it runs, the loading dialog (`IPdfLoadingStatus.ShowLoadingStatus`) waits for its
/// end; a failed conversion gives its output, a successful one the PNG file. Without a loading status (batch 5.6:
/// the tests and the measurements) the thread waits for the end of the conversion without a dialog.
#[derive(Clone)]
pub struct PdfMapFileConverter {
    /// `Services.PdfConverter`.
    converter: Arc<dyn PdfConverter>,
    /// The cache folder of the map files; `None` for the one of C#.
    cache_directory: Option<PathBuf>,
    /// `Services.PdfLoadingUI`.
    loading_status: Option<PdfLoadingStatusFactory>,
}

impl std::fmt::Debug for PdfMapFileConverter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfMapFileConverter").field("cache_directory", &self.cache_directory).finish_non_exhaustive()
    }
}

impl PdfMapFileConverter {
    /// A converter of PDF maps with the cache folder of C# (`<temp>/PurplePen`).
    pub fn new(converter: Arc<dyn PdfConverter>) -> PdfMapFileConverter {
        PdfMapFileConverter { converter, cache_directory: None, loading_status: None }
    }

    /// The same converter with the loading dialog made by `factory` (`Services.PdfLoadingUI`).
    pub fn with_loading_status(mut self, factory: PdfLoadingStatusFactory) -> PdfMapFileConverter {
        self.loading_status = Some(factory);
        self
    }

    /// The same converter with another cache folder ([`PdfMapFile::with_cache_directory`]).
    pub fn with_cache_directory(mut self, cache_directory: impl Into<PathBuf>) -> PdfMapFileConverter {
        self.cache_directory = Some(cache_directory.into());
        self
    }

    /// The map file of a PDF file, with the cache folder of this converter.
    pub fn map_file(&self, pdf_file_name: &str) -> PdfMapFile {
        let file = PdfMapFile::new(pdf_file_name, Arc::clone(&self.converter));
        match &self.cache_directory {
            Some(dir) => file.with_cache_directory(dir.clone()),
            None => file,
        }
    }
}

impl PdfMapConverter for PdfMapFileConverter {
    /// `CoreMapUtil.ValidatePdf` up to the PNG file: begins the conversion and, while it runs, shows the loading
    /// dialog. When the user cancels the dialog the error is [`PdfConversionError::Cancelled`] and the conversion
    /// goes on in the background (as in C#: it fills the cache); a failure gives its output.
    fn convert_pdf(&self, pdf_file_name: &str) -> Result<String, PdfConversionError> {
        let map_file = self.map_file(pdf_file_name);
        let loading_status = self.loading_status.as_ref().map(|factory| factory());

        // Subscribe before starting: the conversion runs on a background thread and may finish before
        // begin_conversion even returns. The event is only raised when a conversion was started.
        if let Some(status) = &loading_status {
            let status = Arc::clone(status);
            let shared = Arc::clone(&map_file.shared);
            map_file.on_conversion_completed(Arc::new(move || {
                let (success, output) = {
                    let state = shared.state();
                    (state.status == ConversionStatus::Success, state.conversion_output.clone())
                };
                status.loading_complete(success, &output);
            }));
        }

        let mut ok = true;
        if map_file.begin_conversion() == ConversionStatus::Working {
            match &loading_status {
                // Put up a modal dialog until loading is complete.
                Some(status) => ok = status.show_loading_status(pdf_file_name),
                None => {
                    map_file.wait_for_completion(None);
                }
            }
        }

        match map_file.status() {
            ConversionStatus::Success if ok => map_file.png_file_name().map_err(PdfConversionError::Failed),
            ConversionStatus::Failure => Err(PdfConversionError::Failed(map_file.conversion_output())),
            _ => Err(PdfConversionError::Cancelled),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_of_known_messages() {
        let hex = |d: [u8; 20]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            hex(sha1(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "84983e441c3bd26ebaae4aa1f95129e5e54670f1"
        );
        assert_eq!(hex(sha1(&vec![b'a'; 1_000_000])), "34aa973cd4c4daa4f61eeb2bdbad27316534016f");
    }

    /// A converter that panics (G4 review, I4): it writes a partial file first, as a real conversion would.
    struct PanickingConverter;

    impl PdfConverter for PanickingConverter {
        fn convert(&self, _dpi: f32, _source: &str, destination: &str) -> Result<(), String> {
            let _ = std::fs::write(destination, b"partial");
            panic!("converter exploded on {destination}");
        }
    }

    /// A folder of its own for a test, under the temporary folder.
    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pp-core-pdf-map-file-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_panic_of_the_converter_is_a_failure() {
        let dir = test_dir("panic");
        let pdf = dir.join("map.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 not really").unwrap();
        let map_file = PdfMapFile::new(&pdf.to_string_lossy(), Arc::new(PanickingConverter))
            .with_cache_directory(dir.join("cache"));
        let completed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&completed);
        map_file.on_conversion_completed(Arc::new(move || {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        let png = dir.join("out.png");
        assert_eq!(map_file.begin_uncached_conversion(&png.to_string_lossy(), 100), ConversionStatus::Working);
        // A timeout, so that the test fails instead of hanging if the status stayed Working.
        assert!(map_file.wait_for_completion(Some(Duration::from_secs(60))));
        assert_eq!(map_file.status(), ConversionStatus::Failure);
        let output = map_file.conversion_output();
        assert!(output.contains("converter exploded"), "{output}");
        assert!(map_file.png_file_name().is_err());
        // ConversionCompleted is raised after the status is set; wait for the callback of the background thread.
        let start = std::time::Instant::now();
        while completed.load(std::sync::atomic::Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(60) {
            std::thread::yield_now();
        }
        assert_eq!(completed.load(std::sync::atomic::Ordering::SeqCst), 1);
        // The partial file is deleted, as for any failed conversion.
        assert!(!dir.join("out.partial.png").exists());
        assert!(!png.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn convert_pdf_returns_the_failure_of_a_panicking_converter() {
        let dir = test_dir("convert");
        let pdf = dir.join("map.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 not really").unwrap();
        let converter = PdfMapFileConverter::new(Arc::new(PanickingConverter)).with_cache_directory(dir.join("cache"));
        // Run on another thread with a timeout, so that a hang fails the test instead of blocking it.
        let (sender, receiver) = std::sync::mpsc::channel();
        let pdf_name = pdf.to_string_lossy().into_owned();
        std::thread::spawn(move || {
            let _ = sender.send(converter.convert_pdf(&pdf_name));
        });
        let result = receiver.recv_timeout(Duration::from_secs(60)).expect("convert_pdf must not hang");
        let error = result.unwrap_err();
        assert!(matches!(&error, PdfConversionError::Failed(m) if m.contains("converter exploded")), "{error:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn panic_messages() {
        assert_eq!(panic_message(&"text"), "text");
        assert_eq!(panic_message(&"formatted".to_string()), "formatted");
        assert_eq!(panic_message(&5_i32), "unknown error");
    }

    #[test]
    fn change_extension_as_dotnet() {
        assert_eq!(change_extension(r"C:\t\A1B2.png", ".partial.png"), r"C:\t\A1B2.partial.png");
        assert_eq!(change_extension(r"C:\t.d\file", ".partial.png"), r"C:\t.d\file.partial.png");
        assert_eq!(change_extension("x/a.b.c", ".partial.png"), "x/a.b.partial.png");
    }
}
