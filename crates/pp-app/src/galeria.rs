//! Hook of the gallery of captures (like `PROTO_COMANDO`): `PROTO_DIALOGO=<name>` opens a dialog that no command of the
//! menu opens (they come from the map) with sample data, on a helper thread, once the map is sharp. Only the captures use it.

use crate::dialogos::ServicoDialogos;
use pp_app_core::SharedController;
use pp_app_core::dialogs::*;
use pp_core::color::CmykColor;
use pp_core::services::DialogService;
use std::sync::Arc;

/// Opens the sample dialog of a name; false for an unknown name.
pub fn abrir(nome: &str, servico: Arc<ServicoDialogos>, controlador: Option<SharedController>) -> bool {
    let nome = nome.to_string();
    if !matches!(
        nome.as_str(),
        "AddTextLine"
            | "TextProperties"
            | "LineProperties"
            | "ColorChooser"
            | "EnterSymbolText"
            | "PageSetup"
            | "NonPrintableObjects"
            | "MissingFonts"
            | "ReportVariations"
            | "PrintCourses"
            | "PrintDescriptions"
            | "PrintPunches"
            | "PunchCardLayout"
            | "OverwritingFiles"
            | "PdfConversion"
            | "PdfConversionError"
            | "PrintPreview"
            | "About"
            | "License"
            | "SwitchLanguage"
            | "UpdateAvailable"
            | "UpdateAvailableMessage"
            | "UpdateDownloading"
            | "Crash"
            | "CrashFatal"
            | "ErrorDetails"
            | "TerrainView"
            | "TerrainView3D"
    ) {
        return false;
    }
    std::thread::spawn(move || match nome.as_str() {
        "AddTextLine" => {
            let mut vm = AddTextLineDialogViewModel { object_name: "control 31".to_string(), ..Default::default() };
            vm.text = "Water".to_string();
            servico.show_dialog(&mut vm);
        }
        "TextProperties" => {
            let mut vm = TextPropertiesDialogViewModel {
                dialog_title: "Add Text".to_string(),
                usage_text:
                    "Enter the text to place on the map. Special text such as the title of the event can be inserted."
                        .to_string(),
                controller: controlador,
                user_text: "Event: $(EventTitle)".to_string(),
                ..TextPropertiesDialogViewModel::default()
            };
            servico.show_dialog(&mut vm);
        }
        "LineProperties" => {
            let mut vm = LinePropertiesDialogViewModel {
                dialog_title: "Line Properties".to_string(),
                usage_text: "Choose the appearance of the line.".to_string(),
                show_line_kind: true,
                line_width: 0.35,
                ..LinePropertiesDialogViewModel::default()
            };
            servico.show_dialog(&mut vm);
        }
        "ColorChooser" => {
            let mut vm = ColorChooserDialogViewModel::default();
            vm.set_color(CmykColor::from_cmyk(0.25, 0.5, 0.0, 0.1));
            servico.show_dialog(&mut vm);
        }
        "EnterSymbolText" => {
            let mut vm = EnterSymbolTextDialogViewModel::default();
            vm.allow_plural_forms = true;
            vm.set_show_plural_forms(true);
            vm.rows = vec![
                SymbolTextRow {
                    plural: false,
                    gender: String::new(),
                    noun_case: String::new(),
                    text: "tree".to_string(),
                },
                SymbolTextRow {
                    plural: true,
                    gender: String::new(),
                    noun_case: String::new(),
                    text: "trees".to_string(),
                },
            ];
            servico.show_dialog(&mut vm);
        }
        "PageSetup" => {
            let mut vm = PageSetupDialogViewModel {
                paper_width: 850,
                paper_height: 1100,
                paper_margin_top: 25,
                paper_margin_bottom: 25,
                paper_margin_left: 25,
                paper_margin_right: 25,
                landscape: false,
            };
            servico.show_dialog(&mut vm);
        }
        "NonPrintableObjects" => {
            let mut vm = NonPrintableObjectsDialogViewModel {
                map_name: "Forest.ocd".to_string(),
                bad_objects: vec!["Symbol 520.1: Wall".to_string(), "Symbol 801.0: Dashed line".to_string()],
                show_cancel_button: true,
            };
            servico.show_dialog(&mut vm);
        }
        "PrintCourses" => {
            let Some(shared) = controlador else { return };
            let mut vm = PrintCoursesDialogViewModel { controller: Some(Arc::clone(&shared)), ..Default::default() };
            let ajustes = pp_core::course_printing::CoursePrintSettings { count: 1, ..Default::default() };
            vm.set_settings(pp_app_core::lock_controller(&shared).event_db(), &ajustes);
            servico.show_dialog(&mut vm);
        }
        "PrintDescriptions" => {
            let Some(shared) = controlador else { return };
            let mut vm = PrintDescriptionsDialogViewModel {
                controller: Some(Arc::clone(&shared)),
                paper_size_with_margins: Some(papel_exemplo()),
                ..Default::default()
            };
            vm.set_settings(pp_app_core::lock_controller(&shared).event_db(), &Default::default());
            servico.show_dialog(&mut vm);
        }
        "PrintPunches" => {
            let Some(shared) = controlador else { return };
            let formato = pp_app_core::lock_controller(&shared).get_punchcard_format();
            let mut vm = PrintPunchesDialogViewModel {
                controller: Some(Arc::clone(&shared)),
                paper_size_with_margins: Some(papel_exemplo()),
                punchcard_format: Some(formato),
                ..Default::default()
            };
            vm.set_settings(pp_app_core::lock_controller(&shared).event_db(), &Default::default());
            servico.show_dialog(&mut vm);
        }
        "PunchCardLayout" => {
            let mut vm = PunchCardLayoutDialogViewModel::default();
            vm.set_punchcard_format(&pp_core::event_db::PunchcardFormat::default());
            servico.show_dialog(&mut vm);
        }
        "OverwritingFiles" => {
            let mut vm = OverwritingFilesDialogViewModel {
                filenames: vec![
                    r"C:\Events\Sample Event\Course 1.pdf".to_string(),
                    r"C:\Events\Sample Event\Course 2.pdf".to_string(),
                    r"C:\Events\Sample Event\Course 3.pdf".to_string(),
                ],
            };
            servico.show_dialog(&mut vm);
        }
        "PdfConversion" | "PdfConversionError" => {
            let mut vm = PdfConversionInProgressDialogViewModel::default();
            if nome == "PdfConversionError" {
                vm.show_error_message("PDFium: cannot read the page 1 of the file Map.pdf.\r\nThe file is damaged.");
            }
            let dono: Arc<std::sync::Mutex<dyn std::any::Any + Send>> = Arc::new(std::sync::Mutex::new(vm));
            let _pega = servico.show_owned_dialog(dono, true);
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
        "PrintPreview" => {
            let Some(shared) = controlador else { return };
            let mut origem =
                PrintCoursesDialogViewModel { controller: Some(Arc::clone(&shared)), ..Default::default() };
            let ids = pp_core::query_event::sorted_course_ids(pp_app_core::lock_controller(&shared).event_db(), true)
                .unwrap_or_default();
            origem.courses.selected = ids.into_iter().map(pp_core::event_db::CourseDesignator::new).collect();
            if let Some(mut pre) = origem.begin_preview(crate::servicos::servicos_mapa().bitmap_loader) {
                servico.show_dialog(&mut pre);
            }
        }
        "About" => {
            servico.show_dialog(&mut AboutDialogViewModel::new());
        }
        "License" => {
            servico.show_dialog(&mut LicenseDialogViewModel::new());
        }
        "SwitchLanguage" => {
            let mut vm = SwitchLanguageDialogViewModel::new(
                "pt-PT",
                vec![
                    LanguageItem::new("de", "Deutsch"),
                    LanguageItem::new("en", "English"),
                    LanguageItem::new("fr", "Fran\u{e7}ais"),
                    LanguageItem::new("pt-PT", "Portugu\u{ea}s (Portugal)"),
                    LanguageItem::new("sv", "Svenska"),
                ],
            );
            servico.show_dialog(&mut vm);
        }
        "UpdateAvailable" | "UpdateAvailableMessage" | "UpdateDownloading" => {
            let mut vm = UpdateAvailableDialogViewModel::default();
            vm.message = "Version 4.1.0 of Purple Pen is now available for download. (You are currently running version 4.0.0.) Do you want to download and install it?".to_string();
            vm.release_message = "Version 4.1.0\r\n\r\n- Fixes the printing of the punch cards.\r\n- Faster drawing of large maps.\r\n- More than 30 other corrections.\r\n\r\nDetails: http://purple-pen.org/whatsnew".to_string();
            vm.has_downloadable_file = nome != "UpdateAvailableMessage";
            if nome == "UpdateDownloading" {
                vm.is_downloading = true;
                vm.status_text = "Downloading PurplePenSetup.exe: 12.3 MB of 41.0 MB".to_string();
                vm.progress_amount = Some(0.3);
            }
            servico.show_dialog(&mut vm);
        }
        "Crash" | "CrashFatal" => {
            let texto = "System.DivideByZeroException: Attempted to divide by zero.\n   at PurplePen.MainFrame.TriggerCrash()\n   at PurplePen.MainFrame.crashToolStripMenuItem_Click(Object sender, EventArgs e)\n   at System.Windows.Forms.ToolStripItem.RaiseEvent(Object key, EventArgs e)";
            let mut vm = CrashDialogViewModel::new(texto, nome == "Crash", true);
            servico.show_dialog(&mut vm);
        }
        "ErrorDetails" => {
            let texto = "System.DivideByZeroException: Attempted to divide by zero.\n   at PurplePen.MainFrame.TriggerCrash()\n   at PurplePen.MainFrame.crashToolStripMenuItem_Click(Object sender, EventArgs e)\n   at System.Windows.Forms.ToolStripItem.RaiseEvent(Object key, EventArgs e)\n   at System.Windows.Forms.ToolStripMenuItem.OnClick(EventArgs e)";
            servico.show_dialog(&mut ErrorDetailsDialogViewModel::new(texto));
        }
        "TerrainView" | "TerrainView3D" => {
            // The terrain viewer with the model of the event's map, built with the roles proposed from the symbol names
            // and a contour interval of 5 m when the event has none.
            let Some(shared) = controlador else { return };
            let (tarefa, intervalo) = {
                let c = pp_app_core::lock_controller(&shared);
                let (intervalo, cada, papeis) = c.get_terrain_settings();
                (c.analyze_terrain(papeis.as_deref(), cada), intervalo)
            };
            let Some(modelo) = tarefa.join().ok().flatten() else { return };
            let courses = pp_app_core::lock_controller(&shared).get_terrain_viewer_courses().unwrap_or_default();
            let mut vm = TerrainViewDialogViewModel {
                model: Some(Arc::new(modelo)),
                contour_interval_m: if intervalo > 0.0 { f64::from(intervalo) } else { 5.0 },
                courses,
                tab: if nome == "TerrainView3D" { TerrainViewTab::Perspective3D } else { TerrainViewTab::Relief2D },
            };
            servico.show_dialog(&mut vm);
        }
        "ReportVariations" => {
            // The report of the relay variations (`ShowCourseVariationReport`): the course with variations becomes the
            // active one and the dialog opens with the settings of the course, with 6 teams when it has none.
            let Some(shared) = controlador else { return };
            let mut vm = TeamVariationsDialogViewModel {
                controller: Some(Arc::clone(&shared)),
                culture: "en-US".to_string(),
                ..TeamVariationsDialogViewModel::default()
            };
            {
                let mut c = pp_app_core::lock_controller(&shared);
                let com_variacoes = pp_core::query_event::sorted_course_ids(c.event_db(), true).ok().and_then(|ids| {
                    ids.into_iter().find(|id| pp_core::query_event::has_variations(c.event_db(), *id).unwrap_or(false))
                });
                if let Some(id) = com_variacoes {
                    let _ = c.selection_mgr().select_course_view(pp_core::event_db::CourseDesignator::new(id));
                }
                if let Ok(Some(ajustes)) = c.get_relay_parameters() {
                    vm.set_relay_settings(&ajustes);
                }
            }
            if vm.number_of_teams == 0 {
                vm.number_of_teams = 6;
                vm.number_of_legs = 3;
            }
            vm.refresh_report();
            servico.show_dialog(&mut vm);
        }
        _ => {
            let mut vm = MissingFontsDialogViewModel {
                map_name: "Forest.ocd".to_string(),
                missing_font_list: vec!["Univers Condensed".to_string(), "Helvetica Neue".to_string()],
                ignore_missing_fonts: false,
            };
            servico.show_dialog(&mut vm);
        }
    });
    true
}

/// A4 with margins of a quarter of an inch (the paper of the sample dialogs of the gallery).
fn papel_exemplo() -> pp_core::printing_abstractions::PrintingPaperSizeWithMargins {
    use pp_core::printing_abstractions::{PrintingMarginSize, PrintingPaperSizeWithMargins, printing_standards};
    PrintingPaperSizeWithMargins::new(
        printing_standards::standard_paper_sizes()[2].clone(),
        PrintingMarginSize::uniform(25.0),
    )
}
