//! `ChangePrinterDialogViewModel` (batch 5.6): the choice of the printer. The C# shows the print dialog of Windows
//! Forms (`WindowsDocumentPrinting.ChangePrinterDialogAsync`, `PrintDialog`); here the program shows its own dialog
//! with the printers of the system (a deviation: the printer properties of the driver are not shown, see the report
//! of the batch). OK keeps the chosen printer; Cancel leaves the current one.

/// `ChangePrinterDialogViewModel`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangePrinterDialogViewModel {
    /// The printers of the system, in the order of the system.
    pub printers: Vec<String>,
    /// The default printer of the system, shown as such.
    pub default_printer: Option<String>,
    /// The chosen printer (initially the current one).
    pub selected: String,
}

impl ChangePrinterDialogViewModel {
    /// The dialog for the printers of the system, with the current printer chosen.
    pub fn new(printers: Vec<String>, default_printer: Option<String>, current: &str) -> ChangePrinterDialogViewModel {
        ChangePrinterDialogViewModel { printers, default_printer, selected: current.to_string() }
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
