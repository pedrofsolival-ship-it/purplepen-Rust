//! `Services.cs`, `IDialogService.cs`, `IThemeService.cs`, `IWebsiteLauncher.cs` and `IUILanguage.cs` (phase 5,
//! batch 5.2a): the services that the data core does not implement itself.
//!
//! The C# keeps a static service locator (`Services`, over `IServiceProvider`). The port passes the services
//! explicitly: [`Services`] gathers them, and the controller ([`crate::controller::Controller`]) and the
//! application state of batch 5.2c receive it. The back end of drawing is [`MapServices`] (text metrics, file
//! loaders, bitmap loader and targets, PDF map converter); the PDF writer (`IPdfWriter`, implemented by `pp-pdf`)
//! and the direct printing of the platform (`IDocumentPrinting`, batch 5.6) are optional; the user interface
//! services (dialogs, theme, language of the user interface, web browser) are traits that the interface (egui,
//! batch 5.3 and later) implements. `IPdfConverter` is [`pp_graphics::pdf_converter::PdfConverter`] and
//! `IPdfLoadingStatus` is part of [`crate::pdf_map_file`] (phase 4).
//!
//! The asynchronous methods of the C# interfaces (`Task`) are synchronous here: the controller and the
//! application state run on the thread of the interface (or on a worker thread that waits for the interface),
//! and a dialog returns when it is closed. Long operations report progress and can be cancelled through
//! [`crate::controller::UserInterface`] (`ShowProgressDialog`, `UpdateProgressDialog`, which returns the
//! cancellation), so that the I6 finding of review G4 (progress, cancellation, typed errors; batch 5.6) does not
//! need new signatures here.

use crate::map_display::MapServices;
use crate::printing_abstractions::DocumentPrinting;
use pp_graphics::pdf_writer::PdfWriter;
use std::any::Any;
use std::sync::{Arc, Mutex};

/// The value of [`ThemeService::theme_mode`] that selects the light theme (`IThemeService.Light`).
pub const THEME_LIGHT: &str = "Light";
/// The value of [`ThemeService::theme_mode`] that selects the dark theme (`IThemeService.Dark`).
pub const THEME_DARK: &str = "Dark";
/// The value of [`ThemeService::theme_mode`] that follows the operating system (`IThemeService.FollowSystem`).
pub const THEME_FOLLOW_SYSTEM: &str = "System";

/// Shows modal dialogs for view models (`IDialogService`). The caller creates and configures the view model,
/// shows it, and then reads its fields for the results. The C# generic methods take any view model; here the
/// view model is passed as [`Any`], and the implementation finds the view of its type (the `ViewLocator`
/// convention of C#).
pub trait DialogService: Send + Sync {
    /// Shows a modal dialog for a view model; true if the dialog was accepted (OK), false if cancelled
    /// (`ShowDialogAsync`, synchronous here: it returns when the dialog closes).
    fn show_dialog(&self, view_model: &mut dyn Any) -> bool;

    /// Shows an owned dialog for a view model and returns at once with a handle (`ShowOwnedDialog`). When
    /// `disable_owner` is true the owner window is disabled until the dialog closes; when false, the owner stays
    /// interactive (tool and progress windows).
    fn show_owned_dialog(&self, view_model: Arc<Mutex<dyn Any + Send>>, disable_owner: bool)
    -> Box<dyn NonModalDialog>;
}

/// A (typically) non-modal dialog that can be closed by the caller (`INonModalDialog<TViewModel>`).
pub trait NonModalDialog: Send {
    /// The view model of the dialog (`ViewModel`).
    fn view_model(&self) -> Arc<Mutex<dyn Any + Send>>;

    /// The dialog has closed (`ClosedTask.IsCompleted`); the interface is polled instead of awaited.
    fn is_closed(&self) -> bool;

    /// The dialog was closed by [`NonModalDialog::close`] and not by the user (`ClosedProgrammatically`).
    fn closed_programmatically(&self) -> bool;

    /// The result of a closed dialog: what was passed when it was closed, false when the user closed the window.
    fn result(&self) -> bool;

    /// Closes the dialog; nothing happens if it is already closed (`Close`).
    fn close(&mut self);
}

/// The color theme of the user interface (`IThemeService`).
pub trait ThemeService: Send + Sync {
    /// The current theme mode: [`THEME_LIGHT`], [`THEME_DARK`] or [`THEME_FOLLOW_SYSTEM`]; any other value is
    /// treated as following the system (`ThemeMode` getter).
    fn theme_mode(&self) -> String;

    /// Applies a theme mode at once to every open window and saves the choice (`ThemeMode` setter).
    fn set_theme_mode(&self, mode: &str);
}

/// Opens web pages in the default browser of the user (`IWebsiteLauncher`).
pub trait WebsiteLauncher: Send + Sync {
    /// Opens a URL (`ShowWebsite`); returns when the launch has been attempted.
    fn show_website(&self, url: &str);

    /// Opens a help topic (`ShowHelpTopic`).
    fn show_help_topic(&self, topic_name: &str);
}

/// The language of the user interface (`IUILanguage`).
pub trait UiLanguage: Send + Sync {
    /// The current language code, for example "en", "fr" or "de" (`LanguageCode` getter).
    fn language_code(&self) -> String;

    /// Changes the language and refreshes the localized texts of the interface (`LanguageCode` setter).
    fn set_language_code(&self, code: &str);
}

/// The services of the program (`Services`): the back end of drawing, then the optional services.
#[derive(Clone)]
pub struct Services {
    /// Text metrics, file loaders, bitmap loader and targets, PDF map converter (`TextMetricsProvider`,
    /// `FileLoaderProvider`, `BitmapLoader`, `BitmapGraphicsTargetProvider`, `PdfConverter` and `PdfLoadingUI`).
    pub map: MapServices,
    /// The writer of PDF files (`PdfWriter`); `None` when no PDF back end is linked.
    pub pdf_writer: Option<Arc<dyn PdfWriter>>,
    /// The direct printing of the platform; optional, as in C# (`DocumentPrinting`).
    pub document_printing: Option<Arc<dyn DocumentPrinting>>,
    /// The dialogs (`DialogService`).
    pub dialog_service: Option<Arc<dyn DialogService>>,
    /// The language of the user interface (`UILanguage`).
    pub ui_language: Option<Arc<dyn UiLanguage>>,
    /// The color theme (`Theme`).
    pub theme: Option<Arc<dyn ThemeService>>,
    /// The web browser (`WebsiteLauncher`).
    pub website_launcher: Option<Arc<dyn WebsiteLauncher>>,
    /// Is a font family installed on the system, for the other programs too (new in Rust)? `None` when not known.
    pub system_has_font: Option<fn(&str) -> bool>,
}

impl Services {
    /// The services with only the back end of drawing.
    pub fn new(map: MapServices) -> Services {
        Services {
            map,
            pdf_writer: None,
            document_printing: None,
            dialog_service: None,
            ui_language: None,
            theme: None,
            website_launcher: None,
            system_has_font: None,
        }
    }

    /// The services with a PDF writer.
    pub fn with_pdf_writer(mut self, pdf_writer: Arc<dyn PdfWriter>) -> Services {
        self.pdf_writer = Some(pdf_writer);
        self
    }
}
