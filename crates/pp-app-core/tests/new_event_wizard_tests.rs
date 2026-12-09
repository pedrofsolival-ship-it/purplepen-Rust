//! Port of `NewEventWizardViewModelTests.cs` (12 `[Test]`). The commands `Next` and `Back` are methods; the
//! `RequestClose` event of C# is the field `close_requested`.

#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod common;

use pp_app_core::dialogs::{NewEventWizardViewModel, WizardPage};
use pp_core::event_db::{MapType, PurpleColorBlend};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn vm() -> NewEventWizardViewModel {
    common::init_user_settings();
    NewEventWizardViewModel::default()
}

/// A new folder in the temporary directory (`PPenWizardTest_<guid>`).
fn temp_dir() -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "PPenWizardTest_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

// ===== Navigation =====

#[test]
fn starts_on_title_page() {
    let vm = vm();
    assert_eq!(vm.current_page, WizardPage::Title);
    assert!(vm.is_title_page());
    assert!(!vm.can_go_back());
}

#[test]
fn next_skips_bitmap_scale_page_for_ocad_map() {
    let mut vm = vm();
    vm.map_type = MapType::OCAD;
    vm.scale_text = "15000".to_string();
    vm.next(); // Title -> MapFile
    assert_eq!(vm.current_page, WizardPage::MapFile);
    vm.next(); // MapFile -> (skip BitmapScale) -> PrintScale
    assert_eq!(vm.current_page, WizardPage::PrintScale);
}

#[test]
fn next_shows_bitmap_scale_page_for_bitmap_map() {
    let mut vm = vm();
    vm.map_type = MapType::Bitmap;
    vm.next();
    vm.next();
    assert_eq!(vm.current_page, WizardPage::BitmapScale);
}

#[test]
fn next_shows_bitmap_scale_page_for_pdf_map() {
    let mut vm = vm();
    vm.map_type = MapType::PDF;
    vm.next();
    vm.next();
    assert_eq!(vm.current_page, WizardPage::BitmapScale);
}

#[test]
fn back_skips_bitmap_scale_page_for_ocad_map() {
    let mut vm = vm();
    vm.map_type = MapType::OCAD;
    vm.scale_text = "15000".to_string();
    vm.current_page = WizardPage::PrintScale;
    vm.back(); // PrintScale -> (skip BitmapScale) -> MapFile
    assert_eq!(vm.current_page, WizardPage::MapFile);
}

// ===== Per-page CanProceed =====

#[test]
fn can_proceed_title_page_requires_title() {
    let mut vm = vm();
    assert_eq!(vm.current_page, WizardPage::Title);
    assert!(!vm.can_proceed());
    vm.title_text = "My Event".to_string();
    assert!(vm.can_proceed());
}

#[test]
fn can_proceed_directory_page_requires_folder_for_other_only() {
    let mut vm = vm();
    vm.current_page = WizardPage::Directory;
    // Default: use map directory -> always OK.
    assert!(vm.can_proceed());
    // Other folder, empty path -> not OK.
    vm.use_other_folder = true;
    assert!(!vm.can_proceed());
    // Other folder, with a path -> OK.
    vm.directory_name = r"C:\Temp".to_string();
    assert!(vm.can_proceed());
}

#[test]
fn can_proceed_bitmap_scale_page_requires_dpi_and_scale() {
    let mut vm = vm();
    vm.map_type = MapType::Bitmap;
    vm.current_page = WizardPage::BitmapScale;
    vm.dpi_text = String::new();
    vm.scale_text = "15000".to_string();
    assert!(!vm.can_proceed());
    vm.dpi_text = "300".to_string();
    assert!(vm.can_proceed());
}

#[test]
fn can_proceed_bitmap_scale_page_pdf_requires_only_scale() {
    let mut vm = vm();
    vm.map_type = MapType::PDF;
    vm.current_page = WizardPage::BitmapScale;
    vm.dpi_text = String::new();
    vm.scale_text = "15000".to_string();
    assert!(vm.can_proceed());
}

#[test]
fn can_proceed_standards_page_defaults_are_valid() {
    let mut vm = vm();
    vm.current_page = WizardPage::Standards;
    assert!(vm.can_proceed());
}

// ===== Finish =====

#[test]
fn finish_assembles_create_event_info_and_creates_file() {
    let temp = temp_dir();
    let mut vm = vm();
    vm.title_text = "Sample Event".to_string();
    vm.map_type = MapType::OCAD;
    vm.map_file_name = temp.join("map.ocd").to_string_lossy().into_owned();
    vm.scale_text = "15000".to_string();
    vm.print_scale_text = "10000".to_string();
    vm.paper_width = 850;
    vm.paper_height = 1100;
    vm.paper_margin = 50;
    vm.paper_landscape = false;
    vm.is_map_2000 = false;
    vm.is_map_spr_2019 = false;
    vm.is_map_2017 = true;
    vm.is_descriptions_2004 = false;
    vm.is_descriptions_2018 = true;
    vm.first_code = 41;
    vm.disallow_invertible_codes = true;
    vm.use_map_directory = false;
    vm.use_other_folder = true;
    vm.directory_name = temp.to_string_lossy().into_owned();
    vm.current_page = WizardPage::Final;
    vm.next(); // Finish
    assert_eq!(vm.close_requested, Some(true), "Finish should request close with true");
    assert!(!vm.has_final_error);
    let info = vm.create_event_info.clone().unwrap();
    assert_eq!(info.title, "Sample Event");
    assert_eq!(info.map_type, MapType::OCAD);
    assert_eq!(info.scale, 15000.0);
    assert_eq!(info.all_controls_print_scale, 10000.0);
    assert_eq!(info.first_code, 41);
    assert!(info.disallow_invertible_codes);
    assert_eq!(info.map_standard, "2017");
    assert_eq!(info.description_standard, "2018");
    assert_eq!(info.blend, PurpleColorBlend::Blend);
    assert_eq!(info.print_area.page_width, 850);
    assert_eq!(info.print_area.page_height, 1100);
    assert_eq!(info.print_area.page_margins, 50);
    assert!(!info.print_area.page_landscape);
    assert!(std::path::Path::new(&info.event_file_name).exists());
    std::fs::remove_dir_all(&temp).unwrap();
}

#[test]
fn finish_shows_error_when_file_already_exists() {
    let temp = temp_dir();
    let mut vm = vm();
    vm.title_text = "Existing Event".to_string();
    vm.map_type = MapType::OCAD;
    vm.scale_text = "15000".to_string();
    vm.print_scale_text = "15000".to_string();
    vm.use_map_directory = false;
    vm.use_other_folder = true;
    vm.directory_name = temp.to_string_lossy().into_owned();
    // Pre-create the file the wizard would write.
    std::fs::write(temp.join("Existing Event.ppen"), "x").unwrap();
    vm.current_page = WizardPage::Final;
    vm.next(); // Finish
    assert_eq!(vm.close_requested, None, "Finish should not close when the file exists");
    assert!(vm.has_final_error);
    assert!(!vm.final_error_message.is_empty());
    assert!(!vm.can_proceed(), "CanProceed is false while a final error is shown");
    std::fs::remove_dir_all(&temp).unwrap();
}
