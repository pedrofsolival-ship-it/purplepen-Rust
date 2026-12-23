//! `ChangePrinterDialogViewModel` (batch 5.6): the choice of the printer. The C# shows the print dialog of Windows
//! Forms (`WindowsDocumentPrinting.ChangePrinterDialogAsync`, `PrintDialog`); here the program shows its own dialog
//! with the printers of the system, and a button that opens the window of the driver with the properties of the
//! printer, as the one of Windows has. OK keeps the chosen printer and properties; Cancel leaves the current ones.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The function that opens the window for a printer and waits for it; the message of a failure.
type EditProperties = dyn Fn(&str) -> Result<(), String> + Send + Sync;

/// Opens the window of the driver with the properties of a printer (the tray, the quality, the two sides...).
#[derive(Clone)]
pub struct PrinterPropertiesEditor {
    /// Opens the window and waits for it; the message of a failure.
    edit: Arc<EditProperties>,
    /// The window is open.
    open: Arc<AtomicBool>,
}

impl PrinterPropertiesEditor {
    /// An editor from the function that opens the window of the driver and waits for it.
    pub fn new(edit: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static) -> PrinterPropertiesEditor {
        PrinterPropertiesEditor { edit: Arc::new(edit), open: Arc::default() }
    }

    /// The window is open: the dialog waits for it.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// Opens the window for a printer on a thread of its own, then calls `closed` with the message of a failure, if
    /// any. Nothing happens while a window is open.
    pub fn open(&self, printer: &str, closed: impl FnOnce(Option<String>) + Send + 'static) {
        if self.open.swap(true, Ordering::SeqCst) {
            return;
        }
        let (editor, printer) = (self.clone(), printer.to_string());
        std::thread::spawn(move || {
            let error = (editor.edit)(&printer).err();
            editor.open.store(false, Ordering::SeqCst);
            closed(error);
        });
    }
}

impl std::fmt::Debug for PrinterPropertiesEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrinterPropertiesEditor").field("open", &self.is_open()).finish_non_exhaustive()
    }
}

/// `ChangePrinterDialogViewModel`.
#[derive(Debug, Clone, Default)]
pub struct ChangePrinterDialogViewModel {
    /// The printers of the system, in the order of the system.
    pub printers: Vec<String>,
    /// The default printer of the system, shown as such.
    pub default_printer: Option<String>,
    /// The chosen printer (initially the current one).
    pub selected: String,
    /// The properties of the printers; `None` where the system has no window for them.
    pub properties: Option<PrinterPropertiesEditor>,
}

impl ChangePrinterDialogViewModel {
    /// The dialog for the printers of the system, with the current printer chosen.
    pub fn new(printers: Vec<String>, default_printer: Option<String>, current: &str) -> ChangePrinterDialogViewModel {
        ChangePrinterDialogViewModel { printers, default_printer, selected: current.to_string(), properties: None }
    }

    /// OK can be pressed: the chosen printer is one of the printers.
    pub fn can_ok(&self) -> bool {
        self.printers.contains(&self.selected)
    }

    /// The text of a printer in the list: the default printer is marked.
    pub fn display_name(&self, printer: &str) -> String {
        if self.default_printer.as_deref() == Some(printer) {
            format!("{printer} (default)")
        } else {
            printer.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_needs_a_printer_of_the_list() {
        let mut vm = ChangePrinterDialogViewModel::new(
            vec!["Microsoft Print to PDF".to_string(), "Office".to_string()],
            Some("Office".to_string()),
            "Gone",
        );
        assert!(!vm.can_ok());
        vm.selected = "Microsoft Print to PDF".to_string();
        assert!(vm.can_ok());
        assert_eq!("Office (default)", vm.display_name("Office"));
        assert_eq!("Microsoft Print to PDF", vm.display_name("Microsoft Print to PDF"));
    }
}
