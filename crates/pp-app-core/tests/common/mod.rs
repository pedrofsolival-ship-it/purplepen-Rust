//! Helpers of the tests of `pp-app-core`: the user settings of the tests, the services of the Skia back end, a
//! dialog service that records the dialogs shown, and the paths of the test data (all read-only).

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::FileOpenSingleViewModel;
use pp_core::map_display::MapServices;
use pp_core::services::{DialogService, NonModalDialog, Services};
use pp_core::user_settings::UserSettings;
use pp_skia::test_support::purple_pen_fonts_dir;
use pp_skia::text::initialize_fonts;
use pp_skia::{
    SkiaBitmapGraphicsLoader, SkiaBitmapGraphicsTargetProvider, SkiaFileLoaderProvider, SkiaFontLoader, SkiaTextMetrics,
};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};

/// The culture of the baseline of the C# oracle.
pub const CULTURE: &str = "en-US";

/// The user settings of the tests: a fresh file in a temporary folder, so that the commands that save the
/// settings never write the profile of the user.
pub fn init_user_settings() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let path = std::env::temp_dir()
            .join("pp-app-core-tests-settings")
            .join(format!("UserSettings-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        UserSettings::initialize(&path);
    });
}

/// The map services of the Skia back end, without PDF maps.
pub fn map_services() -> MapServices {
    static FONTS: Once = Once::new();
    FONTS.call_once(|| initialize_fonts(&SkiaFontLoader, &purple_pen_fonts_dir()).unwrap());
    MapServices {
        text_metrics: Arc::new(SkiaTextMetrics),
        file_loader_provider: Arc::new(SkiaFileLoaderProvider),
        bitmap_loader: Arc::new(SkiaBitmapGraphicsLoader),
        bitmap_graphics_target_provider: Arc::new(SkiaBitmapGraphicsTargetProvider),
        pdf_converter: None,
    }
}

/// A dialog service that records the dialogs shown and cancels them, except a file open dialog for which a file
/// has been given.
#[derive(Default)]
pub struct RecordingDialogs {
    /// The number of modal dialogs shown.
    pub shown: AtomicUsize,
    /// The number of owned dialogs shown.
    pub owned: AtomicUsize,
    /// The file chosen in the next file open dialog.
    pub open_file: Mutex<Option<String>>,
}

impl DialogService for RecordingDialogs {
    fn show_dialog(&self, view_model: &mut dyn Any) -> bool {
        self.shown.fetch_add(1, Ordering::SeqCst);
        if let Some(vm) = view_model.downcast_mut::<FileOpenSingleViewModel>()
            && let Some(file) = self.open_file.lock().unwrap().take()
        {
            vm.selected_file = Some(file);
            return true;
        }
        false
    }

    fn show_owned_dialog(
        &self,
        view_model: Arc<Mutex<dyn Any + Send>>,
        _disable_owner: bool,
    ) -> Box<dyn NonModalDialog> {
        self.owned.fetch_add(1, Ordering::SeqCst);
        Box::new(ClosedDialog { view_model })
    }
}

/// An owned dialog that the user has closed at once.
struct ClosedDialog {
    view_model: Arc<Mutex<dyn Any + Send>>,
}

impl NonModalDialog for ClosedDialog {
    fn view_model(&self) -> Arc<Mutex<dyn Any + Send>> {
        Arc::clone(&self.view_model)
    }
    fn is_closed(&self) -> bool {
        true
    }
    fn closed_programmatically(&self) -> bool {
        false
    }
    fn result(&self) -> bool {
        false
    }
    fn close(&mut self) {}
}

/// The services of the tests, with a recording dialog service.
pub fn services_with(dialogs: Arc<RecordingDialogs>) -> Services {
    init_user_settings();
    let mut services = Services::new(map_services());
    services.dialog_service = Some(dialogs);
    services
}

/// A test file of the C# tests (`PurplePen-COMPLETO/src/TestFiles`, read-only).
pub fn test_file(relative: &str) -> PathBuf {
    let mut path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/csharp/TestFiles");
    for part in relative.split(['\\', '/']) {
        path.push(part);
    }
    path
}

/// The sample map that ships with Purple Pen (`assets/Samples/SampleMap.ocd` of the repository, the
/// `FindSampleMap` of the C# tests); `None` if it is not there.
pub fn find_sample_map() -> Option<PathBuf> {
    let candidate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Samples/SampleMap.ocd");
    candidate.is_file().then_some(candidate)
}

/// A new empty folder for one test, in the temporary folder (the `SetUp` of `EventDBSaveTests`).
pub fn new_temp_folder(prefix: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "{prefix}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A temporary file name (`Path.GetTempPath() + prefix + Guid + extension`).
pub fn temp_file(prefix: &str, extension: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    std::env::temp_dir().join(format!(
        "{prefix}{}_{}{extension}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ))
}

/// The names of the files in a folder (`Directory.GetFiles(folder).Select(Path.GetFileName)`), sorted.
pub fn file_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}
