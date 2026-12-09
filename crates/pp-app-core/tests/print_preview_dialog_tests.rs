//! Port of `PrintPreviewDialogViewModelTests.cs` (7 `[Test]`). The commands are methods and the `CanExecute`
//! methods `can_go_back` and `can_go_forward`; `PropertyChanged` is the log of `take_property_changes`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use pp_app_core::dialogs::PrintPreviewDialogViewModel;
use pp_core::printing_abstractions::{PrintingPaperSize, PrintingTarget};
use pp_core::recording_print_target::RecordingPrintTarget;
use pp_skia::SkiaBitmapGraphicsLoader;
use std::sync::Arc;

fn vm() -> PrintPreviewDialogViewModel {
    PrintPreviewDialogViewModel::new()
}

/// `CreatePrintTarget`: a target that has recorded the given number of (blank) letter-size pages.
fn create_print_target(page_count: i32) -> RecordingPrintTarget {
    let mut target = RecordingPrintTarget::with_pdf_dpi(Arc::new(SkiaBitmapGraphicsLoader));
    let paper_size = PrintingPaperSize::new("Letter", 850.0, 1100.0);
    target.start_printing("Test Document", page_count).unwrap();
    for page_number in 1..=page_count {
        target.print_page(page_number, &paper_size, &mut |_| Ok(())).unwrap();
    }
    target.end_printing().unwrap();
    target
}

#[test]
fn no_print_target() {
    let vm = vm();
    assert_eq!(vm.page_count(), 0);
    assert!(!vm.has_pages());
    assert_eq!(vm.current_page_index(), -1);
    assert!(vm.current_page().is_none());
    assert_eq!(vm.current_page_number(), 0);
    assert_eq!(vm.document_title(), "");
    assert!(!vm.can_go_back()); // FirstPageCommand
    assert!(!vm.can_go_forward()); // NextPageCommand
}

#[test]
fn empty_print_target() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(0)));
    assert!(!vm.has_pages());
    assert_eq!(vm.current_page_index(), -1);
    assert!(vm.current_page().is_none());
    assert!(!vm.can_go_forward()); // NextPageCommand
    assert!(!vm.can_go_forward()); // LastPageCommand
}

#[test]
fn setting_print_target_shows_first_page() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(3)));
    assert_eq!(vm.page_count(), 3);
    assert!(vm.has_pages());
    assert_eq!(vm.document_title(), "Test Document");
    assert_eq!(vm.current_page_index(), 0);
    assert_eq!(vm.current_page_number(), 1);
    // `Is.SameAs(printTarget.Pages[0])`: the target moved into the view model, so the page is compared by address.
    assert!(std::ptr::eq(vm.current_page().unwrap(), &vm.pages()[0]));
    assert_eq!(vm.current_page().unwrap().page_number(), 1);
}

#[test]
fn navigation_commands() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(3)));
    // On the first page: can only go forward.
    assert!(!vm.can_go_back());
    assert!(!vm.can_go_back());
    assert!(vm.can_go_forward());
    assert!(vm.can_go_forward());

    vm.next_page();
    assert_eq!(vm.current_page_index(), 1);
    assert!(vm.can_go_back());
    assert!(vm.can_go_forward());

    vm.last_page();
    assert_eq!(vm.current_page_index(), 2);
    assert!(!vm.can_go_forward());
    assert!(!vm.can_go_forward());

    vm.previous_page();
    assert_eq!(vm.current_page_index(), 1);

    vm.first_page();
    assert_eq!(vm.current_page_index(), 0);
}

#[test]
fn changing_page_raises_property_changed() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(2)));
    vm.take_property_changes(); // the subscription of the test comes after the target is set
    vm.next_page();
    let changed = vm.take_property_changes();
    assert!(changed.contains(&"CurrentPageIndex"));
    assert!(changed.contains(&"CurrentPage"));
    assert!(changed.contains(&"CurrentPageNumber"));
}

#[test]
fn current_page_number_is_clamped() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(3)));
    vm.set_current_page_number(2);
    assert_eq!(vm.current_page_index(), 1);
    vm.set_current_page_number(99);
    assert_eq!(vm.current_page_index(), 2);
    vm.set_current_page_number(0);
    assert_eq!(vm.current_page_index(), 0);
}

#[test]
fn changing_print_target_resets_to_first_page() {
    let mut vm = vm();
    vm.set_print_target(Some(create_print_target(3)));
    vm.last_page();
    vm.set_print_target(Some(create_print_target(2)));
    assert_eq!(vm.current_page_index(), 0);
    assert_eq!(vm.page_count(), 2);
}
